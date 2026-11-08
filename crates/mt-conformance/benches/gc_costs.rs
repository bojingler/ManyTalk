//! The §34.4 baseline's "garbage collection" category (slice WS-P1.1; ADR-021 E.1, E.4 g; §29.1,
//! D31): the stop-the-world collector's pause against the live heap, the root set and the worker
//! count, and its frequency against the aggregate allocation rate. The numbers are in
//! `benches/RESULTS.md`, "The §34.4 baseline, pass 1"; E.4 (g)'s rule is P1.2's.
//!
//! Sections (`--only` picks them by name):
//!
//! - `heap` (`manytalk run`, 1, 4 and 15 workers): pauses over live heaps of 10 MB to 1 GB
//!   (`--sizes 10,100,1000`, MB) — a synthetic graph of small objects (Arrays of 16 slots, 144 bytes,
//!   in pages of 1 000) built and held by the invoking process —, R collections forced with
//!   `RuntimeDiagnostics collectGarbage` and timed by the doit's clock (the stop, the copy and the
//!   restart a mutator sees), and the runtime's own pause, the live words after the last and the
//!   roots it visited from `RuntimeDiagnostics collections` (A11.1's counters, `{ count.
//!   totalMillis. maxMillis. lastLiveWords. lastRootsVisited }`) where the image has them; ms of
//!   pause per MB live. The other workers are idle meanwhile, their roots lent (ADR-011's stop of
//!   16 allocating workers took 4.9 µs); the largest graph runs first, so that the section's
//!   closing reading does not meet the kernel reclaiming a gigabyte.
//! - `roots` (in-process, the kernel image booted as `tm_support::ExecSession` boots it, the
//!   reference executor, so that nothing runs between two evaluations): the root set grown to a
//!   burst's peak and released, one kind at a time in a fresh session — live children (futures
//!   parked on a gate), endpoints (pending `TransferReceiver`s), leases and their grants (the forks
//!   of a scope under a read-only borrow, parked), actors (idle, then closed) and explicit regions
//!   —: at the base, at the peak and after the release, the roots each of the four shared sources
//!   visits (`SharedTables::trace_roots`, `World::trace`, `Scheduler::trace_roots`,
//!   `Ledger::trace_roots`) and the µs each trace takes, timed apart with a counting visitor, and
//!   the collection's pause (`Heap::stats`); ms of pause per 10⁴ roots, and what the roots that
//!   follow a peak (ADR-011's note: the actor table's high-water mark, the regions map, the grant
//!   table's `by_lease`, the scheduler's slot shards) cost after the release.
//! - `rate` (`manytalk run`, 1 to 15 workers): collections per second against allocating callbacks
//!   (G.5's 10 µs bodies, each allocating 16 Arrays of 16 slots) and allocating futures (the futures
//!   demo's 10 µs bodies, the same allocation): collections counted around the operation, MB/s
//!   allocated by the bodies, collections per second per MB/s (that is, per MB), and the pauses'
//!   share of the operation where `RuntimeDiagnostics collections` is in the image.
//! - `serial` (`manytalk run`): the serial fraction the pauses make of ADR-018 G.5's run — its
//!   program unchanged, 10 µs bodies on 1, 4 and 15 workers and 1 and 100 µs bodies on 15 — from
//!   `RuntimeDiagnostics collections` (gated: slice WS-A11.1).
//! - `burst` (`manytalk run`; slice WS-P1.2, E.4 g): the first collection after G.5's operation
//!   inside one transaction — whose 100 000 members leave as many first chunks in the chunk table
//!   and positions in the parent's label list until the next collection (slice WS-A11.2's notes)
//!   — and outside, on 1 and 15 workers: its pause against the next collection's, the residue the
//!   burst left and its share of the first pause.
//! - `soak` (`manytalk run`; slice WS-P1.2, E.4 g): the pauses' share of the stage-6 soak's
//!   selection — `scripts/stage6-gate.sh`'s soak filters, one `manytalk run --workers 15` per test
//!   class, every selected test once as a `Task` of its own (as `sched_costs`' horizon composes
//!   it), `RuntimeDiagnostics collections` read around each class's tests. Since slice WS-P5.1
//!   (ADR-027 C.5) a class's run that spends the step budget — 200 million steps, which a class's
//!   tests share, where `manytalk test` gives each test its own — is followed by its tests, each in
//!   a run of its own, so that the pass counts every selected test; the table names how many ran
//!   apart. Since slice WS-K12 (ADR-028 O.4 item 3) `run`'s budget counts the doit's own steps,
//!   not every step its worker runs, so the tests' `Task`s spend none of it and a class's run ends
//!   at it only where the doit's own steps do; before it, the worker's count ended such runs.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench gc_costs --
//! --runs 5` (`--quick` is the smoke run; `--only heap,roots,rate,serial,burst,soak`; `--sizes 10,100,1000`;
//! `--workers 1,2,4,8,15` for `rate`; `--manytalk PATH`, `--image PATH`). The scaling rows of
//! `rate` are medians of 3 whatever `--runs` says (ADR-018 G.5's method).

mod support;
#[path = "../tests/tm_support/mod.rs"]
mod tm_support;

use std::hint::black_box;
use std::time::Instant;

use mt_core::Oop;
use support::image::{
    Cli, SoakRun, executor, flags, rounds, selection_statements, soak_filters, soak_pass,
    worker_counts,
};
use support::{Args, Section, f1, f2, f3, median};
use tm_support::{ExecSession, Executors};

/// The slots of one small object of the synthetic graphs and of the allocating bodies: an Array of
/// 16 slots. Smaller ones would put 1 GB of them — 13 million of 8 slots — beyond `manytalk run`'s
/// step budget, the doit's own 200 million steps (about 16 steps per object built, all of them the
/// doit's: ADR-028 O.4 item 3's count changes nothing here).
const LEAF_SLOTS: u64 = 16;

/// Bytes of one small object of the synthetic graphs: an Array of [`LEAF_SLOTS`] slots and two
/// header words (`mt_heap::HEADER_WORDS`), 144 bytes.
const OBJECT_BYTES: u64 = (mt_heap::HEADER_WORDS as u64 + LEAF_SLOTS) * 8;

/// The temporaries and expressions that read `RuntimeDiagnostics collections` into `c0` / `c1`
/// around a measurement, and the Array elements they answer — `{ collections. pause µs.
/// lastLiveWords. lastRootsVisited }` — or −1 for each where the image lacks the counters (no
/// temporaries then: a plain temporary never assigned is a compile error, ADR-012 §2).
fn counters(has: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if has {
        (
            "c0 c1",
            "c0 := RuntimeDiagnostics collections.",
            "c1 := RuntimeDiagnostics collections.",
            "(c1 at: 1) - (c0 at: 1). (((c1 at: 2) - (c0 at: 2)) * 1000) rounded. c1 at: 4. c1 at: 5",
        )
    } else {
        ("", "", "", "-1. -1. -1. -1")
    }
}

// ------------------------------------------------------------------------------------------
// heap: pauses over live heaps
// ------------------------------------------------------------------------------------------

/// A doit that builds `pages` pages of 1 000 small objects held by the invoking process, forces
/// one collection to settle them, then `r` collections timed; answers `{ wall ms. objects.
/// collections. pause µs. lastLiveWords. lastRootsVisited }`. The page's loop is unrolled eight
/// times and allocates with `basicNew:` (a primitive send, no method of its own), so that 1 GB of
/// objects — 7.3 million of [`LEAF_SLOTS`] slots, about 16 steps each — stays within `manytalk
/// run`'s step budget (200 million of the doit's own steps).
fn heap_doit(pages: u64, r: u64, has: bool) -> String {
    let (temps, before, after, answer) = counters(has);
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: {LEAF_SLOTS})."))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "| pages t0 wall {temps} | pages := Array new: {pages}. \
         1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
             0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]. \
         RuntimeDiagnostics collectGarbage. {before} \
         t0 := SystemClock monotonicMillis. \
         1 to: {r} do: [ :k | RuntimeDiagnostics collectGarbage ]. \
         wall := SystemClock monotonicMillis - t0. {after} \
         ((pages at: {pages}) at: 1000) size = {LEAF_SLOTS} ifFalse: [ Error signal: 'heap check' ]. \
         {{ wall. {pages} * 1000. {answer} }}"
    )
}

fn heap(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): pauses over live heaps of small objects held by the invoker, through `manytalk run`",
    );
    let mut sizes: Vec<u64> = args
        .option("sizes")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| vec![10, 100, 1_000]);
    // The largest graph first: the exit of a process that held a gigabyte keeps the kernel busy
    // for a moment, which the section's closing reading would otherwise take for interference.
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let mut lines: Vec<(u64, String)> = Vec::new();
    for &mb in &sizes {
        let objects = mb * (1 << 20) / OBJECT_BYTES;
        let pages = args.scaled(objects.div_ceil(1_000)).max(1);
        let r = match mb {
            0..=30 => 20,
            31..=300 => 10,
            _ => 5,
        };
        let doits: Vec<_> = [1u32, 4, 15]
            .iter()
            .map(|&w| (flags(Some(w), &[]), heap_doit(pages, r, has)))
            .collect();
        let t = rounds(cli, args.runs, &doits);
        for (w, v) in [1u32, 4, 15].iter().zip(&t) {
            let wall = v[0] / r as f64;
            let (count, pause, live, roots) = (v[2], v[3] / 1e3 / r as f64, v[4], v[5]);
            let live_mb = if live >= 0.0 {
                live * 8.0 / f64::from(1 << 20)
            } else {
                f64::NAN
            };
            let per_mb = if pause >= 0.0 && live_mb > 0.0 {
                pause / live_mb
            } else {
                wall / (v[1] * OBJECT_BYTES as f64 / f64::from(1 << 20))
            };
            lines.push((
                mb,
                format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                    f1(v[1] * OBJECT_BYTES as f64 / f64::from(1 << 20)),
                    v[1],
                    executor(Some(*w)),
                    if count >= 0.0 {
                        count.to_string()
                    } else {
                        r.to_string()
                    },
                    f2(wall),
                    if pause >= 0.0 { f2(pause) } else { "-".into() },
                    f1(live_mb),
                    f2(per_mb),
                    if roots >= 0.0 {
                        roots.to_string()
                    } else {
                        "-".into()
                    }
                ),
            ));
        }
    }
    println!(
        "| graph, MB | objects | workers | collections | wall per collection, ms | runtime's pause per collection, ms | live after, MB | ms of pause per MB live | roots visited |"
    );
    println!("|---:|---:|---|---:|---:|---:|---:|---:|---:|");
    lines.sort_by_key(|(mb, _)| *mb);
    for (_, line) in &lines {
        println!("{line}");
    }
    println!(
        "\nMedians of {}, the worker counts alternating run by run; R = 20, 10 and 5 collections forced per run for graphs up to 30 MB, 300 MB and beyond. The wall time is the doit's clock around each `collectGarbage` (the stop, the copy and the restart); the runtime's pause the copy alone, {}.",
        args.runs,
        if has {
            "from `RuntimeDiagnostics collections` (`totalMillis`), the live words after the last collection and its roots too; ms of pause per MB live is the runtime's pause over the live heap it copied"
        } else {
            "not in this image (`RuntimeDiagnostics collections` is slice WS-A11.1's): ms of pause per MB live is the wall time over the graph alone"
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// roots: the root set at a burst's peak and after it, in-process
// ------------------------------------------------------------------------------------------

/// The four shared root sources an interpreter traces once per collection.
const SOURCES: [&str; 4] = [
    "authority tables",
    "world",
    "scheduler",
    "ledger (children, endpoints, scopes, leases, actors)",
];

/// One state of the root set: per source the oops visited and the µs of a trace, the
/// collection's pause and the live words after it.
#[derive(Clone, Copy, Debug)]
struct RootState {
    roots: [u64; 4],
    trace_us: [f64; 4],
    pause_ms: f64,
    live_words: f64,
}

/// Measures the session's root set as it is: each source traced `runs` times with a counting
/// visitor (the median), then `collections` collections forced from Smalltalk (the mean pause and
/// the live words after the last, from `Heap::stats`).
fn root_state(session: &mut ExecSession, runs: usize, collections: u32) -> RootState {
    let mut roots = [0u64; 4];
    let mut trace_us = [0f64; 4];
    for (k, (count, us)) in roots.iter_mut().zip(trace_us.iter_mut()).enumerate() {
        let mut samples = Vec::new();
        for _ in 0..runs.max(3) {
            let mut n = 0u64;
            let mut visit = |o: &mut Oop| {
                n += 1;
                black_box(o);
            };
            let interp = &session.interp;
            let started = Instant::now();
            match k {
                0 => interp.authority.trace_roots(&mut visit),
                1 => interp.world.trace(&mut visit),
                2 => interp.sched.trace_roots(&mut visit),
                _ => interp.ledger.trace_roots(&mut visit),
            }
            samples.push(started.elapsed().as_secs_f64() * 1e6);
            *count = n;
        }
        *us = median(&mut samples);
    }
    let before = session.heap.stats();
    let _ = session.eval(&format!(
        "1 to: {collections} do: [ :k | RuntimeDiagnostics collectGarbage ]. 0"
    ));
    let after = session.heap.stats();
    let n = (after.collections - before.collections).max(1);
    RootState {
        roots,
        trace_us,
        pause_ms: (after.total_pause - before.total_pause).as_secs_f64() * 1e3 / n as f64,
        live_words: (after.words_copied - before.words_copied) as f64 / n as f64,
    }
}

/// A kind of root grown to a burst's peak: its name, the records at the peak, and the doit that
/// grows it, which answers a `SharedStorage` the release's doit receives as `self` — cell 1 the
/// release flag, the rest whatever the release needs.
struct Burst {
    name: &'static str,
    records: u64,
    grow: String,
    release: String,
}

/// The holder's pattern: a future that establishes the records, sets cell 2 of the box, keeps
/// them until cell 1 is set, then lets them go (`cleanup`) and ends; the doit waits for cell 2.
fn held(temps: &str, establish: &str, cleanup: &str) -> String {
    format!(
        "| box holder | box := SharedStorage size: 3 initial: false. \
         holder := [ | {temps} | {establish} box at: 2 put: true. \
             [ box at: 1 ] whileFalse: [ Processor yield ]. {cleanup} 0 ] future. \
         box at: 3 put: holder. \
         [ box at: 2 ] whileFalse: [ Processor yield ]. box"
    )
}

/// The release of [`held`]: the flag set, the holder awaited.
const HELD_RELEASE: &str = "self at: 1 put: true. (self at: 3) value. 0";

fn bursts(n: u64, actors: u64) -> Vec<Burst> {
    vec![
        Burst {
            name: "live children: futures parked on a gate",
            records: n,
            grow: format!(
                "| box gate | box := SharedStorage size: {} initial: false. \
                 gate := [ [ box at: 1 ] whileFalse: [ Processor yield ]. 0 ] future. \
                 2 to: {} do: [ :i | box at: i put: [ gate value ] future ]. box",
                n + 1,
                n + 1
            ),
            release: format!(
                "self at: 1 put: true. 2 to: {} do: [ :i | (self at: i) value ]. 0",
                n + 1
            ),
        },
        Burst {
            name: "endpoints: pending `TransferReceiver`s of a holder",
            records: n,
            grow: held(
                "receivers",
                &format!("receivers := (1 to: {n}) collect: [ :i | TransferReceiver new ]."),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "leases and grants: a holder's scope, its forks under a read-only borrow parked on a gate",
            records: n,
            grow: held(
                "region plan gate",
                &format!(
                    "region := OwnedRegion create. \
                     plan := BorrowRequest readOnly: region control wholeRegionFootprint. \
                     gate := [ [ box at: 1 ] whileFalse: [ Processor yield ]. 0 ] future. \
                     TaskScope run: [ :scope | 1 to: {n} do: [ :i | scope fork: [ gate value ] under: plan ]. \
                         box at: 2 put: true. scope join ]."
                ),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "actors: idle actors of a holder, then closed",
            records: actors,
            grow: held(
                "controls",
                &format!(
                    "controls := (1 to: {actors}) collect: [ :i | Actor spawn: ActorTestRecorder ]."
                ),
                "controls do: [ :c | c close ].",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "regions: explicit `OwnedRegion`s of a holder",
            records: n,
            grow: held(
                "regions",
                &format!("regions := (1 to: {n}) collect: [ :i | OwnedRegion create ]."),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
    ]
}

/// Forgotten processes retire their regions in batches (ADR-018 G.3): 300 short futures settled,
/// so that a batch runs after a release.
const FLUSH: &str = "((1 to: 300) collect: [ :i | [ i ] future ]) do: [ :f | f value ]. 0";

fn roots(args: &Args) {
    let s = Section::start(
        "garbage collection (§29.1): the root set at a burst's peak and after its release, in-process on the booted kernel image (reference executor)",
    );
    let n = args.scaled(10_000);
    let actors = args.scaled(4_000).min(4_000);
    let collections = if args.quick { 2 } else { 5 };
    for burst in bursts(n, actors) {
        let mut session = ExecSession::booted(Executors::Reference(1));
        let base = root_state(&mut session, args.runs, collections);
        let handle = session.eval(&burst.grow);
        session.interp.pinned().push(handle);
        let pin = session.interp.pinned_roots().len() - 1;
        let peak = root_state(&mut session, args.runs, collections);
        let _ = session.eval_on(pin, &burst.release);
        let _ = session.eval(FLUSH);
        let after = root_state(&mut session, args.runs, collections);
        println!(
            "\n**{}** ({} records at the peak)\n",
            burst.name, burst.records
        );
        println!(
            "| state | roots: {} | µs per trace: {} | pause, ms | live after, MB |",
            SOURCES.join(" / "),
            SOURCES.join(" / ")
        );
        println!("|---|---|---|---:|---:|");
        for (state, r) in [
            ("base", &base),
            ("peak", &peak),
            ("after the release", &after),
        ] {
            println!(
                "| {state} | {} | {} | {} | {} |",
                r.roots.map(|x| x.to_string()).join(" / "),
                r.trace_us.map(f1).join(" / "),
                f2(r.pause_ms),
                f1(r.live_words * 8.0 / f64::from(1 << 20))
            );
        }
        let added = peak
            .roots
            .iter()
            .sum::<u64>()
            .saturating_sub(base.roots.iter().sum());
        let per_10k = if added > 0 {
            (peak.pause_ms - base.pause_ms) / added as f64 * 1e4
        } else {
            f64::NAN
        };
        let follow: f64 = after
            .trace_us
            .iter()
            .zip(&base.trace_us)
            .map(|(a, b)| a - b)
            .sum();
        println!(
            "\n{added} roots added at the peak; ms of pause per 10⁴ roots {}; after the release the traces take {} µs more than at the base (the roots that follow the peak) and the pause {} ms.",
            f2(per_10k),
            f1(follow),
            f2(after.pause_ms - base.pause_ms)
        );
        drop(session);
    }
    println!(
        "\nEach kind in a fresh session; traces are medians of {} with a counting visitor, outside a collection (nothing runs between two evaluations under the reference executor); pauses are the means of {collections} collections forced from Smalltalk, `Heap::stats`' `total_pause` (the copy, the world already stopped).",
        args.runs.max(3)
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// rate: collections against the allocation rate
// ------------------------------------------------------------------------------------------

/// A doit declaring `temps` that counts collections around an operation: forced collections
/// bracket it (`collectGarbage` answers the count so far), and A11.1's counters add the pauses
/// where the image has them. Answers `{ elapsed. collections. pause µs }`.
fn counted(temps: &str, setup: &str, op: &str, has: bool) -> String {
    let (counter_temps, before, after, pause) = if has {
        (
            "c0 c1",
            "c0 := RuntimeDiagnostics collections.",
            "c1 := RuntimeDiagnostics collections.",
            "(((c1 at: 2) - (c0 at: 2)) * 1000) rounded",
        )
    } else {
        ("", "", "", "-1")
    };
    format!(
        "| t1 elapsed n0 n1 {temps} {counter_temps} | {setup} \
         n0 := RuntimeDiagnostics collectGarbage. {before} t1 := SystemClock monotonicMillis. \
         {op} \
         elapsed := SystemClock monotonicMillis - t1. {after} n1 := RuntimeDiagnostics collectGarbage. \
         {{ elapsed. n1 - n0 - 1. {pause} }}"
    )
}

/// Small objects each body allocates in `rate`, and their bytes per body.
const ALLOCATIONS: u64 = 16;

fn rate(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): collections against the aggregate allocation rate, allocating callbacks and futures, through `manytalk run`",
    );
    let runs = if args.quick { 1 } else { 3 };
    let k = args.scaled(100_000);
    let b = args.scaled(10_000).min(k);
    let allocate = format!("1 to: {ALLOCATIONS} do: [ :x | Array basicNew: {LEAF_SLOTS} ].");
    let callbacks = counted(
        "k l results",
        &format!("k := {k}. l := 50."),
        &format!(
            "results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {allocate} acc ]. \
             results size = k ifFalse: [ Error signal: 'lost results' ]."
        ),
        has,
    );
    let futures = counted(
        "k b l var fsum",
        &format!("k := {k}. b := {b}. l := 50. fsum := 0."),
        &format!(
            "1 to: k by: b do: [ :start | | batch | \
                 batch := (1 to: b) collect: [ :j | [ | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {allocate} acc ] future ]. \
                 batch do: [ :f | fsum := fsum + f value ] ]. \
             fsum = 0 ifTrue: [ Error signal: 'no futures' ]."
        ),
        has,
    );
    let mb = (k * ALLOCATIONS * OBJECT_BYTES) as f64 / f64::from(1 << 20);
    println!(
        "| bodies (10 µs, {ALLOCATIONS} Arrays of {LEAF_SLOTS} slots each) | workers | elapsed, ms | collections | collections per second | allocated, MB/s | collections per second per MB/s | pauses' share of the operation |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for w in worker_counts(args, &[1, 2, 4, 8, 15]) {
        let doits = vec![
            (flags(Some(w), &[]), callbacks.clone()),
            (flags(Some(w), &[]), futures.clone()),
        ];
        let t = rounds(cli, runs, &doits);
        for (name, v) in [
            ("allocating callbacks (`parallelCollect:`)", &t[0]),
            ("allocating futures (batches of 10 000)", &t[1]),
        ] {
            let seconds = v[0] / 1e3;
            let per_second = v[1] / seconds;
            let rate = mb / seconds;
            let share = if v[2] >= 0.0 {
                format!("{} %", f1(v[2] / 1e3 / v[0] * 100.0))
            } else {
                "-".into()
            };
            println!(
                "| {name} | {} | {} | {} | {} | {} | {} | {share} |",
                executor(Some(w)),
                f1(v[0]),
                v[1],
                f2(per_second),
                f1(rate),
                f3(per_second / rate),
            );
        }
    }
    println!(
        "\nMedians of {runs}, the two operations alternating run by run; K = {k} bodies of L = 50 iterations, each allocating {ALLOCATIONS} Arrays of {LEAF_SLOTS} slots ({} bytes; {} MB per operation, what the bodies allocate, not the runtime's own records); collections counted by a forced collection on either side (`collectGarbage` answers the count so far){}.",
        ALLOCATIONS * OBJECT_BYTES,
        f1(mb),
        if has {
            ", the pauses' share from `RuntimeDiagnostics collections`"
        } else {
            "; the pauses' share needs `RuntimeDiagnostics collections` (slice WS-A11.1)"
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// serial: the pauses' share of G.5's run
// ------------------------------------------------------------------------------------------

fn serial(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): the serial fraction the pauses make of ADR-018 G.5's run, through `manytalk run`",
    );
    if !has {
        println!(
            "_`RuntimeDiagnostics collections` is not in this image (slice WS-A11.1 builds it): nothing measured._"
        );
        s.end();
        return;
    }
    let runs = if args.quick { 1 } else { 3 };
    let g5 = |l: u64, k: u64| {
        format!(
            "| k l t0 inline t1 results elapsed var total c0 c1 | k := {k}. l := {l}. \
             t0 := SystemClock monotonicMillis. total := 0. \
             1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. \
             inline := SystemClock monotonicMillis - t0. \
             c0 := RuntimeDiagnostics collections. t1 := SystemClock monotonicMillis. \
             results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ]. \
             elapsed := SystemClock monotonicMillis - t1. c1 := RuntimeDiagnostics collections. \
             total = (results inject: 0 into: [ :a :b | a + b ]) ifFalse: [ Error signal: 'G.5 check' ]. \
             {{ inline. elapsed. (c1 at: 1) - (c0 at: 1). (((c1 at: 2) - (c0 at: 2)) * 1000) rounded. c1 at: 4 }}"
        )
    };
    let rows: [(&str, u64, u64, u32); 5] = [
        ("10 µs", 50, 100_000, 1),
        ("10 µs", 50, 100_000, 4),
        ("10 µs", 50, 100_000, 15),
        ("1 µs", 5, 200_000, 15),
        ("100 µs", 500, 10_000, 15),
    ];
    let doits: Vec<_> = rows
        .iter()
        .map(|&(_, l, k, w)| (flags(Some(w), &[]), g5(l, args.scaled(k))))
        .collect();
    let t = rounds(cli, runs, &doits);
    println!(
        "| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation | live after the last, MB |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for (&(name, _, _, w), v) in rows.iter().zip(&t) {
        println!(
            "| {name} | {} | {} | {} | {}× | {} | {} | {} % | {} |",
            executor(Some(w)),
            f1(v[0]),
            f1(v[1]),
            f2(v[0] / v[1]),
            v[2],
            f2(v[3] / 1e3),
            f2(v[3] / 1e3 / v[1] * 100.0),
            f1(v[4] * 8.0 / f64::from(1 << 20))
        );
    }
    println!(
        "\nMedians of {runs}, the rows alternating run by run; G.5's program verbatim (`parallelCollect:`, compute-only callbacks), its operation bracketed by `RuntimeDiagnostics collections`: the collections during it, their pauses (`totalMillis`), and the pauses over the elapsed time."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// burst: the first collection after a burst of G.5's members (E.4 g; slice WS-P1.2)
// ------------------------------------------------------------------------------------------

fn burst(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1; E.4 g): the first collection after a burst of G.5's callbacks, inside one transaction (a member's first chunk each) and outside, through `manytalk run`",
    );
    if !has {
        println!(
            "_`RuntimeDiagnostics collections` is not in this image (slice WS-A11.1 builds it): nothing measured._"
        );
        s.end();
        return;
    }
    let runs = if args.quick { 1 } else { 3 };
    // G.5's operation, then two forced collections, each bracketed by the counters: the first
    // collects what the burst left — a closed-child family's 100 000 members leave as many first
    // chunks in the chunk table and positions in the parent's label list until the next
    // collection (slice WS-A11.2's notes) —, the second nothing new.
    let doit = |inside: bool, k: u64| {
        let op = "(1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: 50 do: [ :i | acc := acc + (i * 2) ]. acc ]";
        let op = if inside {
            format!("Transaction atomic: [ {op} ]")
        } else {
            op.to_string()
        };
        // Two collections first, so that both semispaces have been touched before the operation:
        // the first collections of a process copy into pages it never used, which costs them the
        // pages' first touch whatever the heap holds (the smoke run's 0.45 ms, inside a
        // transaction and outside alike).
        format!(
            "| k t1 results elapsed c0 c1 c2 c3 | k := {k}. \
             RuntimeDiagnostics collectGarbage. RuntimeDiagnostics collectGarbage. \
             c0 := RuntimeDiagnostics collections. t1 := SystemClock monotonicMillis. \
             results := {op}. elapsed := SystemClock monotonicMillis - t1. \
             c1 := RuntimeDiagnostics collections. RuntimeDiagnostics collectGarbage. \
             c2 := RuntimeDiagnostics collections. RuntimeDiagnostics collectGarbage. \
             c3 := RuntimeDiagnostics collections. \
             results size = k ifFalse: [ Error signal: 'burst check' ]. \
             {{ elapsed. (c1 at: 1) - (c0 at: 1). \
                (((c2 at: 2) - (c1 at: 2)) * 1000) rounded. (((c3 at: 2) - (c2 at: 2)) * 1000) rounded. \
                c2 at: 4. c2 at: 5. c3 at: 4. c3 at: 5 }}"
        )
    };
    let k = args.scaled(100_000);
    let rows: [(&str, bool, u32); 4] = [
        ("inside one transaction (window 16)", true, 15),
        ("outside a transaction (M4)", false, 15),
        ("inside one transaction (window 16)", true, 1),
        ("outside a transaction (M4)", false, 1),
    ];
    let doits: Vec<_> = rows
        .iter()
        .map(|&(_, inside, w)| (flags(Some(w), &[]), doit(inside, k)))
        .collect();
    let t = rounds(cli, runs, &doits);
    println!(
        "| G.5's operation, K = {k} | workers | operation, ms | collections during it | first collection after it, ms | the next, ms | the burst's residue, ms | its share of the first pause | roots visited, first / next | live after, MB |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (&(name, _, w), v) in rows.iter().zip(&t) {
        let (first, next) = (v[2] / 1e3, v[3] / 1e3);
        println!(
            "| {name} | {w} | {} | {} | {} | {} | {} | {} % | {} / {} | {} |",
            f1(v[0]),
            v[1],
            f2(first),
            f2(next),
            f2(first - next),
            f1((first - next) / first * 100.0),
            v[5],
            v[7],
            f1(v[4] * 8.0 / f64::from(1 << 20))
        );
    }
    println!(
        "\nMedians of {runs}, the rows alternating run by run; pauses from `RuntimeDiagnostics collections` (`totalMillis`), the residue the first forced collection's pause less the second's — what the burst left that the next collection walks (the chunk table's entries and the label list of a family's members, the scheduler's and the ledger's records) beside the live heap both copy."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// soak: the pauses' share of the stage-6 soak's selection (E.4 g; slice WS-P1.2)
// ------------------------------------------------------------------------------------------

/// One `manytalk run` per test class of the selection (`index` among them): every selected test
/// once, each as a `Task` of its own whose outcome is awaited as data (as `manytalk test` runs a
/// test in a process of its own), the collections' counters read around them; answers `{ tests.
/// not succeeded. ms. collections. pause µs }`.
fn soak_class_doit(filters: &[String], index: usize) -> String {
    soak_doit(filters, index, "(pair at: 2)")
}

/// The class doit's composition over one of its tests in a run of its own (ADR-027 C.5): its
/// `test`-th selected selector alone, as `manytalk test` would run it.
fn soak_test_doit(filters: &[String], index: usize, test: usize) -> String {
    soak_doit(filters, index, &format!("{{ (pair at: 2) at: {test} }}"))
}

/// How many tests the selection selects of its `index`-th class: `{ count }`.
fn soak_count_doit(filters: &[String], index: usize) -> String {
    format!(
        "| filters selection | {} {{ ((selection at: {index}) at: 2) size }}",
        selection_statements(filters)
    )
}

/// The soak's doit over `selectors`, an expression of the class's selectors (`pair at: 2`, or one
/// of them).
fn soak_doit(filters: &[String], index: usize, selectors: &str) -> String {
    format!(
        "| filters selection pair cls c0 c1 t0 var runs var bad | {} \
         pair := selection at: {index}. cls := pair at: 1. runs := 0. bad := 0. \
         c0 := RuntimeDiagnostics collections. t0 := SystemClock monotonicMillis. \
         {selectors} do: [ :s | \
             ((Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome) isSucceeded \
                 ifFalse: [ bad := bad + 1 ]. \
             runs := runs + 1 ]. \
         c1 := RuntimeDiagnostics collections. \
         {{ runs. bad. SystemClock monotonicMillis - t0. (c1 at: 1) - (c0 at: 1). \
             (((c1 at: 2) - (c0 at: 2)) * 1000) rounded }}",
        selection_statements(filters)
    )
}

fn soak(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1; E.4 g): the pauses' share of the stage-6 soak's selection, one pass composed in `manytalk run --workers 15`",
    );
    let filters = soak_filters();
    if !has || filters.is_empty() {
        println!(
            "_`RuntimeDiagnostics collections` (slice WS-A11.1) or the soak's filters in scripts/stage6-gate.sh are missing: nothing measured._"
        );
        s.end();
        return;
    }
    let fl = flags(Some(15), &[]);
    let classes = cli.run(
        &fl,
        &format!(
            "| filters selection | {} {{ selection size }}",
            selection_statements(&filters)
        ),
    )[0] as usize;
    let passes = if args.quick { 1 } else { args.runs.min(3) };
    let mut per_pass = Vec::new();
    for _ in 0..passes {
        // ADR-027 C.5: a class's run that spends the step budget is followed by its tests, each in
        // a run of its own (support::image::soak_pass).
        per_pass.push(soak_pass(classes, |run| {
            let doit = match run {
                SoakRun::Class(index) => soak_class_doit(&filters, index),
                SoakRun::Count(index) => soak_count_doit(&filters, index),
                SoakRun::Test(index, test) => soak_test_doit(&filters, index, test),
            };
            cli.try_run(&fl, &doit)
        }));
    }
    println!(
        "| pass | test classes | tests | not succeeding here | the tests' time, s | collections | pauses, ms | pause per collection, ms | pauses' share of the tests' time | tests run apart |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (p, pass) in per_pass.iter().enumerate() {
        println!(
            "| {} | {classes} | {} | {} | {} | {} | {} | {} | {} % | {} |",
            p + 1,
            pass.tests,
            pass.bad,
            f2(pass.ms / 1e3),
            pass.collections,
            f1(pass.pause_us / 1e3),
            f2(pass.pause_us / 1e3 / pass.collections.max(1.0)),
            f2(pass.pause_us / 1e3 / pass.ms * 100.0),
            pass.apart
        );
    }
    for (p, pass) in per_pass.iter().enumerate() {
        if !pass.apart_classes.is_empty() {
            println!(
                "- _pass {}: the run of class {} spent the step budget (200 million of the doit's own steps since slice WS-K12, ADR-028 O.4 item 3; before it every step its worker ran); its {} tests each ran in a run of their own, as `manytalk test` gives them (ADR-027 C.5)_",
                p + 1,
                pass.apart_classes
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(", class "),
                pass.apart
            );
        }
        for line in &pass.failed {
            println!("- _pass {}, not counted: {line}_", p + 1);
        }
    }
    println!(
        "\nThe {} filters of scripts/stage6-gate.sh's soak, one `manytalk run --workers 15` per test class, every selected test once as a `Task` of its own, one after the other; `RuntimeDiagnostics collections` read around the class's tests. The soak itself (`manytalk test --parallel --seeds 1..N`) runs the same tests in one process per seed with its own clock and time limits; the share is of the tests' own time.",
        filters.len()
    );
    s.end();
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-021 E.1: garbage collection against live heap, roots, workers and allocation (mt-conformance bench `gc_costs`)",
        &args,
    );
    let image = ["heap", "rate", "serial", "burst", "soak"]
        .iter()
        .any(|s| args.wants(s));
    let cli = if image {
        Cli::locate(&args, "gc-costs-kernel.mtimage")
    } else {
        None
    };
    let has = cli.as_ref().is_some_and(|cli| cli.responds("collections"));
    if let Some(cli) = &cli {
        println!(
            "- binary {}; image {}; `RuntimeDiagnostics collections` {}",
            cli.manytalk.display(),
            cli.image.display(),
            if has {
                "present"
            } else {
                "absent (slice WS-A11.1)"
            }
        );
        if !args.quick {
            // The image, if the bench has just built it, is a fresh file the system looks at.
            let (cpu, waited) = support::settle(60);
            println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
        }
        println!();
        if args.wants("heap") {
            heap(cli, &args, has);
        }
    }
    if args.wants("roots") {
        roots(&args);
    }
    if let Some(cli) = &cli {
        if args.wants("rate") {
            rate(cli, &args, has);
        }
        if args.wants("serial") {
            serial(cli, &args, has);
        }
        if args.wants("burst") {
            burst(cli, &args, has);
        }
        if args.wants("soak") {
            soak(cli, &args, has);
        }
    }
}
