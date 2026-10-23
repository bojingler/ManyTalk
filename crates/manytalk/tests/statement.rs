//! The staged-conformance statement's refusals at the command line and the image's own copy of
//! the statement (ADR-021 A.2, J.2; slice WS-D7.1): the rows `R-21.1-01`, `R-21.1-02` and
//! `R-21.1-04` of `docs/conformance.md` name these tests beside the corpus tests of
//! `Conformance-Statement`. `manytalk pack`'s refusal (`R-21.1-07`) and a build's refusal to save
//! an image while a shared region is live (`R-21.1-06`) are in `cli.rs`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mt_interp::PrimitiveRegistry;

fn manytalk(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Builds the kernel image into a per-test temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir =
        std::env::temp_dir().join(format!("manytalk-statement-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = manytalk(&[
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    Some(image)
}

fn eval(image: &Path, expression: &str) -> String {
    let output = manytalk(&[
        "run",
        "--eval",
        expression,
        "--image",
        image.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{expression}: {}", stderr(&output));
    stdout(&output).trim().to_owned()
}

/// A usage error: exit status 2 and a message naming the option as unknown.
fn refused(args: &[&str], message: &str) {
    let output = manytalk(args);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{args:?}: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains(message),
        "{args:?}: {}",
        stderr(&output)
    );
}

// conforms: R-21.1-01, R-21.1-02
#[test]
fn level0_replay_and_record_have_no_option() {
    // ADR-021 A.2: Level 0 has no entry point — no CLI option —, and replay has no manifest and
    // no recording. Each spelling is a usage error, exit status 2, before anything runs.
    refused(&["run", "--level0"], "unknown run option `--level0`");
    refused(
        &["run", "--eval", "3 + 4", "--level0"],
        "unknown run option `--level0`",
    );
    refused(&["run", "--level-0"], "unknown run option `--level-0`");
    refused(&["test", "--level0"], "unknown test option `--level0`");
    refused(&["serve", "--level0"], "unknown serve option `--level0`");
    refused(
        &["--level0", "run", "--eval", "3"],
        "unknown global option `--level0`",
    );
    refused(
        &["run", "--replay", "trace.mtreplay"],
        "unknown run option `--replay`",
    );
    refused(
        &["run", "--record", "trace.mtreplay"],
        "unknown run option `--record`",
    );
    refused(
        &["test", "--replay", "trace.mtreplay"],
        "unknown test option `--replay`",
    );
    refused(
        &["test", "--record", "trace.mtreplay"],
        "unknown test option `--record`",
    );
    refused(
        &["--replay", "x", "run"],
        "unknown global option `--replay`",
    );
    refused(
        &["--record", "x", "run"],
        "unknown global option `--record`",
    );
    // The help texts offer none of them.
    for command in ["run", "test", "serve"] {
        let help = manytalk(&["help", command]);
        assert!(help.status.success());
        let text = stdout(&help);
        for option in ["--level0", "--replay", "--record"] {
            assert!(
                !text.contains(option),
                "help {command} offers {option}: {text}"
            );
        }
    }
}

// conforms: R-21.1-01
#[test]
fn the_image_carries_the_statement_the_binary_prints() {
    // ADR-021 A.2: the image's read-only record `StagedConformance current` states what 0.1 is;
    // no primitive answers the binary's version in the image, so the record's version is stated
    // and checked here against `manytalk --version`'s line.
    let Some(image) = kernel("record") else {
        return;
    };
    let version_line = stdout(&manytalk(&["--version"]));
    let version = version_line
        .strip_prefix("manytalk ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_else(|| panic!("an unexpected version line: {version_line}"));
    assert_eq!(
        eval(&image, "StagedConformance current version"),
        format!("'{version}'")
    );
    assert_eq!(
        eval(&image, "StagedConformance current levelZero"),
        "#disabled"
    );
    assert_eq!(
        eval(&image, "StagedConformance current stages"),
        "#(1 2 3 4 5 6)"
    );
    assert_eq!(eval(&image, "StagedConformance current replay"), "#absent");
    assert_eq!(eval(&image, "StagedConformance current isValue"), "true");
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

// conforms: R-21.1-04
#[test]
fn every_primitive_the_image_uses_is_implemented() {
    // ADR-021 A.2: the native surface is the primitive table alone. `manytalk inspect` reports
    // the primitives the image uses; every one of them is an entry of this binary's registry
    // (`session::primitive_registry`'s three tables) and implemented — not the always-failing
    // placeholder a vocabulary slice registers for a later stream (M7.0) — or one of the two
    // exception markers the interpreter resolves itself (`send::resolve_primitive`).
    let Some(image) = kernel("primitives") else {
        return;
    };
    let bytes = std::fs::read(&image).unwrap();
    let report = mt_boot::inspect_image(&bytes).expect("the image inspects");
    assert!(
        report.primitive_names.len() > 200,
        "{:?}",
        report.primitive_names
    );
    let registry = PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]);
    let markers = ["handlerMarker", "unwindMarker"];
    let unimplemented: Vec<&str> = report
        .primitive_names
        .iter()
        .map(String::as_str)
        .filter(|name| !markers.contains(name) && !registry.is_implemented(name))
        .collect();
    assert!(
        unimplemented.is_empty(),
        "primitives the image uses but this binary does not implement: {unimplemented:?}"
    );
    let inspected = manytalk(&["inspect", image.to_str().unwrap()]);
    assert!(inspected.status.success(), "{}", stderr(&inspected));
    assert!(
        stdout(&inspected).contains(&format!(
            "primitives used:  {}",
            report.primitive_names.len()
        )),
        "{}",
        stdout(&inspected)
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}
