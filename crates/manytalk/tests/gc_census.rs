//! ADR-031 J.3's test of the census's first part (slice WS-P8.1a), end to end under the measuring
//! build: `cargo test -p manytalk --features gc-census --test gc_census`. The census is checked
//! against counts known by hand, not calibrated against what it predicts: rung 1's and rung 2's
//! samples (ADR-031 G.1, H row 2), since slice WS-P8.0b rung 3's (H row 3, a window of 100 slots)
//! and since slice WS-P8.0c rung 4's two forms (H row 4, real blocks; the kinds with their class,
//! `Context`, `BlockClosure` or `other`, and the allocations by class; since slice WS-P8.0d the
//! census's names of every class, its `cstore` and `calloc` lines; since slice WS-P8.0e rung 10's,
//! H row 10, churn over a retained heap of two pages, in the doit's frame and forked as `gc_costs`
//! measures it) run at two iteration counts, and the difference of the two
//! reports — which removes the constant part, the session's start and the doit's compilation —
//! must be exactly the hand count per iteration, read from the doit's disassembly and its callee
//! frames (ADR-031's notes of slice WS-P8.1a, where the count is derived instruction by
//! instruction). Neither count is high enough to collect, so the method cache is never emptied.
//! Since slice WS-R1P.1 the census counts the method lookups that fill the cache apart, with their
//! loads (ADR-032 A.1 item 1: a copy's layout decides which sends share an entry of the
//! direct-mapped cache, indexed by the selector's address): every rung is asserted exactly on the
//! counts of execution, its lookups per iteration reported, and rungs 1 and 2 have none.

#![cfg(feature = "gc-census")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A kernel image built by this binary, in a per-test directory: the process's id and a count of
/// the calls, since the tests run on threads of one process (slice WS-P8.0e: with a directory per
/// process, one test's `remove_dir_all` and build met another's run, "truncated image").
fn image() -> PathBuf {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let dir =
        std::env::temp_dir().join(format!("manytalk-gc-census-{}-{call}", std::process::id()));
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

/// Rung 4's form 4a (ADR-031 H row 4; the brief of slice WS-P8.0c, its runnable form: the block
/// named in a temporary of the loop's body, because the compiler inlines `[ … ] value`) at `n`
/// iterations of 32 bytes: a block created each iteration in the doit's own frame.
fn rung4a(n: u64) -> String {
    format!(
        "| iterations var buffer var checksum | iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | | step | buffer := ByteBuffer new: 32. \
         buffer at: 1 put: (i bitAnd: 255). \
         step := [ checksum := checksum + (buffer at: 1) ]. step value ]. \
         buffer := nil. checksum"
    )
}

/// Rung 4's form 4b at `n` iterations of 32 bytes: a frame entered each iteration (`add`'s) that
/// creates the block, the same runnable change inside `add`.
fn rung4b(n: u64) -> String {
    format!(
        "| iterations var buffer var checksum add | \
         add := [ :b | | step | step := [ checksum := checksum + (b at: 1) ]. step value ]. \
         iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | buffer := ByteBuffer new: 32. \
         buffer at: 1 put: (i bitAnd: 255). add value: buffer ]. \
         buffer := nil. checksum"
    )
}

/// Rung 3's window in the test: small, so that both counts fill it and the difference of the two
/// runs sees only stores over a reference (the brief of slice WS-P8.0b).
const RUNG3_WINDOW: u64 = 100;

/// Rung 10's retained heap in the test (the brief of slice WS-P8.0e): two pages of 1 000 Arrays of
/// 16 slots, built as `gc_costs`' grid C builds its `retained` heap, so `n` is 2 000 and every
/// store of the difference overwrites a reference.
const RUNG10_PAGES: u64 = 2;

/// Rung 10's sample (ADR-031 H row 10; the brief of slice WS-P8.0e) at `n` iterations of 32 bytes
/// over [`RUNG10_PAGES`] pages, in the doit's own frame: the retained heap, the setup's
/// collection, and each iteration one of the heap's Arrays replaced.
fn rung10(n: u64) -> String {
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: 16)."))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "| iterations var buffer var checksum pages | pages := Array new: {RUNG10_PAGES}. \
         1 to: {RUNG10_PAGES} do: [ :p | | page | page := Array new: 1000. \
         0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]. \
         RuntimeDiagnostics collectGarbage. iterations := {n}. checksum := 0. \
         1 to: iterations do: [ :i | | k | buffer := ByteBuffer new: 32. \
         k := i \\\\ {}. \
         (pages at: k // 1000 + 1) at: k \\\\ 1000 + 1 put: (Array basicNew: 16). \
         buffer at: 1 put: (i bitAnd: 255). checksum := checksum + (buffer at: 1) ]. \
         buffer := nil. pages size > 0 ifFalse: [ Error signal: 'ladder churn' ]. checksum",
        RUNG10_PAGES * 1_000
    )
}

/// Rung 10's runnable form as `gc_costs` measures it (the integrator's ruling of slice WS-P8.0e):
/// the whole sample in a forked `Task`, its answer crossing back as a String.
fn rung10_forked(n: u64) -> String {
    format!("(Task execute: [ {} printString ]) value", rung10(n))
}

/// The census's counters of one run of `doit`: the `totals` fields under their names, and every
/// `load`/`store`/`alloc` line's count under its text without the count; or with `named` the named
/// lines alone (slice WS-P8.0d), every `cstore`/`calloc` line's count under its text without the
/// count.
fn census_of(image: &Path, doit: &str, tag: &str, named: bool) -> HashMap<String, i64> {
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
            Some(&"totals") if !named => {
                for f in &fields[2..] {
                    let (k, v) = f.split_once('=').unwrap();
                    counts.insert(k.to_string(), v.parse().unwrap());
                }
            }
            Some(&("load" | "store" | "alloc")) if !named => {
                let (n, rest) = fields.split_last().unwrap();
                let n: i64 = n.strip_prefix("n=").unwrap().parse().unwrap();
                *counts.entry(rest[1..].join(" ")).or_insert(0) += n;
            }
            Some(&("cstore" | "calloc")) if named => {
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
    per_iteration_of(image, doit, tag, false)
}

/// [`per_iteration`] of [`census_of`]'s counters, the named lines alone with `named`.
fn per_iteration_of(
    image: &Path,
    doit: fn(u64) -> String,
    tag: &str,
    named: bool,
) -> HashMap<String, i64> {
    per_iteration_between(image, doit, tag, named, 1_000, 3_000)
}

/// [`per_iteration_of`] between `a` and `b` iterations. Rung 10 (slice WS-P8.0e) runs at 1 001 and
/// 3 001: its sample has the literal 1 000 (a page's size), with which `iterations := 1000` shares
/// one literal slot, so its doit's method would be a word smaller at 1 000 than at 3 000 (the
/// test's first run, 2026-11-11 09:21: one word and one store into the young `CompiledMethod`).
fn per_iteration_between(
    image: &Path,
    doit: fn(u64) -> String,
    tag: &str,
    named: bool,
    a: u64,
    b: u64,
) -> HashMap<String, i64> {
    let small = census_of(image, &doit(a), &format!("{tag}-{a}"), named);
    let large = census_of(image, &doit(b), &format!("{tag}-{b}"), named);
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

/// Whether a counter is a method lookup's (slice WS-R1P.1): the lookups that fill the method cache
/// and their loads, which the census counts apart from execution's (`mt_heap::gc_census`, "Method
/// lookups").
fn is_lookup(key: &str) -> bool {
    key == "lookups" || key == "lookuploads" || key.starts_with("load path=lookup ")
}

/// The census per iteration against the hand count, exactly, on execution's counters — the steps,
/// the loads and stores, the byte accesses and the allocations —; the method lookups per iteration
/// are reported and not asserted (slice WS-R1P.1; ADR-032 A.1 item 1): the method cache is
/// direct-mapped and indexed by the selector's address, so a copy's layout decides whether two of a
/// loop's sends share an entry and miss at every send, which the hand counts, assuming every send
/// hits, do not count. Answers the lookups' counters.
fn expect(d: &HashMap<String, i64>, tag: &str, wanted: &[(&str, i64)]) -> HashMap<String, i64> {
    let (lookups, execution): (HashMap<String, i64>, HashMap<String, i64>) = d
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .partition(|(k, _)| is_lookup(k));
    if !lookups.is_empty() {
        eprintln!("{tag}: method lookups per iteration (reported, not asserted): {lookups:?}");
    }
    let mut wanted: HashMap<String, i64> =
        wanted.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    wanted.retain(|_, v| *v != 0);
    assert_eq!(
        execution, wanted,
        "{tag}: the census per iteration (left) against the hand count (right)"
    );
    lookups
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
    let lookups1 = expect(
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
            // The buffer, by the class axis (slice WS-P8.0c).
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            // The doit's method: compiled for this run outside any step, young (no collection).
            (
                "load path=plain holder=runtime/young/runtime/other value=imm",
                5,
            ),
            (
                "load path=plain holder=runtime/young/runtime/other value=ref",
                5,
            ),
            // The image's three callee methods and the class objects.
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                15,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                6,
            ),
            // `ByteBuffer`'s sealed binding.
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
        ],
    );
    let r2 = per_iteration(&image, rung2, "rung2");
    let lookups2 = expect(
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
            // The buffer, by the class axis (slice WS-P8.0c).
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            // The doit's method, aged by the sample's collection.
            (
                "load path=plain holder=runtime/old/runtime/other value=imm",
                6,
            ),
            (
                "load path=plain holder=runtime/old/runtime/other value=ref",
                6,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                19,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                8,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=own/old/self/other value=ref vkind=own/young/self/other old=ref",
                1,
            ),
        ],
    );
    // Rungs 1 and 2 keep their exact totals: no method lookup per iteration (slice WS-R1P.1).
    assert!(
        lookups1.is_empty(),
        "rung 1: lookups per iteration {lookups1:?}"
    );
    assert!(
        lookups2.is_empty(),
        "rung 2: lookups per iteration {lookups2:?}"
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
            // The buffer, by the class axis (slice WS-P8.0c).
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            (
                "load path=plain holder=runtime/old/runtime/other value=imm",
                7,
            ),
            (
                "load path=plain holder=runtime/old/runtime/other value=ref",
                6,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                19,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                8,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=own/old/self/other value=ref vkind=own/young/self/other old=ref",
                1,
            ),
        ],
    );
}

/// Rung 4's two forms against their hand counts (ADR-031 J.3, H row 4; the slice's notes of
/// WS-P8.0c, written before the census ran them), per iteration, with the census's class axis.
/// The doit's frame is materialised in both runs (4a at its first iteration, 4b before the loop),
/// so every temporary of the loop is read and written in its heap `Context` (`blocks.rs`,
/// "Materialisation rules"), and no collection ages it: every holder made in the run is young.
///
/// 4a, 47 steps: the doit's 27 (rung 1's 26 with the block's five steps and the temporary's reset
/// in place of the sum's six), `new:` 4, `at:put:` 5, the block 7 (it reads `checksum` and
/// `buffer` one scope out and stores `checksum` there), `at:` 4. 52 loads: rung 1's 32 (the
/// literal `1` and `#at:` read from the block), eight from the `Context` (`i` three times, the
/// limit, `buffer`, `step`, and the block's `checksum` and `buffer`), the block literal, the
/// `value` send's two and `activate_block`'s nine (the closure's COMPILED_BLOCK, OUTER_CONTEXT
/// twice and RECEIVER; the block's NUM_ARGS, NUM_TEMPS, BYTECODES; the `Context`'s PROCESS and
/// HOME). Five stores a barrier sees, all into the doit's `Context`: `step := nil` over the last
/// closure, `buffer`, `step :=` the closure over `nil`, `checksum` and `i`. The closure's three
/// initialising stores. Two objects: the buffer (6 words), the closure (5).
///
/// 4b, 49 steps: the doit's 24, `new:` 4, `at:put:` 5, `add`'s block 5, the inner block 7, `at:`
/// 4. 67 loads: the doit frame's 42 (rung 1's literals, global and sends but `at:`, seven from the
/// doit's `Context`, the `value:` send's two and `activate_block`'s nine), `add`'s frame's 13 (the
/// block literal, `step` from its `Context`, the `value` send's two, `activate_block`'s nine), the
/// inner block's 12 (`checksum` two scopes out — the `OUTER` slot, then the slot —, `b`, the
/// literal, `at:`'s five and its callee's two, the store's `OUTER`). Five stores a barrier sees,
/// all into `Context`s: the doit's `buffer`, `checksum` and `i`, `add`'s `step` and its PC at the
/// return (`return_from_top` of a materialised frame). Fourteen initialising stores: `add`'s new
/// `Context` (nine named slots and its two temporaries) and the closure's three. Three objects:
/// the buffer, `add`'s `Context` (2 + 10 + 2 words) and the closure.
#[test]
fn the_census_reproduces_the_hand_counts_of_rung_four() {
    let image = image();
    let r4a = per_iteration(&image, rung4a, "rung4a");
    expect(
        &r4a,
        "rung 4a",
        &[
            ("steps", 47),
            ("loads", 52),
            ("refloads", 24),
            ("stores", 5),
            ("refstores", 3),
            ("initstores", 3),
            ("units", 2),
            ("objects", 2),
            ("words", 11),
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            ("alloc class=BlockClosure what=objects", 1),
            ("alloc class=BlockClosure what=words", 5),
            // The doit's method (4 / 6) and its block (3 / 2), compiled for this run.
            (
                "load path=plain holder=runtime/young/runtime/other value=imm",
                7,
            ),
            (
                "load path=plain holder=runtime/young/runtime/other value=ref",
                8,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                16,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                6,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "load path=plain holder=runtime/young/self/Context value=imm",
                5,
            ),
            (
                "load path=plain holder=runtime/young/self/Context value=ref",
                5,
            ),
            // The closures' COMPILED_BLOCK and OUTER_CONTEXT twice; their RECEIVER, `nil`, apart.
            (
                "load path=plain holder=own/young/self/BlockClosure value=ref",
                3,
            ),
            (
                "load path=plain holder=own/young/self/BlockClosure value=nil",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=nil vkind=- old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=ref vkind=own/young/self/other old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=ref vkind=own/young/self/BlockClosure old=nil",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=imm vkind=- old=imm",
                2,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/runtime/other old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/self/Context old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=nil vkind=- old=nil",
                1,
            ),
        ],
    );
    let r4b = per_iteration(&image, rung4b, "rung4b");
    expect(
        &r4b,
        "rung 4b",
        &[
            ("steps", 49),
            ("loads", 67),
            ("refloads", 36),
            ("stores", 5),
            ("refstores", 2),
            ("initstores", 14),
            ("units", 2),
            ("objects", 3),
            ("words", 25),
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            ("alloc class=BlockClosure what=objects", 1),
            ("alloc class=BlockClosure what=words", 5),
            ("alloc class=Context what=objects", 1),
            ("alloc class=Context what=words", 14),
            // The doit's method (4 / 5), `add`'s block (2 / 3) and the inner block (3 / 2).
            (
                "load path=plain holder=runtime/young/runtime/other value=imm",
                9,
            ),
            (
                "load path=plain holder=runtime/young/runtime/other value=ref",
                10,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                17,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                6,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "load path=plain holder=runtime/young/self/Context value=imm",
                5,
            ),
            (
                "load path=plain holder=runtime/young/self/Context value=ref",
                11,
            ),
            // The closures' COMPILED_BLOCK and OUTER_CONTEXT twice; their RECEIVER, `nil`, apart.
            (
                "load path=plain holder=own/young/self/BlockClosure value=ref",
                6,
            ),
            (
                "load path=plain holder=own/young/self/BlockClosure value=nil",
                2,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=ref vkind=own/young/self/other old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=imm vkind=- old=imm",
                3,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/Context value=ref vkind=own/young/self/BlockClosure old=nil",
                1,
            ),
            // `add`'s new `Context`: PROCESS and CODE, PC, FRAME_ID and GENERATION, RECEIVER and
            // `step`, CLOSURE, OUTER and HOME, `b`.
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=ref vkind=runtime/young/runtime/other old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=imm vkind=- old=nil",
                3,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=nil vkind=- old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=ref vkind=own/young/self/BlockClosure old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=ref vkind=runtime/young/self/Context old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/Context value=ref vkind=own/young/self/other old=nil",
                1,
            ),
            // The inner closure's.
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/runtime/other old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/self/Context old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=nil vkind=- old=nil",
                1,
            ),
        ],
    );
}

/// The census's names (slice WS-P8.0d; ADR-031 I.2, H row 11), read from its `cstore` and `calloc`
/// lines per iteration against the hand count, written before their first run: rung 2's one store
/// a barrier sees has an `Array` holder (its aged `holder`) and a `ByteBuffer` value over the last
/// buffer, and its one object is a `ByteBuffer` of six words; rung 4a's five go into the doit's
/// `Context`, young here (no collection) — `step := nil` over the last closure, `buffer` over the
/// last buffer, `step :=` the new `BlockClosure` over `nil`, `checksum` and `i` immediates over
/// immediates —, and the closure's three initialising stores into the `BlockClosure`: its
/// `CompiledBlock`, its outer `Context` and its `nil` receiver.
#[test]
fn the_census_names_every_class() {
    let image = image();
    let r2 = per_iteration_of(&image, rung2, "named-rung2", true);
    expect(
        &r2,
        "rung 2, named",
        &[
            (
                "cstore init=0 holder=Array age=old value=ByteBuffer old=ref",
                1,
            ),
            ("calloc class=ByteBuffer what=objects", 1),
            ("calloc class=ByteBuffer what=words", 6),
        ],
    );
    let r4a = per_iteration_of(&image, rung4a, "named-rung4a", true);
    expect(
        &r4a,
        "rung 4a, named",
        &[
            (
                "cstore init=0 holder=Context age=young value=nil old=ref",
                1,
            ),
            (
                "cstore init=0 holder=Context age=young value=ByteBuffer old=ref",
                1,
            ),
            (
                "cstore init=0 holder=Context age=young value=BlockClosure old=nil",
                1,
            ),
            (
                "cstore init=0 holder=Context age=young value=imm old=imm",
                2,
            ),
            (
                "cstore init=1 holder=BlockClosure age=young value=CompiledBlock old=nil",
                1,
            ),
            (
                "cstore init=1 holder=BlockClosure age=young value=Context old=nil",
                1,
            ),
            (
                "cstore init=1 holder=BlockClosure age=young value=nil old=nil",
                1,
            ),
            ("calloc class=ByteBuffer what=objects", 1),
            ("calloc class=ByteBuffer what=words", 6),
            ("calloc class=BlockClosure what=objects", 1),
            ("calloc class=BlockClosure what=words", 5),
        ],
    );
}

/// Rung 10 against its hand count (ADR-031 J.3, H row 10; the slice's notes of WS-P8.0e, written
/// before the census ran it), per iteration, in the doit's own frame and forked as `gc_costs`
/// measures it — the same counts in both: every temporary a stack slot, the code's literals those
/// of the doit's method or of the Task's block (both lowered with the doit, aged by the setup's
/// collection), the Task's process the running one. 71 steps: the frame's 49 (rung 1's 26, the
/// block-local `k`'s reset 2, `k := i \\ n` 4, the churn's statement 17) and the callees' 22
/// (rung 1's 13, `pages at:` 4, the page's `at:put:` 5; `basicNew:` answered by its primitive at
/// the send). 59 loads: the code's 11 / 9 (rung 1's 5 / 5, the literals `n`, 1000, 1, 1000, 1, 16,
/// the selectors `at:`, `basicNew:`, `at:put:` and `Array`'s binding), the image's 26 / 10 (rung
/// 1's 15 / 6; `at:` and `at:put:` 4 / 2 each — the class's CLASS_INDEX, the body's NUM_ARGS and
/// NUM_TEMPS, the inner send's CLASS_INDEX / BYTECODES, the inner selector —, `basicNew:` 3 / 0 —
/// `Array class`'s CLASS_INDEX at the send, `Array`'s CLASS_INDEX and KIND in the primitive), the
/// two sealed bindings' VALUE and the page read from `pages`. One store a barrier sees: into the
/// page (the process's own, old), the new Array (young) over the Array it replaces. Two objects,
/// the buffer (6 words) and the Array (18).
#[test]
fn the_census_reproduces_the_hand_count_of_rung_ten() {
    let image = image();
    let wanted: &[(&str, i64)] = &[
        ("steps", 71),
        ("loads", 59),
        ("refloads", 22),
        ("stores", 1),
        ("refstores", 1),
        ("initstores", 0),
        ("units", 2),
        ("objects", 2),
        ("words", 24),
        ("alloc class=other what=objects", 2),
        ("alloc class=other what=words", 24),
        (
            "load path=plain holder=runtime/old/runtime/other value=imm",
            11,
        ),
        (
            "load path=plain holder=runtime/old/runtime/other value=ref",
            9,
        ),
        (
            "load path=plain holder=runtime/old/before/other value=imm",
            26,
        ),
        (
            "load path=plain holder=runtime/old/before/other value=ref",
            10,
        ),
        (
            "load path=plain holder=immutable/old/before/other value=ref",
            2,
        ),
        ("load path=plain holder=own/old/self/other value=ref", 1),
        (
            "store path=plain init=0 holder=own/old/self/other value=ref vkind=own/young/self/other old=ref",
            1,
        ),
    ];
    let named: &[(&str, i64)] = &[
        ("cstore init=0 holder=Array age=old value=Array old=ref", 1),
        ("calloc class=ByteBuffer what=objects", 1),
        ("calloc class=ByteBuffer what=words", 6),
        ("calloc class=Array what=objects", 1),
        ("calloc class=Array what=words", 18),
    ];
    // 1 001 and 3 001 iterations: no iteration count equal to one of the sample's literals
    // ([`per_iteration_between`]).
    let (a, b) = (1_001, 3_001);
    let doit = per_iteration_between(&image, rung10, "rung10", false, a, b);
    expect(&doit, "rung 10, in the doit's frame", wanted);
    let forked = per_iteration_between(&image, rung10_forked, "rung10-forked", false, a, b);
    expect(&forked, "rung 10, forked", wanted);
    let forked_named =
        per_iteration_between(&image, rung10_forked, "named-rung10-forked", true, a, b);
    expect(&forked_named, "rung 10, forked, named", named);
}
