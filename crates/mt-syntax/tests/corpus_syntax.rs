//! Syntax validation of the Tonel corpus under `corpus/` (milestone M1d, ADR-004).
//!
//! Every `*.class.st` and `*.extension.st` file is split into its header and its methods with a
//! deliberately small splitter (the real Tonel reader of `mt_syntax::tonel` replaces it once it
//! lands); each method's `pattern + body` is parsed with [`mt_syntax::parse_method`]. The test
//! also checks the corpus conventions that do not need a reader: every class file has a class
//! comment, every method a `{ #category : ... }` line, every package directory a `package.st`,
//! and every `<primitive: #name>` pragma is documented in `corpus/PRIMITIVES.md` (and vice
//! versa). The `Web-*` packages belong to the web work stream: their methods are parsed like
//! everything else, but their package comments and primitives are outside this contract and
//! are only reported. It prints the counts and fails when any problem was found.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use mt_syntax::ast::Literal;
use mt_syntax::parse_method;

/// A method cut out of a Tonel file: the text handed to the parser and where it came from.
struct Method {
    class: String,
    pattern: String,
    body: String,
    has_category: bool,
    primitives: Vec<String>,
}

/// What the splitter found in one class or extension file.
#[derive(Default)]
struct ClassFile {
    has_comment: bool,
    header_name: Option<String>,
    methods: Vec<Method>,
    problems: Vec<String>,
}

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// Advances `i` past a string literal starting at `bytes[i] == b'\''` (handling `''`).
fn skip_string(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    i
}

/// Advances `i` past a comment starting at `bytes[i] == b'"'` (handling `""` as Tonel does).
fn skip_comment(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    i
}

/// Finds the index one past the bracket matching the opener at `start` (`[`/`]` or `{`/`}`),
/// skipping strings, comments, quoted symbols and `$` character literals.
fn matching_close(text: &str, start: usize, open: u8, close: u8) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => i = skip_string(bytes, i),
            b'"' => i = skip_comment(bytes, i),
            b'$' => {
                // `$x`: skip the whole UTF-8 character after the dollar sign.
                let rest = &text[i + 1..];
                i += 1 + rest.chars().next().map_or(0, char::len_utf8);
            }
            b'#' if i + 1 < bytes.len() && bytes[i + 1] == b'\'' => i = skip_string(bytes, i + 1),
            c if c == open => {
                depth += 1;
                i += 1;
            }
            c if c == close => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}

fn skip_whitespace(text: &str, mut i: usize) -> usize {
    let bytes = text.as_bytes();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// Extracts `#name : #Foo` (or `#name : #'Foo'`) from a STON header.
fn header_name(header: &str) -> Option<String> {
    let after = header.split("#name").nth(1)?;
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let after = after.strip_prefix('#')?;
    let name: String = if let Some(quoted) = after.strip_prefix('\'') {
        quoted.chars().take_while(|c| *c != '\'').collect()
    } else {
        after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect()
    };
    (!name.is_empty()).then_some(name)
}

/// Splits a Tonel class or extension file into comment, header and methods.
fn split_class_file(text: &str) -> ClassFile {
    let mut file = ClassFile::default();
    let mut i = skip_whitespace(text, 0);
    if text[i..].starts_with('"') {
        file.has_comment = true;
        i = skip_comment(text.as_bytes(), i);
        i = skip_whitespace(text, i);
    }
    let Some(brace) = text[i..].find('{').map(|offset| i + offset) else {
        file.problems.push("no header dictionary".into());
        return file;
    };
    let keyword = text[i..brace].trim();
    if !matches!(keyword, "Class" | "Extension" | "Trait") {
        file.problems
            .push(format!("unexpected header keyword {keyword:?}"));
    }
    let Some(end) = matching_close(text, brace, b'{', b'}') else {
        file.problems.push("unbalanced header dictionary".into());
        return file;
    };
    file.header_name = header_name(&text[brace..end]);
    i = end;
    loop {
        i = skip_whitespace(text, i);
        if i >= text.len() {
            break;
        }
        // Optional method metadata `{ #category : #foo }`.
        let mut has_category = false;
        if text[i..].starts_with('{') {
            let Some(end) = matching_close(text, i, b'{', b'}') else {
                file.problems
                    .push(format!("unbalanced metadata at byte {i}"));
                return file;
            };
            has_category = text[i..end].contains("#category");
            i = skip_whitespace(text, end);
        }
        // `Class >> pattern [` or `Class class >> pattern [`.
        let Some(arrows) = text[i..].find(">>").map(|offset| i + offset) else {
            file.problems
                .push(format!("expected a method definition at byte {i}"));
            return file;
        };
        let class = text[i..arrows].trim().to_string();
        let Some(open) = text[arrows..].find('[').map(|offset| arrows + offset) else {
            file.problems
                .push(format!("method without body for {class}"));
            return file;
        };
        let pattern = text[arrows + 2..open].trim().to_string();
        let Some(close) = matching_close(text, open, b'[', b']') else {
            file.problems
                .push(format!("unbalanced method body for {class}>>{pattern}"));
            return file;
        };
        let body = text[open + 1..close - 1].to_string();
        file.methods.push(Method {
            class,
            pattern,
            body,
            has_category,
            primitives: Vec::new(),
        });
        i = close;
    }
    file
}

/// The primitive names documented in `corpus/PRIMITIVES.md`: every table row whose first cell
/// is a backquoted name. The second set holds the rows marked **Placeholder**: primitives a
/// vocabulary slice registered as the always-failing entry for a later stream to build (ADR-021
/// K, slice M7.0), which no corpus method declares yet — exempt from the rule that every row is
/// used until the stream adds the method.
fn documented_primitives(markdown: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut documented = BTreeSet::new();
    let mut placeholders = BTreeSet::new();
    for line in markdown.lines() {
        let Some(cell) = line.strip_prefix("| `") else {
            continue;
        };
        let name: String = cell.chars().take_while(|c| *c != '`').collect();
        if name.is_empty() || name.contains(' ') {
            continue;
        }
        if line.contains("**Placeholder") {
            placeholders.insert(name.clone());
        }
        documented.insert(name);
    }
    (documented, placeholders)
}

fn collect_st_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_st_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "st") {
            out.push(path);
        }
    }
}

#[test]
fn every_corpus_method_parses() {
    let corpus = corpus_dir();
    let mut files = Vec::new();
    collect_st_files(&corpus, &mut files);
    assert!(!files.is_empty(), "no .st files under {}", corpus.display());

    let mut problems: Vec<String> = Vec::new();
    let mut classes = 0usize;
    let mut extensions = 0usize;
    let mut packages = 0usize;
    let mut methods = 0usize;
    let mut used_primitives: BTreeSet<String> = BTreeSet::new();
    let mut seen_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut warnings: Vec<String> = Vec::new();

    for path in &files {
        let display = path
            .strip_prefix(&corpus)
            .unwrap_or(path)
            .display()
            .to_string();
        let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{display}: {e}"));
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        let dir = path.parent().unwrap().to_path_buf();
        let dir_name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let is_web = dir_name.starts_with("Web-");
        seen_dirs.insert(dir.clone());

        if path.ends_with("Kernel-Objects/runtime-layout.st") {
            if let Err(error) = mt_syntax::tonel::parse_runtime_layout(path, &text) {
                problems.push(error.to_string());
            }
            continue;
        }
        if file_name == "package.st" {
            packages += 1;
            let i = skip_whitespace(&text, 0);
            let rest = if text[i..].starts_with('"') {
                let end = skip_comment(text.as_bytes(), i);
                skip_whitespace(&text, end)
            } else {
                if is_web {
                    warnings.push(format!("{display}: package without a package comment"));
                } else {
                    problems.push(format!("{display}: package without a package comment"));
                }
                i
            };
            if !text[rest..].starts_with("Package") {
                problems.push(format!("{display}: expected `Package {{ ... }}`"));
            }
            match header_name(&text[rest..]) {
                Some(name) if name == dir_name => {}
                Some(name) => problems.push(format!(
                    "{display}: package #name {name:?} does not match directory {dir_name:?}"
                )),
                None => problems.push(format!("{display}: package without #name")),
            }
            continue;
        }

        let is_extension = file_name.ends_with(".extension.st");
        let is_class = file_name.ends_with(".class.st");
        if !is_class && !is_extension {
            problems.push(format!("{display}: unexpected .st file name"));
            continue;
        }
        if is_class {
            classes += 1;
        } else {
            extensions += 1;
        }
        let mut file = split_class_file(&text);
        for problem in file.problems.drain(..) {
            problems.push(format!("{display}: {problem}"));
        }
        if is_class && !file.has_comment {
            problems.push(format!("{display}: class without a class comment"));
        }
        let stem = file_name
            .trim_end_matches(".class.st")
            .trim_end_matches(".extension.st");
        match &file.header_name {
            Some(name) if name == stem => {}
            Some(name) => problems.push(format!(
                "{display}: header #name {name:?} does not match file name {stem:?}"
            )),
            None => problems.push(format!("{display}: header without #name")),
        }
        for method in &mut file.methods {
            methods += 1;
            let source = format!("{}\n{}", method.pattern, method.body);
            if !method.has_category {
                problems.push(format!(
                    "{display}: {}>>{} has no {{ #category : ... }} line",
                    method.class, method.pattern
                ));
            }
            let class_in_file = method.class.trim_end_matches(" class").trim();
            if Some(class_in_file) != file.header_name.as_deref() {
                problems.push(format!(
                    "{display}: method for {} in a file for {:?}",
                    method.class, file.header_name
                ));
            }
            match parse_method(&source) {
                Ok(node) => {
                    for pragma in &node.pragmas {
                        if pragma.selector == "primitive:" {
                            match pragma.arguments.first() {
                                Some(Literal::Symbol(name)) => {
                                    method.primitives.push(name.clone());
                                    if !is_web {
                                        used_primitives.insert(name.clone());
                                    }
                                }
                                other => problems.push(format!(
                                    "{display}: {}>>{} has a non-symbolic primitive {other:?}",
                                    method.class, method.pattern
                                )),
                            }
                        }
                    }
                }
                Err(error) => problems.push(format!(
                    "{display}: {}>>{}\n    {}",
                    method.class,
                    method.pattern,
                    error.describe(&source)
                )),
            }
        }
    }

    for dir in &seen_dirs {
        if !dir.join("package.st").exists() {
            problems.push(format!("{}: directory without package.st", dir.display()));
        }
    }

    let primitives_md =
        fs::read_to_string(corpus.join("PRIMITIVES.md")).expect("corpus/PRIMITIVES.md must exist");
    let (documented, placeholders) = documented_primitives(&primitives_md);
    for name in used_primitives.difference(&documented) {
        problems.push(format!(
            "primitive #{name} is used but not documented in PRIMITIVES.md"
        ));
    }
    for name in documented.difference(&used_primitives) {
        if placeholders.contains(name) {
            // A placeholder row (ADR-021 K, slice M7.0) has its method added by its stream.
            continue;
        }
        problems.push(format!(
            "primitive #{name} is documented in PRIMITIVES.md but never used"
        ));
    }
    for name in placeholders.intersection(&used_primitives) {
        problems.push(format!(
            "primitive #{name} is used by the corpus but PRIMITIVES.md still marks it a placeholder"
        ));
    }

    println!(
        "corpus: {packages} packages, {classes} classes, {extensions} extension files, {methods} methods, {} primitives; {} problems",
        used_primitives.len(),
        problems.len()
    );
    for warning in &warnings {
        println!("warning: {warning}");
    }
    for problem in &problems {
        println!("{problem}\n");
    }
    assert!(classes >= 60, "unexpectedly few classes: {classes}");
    assert!(
        problems.is_empty(),
        "{} problems in the corpus",
        problems.len()
    );
}

#[test]
fn splitter_handles_brackets_inside_literals() {
    let text = r#""I am a test." Class { #name : #Foo, #superclass : #Object }

{ #category : #accessing }
Foo >> bar [ ^ 'a ] [ string', $] asString, $[ asString, #'sym]' "a ] comment" ]

{ #category : #accessing }
Foo class >> baz: x [ ^ { x. [ :y | y ] } ]
"#;
    let file = split_class_file(text);
    assert!(file.problems.is_empty(), "{:?}", file.problems);
    assert!(file.has_comment);
    assert_eq!(file.header_name.as_deref(), Some("Foo"));
    assert_eq!(file.methods.len(), 2);
    assert_eq!(file.methods[0].pattern, "bar");
    assert_eq!(file.methods[1].class, "Foo class");
    assert_eq!(file.methods[1].pattern, "baz: x");
    for method in &file.methods {
        let source = format!("{}\n{}", method.pattern, method.body);
        parse_method(&source).unwrap_or_else(|e| panic!("{}", e.describe(&source)));
    }
}
