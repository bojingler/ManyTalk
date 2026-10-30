//! Restricted Level 0 at the command line (ADR-022 K.5; slice WS-L1.1): a doit speculating under
//! `--level0` under both executors answers the inline answer — the same doit without the flag —,
//! its attempts counted by `RuntimeDiagnostics levelZero`; without the flag nothing is a
//! candidate (`levelZero candidates = 0`, A.4, F.6). Seconds: the image is built once per test.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    let dir = std::env::temp_dir().join(format!("manytalk-level0-{name}-{}", std::process::id()));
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

/// `expression`'s printed answer under `flags`.
fn run(image: &Path, flags: &[&str], expression: &str) -> String {
    let mut args = vec!["run"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--image", image.to_str().unwrap(), "--eval", expression]);
    let output = manytalk(&args);
    assert!(
        output.status.success(),
        "{flags:?} {expression}: {}",
        stderr(&output)
    );
    stdout(&output).trim().to_owned()
}

/// The counts of `RuntimeDiagnostics levelZero` an answer of `{ value. levelZero }` carries: the
/// record's fifteen fields, the mode first.
fn counts(answer: &str) -> Vec<String> {
    let record = answer
        .rsplit_once("#(#")
        .map(|(_, record)| record)
        .unwrap_or_else(|| panic!("no levelZero record in {answer}"));
    record
        .trim_end_matches(')')
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

const KERNEL: &str = "| a b c d | a := 300 factorial. b := 1071 gcd: 462. c := 250 factorial. \
                      d := 6 factorial. { (a + b + c + d) printString size. \
                      RuntimeDiagnostics levelZero }";

#[test]
fn a_doit_speculates_under_level0_on_both_executors_and_answers_the_inline_answer() {
    // ADR-022 K.5, §21.4: the answer with the flag is the answer without it; with the flag the
    // attempts were issued and accepted, nothing is left live, and the mode is `#restricted`.
    let Some(image) = kernel("speculates") else {
        return;
    };
    let inline = run(&image, &[], KERNEL);
    let value = |answer: &str| answer.split_whitespace().next().unwrap_or("").to_owned();
    for flags in [&["--level0"][..], &["--level0", "--parallel"][..]] {
        let answer = run(&image, flags, KERNEL);
        assert_eq!(value(&answer), value(&inline), "{flags:?}: {answer}");
        let fields = counts(&answer);
        assert_eq!(fields[0], "restricted", "{flags:?}: {answer}");
        let attempts: u64 = fields[2].parse().unwrap();
        let accepted: u64 = fields[3].parse().unwrap();
        let live: u64 = fields[14].parse().unwrap();
        assert!(attempts >= 1, "{flags:?}: {answer}");
        assert!(accepted >= 1, "{flags:?}: {answer}");
        assert_eq!(live, 0, "{flags:?}: {answer}");
    }
}

#[test]
fn without_the_flag_nothing_is_a_candidate() {
    // ADR-022 A.4, F.6: a flag-off session never runs the `Level0` mode.
    let Some(image) = kernel("off") else {
        return;
    };
    for flags in [&[][..], &["--parallel"][..]] {
        let answer = run(&image, flags, KERNEL);
        let fields = counts(&answer);
        assert_eq!(fields[0], "disabled", "{flags:?}: {answer}");
        assert!(
            fields[1..].iter().all(|count| count == "0"),
            "{flags:?}: {answer}"
        );
    }
}
