//! `manytalk verify <corpus> <image> --fixpoint [--package P]` (ADR-021 B.4, B.5; D2): the
//! per-package bootstrap fixpoint over a fresh kernel image built by this binary (slice WS-B6.2) —
//! every method of `Kernel-Objects` recompiled in the image by the in-image compiler and compared
//! slot by slot with the method `build` installed, `0 differences`, within the 60 s budget of
//! `scripts/check.sh` with the debug binary —, the refusals of the command (an unknown package,
//! `--package` without `--fixpoint`, an image without sources), and the whole run's wall time
//! printed for the record. The whole-corpus fixpoint (slice WS-B6.3) is the ignored test
//! `the_whole_corpus_reaches_the_fixpoint`, which takes minutes with a debug binary; run it in
//! release, where it is the release gate's step 2 (ADR-021 J.1):
//!
//! ```text
//! cargo test --release -p manytalk --test fixpoint -- --ignored --nocapture
//! ```

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Instant;

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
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

fn corpus() -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if corpus.is_dir() {
        Some(corpus)
    } else {
        println!("skipped: no corpus directory");
        None
    }
}

/// Builds the kernel image into a per-test temporary directory (without collector stress: the
/// boot phase is not what this test exercises); `None` without a corpus.
fn kernel(name: &str, extra: &[&str]) -> Option<(PathBuf, PathBuf)> {
    let corpus = corpus()?;
    let dir = std::env::temp_dir().join(format!("manytalk-fixpoint-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    if extra.is_empty() && common::kernel_from_check(&image) {
        return Some((corpus, image));
    }
    let mut args = vec![
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    let built = common::manytalk_command()
        .args(&args)
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(built.status.success(), "{}", stderr(&built));
    Some((corpus, image))
}

#[test]
fn kernel_objects_reaches_the_fixpoint_with_the_debug_binary() {
    let Some((corpus, image)) = kernel("kernel-objects", &[]) else {
        return;
    };
    let started = Instant::now();
    let output = manytalk(&[
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--fixpoint",
        "--package",
        "Kernel-Objects",
    ]);
    let elapsed = started.elapsed();
    let (out, err) = (stdout(&output), stderr(&output));
    assert!(
        output.status.success(),
        "exit {:?}\nstdout: {out}\nstderr: {err}",
        output.status.code()
    );
    assert!(out.contains("ok: "), "{out}");
    let summary = out
        .lines()
        .find(|line| line.starts_with("fixpoint: "))
        .unwrap_or_else(|| panic!("no summary line\n{out}"));
    assert!(summary.ends_with(" 0 differences"), "{summary}\n{out}");
    assert!(
        !summary.starts_with("fixpoint: 0 methods"),
        "no method compared: {summary}"
    );
    assert!(out.contains("fixpoint over Kernel-Objects: "), "{out}");
    println!(
        "verify --fixpoint --package Kernel-Objects: {summary}; {:.2} s wall (debug binary)",
        elapsed.as_secs_f64()
    );
}

/// Runs the whole-corpus fixpoint with `extra` runtime flags and answers the summary line and
/// the timing line, asserting `0 differences` over more than five thousand methods.
fn whole_corpus(corpus: &Path, image: &Path, extra: &[&str]) -> (String, String) {
    let mut args = vec![
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--fixpoint",
    ];
    args.extend_from_slice(extra);
    let started = Instant::now();
    let output = manytalk(&args);
    let elapsed = started.elapsed();
    let (out, err) = (stdout(&output), stderr(&output));
    assert!(
        output.status.success(),
        "exit {:?}\nstdout: {out}\nstderr: {err}",
        output.status.code()
    );
    let summary = out
        .lines()
        .find(|line| line.starts_with("fixpoint: "))
        .unwrap_or_else(|| panic!("no summary line\n{out}"))
        .to_string();
    assert!(summary.ends_with(" 0 differences"), "{summary}\n{out}");
    let methods: u64 = summary
        .trim_start_matches("fixpoint: ")
        .split(' ')
        .next()
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("no method count in {summary}"));
    assert!(methods > 5000, "{summary}");
    let timing = out
        .lines()
        .find(|line| line.starts_with("fixpoint over the whole corpus: "))
        .unwrap_or_else(|| panic!("no timing line\n{out}"))
        .to_string();
    println!(
        "verify --fixpoint {}: {summary}; {timing}; {:.2} s for the whole command",
        extra.join(" "),
        elapsed.as_secs_f64()
    );
    (summary, timing)
}

/// ADR-021 B.4, B.5 (slice WS-B6.3): every method of every class of a fresh image recompiled in
/// the image, package by package as the callbacks of one `parallelCollect:` each, equals the
/// method `build` installed — under the parallel executor on its default workers (cores − 1,
/// the release gate's form) and under the reference executor, which report the same counts.
/// Minutes with a debug binary: run it in release (the module documentation's command).
#[test]
#[ignore = "the whole corpus: cargo test --release -p manytalk --test fixpoint -- --ignored --nocapture"]
fn the_whole_corpus_reaches_the_fixpoint() {
    let Some((corpus, image)) = kernel("whole-corpus", &[]) else {
        return;
    };
    let (parallel, parallel_timing) = whole_corpus(&corpus, &image, &["--parallel"]);
    assert!(
        parallel_timing.contains("under the parallel executor ("),
        "{parallel_timing}"
    );
    let (reference, reference_timing) = whole_corpus(&corpus, &image, &[]);
    assert!(
        reference_timing.contains("under the reference executor"),
        "{reference_timing}"
    );
    assert_eq!(parallel, reference);
}

#[test]
fn the_fixpoint_refuses_what_it_cannot_compare() {
    let Some((corpus, image)) = kernel("refusals", &[]) else {
        return;
    };
    // A package no class of the image belongs to compares nothing: exit 1.
    let output = manytalk(&[
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--fixpoint",
        "--package",
        "No-Such-Package",
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("fixpoint: 0 methods, 0 blocks, 0 differences"),
        "{}",
        stdout(&output)
    );
    assert!(
        stderr(&output).contains("no method of the image belongs"),
        "{}",
        stderr(&output)
    );
    // `--package` alone is a usage error, and `--parallel` is accepted.
    let output = manytalk(&[
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--package",
        "Kernel-Objects",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("--package needs --fixpoint"),
        "{}",
        stderr(&output)
    );
    let help = manytalk(&["help", "verify"]);
    assert!(stdout(&help).contains("--fixpoint"), "{}", stdout(&help));
    assert!(stdout(&help).contains("--package"), "{}", stdout(&help));
}

#[test]
fn an_image_without_sources_fails_at_once() {
    let Some((corpus, image)) = kernel("no-sources", &["--no-sources"]) else {
        return;
    };
    let output = manytalk(&[
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--fixpoint",
        "--package",
        "Kernel-Objects",
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("no sources"),
        "{}",
        stderr(&output)
    );
    assert!(
        !stdout(&output).contains("fixpoint:"),
        "{}",
        stdout(&output)
    );
}
