//! The frozen code region's prototype (ADR-033 stage C, the administrator's decision D133; slice
//! WS-Z5; the features `frozen` and `frozen-verify`, never shipped, never on Windows): a session's
//! load forms the region and reports it; under the region verifier a run under GC stress passes,
//! and each seeded defect of G.8 is caught by the verifier that names it.

#![cfg(all(feature = "frozen", not(windows)))]

mod common;

use std::path::{Path, PathBuf};

/// Builds the kernel image from `corpus/` into a scratch directory, or `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-frozen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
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

/// The doit every run evaluates: an ID observed on a region object (a method), work under GC
/// stress, a requested collection.
const DOIT: &str = "| a | (Object >> #yourself) objectId. \
    a := OrderedCollection new. 1 to: 3000 do: [ :i | a add: i printString ]. \
    RuntimeDiagnostics collectGarbage. a size";

/// Runs the doit with `env`, answering whether it succeeded and its standard output and error.
fn run(image: &Path, env: &[(&str, &str)]) -> (bool, String) {
    let mut command = common::manytalk_command();
    command.args(["run", "--image", image.to_str().unwrap(), "--eval", DOIT]);
    for (k, v) in env {
        command.env(k, v);
    }
    let out = command.output().expect("the manytalk binary runs");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The value of `key=` in the report's line.
fn field(text: &str, key: &str) -> Option<u64> {
    let line = text
        .lines()
        .find(|l| l.starts_with("frozen: region_words="))?;
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(&format!("{key}=")))
        .and_then(|v| v.parse().ok())
}

#[test]
fn a_sessions_load_forms_the_region_and_reports_it() {
    let Some(image) = kernel("report") else {
        return;
    };
    let (ok, text) = run(&image, &[("MANYTALK_FROZEN_REPORT", "stderr")]);
    assert!(ok, "{text}");
    assert!(text.contains("3000"), "the doit's answer: {text}");
    let words = field(&text, "region_words").expect("the report's line");
    assert!(
        words > 1_000_000,
        "the region holds most of the image: {text}"
    );
    assert!(field(&text, "outward_slots").unwrap() > 1_000, "{text}");
    assert!(field(&text, "traces").unwrap() >= 1, "{text}");
    // `MANYTALK_FROZEN=0`: a heap of one space, nothing to report.
    let (ok, text) = run(
        &image,
        &[
            ("MANYTALK_FROZEN_REPORT", "stderr"),
            ("MANYTALK_FROZEN", "0"),
        ],
    );
    assert!(ok, "{text}");
    assert!(text.contains("frozen: no region"), "{text}");
}

/// The review's M1 (ADR-033 stage C, G.2): with the region's words counted in the floor the first
/// collection after the load falls where a heap of one space puts it (`MANYTALK_FROZEN=0`, the
/// base's placement), within an allocation or two; under the semispace's own L earlier.
#[test]
fn the_first_collection_falls_where_the_base_puts_it() {
    let Some(image) = kernel("first") else {
        return;
    };
    let doit = "| var n c0 | c0 := RuntimeDiagnostics collections at: 1. n := 0. \
        [ (RuntimeDiagnostics collections at: 1) = c0 ] whileTrue: [ Array new: 1000. n := n + 1 ]. \
        n";
    let count = |env: &[(&str, &str)]| -> i64 {
        let mut command = common::manytalk_command();
        command.args(["run", "--image", image.to_str().unwrap(), "--eval", doit]);
        for (k, v) in env {
            command.env(k, v);
        }
        let out = command.output().expect("the manytalk binary runs");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .last()
            .unwrap_or_default()
            .trim()
            .parse()
            .expect("the doit answers a count")
    };
    let base = count(&[("MANYTALK_FROZEN", "0")]);
    let frozen = count(&[]);
    let own = count(&[("MANYTALK_FROZEN_FLOOR", "own")]);
    assert!(
        (frozen - base).abs() <= 2,
        "the first collection after {frozen} arrays of 1 000 slots, the base's after {base}"
    );
    assert!(
        own < base,
        "under its own L the first collection comes earlier: {own}, {base}"
    );
}

#[cfg(feature = "frozen-verify")]
#[test]
fn the_region_verifier_passes_a_run_under_gc_stress() {
    let Some(image) = kernel("stress") else {
        return;
    };
    let (ok, text) = run(
        &image,
        &[
            ("MANYTALK_GC_STRESS", "100"),
            ("MANYTALK_FROZEN_REPORT", "stderr"),
        ],
    );
    assert!(ok, "{text}");
    assert!(field(&text, "garbage_marks").unwrap() >= 1, "{text}");
}

#[cfg(feature = "frozen-verify")]
#[test]
fn every_seeded_defect_is_caught_by_its_verifier() {
    let Some(image) = kernel("defects") else {
        return;
    };
    for (defect, caught) in [
        ("store", "a store into"),
        ("outward", "outside the active semispace"),
        ("ids", "the IdTable"),
        ("symbols", "region Symbols"),
    ] {
        let (ok, text) = run(&image, &[("MANYTALK_FROZEN_DEFECT", defect)]);
        assert!(!ok, "the defect {defect} went unnoticed: {text}");
        assert!(
            text.contains(caught),
            "the defect {defect} caught by another check: {text}"
        );
    }
}
