//! `manytalk verify <corpus> <image> --fixpoint --package Kernel-Objects` (ADR-021 B.4, slice
//! WS-B6.2; D2): the per-package bootstrap fixpoint over a fresh kernel image built by this debug
//! binary — every method of `Kernel-Objects` recompiled in the image by the in-image compiler and
//! compared slot by slot with the method `build` installed, `0 differences`, within the 60 s budget
//! of `scripts/check.sh` —, the refusals of the command (no `--package`, an unknown package, an
//! image without sources), and the whole run's wall time printed for the record.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;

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
    let mut args = vec![
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    let built = Command::new(env!("CARGO_BIN_EXE_manytalk"))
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

#[test]
fn the_fixpoint_refuses_what_it_cannot_compare() {
    let Some((corpus, image)) = kernel("refusals", &[]) else {
        return;
    };
    // The whole-corpus form is WS-B6.3's.
    let output = manytalk(&[
        "verify",
        corpus.to_str().unwrap(),
        image.to_str().unwrap(),
        "--fixpoint",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("not built yet"),
        "{}",
        stderr(&output)
    );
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
