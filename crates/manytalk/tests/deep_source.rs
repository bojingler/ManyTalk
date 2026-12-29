//! Source text that nests thousands of levels deep, through every command that reads it (ADR-004's
//! amendment on nesting; `mt_syntax::nesting`): a small project whose methods are written as a
//! program would generate them is built, verified, linted, converted and run, and one beyond the
//! bound is refused with its place. What a session compiles is `DeepSourceTest`'s, in the corpus.
//! Standard library only (ADR-007).

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

/// `open` this many times, `core`, and `close` as often.
fn nested(open: &str, core: &str, close: &str, times: usize) -> String {
    format!("{}{core}{}", open.repeat(times), close.repeat(times))
}

fn kernel() -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    Some(corpus.canonicalize().unwrap())
}

/// A project `Deep` in a fresh directory, whose class `Deep` has the class-side `methods` (selector,
/// pragmas and body).
fn project(name: &str, methods: &[(&str, String)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manytalk-deep-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let package = dir.join("src/Deep");
    std::fs::create_dir_all(&package).unwrap();
    let write = |file: PathBuf, text: String| std::fs::write(file, text).unwrap();
    write(
        dir.join("project.st"),
        "\"Deep sources.\"\nProject {\n\t#name : 'Deep',\n\t#sources : 'src'\n}\n".into(),
    );
    write(
        package.join("package.st"),
        "\"Deep sources.\"\nPackage {\n\t#name : #Deep,\n\t#requires : [ #'Kernel-Objects', #'Kernel-Numbers', #'Kernel-Processes' ]\n}\n".into(),
    );
    let rule = nested("#(", "7", ")", 5000);
    let mut class = format!(
        "\"Methods as a program writes them.\"\nClass {{\n\t#name : #Deep,\n\t#superclass : #IdentityObject,\n\t#classVars : [ 'dynamic Rule := {rule}' ],\n\t#category : 'Deep'\n}}\n"
    );
    for (selector, body) in methods {
        class += &format!("\n{{ #category : #deep }}\nDeep class >> {selector} [\n\t{body}\n]\n");
    }
    write(package.join("Deep.class.st"), class);
    dir.canonicalize().unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

/// Runs a command that must end by itself with `code`; a stack that overflows ends it by a signal.
fn ends_with(code: i32, args: &[&str]) -> String {
    let output = manytalk(args);
    let text = text(&output);
    let shown: String = text.chars().take(2000).collect();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {shown}");
    text
}

#[test]
fn a_project_with_deep_methods_goes_through_every_command() {
    let Some(kernel) = kernel() else { return };
    let levels = "| var inner var levels | inner := anArray. levels := 0. \
        [ inner isArray ] whileTrue: [ levels := levels + 1. inner := inner at: 1 ]. ^ levels";
    let dir = project(
        "commands",
        &[
            ("levelsOf: anArray", levels.into()),
            ("rule", "^ self levelsOf: Rule".into()),
            ("sends", format!("^ {}", nested("", "0", " + 1", 20_000))),
            (
                "operands",
                format!("^ {}", nested("1 + (", "0", ")", 20_000)),
            ),
            (
                "literals",
                format!("^ self levelsOf: {}", nested("#(", "7", ")", 20_000)),
            ),
            (
                "braces",
                format!("^ self levelsOf: {}", nested("{ ", "7", " }", 20_000)),
            ),
            (
                "blocks",
                format!(
                    "| a | a := 7. ^ {}",
                    nested("[ ", "a", " ] yourself value", 3000)
                ),
            ),
            (
                "noted",
                format!(
                    "<note: {}>\n\t^ (self class >> #noted) pragmas size",
                    nested("#(", "7", ")", 5000)
                ),
            ),
        ],
    );
    let (dir, kernel) = (dir.to_str().unwrap(), kernel.to_str().unwrap());
    let on = ["--project", dir, "--kernel", kernel];
    ends_with(0, &[&["build"], &on[..]].concat());
    let verified = ends_with(0, &[&["verify"], &on[..]].concat());
    assert!(verified.contains("ok: "), "{verified}");
    ends_with(0, &[&["lint"], &on[..]].concat());
    // Joined part by part: Windows takes no `/` in the form of a path that canonicalize() answers.
    let image = Path::new(dir).join("build").join("Deep.mtimage");
    let image = image.to_str().unwrap();
    ends_with(0, &["inspect", image]);
    let answers = "{ Deep rule. Deep sends. Deep operands. Deep literals. Deep braces. Deep blocks. \
        Deep noted } printString";
    let answered = ends_with(0, &["run", "--image", image, "--eval", answers]);
    assert!(
        answered.contains("5000 20000 20000 20000 20000 7 1"),
        "{answered}"
    );
    // Its class-side rule is a literal that the runtime builds from the source as well.
    let defined = format!(
        "| class | class := Behavior primDefine: {{ #name -> #DeepRule. #superclass -> #IdentityObject. \
         #classVars -> {{ 'dynamic Nested := {}' }} }}. Deep levelsOf: (class classVarNamed: 'Nested')",
        nested("#(", "7", ")", 5000)
    );
    let answered = ends_with(0, &["run", "--image", image, "--eval", &defined]);
    assert!(answered.contains("5000"), "{answered}");
    // To classic temporaries and back.
    let sources = Path::new(dir).join("src");
    let classic = Path::new(dir).join("classic");
    let (sources, classic) = (sources.to_str().unwrap(), classic.to_str().unwrap());
    ends_with(0, &["convert", sources, "--to-classic", "--out", classic]);
    ends_with(0, &["convert", classic, "--in-place", "--initialised"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_method_beyond_the_bound_is_a_compile_error_with_its_place() {
    let Some(kernel) = kernel() else { return };
    let dir = project(
        "beyond",
        &[
            ("fine", "^ 1".into()),
            ("deep", format!("^ {}", nested("(", "0", ")", 40_000))),
        ],
    );
    let (dir, kernel) = (dir.to_str().unwrap(), kernel.to_str().unwrap());
    let refused = ends_with(1, &["build", "--project", dir, "--kernel", kernel]);
    let line: String = refused.chars().take(400).collect();
    assert!(refused.contains("Deep.class.st:16:32772: "), "{line}");
    assert!(
        refused.contains("nested too deep: more than 32768 levels"),
        "{line}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
