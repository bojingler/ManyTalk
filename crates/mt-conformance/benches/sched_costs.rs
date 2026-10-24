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
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench sched_costs --
//! --runs 5` (`--quick` is the smoke run; `--only futures,contexts,publication,horizon`;
//! `--workers 1,2,4,8,15`; `--manytalk PATH`, `--image PATH`). The scaling rows of `futures-demo`
//! are medians of 3 whatever `--runs` says (ADR-018 G.5's method).

mod support;

use std::path::Path;

use support::image::{Cli, executor, flags, rounds, worker_counts, zeros};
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

/// The filters of the stage-6 soak's selection, read from `scripts/stage6-gate.sh`'s
/// `soak_filters=( … )` (the gate's own list, so the bench follows it).
fn soak_filters() -> Vec<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/stage6-gate.sh");
    let Ok(text) = std::fs::read_to_string(script) else {
        return Vec::new();
    };
    let Some(start) = text.find("soak_filters=(") else {
        return Vec::new();
    };
    let body = &text[start + "soak_filters=(".len()..];
    let body = &body[..body.find("\n)").unwrap_or(body.len())];
    let words = body
        .split_whitespace()
        .map(|w| w.trim_matches('\'').trim_matches('"').to_string());
    let mut filters = Vec::new();
    let mut take = false;
    for word in words {
        if take {
            filters.push(word);
            take = false;
        } else if word == "--filter" {
            take = true;
        }
    }
    filters
}

/// The statements that bind `selection`: the selection's test classes, sorted by name, each with
/// its selected selectors, `{ class. selectors }` — computed in the image as `manytalk test` names
/// a test, `Package.Class>>selector`, and matched by substring as its `--filter` does. The doit
/// declares `filters` and `selection`.
fn selection_statements(filters: &[String]) -> String {
    let literal = filters
        .iter()
        .map(|f| format!("'{}'", f.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "filters := #({literal}). \
         selection := (((TestCase allSubclasses reject: [ :c | c isAbstract ]) asArray sorted: [ :a :b | a name <= b name ]) \
             collect: [ :c | {{ c. (c testSelectors select: [ :s | | name | name := c package , '.' , c name , '>>' , s. \
                 filters anySatisfy: [ :f | name includesSubstring: f ] ]) asArray sorted: [ :a :b | a <= b ] }} ]) \
             select: [ :pair | (pair at: 2) notEmpty ]."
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
            match cli.try_run(&fl, &soak_class_doit(&filters, index, repeats)) {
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
}
