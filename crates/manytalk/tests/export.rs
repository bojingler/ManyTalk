//! The Tonel export of the browser's editing half (ADR-021 D.1; slice WS-E8.1): the text
//! `code.export` answers for a class — `ToolSession >> tonelOfClassNamed:` — read back by the Rust
//! Tonel reader (`mt_syntax::tonel::parse_class`, the reader of `manytalk build`) equals the
//! corpus file's reading: name, superclass, kind, variables, fields, equality key, constraints,
//! domain, category, comment, escape schema, export projection, and every method's side,
//! selector, category and source. So does a package's extension file
//! (`tonelOfExtensionsOf:inPackage:`) through `parse_extension`. The texts come through
//! `manytalk run --eval` on an image built from the corpus.

mod common;

use std::path::{Path, PathBuf};

use mt_syntax::tonel::{ClassDef, MethodDef, parse_class, parse_extension};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Builds the kernel image into a per-test temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = common::manytalk_command()
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(image)
}

/// Evaluates `expression` in the image and answers the String it answers: `run --eval` prints
/// the result's printString, so the quotes are stripped and doubled quotes undone.
fn evaluated_string(image: &Path, expression: &str) -> String {
    let output = common::manytalk_command()
        .args([
            "run",
            "--eval",
            expression,
            "--image",
            image.to_str().unwrap(),
        ])
        .output()
        .expect("the manytalk binary runs");
    assert!(
        output.status.success(),
        "{expression}: exit {:?}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8(output.stdout).expect("UTF-8 output");
    let printed = printed.strip_suffix('\n').unwrap_or(&printed);
    let inner = printed
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .unwrap_or_else(|| panic!("not a String's printString: {printed:?}"));
    inner.replace("''", "'")
}

/// What the reader keeps of each method, in a comparable order: side, selector, category and the
/// source (`pattern body` with the bracket as a space, exactly as the file spells it).
fn method_shapes(methods: &[MethodDef]) -> Vec<(bool, String, Option<String>, String)> {
    let mut shapes: Vec<_> = methods
        .iter()
        .map(|m| {
            (
                m.class_side,
                m.selector.clone(),
                m.category.clone(),
                m.source.clone(),
            )
        })
        .collect();
    shapes.sort();
    shapes
}

fn assert_same_class(exported: &ClassDef, file: &ClassDef) {
    let name = &file.name;
    assert_eq!(exported.name, file.name);
    assert_eq!(exported.superclass, file.superclass, "{name}");
    assert_eq!(exported.kind, file.kind, "{name}");
    assert_eq!(exported.shape, file.shape, "{name}");
    assert_eq!(exported.inst_vars, file.inst_vars, "{name}");
    assert_eq!(exported.class_vars, file.class_vars, "{name}");
    assert_eq!(exported.class_inst_vars, file.class_inst_vars, "{name}");
    assert_eq!(exported.fields, file.fields, "{name}");
    assert_eq!(exported.equality_key, file.equality_key, "{name}");
    assert_eq!(exported.constraints, file.constraints, "{name}");
    assert_eq!(exported.domain, file.domain, "{name}");
    assert_eq!(exported.category, file.category, "{name}");
    assert_eq!(exported.comment, file.comment, "{name}");
    assert_eq!(exported.escape_schema, file.escape_schema, "{name}");
    assert_eq!(exported.export_projection, file.export_projection, "{name}");
    assert_eq!(exported.extra, file.extra, "{name}");
    assert_eq!(
        method_shapes(&exported.methods),
        method_shapes(&file.methods),
        "{name}"
    );
}

/// Exports `class` of `package` and reads it back as the corpus file was read: each export reads
/// back as the corpus file, and ends with its last method.
fn assert_exported_class_reads_back(name: &str, package: &str, class: &str) {
    let Some(image) = kernel(name) else {
        return;
    };
    let path = repo_root()
        .join("corpus")
        .join(package)
        .join(format!("{class}.class.st"));
    let file_text = std::fs::read_to_string(&path).unwrap();
    let file = parse_class(&path, &file_text).unwrap();
    let exported_text = evaluated_string(
        &image,
        &format!("(ToolSession on: nil) tonelOfClassNamed: '{class}'"),
    );
    let exported = parse_class(&path, &exported_text).unwrap_or_else(|error| {
        panic!("{class}: the export does not read as a class file: {error}\n{exported_text}")
    });
    assert_same_class(&exported, &file);
    assert!(
        exported_text.ends_with("]\n"),
        "{class}: the export ends with its last method"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

// An identity class with instance variables, a value class, an exception class with an escape
// schema, and the largest class of the web tools (strings with brackets and quotes in its
// sources): each export reads back as the corpus file was read. One test per class (slice WS-K22,
// the review of the checks, C2), so that the five exports run side by side.

/// An identity class with instance variables.
#[test]
fn an_exported_class_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("class", "Kernel-Collections", "OrderedCollection");
}

/// A value class.
#[test]
fn an_exported_value_class_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("value-class", "Web-Server", "SessionToken");
}

/// A value class that inherits a field and declares another: its header has its own field, that
/// field's constraint, and no key, for the key is every representation field (§1.7.1).
#[test]
fn an_exported_value_class_that_inherits_fields_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("inheriting-class", "Conformance-Values", "ConformanceCount");
}

/// A value class whose key names an inherited field and leaves another out.
#[test]
fn an_exported_key_with_an_inherited_field_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back(
        "inherited-key",
        "Conformance-Values",
        "ConformanceNotedCount",
    );
}

/// An abstract value class that declares a field.
#[test]
fn an_exported_abstract_value_class_with_a_field_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back(
        "abstract-class",
        "Conformance-Values",
        "ConformanceQuantity",
    );
}

/// An exception class with an escape schema.
#[test]
fn an_exported_exception_class_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("exception-class", "Kernel-Exceptions", "ZeroDivide");
}

/// The largest class of the web tools, strings with brackets and quotes in its sources. Its export
/// takes 461 s on the debug binary on the release machine, against seconds on the release binary,
/// so the test profile without debug assertions runs it: `scripts/check.sh` runs `cargo test --release -p
/// manytalk --test export` (slice WS-K22, C2; `tools/tests/test_check_script.py` pins the line),
/// and a debug `cargo test` lists it ignored.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "slow on the debug binary: scripts/check.sh runs it in --release"
)]
fn the_largest_exported_class_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("largest-class", "Web-Tools", "ToolSession");
}

/// A test fixture of the web tools.
#[test]
fn an_exported_fixture_class_reads_back_as_its_corpus_file() {
    assert_exported_class_reads_back("fixture-class", "Web-Tools", "ToolSessionValueFixture");
}

/// A package's extension methods on a class of another package (`System`'s `Behavior`, filed
/// under `*System`) export as the `.extension.st` file the corpus holds.
#[test]
fn an_exported_extension_file_reads_back_as_its_corpus_file() {
    let Some(image) = kernel("extension") else {
        return;
    };
    let path = repo_root().join("corpus/System/Behavior.extension.st");
    let file = parse_extension(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
    let exported_text = evaluated_string(
        &image,
        "(ToolSession on: nil) tonelOfExtensionsOf: Behavior inPackage: 'System'",
    );
    let exported = parse_extension(&path, &exported_text).unwrap_or_else(|error| {
        panic!("the export does not read as an extension file: {error}\n{exported_text}")
    });
    assert_eq!(exported.class_name, file.class_name);
    assert_eq!(
        method_shapes(&exported.methods),
        method_shapes(&file.methods)
    );
    // A class of another package without methods filed under the package has no extension file.
    let none = evaluated_string(
        &image,
        "((ToolSession on: nil) tonelOfExtensionsOf: Integer inPackage: 'System') printString",
    );
    assert_eq!(none, "nil");
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The `code.export { package }` path (ADR-021 D.1): a package answers `{ tonel, files }`, its
/// class files sorted by name, each reading back as the corpus file, and `tonel` the files joined.
/// Driven over a `RecordingConnection` through `run --eval` (headless; no GC stress applies here,
/// so a package's larger render is fine). `ToolSessionTest` keeps only a tiny class export, which
/// stays fast under the GC-stress suite.
#[test]
fn an_exported_package_lists_its_classes_sorted_and_each_reads_back() {
    let Some(image) = kernel("package") else {
        return;
    };
    // One self-contained doit per query: a RecordingConnection runs the package export, and `tail`
    // (which uses `result`, the `{ tonel, files }` dictionary) answers the value under test.
    let doit = |tail: &str| -> String {
        format!(
            "| conn s result | conn := RecordingConnection new. \
             conn queue: '{{\"id\":1,\"op\":\"code.export\",\"args\":{{\"package\":\"Kernel-Transfer\"}}}}'. \
             s := ToolSession on: conn. s run. result := conn sentObjects first at: 'result'. {tail}"
        )
    };
    // The file paths, newline-joined.
    let paths = evaluated_string(
        &image,
        &doit(
            "(result at: 'files') inject: '' into: [ :a :f | a, (f at: 'path'), (String with: Character lf) ]",
        ),
    );
    let paths: Vec<&str> = paths.lines().collect();
    assert_eq!(
        paths,
        [
            "Kernel-Transfer/EndpointOutcome.class.st",
            "Kernel-Transfer/TransferAbandoned.class.st",
            "Kernel-Transfer/TransferArgument.class.st",
            "Kernel-Transfer/TransferReceiver.class.st",
            "Kernel-Transfer/TransferResult.class.st",
            "Kernel-Transfer/TransferUnit.class.st",
        ],
        "the package's class files, sorted by name"
    );
    // The first file's Tonel reads back as the corpus class file.
    let first = evaluated_string(&image, &doit("(result at: 'files') first at: 'tonel'"));
    let corpus_path = repo_root().join("corpus").join(paths[0]);
    let corpus = parse_class(
        &corpus_path,
        &std::fs::read_to_string(&corpus_path).unwrap(),
    )
    .unwrap();
    let exported = parse_class(&corpus_path, &first)
        .unwrap_or_else(|error| panic!("the first file is not a class file: {error}\n{first}"));
    assert_same_class(&exported, &corpus);
    // `tonel` is the files joined: it begins with the first file.
    let tonel_head = evaluated_string(&image, &doit("(result at: 'tonel') copyFrom: 1 to: 60"));
    assert!(first.starts_with(&tonel_head), "{tonel_head}\n--\n{first}");
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}
