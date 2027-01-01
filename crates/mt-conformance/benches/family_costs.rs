//! ADR-020 Q's measurements (slice WS-F4.3; §34.4 "transaction tracking", "speculative
//! bookkeeping", "conflict recovery", "garbage collection"): what closed child transactions cost a
//! Smalltalk program and the runtime, on the kernel image and in-process. The numbers are in
//! `benches/RESULTS.md` and ADR-020's Evidence; no target depends on them (D35, question 7).
//!
//! Sections (`--only` picks them by name):
//!
//! - `layers` (`manytalk run`, the reference executor): an empty `Transaction atomicNested:`
//!   against a flattened `Transaction atomic:` and the bare block, inside an attempt — entry,
//!   checkpoint, label, reservation, merge (Q.1's closed-child bookkeeping) —; a layer's
//!   undo-logged write per entry, its merge included, against the attempt's own; and a discarded
//!   layer's write and replay per entry.
//! - `members` (`manytalk run`, one parallel worker and the reference executor): a member's
//!   overhead for an empty body — materialisation, record, boundary, hand-in, establishment,
//!   settlement — against M4's ordinary invocation, both as ADR-018 G.5 reads them: (elapsed −
//!   the inline loop) / K, under windows 0 and 16.
//! - `reads` (`manytalk run`, one parallel worker, window 0): 2 000 000 reads of one
//!   `SharedStorage` cell by one member, answered by its own redo, by D (a head whose predecessor
//!   wrote the cell), by the parent's frozen view P, and by the base, against an outer attempt's
//!   reads and ordinary ones (Q.1's read path inside a member).
//! - `recovery`: re-executions in-process (the kernel image booted, one parallel worker, member
//!   executions counted by the session's attempt ids) — 10 µs bodies that each increment one
//!   shared counter, so that every candidate's datum is contradicted and it re-executes as the
//!   head —, by the redo entries each execution logs, window 16 against window 0; and a doom with
//!   its whole-transaction retry through `manytalk run` (one parallel worker; the in-process
//!   session has no `SystemClock`) — an ordinary task writes a cell the parent read while the
//!   family runs, so the next member's read dooms it —, by when it comes and the members' redo
//!   entries, the task reading the family's frontier and the parent its retries
//!   (`RuntimeDiagnostics attempts`).
//! - `acceptor` (in-process, tm level): an establishment's validation and merge
//!   (`tm::validate_contribution`, `Delta::establish`, the parent's undo append) by the
//!   contribution's read-set, redo, undo and verdict entries and a candidate's datums; R_est's
//!   size after deduplication by how many members read one input; the fold by family size
//!   (`Tx::fold`); a family extension by retained reads (`tm::extend_family`).
//! - `witness` (in-process, tm level): a verdict entry's recording and its filter's hit, a
//!   datum's, and D.2's items 2 and 3 per entry.
//! - `parks` (`manytalk run`, 1 and 15 workers, windows 0 and 16): members under a plan that lends
//!   each its own slot, each reading its predecessor's — a candidate parks there for its turn
//!   (J.3) — against each reading its successor's, denied at once.
//! - `heap` (in-process): a relabel into a parent label (`Heap::commit_attempt`) by the size of
//!   the parent's chunk list, in order and interleaved as a window's candidates leave them, and a
//!   discard (`Heap::discard_attempt`), per member or layer; and the space a member's first chunk
//!   keeps until the next collection (G.5's bodies on the booted image).
//! - `scaling` (`manytalk run`): G.5's program inside `Transaction atomic:` — K bodies of 1, 10
//!   and 100 µs (K = 200 000, 100 000, 10 000) — on 1, 2, 4, 8 and 15 workers under windows 0 and
//!   16, and outside a transaction; medians of 3, G.5's method. **The bodies are sized by their
//!   duration** (the administrator's decision D171, slice WS-J5b; §34.4, E.3, E.6): before the
//!   timed runs of each body and worker count, `calibrate` chooses L, the iterations per body, in
//!   the same binary, settings (`MANYTALK_JIT`) and worker count, so that one body's median in the
//!   inline loop is the nominal duration within ±5 % — a few probes of about 50 ms runs, half a
//!   second or so a body —; the tables print L and `body, µs` (the row's inline loop over K) beside
//!   the speed-up, and the calibrations after them. Until 0.8 L was fixed at 5, 50 and 500, G.5's
//!   interpreted rate (0.2 µs an iteration), which T0's interpreter (a "10 µs" body 5.19 µs) and
//!   the JIT (0.51 µs) left behind, so that the checks' ratios had drifted to shorter bodies. The
//!   inline loop runs as one future the doit waits for (`inline_loop`): `manytalk run`'s step
//!   budget counts the doit's own steps, and the JIT's L near 1 000 for 10 µs would spend it. So
//!   the step budget no longer bounds the inline loop — the future's steps are not the doit's, and
//!   `run` has no wall-clock limit —: its K × L iterations end by construction, L bounded by the
//!   calibration (a step scales it a hundredfold at most, six probes at most, a calibration that
//!   gives up printed `L*`), and a loop that did not end would run until the bench is stopped. With
//!   `--warm` (slice WS-P2.1; ADR-022 J row 2) the release gate's three checks are measured warm
//!   too, beside the cold rows: the doit's inline loop, then three operations in one process at
//!   its top level, the first discarded and the median of the rest, on the section's worker
//!   counts from 8 up — reported, never checked (D40 question 4). Since slice WS-P5.1 (ADR-027
//!   C.2) every timed run of the section is bracketed by CPU readings as the bracketed benches'
//!   are (`support::Bracketer`: a run read at the marking level repeated, `--tries N`, kept marked
//!   when every try was), its brackets listed after each table; `--brackets off` runs them back
//!   to back as before; `--bodies 1,10,100` measures those bodies alone (each a body's µs; all
//!   by default), so that a lever set can run the section a body a command. Since slice WS-K89
//!   `--watched N` has every doit of the section register N watched queues first, none of them
//!   the row's own (`SharedQueue >> watchPuts`, ADR-011's amendment of the slice), as an image
//!   serving MCP does: a build without the watch skips them.
//! - `conflict` (`manytalk run`): the same with every body also incrementing one shared counter
//!   (full conflict, serial by construction), 50 000 bodies of 10 µs, sized as `scaling`'s are
//!   (the increment beyond them). The `recovery` and `heap` sections' "10 µs" bodies (in-process,
//!   L = 50) stay fixed: no check reads them.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench family_costs
//! -- --runs 5` (`--quick` is the smoke run; `--only scaling,conflict`; `--workers 1,2,4,8,15`;
//! `--bodies 1,10,100` and `--warm` for `scaling`; `--manytalk PATH`, `--image PATH`).
//!
//! The JIT's arm (since 0.8; ADR-036 F; slice WS-J5a's review): the doits run through `manytalk
//! run` under the parallel executor run with the JIT, the default there, unless `MANYTALK_JIT`
//! says otherwise, and those under the reference executor interpreted; the header names the
//! setting (`support::jit_setting`). The §34.4 baseline reads both arms, `MANYTALK_JIT=on` and
//! `MANYTALK_JIT=off`, each with its own L (D171: about 100, 1 000 and 10 000 under the JIT, 8,
//! 100 and 1 000 without it, on the release machine); the sections before 0.8 ran interpreted.

mod support;
#[path = "../tests/tm_support/mod.rs"]
mod tm_support;

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_authority::SharedTables;
use mt_authority::tm::{
    self, Decider, Delta, FrozenReads, FrozenRedo, Location, Tx, Validation, VerdictEntry,
    VerdictOp, VerdictOutcome, VerdictSubject, ViewRef, WitnessEntry, WitnessLog,
};
use mt_core::{AttemptId, ClassIndex, Oop, Pid, ScopeIdx, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, MEMBER_CHUNK_WORDS, RootSet};
use mt_interp::World;
use mt_process::FrameRef;
use mt_process::attempt::{Attempt, EntryCheckpoint, MemberLink, MemberMode, UndoEntry, Undone};
use mt_process::family::{FrozenView, TxFamily, TxRoot};
use support::{Args, Section, f1, f2, median};
use tm_support::{ExecSession, Executors, Session, attempt, cell, int, tx};

// ------------------------------------------------------------------------------------------
// The image's runner
// ------------------------------------------------------------------------------------------

/// The release `manytalk` and the image it runs the doits on.
struct Cli {
    manytalk: PathBuf,
    image: PathBuf,
}

impl Cli {
    /// The binary next to this bench (`target/release/manytalk`, `manytalk.exe` on Windows:
    /// `support::image::beside_bench`) or `--manytalk`, and an image built from `corpus/` beside
    /// it, or `--image`.
    fn locate(args: &Args) -> Option<Cli> {
        let manytalk = match args.option("manytalk") {
            Some(path) => PathBuf::from(path),
            None => support::image::beside_bench()?,
        };
        if !manytalk.exists() {
            println!(
                "_{} not found: `cargo build --release -p manytalk` first, or pass --manytalk PATH_",
                manytalk.display()
            );
            return None;
        }
        let image = match args.option("image") {
            Some(path) => PathBuf::from(path),
            None => {
                let image = manytalk.with_file_name("family-costs-kernel.mtimage");
                let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
                let built = Command::new(&manytalk)
                    .arg("build")
                    .arg(&corpus)
                    .arg("-o")
                    .arg(&image)
                    .output()
                    .ok()?;
                if !built.status.success() {
                    println!(
                        "_the image did not build: {}_",
                        String::from_utf8_lossy(&built.stderr)
                    );
                    return None;
                }
                image
            }
        };
        Some(Cli { manytalk, image })
    }

    /// Runs `doit` with the `run` options `flags` and answers the integers of the Array it
    /// printed. A doit checks its own result and signals an `Error` when it is wrong, which fails
    /// the run and the bench.
    fn run(&self, flags: &[String], doit: &str) -> Vec<f64> {
        self.run_padded(flags, doit, 0)
    }

    /// [`run`](Self::run) with the environment grown by `pad` bytes (one variable, `MT_PAD`),
    /// which moves the process's stack (`RESULTS.md`, "Threats to validity": the environment's
    /// size): a row is believed only over several paddings.
    fn run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Vec<f64> {
        // The support's doit (ADR-025's amendment, slice WS-P3.7): this command as it was, unless
        // `--perf`, `--warm-ms` or the runs' clock ask for more.
        let (mut run, text) = support::image::Doit::new(&self.manytalk, doit);
        run.command()
            .arg("run")
            .arg("--reference")
            .arg("--image")
            .arg(&self.image)
            .args(flags)
            .arg("--eval")
            .arg(&text)
            .env("MT_PAD", "x".repeat(pad));
        let out = run.output().expect("manytalk runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let values: Vec<f64> = text
            .lines()
            .last()
            .unwrap_or("")
            .split(|c: char| !(c.is_ascii_digit() || c == '-'))
            .filter_map(|w| w.parse::<f64>().ok())
            .collect();
        assert!(
            out.status.success() && !values.is_empty(),
            "{flags:?} {doit}\nanswered: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        values
    }
}

/// `manytalk run`'s options: `--workers n` (the parallel executor) when given, and
/// `--speculation-window w` when given.
fn flags(workers: Option<u32>, window: Option<u32>) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(n) = workers {
        flags.extend(["--workers".to_string(), n.to_string()]);
    }
    if let Some(w) = window {
        flags.extend(["--speculation-window".to_string(), w.to_string()]);
    }
    flags
}

/// `--watched N` (slice WS-K89): how many watched queues every doit of `scaling` and `conflict`
/// registers before its timed region; 0 by default, the doit then as before.
static WATCHED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// One warm-up run of every doit, then `runs` rounds that run each once in turn (so that they
/// share the machine's state); answers per doit, per value it answers, the median over the
/// rounds.
fn rounds(cli: &Cli, runs: usize, doits: &[(Vec<String>, String)]) -> Vec<Vec<f64>> {
    for (flags, doit) in doits {
        let _ = cli.run(flags, doit);
    }
    let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); doits.len()];
    for _ in 0..runs {
        for (k, (flags, doit)) in doits.iter().enumerate() {
            samples[k].push(cli.run(flags, doit));
        }
    }
    samples
        .into_iter()
        .map(|runs| {
            let width = runs.iter().map(Vec::len).min().unwrap_or(0);
            (0..width)
                .map(|i| median(&mut runs.iter().map(|r| r[i]).collect::<Vec<_>>()))
                .collect()
        })
        .collect()
}

// ------------------------------------------------------------------------------------------
// layers: atomicNested: inside an attempt
// ------------------------------------------------------------------------------------------

fn layers(cli: &Cli, args: &Args) {
    let s = Section::start(
        "closed-child bookkeeping (Q.1): `atomicNested:` layers inside an attempt, through `manytalk run` (reference executor)",
    );
    // `a` attempts of `b` operations each.
    let (a, b) = (args.scaled(2_000), 100u64);
    let loop_of = |body: &str| {
        format!(
            "| t0 | t0 := SystemClock monotonicMillis. \
             1 to: {a} do: [ :x | Transaction atomic: [ 1 to: {b} do: [ :k | {body} ] ] ]. \
             {{ SystemClock monotonicMillis - t0 }}"
        )
    };
    let none = flags(None, None);
    let empty = [
        (
            "an empty `atomicNested:` (entry, checkpoint, label, reservation, merge)",
            "Transaction atomicNested: [ k ]",
        ),
        (
            "a flattened `atomic:` inside the attempt",
            "Transaction atomic: [ k ]",
        ),
        ("the block alone (`[ k ] value`)", "[ k ] value"),
    ];
    let doits: Vec<_> = empty
        .iter()
        .map(|(_, body)| (none.clone(), loop_of(body)))
        .collect();
    let t = rounds(cli, args.runs, &doits);
    let ops = (a * b) as f64;
    println!(
        "| operation inside an attempt | attempts × operations | ms | ns per operation | added over the block, ns |"
    );
    println!("|---|---:|---:|---:|---:|");
    for (k, (name, _)) in empty.iter().enumerate() {
        println!(
            "| {name} | {a} × {b} | {} | {} | {} |",
            f1(t[k][0]),
            f1(t[k][0] * 1e6 / ops),
            f1((t[k][0] - t[2][0]) * 1e6 / ops)
        );
    }
    // A layer's writes: `a2` attempts of `b` layers (or blocks) of 100 writes or reads of the
    // slots of an Array older than the transaction — owner-only storage, undo-logged in place
    // (ADR-019 C.2); a layer clears the undo filter at its entry, so each of its writes is
    // logged (ADR-020 B.2), and its discard replays them.
    let a2 = args.scaled(200);
    let slots = |body: &str| {
        format!(
            "| arr t0 | arr := Array new: 100. t0 := SystemClock monotonicMillis. \
             1 to: {a2} do: [ :x | Transaction atomic: [ 1 to: {b} do: [ :k | {body} ] ] ]. \
             {{ SystemClock monotonicMillis - t0 }}"
        )
    };
    let write = "1 to: 100 do: [ :i | arr at: i put: k ]";
    let read = "1 to: 100 do: [ :i | arr at: i ]";
    let bodies = [
        format!("Transaction atomicNested: [ {write} ]"),
        format!("Transaction atomicNested: [ {read} ]"),
        format!("[ {write} ] value"),
        format!("[ {read} ] value"),
        format!(
            "[ Transaction atomicNested: [ {write}. Error signal: 'discard' ] ] on: Error do: [ :e | e return: k ]"
        ),
        format!(
            "[ Transaction atomicNested: [ {read}. Error signal: 'discard' ] ] on: Error do: [ :e | e return: k ]"
        ),
    ];
    let doits: Vec<_> = bodies.iter().map(|b| (none.clone(), slots(b))).collect();
    let t = rounds(cli, args.runs, &doits);
    let n = (a2 * b * 100) as f64;
    let per = |w: usize, r: usize| (t[w][0] - t[r][0]) * 1e6 / n;
    let (layer, outer, discard) = (per(0, 1), per(2, 3), per(4, 5));
    println!(
        "\n| per entry ({a2} attempts × {b} layers or blocks × 100 slots) | writes, ms | reads, ms | ns per entry |"
    );
    println!("|---|---:|---:|---:|");
    println!(
        "| a layer's write, undo-logged (the filter cleared at its entry), its merge included | {} | {} | {} |",
        f1(t[0][0]),
        f1(t[1][0]),
        f2(layer)
    );
    println!(
        "| the attempt's write without a layer (logged once per attempt, the filter's hit after) | {} | {} | {} |",
        f1(t[2][0]),
        f1(t[3][0]),
        f2(outer)
    );
    println!(
        "| a discarded layer's write and its replay | {} | {} | {} |",
        f1(t[4][0]),
        f1(t[5][0]),
        f2(discard)
    );
    println!(
        "\nA layer's discard replays an entry in {} ns (the discarded layer's write and replay less the merged layer's write); the reads' loops take each layer's or block's fixed costs out, the discard's failure export and reconstruction included.",
        f2(discard - layer)
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// members: a member's overhead for an empty body
// ------------------------------------------------------------------------------------------

fn members(cli: &Cli, args: &Args) {
    let s = Section::start(
        "closed-child bookkeeping (Q.1): a member's overhead for an empty body against M4's invocation, through `manytalk run`",
    );
    let k = args.scaled(200_000);
    let doit = |inside: bool| {
        let op = "(1 to: k) parallelCollect: [ :j | j ]";
        let op = if inside {
            format!("Transaction atomic: [ {op} ]")
        } else {
            op.to_string()
        };
        format!(
            "| k t0 inline t1 r e | k := {k}. t0 := SystemClock monotonicMillis. \
             1 to: k do: [ :j | j ]. inline := SystemClock monotonicMillis - t0. \
             t1 := SystemClock monotonicMillis. r := {op}. e := SystemClock monotonicMillis - t1. \
             r size = k ifFalse: [ Error signal: 'lost results' ]. {{ inline. e }}"
        )
    };
    println!(
        "| executor | operation (K = {k}, empty body) | inline loop, ms | elapsed, ms | µs per invocation, (elapsed − inline) / K | added over M4's, µs |"
    );
    println!("|---|---|---:|---:|---:|---:|");
    for (name, workers) in [
        ("one parallel worker", Some(1)),
        ("the reference executor", None),
    ] {
        let doits = vec![
            (flags(workers, None), doit(false)),
            (flags(workers, Some(0)), doit(true)),
            (flags(workers, Some(16)), doit(true)),
        ];
        let t = rounds(cli, args.runs, &doits);
        let per = |r: &[f64]| (r[1] - r[0]) * 1e3 / k as f64;
        let m4 = per(&t[0]);
        for (op, r) in [
            ("M4: `parallelCollect:` outside a transaction", &t[0]),
            ("members inside `Transaction atomic:`, window 0", &t[1]),
            ("members inside `Transaction atomic:`, window 16", &t[2]),
        ] {
            println!(
                "| {name} | {op} | {} | {} | {} | {} |",
                f1(r[0]),
                f1(r[1]),
                f2(per(r)),
                f2(per(r) - m4)
            );
        }
    }
    s.end();
}

// ------------------------------------------------------------------------------------------
// reads: the read path inside a member
// ------------------------------------------------------------------------------------------

fn reads(cli: &Cli, args: &Args) {
    let s = Section::start(
        "the read path inside a member (Q.1, ADR-020 C.3): reads of one `SharedStorage` cell by where they are answered, through `manytalk run` (one parallel worker, window 0)",
    );
    let n = args.scaled(2_000_000);
    let reads = format!("1 to: {n} do: [ :i | s at: 1 ]");
    let doit = |op: String| {
        format!(
            "| s t0 r | s := SharedStorage size: 1 initial: 0. t0 := SystemClock monotonicMillis. \
             r := {op}. {{ SystemClock monotonicMillis - t0 }}"
        )
    };
    let rows = [
        (
            "an ordinary read (no transaction)",
            format!("[ {reads} ] value"),
        ),
        (
            "an outer attempt's read (its read set; ADR-019 D.3)",
            format!("Transaction atomic: [ {reads} ]"),
        ),
        (
            "a member's read answered by its own redo",
            format!(
                "Transaction atomic: [ #(1) parallelCollect: [ :x | s at: 1 put: 7. {reads}. x ] ]"
            ),
        ),
        (
            "a head's read answered by D (its predecessor's write, under the delta lock)",
            format!(
                "Transaction atomic: [ #(1 2) parallelCollect: [ :x | x = 1 ifTrue: [ s at: 1 put: 7 ] ifFalse: [ {reads} ]. x ] ]"
            ),
        ),
        (
            "a member's read answered by the frozen view P (the parent's write)",
            format!(
                "Transaction atomic: [ s at: 1 put: 7. #(1) parallelCollect: [ :x | {reads}. x ] ]"
            ),
        ),
        (
            "a member's base read (own redo, D, P missed; the read set's filter after the first)",
            format!("Transaction atomic: [ #(1) parallelCollect: [ :x | {reads}. x ] ]"),
        ),
    ];
    let fl = flags(Some(1), Some(0));
    let doits: Vec<_> = rows.iter().map(|(_, op)| doit(op.clone())).collect();
    // Every row over eight environment paddings (0 to 3 584 bytes), the rows alternating within
    // each padding: the in-attempt `SharedStorage` read is the row WS-F4.2 found to depend on the
    // stack's starting offset.
    let pads: Vec<usize> = (0..8).map(|p| p * 512).collect();
    let mut samples: Vec<Vec<f64>> = vec![Vec::new(); doits.len()];
    for &pad in &pads {
        for d in &doits {
            let _ = cli.run_padded(&fl, d, pad);
        }
        for _ in 0..args.runs.div_ceil(2) {
            for (k, d) in doits.iter().enumerate() {
                samples[k].push(cli.run_padded(&fl, d, pad)[0]);
            }
        }
    }
    let ranges: Vec<(f64, f64)> = samples
        .iter()
        .map(|v| {
            (
                v.iter().copied().fold(f64::INFINITY, f64::min),
                v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        })
        .collect();
    let t: Vec<f64> = samples.iter_mut().map(|v| median(v)).collect();
    println!(
        "| read ({n} reads; median over {} paddings × {} runs) | ms (range) | ns per read | added over the ordinary read, ns |",
        pads.len(),
        args.runs.div_ceil(2)
    );
    println!("|---|---:|---:|---:|");
    for (k, (name, _)) in rows.iter().enumerate() {
        println!(
            "| {name} | {} ({}–{}) | {} | {} |",
            f1(t[k]),
            f1(ranges[k].0),
            f1(ranges[k].1),
            f2(t[k] * 1e6 / n as f64),
            f2((t[k] - t[0]) * 1e6 / n as f64)
        );
    }
    println!(
        "\nEach loop runs inside one operation of one or two members (window 0: the second is the head and reads D); the member's own overhead, about 2 µs, is within the noise of {n} reads. The environment padded by 0 to 3 584 bytes in steps of 512 (`MT_PAD`)."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// parks: candidates waiting at a preceding position's grant
// ------------------------------------------------------------------------------------------

fn parks(cli: &Cli, args: &Args) {
    let s = Section::start(
        "the authority witness (Q.1, ADR-020 J.3; D35 question 10): candidates parked at a preceding position's grant, through `manytalk run`",
    );
    // 10 000 members, or the sizes of `--parks-members a,b,…` (slice WS-P1.2: 2 000 and 10 000,
    // the growth with the family). Until slice WS-A11.1 (ADR-021 E.4 e) registering k footprints
    // in one region, before the timed operation, took time quadratic in k (3.5 s for 2 000; a run
    // with 10 000 was stopped after more than 80 s), which held the size at 2 000 — the rows of
    // `RESULTS.md` measured before that slice are of 2 000 members; the registration is O(log n)
    // per footprint since.
    let sizes: Vec<u64> = args
        .option("parks-members")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000]);
    println!(
        "| members | workers | predecessor's slot, window 0, ms | predecessor's slot, window 16, ms | successor's slot, window 0, ms | successor's slot, window 16, ms | the parks, µs per member | predecessor's slot, window 0, µs per member | successor's slot, window 0, µs per member |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for &size in &sizes {
        parks_of(cli, args, args.scaled(size));
    }
    println!(
        "\nThe four operations alternating run by run. Under window 0 every member is the head and nobody parks; under window 16 a candidate reading its predecessor's slot parks there for its turn (J.3: under a `ReExecute` frame, woken at the turn, promoted, the access run again), one reading its successor's is denied at once. Both reads end in `OwnershipError`, by different paths, so the parks' column compares what the window does to each: (predecessor's, window 16 − window 0) − (successor's, window 16 − window 0), per member; the last two columns are the two denials under window 0 per member."
    );
    s.end();
}

/// The `parks` rows of a family of `k` members, on 1 and 15 workers.
fn parks_of(cli: &Cli, args: &Args, k: u64) {
    // A plan lends slot j of a shared region's Array to member j (`BorrowRequest exclusiveEach:`,
    // transaction-local grants held from the admission to each establishment). Member j reads
    // slot j + offset: its predecessor's (offset −1, a preceding position's grant: a candidate
    // parks for its turn and then meets the slot returned, `OwnershipError`) or its successor's
    // (offset +1, a later position's grant: `OwnershipError` at once, no park).
    let doit = |offset: i64| {
        format!(
            "| k shared slots footprints t0 r e | k := {k}. shared := SharedRegion create. \
             slots := shared allocateDuring: [ Array new: k + 1 ]. \
             footprints := ((1 to: k) collect: [ :i | shared control registerRangeOf: slots from: i length: 1 ]) asArray. \
             t0 := SystemClock monotonicMillis. \
             r := Transaction atomic: [ ((1 to: k) asArray parallelCollect: [ :j | \
                 [ slots at: ((j + ({offset})) max: 1) ] on: OwnershipError do: [ :f | f return: 0 ] ] \
                 under: (BorrowRequest exclusiveEach: footprints)) asArray ]. \
             e := SystemClock monotonicMillis - t0. \
             r size = k ifFalse: [ Error signal: 'lost results' ]. {{ e }}"
        )
    };
    for n in [1u32, 15] {
        let doits = vec![
            (flags(Some(n), Some(0)), doit(-1)),
            (flags(Some(n), Some(16)), doit(-1)),
            (flags(Some(n), Some(0)), doit(1)),
            (flags(Some(n), Some(16)), doit(1)),
        ];
        let t = rounds(cli, args.runs, &doits);
        let parks = ((t[1][0] - t[0][0]) - (t[3][0] - t[2][0])) * 1e3 / k as f64;
        println!(
            "| {k} | {n} | {} | {} | {} | {} | {} | {} | {} |",
            f1(t[0][0]),
            f1(t[1][0]),
            f1(t[2][0]),
            f1(t[3][0]),
            f2(parks),
            f2(t[0][0] * 1e3 / k as f64),
            f2(t[2][0] * 1e3 / k as f64)
        );
    }
}

// ------------------------------------------------------------------------------------------
// scaling and conflict: G.5's program inside a transaction
// ------------------------------------------------------------------------------------------

/// G.5's inline loop (ADR-018 G.5; §34.4): `k` bodies of `l` iterations one after the other, the
/// loop the operation's speed-up is over. Since slice WS-J5b (D171) it runs as one future that the
/// doit waits for, so that its steps are not the doit's own: `manytalk run`'s step budget (200
/// million) counts the evaluating process's steps alone (ADR-028 O.4 item 3), compiled code
/// charges each instruction it executes (ADR-036 B.3), and the bodies sized by duration under the
/// JIT (L near 1 000 for 10 µs) would spend it at the doit's top level. Its temporaries are the
/// block's own; the fork and the join cost the loop microseconds of its second. Answers the sum.
fn inline_loop(l: u64, k: u64) -> String {
    format!(
        "[ | n m var t | n := {k}. m := {l}. t := 0. \
         1 to: n do: [ :j | | var acc | acc := 0. 1 to: m do: [ :i | acc := acc + (i * 2) ]. t := t + acc ]. \
         t ] future value"
    )
}

/// The calibration's probe (slice WS-J5b; D171): [`inline_loop`] of `k` bodies of L = `l` once
/// untimed and then `reps` times timed, as [`g5`] times it; answers each timed run's ms.
fn probe_doit(l: u64, k: u64, reps: usize) -> String {
    let warm = inline_loop(l, (k / 5).max(1));
    let timed = inline_loop(l, k);
    let mut doit = format!("| out var t0 var r | out := Array new: {reps}. r := {warm}. ");
    for i in 1..=reps {
        doit.push_str(&format!(
            "t0 := SystemClock monotonicMillis. r := {timed}. \
             out at: {i} put: SystemClock monotonicMillis - t0. "
        ));
    }
    doit.push_str("out");
    doit
}

/// A body sized by its duration (slice WS-J5b; D171; §34.4 E.3, E.6; ADR-018 G.5, ADR-020 Q.2,
/// D38): the L chosen and what its probes read.
#[derive(Clone, Copy, Debug)]
struct Calibration {
    /// The iterations per body chosen.
    l: u64,
    /// The last probe's median µs per body at `l`.
    us: f64,
    /// The probes run (each one `manytalk run`).
    probes: usize,
    /// The calibration's wall-clock time, ms, the processes' starts included.
    ms: f64,
    /// Whether the last probe read the median within the tolerance; when not, the rows print
    /// `L*`, the lines after the table say so and the bench says so on stderr.
    converged: bool,
}

impl Calibration {
    /// L as the tables print it: `L*` when the calibration did not converge.
    fn shown(&self) -> String {
        if self.converged {
            self.l.to_string()
        } else {
            format!("{}*", self.l)
        }
    }
}

/// A probe's timed runs: each about this many ms of bodies of the nominal duration.
const PROBE_MS: f64 = 50.0;
/// A probe's timed runs, of which the median is read.
const PROBE_REPS: usize = 5;
/// The calibration's aim: the median within ±5 % of the nominal duration (D171).
const CALIBRATION_TOLERANCE: f64 = 0.05;
/// The calibration's probes at most, the rough ones included.
const CALIBRATION_PROBES: usize = 6;

/// Sizes a body of `nominal_us` µs in the arm being read (slice WS-J5b; D171): the same binary,
/// `manytalk run` options `flags` (the operation's worker count) and environment (`MANYTALK_JIT`)
/// as the operation, so that one body's median time in the inline loop is the nominal duration
/// within ±5 %. Deterministic in form: a probe at G.5's interpreted L (5 iterations a µs, 0.2 µs
/// each), its bodies scaled up once or twice while its runs are too short to read on the image's
/// millisecond clock; then L scaled by nominal / measured and probed again, until a probe of
/// [`PROBE_MS`]-long runs reads the median within the tolerance, at most [`CALIBRATION_PROBES`]
/// probes in all; a calibration that gives up there is marked (`L*`, a note after the table and a
/// line on stderr). The JIT compiles each block literal at its own first activation (ADR-036 A.4),
/// so each timed run of a probe — like the g5 doit's inline loop, a literal of its own — pays its
/// own compilation once, a cost of microseconds against its 50 ms, and the untimed first run warms
/// what the runs share: the process, its worker, the image's pages and the doit method's code.
/// About half a second a body and worker count.
fn calibrate(cli: &Cli, flags: &[String], nominal_us: f64) -> Calibration {
    let started = Instant::now();
    let mut probes = 0;
    let probe = |l: u64, k: u64, probes: &mut usize| {
        *probes += 1;
        let mut ms = cli.run(flags, &probe_doit(l, k, PROBE_REPS));
        median(&mut ms) * 1e3 / k as f64
    };
    let k = ((PROBE_MS * 1e3 / nominal_us).ceil() as u64).max(1);
    let mut l = ((nominal_us * 5.0).round() as u64).max(1);
    let (mut rough, mut us) = (k, probe(l, k, &mut probes));
    while probes < 3 {
        let run_ms = us * rough as f64 / 1e3;
        if run_ms >= PROBE_MS / 2.0 {
            break;
        }
        rough = rough.saturating_mul((PROBE_MS / run_ms.max(0.5)).ceil().min(100.0) as u64);
        us = probe(l, rough, &mut probes);
    }
    let mut verified = rough == k;
    while probes < CALIBRATION_PROBES {
        if verified && (us - nominal_us).abs() <= CALIBRATION_TOLERANCE * nominal_us {
            break;
        }
        // A step scales L a hundredfold at most, so that a probe read as 0 ms runs no endless body.
        let scale = (nominal_us / us.max(1e-3)).clamp(0.01, 100.0);
        l = ((l as f64 * scale).round() as u64).max(1);
        us = probe(l, k, &mut probes);
        verified = true;
    }
    let converged = verified && (us - nominal_us).abs() <= CALIBRATION_TOLERANCE * nominal_us;
    if !converged {
        eprintln!(
            "family_costs: the {nominal_us} µs body did not converge in {probes} probes ({flags:?}):              L = {l} reads {us:.2} µs a body; its rows print L* (D171)"
        );
    }
    Calibration {
        l,
        us,
        probes,
        ms: started.elapsed().as_secs_f64() * 1e3,
        converged,
    }
}

/// G.5's doit (ADR-018 G.5): the inline loop ([`inline_loop`]) and the operation over `(1 to:
/// k)`, each timed; inside `Transaction atomic:` when `inside`; with every body incrementing the
/// shared counter `c` when `conflict`. It checks the results' sum (and the counter) and answers `{
/// inline. elapsed }`.
fn g5(l: u64, k: u64, inside: bool, conflict: bool) -> String {
    let count = if conflict {
        " c at: 1 put: (c at: 1) + 1."
    } else {
        ""
    };
    let op = format!(
        "(1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ].{count} acc ]"
    );
    let op = if inside {
        format!("Transaction atomic: [ {op} ]")
    } else {
        op
    };
    let check = if conflict {
        "(total = (results inject: 0 into: [ :a :b | a + b ])) & ((c at: 1) = k)"
    } else {
        "total = (results inject: 0 into: [ :a :b | a + b ])"
    };
    let inline = inline_loop(l, k);
    let doit = format!(
        "| k l t0 inline t1 results elapsed total c | k := {k}. l := {l}. \
         c := SharedStorage size: 1 initial: 0. t0 := SystemClock monotonicMillis. \
         total := {inline}. \
         inline := SystemClock monotonicMillis - t0. t1 := SystemClock monotonicMillis. \
         results := {op}. elapsed := SystemClock monotonicMillis - t1. \
         ({check}) ifFalse: [ Error signal: 'G.5 check' ]. {{ inline. elapsed }}"
    );
    watched_first(&doit)
}

/// `doit` with `--watched N` queues registered first (slice WS-K89): N queues of four, each
/// watched by the doit's process and kept alive until its end, none of them stored into by the
/// rows — an MCP-serving image's watchers, so that a store's announcement meets a registry that
/// is not empty. A build without `watchPuts` (one before the slice) registers none.
fn watched_first(doit: &str) -> String {
    let n = WATCHED.load(Ordering::Relaxed);
    if n == 0 {
        return doit.to_string();
    }
    let body = doit
        .strip_prefix("| ")
        .and_then(|rest| rest.split_once(" | "))
        .map(|(temps, rest)| (temps.to_string(), rest.to_string()));
    let (temps, rest) = body.expect("a doit that declares its temporaries");
    format!(
        "| {temps} watched | watched := (1 to: {n}) collect: [ :i | SharedQueue new: 4 producers: #one consumers: #one ]. \
         ((watched at: 1) respondsTo: #watchPuts) ifTrue: [ watched do: [ :q | q watchPuts ] ]. \
         {rest}"
    )
}

/// The worker counts of `scaling` and `conflict`: `--workers a,b,…` or 1, 2, 4, 8 and 15.
fn worker_counts(args: &Args) -> Vec<u32> {
    args.option("workers")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| vec![1, 2, 4, 8, 15])
}

fn scaling(cli: &Cli, args: &Args, conflict: bool) {
    let s = Section::start(if conflict {
        "scaling (Q.1, Q.2): G.5's 10 µs bodies inside `Transaction atomic:`, each incrementing one shared counter (full conflict), through `manytalk run`"
    } else {
        "scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`"
    });
    let runs = if args.quick { 1 } else { 3 };
    // Each body's name, its nominal µs and K; its L chosen by duration per worker count (slice
    // WS-J5b; D171: `calibrate`), no longer fixed (L = 5, 50, 500 until 0.8, G.5's interpreted
    // rate, which T0 and the JIT left far behind).
    let bodies: &[(&str, f64, u64)] = if conflict {
        // K = 50 000: every candidate re-executes, and twice 100 000 executions with the inline
        // loop passed `manytalk run`'s step budget (200 million) on one worker while it counted
        // every step its worker ran; since slice WS-K12 (ADR-028 O.4 item 3) it counts the doit's
        // own steps, and K stays 50 000 so that the rows compare with the earlier baselines'.
        &[("10 µs", 10.0, 50_000)]
    } else {
        &[
            ("1 µs", 1.0, 200_000),
            ("10 µs", 10.0, 100_000),
            ("100 µs", 100.0, 10_000),
        ]
    };
    println!(
        "| body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop | L | body, µs | µs per invocation, (elapsed − inline) / K |"
    );
    println!("|---|---:|---|---:|---:|---:|---:|---:|---:|");
    // Every row's speed-up, for the warm table's cold column (`--warm`).
    let mut cold: Vec<(&str, u32, &str, f64)> = Vec::new();
    // Every body's calibration per worker count, for the lines after the table and `--warm`.
    let mut sized: Vec<(&str, u32, Calibration)> = Vec::new();
    // ADR-027 C.2 (slice WS-P5.1): every timed run bracketed, a run read at the marking level
    // repeated (`--tries N`), the last try kept marked when every try was; `--brackets off` (or
    // `--quick`) runs them as before, back to back.
    let mut br = support::Bracketer::from_args(args);
    let mut bracket_rows: Vec<(String, Vec<support::Bracket>)> = Vec::new();
    for &(name, nominal, k) in bodies {
        if !conflict && !support::wants_body(args, name) {
            continue;
        }
        let k = args.scaled(k);
        for &n in &worker_counts(args) {
            // D171: L sized in the arm being read — this binary, this environment, n workers.
            let c = calibrate(cli, &flags(Some(n), None), nominal);
            sized.push((name, n, c));
            let (l, shown) = (c.l, c.shown());
            let mut doits = Vec::new();
            if !conflict {
                doits.push((
                    "outside a transaction (M4)",
                    (flags(Some(n), None), g5(l, k, false, false)),
                ));
            }
            doits.push((
                "inside, window 0",
                (flags(Some(n), Some(0)), g5(l, k, true, conflict)),
            ));
            doits.push((
                "inside, window 16",
                (flags(Some(n), Some(16)), g5(l, k, true, conflict)),
            ));
            let (t, brackets) = support::bracketed_rounds(
                &mut br,
                runs,
                &doits.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>(),
                |(flags, doit)| cli.run(flags, doit),
            );
            for ((op, _), b) in doits.iter().zip(brackets) {
                bracket_rows.push((format!("{name}, {n} workers, {op}"), b));
            }
            for ((op, _), r) in doits.iter().zip(&t) {
                println!(
                    "| {name} | {n} | {op} | {} | {} | {}× | {shown} | {} | {} |",
                    f1(r[0]),
                    f1(r[1]),
                    f2(r[0] / r[1]),
                    f2(r[0] * 1e3 / k as f64),
                    if n == 1 {
                        f2((r[1] - r[0]) * 1e3 / k as f64)
                    } else {
                        "-".into()
                    }
                );
                cold.push((name, n, op, r[0] / r[1]));
            }
        }
    }
    println!(
        "\nMedians of {runs}, the operations alternating run by run; K = 200 000, 100 000 and 10 000 bodies (G.5; the full conflict 50 000 of 10 µs). Each body sized by its duration (D171; §34.4): L, the iterations per body, chosen per body and worker count before the timed runs, in the same binary, settings and worker count, so that one body's median in the inline loop is the nominal µs within ±5 %; `body, µs` is the row's own inline loop over K. The inline loop runs as one future the doit waits for (its steps are not the doit's own: `manytalk run`'s step budget)."
    );
    print_sized(&sized);
    support::print_brackets(&bracket_rows, &br);
    if args.warm && !conflict {
        warm_checks(cli, args, &cold, &mut sized, &mut br);
    }
    s.end();
}

/// The calibrations after a table (slice WS-J5b; D171): per body and worker count, L, the last
/// probe's median and what the probes took.
fn print_sized(sized: &[(&str, u32, Calibration)]) {
    for (name, n, c) in sized {
        println!(
            "- {name}, {n} workers: L = {}; the probes' median {} µs a body ({} probes, {} ms){}",
            c.shown(),
            f2(c.us),
            c.probes,
            f1(c.ms),
            if c.converged {
                ""
            } else {
                " — **not converged**: the median outside ±5 % after the last probe (D171)"
            }
        );
    }
}

/// The calibration of body `name` (`nominal` µs) on `n` workers: the cold rows' (`sized`), else
/// measured now and kept there (`--warm` with `--bodies` leaving the checks' bodies out).
fn sized_for<'a>(
    cli: &Cli,
    sized: &mut Vec<(&'a str, u32, Calibration)>,
    name: &'a str,
    nominal: f64,
    n: u32,
) -> Calibration {
    if let Some(&(_, _, c)) = sized.iter().find(|(b, w, _)| *b == name && *w == n) {
        return c;
    }
    let c = calibrate(cli, &flags(Some(n), None), nominal);
    sized.push((name, n, c));
    c
}

/// One of the release gate's three checks (ADR-021 E.3, J.1 step 5; D38) as `scaling` measures
/// it, for `--warm`.
struct WarmCheck {
    /// The check as `tools/baseline_check.py` names it.
    check: &'static str,
    /// The body as the table above names it, its nominal µs (its L sized by duration, D171) and
    /// K.
    body: &'static str,
    nominal: f64,
    k: u64,
    /// The operation as the table above names it, and its window (`None` outside a
    /// transaction).
    operation: &'static str,
    window: Option<u32>,
}

const WARM_CHECKS: [WarmCheck; 3] = [
    WarmCheck {
        check: "G.5's 10 µs bodies outside a transaction",
        body: "10 µs",
        nominal: 10.0,
        k: 100_000,
        operation: "outside a transaction (M4)",
        window: None,
    },
    WarmCheck {
        check: "Q.2's 100 µs bodies inside one transaction",
        body: "100 µs",
        nominal: 100.0,
        k: 10_000,
        operation: "inside, window 16",
        window: Some(16),
    },
    WarmCheck {
        check: "G.5's 10 µs bodies inside one transaction",
        body: "10 µs",
        nominal: 10.0,
        k: 100_000,
        operation: "inside, window 16",
        window: Some(16),
    },
];

/// G.5's doit warm (ADR-022 J row 2; slice WS-P2.1): the cold doit's inline loop, then **three**
/// operations one after the other at the doit's top level — the check's own shape, the first of
/// them the cold operation (RESULTS.md, "Beside the experiment": the operation's place in the
/// doit moves it by a quarter on the release machine, so the warm shape keeps the top level and
/// adds no block around it) —, each timed and its results checked after all three; answers `{
/// inline. first. second. third }`.
fn g5_warm(l: u64, k: u64, inside: bool) -> String {
    let op = "(1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ]";
    let op = if inside {
        format!("Transaction atomic: [ {op} ]")
    } else {
        op.to_string()
    };
    let inline = inline_loop(l, k);
    format!(
        "| k l t0 inline t1 r1 e1 t2 r2 e2 t3 r3 e3 sum total c | k := {k}. l := {l}. \
         c := SharedStorage size: 1 initial: 0. t0 := SystemClock monotonicMillis. \
         total := {inline}. \
         inline := SystemClock monotonicMillis - t0. \
         t1 := SystemClock monotonicMillis. r1 := {op}. e1 := SystemClock monotonicMillis - t1. \
         t2 := SystemClock monotonicMillis. r2 := {op}. e2 := SystemClock monotonicMillis - t2. \
         t3 := SystemClock monotonicMillis. r3 := {op}. e3 := SystemClock monotonicMillis - t3. \
         sum := [ :r | r inject: 0 into: [ :a :b | a + b ] ]. \
         ((total = (sum value: r1)) & (total = (sum value: r2)) & (total = (sum value: r3))) \
             ifFalse: [ Error signal: 'G.5 check' ]. \
         {{ inline. e1. e2. e3 }}"
    )
}

/// The median of `values` as statistics has it — the middle value, or the mean of the two middle
/// values of an even count (the warm figure pools two operations a run); NaN for none.
fn middle(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// `scaling --warm` (slice WS-P2.1; ADR-022 J row 2, D40 question 4): the release gate's three
/// checks measured warm, three operations in one process, the first discarded and the median of
/// the rest, beside the cold rows of the table above, on every worker count of the section from 8
/// up (15 and 8 by default). The criterion stays the cold shape's (D40 question 4): this table is
/// reported, never checked.
fn warm_checks(
    cli: &Cli,
    args: &Args,
    cold: &[(&str, u32, &str, f64)],
    sized: &mut Vec<(&str, u32, Calibration)>,
    br: &mut support::Bracketer,
) {
    let runs = if args.quick { 1 } else { 3 };
    let counts = worker_counts(args);
    let mut warm_counts: Vec<u32> = counts.iter().copied().filter(|&n| n >= 8).collect();
    if warm_counts.is_empty() {
        warm_counts.extend(counts.iter().copied().max());
    }
    println!(
        "\n### The checks warm: three operations in one process, the first discarded\n\n| check | workers | inline loop, ms | first operation, ms | operations 2 and 3, ms | cold: the first operation's speed-up | warm: speed-up of operations 2 and 3 | cold: the row above | L | body, µs |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut bracket_rows: Vec<(String, Vec<support::Bracket>)> = Vec::new();
    let measured_before = sized.len();
    for &n in &warm_counts {
        // D171: each check's body sized as the cold rows' are, on n workers.
        let cs: Vec<Calibration> = WARM_CHECKS
            .iter()
            .map(|c| sized_for(cli, sized, c.body, c.nominal, n))
            .collect();
        let doits: Vec<(Vec<String>, String)> = WARM_CHECKS
            .iter()
            .zip(&cs)
            .map(|(c, cal)| {
                let k = args.scaled(c.k);
                (
                    flags(Some(n), c.window),
                    g5_warm(cal.l, k, c.window.is_some()),
                )
            })
            .collect();
        for (flags, doit) in &doits {
            let _ = cli.run(flags, doit);
        }
        br.forget();
        // Per check: the inline loops, the first operations and the later ones of every run, each
        // run bracketed as the cold rows' are (ADR-027 C.2).
        let mut samples: Vec<(Vec<f64>, Vec<f64>, Vec<f64>)> =
            vec![(Vec::new(), Vec::new(), Vec::new()); doits.len()];
        for _ in 0..runs {
            for ((flags, doit), (inline, first, later)) in doits.iter().zip(samples.iter_mut()) {
                let (v, bracket) = br.run(|| cli.run(flags, doit));
                bracket_rows.push((format!("warm, {n} workers"), vec![bracket]));
                inline.push(v[0]);
                first.push(v[1]);
                later.extend([v[2], v[3]]);
            }
        }
        for ((c, (inline, first, later)), cal) in
            WARM_CHECKS.iter().zip(samples.iter_mut()).zip(&cs)
        {
            let (i, f, w) = (middle(inline), middle(first), middle(later));
            let row = cold
                .iter()
                .find(|&&(b, workers, op, _)| b == c.body && workers == n && op == c.operation)
                .map_or("-".to_string(), |r| format!("{}×", f2(r.3)));
            println!(
                "| {} | {n} | {} | {} | {} | {}× | {}× | {row} | {} | {} |",
                c.check,
                f1(i),
                f1(f),
                f1(w),
                f2(i / f),
                f2(i / w),
                cal.shown(),
                f2(i * 1e3 / args.scaled(c.k) as f64),
            );
        }
    }
    print_sized(&sized[measured_before..]);
    println!(
        "\nMedians of {runs} runs, the three doits alternating run by run after a warm-up of each: the inline loop and the first operation of each run, and of operations 2 and 3 of every run pooled ({} values a row); each doit runs the cold doit's inline loop and then three operations at its top level, the first of them the cold shape. Reported beside the cold rows, never checked: the gate's criterion stays the cold shape's until the owner decides (D40 question 4).",
        runs * 2
    );
    support::print_brackets(&bracket_rows, br);
}

// ------------------------------------------------------------------------------------------
// recovery: re-executions in-process, a doom through `manytalk run`
// ------------------------------------------------------------------------------------------

/// Evaluates `doit` in `session` under `window`: answers the wall-clock ms of the evaluation (the
/// doit's compilation included, the same for every window; the in-process session has no
/// `SystemClock`) and the attempt ids the session drew meanwhile — one per outer attempt and per
/// member execution (ADR-020 A.1).
fn counted(session: &mut ExecSession, window: u32, doit: &str) -> (f64, u64) {
    session.interp.world.set_speculation_window(window);
    let mark = session.attempt_mark();
    let started = Instant::now();
    let _ = session.ints(doit);
    let ms = started.elapsed().as_secs_f64() * 1e3;
    (ms, session.attempts_since(mark))
}

fn recovery(cli: Option<&Cli>, args: &Args) {
    let s = Section::start(
        "conflict recovery (Q.1, ADR-020 E): re-executions in-process on the booted kernel image (one parallel worker), a doom through `manytalk run`",
    );
    let mut session = ExecSession::booted(Executors::Parallel(1));
    let k = args.scaled(20_000);
    let runs = args.runs;
    // Re-executions: every body increments the counter `c` and writes `n` cells of `s`, so that
    // each candidate's datum of `c` is contradicted and it re-executes as the head (E.1).
    let conflict = |n: usize| {
        format!(
            "| k l c s r | k := {k}. l := 50. c := SharedStorage size: 1 initial: 0. \
             s := SharedStorage size: {} initial: 0. \
             r := Transaction atomic: [ (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. \
                 1 to: l do: [ :i | acc := acc + (i * 2) ]. c at: 1 put: (c at: 1) + 1. \
                 1 to: {n} do: [ :i | s at: i put: j ]. acc ] ]. \
             (c at: 1) = k ifFalse: [ Error signal: 'lost increments' ]. {{ r size }}",
            n.max(1)
        )
    };
    println!(
        "| redo entries per execution | window | elapsed, ms ({k} members of about 10 µs) | member executions | re-executions | µs per re-execution beyond window 0 |"
    );
    println!("|---:|---:|---:|---:|---:|---:|");
    for n in [0usize, 16, 256] {
        let doit = conflict(n);
        let _ = counted(&mut session, 16, &doit);
        let (mut e, mut x) = ([Vec::new(), Vec::new()], [Vec::new(), Vec::new()]);
        for _ in 0..runs {
            for (w, window) in [0u32, 16].into_iter().enumerate() {
                let (ms, ids) = counted(&mut session, window, &doit);
                e[w].push(ms);
                x[w].push(ids.saturating_sub(1) as f64);
            }
        }
        let (e0, e16) = (median(&mut e[0]), median(&mut e[1]));
        let (x0, x16) = (median(&mut x[0]), median(&mut x[1]));
        for (window, el, ex) in [(0, e0, x0), (16, e16, x16)] {
            let extra = if window == 16 && x16 > x0 {
                f2((e16 - e0) / (x16 - x0) * 1e3)
            } else {
                "-".into()
            };
            println!(
                "| {n} | {window} | {} | {ex} | {} | {extra} |",
                f1(el),
                ex - k as f64
            );
        }
    }
    drop(session);
    let Some(cli) = cli else {
        println!("\nThe doom needs the release `manytalk` (its task sleeps on `SystemClock`).");
        s.end();
        return;
    };
    // A doom: the parent reads `t`, every member reads `t` first; a task writes `t` after `d` ms
    // (or `u`, which nothing reads, for the baseline), so the next member's read extends and finds
    // the parent's retained read stale (E.3): the family is abandoned, the transaction retried.
    // The task answers the frontier its write met (the family's entry in `RuntimeDiagnostics
    // attempts`), the parent the retries its record counted.
    let doom = |d: u64, n: usize, write: &str| {
        format!(
            "| k l t u s task t0 r e retries | k := {k}. l := 50. t := SharedStorage size: 1 initial: 0. \
             u := SharedStorage size: 1 initial: 0. s := SharedStorage size: {} initial: 0. \
             Processor activeProcess name: 'f43doom'. t0 := SystemClock monotonicMillis. \
             task := Task execute: [ | rows written | SystemClock sleepMillis: {d}. {write} at: 1 put: 1. \
                 written := SystemClock monotonicMillis - t0. \
                 rows := RuntimeDiagnostics attempts select: [ :row | (row at: 17) notNil ]. \
                 written * 100000000 + (rows isEmpty ifTrue: [ 0 ] ifFalse: [ (rows first at: 17) at: 3 ]) ]. \
             r := Transaction atomic: [ t at: 1. ((1 to: k) parallelCollect: [ :j | | var acc | t at: 1. \
                 acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. \
                 1 to: {n} do: [ :i | s at: i put: j ]. acc ]) size + \
                 ((RuntimeDiagnostics attempts detect: [ :row | (row at: 2) = 'f43doom' ]) at: 3) ]. \
             e := SystemClock monotonicMillis - t0. retries := r - k. \
             {{ e. task value. retries }}",
            n.max(1)
        )
    };
    println!(
        "\n| members' redo entries | the write, ms after the start | members established at the write | elapsed without a doom, ms | elapsed with the doom, ms | retries | the doom's cost beyond the work it discards, ms |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|");
    let one = flags(Some(1), Some(16));
    for n in [0usize, 64] {
        let base = doom(1, n, "u");
        let full = cli.run(&one, &base)[0] as u64;
        for d in [full / 4, full / 2, 3 * full / 4] {
            let doomed = doom(d.max(1), n, "t");
            let (mut eb, mut ed, mut wr, mut fr, mut rt) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let _ = cli.run(&one, &doomed);
            for _ in 0..runs {
                eb.push(cli.run(&one, &base)[0]);
                let v = cli.run(&one, &doomed);
                ed.push(v[0]);
                wr.push((v[1] / 1e8).floor());
                fr.push(v[1] % 1e8);
                rt.push(v[2]);
            }
            let (b, e, w, f, r) = (
                median(&mut eb),
                median(&mut ed),
                median(&mut wr),
                median(&mut fr),
                median(&mut rt),
            );
            println!(
                "| {n} | {w} | {f} | {} | {} | {r} | {} |",
                f1(b),
                f1(e),
                f1(e - w - b)
            );
        }
    }
    println!(
        "\nA doom discards the established members' work, which the retry does again: the last column is the elapsed time with the doom less the write's time (the work done before it, as the task read the clock) and the elapsed time without a doom (the retry), so it holds the doom's own cost — the next member's read meeting the write, the abandonment, the outer rollback and re-entry —, within the millisecond clock's resolution; one parallel worker, members of about 10 µs, medians of {runs}."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// The tm level: a family of records driven through `mt_authority::tm`
// ------------------------------------------------------------------------------------------

/// A booted session with a pool of `SharedStorage` cells, its tables and world.
struct Tm {
    session: Session,
    pool: usize,
    tables: Arc<SharedTables>,
    world: Arc<World>,
}

/// Cells in the pool.
const POOL: usize = 1 << 16;

impl Tm {
    fn open() -> Tm {
        let mut session = Session::open();
        let pool = session.storage(POOL);
        let (tables, world) = (session.tables(), session.world());
        Tm {
            session,
            pool,
            tables,
            world,
        }
    }

    fn storage(&self) -> Oop {
        self.session.pinned(self.pool)
    }

    fn heap(&self) -> &Heap {
        &self.session.heap
    }

    /// A parent attempt that read the cells `rp` (R_P) and wrote the cells `wp` (P), frozen into
    /// a family of `positions` positions (ADR-020 C.1–C.2).
    fn family(
        &self,
        rp: std::ops::Range<usize>,
        wp: std::ops::Range<usize>,
        positions: u32,
    ) -> (Attempt, Arc<TxFamily>) {
        let mut parent = attempt(&self.world);
        let storage = self.storage();
        for i in rp {
            tx(&mut parent)
                .read(&self.tables, self.heap(), cell(storage, i))
                .expect("a parent read");
        }
        for i in wp {
            tx(&mut parent)
                .write(self.heap(), cell(storage, i), int(1))
                .expect("a parent write");
        }
        let frozen = FrozenView {
            redo: FrozenRedo::freeze(&mut parent.redo).expect("the freeze"),
            reads: FrozenReads::freeze(&mut parent.reads).expect("the freeze"),
        };
        let family = Arc::new(TxFamily::new(
            Arc::new(TxRoot::new(parent.age)),
            parent.id,
            Pid(0),
            ScopeIdx::new(1, 1),
            positions,
            0,
            parent.rv,
            frozen,
        ));
        (parent, family)
    }

    /// A member's record at `position` (B.3): a fresh id, the transaction's age, the family's rv.
    fn member(
        &self,
        parent: &Attempt,
        family: &Arc<TxFamily>,
        position: u32,
        mode: MemberMode,
    ) -> Attempt {
        let id = self.world.next_attempt_id().expect("an attempt id");
        let mut record = Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 0,
            },
            0,
            family.rv.load(Ordering::SeqCst),
            parent.code_epoch,
            EntryCheckpoint::default(),
        );
        record.age = parent.age;
        record.parent = Some(parent.id);
        record.member = Some(MemberLink {
            family: Arc::clone(family),
            position,
            mode,
        });
        record
    }
}

/// The TM state of a member's record reading through its family's view, as `mt_interp`'s `tx()`
/// builds it (WS-F4.1, WS-T4.2).
fn member_tx(a: &mut Attempt) -> Tx<'_> {
    let Attempt {
        age,
        rv,
        reads,
        redo,
        member,
        witness,
        ..
    } = a;
    let link = member.as_ref().expect("a member's record");
    Tx::new(*age, rv, reads, redo).with_view(
        ViewRef {
            family: &*link.family,
            head: link.mode == MemberMode::Head,
        },
        witness,
    )
}

/// A verdict entry about the tag `t`, decided by the parent (holds by construction, D.3).
fn verdict(t: u32) -> VerdictEntry {
    VerdictEntry {
        subject: VerdictSubject::Tag(Tag(t)),
        op: VerdictOp::Read,
        verdict: VerdictOutcome::Admitted,
        decider: Decider::Parent,
    }
}

/// What one member contributes: its reads, writes, undo and verdict entries; its reads start at
/// cell `from` of the pool, its writes at `POOL / 2`.
#[derive(Clone, Copy, Debug)]
struct Contribution {
    reads: usize,
    writes: usize,
    undo: usize,
    verdicts: usize,
    mode: MemberMode,
}

/// Builds `members` contributions in a fresh family (reads of member `i` from cell `from(i)`),
/// then validates and establishes them in logical order, the whole loop timed —
/// `tm::validate_contribution`, `Delta::establish` and the parent's undo append —; answers the ns
/// per establishment and the family's R_est and D sizes after the last.
fn establishments(
    tm: &Tm,
    members: u32,
    c: Contribution,
    from: impl Fn(u32) -> usize,
) -> (f64, usize, usize) {
    let (mut parent, family) = tm.family(0..0, 0..0, members);
    let storage = tm.storage();
    let heap = tm.heap();
    let records: Vec<Attempt> = (0..members)
        .map(|position| {
            let mut record = tm.member(&parent, &family, position, c.mode);
            let first = from(position);
            for i in 0..c.reads {
                member_tx(&mut record)
                    .read(&tm.tables, heap, cell(storage, (first + i) % (POOL / 2)))
                    .expect("a member read");
            }
            for i in 0..c.writes {
                member_tx(&mut record)
                    .write(heap, cell(storage, POOL / 2 + i), int(i as i64))
                    .expect("a member write");
            }
            for i in 0..c.undo {
                record.undo.append(&[UndoEntry {
                    location: Location::Cell { storage, index: i },
                    old: Undone::Oop(int(0)),
                }]);
            }
            for v in 0..c.verdicts {
                record.witness.record_verdict(verdict(v as u32 + 1));
            }
            record
        })
        .collect();
    let candidate = c.mode == MemberMode::Candidate;
    let started = Instant::now();
    for (position, record) in records.iter().enumerate() {
        let position = position as u32;
        let validation = tm::validate_contribution(
            &tm.tables,
            heap,
            &*family,
            record.rv,
            &record.reads,
            &record.witness,
            candidate,
            |s, j| family.precedes(s, j, position),
        );
        assert_eq!(validation, Validation::Valid, "{c:?}");
        family
            .delta
            .lock()
            .expect("the delta lock")
            .establish(heap, Some(&record.redo), &record.reads)
            .expect("an establishment");
        parent.undo.append(record.undo.entries());
    }
    let ns = started.elapsed().as_nanos() as f64 / f64::from(members);
    drop(records);
    let delta = family.delta.lock().expect("the delta lock");
    (ns, delta.reads.len(), delta.redo.len())
}

fn acceptor(args: &Args) {
    let s = Section::start(
        "the acceptor (Q.1, ADR-020 D.1–D.4): an establishment's validation and merge by contribution size, R_est's deduplication, the fold, a family extension; in-process, tm level",
    );
    let tm = Tm::open();
    let members = if args.quick { 200 } else { 2_000 };
    let head = Contribution {
        reads: 0,
        writes: 0,
        undo: 0,
        verdicts: 0,
        mode: MemberMode::Head,
    };
    println!(
        "| contribution ({members} members, each its own cells) | ns per establishment (median) | R_est after the last | D after the last |"
    );
    println!("|---|---:|---:|---:|");
    let mut rows: Vec<(String, Contribution)> = vec![("empty (a head)".into(), head)];
    for n in [1usize, 16, 256] {
        rows.push((
            format!("{n} read-set entries"),
            Contribution { reads: n, ..head },
        ));
    }
    for n in [1usize, 16, 256] {
        rows.push((
            format!("{n} redo entries (the same cells in every member)"),
            Contribution { writes: n, ..head },
        ));
    }
    for n in [16usize, 256] {
        rows.push((
            format!("{n} undo entries"),
            Contribution { undo: n, ..head },
        ));
    }
    for n in [16usize, 256] {
        rows.push((
            format!("{n} verdict entries (D.2's item 3)"),
            Contribution {
                verdicts: n,
                ..head
            },
        ));
    }
    for n in [16usize, 256] {
        rows.push((
            format!("a candidate's {n} reads with their datums (item 2 against D)"),
            Contribution {
                reads: n,
                writes: 16,
                mode: MemberMode::Candidate,
                ..head
            },
        ));
    }
    for (name, c) in &rows {
        let stride = c.reads.max(1);
        let (ns, rest, d) = establishments(&tm, members, *c, |i| i as usize * stride);
        println!("| {name} | {} | {rest} | {d} |", f1(ns));
    }
    // R_est's deduplication (F.6): each of `members` members reads 16 inputs; `shared` members
    // read each input.
    println!(
        "\n| members reading one input ({members} members, 16 reads each) | ns per establishment | R_est after the last |"
    );
    println!("|---:|---:|---:|");
    for shared in [1u32, 16, members] {
        let c = Contribution { reads: 16, ..head };
        let (ns, rest, _) = establishments(&tm, members, c, |i| (i / shared) as usize * 16);
        println!("| {shared} | {} | {rest} |", f1(ns));
    }
    // The fold by family size (C.6): R_P ∪ R_est into the parent's read set, D into its redo
    // buffer (nothing owned, so nothing in place).
    println!(
        "\n| family (16 reads and 4 redo entries per member, its own cells) | fold, µs | R_est | D |"
    );
    println!("|---:|---:|---:|---:|");
    let sizes: &[u32] = if args.quick {
        &[16, 256]
    } else {
        &[16, 256, 4_096]
    };
    for &size in sizes {
        let mut samples = Vec::new();
        let (mut rest, mut d) = (0, 0);
        for _ in 0..args.runs {
            let (mut parent, family) = tm.family(0..0, 0..0, size);
            let storage = tm.storage();
            let heap = tm.heap();
            for position in 0..size {
                let mut record = tm.member(&parent, &family, position, MemberMode::Head);
                for i in 0..16 {
                    member_tx(&mut record)
                        .read(
                            &tm.tables,
                            heap,
                            cell(storage, (position as usize * 16 + i) % (POOL / 2)),
                        )
                        .expect("a read");
                }
                for i in 0..4 {
                    member_tx(&mut record)
                        .write(
                            heap,
                            cell(storage, POOL / 2 + (position as usize * 4 + i) % (POOL / 2)),
                            int(1),
                        )
                        .expect("a write");
                }
                family
                    .delta
                    .lock()
                    .expect("the delta lock")
                    .establish(heap, Some(&record.redo), &record.reads)
                    .expect("an establishment");
            }
            let mut delta = family.delta.lock().expect("the delta lock");
            (rest, d) = (delta.reads.len(), delta.redo.len());
            let family_rv = family.rv.load(Ordering::SeqCst);
            let started = Instant::now();
            Tx::new(
                parent.age,
                &mut parent.rv,
                &mut parent.reads,
                &mut parent.redo,
            )
            .fold(
                heap,
                (&family.frozen.redo, &family.frozen.reads),
                &mut delta,
                family_rv,
                |_| false,
            )
            .expect("the fold");
            samples.push(started.elapsed().as_secs_f64() * 1e6);
        }
        println!("| {size} | {} | {rest} | {d} |", f2(median(&mut samples)));
    }
    // A family extension (D.1 step 1, C.4–C.5): sample, revalidate R_P ∪ R_est, raise.
    println!("\n| retained reads, R_P + R_est | ns per family extension |");
    println!("|---:|---:|");
    for (rp, rest) in [
        (0usize, 0usize),
        (64, 0),
        (0, 64),
        (512, 512),
        (4_096, 4_096),
    ] {
        let (parent, family) = tm.family(0..rp, 0..0, 1);
        if rest > 0 {
            let mut record = tm.member(&parent, &family, 0, MemberMode::Head);
            for i in 0..rest {
                member_tx(&mut record)
                    .read(&tm.tables, tm.heap(), cell(tm.storage(), POOL / 4 + i))
                    .expect("a read");
            }
            family
                .delta
                .lock()
                .expect("the delta lock")
                .establish(tm.heap(), None, &record.reads)
                .expect("an establishment");
        }
        let base = family.rv.load(Ordering::SeqCst);
        let rounds = if args.quick { 200 } else { 2_000 };
        let mut samples = Vec::new();
        for _ in 0..args.runs.max(3) {
            let started = Instant::now();
            for _ in 0..rounds {
                family.rv.store(base, Ordering::SeqCst);
                tm::extend_family(&tm.tables, tm.heap(), &*family, base + 1)
                    .expect("the retained reads hold");
            }
            samples.push(started.elapsed().as_nanos() as f64 / rounds as f64);
        }
        println!("| {rp} + {rest} | {} |", f1(median(&mut samples)));
    }
    let _ = black_box(&tm);
    s.end();
}

// ------------------------------------------------------------------------------------------
// witness: verdict entries and datums
// ------------------------------------------------------------------------------------------

fn witness(args: &Args) {
    let s = Section::start(
        "the authority witness (Q.1, ADR-020 D.2–D.3; D35 question 10): recording verdict entries and datums, D.2's items 2 and 3; in-process, tm level",
    );
    let tm = Tm::open();
    let storage = tm.storage();
    let n = if args.quick { 2_000 } else { 50_000 };
    let mut log = WitnessLog::new();
    let time = |log: &mut WitnessLog, f: &mut dyn FnMut(&mut WitnessLog)| {
        let mut samples = Vec::new();
        for _ in 0..args.runs.max(3) {
            log.clear();
            let started = Instant::now();
            f(log);
            samples.push(started.elapsed().as_nanos() as f64 / n as f64);
        }
        median(&mut samples)
    };
    let distinct = time(&mut log, &mut |log| {
        for v in 0..n {
            black_box(log.record_verdict(verdict(v as u32 + 1)));
        }
    });
    let duplicate = time(&mut log, &mut |log| {
        for _ in 0..n {
            black_box(log.record_verdict(verdict(7)));
        }
    });
    let datum = |i: usize| WitnessEntry {
        location: cell(storage, i),
        datum: int(i as i64).raw(),
        reference: true,
    };
    let datums = time(&mut log, &mut |log| {
        for i in 0..n {
            black_box(log.record_datum(datum(i)));
        }
    });
    let repeated = time(&mut log, &mut |log| {
        for _ in 0..n {
            black_box(log.record_datum(datum(3)));
        }
    });
    println!("| witness operation ({n} per run) | ns per entry |");
    println!("|---|---:|");
    println!(
        "| a verdict entry recorded (the slow path's record, its filter missed) | {} |",
        f2(distinct)
    );
    println!(
        "| a verdict entry the filter drops (a duplicate) | {} |",
        f2(duplicate)
    );
    println!("| a candidate's datum recorded | {} |", f2(datums));
    println!(
        "| a datum the filter drops (a re-read of the same word) | {} |",
        f2(repeated)
    );
    // D.2's item 3 over n verdict entries, item 2 over n datums against a D of n entries.
    log.clear();
    for v in 0..n {
        log.record_verdict(verdict(v as u32 + 1));
    }
    let repeat = 20;
    let mut samples = Vec::new();
    for _ in 0..args.runs.max(3) {
        let started = Instant::now();
        for _ in 0..repeat {
            // A predicate the compiler cannot fold, so the scan stays (every entry's decider is
            // the parent's here: the scan's own cost, D.2's item 3 for a head or a candidate
            // that met no preceding position's grant).
            assert!(tm::verdicts_hold(black_box(&log), |_, j| black_box(j) == u32::MAX));
        }
        samples.push(started.elapsed().as_nanos() as f64 / (n * repeat) as f64);
    }
    println!(
        "| D.2's item 3, per verdict entry (`verdicts_hold`) | {} |",
        f2(median(&mut samples))
    );
    log.clear();
    let mut delta = Delta::new();
    for i in 0..n {
        log.record_datum(datum(i));
        delta
            .redo
            .put_layered(tm.heap(), cell(storage, i), int(i as i64), None, 0);
    }
    let mut samples = Vec::new();
    for _ in 0..args.runs.max(3) {
        let started = Instant::now();
        for _ in 0..repeat {
            assert!(tm::witness_holds(tm.heap(), black_box(&log), &delta));
        }
        samples.push(started.elapsed().as_nanos() as f64 / (n * repeat) as f64);
    }
    println!(
        "| D.2's item 2, per datum, D holding {n} entries (`witness_holds`) | {} |",
        f2(median(&mut samples))
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// heap: relabels, discards and the nested first chunk
// ------------------------------------------------------------------------------------------

const W0: WorkerId = WorkerId(0);

/// A heap large enough that the bench's chunks never trigger a collection (which would compact
/// the parent's list).
fn big_heap() -> Heap {
    Heap::new(HeapConfig {
        initial_words: 1 << 26,
        max_words: 1 << 27,
        workers: 1,
        ..HeapConfig::default()
    })
}

/// Opens `label` nested on the worker, allocates one small object in it (one 128-word chunk),
/// and ends it.
fn one_chunk(heap: &mut Heap, roots: &mut RootSet, label: AttemptId) {
    heap.begin_nested_attempt(W0, label);
    let object = heap
        .alloc(
            W0,
            roots,
            AllocRequest::pointers(ClassIndex::new(1).expect("a class"), 2),
        )
        .expect("an object");
    black_box(object);
    heap.end_attempt(W0, label).expect("the label ends");
}

fn heap_costs(args: &Args) {
    let s = Section::start(
        "the heap's share (Q.1, ADR-020 A.5): a relabel into the parent's label and a discard per member or layer, and the nested first chunk's unused space; in-process",
    );
    let members: u64 = if args.quick { 10_000 } else { 100_000 };
    let report = [1_000u64, 10_000, members];
    let parent = AttemptId(1);
    // In order: each member's chunk opened after every chunk in the parent's list (window 0).
    let window_ns = {
        let (mut heap, mut roots) = (big_heap(), RootSet::new());
        one_chunk(&mut heap, &mut roots, parent);
        let (mut spent, mut at) = (Duration::ZERO, Vec::new());
        for m in 0..members {
            let label = AttemptId(100 + m);
            one_chunk(&mut heap, &mut roots, label);
            let t = Instant::now();
            heap.commit_attempt(label, Some(parent))
                .expect("the relabel");
            spent += t.elapsed();
            if report.contains(&(m + 1)) {
                at.push((m + 1, spent.as_nanos() as f64 / (m + 1) as f64));
            }
        }
        at
    };
    // Interleaved as a window of 16 candidates leaves them: 16 labels open a chunk each in turn,
    // three rounds, then each is relabelled in position order, its chunks among its successors'.
    let interleaved_at = {
        let (mut heap, mut roots) = (big_heap(), RootSet::new());
        one_chunk(&mut heap, &mut roots, parent);
        let (mut spent, mut done, mut next, mut at) = (Duration::ZERO, 0u64, 100u64, Vec::new());
        while done < members {
            let labels: Vec<AttemptId> = (0..16).map(|i| AttemptId(next + i)).collect();
            next += 16;
            for _round in 0..3 {
                for &label in &labels {
                    one_chunk(&mut heap, &mut roots, label);
                }
            }
            for &label in &labels {
                let t = Instant::now();
                heap.commit_attempt(label, Some(parent))
                    .expect("the relabel");
                spent += t.elapsed();
                done += 1;
                if report.contains(&done) {
                    at.push((done, spent.as_nanos() as f64 / done as f64));
                }
            }
        }
        at
    };
    // Discards: a member's label of one chunk.
    let discard = {
        let (mut heap, mut roots) = (big_heap(), RootSet::new());
        let mut spent = Duration::ZERO;
        for m in 0..members {
            let label = AttemptId(100 + m);
            one_chunk(&mut heap, &mut roots, label);
            let t = Instant::now();
            heap.discard_attempt(label).expect("the discard");
            spent += t.elapsed();
        }
        spent
    };
    println!(
        "| members relabelled into the parent so far | ns per relabel, chunks in order | ns per relabel, a window's candidates' chunks interleaved (3 each) |"
    );
    println!("|---:|---:|---:|");
    for (k, (n, ns)) in window_ns.iter().enumerate() {
        let other = interleaved_at.get(k).map_or("-".into(), |&(_, v)| f1(v));
        println!("| {n} | {} | {other} |", f1(*ns));
    }
    println!(
        "\nA discard of a member's or layer's label of one chunk: {} ns ({members} discards). A layer's merge is the same relabel, into the enclosing label.",
        f1(discard.as_nanos() as f64 / members as f64)
    );
    // A member's first chunk's unused space: G.5's members on the booted image, before any
    // collection, their first chunks (MEMBER_CHUNK_WORDS words since slice WS-A11.2,
    // NESTED_CHUNK_WORDS before) found in the chunk table, and the chunks of twice that size a
    // refill opens (ADR-021 E.4 d: the first chunk is the smaller that costs G.5's bodies none).
    let first = MEMBER_CHUNK_WORDS;
    let mut session = ExecSession::booted(Executors::Parallel(1));
    for (l, k) in [(5u64, 2_000u64), (50, 2_000)] {
        let collections = session.heap.stats().collections;
        let before = session.heap.chunks().len();
        let _ = session.ints(&format!(
            "| k l r | k := {k}. l := {l}. r := Transaction atomic: [ (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ] ]. {{ r size }}"
        ));
        if session.heap.stats().collections != collections {
            println!(
                "\n_L = {l}: a collection ran during the operation; its chunks were compacted, nothing to count._"
            );
            continue;
        }
        let chunks = session.heap.chunks();
        let firsts: Vec<_> = chunks[before..]
            .iter()
            .filter(|c| c.end - c.start == first)
            .collect();
        let refills = chunks[before..]
            .iter()
            .filter(|c| c.end - c.start == 2 * first)
            .count();
        let used: usize = firsts.iter().map(|c| c.top - c.start).sum();
        let unused = (first * firsts.len() - used) as f64;
        println!(
            "\nG.5's bodies (L = {l}), {k} members inside a transaction: {} first chunks of {first} words, {} words used each on average, so {} words ({} bytes) per member stay unused until the next collection ({} KiB over the operation); {refills} chunks of {} words (refills).",
            firsts.len(),
            f1(used as f64 / firsts.len().max(1) as f64),
            f1(unused / firsts.len().max(1) as f64),
            f1(unused * 8.0 / firsts.len().max(1) as f64),
            f1(unused * 8.0 / 1024.0),
            2 * first
        );
    }
    s.end();
}

fn main() {
    let args = Args::parse();
    if let Some(n) = args.option("watched") {
        WATCHED.store(n.parse().expect("--watched N"), Ordering::Relaxed);
    }
    support::header(
        "ADR-020 Q: what closed child transactions cost (mt-conformance bench `family_costs`)",
        &args,
    );
    let image = [
        "layers", "members", "reads", "recovery", "parks", "scaling", "conflict",
    ]
    .iter()
    .any(|s| args.wants(s));
    let cli = if image { Cli::locate(&args) } else { None };
    if let Some(cli) = &cli {
        println!(
            "- binary {}; image {}\n",
            cli.manytalk.display(),
            cli.image.display()
        );
        if args.wants("layers") {
            layers(cli, &args);
        }
        if args.wants("members") {
            members(cli, &args);
        }
        if args.wants("reads") {
            reads(cli, &args);
        }
        if args.wants("parks") {
            parks(cli, &args);
        }
    }
    if args.wants("recovery") {
        recovery(cli.as_ref(), &args);
    }
    if args.wants("acceptor") {
        acceptor(&args);
    }
    if args.wants("witness") {
        witness(&args);
    }
    if args.wants("heap") {
        heap_costs(&args);
    }
    if let Some(cli) = &cli {
        if args.wants("scaling") {
            scaling(cli, &args, false);
        }
        if args.wants("conflict") {
            scaling(cli, &args, true);
        }
    }
}
