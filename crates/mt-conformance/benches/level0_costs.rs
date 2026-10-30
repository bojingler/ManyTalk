//! ADR-022 G.1's bench (slice WS-P2.1; §34.4 "speculative bookkeeping", "fallback progress" and
//! the win): what restricted Level 0 costs and gains a Smalltalk program — the flag on (`manytalk
//! run --level0`) against the flag off, the same binary alternating run by run (G.2). Its numbers
//! go into the sibling section of `benches/RESULTS.md`, "ManyTalk 0.2: restricted Level 0 behind
//! `--level0`", whose heading does not name the §34.4 baseline (G.1), so `tools/baseline_check.py`
//! keeps reading the flag-off baseline.
//!
//! Every doit is Smalltalk through the release `manytalk run`, as `family_costs` and `sched_costs`
//! run theirs: it first defines the bench's class, `Level0Bench` (a fresh identity class of the
//! category `Level0-Bench`, its methods compiled by the in-image compiler and installed, ADR-021
//! B.1, C.3) — whose methods are the sends a row speculates on —, then times its loop with
//! `SystemClock monotonicMillis`, checks its result and answers `{ ms }` followed by the deltas of
//! `RuntimeDiagnostics levelZero`'s fourteen counts over the timed loop (N.1: candidates, attempts,
//! accepted, dropped and the drops by cause, helped, waited, rewinds, suppressed, live attempts).
//!
//! Sections (`--only` picks them by name, G.1's table):
//!
//! - `attempt`: a pure send of about 1 µs (`one:`, five iterations of G.5's body) issued and
//!   observed at once, on one worker (helped by the continuation) and on 15 (handed off and waited
//!   for), against the same send inline (the flag off); µs per attempt and ns per send.
//! - `handoff`: a send of 0 µs (`zero:`, a loop of no iteration) observed at once on 15 workers:
//!   the round trip issue → wake → run → publish → wake back; µs per round trip and the share of
//!   attempts the continuation ran itself (`helped`).
//! - `idle`: the flag on and no candidate taken — C.1's dispatch-bound `Plain` loop (`tx_costs`'
//!   loop) verbatim, the same loop over a method the summary rejects (`rejected:`, a store into an
//!   instance variable) and over a `MAY_SPECULATE` method under the predictor's floor (`pure:`, no
//!   loop and no send), under the reference executor as `tx_costs` runs the loop, over three
//!   environment sizes (`--pads`, default 0, 1 280 and 2 560 bytes: E.2's trap); the cost in
//!   per cent of the flag-off loop (G.5's rule ii: at most 2 %), per size and their median.
//! - `thrash`: fallback progress — a send whose every attempt a guard drops (`guarded:`, 50 µs of
//!   pure work, then a read of a class-side `var` instance variable, a shared cell) with a short
//!   prefix and with a long one (500 µs of pure work between the send and the barrier, all of it
//!   replayed by the rewind, C.7), and a pure 50 µs send observed at once (no overlap); the time
//!   with the flag on over the flag off, `suppressed`, and the attempts tried per suppression.
//! - `kernels`: the win — the n-way kernel `a := self f1: 1. b := self f2: 2. … ^ last := a + b +
//!   …` for n = 2, 4 and 8 (the store makes the summary reject the kernel itself, so its own send
//!   is never a candidate and its n sends are), bodies of about 10, 100 and 1 000 µs (pure loops
//!   shaped as G.5's bodies inside one method, odd `f`s over Integers and even ones over Floats),
//!   `f1:` … `f8:` as class-side methods (a class receiver) and as instance-side methods of an
//!   ordinary object (which `NO_RECEIVER_READ` admits, C.1), under the reference executor (1.0×
//!   expected) and on 1, 4, 8 and 15 workers; speed-up = flag-off time / flag-on time.
//! - `collect`: a pure `collect:` over an `Interval` (a `ValueSequence`) of 1 000 elements, each
//!   block sending a 100 µs body; the speed-up (none expected in M8, D.5).
//! - `corpus`: the corpus's own work — `manytalk test` under each executor, `manytalk verify corpus
//!   --fixpoint --parallel`, the stage-6 soak's selection over 20 parallel seeds (`manytalk test
//!   --parallel --seeds 1..20` with `scripts/stage6-gate.sh`'s soak filters) — wall times flag off
//!   and on, and the counts of one pass of the soak's selection composed under `--level0` (one
//!   `manytalk run --workers 15 --level0` per test class, every selected test a `Task`, as
//!   `gc_costs`' `soak` composes it): how much the corpus speculates at all.
//!
//! Before its table each section prints the candidacy summary (B.3, `summary::candidacy`) of the
//! methods its rows send, computed in-process from this tree's corpus and the bench's sources, with
//! what C.1 and H.2's stream defaults make of each: rejected by the summary, not admitted, under
//! the predictor's floor, or a candidate.
//!
//! **On slice M8.0's base nothing speculates**: the `Level0` mode is a skeleton whose steps are
//! `Plain`'s, so every attempt count is 0 and every ratio is the dispatch's cost alone — 1.0×
//! within the runs' spread — and each section says so under its table. The `idle` rows measure
//! exactly that on M8.0: `run_for`'s `Level0` arm against its `Plain` arm.
//!
//! Options: `--runs N` (G.2: 5), `--workers a,b,…` (the parallel executor's worker counts of
//! `attempt`, `thrash`, `kernels` and `collect`; defaults 1,15, 15, 1,4,8,15 and 1,15; `handoff`
//! runs on 15), `--pads a,b,…` (`idle`), `--build NAME=MANYTALK,IMAGE`, repeated (every section on
//! several builds, alternating run by run, as `tx_costs`' option has them), `--manytalk PATH`,
//! `--image PATH`, `--quick` (a smoke run: loops a sixteenth as long, three runs; `corpus` on the
//! statement's package, the fixpoint of one package, two seeds and three composed classes). Every
//! section brackets itself with CPU readings, as the other benches do.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench level0_costs
//! -- --runs 5` (`--only attempt,handoff,idle,thrash,kernels,collect,corpus`).

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use mt_boot::{BootOptions, BootPlan, plan_corpus};
use mt_bytecode::summary::{Candidacy, candidacy};
use mt_compiler::{ClassContext, PermissiveGlobals, compile_method_source};
use support::image::{Cli, executor, flags as run_flags, selection_statements, soak_filters};
use support::{Args, Section, f1, f2, median};

/// `RuntimeDiagnostics levelZero`'s counts after the mode (ADR-022 N.1), in the record's order:
/// a doit answers their deltas over its timed loop after its milliseconds.
const COUNTS: [&str; 14] = [
    "candidates",
    "attempts",
    "accepted",
    "dropped",
    "droppedByGuard",
    "droppedByException",
    "droppedByEpoch",
    "droppedByCancellation",
    "droppedByPressure",
    "helped",
    "waited",
    "rewinds",
    "suppressed",
    "liveAttempts",
];

/// A count's index in a doit's answer (`{ ms. candidates. attempts. … }`).
fn at(name: &str) -> usize {
    1 + COUNTS
        .iter()
        .position(|c| *c == name)
        .expect("a count of N.1")
}

// ------------------------------------------------------------------------------------------
// The bench's class and its doits
// ------------------------------------------------------------------------------------------

/// A method of the bench's class: its side, its selector and its source.
struct Method {
    class_side: bool,
    selector: String,
    source: String,
}

impl Method {
    fn instance(selector: &str, source: impl Into<String>) -> Method {
        Method {
            class_side: false,
            selector: selector.into(),
            source: source.into(),
        }
    }

    fn class(selector: &str, source: impl Into<String>) -> Method {
        Method {
            class_side: true,
            selector: selector.into(),
            source: source.into(),
        }
    }
}

/// The bench's class: its instance variables, its class-side instance variables (each declared
/// `var`, a shared cell, so that a class-side method may write it) and its methods.
struct Bench {
    inst_vars: &'static [&'static str],
    class_inst_vars: &'static [&'static str],
    methods: Vec<Method>,
}

impl Bench {
    /// The statements that define `Level0Bench` and install its methods (the doit declares
    /// `defined` and `bench`): `Behavior primDefine:` with its header, sealed and bound (ADR-021
    /// C.3), every method compiled by `Compiler compile:in:classified:` and installed with
    /// `addSelector:withMethod:`.
    fn prelude(&self) -> String {
        let names = |vars: &[&str], form: &str| {
            vars.iter()
                .map(|v| format!("'{form}{v}'"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut out = format!(
            "defined := Behavior primDefine: {{ #name -> #Level0Bench. #superclass -> #IdentityObject. \
             #instVars -> #({}). #classInstVars -> #({}). #category -> #'Level0-Bench' }}. \
             defined privateSealDefined. bench := defined primBind. ",
            names(self.inst_vars, ""),
            names(self.class_inst_vars, "var ")
        );
        for m in &self.methods {
            let side = if m.class_side { "bench class" } else { "bench" };
            out.push_str(&format!(
                "{side} addSelector: #{} withMethod: (Compiler compile: '{}' in: {side} classified: #bench). ",
                m.selector,
                m.source.replace('\'', "''")
            ));
        }
        out
    }

    /// The candidacy summary (B.3) of one of the bench's methods, compiled by the Rust compiler —
    /// the in-image compiler's equal at the bootstrap fixpoint (ADR-021 B.4).
    fn summary(&self, selector: &str, class_side: bool) -> Option<Candidacy> {
        let m = self
            .methods
            .iter()
            .find(|m| m.selector == selector && m.class_side == class_side)?;
        let vars = if class_side {
            self.class_inst_vars
        } else {
            self.inst_vars
        };
        let context = ClassContext::new("Level0Bench", vars, &[], class_side);
        compile_method_source(&m.source, &context, &PermissiveGlobals)
            .ok()
            .map(|method| candidacy(&method))
    }
}

/// A doit: the bench's class, `setup`, then `body` timed with the counts read around it, then
/// `check` (a Boolean expression; an `Error` when false); answers `{ ms }` and the fourteen deltas.
fn doit(bench: &Bench, temps: &str, setup: &str, body: &str, check: &str) -> String {
    format!(
        "| defined bench z0 z1 t0 ms {temps} | {} {setup} \
         z0 := RuntimeDiagnostics levelZero. t0 := SystemClock monotonicMillis. \
         {body} \
         ms := SystemClock monotonicMillis - t0. z1 := RuntimeDiagnostics levelZero. \
         ({check}) ifFalse: [ Error signal: 'level0_costs check' ]. \
         {{ ms }} , ((2 to: 15) collect: [ :i | (z1 at: i) - (z0 at: i) ])",
        bench.prelude()
    )
}

/// A pure body shaped as G.5's (ADR-018 G.5: `acc := acc + (i * 2)`, about 0.2 µs an iteration)
/// of `l` iterations over Integers, or over Floats (`acc := acc + (i * 0.5)`, about 1.9 µs an
/// iteration on the release machine), answering `acc + x` (a Float body its integer part).
fn body_method(selector: &str, l: u64, float: bool) -> String {
    if float {
        format!(
            "{selector} x | var acc | acc := 0.0. 1 to: {l} do: [ :i | acc := acc + (i * 0.5) ]. ^ (acc + x) truncated"
        )
    } else {
        format!(
            "{selector} x | var acc | acc := 0. 1 to: {l} do: [ :i | acc := acc + (i * 2) ]. ^ acc + x"
        )
    }
}

// ------------------------------------------------------------------------------------------
// The candidacy summaries a section relies on
// ------------------------------------------------------------------------------------------

/// The receiver a row sends a method to, for C.1's admission.
#[derive(Clone, Copy)]
enum Receiver {
    /// An immediate (a SmallInteger): admitted.
    Immediate,
    /// A class: admitted.
    Class,
    /// An ordinary object: admitted only when the summary has `NO_RECEIVER_READ`.
    Ordinary,
}

/// What C.1 and H.2's stream defaults make of a send of a method with summary `c` to `receiver`,
/// before any history: rejected by the summary, not admitted, under the predictor's floor, or a
/// candidate.
fn verdict(c: Candidacy, receiver: Receiver) -> String {
    if !c.may_speculate() {
        let mut why = Vec::new();
        if !c.has(Candidacy::NO_MANAGED_STORE) {
            why.push("a managed store");
        }
        if !c.has(Candidacy::NO_THIS_CONTEXT) {
            why.push("thisContext");
        }
        if !c.has(Candidacy::PRIMITIVE_OK) {
            why.push("its primitive");
        }
        return format!("rejected by the summary ({})", why.join(", "));
    }
    if matches!(receiver, Receiver::Ordinary) && !c.has(Candidacy::NO_RECEIVER_READ) {
        return "`MAY_SPECULATE`, not admitted: it reads its ordinary receiver's slots (C.1)"
            .into();
    }
    if !(c.has(Candidacy::HAS_LOOP) || c.sends() >= 4) {
        return format!(
            "`MAY_SPECULATE`, admitted, under the predictor's floor (H.2: no loop, {} send{})",
            c.sends(),
            if c.sends() == 1 { "" } else { "s" }
        );
    }
    "`MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends)".into()
}

/// The summaries of this tree's corpus, planned once (`mt_boot::plan_corpus`) when a section first
/// asks.
#[derive(Default)]
struct Summaries {
    plan: Option<BootPlan>,
}

impl Summaries {
    fn corpus(&mut self, class: &str, class_side: bool, selector: &str) -> Option<Candidacy> {
        if self.plan.is_none() {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
            self.plan = plan_corpus(&root, &BootOptions::default()).ok();
        }
        self.plan
            .as_ref()?
            .methods_of(class, class_side)
            .find(|m| m.selector == selector)
            .map(|m| candidacy(&m.method))
    }

    /// Prints the summaries of `sends` — each `(the method's name, its summary, the receiver)` —
    /// as a table.
    fn print(sends: &[(String, Option<Candidacy>, Receiver)]) {
        println!(
            "The candidacy summaries (ADR-022 B.3) of the methods the rows send, from this tree's corpus and the bench's sources, and what C.1 and H.2's defaults make of each send before any history (every send of every frame takes the test under the flag):\n"
        );
        println!(
            "| method | `MAY_SPECULATE` | `NO_RECEIVER_READ` | `HAS_LOOP` | sends | the send, at first |"
        );
        println!("|---|---|---|---|---:|---|");
        for (name, summary, receiver) in sends {
            match summary {
                Some(c) => println!(
                    "| {name} | {} | {} | {} | {} | {} |",
                    yes(c.may_speculate()),
                    yes(c.has(Candidacy::NO_RECEIVER_READ)),
                    yes(c.has(Candidacy::HAS_LOOP)),
                    c.sends(),
                    verdict(*c, *receiver)
                ),
                None => println!("| {name} | - | - | - | - | not found in this tree |"),
            }
        }
        println!();
    }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

// ------------------------------------------------------------------------------------------
// Builds, rows and the runner
// ------------------------------------------------------------------------------------------

/// A build the sections run on: its name, its binary and its image.
struct Build {
    name: String,
    cli: Cli,
}

/// The builds of `--build NAME=MANYTALK,IMAGE` (repeated), or `cli` alone as "this build".
fn builds(args: &Args, cli: Cli) -> Vec<Build> {
    let given: Vec<Build> = args
        .options
        .iter()
        .filter(|(key, _)| key == "build")
        .filter_map(|(_, value)| {
            let (name, paths) = value.split_once('=')?;
            let (manytalk, image) = paths.split_once(',')?;
            Some(Build {
                name: name.to_string(),
                cli: Cli {
                    manytalk: PathBuf::from(manytalk),
                    image: PathBuf::from(image),
                },
            })
        })
        .collect();
    if given.is_empty() {
        vec![Build {
            name: "this build".into(),
            cli,
        }]
    } else {
        given
    }
}

/// One row of a table: its label, the executor (`None`: the reference executor) and the doit.
struct Row {
    label: String,
    workers: Option<u32>,
    doit: String,
}

/// A row's numbers on one build: per value of its doit's answer, the median over the runs with
/// the flag off and with it on.
struct Measured {
    off: Vec<f64>,
    on: Vec<f64>,
}

impl Measured {
    fn count(&self, name: &str) -> f64 {
        self.on.get(at(name)).copied().unwrap_or(f64::NAN)
    }
}

/// One row's runs on one build: every flag-off run's answer, and every flag-on run's.
type Runs = (Vec<Vec<f64>>, Vec<Vec<f64>>);

/// `manytalk run`'s options for a row, with the flag or without.
fn row_flags(row: &Row, level0: bool) -> Vec<String> {
    run_flags(row.workers, if level0 { &["--level0"] } else { &[] })
}

/// Runs `rows` on every build with the flag off and on: one warm-up of each, then `runs` rounds,
/// each running every row on every build with the flag off and on — the flag alternating run by
/// run, the first of the pair alternating round by round (ADR-022 G.2, ADR-021 E.2) —, the
/// environment grown by `pad` bytes (`MT_PAD`). Answers per build, per row, the medians.
fn measure(builds: &[Build], rows: &[Row], runs: usize, pad: usize) -> Vec<Vec<Measured>> {
    for row in rows {
        for b in builds {
            for level0 in [false, true] {
                let _ = b.cli.run_padded(&row_flags(row, level0), &row.doit, pad);
            }
        }
    }
    let mut samples: Vec<Vec<Runs>> = (0..builds.len())
        .map(|_| (0..rows.len()).map(|_| (Vec::new(), Vec::new())).collect())
        .collect();
    for round in 0..runs {
        for (r, row) in rows.iter().enumerate() {
            for (b, build) in builds.iter().enumerate() {
                let order = if round % 2 == 0 {
                    [false, true]
                } else {
                    [true, false]
                };
                for level0 in order {
                    let v = build
                        .cli
                        .run_padded(&row_flags(row, level0), &row.doit, pad);
                    let (off, on) = &mut samples[b][r];
                    if level0 { on } else { off }.push(v);
                }
            }
        }
    }
    samples
        .into_iter()
        .map(|per_row| {
            per_row
                .into_iter()
                .map(|(off, on)| Measured {
                    off: medians_of(&off),
                    on: medians_of(&on),
                })
                .collect()
        })
        .collect()
}

/// Per value, the median over the runs.
fn medians_of(runs: &[Vec<f64>]) -> Vec<f64> {
    let width = runs.iter().map(Vec::len).min().unwrap_or(0);
    (0..width)
        .map(|i| median(&mut runs.iter().map(|r| r[i]).collect::<Vec<_>>()))
        .collect()
}

/// How a table relates the flag on to the flag off.
#[derive(Clone, Copy)]
enum Ratio {
    /// The flag on's time over the flag off's (a cost, or a thrash factor).
    OnOverOff,
    /// The flag off's time over the flag on's (a speed-up).
    SpeedUp,
}

/// Prints `rows` measured on `builds` as one table: the times, the ratio and the flag-on runs'
/// counts (medians).
fn print_table(builds: &[Build], rows: &[Row], m: &[Vec<Measured>], ratio: Ratio) {
    let ratio_name = match ratio {
        Ratio::OnOverOff => "flag on / flag off",
        Ratio::SpeedUp => "speed-up, off / on",
    };
    println!(
        "| row | executor | build | flag off, ms | flag on, ms | {ratio_name} | candidates | attempts | accepted | dropped (by a guard) | helped | waited | rewinds | suppressed |"
    );
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let (off, on) = (x.off[0], x.on[0]);
            let value = match ratio {
                Ratio::OnOverOff => on / off,
                Ratio::SpeedUp => off / on,
            };
            println!(
                "| {} | {} | {} | {} | {} | {}× | {} | {} | {} | {} ({}) | {} | {} | {} | {} |",
                row.label,
                executor(row.workers),
                build.name,
                f1(off),
                f1(on),
                f2(value),
                x.count("candidates"),
                x.count("attempts"),
                x.count("accepted"),
                x.count("dropped"),
                x.count("droppedByGuard"),
                x.count("helped"),
                x.count("waited"),
                x.count("rewinds"),
                x.count("suppressed"),
            );
        }
    }
}

/// Says under a table whether anything speculated (ADR-022 G.1 on M8.0's base: nothing does).
fn speculated(m: &[Vec<Measured>]) {
    let attempts: f64 = m.iter().flatten().map(|x| x.count("attempts")).sum();
    let candidates: f64 = m.iter().flatten().map(|x| x.count("candidates")).sum();
    if attempts == 0.0 && candidates == 0.0 {
        println!(
            "\n**Nothing speculated**: every candidate and attempt count is 0 (`RuntimeDiagnostics levelZero`), so the flag on runs every send inline and each ratio is the dispatch's cost alone — `run_for`'s `Level0` arm against its `Plain` arm, 1.0× within the runs' spread. The build has no attempts yet (slice M8.0's skeleton modes; WS-L1.1 builds them)."
        );
    } else {
        println!(
            "\nThe flag on considered {candidates} sends and issued {attempts} attempts over these rows (medians of the runs, summed)."
        );
    }
}

/// The section's worker counts: `--workers a,b,…` or `default`.
fn workers(args: &Args, default: &[u32]) -> Vec<u32> {
    args.option("workers")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| default.to_vec())
}

/// The closing paragraph every table shares.
fn method_note(args: &Args, runs: usize, builds: &[Build]) {
    println!(
        "\nMedians of {runs}, the flag off and on alternating run by run{} after a warm-up run of each; every doit defines `Level0Bench` first, outside its timed loop.{}",
        if builds.len() > 1 {
            ", the builds in turn"
        } else {
            ""
        },
        if args.quick {
            " A smoke run (`--quick`): loops a sixteenth as long, not a measurement."
        } else {
            ""
        }
    );
}

// ------------------------------------------------------------------------------------------
// attempt and handoff
// ------------------------------------------------------------------------------------------

fn attempt(builds: &[Build], args: &Args) {
    let s = Section::start(
        "speculative bookkeeping (ADR-022 G.1 `attempt`): a pure send of about 1 µs issued and observed at once, the flag on against the flag off, through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: vec![Method::class("one:", body_method("one:", 5, false))],
    };
    Summaries::print(&[(
        "`Level0Bench class >> one:` (five iterations of G.5's body)".into(),
        bench.summary("one:", true),
        Receiver::Class,
    )]);
    let k = args.scaled(200_000);
    let d = doit(
        &bench,
        "var s",
        "s := 0.",
        &format!("1 to: {k} do: [ :i | s := s + (bench one: i) ]."),
        &format!("s = ((30 * {k}) + ({k} * ({k} + 1) // 2))"),
    );
    let rows: Vec<Row> = workers(args, &[1, 15])
        .into_iter()
        .map(|n| Row {
            label: format!("{k} sends of `one:`, each observed at once"),
            workers: Some(n),
            doit: d.clone(),
        })
        .collect();
    let m = measure(builds, &rows, args.runs, 0);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| executor | build | ns per send, (on − off) / K | µs per attempt, (on − off) / attempts |"
    );
    println!("|---|---|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let attempts = x.count("attempts");
            println!(
                "| {} | {} | {} | {} |",
                executor(row.workers),
                build.name,
                f1((x.on[0] - x.off[0]) * 1e6 / k as f64),
                if attempts > 0.0 {
                    f2((x.on[0] - x.off[0]) * 1e3 / attempts)
                } else {
                    "-".into()
                }
            );
        }
    }
    speculated(&m);
    println!(
        "\nAn attempt's parts — the snapshot, the shell, the deque push, the wake, the acceptance and the relabel (G.1) — are one difference here; telling them apart needs the attempt's checkpoints (N.2) or a profile. A send observed at once has no overlap, so H.2's predictor suppresses the method after four such observations: measuring attempts rather than suppressed sends needs the suppression off (L1.2's work, ADR-022 L.5), and the counts say which ran."
    );
    method_note(args, args.runs, builds);
    s.end();
}

fn handoff(builds: &[Build], args: &Args) {
    let s = Section::start(
        "speculative bookkeeping (ADR-022 G.1 `handoff`): a send of 0 µs observed at once on 15 workers — the round trip issue → wake → run → publish → wake back — through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: vec![Method::class(
            "zero:",
            "zero: x | var acc | acc := 0. 1 to: 0 do: [ :i | acc := acc + i ]. ^ acc + x",
        )],
    };
    Summaries::print(&[(
        "`Level0Bench class >> zero:` (a loop of no iteration)".into(),
        bench.summary("zero:", true),
        Receiver::Class,
    )]);
    let k = args.scaled(200_000);
    let d = doit(
        &bench,
        "var s",
        "s := 0.",
        &format!("1 to: {k} do: [ :i | s := s + (bench zero: i) ]."),
        &format!("s = ({k} * ({k} + 1) // 2)"),
    );
    let rows = vec![Row {
        label: format!("{k} sends of `zero:`, each observed at once"),
        workers: Some(15),
        doit: d,
    }];
    let m = measure(builds, &rows, args.runs, 0);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| build | µs per round trip, (on − off) / attempts | helped, of the attempts | ns per send, (on − off) / K |"
    );
    println!("|---|---:|---:|---:|");
    for (b, build) in builds.iter().enumerate() {
        let x = &m[b][0];
        let attempts = x.count("attempts");
        println!(
            "| {} | {} | {} | {} |",
            build.name,
            if attempts > 0.0 {
                f2((x.on[0] - x.off[0]) * 1e3 / attempts)
            } else {
                "-".into()
            },
            if attempts > 0.0 {
                format!("{} %", f1(x.count("helped") / attempts * 100.0))
            } else {
                "-".into()
            },
            f1((x.on[0] - x.off[0]) * 1e6 / k as f64)
        );
    }
    speculated(&m);
    println!(
        "\nA 0 µs attempt is under the predictor's floor (H.2: 30 µs) by construction: the round trip is measured with the suppression off (L1.2's work), and until then the counts say how many attempts ran."
    );
    method_note(args, args.runs, builds);
    s.end();
}

// ------------------------------------------------------------------------------------------
// idle: the flag on and no candidate taken
// ------------------------------------------------------------------------------------------

/// C.1's dispatch-bound loop as `tx_costs`' `PLAIN` writes it, `n` iterations (one million but in
/// a smoke run) of `at:put:` and `at:`, `max:` and `OrderedCollection` sends; `put` is what
/// `at:put:` stores — `i` in `tx_costs`' loop, a probe's send in the two others.
fn plain_loop(n: u64, put: &str) -> String {
    format!(
        "1 to: {n} do: [ :i | \
             a at: i \\\\ 100 + 1 put: {put}. \
             m := m max: (a at: i \\\\ 100 + 1). \
             oc addLast: i. \
             oc size > 10 ifTrue: [ oc removeFirst ] ]."
    )
}

fn idle(builds: &[Build], args: &Args, summaries: &mut Summaries) {
    let s = Section::start(
        "the flag on and no candidate taken (ADR-022 G.1 `idle`, D.6, G.5 rule ii): C.1's `Plain` loop under `--level0` against the flag off, through `manytalk run` (the reference executor)",
    );
    let bench = Bench {
        inst_vars: &["last"],
        class_inst_vars: &[],
        methods: vec![
            Method::instance("rejected:", "rejected: n last := n. ^ n"),
            Method::instance("pure:", "pure: n ^ n"),
        ],
    };
    let corpus = |s: &mut Summaries, class: &str, selector: &str, receiver: Receiver| {
        (
            format!("`{class} >> {selector}`"),
            s.corpus(class, false, selector),
            receiver,
        )
    };
    Summaries::print(&[
        corpus(summaries, "Array", "at:put:", Receiver::Ordinary),
        corpus(summaries, "Array", "at:", Receiver::Ordinary),
        corpus(summaries, "Magnitude", "max:", Receiver::Immediate),
        corpus(
            summaries,
            "OrderedCollection",
            "addLast:",
            Receiver::Ordinary,
        ),
        corpus(summaries, "OrderedCollection", "size", Receiver::Ordinary),
        corpus(
            summaries,
            "OrderedCollection",
            "removeFirst",
            Receiver::Ordinary,
        ),
        (
            "`Level0Bench >> rejected:` (`last := n. ^ n`)".into(),
            bench.summary("rejected:", false),
            Receiver::Ordinary,
        ),
        (
            "`Level0Bench >> pure:` (`^ n`)".into(),
            bench.summary("pure:", false),
            Receiver::Ordinary,
        ),
    ]);
    let setup = "a := Array new: 100. oc := OrderedCollection new. m := 0. probe := bench new.";
    let temps = "a oc var m probe";
    let n = args.scaled(1_000_000);
    let rows = vec![
        Row {
            label: "C.1's `Plain` loop, `tx_costs`' verbatim".into(),
            workers: None,
            doit: doit(&bench, temps, setup, &plain_loop(n, "i"), "oc size = 10"),
        },
        Row {
            label: "the same loop over a method the summary rejects: `put: (probe rejected: i)`"
                .into(),
            workers: None,
            doit: doit(
                &bench,
                temps,
                setup,
                &plain_loop(n, "(probe rejected: i)"),
                "oc size = 10",
            ),
        },
        Row {
            label: "the same loop over a `MAY_SPECULATE` method under the predictor's floor: `put: (probe pure: i)`".into(),
            workers: None,
            doit: doit(
                &bench,
                temps,
                setup,
                &plain_loop(n, "(probe pure: i)"),
                "oc size = 10",
            ),
        },
    ];
    let pads: Vec<usize> = args
        .option("pads")
        .map(|list| list.split(',').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_else(|| vec![0, 1280, 2560]);
    let runs = args.runs;
    let per_pad: Vec<Vec<Vec<Measured>>> = pads
        .iter()
        .map(|&pad| measure(builds, &rows, runs, pad))
        .collect();
    println!(
        "| row | build | environment, bytes | flag off, ms | flag on, ms | on − off, % of the flag-off loop | candidates | attempts |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            for (p, &pad) in pads.iter().enumerate() {
                let x = &per_pad[p][b][r];
                println!(
                    "| {} | {} | {pad} | {} | {} | {} % | {} | {} |",
                    row.label,
                    build.name,
                    f1(x.off[0]),
                    f1(x.on[0]),
                    f2((x.on[0] / x.off[0] - 1.0) * 100.0),
                    x.count("candidates"),
                    x.count("attempts"),
                );
            }
        }
    }
    println!(
        "\n| row | build | flag off, ms: median of the sizes (range) | flag on, ms | **the idle cost**: on − off, % — median of the sizes (range) |"
    );
    println!("|---|---|---:|---:|---:|");
    let range = |v: &[f64]| {
        (
            v.iter().copied().fold(f64::INFINITY, f64::min),
            v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    };
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let off: Vec<f64> = (0..pads.len()).map(|p| per_pad[p][b][r].off[0]).collect();
            let on: Vec<f64> = (0..pads.len()).map(|p| per_pad[p][b][r].on[0]).collect();
            let cost: Vec<f64> = off
                .iter()
                .zip(&on)
                .map(|(off, on)| (on / off - 1.0) * 100.0)
                .collect();
            let ((off_lo, off_hi), (on_lo, on_hi), (c_lo, c_hi)) =
                (range(&off), range(&on), range(&cost));
            println!(
                "| {} | {} | {} ({}–{}) | {} ({}–{}) | **{} %** ({} to {} %) |",
                row.label,
                build.name,
                f1(median(&mut off.clone())),
                f1(off_lo),
                f1(off_hi),
                f1(median(&mut on.clone())),
                f1(on_lo),
                f1(on_hi),
                f2(median(&mut cost.clone())),
                f2(c_lo),
                f2(c_hi),
            );
        }
    }
    let all: Vec<Vec<Measured>> = per_pad.into_iter().flatten().collect();
    speculated(&all);
    println!(
        "\nG.5's rule (ii) keeps the flag when the idle cost of the candidacy test is at most 2 % of the `Plain` loop: under the flag every `Send` of every frame takes C.1's bit test on the cache entry's summary and, past it, the operands' and the process's checks and the predictor's byte (D.6: and `live`'s load at a barrier). The environment grown by each size in turn (`MT_PAD`, E.2's trap: a stack offset moves this loop by more than the cost measured)."
    );
    method_note(args, runs, builds);
    s.end();
}

// ------------------------------------------------------------------------------------------
// thrash: fallback progress
// ------------------------------------------------------------------------------------------

fn thrash(builds: &[Build], args: &Args) {
    let s = Section::start(
        "fallback progress (ADR-022 G.1 `thrash`, H.2, H.3): attempts a guard drops, with a short and a long prefix replayed, and attempts observed at once, through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &["hits"],
        methods: vec![
            Method::class("setHits:", "setHits: n hits := n"),
            Method::class(
                "guarded:",
                "guarded: x | var acc | acc := 0. 1 to: 250 do: [ :i | acc := acc + (i * 2) ]. ^ acc + x + hits",
            ),
            Method::class("pure50:", body_method("pure50:", 250, false)),
        ],
    };
    Summaries::print(&[
        (
            "`Level0Bench class >> guarded:` (50 µs, then the class-side `var` slot `hits`)".into(),
            bench.summary("guarded:", true),
            Receiver::Class,
        ),
        (
            "`Level0Bench class >> pure50:` (50 µs)".into(),
            bench.summary("pure50:", true),
            Receiver::Class,
        ),
    ]);
    // sum over i of the body (2 × the triangle of 250 = 62 750) and i.
    let expected = |k: u64| format!("s = ((62750 * {k}) + ({k} * ({k} + 1) // 2))");
    let k = args.scaled(20_000);
    let k2 = args.scaled(2_000);
    let rows_of = |n: u32| {
        vec![
            Row {
                label: format!(
                    "{k} sends of `guarded:`, a guard drops each attempt; a short prefix"
                ),
                workers: Some(n),
                doit: doit(
                    &bench,
                    "var s",
                    "bench setHits: 0. s := 0.",
                    &format!("1 to: {k} do: [ :i | s := s + (bench guarded: i) ]."),
                    &expected(k),
                ),
            },
            Row {
                label: format!(
                    "{k2} sends of `guarded:`; a long prefix: 500 µs of pure work between the send and the barrier"
                ),
                workers: Some(n),
                doit: doit(
                    &bench,
                    "var s",
                    "bench setHits: 0. s := 0.",
                    &format!(
                        "1 to: {k2} do: [ :i | | x var p | x := bench guarded: i. p := 0. \
                         1 to: 2500 do: [ :j | p := p + (j * 2) ]. s := s + x + (p - 6252500) ]."
                    ),
                    &expected(k2),
                ),
            },
            Row {
                label: format!("{k} sends of `pure50:`, each observed at once (no overlap)"),
                workers: Some(n),
                doit: doit(
                    &bench,
                    "var s",
                    "s := 0.",
                    &format!("1 to: {k} do: [ :i | s := s + (bench pure50: i) ]."),
                    &expected(k),
                ),
            },
        ]
    };
    let rows: Vec<Row> = workers(args, &[15]).into_iter().flat_map(rows_of).collect();
    let m = measure(builds, &rows, args.runs, 0);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| row | executor | build | the thrash factor, on / off | suppressed | attempts per suppression |"
    );
    println!("|---|---|---|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let suppressed = x.count("suppressed");
            println!(
                "| {} | {} | {} | {}× | {suppressed} | {} |",
                row.label,
                executor(row.workers),
                build.name,
                f2(x.on[0] / x.off[0]),
                if suppressed > 0.0 {
                    f2(x.count("attempts") / suppressed)
                } else {
                    "-".into()
                }
            );
        }
    }
    speculated(&m);
    println!(
        "\nG.5's rule (iii) keeps the flag when the thrash workload, its long-prefix row included, runs within 1.5× of the flag-off time with the suppression visible; H.2 suppresses a method after its first drop of any cause, so one attempt is tried per suppression window."
    );
    method_note(args, args.runs, builds);
    s.end();
}

// ------------------------------------------------------------------------------------------
// kernels: the win
// ------------------------------------------------------------------------------------------

/// The kernels' bodies: their name, the Integer bodies' iterations and the Float bodies'.
const KERNEL_BODIES: [(&str, u64, u64, u64); 3] = [
    ("10 µs", 10, 50, 5),
    ("100 µs", 100, 500, 53),
    ("1 000 µs", 1_000, 5_000, 535),
];

/// The n-way kernel's source: `n` sends of the bodies, their sum stored in `last` and answered.
fn kernel_method(n: usize) -> String {
    let names: Vec<String> = (1..=n).map(|i| format!("v{i}")).collect();
    let sends: Vec<String> = (1..=n)
        .map(|i| format!("v{i} := self f{i}: {i}."))
        .collect();
    format!(
        "kernel{n} | {} | {} ^ last := {}",
        names.join(" "),
        sends.join(" "),
        names.join(" + ")
    )
}

fn kernels(builds: &[Build], args: &Args) {
    let s = Section::start(
        "the win (ADR-022 G.1 `kernels`, G.5 rule i): the n-way kernel of independent pure sends, the flag on against the flag off, through `manytalk run`",
    );
    let mut executors: Vec<Option<u32>> = vec![None];
    executors.extend(workers(args, &[1, 4, 8, 15]).into_iter().map(Some));
    let mut first = true;
    let mut all: Vec<Vec<Measured>> = Vec::new();
    for &(body, us, l_int, l_float) in &KERNEL_BODIES {
        // Both receiver shapes' methods: the class side's `last` a class-side `var` slot.
        let mut methods = Vec::new();
        for i in 1..=8usize {
            let source = body_method(
                &format!("f{i}:"),
                if i % 2 == 1 { l_int } else { l_float },
                i % 2 == 0,
            );
            methods.push(Method::class(&format!("f{i}:"), source.clone()));
            methods.push(Method::instance(&format!("f{i}:"), source));
        }
        for n in [2usize, 4, 8] {
            methods.push(Method::class(&format!("kernel{n}"), kernel_method(n)));
            methods.push(Method::instance(&format!("kernel{n}"), kernel_method(n)));
        }
        let bench = Bench {
            inst_vars: &["last"],
            class_inst_vars: &["last"],
            methods,
        };
        if first {
            Summaries::print(&[
                (
                    "`Level0Bench class >> f1:` (an Integer body, 10 µs)".into(),
                    bench.summary("f1:", true),
                    Receiver::Class,
                ),
                (
                    "`Level0Bench >> f2:` (a Float body, 10 µs), on an ordinary receiver".into(),
                    bench.summary("f2:", false),
                    Receiver::Ordinary,
                ),
                (
                    "`Level0Bench >> kernel4` (four sends; `^ last := …`)".into(),
                    bench.summary("kernel4", false),
                    Receiver::Ordinary,
                ),
            ]);
            println!(
                "| body | n | receiver | repetitions | executor | build | flag off, ms | flag on, ms | **speed-up**, off / on | attempts | accepted | helped | waited |"
            );
            println!("|---|---:|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|");
            first = false;
        }
        for n in [2u64, 4, 8] {
            // About a second of the flag-off loop: n bodies of `us` µs a repetition.
            let reps = args.scaled((1_000_000 / (n * us)).max(1));
            for (shape, receiver) in [("class", "bench"), ("instance", "bench new")] {
                let d = doit(
                    &bench,
                    "recv expected var s",
                    &format!("recv := {receiver}. expected := recv kernel{n}. s := 0."),
                    &format!("1 to: {reps} do: [ :r | s := s + recv kernel{n} ]."),
                    &format!("s = (expected * {reps})"),
                );
                let rows: Vec<Row> = executors
                    .iter()
                    .map(|&w| Row {
                        label: String::new(),
                        workers: w,
                        doit: d.clone(),
                    })
                    .collect();
                let m = measure(builds, &rows, args.runs, 0);
                for (r, row) in rows.iter().enumerate() {
                    for (b, build) in builds.iter().enumerate() {
                        let x = &m[b][r];
                        println!(
                            "| {body} | {n} | {shape} | {reps} | {} | {} | {} | {} | {}× | {} | {} | {} | {} |",
                            executor(row.workers),
                            build.name,
                            f1(x.off[0]),
                            f1(x.on[0]),
                            f2(x.off[0] / x.on[0]),
                            x.count("attempts"),
                            x.count("accepted"),
                            x.count("helped"),
                            x.count("waited"),
                        );
                    }
                }
                all.extend(m);
            }
        }
    }
    speculated(&all);
    println!(
        "\nThe kernel: `kernelN | v1 … vN | v1 := self f1: 1. … vN := self fN: N. ^ last := v1 + … + vN` (the store into `last` — an instance variable, or a class-side `var` slot — makes the summary reject the kernel's own send, so only its N sends are candidates); odd `f`s loop over Integers (L = 50, 500, 5 000), even ones over Floats (L = 5, 53, 535), each about the body's time on the release machine. G.5's rule (i) keeps the flag when the 4-way kernel of 100 µs bodies reaches 2× and the 8-way 3× on 15 workers; 10 µs bodies cannot repay a 7–13 µs wake (H.5), 1 000 µs bodies are expected near the ideal; the reference executor is 1.0× by construction (one worker)."
    );
    method_note(args, args.runs, builds);
    s.end();
}

// ------------------------------------------------------------------------------------------
// collect
// ------------------------------------------------------------------------------------------

fn collect(builds: &[Build], args: &Args) {
    let s = Section::start(
        "a pure `collect:` (ADR-022 G.1 `collect`, D.5): 1 000 elements of an `Interval` each sending a 100 µs body, the flag on against the flag off, through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: vec![Method::class("body:", body_method("body:", 500, false))],
    };
    Summaries::print(&[(
        "`Level0Bench class >> body:` (100 µs)".into(),
        bench.summary("body:", true),
        Receiver::Class,
    )]);
    let reps = args.scaled(10);
    // sum over x of the body (2 × the triangle of 500 = 250 500) and x, 1 000 elements.
    let d = doit(
        &bench,
        "var s",
        "s := 0.",
        &format!(
            "1 to: {reps} do: [ :r | s := s + (((1 to: 1000) collect: [ :x | bench body: x ]) inject: 0 into: [ :a :b | a + b ]) ]."
        ),
        &format!("s = ({reps} * ((250500 * 1000) + 500500))"),
    );
    let rows: Vec<Row> = workers(args, &[1, 15])
        .into_iter()
        .map(|n| Row {
            label: format!("{reps} × `(1 to: 1000) collect: [ :x \\| bench body: x ]`"),
            workers: Some(n),
            doit: d.clone(),
        })
        .collect();
    let m = measure(builds, &rows, args.runs, 0);
    print_table(builds, &rows, &m, Ratio::SpeedUp);
    speculated(&m);
    println!(
        "\nThe block's frame issues the send and returns its deferred reference at once, and a frame's return resolves its live slots first (D.5): no overlap, no gain in M8 — measured to say so, and as M9's baseline."
    );
    method_note(args, args.runs, builds);
    s.end();
}

// ------------------------------------------------------------------------------------------
// corpus: the corpus's own work under the flag
// ------------------------------------------------------------------------------------------

/// Runs `manytalk` with `arguments`, the flag added when `level0`; answers the wall time in ms,
/// the exit status and the lines of its output that carry its summary (`test`'s counts,
/// `verify`'s fixpoint line) with the tests that failed, by name.
fn command(manytalk: &Path, arguments: &[String], level0: bool) -> (f64, i32, String) {
    let mut c = Command::new(manytalk);
    c.args(arguments);
    if level0 {
        c.arg("--level0");
    }
    let started = Instant::now();
    let out = c.output().expect("manytalk runs");
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let mut summary: Vec<String> = text
        .lines()
        .filter(|l| {
            let l = l.trim_start();
            l.starts_with("fixpoint:")
                || l.split_once(" tests: ")
                    .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        })
        .map(str::to_string)
        .collect();
    let mut failed: Vec<&str> = text
        .lines()
        .filter_map(|l| {
            l.split_once(" ... ")
                .filter(|(_, verdict)| verdict.starts_with("FAIL") || verdict.starts_with("ERROR"))
                .map(|(name, _)| name.trim())
        })
        .collect();
    failed.sort_unstable();
    failed.dedup();
    if !failed.is_empty() {
        summary.push(format!("failing: {}", failed.join(", ")));
    }
    (ms, out.status.code().unwrap_or(-1), summary.join("; "))
}

/// One pass of the soak's selection composed under `--level0` (as `gc_costs`' `soak` composes it):
/// one `manytalk run --workers 15 --level0` per test class, every selected test once as a `Task`,
/// the counts read around the class's tests; answers the classes, the tests and the counts' sums.
fn composed_counts(cli: &Cli, filters: &[String], classes: usize) -> (usize, f64, Vec<f64>) {
    let fl = run_flags(Some(15), &["--level0"]);
    let mut sums = vec![0.0; COUNTS.len()];
    let mut tests = 0.0;
    let mut ran = 0;
    for index in 1..=classes {
        let doit = format!(
            "| filters selection pair cls z0 z1 var runs | {} \
             pair := selection at: {index}. cls := pair at: 1. runs := 0. \
             z0 := RuntimeDiagnostics levelZero. \
             (pair at: 2) do: [ :s | (Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome. runs := runs + 1 ]. \
             z1 := RuntimeDiagnostics levelZero. \
             {{ runs }} , ((2 to: 15) collect: [ :i | (z1 at: i) - (z0 at: i) ])",
            selection_statements(filters)
        );
        if let Ok(v) = cli.try_run(&fl, &doit) {
            tests += v[0];
            for (sum, x) in sums.iter_mut().zip(&v[1..]) {
                *sum += x;
            }
            ran += 1;
        }
    }
    (ran, tests, sums)
}

fn corpus(builds: &[Build], args: &Args) {
    let s = Section::start(
        "the corpus's own work under the flag (ADR-022 G.1 `corpus`): the suite under each executor, the whole-corpus fixpoint, the soak's selection over parallel seeds, flag on against flag off",
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let filters = soak_filters();
    let seeds = if args.quick { "1..2" } else { "1..20" };
    let runs = if args.quick { 1 } else { args.runs.min(3) };
    for build in builds {
        let image = build.cli.image.display().to_string();
        let package = |all: &[&str], quick: &[&str]| -> Vec<String> {
            (if args.quick { quick } else { all })
                .iter()
                .map(|s| s.to_string())
                .collect()
        };
        let mut soak: Vec<String> = vec![
            "test".into(),
            "--image".into(),
            image.clone(),
            "--parallel".into(),
            "--seeds".into(),
            seeds.into(),
        ];
        for f in &filters {
            soak.extend(["--filter".to_string(), f.clone()]);
        }
        let commands: Vec<(&str, Vec<String>)> = vec![
            (
                "the suite, reference executor",
                [
                    vec!["test".to_string(), "--image".into(), image.clone()],
                    package(&[], &["--filter", "Conformance-Statement"]),
                ]
                .concat(),
            ),
            (
                "the suite, parallel executor",
                [
                    vec![
                        "test".to_string(),
                        "--image".into(),
                        image.clone(),
                        "--parallel".into(),
                    ],
                    package(&[], &["--filter", "Conformance-Statement"]),
                ]
                .concat(),
            ),
            (
                "the fixpoint, `verify corpus --fixpoint --parallel`",
                [
                    vec![
                        "verify".to_string(),
                        root.display().to_string(),
                        image.clone(),
                        "--fixpoint".into(),
                        "--parallel".into(),
                    ],
                    package(&[], &["--package", "Kernel-Objects"]),
                ]
                .concat(),
            ),
            ("the soak's selection, parallel seeds", soak),
        ];
        let mut samples: Vec<(Vec<f64>, Vec<f64>, String, String)> = commands
            .iter()
            .map(|_| (Vec::new(), Vec::new(), String::new(), String::new()))
            .collect();
        for round in 0..runs {
            for (k, (_, arguments)) in commands.iter().enumerate() {
                let order = if round % 2 == 0 {
                    [false, true]
                } else {
                    [true, false]
                };
                for level0 in order {
                    let (ms, status, summary) = command(&build.cli.manytalk, arguments, level0);
                    let (off, on, off_summary, on_summary) = &mut samples[k];
                    let shown = format!("exit {status}; {summary}");
                    if level0 {
                        on.push(ms);
                        *on_summary = shown;
                    } else {
                        off.push(ms);
                        *off_summary = shown;
                    }
                }
            }
        }
        println!(
            "| command | build | flag off, s | flag on, s | on / off | flag off: the last run | flag on: the last run |"
        );
        println!("|---|---|---:|---:|---:|---|---|");
        for ((name, _), (off, on, off_summary, on_summary)) in
            commands.iter().zip(samples.iter_mut())
        {
            let (off, on) = (median(off), median(on));
            println!(
                "| {name} | {} | {} | {} | {}× | {off_summary} | {on_summary} |",
                build.name,
                f2(off / 1e3),
                f2(on / 1e3),
                f2(on / off)
            );
        }
        let classes = if filters.is_empty() {
            0
        } else {
            build
                .cli
                .try_run(
                    &run_flags(Some(15), &[]),
                    &format!(
                        "| filters selection | {} {{ selection size }}",
                        selection_statements(&filters)
                    ),
                )
                .map_or(0, |v| v[0] as usize)
        };
        let classes = if args.quick { classes.min(3) } else { classes };
        let (ran, tests, sums) = composed_counts(&build.cli, &filters, classes);
        println!(
            "\nThe soak's selection composed once under `--level0` on {}: {ran} of {classes} test classes, {tests} tests — {}.",
            build.name,
            COUNTS
                .iter()
                .zip(&sums)
                .map(|(name, sum)| format!("{name} {sum}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        if sums[at("attempts") - 1] == 0.0 && sums[at("candidates") - 1] == 0.0 {
            println!(
                "\n**Nothing speculated** in the composed pass: the build has no attempts yet (slice M8.0's skeleton modes), so the flag on runs the corpus's work exactly as the flag off, its times within the runs' spread."
            );
        }
    }
    println!(
        "\nMedians of {runs}, the flag off and on alternating run by run, each command's process timed whole; the soak's {} filters read from scripts/stage6-gate.sh, seeds {seeds}. The suite's and the fixpoint's own counts need a hook after their last test (the runner reads no diagnostic then), so the counts come from the composed pass. On slice M8.0's base `StagedConformanceTest`'s two tests that assert the flag-off record fail under the flag until slice WS-D8.1 (ADR-022, the integrator's note at M8.0's merge): every other outcome is the flag off's.{}",
        filters.len(),
        if args.quick {
            " A smoke run (`--quick`): the statement's package, the fixpoint of one package, two seeds and three composed classes."
        } else {
            ""
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// main
// ------------------------------------------------------------------------------------------

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-022 G.1: restricted Level 0's costs and gains, the flag on against the flag off (mt-conformance bench `level0_costs`)",
        &args,
    );
    let explicit = args.options.iter().any(|(key, _)| key == "build");
    let cli = if explicit {
        // `--build` names every binary: this build's own is neither built nor looked for.
        Some(Cli {
            manytalk: PathBuf::new(),
            image: PathBuf::new(),
        })
    } else {
        Cli::locate(&args, "level0-costs-kernel.mtimage")
    };
    let Some(cli) = cli else {
        return;
    };
    let builds = builds(&args, cli);
    for b in &builds {
        println!(
            "- {}: binary {}; image {}",
            b.name,
            b.cli.manytalk.display(),
            b.cli.image.display()
        );
    }
    if !args.quick {
        // The image, if the bench has just built it, is a fresh file the system looks at.
        let (cpu, waited) = support::settle(60);
        println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
    }
    println!();
    let mut summaries = Summaries::default();
    if args.wants("attempt") {
        attempt(&builds, &args);
    }
    if args.wants("handoff") {
        handoff(&builds, &args);
    }
    if args.wants("idle") {
        idle(&builds, &args, &mut summaries);
    }
    if args.wants("thrash") {
        thrash(&builds, &args);
    }
    if args.wants("kernels") {
        kernels(&builds, &args);
    }
    if args.wants("collect") {
        collect(&builds, &args);
    }
    if args.wants("corpus") {
        corpus(&builds, &args);
    }
}
