//! Low space, the almost-out-of-memory signal (ADR-032 E.11; the administrator's decision D200;
//! slice WS-LS1), on the built binary against a freshly built kernel image: E.11.8's forcing tests
//! of the levels with WS-K95's reproducer — 64 tasks each keeping 64 Arrays of 200 words and
//! replacing one per round —, its main process watching `RuntimeDiagnostics lowSpace` and
//! cancelling the tasks once the heap is critical. On main c52e00f6 every case fails: the image has
//! no `lowSpace` and the binary writes no line.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::OnceLock;

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// The kernel image, built once for this test binary; `None` without a corpus.
fn kernel() -> Option<&'static str> {
    static IMAGE: OnceLock<Option<String>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let corpus = corpus();
            if !corpus.is_dir() {
                println!("skipped: no corpus directory");
                return None;
            }
            let dir = std::env::temp_dir().join(format!("manytalk-low-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let image = dir.join("kernel.mtimage");
            if common::kernel_from_check(&image) {
                return Some(image.to_str().unwrap().to_string());
            }
            let image = image.to_str().unwrap().to_string();
            let built = manytalk(&["build", corpus.to_str().unwrap(), "-o", &image]);
            assert!(built.status.success(), "{}", stderr(&built));
            Some(image)
        })
        .as_deref()
}

/// WS-K95's reproducer for `rounds` rounds; answers `#(state enteredAt criticalAt episodes)`
/// once the heap is critical (the tasks then cancelled) or every task has ended.
fn reproducer(rounds: u32) -> String {
    format!(
        "| tasks r |
         tasks := (1 to: 64) collect: [ :t |
             Task execute: [ | keep |
                 keep := Array new: 64.
                 1 to: 64 do: [ :j | keep at: j put: (Array new: 200 withAll: j) ].
                 1 to: {rounds} do: [ :k | keep at: (k \\\\ 64) + 1 put: (Array new: 200 withAll: k) ].
                 0 ] ].
         [ (RuntimeDiagnostics lowSpace at: 1) == #critical
             or: [ (tasks select: [ :t | t observation isPending ]) isEmpty ] ]
             whileFalse: [ Processor yield ].
         tasks do: [ :t | t cancel ].
         r := RuntimeDiagnostics lowSpace.
         {{ r at: 1. r at: 13. r at: 14. r at: 3 }}"
    )
}

/// The room, in KiB beyond the image file's size, at which the reproducer's Arrays all fit and
/// leave less than 2 % of the bound free: 6550 to 6700 answer alike, for 0.9.1's image too. With
/// less some process runs out of memory, and where that is the main one the run ends without a
/// reading; with 6750 the heap is never critical. A bound in whole MiB, 24M until 0.9.1, came to
/// that as the image grew.
const FULL: u64 = 6600;

/// The room at which the reproducer stays below 3/4 of the bound (9216 does; 8192 reads 0.82).
const AMPLE: u64 = 10240;

/// `--heap-fixed`'s value that leaves `room` KiB beyond the image file's size, written as the
/// reporter writes it.
fn bound(room: u64) -> Option<String> {
    let image = std::fs::metadata(kernel()?)
        .expect("the kernel image")
        .len();
    let size = image.div_ceil(1024) + room;
    Some(if size.is_multiple_of(1024) {
        format!("{}M", size / 1024)
    } else {
        format!("{size}K")
    })
}

/// The reproducer's reading under `options`: the state at the end, the collection that entered
/// low space and the one that entered critical last (0 for none), the episodes, and standard
/// error.
fn levels(options: &[&str], rounds: u32) -> Option<(String, u64, u64, u64, String)> {
    let image = kernel()?;
    let program = reproducer(rounds);
    let mut args = vec!["run"];
    args.extend_from_slice(options);
    args.extend_from_slice(&["--image", image, "--eval", &program]);
    let output = manytalk(&args);
    let text = stderr(&output);
    assert!(!text.contains("panicked"), "{options:?}: {text}");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let line = stdout
        .lines()
        .rev()
        .find(|l| l.starts_with("#(#"))
        .unwrap_or_else(|| panic!("{options:?}: no reading in {stdout:?}; {text}"));
    let fields: Vec<&str> = line
        .trim_start_matches("#(#")
        .trim_end_matches(')')
        .split(' ')
        .collect();
    let n = |k: usize| fields[k].parse::<u64>().unwrap();
    Some((fields[0].to_string(), n(1), n(2), n(3), text))
}

/// The reporter's lines of a level in `text`.
fn lines(text: &str, level: &str) -> usize {
    text.lines()
        .filter(|l| l.starts_with(&format!("manytalk: {level}: ")))
        .count()
}

/// E.11.8 (WS-LS1): under `--reference` and a bound it fills, at seed 1, the reproducer enters low space
/// within its first 10 collections and critical within 40 (E.11.6's replay: the 5th and the
/// 24th; this build reads the 1st and the 6th), each reporter's line once.
#[test]
fn the_reproducer_in_a_full_heap_is_low_then_critical_each_line_once() {
    let Some(size) = bound(FULL) else {
        return;
    };
    let Some((state, low, critical, episodes, text)) = levels(
        &["--reference", "--seed", "1", "--heap-fixed", &size],
        20_000,
    ) else {
        return;
    };
    // The state read at the end may be low again — the tasks' cancellation frees their Arrays and
    // a collection meanwhile leaves 5 % free —: the entries are what the test reads.
    let _ = state;
    assert!((1..=10).contains(&low), "low at collection {low}");
    assert!(
        (low..=40).contains(&critical),
        "critical at collection {critical}"
    );
    assert_eq!(episodes, 1);
    assert_eq!(lines(&text, "low space"), 1, "{text}");
    assert_eq!(lines(&text, "critical"), 1, "{text}");
    assert!(
        text.contains("of the heap's bound live after a collection (")
            && text.contains(&format!("--heap-fixed {size}; ADR-032 E.11)")),
        "{text}"
    );
}

/// E.11.8 (WS-LS1; E.11.7's F1): under `--reference --low-latency` and the same bound the young
/// space's needed stops count toward the row, so the heap is critical within 100 global stops
/// (RV-K97's replay: the 58th, the 996th with the stops read as requested; this build the 72nd).
#[test]
fn the_reproducer_under_low_latency_is_critical_within_100_stops() {
    let Some(size) = bound(FULL) else {
        return;
    };
    let Some((state, _, critical, _, text)) = levels(
        &[
            "--reference",
            "--low-latency",
            "--seed",
            "1",
            "--heap-fixed",
            &size,
        ],
        20_000,
    ) else {
        return;
    };
    // As above: the entry into critical is the reading, not the state at the end.
    let _ = state;
    assert!(
        (1..=100).contains(&critical),
        "critical at collection {critical}: {text}"
    );
}

/// E.11.8 (WS-LS1): with ample room and at the default ceiling the reproducer never enters low
/// space, and no line is written.
#[test]
fn the_reproducer_with_room_and_at_the_default_never_is_low() {
    let Some(size) = bound(AMPLE) else {
        return;
    };
    for options in [
        &["--reference", "--seed", "1", "--heap-fixed", &size][..],
        &["--reference", "--seed", "1"][..],
    ] {
        let Some((state, low, _, episodes, text)) = levels(options, 500) else {
            return;
        };
        assert_eq!(
            (state.as_str(), low, episodes),
            ("normal", 0, 0),
            "{options:?}"
        );
        assert_eq!(
            lines(&text, "low space") + lines(&text, "critical"),
            0,
            "{text}"
        );
    }
}
