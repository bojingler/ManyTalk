//! ADR-031 J.3's test of the census's first part (slice WS-P8.1a), end to end under the measuring
//! build: `cargo test -p manytalk --features gc-census --test gc_census`. The census is checked
//! against counts known by hand, not calibrated against what it predicts: rung 1's and rung 2's
//! samples (ADR-031 G.1, H row 2), since slice WS-P8.0b rung 3's (H row 3, a window of 100 slots)
//! and since slice WS-P8.0c rung 4's two forms (H row 4, real blocks; the kinds with their class,
//! `VariableEnvironment`, `BlockClosure` or `other`, and the allocations by class; since slice WS-P8.0d the
//! census's names of every class, its `cstore` and `calloc` lines; since slice WS-P8.0e rung 10's,
//! H row 10, churn over a retained heap of two pages, in the doit's frame and forked as `gc_costs`
//! measures it) run at two iteration counts, and the difference of the two
//! reports — which removes the constant part, the session's start and the doit's compilation —
//! must be exactly the hand count per iteration, read from the doit's disassembly and its callee
//! frames (ADR-031's notes of slice WS-P8.1a, where the count is derived instruction by
//! instruction). Neither count is high enough to collect, so the method cache is never emptied.
//! Since slice WS-R1P.1 the census counts the method lookups that fill the cache apart, with their
//! loads (ADR-032 A.1 item 1: a copy's layout decided which sends shared an entry of 0.6.0's
//! cache, direct-mapped by the selector's address; two ways by its identity hash since 0.7.0):
//! every rung is asserted exactly on the counts of execution, its lookups per iteration reported,
//! and rungs 1 and 2 have none.

#![cfg(feature = "gc-census")]

mod common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A kernel image built by this binary, in a per-test directory: the process's id and a count of
/// the calls, since the tests run on threads of one process (slice WS-P8.0e: with a directory per
/// process, one test's `remove_dir_all` and build met another's run, "truncated image").
fn image() -> PathBuf {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let dir = mt_scratch::directory(&format!("manytalk-gc-census-{call}"));
    let image = dir.join("kernel.mtimage");
    let built = common::manytalk_command()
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

/// The sends of rung 1's loop body per iteration: `ByteBuffer new:`, `at:put:`, `bitAnd:`, `at:` and
/// `+` — the bound of its method lookups per iteration (one per send at most: a cache
/// collision, never a storm).
const RUNG1_SENDS: i64 = 5;

/// The sends of rung 2's loop body per iteration: rung 1's five and the store's `at:put:` into the
/// holder — the bound of its method lookups per iteration, as rung 1's (D75; slice WS-MC1b).
const RUNG2_SENDS: i64 = 6;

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
    let out = common::manytalk_command()
        .args(["run", "--reference", "--image"])
        .args([image.to_str().unwrap(), "--eval", doit])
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
/// are reported and not asserted (slice WS-R1P.1; ADR-032 A.1 item 1): until 0.6.0 the method
/// cache was direct-mapped by the selector's address, so a copy's layout decided whether two of a
/// loop's sends shared an entry and missed at every send, which the hand counts, assuming every
/// send hits, do not count (two ways by the identity hash since 0.7.0). Answers the counters.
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
        "{tag}: the census per iteration (left) against the hand count (right). Where rungs 2, 3 and 10 load \
         a few immediates more of the image's, `Array` and `ByteBuffer` have come to one place of `PlainElements`' \
         table (rung 2's note)"
    );
    lookups
}

/// Rung 1 and rung 2 against their hand counts, per iteration: the steps, the slot loads by holder,
/// the one reference store of rung 2 into its aged holder over the previous buffer, the two byte
/// accesses, and one object of six words.
///
/// Counted anew on 2027-01-01, before the census ran, for slice WS-SP1: `at:` and `at:put:` have the
/// primitives `elementAt` and `elementAtPut`, which answer where the body would have sent `basicAt:`
/// or `basicAt:put:`.
///
/// *What one access lost.* Its body: `pushSelf`, `pushTemporary` once or twice, the send and
/// `returnMethod`, 4 steps of `at:` and 5 of `at:put:`. With it five loads, 3 of an immediate and 2 of a
/// reference: the activation's `NUM_ARGS`, `NUM_TEMPS` and `BYTECODES`, the inner selector from the
/// body's literals, and the class's `CLASS_INDEX` at the inner send. What stays is the outer send's:
/// the selector from the caller's literals and the class's `CLASS_INDEX`. The primitive loads no slot of
/// its own beside the element: whether the class has its own `basicAt:` is known after the first
/// access, by the class index in the receiver's header and the epoch, in the worker's table of 16
/// classes, where `Array` and `ByteBuffer` lie at two places. (Two classes at one place would look
/// each other up at every access, with the two `CLASS_INDEX` loads of two sends each time.)
///
/// *Rung 1*, 30 steps (39 before): the loop's 26 and `new:` 4 (`pushSelf`, `pushTemporary`, the send of
/// `basicNew:`, `returnMethod`). 22 loads (32 before):
/// - the doit's method 5 / 5 (immediates / references): the literals 32, 1, 255, 1, 1; `ByteBuffer`'s
///   binding and the selectors `new:`, `bitAnd:`, `at:put:`, `at:`;
/// - the image 9 / 2: `CLASS_INDEX` at the four sends of the loop; `new:`'s `NUM_ARGS` and `NUM_TEMPS` /
///   `BYTECODES`, its send's `CLASS_INDEX` / `basicNew:`, and the primitive's `CLASS_INDEX` and `KIND`;
/// - the binding's `VALUE`, a reference.
///
/// *Rung 2*, 35 steps (49 before): five more in the loop, `holder at: 1 put: buffer` and its `pop`, and
/// none in a callee. 25 loads (40 before): the literal 1 and the selector from the doit's method, and
/// `Array`'s `CLASS_INDEX`.
#[test]
fn the_census_reproduces_the_hand_counts_of_rungs_one_and_two() {
    let image = image();
    let r1 = per_iteration(&image, rung1, "rung1");
    let lookups1 = expect(
        &r1,
        "rung 1",
        &[
            ("steps", 30),
            ("loads", 22),
            ("refloads", 8),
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
            // The image's one callee method with a body, `new:`, and the class objects.
            (
                "load path=plain holder=runtime/old/before/other value=imm",
                9,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                2,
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
            ("steps", 35),
            ("loads", 25),
            ("refloads", 9),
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
                10,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                2,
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
    // Rung 1's method lookups are bounded, not forbidden (the integrator's ruling, 2026-11-20, in
    // line with D75: layout-dependent interpreter costs are reported, not chased). 0.6.0's method
    // cache was direct-mapped by (ClassIndex, selector oop address), so a change of the corpus's
    // layout could make two of the loop's sends share an entry and miss at every send: slice
    // WS-MC1a's corpus did, 2 lookups an iteration and 87 lookup loads. 0.7.0's two ways by the
    // identity hash keep two such sends; the bound stays. At most one lookup per send of the loop
    // is a collision; more would be a lookup storm.
    let lookups_per_iteration = lookups1.get("lookups").copied().unwrap_or(0);
    if lookups_per_iteration > 0 {
        eprintln!(
            "rung 1: {lookups_per_iteration} method lookups per iteration (reported, bounded by its {RUNG1_SENDS} sends): {lookups1:?}"
        );
    }
    assert!(
        lookups_per_iteration <= RUNG1_SENDS,
        "rung 1: {lookups_per_iteration} lookups per iteration, more than its {RUNG1_SENDS} sends: {lookups1:?}"
    );
    // Rung 2's lookups are bounded by its sends as rung 1's are (slice WS-MC1b, the integrator's
    // ruling for rung 1 of 2026-11-20 applied to rung 2, D75): slice WS-MC1b's corpus made two of
    // its sends share a cache entry, 2 lookups an iteration and 189 lookup loads; its other totals
    // stay exact (slice WS-R1P.1).
    let lookups_per_iteration = lookups2.get("lookups").copied().unwrap_or(0);
    if lookups_per_iteration > 0 {
        eprintln!(
            "rung 2: {lookups_per_iteration} method lookups per iteration (reported, bounded by its {RUNG2_SENDS} sends): {lookups2:?}"
        );
    }
    assert!(
        lookups_per_iteration <= RUNG2_SENDS,
        "rung 2: {lookups_per_iteration} lookups per iteration, more than its {RUNG2_SENDS} sends: {lookups2:?}"
    );
}

/// Rung 3 against its hand count (ADR-031 J.3; the slice's notes of WS-P8.0b, written before the
/// census ran it), per iteration: rung 2's counts with the index `(i \\ W) + 1` in place of the
/// literal `1` — four more steps in the doit's frame (`pushTemporary i`, `pushLiteral W`, the
/// special sends `\\` and `+`, both answered on SmallIntegers without a frame), one more load of
/// an immediate from the doit's method (`W`) —, and the one store into the window, aged as rung
/// 2's holder, over the buffer the slot held W iterations before: at 1 000 and 3 000 iterations
/// of a window of 100 slots every store of the difference overwrites a reference. Since slice WS-SP1
/// (rung 2's note) 39 steps and 26 loads, 53 and 41 before: rung 2's 35 and 25 with those four steps and
/// that one load.
#[test]
fn the_census_reproduces_the_hand_count_of_rung_three() {
    let image = image();
    let r3 = per_iteration(&image, rung3, "rung3");
    expect(
        &r3,
        "rung 3",
        &[
            ("steps", 39),
            ("loads", 26),
            ("refloads", 9),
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
                10,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                2,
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
/// so every temporary of the loop is read and written in its heap `VariableEnvironment` (`blocks.rs`,
/// "Materialisation rules"), and no collection ages it: every holder made in the run is young.
///
/// Counted anew for slice WS-SP1 (rung 2's note): in each form one `at:` and one `at:put:` lost their
/// bodies, 9 steps, and 6 loads of an immediate and 4 of a reference, all of them the image's.
///
/// And on 2027-01-02, again before the census ran, for runtime layout 18, whose environment has neither a
/// PC nor the closure, and a slot for the view that is not written when it is made. 4a has the same counts
/// with the other class. 4b has one store less, the PC at the return, and two initialising ones less; `add`'s
/// environment is two words shorter.
///
/// 4a, 38 steps (47 before): the doit's 27 (rung 1's 26 with the block's five steps and the temporary's
/// reset in place of the sum's six), `new:` 4, the block 7 (it reads `checksum` and
/// `buffer` one scope out and stores `checksum` there). 42 loads (52 before): rung 1's 22 (the
/// literal `1` and `#at:` read from the block), eight from the environment (`i` three times, the
/// limit, `buffer`, `step`, and the block's `checksum` and `buffer`), the block literal, the
/// `value` send's two and `activate_block`'s nine (the closure's COMPILED_BLOCK, OUTER_CONTEXT
/// twice and RECEIVER; the block's NUM_ARGS, NUM_TEMPS, BYTECODES; the environment's PROCESS and
/// HOME). Five stores a barrier sees, all into the doit's environment: `step := nil` over the last
/// closure, `buffer`, `step :=` the closure over `nil`, `checksum` and `i`. The closure's three
/// initialising stores. Two objects: the buffer (6 words), the closure (5).
///
/// 4b, 40 steps (49 before): the doit's 24, `new:` 4, `add`'s block 5, the inner block 7.
/// 57 loads (67 before): the doit frame's 37 (rung 1's literals, global and sends but `at:`, seven from the
/// doit's environment, the `value:` send's two and `activate_block`'s nine), `add`'s frame's 13 (the
/// block literal, `step` from its environment, the `value` send's two, `activate_block`'s nine), the
/// inner block's 7 (`checksum` two scopes out — the `OUTER` slot, then the slot —, `b`, the
/// literal, `at:`'s selector and `CLASS_INDEX`, the store's `OUTER`). Four stores a barrier sees (5
/// before), all into environments: the doit's `buffer`, `checksum` and `i`, and `add`'s `step`.
/// Twelve initialising stores (14 before): `add`'s new environment (seven named slots and its two
/// temporaries) and the closure's three. Three objects: the buffer, `add`'s environment (2 + 8 + 2
/// words, 14 before) and the closure.
#[test]
fn the_census_reproduces_the_hand_counts_of_rung_four() {
    let image = image();
    let r4a = per_iteration(&image, rung4a, "rung4a");
    expect(
        &r4a,
        "rung 4a",
        &[
            ("steps", 38),
            ("loads", 42),
            ("refloads", 20),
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
                10,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                2,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "load path=plain holder=runtime/young/self/VariableEnvironment value=imm",
                5,
            ),
            (
                "load path=plain holder=runtime/young/self/VariableEnvironment value=ref",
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
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=nil vkind=- old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=ref vkind=own/young/self/other old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=ref vkind=own/young/self/BlockClosure old=nil",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=imm vkind=- old=imm",
                2,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/runtime/other old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/self/VariableEnvironment old=nil",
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
            ("steps", 40),
            ("loads", 57),
            ("refloads", 32),
            ("stores", 4),
            ("refstores", 2),
            ("initstores", 12),
            ("units", 2),
            ("objects", 3),
            ("words", 23),
            ("alloc class=other what=objects", 1),
            ("alloc class=other what=words", 6),
            ("alloc class=BlockClosure what=objects", 1),
            ("alloc class=BlockClosure what=words", 5),
            ("alloc class=VariableEnvironment what=objects", 1),
            ("alloc class=VariableEnvironment what=words", 12),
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
                11,
            ),
            (
                "load path=plain holder=runtime/old/before/other value=ref",
                2,
            ),
            (
                "load path=plain holder=immutable/old/before/other value=ref",
                1,
            ),
            (
                "load path=plain holder=runtime/young/self/VariableEnvironment value=imm",
                5,
            ),
            (
                "load path=plain holder=runtime/young/self/VariableEnvironment value=ref",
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
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=ref vkind=own/young/self/other old=ref",
                1,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=imm vkind=- old=imm",
                2,
            ),
            (
                "store path=plain init=0 holder=runtime/young/self/VariableEnvironment value=ref vkind=own/young/self/BlockClosure old=nil",
                1,
            ),
            // `add`'s new environment: PROCESS and CODE, FRAME_ID and GENERATION, RECEIVER and `step`,
            // OUTER and HOME, `b`.
            (
                "store path=plain init=1 holder=runtime/young/self/VariableEnvironment value=ref vkind=runtime/young/runtime/other old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/VariableEnvironment value=imm vkind=- old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/VariableEnvironment value=nil vkind=- old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/VariableEnvironment value=ref vkind=runtime/young/self/VariableEnvironment old=nil",
                2,
            ),
            (
                "store path=plain init=1 holder=runtime/young/self/VariableEnvironment value=ref vkind=own/young/self/other old=nil",
                1,
            ),
            // The inner closure's.
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/runtime/other old=nil",
                1,
            ),
            (
                "store path=plain init=1 holder=own/young/self/BlockClosure value=ref vkind=runtime/young/self/VariableEnvironment old=nil",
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
/// environment, young here (no collection) — `step := nil` over the last closure, `buffer` over the
/// last buffer, `step :=` the new `BlockClosure` over `nil`, `checksum` and `i` immediates over
/// immediates —, and the closure's three initialising stores into the `BlockClosure`: its
/// `CompiledBlock`, its outer environment and its `nil` receiver.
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
                "cstore init=0 holder=VariableEnvironment age=young value=nil old=ref",
                1,
            ),
            (
                "cstore init=0 holder=VariableEnvironment age=young value=ByteBuffer old=ref",
                1,
            ),
            (
                "cstore init=0 holder=VariableEnvironment age=young value=BlockClosure old=nil",
                1,
            ),
            (
                "cstore init=0 holder=VariableEnvironment age=young value=imm old=imm",
                2,
            ),
            (
                "cstore init=1 holder=BlockClosure age=young value=CompiledBlock old=nil",
                1,
            ),
            (
                "cstore init=1 holder=BlockClosure age=young value=VariableEnvironment old=nil",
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
/// collection), the Task's process the running one. Counted anew for slice WS-SP1 (rung 2's note), whose
/// primitives answer both `at:` and both `at:put:`. 53 steps (71 before): the frame's 49 (rung 1's 26, the
/// block-local `k`'s reset 2, `k := i \\ n` 4, the churn's statement 17) and `new:` 4, the one callee
/// with a body (`basicNew:` was answered by its primitive already).
/// 39 loads (59 before): the code's 11 / 9 (rung 1's 5 / 5, the literals `n`, 1000, 1, 1000, 1, 16,
/// the selectors `at:`, `basicNew:`, `at:put:` and `Array`'s binding), the image's 14 / 2 (rung
/// 1's 9 / 2; `pages at:` and the page's `at:put:` 1 / 0 each, the class's CLASS_INDEX at the send;
/// `basicNew:` 3 / 0 —
/// `Array class`'s CLASS_INDEX at the send, `Array`'s CLASS_INDEX and KIND in the primitive), the
/// two sealed bindings' VALUE and the page read from `pages`. One store a barrier sees: into the
/// page (the process's own, old), the new Array (young) over the Array it replaces. Two objects,
/// the buffer (6 words) and the Array (18).
#[test]
fn the_census_reproduces_the_hand_count_of_rung_ten() {
    let image = image();
    let wanted: &[(&str, i64)] = &[
        ("steps", 53),
        ("loads", 39),
        ("refloads", 14),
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
            14,
        ),
        (
            "load path=plain holder=runtime/old/before/other value=ref",
            2,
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

/// What the census's zoning lines of one run say (slice WS-Z1; ADR-033 D.2;
/// `mt_heap::gc_census::zones`): the `zstore` lines' counts by their text without the count, and
/// every `interval` and `collection` line's fields, in order (the cause of a collection under
/// `cause`, 1 for `requested`, 0 for `threshold`; an interval's `n` under `n`, -1 for `end`).
struct Zoning {
    zstore: HashMap<String, i64>,
    intervals: Vec<HashMap<String, i64>>,
    collections: Vec<HashMap<String, i64>>,
}

/// One run of `doit` under the census with `env`, read for its zoning lines.
fn zoning_of(image: &Path, doit: &str, tag: &str, env: &[(&str, &str)]) -> Zoning {
    let file = image.with_file_name(format!("zoning-{tag}.txt"));
    let _ = std::fs::remove_file(&file);
    let mut command = common::manytalk_command();
    command
        .args(["run", "--reference", "--image"])
        .args([image.to_str().unwrap(), "--eval", doit])
        .env("MANYTALK_GC_CENSUS", &file);
    for (k, v) in env {
        command.env(k, v);
    }
    let out = command.output().expect("manytalk runs");
    assert!(out.status.success(), "{out:?}");
    let text = std::fs::read_to_string(&file).expect("the census's report");
    let mut z = Zoning {
        zstore: HashMap::new(),
        intervals: Vec::new(),
        collections: Vec::new(),
    };
    let fields_of = |fields: &[&str]| -> HashMap<String, i64> {
        fields
            .iter()
            .filter_map(|f| f.split_once('='))
            .map(|(k, v)| {
                let v = match v {
                    "requested" => 1,
                    "threshold" => 0,
                    "end" => -1,
                    v => v.parse().unwrap(),
                };
                (k.to_string(), v)
            })
            .collect()
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.get(1) {
            Some(&"zstore") => {
                let (n, rest) = fields.split_last().unwrap();
                let n: i64 = n.strip_prefix("n=").unwrap().parse().unwrap();
                *z.zstore.entry(rest[2..].join(" ")).or_insert(0) += n;
            }
            Some(&"interval") => z.intervals.push(fields_of(&fields[2..])),
            Some(&"collection") => z.collections.push(fields_of(&fields[2..])),
            _ => {}
        }
    }
    z
}

/// `b` less `a` for every key either map has, the keys that differ.
fn difference(a: &HashMap<String, i64>, b: &HashMap<String, i64>) -> HashMap<String, i64> {
    a.keys()
        .chain(b.keys())
        .filter_map(|k| {
            let d = b.get(k).copied().unwrap_or(0) - a.get(k).copied().unwrap_or(0);
            (d != 0).then(|| (k.clone(), d))
        })
        .collect()
}

/// The map of `pairs`, zeros left out.
fn wanted(pairs: &[(&str, i64)]) -> HashMap<String, i64> {
    pairs
        .iter()
        .filter(|(_, v)| *v != 0)
        .map(|(k, v)| (k.to_string(), *v))
        .collect()
}

/// The last interval's (`end`) fields of a run.
fn end_interval(z: &Zoning) -> &HashMap<String, i64> {
    let last = z.intervals.last().expect("the end interval");
    assert_eq!(last["n"], -1);
    last
}

/// Zoning's store lines and remembered sets on rungs 2 and 10 against the hand counts (slice
/// WS-Z1; ADR-033 D.2, B.3, B.4; written before the census ran them): rung 2's one store an
/// iteration goes from a young buffer (survived nothing) into the holder that the sample's
/// requested collection tenured ("2": the integrator's ruling of 2026-11-18, stage T's age) — no
/// image object, so stage I records nothing, and stage T's one-entry filter keeps one record of
/// the loop's stores into one small holder. Rung 10's goes into a page of 1 000 slots, a holder
/// over 256 slots whose every record names its slot: two words a record, 512 records a buffer of
/// 1 024 words, and at 3 001 iterations the fourth buffer filled overflows the worker's pool of
/// four (the integrator's ruling on question 4). The steps are the census's, 35 and 53 (slice WS-SP1).
#[test]
fn zoning_counts_the_stores_and_records_of_rungs_two_and_ten() {
    let image = image();
    let (a, b) = (
        zoning_of(&image, &rung2(1_000), "z-rung2-1000", &[]),
        zoning_of(&image, &rung2(3_000), "z-rung2-3000", &[]),
    );
    let per_iteration = |d: HashMap<String, i64>| -> HashMap<String, i64> {
        d.into_iter()
            .map(|(k, v)| {
                assert_eq!(v % 2_000, 0, "rung 2: {k} differs by {v}");
                (k, v / 2_000)
            })
            .collect()
    };
    assert_eq!(
        per_iteration(difference(&a.zstore, &b.zstore)),
        wanted(&[("init=0 holder=2 lab=0 value=0", 1)]),
        "rung 2: the zstore lines per iteration"
    );
    let interval = per_iteration(difference(end_interval(&a), end_interval(&b)));
    assert_eq!(
        interval,
        wanted(&[
            ("stores", 1),
            ("refstores", 1),
            ("steps", 35),
            ("yv_i", 1),
            ("yy_i", 1),
            ("yv_t", 1),
            ("oy_t", 1),
            ("filt_t", 1),
        ]),
        "rung 2: the end interval per iteration"
    );
    assert_eq!(
        end_interval(&b)["nobuf_t"],
        0,
        "the session's thread has a buffer"
    );
    let (a, b) = (
        zoning_of(&image, &rung10(1_001), "z-rung10-1001", &[]),
        zoning_of(&image, &rung10(3_001), "z-rung10-3001", &[]),
    );
    assert_eq!(
        difference(&a.zstore, &b.zstore),
        wanted(&[("init=0 holder=2 lab=0 value=0", 2_000)]),
        "rung 10: the zstore lines over 2 000 iterations"
    );
    assert_eq!(
        difference(end_interval(&a), end_interval(&b)),
        wanted(&[
            ("stores", 2_000),
            ("refstores", 2_000),
            ("steps", 2_000 * 53),
            ("yv_i", 2_000),
            ("yy_i", 2_000),
            ("yv_t", 2_000),
            ("oy_t", 2_000),
            ("rec_t", 2_000),
            ("words_t", 4_000),
            ("handins_t", 4),
            ("most_t", 4),
            ("over_t", 1),
            ("dist_t", 999),
            ("slots_t", 999),
        ]),
        "rung 10: the end interval over 2 000 iterations"
    );
}

/// The nursery knob and the collections' lines (slice WS-Z1; ADR-033 D.2, A.4, A.8): rung 3's
/// window of 100 slots under `MANYTALK_GC_NURSERY=1M` collects every 131 072 words carved inside
/// its loop, and at each such collection the first survivals are the window's 100 buffers of six
/// words, nothing survives a second time (the window and the doit's objects were tenured by the
/// requested collection; every earlier buffer was overwritten), the old objects are what that
/// request copied first, the image is the request's, and no garbage floats (the old window holds
/// exactly the buffers the collection copies). Each interval between two of them has one record
/// of stage T (the window, the one-entry filter dropping the rest) whose minor collection would
/// read the window's 100 slots, and none of stage I. The count was seen on the instrument's
/// smoke run before it was written (the slice's notes).
#[test]
fn zoning_counts_the_collections_under_the_nursery_knob() {
    let image = image();
    let z = zoning_of(
        &image,
        &rung3(100_000),
        "z-rung3-knob",
        &[("MANYTALK_GC_NURSERY", "1M")],
    );
    let requested: Vec<&HashMap<String, i64>> =
        z.collections.iter().filter(|c| c["cause"] == 1).collect();
    assert_eq!(requested.len(), 1, "the sample's one requested collection");
    let request = requested[0];
    let knob: Vec<(usize, &HashMap<String, i64>)> = z
        .collections
        .iter()
        .enumerate()
        .filter(|(_, c)| c["cause"] == 0)
        .collect();
    assert!(knob.len() >= 4, "{} knob collections", knob.len());
    for (_, c) in &knob {
        let (image_words, old) = (request["image"], request["first"]);
        let expected = wanted(&[
            ("cause", 0),
            ("first", 600),
            ("image", image_words),
            ("old", old),
            ("copied", image_words + old + 600),
            ("oldlive_t", image_words + old),
        ]);
        let mut got = (*c).clone();
        for k in ["n", "objects", "walked"] {
            got.remove(k);
        }
        got.retain(|_, v| *v != 0);
        assert_eq!(got, expected, "a knob collection: {c:?}");
    }
    // The intervals that a knob collection opens and another ends.
    for pair in knob.windows(2) {
        let ((i, _), (j, _)) = (pair[0], pair[1]);
        if j != i + 1 {
            continue;
        }
        let interval = z
            .intervals
            .iter()
            .find(|v| v["n"] == j as i64)
            .expect("the interval");
        let stores = interval["stores"];
        assert!(stores > 20_000, "{interval:?}");
        for (k, v) in [
            ("yv_t", stores),
            ("yy_t", 0),
            ("yv_i", stores),
            ("yy_i", stores),
            ("oy_t", stores),
            ("rec_t", 1),
            ("filt_t", stores - 1),
            ("dist_t", 1),
            ("slots_t", 100),
            ("oy_i", 0),
            ("rec_i", 0),
            ("nobuf_t", 0),
        ] {
            assert_eq!(interval[k], v, "{k} of {interval:?}");
        }
    }
}

/// Old weak objects and ephemerons with young referents, the floating garbage of the second trace
/// and the large young survivors (slice WS-Z1; ADR-033 D.2, C.2, A.9; written before the census
/// ran them): K holders, WeakArrays and Ephemerons tenured by a requested collection, then each
/// holder given a young buffer of six words, each WeakArray a young Array, each Ephemeron a young
/// value; the holders dropped and a second request. Seven against three: four more old weak
/// objects and four more old ephemerons with a young referent, and 24 more words floating (the
/// buffers, reached from dead old holders only; weak slots are no roots, and live ephemerons'
/// values are copied); stage I's counts unchanged, no image object being involved. And one young
/// Array of 80 000 slots against 70 000 surviving a request: 10 000 more words of large young
/// survivors (A.9: over 64 Ki words), all of them first survivals.
#[test]
fn zoning_counts_weak_objects_ephemerons_floating_garbage_and_large_survivors() {
    let image = image();
    let weak = |k: u64| {
        format!(
            "| var holders weaks ephs keys | holders := Array new: {k}. weaks := Array new: {k}. \
             ephs := Array new: {k}. keys := Array new: {k}. \
             1 to: {k} do: [ :j | holders at: j put: (Array new: 1). \
                 weaks at: j put: (WeakArray new: 1). keys at: j put: (Array new: 1). \
                 ephs at: j put: (Ephemeron key: (keys at: j) value: nil) ]. \
             RuntimeDiagnostics collectGarbage. \
             1 to: {k} do: [ :j | (holders at: j) at: 1 put: (ByteBuffer new: 32). \
                 (weaks at: j) at: 1 put: (Array new: 2). (ephs at: j) value: (Array new: 2) ]. \
             holders := nil. RuntimeDiagnostics collectGarbage. \
             ephs size + weaks size + keys size"
        )
    };
    let last = |z: &Zoning| z.collections.last().expect("a collection").clone();
    let (a, b) = (
        zoning_of(&image, &weak(3), "z-weak-3", &[]),
        zoning_of(&image, &weak(7), "z-weak-7", &[]),
    );
    let d = difference(&last(&a), &last(&b));
    for (k, v) in [
        ("weak_t", 4),
        ("eph_t", 4),
        ("floating_t", 24),
        ("weak_i", 0),
        ("eph_i", 0),
        ("floating_i", 0),
        ("large", 0),
    ] {
        assert_eq!(d.get(k).copied().unwrap_or(0), v, "{k}: {d:?}");
    }
    let big = |n: u64| {
        format!("| big | big := Array new: {n}. RuntimeDiagnostics collectGarbage. big size")
    };
    let (a, b) = (
        zoning_of(&image, &big(70_000), "z-big-70000", &[]),
        zoning_of(&image, &big(80_000), "z-big-80000", &[]),
    );
    let d = difference(&last(&a), &last(&b));
    for (k, v) in [("large", 10_000), ("first", 10_000), ("copied", 10_000)] {
        assert_eq!(d.get(k).copied().unwrap_or(0), v, "{k}: {d:?}");
    }
}
