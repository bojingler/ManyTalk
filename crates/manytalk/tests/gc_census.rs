//! ADR-031 J.3's test of the census's first part (slice WS-P8.1a), end to end under the measuring
//! build: `cargo test -p manytalk --features gc-census --test gc_census`. The census is checked
//! against counts known by hand, not calibrated against what it predicts: rung 1's and rung 2's
//! samples (ADR-031 G.1, H row 2) and, since slice WS-P8.0b, rung 3's (H row 3, a window of 100
//! slots) run at two iteration counts, and the difference of the two
//! reports — which removes the constant part, the session's start and the doit's compilation —
//! must be exactly the hand count per iteration, read from the doit's disassembly and its callee
//! frames (ADR-031's notes of slice WS-P8.1a, where the count is derived instruction by
//! instruction). Neither count is high enough to collect, so the method cache is never emptied.

#![cfg(feature = "gc-census")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A kernel image built by this binary, in a per-test directory.
fn image() -> PathBuf {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let dir = std::env::temp_dir().join(format!("manytalk-gc-census-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    let built = Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .output()
        .expect("manytalk runs");
    assert!(built.status.success(), "{built:?}");
    image
}

/// Rung 1's sample (ADR-031 G.1's runnable form) at `n` iterations of 32 bytes.
fn rung1(n: u64) -> String {
    format!(
        "| iterations var buffer var checksum | iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | buffer := ByteBuffer new: 32. \
         buffer at: 1 put: (i bitAnd: 255). checksum := checksum + (buffer at: 1) ]. \
         buffer := nil. checksum"
    )
}

/// Rung 2's sample (ADR-031 H row 2, its text as the brief fixes it) at `n` iterations.
fn rung2(n: u64) -> String {
    format!(
        "| iterations var buffer var checksum holder | holder := Array new: 1. \
         RuntimeDiagnostics collectGarbage. iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | buffer := ByteBuffer new: 32. holder at: 1 put: buffer. \
         buffer at: 1 put: (i bitAnd: 255). checksum := checksum + (buffer at: 1) ]. \
         buffer := nil. holder at: 1 put: nil. checksum"
    )
}

/// Rung 3's sample (ADR-031 H row 3; slice WS-P8.0b: the brief's text, `window` declared `var`,
/// its runnable form) at `n` iterations of 32 bytes over a window of [`RUNG3_WINDOW`] slots.
fn rung3(n: u64) -> String {
    format!(
        "| iterations var buffer var checksum var window | window := Array new: {RUNG3_WINDOW}. \
         RuntimeDiagnostics collectGarbage. iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | buffer := ByteBuffer new: 32. \
         window at: (i \\\\ {RUNG3_WINDOW}) + 1 put: buffer. \
         buffer at: 1 put: (i bitAnd: 255). checksum := checksum + (buffer at: 1) ]. \
         buffer := nil. window := nil. checksum"
    )
}

/// Rung 3's window in the test: small, so that both counts fill it and the difference of the two
/// runs sees only stores over a reference (the brief of slice WS-P8.0b).
const RUNG3_WINDOW: u64 = 100;

/// The census's counters of one run of `doit`: the `totals` fields under their names, and every
/// `load`/`store` line's count under its text without the count.
fn census(image: &Path, doit: &str, tag: &str) -> HashMap<String, i64> {
    let file = image.with_file_name(format!("census-{tag}.txt"));
    let _ = std::fs::remove_file(&file);
    let out = Command::new(env!("CARGO_BIN_EXE_manytalk"))
        .args(["run", "--image", image.to_str().unwrap(), "--eval", doit])
        .env("MANYTALK_GC_CENSUS", &file)
        .output()
        .expect("manytalk runs");
    assert!(out.status.success(), "{out:?}");
    let text = std::fs::read_to_string(&file).expect("the census's report");
    let mut counts = HashMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.get(1) {
            Some(&"totals") => {
                for f in &fields[2..] {
                    let (k, v) = f.split_once('=').unwrap();
                    counts.insert(k.to_string(), v.parse().unwrap());
                }
            }
            Some(&("load" | "store")) => {
                let (n, rest) = fields.split_last().unwrap();
                let n: i64 = n.strip_prefix("n=").unwrap().parse().unwrap();
                *counts.entry(rest[1..].join(" ")).or_insert(0) += n;
            }
            _ => {}
        }
    }
    counts
}

/// The per-iteration difference of the two runs' counters, for every counter either has.
fn per_iteration(image: &Path, doit: fn(u64) -> String, tag: &str) -> HashMap<String, i64> {
    let (a, b) = (1_000, 3_000);
    let small = census(image, &doit(a), &format!("{tag}-{a}"));
    let large = census(image, &doit(b), &format!("{tag}-{b}"));
    let mut d = HashMap::new();
    for k in small.keys().chain(large.keys()) {
        let diff = large.get(k).copied().unwrap_or(0) - small.get(k).copied().unwrap_or(0);
        assert_eq!(
            diff % (b - a) as i64,
            0,
            "{tag}: {k} differs by {diff}, no whole count per iteration"
        );
        if diff != 0 {
            d.insert(k.clone(), diff / (b - a) as i64);
        }
    }
    d
}

fn expect(d: &HashMap<String, i64>, tag: &str, wanted: &[(&str, i64)]) {
    let mut wanted: HashMap<String, i64> =
        wanted.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    wanted.retain(|_, v| *v != 0);
    assert_eq!(
        d, &wanted,
        "{tag}: the census per iteration (left) against the hand count (right)"
    );
}

/// Rung 1 and rung 2 against their hand counts, per iteration: the steps (39 and 49, G.2's count
/// and the five loop steps and five callee steps the store adds), the slot loads by holder — the
/// doit's method (its literals and selectors), the image's methods and class objects (the callees'
/// selectors, the classes' `CLASS_INDEX` at every send and `KIND` at `basicNew:`, each body
/// activation's `NUM_ARGS`, `NUM_TEMPS` and `BYTECODES`), the sealed binding's `VALUE` —, the one
/// reference store of rung 2 into its aged holder over the previous buffer, the two byte accesses,
/// and one object of six words.
#[test]
fn the_census_reproduces_the_hand_counts_of_rungs_one_and_two() {
    let image = image();
    let r1 = per_iteration(&image, rung1, "rung1");
    expect(
        &r1,
        "rung 1",
        &[
            ("steps", 39),
            ("loads", 32),
            ("refloads", 12),
            ("stores", 0),
            ("refstores", 0),
            ("initstores", 0),
            ("units", 2),
            ("objects", 1),
            ("words", 6),
            // The doit's method: compiled for this run outside any step, young (no collection).
            ("load path=plain holder=runtime/young/runtime value=imm", 5),
            ("load path=plain holder=runtime/young/runtime value=ref", 5),
            // The image's three callee methods and the class objects.
            ("load path=plain holder=runtime/old/before value=imm", 15),
            ("load path=plain holder=runtime/old/before value=ref", 6),
            // `ByteBuffer`'s sealed binding.
            ("load path=plain holder=immutable/old/before value=ref", 1),
        ],
    );
    let r2 = per_iteration(&image, rung2, "rung2");
    expect(
        &r2,
        "rung 2",
        &[
            ("steps", 49),
            ("loads", 40),
            ("refloads", 15),
            ("stores", 1),
            ("refstores", 1),
            ("initstores", 0),
            ("units", 2),
            ("objects", 1),
            ("words", 6),
            // The doit's method, aged by the sample's collection.
            ("load path=plain holder=runtime/old/runtime value=imm", 6),
            ("load path=plain holder=runtime/old/runtime value=ref", 6),
            ("load path=plain holder=runtime/old/before value=imm", 19),
            ("load path=plain holder=runtime/old/before value=ref", 8),
            ("load path=plain holder=immutable/old/before value=ref", 1),
            (
                "store path=plain init=0 holder=own/old/self value=ref vkind=own/young/self old=ref",
                1,
            ),
        ],
    );
}

/// Rung 3 against its hand count (ADR-031 J.3; the slice's notes of WS-P8.0b, written before the
/// census ran it), per iteration: rung 2's counts with the index `(i \\ W) + 1` in place of the
/// literal `1` — four more steps in the doit's frame (`pushTemporary i`, `pushLiteral W`, the
/// special sends `\\` and `+`, both answered on SmallIntegers without a frame), one more load of
/// an immediate from the doit's method (`W`) —, and the one store into the window, aged as rung
/// 2's holder, over the buffer the slot held W iterations before: at 1 000 and 3 000 iterations
/// of a window of 100 slots every store of the difference overwrites a reference.
#[test]
fn the_census_reproduces_the_hand_count_of_rung_three() {
    let image = image();
    let r3 = per_iteration(&image, rung3, "rung3");
    expect(
        &r3,
        "rung 3",
        &[
            ("steps", 53),
            ("loads", 41),
            ("refloads", 15),
            ("stores", 1),
            ("refstores", 1),
            ("initstores", 0),
            ("units", 2),
            ("objects", 1),
            ("words", 6),
            ("load path=plain holder=runtime/old/runtime value=imm", 7),
            ("load path=plain holder=runtime/old/runtime value=ref", 6),
            ("load path=plain holder=runtime/old/before value=imm", 19),
            ("load path=plain holder=runtime/old/before value=ref", 8),
            ("load path=plain holder=immutable/old/before value=ref", 1),
            (
                "store path=plain init=0 holder=own/old/self value=ref vkind=own/young/self old=ref",
                1,
            ),
        ],
    );
}
