//! The §34.4 baseline's scheduling categories on the kernel image (slice WS-P1.1; ADR-021 E.1,
//! E.4 h, E.5): "explicit scheduling overhead", "context establishment" and "result and failure
//! publication" of independent work, and the tag budget's horizon. Every program is Smalltalk,
//! run through the release `manytalk run` as `family_costs` runs ADR-018 G.5's; each doit times
//! itself with `SystemClock monotonicMillis` and checks its own result. The numbers are in
//! `benches/RESULTS.md`, "The §34.4 baseline, pass 1"; no target depends on them (E.3).
//!
//! Sections (`--only` picks them by name, a substring: `--only futures` runs both of the first two):
//!
//! - `futures-demo` (§34.4 "explicit scheduling overhead"): ADR-011's futures demo as the M2 exit
//!   ran it — K independent futures of about 10, 100 and 1 000 µs (L = 50, 500, 5 000 iterations;
//!   K = 100 000, 10 000, 1 000 in batches of 10 000, 10 000, 1 000) from one producer, against
//!   the same loops inline — under the reference executor and on 1, 2, 4, 8 and 15 workers
//!   (`--workers a,b,…`); medians of 3, the executors alternating run by run; µs of overhead per
//!   future, (futures − inline) / K, on the reference executor and one worker, and the speed-up
//!   over the inline loop.
//! - `futures-loops` (the same category): round trips one at a time — an actor request (`(ref
//!   request: #yourself) value`), `(Task execute: [ i ]) value`, `([ i ] future) value`, a
//!   `TaskScope run:` with one `fork:` and its `join`, and the forks of one scope with one `join`
//!   — against the bare block, under the reference executor and on 1 and 15 workers; µs per
//!   request, task, future, scope or fork.
//! - `contexts` (§34.4 "context establishment"): what the creator pays to establish a child's
//!   context, its loop timed while the children run on the other workers (4 workers): a future
//!   with no capture, through the primitive alone (`childCreate`), with an empty plan and with 1
//!   and 8 snapshot entries, with 8 captured immutable bindings; `asSafeCallable` construction; a
//!   turn's start (an actor receiving an empty message, the sender's loop and the turns
//!   pipelined); the forks of a scope with and without a read-only borrow (the grant's
//!   establishment and return, the scope joined); `TransferResult build:` (a region, its
//!   allocation domain, a unit); and the plans alone, which every `under:` builds in Smalltalk at
//!   the establishment (`#(a1) asCapturePlan asIndependentPlan`, eight names, a read-only borrow's
//!   `TaskScope plan:for:`). µs per establishment, and the capture, the plan, the boundary's
//!   validation and the wrapper around `childCreate` apart.
//! - `publication` (§34.4 "result and failure publication"): round trips on one worker — a
//!   future's result through `value` and `awaitOutcome`, a value result validated for repeated
//!   sharing, a transfer result and its claim, a failed future's typed reconstruction (`Error`, and
//!   `ConformancePayloadFailure` with a bounded sequence of 64 elements) and its failure as data
//!   (`awaitOutcome`). µs per round trip and per publication or export beyond the plain future's.
//! - `horizon` (E.4 h; D37, question 10): the tags `RuntimeDiagnostics tagBudget` counts issued by
//!   ADR-018 G.5's program (10 µs bodies, and a variant whose callbacks allocate one small object
//!   each, E.4 f's), by the futures demo (10 µs bodies), on 1 and 15 workers, and by one pass of
//!   the stage-6 soak's selection (`scripts/stage6-gate.sh`'s `soak_filters`, read from the
//!   script; one `manytalk run --workers 15` per test class, every selected test run as a `Task`
//!   of its own, one after the other, as `manytalk test` runs it in a process of its own); tags
//!   per second — over each operation's time, over the composition's own passes, and over the
//!   soak's own seconds per seed when `--soak-seconds-per-seed S` gives them (`manytalk test
//!   --parallel --seeds 1..N` with the gate's filters, timed apart) — and the horizon, hours of
//!   that workload before `ResourceExhausted` at admission. Gated on `RuntimeDiagnostics
//!   respondsTo: #tagBudget` (slice WS-A11.1).
//!
//! Slice WS-P1.2's sections (ADR-021 E.4 b, f; F.4):
//!
//! - `strings` (E.4 b): `String >> at:` and `size` in a character loop over Strings of 16, 1 024
//!   and 16 384 characters, ASCII and non-ASCII (`ä`, two bytes in UTF-8), on one worker; ns per
//!   call, and the rule's measure: the word-at-a-time prefix check's share of the ASCII loop at
//!   16 K — an `at:` there against one over 16 characters. Since slice WS-A11.3, which built the
//!   ASCII kind the rule adopted: each row says whether its String has the kind
//!   (`RuntimeDiagnostics isAscii:`, `–` for an image without it), two rows time a String ASCII
//!   but for its last character at 16 K (which never has the kind: the prefix-check path),
//!   `--build NAME=MANYTALK,IMAGE`, repeated, runs the section on several builds, the rows and
//!   the builds alternating run by run, with each build's share and a table against the first,
//!   and `--offsets N` runs every row with its String's bytes at N word offsets (a pad Array of 0
//!   to N − 1 slots allocated first), each row the median over them: a word-at-a-time scan's
//!   speed depends on where the bytes start in a cache line, which each build's image fixes.
//! - `subdivisions` (E.4 f): ADR-018 G.5's program with compute-only callbacks against callbacks
//!   that each allocate one small object (the default lease's fresh subdivision created under the
//!   authority tables' write lock — since slice WS-A11.5 taken from its worker's batch of reserved
//!   records), on 1 to 15 workers, medians of 3; each program's speed-up over its own inline loop,
//!   and the allocating callbacks' share of the compute-only speed-up. `--build
//!   NAME=MANYTALK,IMAGE`, repeated, runs the section on several builds, alternating them run by
//!   run (slice WS-A11.5: the rule's before and after).
//! - `classSide` (F.4; §4.9.2): the same datum read through a shared region's object (ADR-014's
//!   item 4) against the region-0 shared cells, the class-side forms of items 1 and 2
//!   (`ProcessLocal`, `DynamicBinding`, `WriteOnce`), a `SharedCache` lookup (item 3) and a
//!   `SharedDictionary` read, on one worker; ns per read beyond the loop's.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench sched_costs --
//! --runs 5` (`--quick` is the smoke run; `--only
//! futures,contexts,publication,horizon,strings,subdivisions,classSide`; `--workers 1,2,4,8,15`;
//! `--manytalk PATH`, `--image PATH`; `--build NAME=MANYTALK,IMAGE`, repeated, and `--offsets
//! N` for `strings`).
//! The scaling rows of `futures-demo` and `subdivisions` are medians of 3 whatever `--runs` says
//! (ADR-018 G.5's method).
//!
//! The JIT's arm (since 0.8; ADR-036 F; slice WS-J5a's review): the doits run through `manytalk
//! run` under the parallel executor run with the JIT, the default there, unless `MANYTALK_JIT`
//! says otherwise, and those under the reference executor interpreted; the header names the
//! setting (`support::jit_setting`). The §34.4 baseline reads both arms, `MANYTALK_JIT=on` and
//! `MANYTALK_JIT=off`; the sections before 0.8 ran interpreted.

mod support;

use std::path::PathBuf;

use support::image::{
    Cli, FRESH_TRACE, SOAK_CLASS_LIMIT, executor, flags, medians, rounds, selection_statements,
    soak_filters, worker_counts, zeros,
};
use support::{Args, Section, f1, f2};

// ------------------------------------------------------------------------------------------
// futures-demo: ADR-011's futures demo
// ------------------------------------------------------------------------------------------

/// ADR-011's futures demo (M2 exit measurements, verbatim but for K, B and L): K futures of L
/// iterations in batches of B against the same loops inline; answers `{ inline. futures }`.
fn futures_demo(l: u64, k: u64, b: u64) -> String {
    format!(
        "| k b l t0 inline t1 futures var total var fsum | k := {k}. b := {b}. l := {l}. \
         t0 := SystemClock monotonicMillis. total := 0. \
         1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. \
         inline := SystemClock monotonicMillis - t0. \
         t1 := SystemClock monotonicMillis. fsum := 0. \
         1 to: k by: b do: [ :start | | batch | \
             batch := (1 to: b) collect: [ :j | [ | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ] future ]. \
             batch do: [ :f | fsum := fsum + f value ] ]. \
         futures := SystemClock monotonicMillis - t1. \
         total = fsum ifFalse: [ Error signal: 'futures demo check' ]. \
         {{ inline. futures }}"
    )
}

/// The bodies of the futures demo: name, L, K, B.
const DEMO_BODIES: [(&str, u64, u64, u64); 3] = [
    ("10 µs", 50, 100_000, 10_000),
    ("100 µs", 500, 10_000, 10_000),
    ("1 ms", 5_000, 1_000, 1_000),
];

fn demo(cli: &Cli, args: &Args) {
    let s = Section::start(
        "explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through `manytalk run`",
    );
    let runs = if args.quick { 1 } else { 3 };
    let mut executors: Vec<Option<u32>> = vec![None];
    executors.extend(worker_counts(args, &[1, 2, 4, 8, 15]).into_iter().map(Some));
    println!(
        "| body | futures (batch) | executor | inline loop, ms | futures, ms | speed-up over the inline loop | µs of overhead per future, (futures − inline) / K |"
    );
    println!("|---|---:|---|---:|---:|---:|---:|");
    for &(name, l, k, b) in &DEMO_BODIES {
        let (k, b) = (args.scaled(k), args.scaled(b).min(args.scaled(k)));
        let doits: Vec<_> = executors
            .iter()
            .map(|&w| (flags(w, &[]), futures_demo(l, k, b)))
            .collect();
        let t = rounds(cli, runs, &doits);
        for (&w, r) in executors.iter().zip(&t) {
            let overhead = if matches!(w, None | Some(1)) {
                f2((r[1] - r[0]) * 1e3 / k as f64)
            } else {
                "-".into()
            };
            println!(
                "| {name} | {k} ({b}) | {} | {} | {} | {}× | {overhead} |",
                executor(w),
                f1(r[0]),
                f1(r[1]),
                f2(r[0] / r[1])
            );
        }
    }
    println!(
        "\nMedians of {runs}, the executors alternating run by run; L = 50, 500 and 5 000 iterations per body (about 0.2 µs each), the program of ADR-011's M2 exit measurements."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// futures-loops: round trips one at a time
// ------------------------------------------------------------------------------------------

/// A doit that runs `setup`, then `n` iterations of `each` (which may use `i`) timed, then
/// `teardown`; answers `{ ms }`.
fn timed_loop(n: u64, temps: &str, setup: &str, each: &str, teardown: &str) -> String {
    format!(
        "| n t0 e {temps} | n := {n}. {setup} \
         t0 := SystemClock monotonicMillis. \
         1 to: n do: [ :i | {each} ]. \
         e := SystemClock monotonicMillis - t0. {teardown} {{ e }}"
    )
}

/// The actor of the round trips: `ActorTestRecorder` (Kernel-Tests' fixture) without a log, whose
/// `yourself` reply is the actor's reference; its mailbox unbounded, so that one-way sends never
/// meet `MailboxFull`.
const ACTOR_SETUP: &str = "control := Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: 'sched-costs'; unbounded ]). \
     ref := control reference. (ref request: #yourself) value.";

fn loops(cli: &Cli, args: &Args) {
    let s = Section::start(
        "explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time, through `manytalk run`",
    );
    let n = args.scaled(50_000);
    let forks = args.scaled(20_000);
    let rows: Vec<(&str, u64, String)> = vec![
        (
            "the bare block, `[ i ] value`",
            n,
            timed_loop(n, "", "", "[ i ] value", ""),
        ),
        (
            "an actor request round trip, `(ref request: #yourself) value`",
            n,
            timed_loop(
                n,
                "control ref",
                ACTOR_SETUP,
                "(ref request: #yourself) value",
                "control close.",
            ),
        ),
        (
            "`(Task execute: [ i ]) value`",
            n,
            timed_loop(n, "", "", "(Task execute: [ i ]) value", ""),
        ),
        (
            "`([ i ] future) value`",
            n,
            timed_loop(n, "", "", "([ i ] future) value", ""),
        ),
        (
            "`TaskScope run:` with one `fork: [ i ]` and its `join`",
            n,
            timed_loop(
                n,
                "",
                "",
                "TaskScope run: [ :scope | scope fork: [ i ]. scope join ]",
                "",
            ),
        ),
        (
            "the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork)",
            forks,
            format!(
                "| n t0 e | n := {forks}. t0 := SystemClock monotonicMillis. \
                 TaskScope run: [ :scope | 1 to: n do: [ :i | scope fork: [ i ] ]. scope join ]. \
                 e := SystemClock monotonicMillis - t0. {{ e }}"
            ),
        ),
    ];
    println!(
        "| round trip | executor | iterations | ms | µs per iteration | added over the bare block, µs |"
    );
    println!("|---|---|---:|---:|---:|---:|");
    for w in [None, Some(1), Some(15)] {
        let doits: Vec<_> = rows
            .iter()
            .map(|(_, _, doit)| (flags(w, &[]), doit.clone()))
            .collect();
        let t = rounds(cli, args.runs, &doits);
        let bare = t[0][0] * 1e3 / n as f64;
        for ((name, iterations, _), r) in rows.iter().zip(&t) {
            let per = r[0] * 1e3 / *iterations as f64;
            println!(
                "| {name} | {} | {iterations} | {} | {} | {} |",
                executor(w),
                f1(r[0]),
                f2(per),
                f2(per - bare)
            );
        }
    }
    println!(
        "\nMedians of {}, the rows alternating run by run; the actor is Kernel-Tests' `ActorTestRecorder` without a log (its `yourself` reply is its reference), spawned and warmed outside the timed loop.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// contexts: what the creator pays to establish a child's context
// ------------------------------------------------------------------------------------------

/// A doit that establishes `n` children with `each` (an expression answering a Future, which may
/// use `i`) into an Array, the loop timed, then waits for all of them; answers `{ ms }`.
fn establishments(n: u64, temps: &str, setup: &str, each: &str) -> String {
    format!(
        "| n t0 e handles {temps} | n := {n}. handles := Array new: n. {setup} \
         t0 := SystemClock monotonicMillis. \
         1 to: n do: [ :i | handles at: i put: ({each}) ]. \
         e := SystemClock monotonicMillis - t0. \
         handles do: [ :f | f value ]. {{ e }}"
    )
}

/// `| var a1 … var aN |`'s names, and their initialisation `a1 := 1. …`.
fn cells(prefix: &str, count: usize) -> (String, String, String) {
    let names: Vec<String> = (1..=count).map(|k| format!("{prefix}{k}")).collect();
    let temps = names
        .iter()
        .map(|n| format!("var {n}"))
        .collect::<Vec<_>>()
        .join(" ");
    let init = names
        .iter()
        .map(|n| format!("{n} := 1."))
        .collect::<Vec<_>>()
        .join(" ");
    (temps, init, names.join(" "))
}

fn contexts(cli: &Cli, args: &Args) {
    let s = Section::start(
        "context establishment (§34.4): what the creator pays per child, its loop timed while the children run on the other workers, through `manytalk run` (4 workers)",
    );
    let n = args.scaled(20_000);
    let forks = args.scaled(10_000);
    let (one_temps, one_init, _) = cells("a", 1);
    let (eight_temps, eight_init, eight_names) = cells("a", 8);
    let eight_sum = (1..=8)
        .map(|k| format!("a{k}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let bindings: Vec<String> = (1..=8).map(|k| format!("x{k}")).collect();
    let binding_init = bindings
        .iter()
        .map(|b| format!("{b} := 1."))
        .collect::<Vec<_>>()
        .join(" ");
    let binding_sum = bindings.join(" + ");
    let scope_forks = |plan: &str| {
        format!(
            "| n t0 e region plan | n := {forks}. region := OwnedRegion create. \
             plan := BorrowRequest readOnly: region control wholeRegionFootprint. \
             t0 := SystemClock monotonicMillis. \
             TaskScope run: [ :scope | 1 to: n do: [ :i | scope fork: [ i ]{plan} ]. scope join ]. \
             e := SystemClock monotonicMillis - t0. {{ e }}"
        )
    };
    let rows: Vec<(&str, u64, String)> = vec![
        (
            "a future with no capture, `[ 7 ] future`",
            n,
            establishments(n, "", "", "[ 7 ] future"),
        ),
        (
            "the primitive alone, `privateSpawnUnder: #() transferTo: nil on: nil controlled: false` (`childCreate`)",
            n,
            establishments(
                n,
                "",
                "",
                "[ 7 ] privateSpawnUnder: #() transferTo: nil on: nil controlled: false",
            ),
        ),
        (
            "an empty plan, `[ 7 ] futureUnder: #()`",
            n,
            establishments(n, "", "", "[ 7 ] futureUnder: #()"),
        ),
        (
            "1 snapshot entry, `[ a1 ] futureUnder: #(a1)`",
            n,
            establishments(n, &one_temps, &one_init, "[ a1 ] futureUnder: #(a1)"),
        ),
        (
            "8 snapshot entries, `[ a1 + … + a8 ] futureUnder: #(a1 … a8)`",
            n,
            establishments(
                n,
                &eight_temps,
                &eight_init,
                &format!("[ {eight_sum} ] futureUnder: #({eight_names})"),
            ),
        ),
        (
            "8 captured immutable bindings, `[ x1 + … + x8 ] future`",
            n,
            establishments(
                n,
                &bindings.join(" "),
                &binding_init,
                &format!("[ {binding_sum} ] future"),
            ),
        ),
        (
            "`asSafeCallable` construction, `[ :x | x + i ] asSafeCallable` (one captured binding)",
            n,
            timed_loop(
                n,
                "handles",
                &format!("handles := Array new: {n}."),
                "handles at: i put: [ :x | x + i ] asSafeCallable",
                "",
            ),
        ),
        (
            "a turn's start: `ref send: #yourself` and the actor's turn, pipelined, the last request awaited (per message)",
            n,
            format!(
                "| n t0 e control ref | n := {n}. {ACTOR_SETUP} \
                 t0 := SystemClock monotonicMillis. \
                 1 to: n do: [ :i | ref send: #yourself ]. (ref request: #yourself) value. \
                 e := SystemClock monotonicMillis - t0. control close. {{ e }}"
            ),
        ),
        (
            "the forks of one scope, `scope fork: [ i ]`, joined (per fork)",
            forks,
            scope_forks(""),
        ),
        (
            "the same `under: (BorrowRequest readOnly: …)`, one read-only grant per fork, established and returned (per fork)",
            forks,
            scope_forks(" under: plan"),
        ),
        (
            "`TransferResult build: [ Array with: i ]`: a region, its allocation domain, a unit",
            n,
            timed_loop(
                n,
                "results",
                &format!("results := Array new: {n}."),
                "results at: i put: (TransferResult build: [ Array with: i ])",
                "",
            ),
        ),
        (
            "the plan alone, no child: `#(a1) asCapturePlan asIndependentPlan` (what `futureUnder: #(a1)` builds)",
            n,
            timed_loop(
                n,
                "plans",
                &format!("plans := Array new: {n}."),
                "plans at: i put: #(a1) asCapturePlan asIndependentPlan",
                "",
            ),
        ),
        (
            "the plan alone, eight names: `#(a1 … a8) asCapturePlan asIndependentPlan`",
            n,
            timed_loop(
                n,
                "plans",
                &format!("plans := Array new: {n}."),
                &format!("plans at: i put: #({eight_names}) asCapturePlan asIndependentPlan"),
                "",
            ),
        ),
        (
            "a read-only borrow's plan alone, `TaskScope plan: (BorrowRequest readOnly: …) for: #fork` (what `fork:under:` builds)",
            forks,
            format!(
                "| n t0 e region plan plans | n := {forks}. region := OwnedRegion create. \
                 plan := BorrowRequest readOnly: region control wholeRegionFootprint. plans := Array new: n. \
                 t0 := SystemClock monotonicMillis. \
                 1 to: n do: [ :i | plans at: i put: (TaskScope plan: plan for: #fork) ]. \
                 e := SystemClock monotonicMillis - t0. {{ e }}"
            ),
        ),
    ];
    let fl = flags(Some(4), &[]);
    let doits: Vec<_> = rows
        .iter()
        .map(|(_, _, doit)| (fl.clone(), doit.clone()))
        .collect();
    let t = rounds(cli, args.runs, &doits);
    let per: Vec<f64> = rows
        .iter()
        .zip(&t)
        .map(|((_, iterations, _), r)| r[0] * 1e3 / *iterations as f64)
        .collect();
    println!("| establishment | iterations | ms | µs per establishment |");
    println!("|---|---:|---:|---:|");
    for ((name, iterations, _), (r, p)) in rows.iter().zip(t.iter().zip(&per)) {
        println!("| {name} | {iterations} | {} | {} |", f1(r[0]), f2(*p));
    }
    println!(
        "\nApart, µs: the wrapper around `childCreate` (`future`'s send and its `#childAccepted` checkpoint) {}; an empty plan's resolution {}; the first snapshot entry {}, each further one {}; a captured immutable binding validated and copied {}; a read-only grant established and returned {}. The plans alone, built in Smalltalk at every establishment: one name {}, eight names {}, a read-only borrow's {} — of a future with one entry, {} beyond its plan; of a fork under the borrow, {} beyond its plan and the plain fork.",
        f2(per[0] - per[1]),
        f2(per[2] - per[0]),
        f2(per[3] - per[2]),
        f2((per[4] - per[3]) / 7.0),
        f2((per[5] - per[0]) / 8.0),
        f2(per[9] - per[8]),
        f2(per[11]),
        f2(per[12]),
        f2(per[13]),
        f2(per[3] - per[11]),
        f2(per[9] - per[8] - per[13])
    );
    println!(
        "\nMedians of {}, the rows alternating run by run, 4 workers: the creator's loop is timed, the children run on the other three meanwhile and are awaited afterwards (the scope's rows time the forks with their join).",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// publication: results and failures crossing back
// ------------------------------------------------------------------------------------------

fn publication(cli: &Cli, args: &Args) {
    let s = Section::start(
        "result and failure publication (§34.4): a child's result or failure observed, round trips through `manytalk run` (one worker)",
    );
    let n = args.scaled(20_000);
    let payload = zeros(64);
    let rows: Vec<(&str, String)> = vec![
        (
            "a SmallInteger result through `value`, `([ i ] future) value`",
            "([ i ] future) value".into(),
        ),
        (
            "the same through `awaitOutcome` (an Outcome as data)",
            "([ i ] future) awaitOutcome".into(),
        ),
        (
            "a value result validated for repeated sharing, `([ i -> 2 ] future) value`",
            "([ i -> 2 ] future) value".into(),
        ),
        (
            "a transfer result and its claim (`TransferResult build:`, escrow, `claim`)",
            "| r | r := TransferReceiver new. [ TransferResult build: [ Array with: i ] ] futureTransferTo: r. r claim".into(),
        ),
        (
            "a failed future's typed reconstruction, `Error signal:` handled around `value`",
            "[ ([ Error signal: 'publication' ] future) value ] on: Error do: [ :e | e return: i ]"
                .into(),
        ),
        (
            "the same failure as data, `awaitOutcome`",
            "([ Error signal: 'publication' ] future) awaitOutcome".into(),
        ),
        (
            "`ConformancePayloadFailure` with a bounded sequence of 64 elements, typed",
            format!(
                "[ ([ ConformancePayloadFailure new setPayload: 1 -> 2 reference: nil items: {payload}; signal: 'payload' ] future) value ] on: ConformancePayloadFailure do: [ :e | e return: i ]"
            ),
        ),
    ];
    let fl = flags(Some(1), &[]);
    let doits: Vec<_> = rows
        .iter()
        .map(|(_, each)| (fl.clone(), timed_loop(n, "", "", each, "")))
        .collect();
    let t = rounds(cli, args.runs, &doits);
    let base = t[0][0] * 1e3 / n as f64;
    println!(
        "| publication ({n} round trips) | ms | µs per round trip | added over the plain future's, µs |"
    );
    println!("|---|---:|---:|---:|");
    for ((name, _), r) in rows.iter().zip(&t) {
        let per = r[0] * 1e3 / n as f64;
        println!(
            "| {name} | {} | {} | {} |",
            f1(r[0]),
            f2(per),
            f2(per - base)
        );
    }
    println!(
        "\nMedians of {}, the rows alternating run by run, one parallel worker: each round trip creates the child, runs it, settles it — its result published, its failure encoded at its boundary — and observes the outcome.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// horizon: the tag budget (E.4 h)
// ------------------------------------------------------------------------------------------

/// The tag budget's fields after `before`: `{ issued. retired }` added since, and `{ credits.
/// remaining }` now (`RuntimeDiagnostics tagBudget`, ADR-021 E.4 h).
const BUDGET_DELTA: &str = "(b1 at: 1) - (b0 at: 1). (b1 at: 2) - (b0 at: 2). b1 at: 3. b1 at: 4";

/// ADR-018 G.5's program over `k` bodies of `l` iterations, its operation bracketed by two
/// readings of the tag budget; `allocating` makes every callback allocate one small object (E.4
/// f's variant). Answers `{ inline. elapsed. issued. retired. credits. remaining }`.
fn g5_budget(l: u64, k: u64, allocating: bool) -> String {
    let answer = if allocating {
        "(Array with: acc) first"
    } else {
        "acc"
    };
    format!(
        "| k l t0 inline t1 results elapsed var total b0 b1 | k := {k}. l := {l}. \
         t0 := SystemClock monotonicMillis. total := 0. \
         1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. \
         inline := SystemClock monotonicMillis - t0. \
         b0 := RuntimeDiagnostics tagBudget. t1 := SystemClock monotonicMillis. \
         results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {answer} ]. \
         elapsed := SystemClock monotonicMillis - t1. b1 := RuntimeDiagnostics tagBudget. \
         total = (results inject: 0 into: [ :a :b | a + b ]) ifFalse: [ Error signal: 'G.5 check' ]. \
         {{ inline. elapsed. {BUDGET_DELTA} }}"
    )
}

/// The futures demo with its futures bracketed by two readings of the tag budget; answers `{
/// inline. futures. issued. retired. credits. remaining }`.
fn demo_budget(l: u64, k: u64, b: u64) -> String {
    futures_demo(l, k, b)
        .replace(
            "t1 := SystemClock monotonicMillis. fsum := 0.",
            "b0 := RuntimeDiagnostics tagBudget. t1 := SystemClock monotonicMillis. fsum := 0.",
        )
        .replace(
            "futures := SystemClock monotonicMillis - t1.",
            "futures := SystemClock monotonicMillis - t1. b1 := RuntimeDiagnostics tagBudget.",
        )
        .replace("var total var fsum |", "var total var fsum b0 b1 |")
        .replace(
            "{ inline. futures }",
            &format!("{{ inline. futures. {BUDGET_DELTA} }}"),
        )
}

/// One `manytalk run` per test class of the selection (`index` among them): every selected test of
/// the class, `repeats` times, each as a `Task` of its own whose outcome is awaited as data (as
/// `manytalk test` runs a test in a process of its own, one after the other; the task answers
/// `true`, the test case being process-owned), the tag budget read around them; answers `{ issued.
/// retired. tests. classes. not succeeded. ms }`.
fn soak_class_doit(filters: &[String], index: usize, repeats: u64) -> String {
    format!(
        "| filters selection pair cls b0 b1 t0 var runs var bad | {} \
         pair := selection at: {index}. cls := pair at: 1. runs := 0. bad := 0. \
         b0 := RuntimeDiagnostics tagBudget. t0 := SystemClock monotonicMillis. \
         1 to: {repeats} do: [ :r | (pair at: 2) do: [ :s | \
             {FRESH_TRACE}\
             ((Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome) isSucceeded \
                 ifFalse: [ bad := bad + 1 ]. \
             runs := runs + 1 ] ]. \
         b1 := RuntimeDiagnostics tagBudget. \
         {{ (b1 at: 1) - (b0 at: 1). (b1 at: 2) - (b0 at: 2). runs. selection size. bad. \
             SystemClock monotonicMillis - t0 }}",
        selection_statements(filters)
    )
}

fn horizon(cli: &Cli, args: &Args) {
    let s = Section::start(
        "the tag budget's horizon (E.4 h): tags issued per second by G.5's program, the futures demo and the stage-6 soak's selection, through `manytalk run`",
    );
    if !cli.responds("tagBudget") {
        println!(
            "_`RuntimeDiagnostics tagBudget` is not in this image (slice WS-A11.1 builds it): nothing measured._"
        );
        s.end();
        return;
    }
    let k = args.scaled(100_000);
    let b = args.scaled(10_000).min(k);
    println!(
        "| workload | executor | operation, ms | tags issued | retired | tags per second | horizon at that rate, hours |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|");
    let mut remaining = f64::NAN;
    for w in [1u32, 15] {
        let doits = vec![
            (flags(Some(w), &[]), g5_budget(50, k, false)),
            (flags(Some(w), &[]), g5_budget(50, k, true)),
            (flags(Some(w), &[]), demo_budget(50, k, b)),
        ];
        let t = rounds(cli, args.runs, &doits);
        for (name, r) in [
            (
                "G.5's program, 10 µs bodies (compute-only callbacks)",
                &t[0],
            ),
            (
                "G.5's program, 10 µs bodies, each callback allocating one small object (E.4 f)",
                &t[1],
            ),
            ("the futures demo, 10 µs bodies", &t[2]),
        ] {
            remaining = r[5];
            let rate = r[2] / (r[1] / 1e3);
            println!(
                "| {name} | {} | {} | {} | {} | {} | {} |",
                executor(Some(w)),
                f1(r[1]),
                r[2],
                r[3],
                f1(rate),
                hours(remaining, rate)
            );
        }
    }
    // One pass of the stage-6 soak's selection, a class per run.
    let filters = soak_filters();
    if filters.is_empty() {
        println!("\n_The soak's filters were not found in scripts/stage6-gate.sh._");
    } else {
        let repeats = if args.quick { 1 } else { 3 };
        let fl = flags(Some(15), &[]);
        let classes = cli.run(
            &fl,
            &format!(
                "| filters selection | {} {{ selection size }}",
                selection_statements(&filters)
            ),
        )[0] as usize;
        let (mut issued, mut retired, mut tests, mut bad, mut ms) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut failed = Vec::new();
        for index in 1..=classes {
            let doit = soak_class_doit(&filters, index, repeats);
            match cli.try_run_within(&fl, &doit, SOAK_CLASS_LIMIT) {
                Ok(v) => {
                    issued += v[0];
                    retired += v[1];
                    tests += v[2];
                    bad += v[4];
                    ms += v[5];
                }
                Err(report) => failed.push(format!(
                    "class {index}: {}",
                    report.lines().next().unwrap_or("")
                )),
            }
        }
        let per_pass = issued / repeats as f64;
        let rate = issued / (ms / 1e3);
        println!(
            "\nThe stage-6 soak's selection ({} filters of scripts/stage6-gate.sh, {classes} test classes, {} tests per pass, {} of them not succeeding here: skips and the plain build's injection tests), {repeats} passes on 15 workers, one `manytalk run` per class: {} tags issued and {} retired per pass of the selection, that is per seed of the soak; the passes took {} s, {} tags per second (a horizon of {} hours at that rate).",
            filters.len(),
            tests / repeats as f64,
            bad / repeats as f64,
            f1(per_pass),
            f1(retired / repeats as f64),
            f1(ms / 1e3),
            f1(rate),
            hours(remaining, rate)
        );
        if let Some(seconds) = args
            .option("soak-seconds-per-seed")
            .and_then(|v| v.parse::<f64>().ok())
        {
            let rate = per_pass / seconds;
            println!(
                "At the soak's own {} s per seed (`--soak-seconds-per-seed`), {} tags per second: a horizon of {} hours.",
                f2(seconds),
                f1(rate),
                hours(remaining, rate)
            );
        }
        for line in &failed {
            println!("- _not counted: {line}_");
        }
    }
    println!(
        "\nMedians of {}, the three workloads alternating run by run; `RuntimeDiagnostics tagBudget` read around the operation: `{{ issued. retired. credits. remaining }}`; the horizon is `remaining` ({}) over the rate, in hours.",
        args.runs, remaining
    );
    s.end();
}

/// Hours until `remaining` tags are spent at `rate` per second; `-` for no consumption.
fn hours(remaining: f64, rate: f64) -> String {
    if rate > 0.0 && remaining.is_finite() {
        f1(remaining / rate / 3600.0)
    } else {
        "-".into()
    }
}

// ------------------------------------------------------------------------------------------
// strings: constant-time indexing of long strings (E.4 b)
// ------------------------------------------------------------------------------------------

/// A doit that builds a String of `n` characters with a `StringBuilder` — `n` copies of the
/// character `code` (a code point), or `n - 1` of them and then one `last` —, checks it, then
/// sends `op` (`at: i` or `size`) `calls` times in a character loop — `n` characters a pass,
/// `calls / n` passes — timed; answers `{ ms. kind }`: `kind` 1 when the String has the ASCII
/// kind of ADR-021 E.4 b (`RuntimeDiagnostics isAscii:`, slice WS-A11.3), 0 when it has not, 2
/// when the image has no such diagnostic (a build before the kind). The timed loop is slice
/// WS-P1.2's. With `offset` `Some(k)` an Array of `k` slots is allocated first, so that the
/// String's bytes start `k + 2` words further on: a word-at-a-time scan's speed depends on where
/// the bytes start in a cache line, which otherwise each build's image fixes (`--offsets`).
fn string_doit(
    n: u64,
    code: u32,
    last: Option<u32>,
    op: &str,
    calls: u64,
    offset: Option<u64>,
) -> String {
    let passes = (calls / n).max(1);
    let send = if op == "at:" { "s at: i" } else { "s size" };
    let (copies, end, tail) = match last {
        Some(last) => (
            n - 1,
            last,
            format!("b nextPut: (Character value: {last}). "),
        ),
        None => (n, code, String::new()),
    };
    let pad = match offset {
        Some(k) => format!("(Array new: {k}) size = {k} ifFalse: [ Error signal: 'pad' ]. "),
        None => String::new(),
    };
    format!(
        "| b s t0 e kind | {pad}b := StringBuilder new. 1 to: {copies} do: [ :i | b nextPut: (Character value: {code}) ]. {tail}\
         s := b contents. \
         ((s size = {n}) & ((s at: {n}) = (Character value: {end}))) ifFalse: [ Error signal: 'strings check' ]. \
         kind := (RuntimeDiagnostics respondsTo: #isAscii:) ifTrue: [ (RuntimeDiagnostics isAscii: s) ifTrue: [ 1 ] ifFalse: [ 0 ] ] ifFalse: [ 2 ]. \
         t0 := SystemClock monotonicMillis. \
         1 to: {passes} do: [ :r | 1 to: {n} do: [ :i | {send} ] ]. \
         e := SystemClock monotonicMillis - t0. {{ e. kind }}"
    )
}

/// The builds `strings` (slice WS-A11.3) and `subdivisions` (slice WS-A11.5) run on: `--build
/// NAME=MANYTALK,IMAGE`, repeated — each a release binary over its own image, as `tx_costs`' option
/// names them —, or this build alone.
fn named_builds(args: &Args, cli: &Cli) -> Vec<(String, Cli)> {
    let given: Vec<(String, Cli)> = args
        .options
        .iter()
        .filter(|(key, _)| key == "build")
        .filter_map(|(_, value)| {
            let (name, paths) = value.split_once('=')?;
            let (manytalk, image) = paths.split_once(',')?;
            Some((
                name.to_string(),
                Cli {
                    manytalk: PathBuf::from(manytalk),
                    image: PathBuf::from(image),
                },
            ))
        })
        .collect();
    if given.is_empty() {
        vec![(
            "this build".to_string(),
            Cli {
                manytalk: cli.manytalk.clone(),
                image: cli.image.clone(),
            },
        )]
    } else {
        given
    }
}

/// Per build, per doit, per value, the median of `runs` runs: one warm-up of every doit on every
/// build, then `runs` rounds, each running every doit on every build in turn — the builds
/// alternating run by run (ADR-021 E.2).
fn rounds_on(
    builds: &[(String, Cli)],
    runs: usize,
    doits: &[(Vec<String>, String)],
) -> Vec<Vec<Vec<f64>>> {
    for (flags, doit) in doits {
        for (_, cli) in builds {
            let _ = cli.run(flags, doit);
        }
    }
    let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); doits.len() * builds.len()];
    for _ in 0..runs {
        for (k, (flags, doit)) in doits.iter().enumerate() {
            for (b, (_, cli)) in builds.iter().enumerate() {
                samples[b * doits.len() + k].push(cli.run(flags, doit));
            }
        }
    }
    medians(&samples)
        .chunks(doits.len())
        .map(<[Vec<f64>]>::to_vec)
        .collect()
}

/// One row of `strings`: its label, the character's code point, the last character's (a String
/// ASCII but for its last character) or none, the send, the characters and the calls.
type StringRow = (&'static str, u32, Option<u32>, &'static str, u64, u64);

fn strings(cli: &Cli, args: &Args) {
    let s = Section::start(
        "constant-time indexing of long strings (E.4 b): `String >> at:` and `size` in a character loop over 16, 1 024 and 16 384 characters, ASCII and not, through `manytalk run` (one worker)",
    );
    let builds = named_builds(args, cli);
    if builds.len() > 1 {
        for (name, b) in &builds {
            println!(
                "- {name}: binary {}; image {}",
                b.manytalk.display(),
                b.image.display()
            );
        }
        println!();
    }
    // The calls each row times: a million where a call is O(1) or O(n / 8); fewer where the
    // decoding is O(n) per call, so that every row stays near a second. The last two rows (slice
    // WS-A11.3): a String ASCII but for its last character, which never has the ASCII kind, so
    // that its `at:` takes the word-at-a-time prefix check the kind leaves unchanged.
    let a = "ASCII (`a`)";
    let u = "non-ASCII (`ä`, two bytes)";
    let m = "ASCII but the last (`ä`)";
    let rows: Vec<StringRow> = vec![
        (a, 97, None, "at:", 16, 1 << 20),
        (a, 97, None, "at:", 1_024, 1 << 20),
        (a, 97, None, "at:", 16_384, 1 << 20),
        (u, 228, None, "at:", 16, 1 << 20),
        (u, 228, None, "at:", 1_024, 1 << 18),
        (u, 228, None, "at:", 16_384, 1 << 14),
        (a, 97, None, "size", 16, 1 << 20),
        (a, 97, None, "size", 1_024, 1 << 20),
        (a, 97, None, "size", 16_384, 1 << 17),
        (u, 228, None, "size", 16, 1 << 20),
        (u, 228, None, "size", 1_024, 1 << 16),
        (u, 228, None, "size", 16_384, 1 << 12),
        (m, 97, Some(228), "at:", 16_384, 1 << 20),
        (m, 97, Some(228), "size", 16_384, 1 << 12),
    ];
    let done = |n: u64, calls: u64| (args.scaled(calls).max(n) / n).max(1) * n;
    let fl = flags(Some(1), &[]);
    // `--offsets N` (slice WS-A11.3): every row at N offsets of its String — a pad Array of 0 to
    // N − 1 slots allocated first —, each row the median over them, since a scan's speed depends
    // on where the String's bytes start in a cache line, which each build's image fixes.
    let offsets: Vec<Option<u64>> = match args
        .option("offsets")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
    {
        Some(n) => (0..n).map(Some).collect(),
        None => vec![None],
    };
    let mut doits = Vec::new();
    for &(_, code, last, op, n, calls) in &rows {
        for &offset in &offsets {
            doits.push((
                fl.clone(),
                string_doit(n, code, last, op, args.scaled(calls).max(n), offset),
            ));
        }
    }
    let raw = rounds_on(&builds, args.runs, &doits);
    // Per build, per row: `{ ms. kind }`, the ms the median over the offsets.
    let t: Vec<Vec<Vec<f64>>> = raw
        .iter()
        .map(|on| {
            on.chunks(offsets.len())
                .map(|at| {
                    let mut ms: Vec<f64> = at.iter().map(|r| r[0]).collect();
                    vec![
                        support::median(&mut ms),
                        at[0].get(1).copied().unwrap_or(f64::NAN),
                    ]
                })
                .collect()
        })
        .collect();
    let per: Vec<Vec<f64>> = t
        .iter()
        .map(|on| {
            rows.iter()
                .zip(on)
                .map(|(&(_, _, _, _, n, calls), r)| r[0] * 1e6 / done(n, calls) as f64)
                .collect()
        })
        .collect();
    println!("| string | send | characters | calls | build | the ASCII kind | ms | ns per call |");
    println!("|---|---|---:|---:|---|---|---:|---:|");
    for (k, &(name, _, _, op, n, calls)) in rows.iter().enumerate() {
        for (b, (build, _)) in builds.iter().enumerate() {
            let kind = match t[b][k].get(1).map(|v| *v as i64) {
                Some(1) => "yes",
                Some(0) => "no",
                _ => "–",
            };
            println!(
                "| {name} | `{op}` | {n} | {} | {build} | {kind} | {} | {} |",
                done(n, calls),
                f1(t[b][k][0]),
                f1(per[b][k])
            );
        }
    }
    // E.4 (b)'s rule: the prefix check's share of the ASCII loop at 16 K — what an `at:` at 16 K
    // costs beyond one at 16 characters, whose prefix is at most two words — against the loop's
    // whole cost per character at 16 K; with the ASCII kind (slice WS-A11.3) at most 10 %.
    for ((build, _), per) in builds.iter().zip(&per) {
        let prefix = per[2] - per[0];
        println!(
            "\nE.4 (b), {build}: an ASCII `at:` costs {} ns in a loop over 16 characters and {} ns over 16 384, so the prefix check costs about {} ns a character at 16 K on average (index 8 K: 1 K words without the kind): **{} % of the ASCII loop at 16 K** (the rule adopts the ASCII mark above 10 %; after slice A11.3 it asks at most 10 %). A non-ASCII `at:` decodes its prefix: {} ns at 16 characters, {} at 1 024, {} at 16 384; `size`: ASCII {} / {} / {} ns, non-ASCII {} / {} / {} ns; a String ASCII but its last character at 16 384: `at:` {} ns, `size` {} ns.",
            f1(per[0]),
            f1(per[2]),
            f1(prefix),
            f1(prefix / per[2] * 100.0),
            f1(per[3]),
            f1(per[4]),
            f1(per[5]),
            f1(per[6]),
            f1(per[7]),
            f1(per[8]),
            f1(per[9]),
            f1(per[10]),
            f1(per[11]),
            f1(per[12]),
            f1(per[13])
        );
    }
    if offsets.len() > 1 {
        println!(
            "\nns per call by the String's offset (a pad Array of k slots first; `--offsets {}`):\n\n| string | send | characters | build | {} |",
            offsets.len(),
            (0..offsets.len())
                .map(|k| format!("k = {k}"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        println!("|---|---|---:|---|{}", "---:|".repeat(offsets.len()));
        for (k, &(name, _, _, op, n, calls)) in rows.iter().enumerate() {
            for (b, (build, _)) in builds.iter().enumerate() {
                let at: Vec<String> = raw[b][k * offsets.len()..(k + 1) * offsets.len()]
                    .iter()
                    .map(|r| f1(r[0] * 1e6 / done(n, calls) as f64))
                    .collect();
                println!("| {name} | `{op}` | {n} | {build} | {} |", at.join(" | "));
            }
        }
    }
    if builds.len() > 1 {
        println!(
            "\n| string | send | characters | {} |",
            builds[1..]
                .iter()
                .map(|(name, _)| format!("{name} against {}", builds[0].0))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        println!("|---|---|---:|{}", "---:|".repeat(builds.len() - 1));
        for (k, &(name, _, _, op, n, _)) in rows.iter().enumerate() {
            let changes: Vec<String> = (1..builds.len())
                .map(|b| format!("{:+.1} %", (per[b][k] / per[0][k] - 1.0) * 100.0))
                .collect();
            println!("| {name} | `{op}` | {n} | {} |", changes.join(" | "));
        }
    }
    println!(
        "\nMedians of {}, the rows and the builds alternating run by run, one parallel worker; every row's loop is `1 to: n do: [ :i | s at: i ]` (or `s size`) over a String built with `StringBuilder`, passes repeated to the calls given{}.",
        args.runs,
        if offsets.len() > 1 {
            format!(
                "; each row the median over {} offsets of its String",
                offsets.len()
            )
        } else {
            String::new()
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// subdivisions: fresh subdivisions and the tables' write lock (E.4 f)
// ------------------------------------------------------------------------------------------

/// ADR-018 G.5's program over `k` bodies of `l` iterations, each body answering `answer` (an
/// expression of `acc`): the inline loop and the operation timed; answers `{ inline. elapsed }`.
fn g5_bodies(l: u64, k: u64, answer: &str) -> String {
    format!(
        "| k l t0 inline t1 results elapsed var total | k := {k}. l := {l}. \
         t0 := SystemClock monotonicMillis. total := 0. \
         1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + {answer} ]. \
         inline := SystemClock monotonicMillis - t0. t1 := SystemClock monotonicMillis. \
         results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {answer} ]. \
         elapsed := SystemClock monotonicMillis - t1. \
         total = (results inject: 0 into: [ :a :b | a + b ]) ifFalse: [ Error signal: 'G.5 check' ]. \
         {{ inline. elapsed }}"
    )
}

fn subdivisions(cli: &Cli, args: &Args) {
    let s = Section::start(
        "fresh subdivisions and the tables' write lock (E.4 f): G.5's program with compute-only and with allocating callbacks, through `manytalk run`",
    );
    let runs = if args.quick { 1 } else { 3 };
    let k = args.scaled(100_000);
    let workers = worker_counts(args, &[1, 2, 4, 8, 15]);
    let builds = named_builds(args, cli);
    println!(
        "| workers | build | compute-only: inline, ms | elapsed, ms | speed-up | allocating: inline, ms | elapsed, ms | speed-up | allocating / compute-only speed-up |"
    );
    println!("|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    let mut last = vec![f64::NAN; builds.len()];
    for &w in &workers {
        let programs = [
            g5_bodies(50, k, "acc"),
            g5_bodies(50, k, "(Array with: acc) first"),
        ];
        let flags = flags(Some(w), &[]);
        // One warm-up of every program on every build, then `runs` rounds that run each build's
        // two programs in turn (slice WS-A11.5: the builds alternate run by run, E.2).
        for (_, build) in &builds {
            for program in &programs {
                let _ = build.run(&flags, program);
            }
        }
        let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); builds.len() * programs.len()];
        for _ in 0..runs {
            for (b, (_, build)) in builds.iter().enumerate() {
                for (p, program) in programs.iter().enumerate() {
                    samples[b * programs.len() + p].push(build.run(&flags, program));
                }
            }
        }
        let t = support::image::medians(&samples);
        for (b, (name, _)) in builds.iter().enumerate() {
            let (c, a) = (&t[b * 2], &t[b * 2 + 1]);
            let (compute, allocating) = (c[0] / c[1], a[0] / a[1]);
            last[b] = allocating / compute;
            println!(
                "| {w} | {name} | {} | {} | {}× | {} | {} | {}× | {} % |",
                f1(c[0]),
                f1(c[1]),
                f2(compute),
                f1(a[0]),
                f1(a[1]),
                f2(allocating),
                f1(last[b] * 100.0)
            );
        }
    }
    for (b, (name, build)) in builds.iter().enumerate() {
        println!(
            "\nE.4 (f)'s rule on {} workers, {name} ({}, {}): allocating callbacks reach **{} %** of compute-only callbacks' speed-up (the remedy is kept at 90 % or more).",
            workers.last().copied().unwrap_or(0),
            build.manytalk.display(),
            build.image.display(),
            f1(last[b] * 100.0)
        );
    }
    println!(
        "\nMedians of {runs} (ADR-018 G.5's method), the programs alternating run by run and the builds with them (`--build NAME=MANYTALK,IMAGE`, repeated; slice WS-A11.5); K = {k} bodies of L = 50 iterations (10 µs). An allocating body answers `(Array with: acc) first`: one small object, the callback's first allocation, which creates its default lease's fresh subdivision (ADR-018 A9.1, G.3) — under the authority tables' write lock before slice WS-A11.5, from its worker's batch of reserved records since —; its inline loop allocates the same object in the invoker's own region, so that each program's speed-up is over its own work."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// classSide: shared allocation for class-side objects against the other forms (F.4)
// ------------------------------------------------------------------------------------------

fn class_side(cli: &Cli, args: &Args) {
    let s = Section::start(
        "shared allocation for class-side objects (F.4; §4.9.2, ADR-014's item 4): a shared region's object against the class-side forms, a `SharedCache` and a `SharedDictionary`, the same datum read, through `manytalk run` (one worker)",
    );
    let n = args.scaled(1_000_000);
    // Every row reads the SmallInteger 42 n times through one form, held by the doit as a
    // constant would hold it on a class side; the region-0 forms through Kernel-Tests' fixtures
    // (`TransactionRegionZeroBindings`' `var` class variable, `TransactionRegionZeroClassSide`'s
    // class-side `var` slot), whose class method is the read's send.
    let read = |temps: &str, setup: &str, each: &str| {
        format!(
            "| t0 e var x {temps} | {setup} \
             t0 := SystemClock monotonicMillis. \
             1 to: {n} do: [ :i | x := {each} ]. \
             e := SystemClock monotonicMillis - t0. x = 42 ifFalse: [ Error signal: 'classSide check' ]. {{ e }}"
        )
    };
    let rows: Vec<(&str, String)> = vec![
        (
            "the loop with a constant read (a literal)",
            read("", "", "42"),
        ),
        (
            "a constant binding of the doit (a temporary)",
            read("k", "k := 42.", "k"),
        ),
        (
            "item 4: a slot of an object allocated in a shared region (§4.14.5), a shared access",
            read(
                "shared obj",
                "shared := SharedRegion create. obj := shared allocateDuring: [ Array with: 42 ].",
                "obj at: 1",
            ),
        ),
        (
            "a shared cell: a `var` class variable read by its class method (`TransactionRegionZeroBindings at: 1`)",
            read(
                "",
                "TransactionRegionZeroBindings at: 1 put: 42.",
                "TransactionRegionZeroBindings at: 1",
            ),
        ),
        (
            "a shared cell: a class-side `var` slot read by its class method (`TransactionRegionZeroClassSide at: 1`)",
            read(
                "",
                "TransactionRegionZeroClassSide at: 1 put: 42.",
                "TransactionRegionZeroClassSide at: 1",
            ),
        ),
        (
            "item 1: a process-local value (`ProcessLocal default: 42`, `value`)",
            read("local", "local := ProcessLocal default: 42.", "local value"),
        ),
        (
            "item 1: a dynamic binding's default (`DynamicBinding default: 42`, `value`)",
            read(
                "dynamic",
                "dynamic := DynamicBinding default: 42.",
                "dynamic value",
            ),
        ),
        (
            "item 2: a bound write-once cell (`WriteOnce rule: [ 42 ]`, `value`)",
            read(
                "once",
                "once := WriteOnce rule: [ 42 ]. once value.",
                "once value",
            ),
        ),
        (
            "item 3: a `SharedCache` lookup (`at: #datum ifAbsent:`)",
            read(
                "cache",
                "cache := SharedCache new: 64. cache at: #datum ifAbsentPut: [ 42 ].",
                "cache at: #datum ifAbsent: [ 0 ]",
            ),
        ),
        (
            "a `SharedDictionary` read (`at: #datum`)",
            read(
                "dict",
                "dict := SharedDictionary new. dict at: #datum put: 42.",
                "dict at: #datum",
            ),
        ),
    ];
    let fl = flags(Some(1), &[]);
    let doits: Vec<_> = rows
        .iter()
        .map(|(_, doit)| (fl.clone(), doit.clone()))
        .collect();
    let t = rounds(cli, args.runs, &doits);
    let floor = t[0][0] * 1e6 / n as f64;
    println!("| read of the datum ({n} per run) | ms | ns per read | beyond the loop's, ns |");
    println!("|---|---:|---:|---:|");
    for ((name, _), r) in rows.iter().zip(&t) {
        let per = r[0] * 1e6 / n as f64;
        println!(
            "| {name} | {} | {} | {} |",
            f1(r[0]),
            f1(per),
            f1(per - floor)
        );
    }
    let beyond = |k: usize| t[k][0] * 1e6 / n as f64 - floor;
    let best_other = [5, 6, 7, 8]
        .iter()
        .map(|&k| beyond(k))
        .fold(f64::INFINITY, f64::min);
    println!(
        "\nF.4: a shared region's object costs {} ns a read beyond the loop's, the cheapest of items 1–3 {} ns — {}× (adoption asks for at least 2× in favour of the shared region where a kernel class has such state; none has, F.3). Medians of {}, the rows alternating run by run.",
        f1(beyond(2)),
        f1(best_other),
        f2(best_other / beyond(2)),
        args.runs
    );
    s.end();
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-021 E.1: scheduling, context establishment, publication and the tag budget (mt-conformance bench `sched_costs`)",
        &args,
    );
    let Some(cli) = Cli::locate(&args, "sched-costs-kernel.mtimage") else {
        return;
    };
    println!(
        "- binary {}; image {}",
        cli.manytalk.display(),
        cli.image.display()
    );
    if !args.quick {
        // The image, if the bench has just built it, is a fresh file the system looks at.
        let (cpu, waited) = support::settle(60);
        println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
    }
    println!();
    if args.wants("futures-demo") {
        demo(&cli, &args);
    }
    if args.wants("futures-loops") {
        loops(&cli, &args);
    }
    if args.wants("contexts") {
        contexts(&cli, &args);
    }
    if args.wants("publication") {
        publication(&cli, &args);
    }
    if args.wants("horizon") {
        horizon(&cli, &args);
    }
    if args.wants("strings") {
        strings(&cli, &args);
    }
    if args.wants("subdivisions") {
        subdivisions(&cli, &args);
    }
    if args.wants("classSide") {
        class_side(&cli, &args);
    }
}
