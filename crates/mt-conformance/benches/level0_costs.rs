//! ADR-022 G.1's bench (slice WS-P2.1; §34.4 "speculative bookkeeping", "fallback progress" and
//! the win): what restricted Level 0 costs and gains a Smalltalk program — the flag on (`manytalk
//! run --level0`) against the flag off, the same binary alternating run by run (G.2). Its numbers
//! go into the sibling section of `benches/RESULTS.md`, "ManyTalk 0.2: restricted Level 0 behind
//! `--level0`", whose heading does not name the §34.4 baseline (G.1), so `tools/baseline_check.py`
//! keeps reading the flag-off baseline. Since slice WS-P6.1 (ADR-028 L.1; M9) the bench measures
//! broader Level 0 too: six sections more, each the same binary alternating the flag off,
//! `restricted` (`--level0`) and `broad` (`--level0=broad`, ADR-028 A.2) run by run, and the
//! `corpus` section under the three forms; their numbers go into M9's sections of `RESULTS.md`,
//! whose headings do not name the §34.4 baseline either (L.1, G.1's rule).
//!
//! Since slice WS-J5a's review the flag-off arm states `--jit off` (ADR-036 D.4 (b): Level 0 runs
//! interpreted, so the flag off is compared as the interpreter, not as the JIT the parallel
//! executor runs by default).
//!
//! Every doit is Smalltalk through the release `manytalk run`, as `family_costs` and `sched_costs`
//! run theirs: it first defines the bench's class, `Level0Bench` (a fresh identity class of the
//! category `Level0-Bench`, its methods compiled by the in-image compiler and installed, ADR-021
//! B.1, C.3) — whose methods are the sends a row speculates on —, then times its loop with
//! `SystemClock monotonicMillis`, checks its result and answers `{ ms }` followed by the deltas of
//! `RuntimeDiagnostics levelZero`'s fourteen counts over the timed loop (N.1: candidates, attempts,
//! accepted, dropped and the drops by cause, helped, waited, rewinds, suppressed, live attempts) —
//! in ADR-028 L.1's sections followed by R.1's fourteen of the chain (segments, released,
//! recovered and the recoveries by cause, stores logged, shared reads and writes, writes released,
//! resolved by the step bound and at a pick's end, B.7's two cases apart since slice WS-K13; slice
//! M9.0's fields 16 to 29, to 30 since then), as many as the image's record holds.
//!
//! Sections (`--only` picks them by name — a section's whole name first, so that `--only idle` is
//! G.1's `idle` alone and `--only broad` both of L.1's `-broad` sections —, G.1's table):
//!
//! - `attempt`: a pure send of about 1 µs (`one:`, five iterations of G.5's body) issued and
//!   observed at once, on one worker (helped by the continuation) and on 15 (handed off and waited
//!   for), against the same send inline (the flag off); µs per attempt and ns per send. Since
//!   slice WS-P2.2 the send stands in a method of its own (`oneVia:`, `^ self one: x`), as every
//!   row's candidate send does: until slice WS-L1.5's lever 2 a frame kept an accepted slot
//!   `Resolved` until it returned (D.5 before its amendment), so a candidate sent from the doit's
//!   own loop was attempted eight times and then ran inline with the table full; since lever 2
//!   frees the slot at its acceptance, such a loop's sends are attempted until the predictor
//!   suppresses their method (the `idle` section's `full` row).
//! - `handoff`: a send of 0 µs (`zero:`, a loop of no iteration, sent from `zeroVia:`) observed at
//!   once on 15 workers: the round trip issue → wake → run → publish → wake back; µs per round
//!   trip and the share of attempts the continuation ran itself (`helped`).
//! - `idle`: the flag on and no candidate taken — C.1's dispatch-bound `Plain` loop (`tx_costs`'
//!   loop) verbatim, the same loop over a method the summary rejects (`rejected:`, a store into an
//!   instance variable), over a `MAY_SPECULATE` method under the cost hint (`pure:`, no loop and no
//!   send) and, since slice WS-P2.2, over a candidate the predictor suppresses (`looped:`, a loop
//!   of one iteration observed at once, sent from `loopedVia:`: zero overlap, suppressed after
//!   four observations and for ever after its eleventh back-off) and over the same candidate sent
//!   from the loop's own frame (since slice WS-L1.5's lever 2 frees an accepted slot at its
//!   acceptance, attempted and suppressed as from a frame of its own; before it, its table full
//!   after eight acceptances and every later send inline after the whole candidacy test), under
//!   the reference executor as `tx_costs` runs the loop, over three environment sizes (`--pads`,
//!   default 0, 1 280 and 2 560 bytes: E.2's trap); the cost in per cent of the flag-off loop
//!   (G.5's rule ii: at most 2 %), per size and their median.
//! - `thrash`: fallback progress — a send whose every attempt a guard drops (`guarded:`, 50 µs of
//!   pure work, then a read of a class-side `var` instance variable, a shared cell) with a short
//!   prefix and with a long one (500 µs of pure work between the send and the barrier, all of it
//!   replayed by the rewind, C.7), and a pure 50 µs send observed at once (no overlap; sent from
//!   `pure50Via:`, a frame of its own, so that the predictor's zero-overlap lesson decides), under
//!   the reference executor and on 15 workers; the time with the flag on over the flag off, the
//!   method each count comes from, `suppressed`, and the sends never considered once the predictor
//!   suppressed the method until the epoch moves.
//! - `kernels`: the win — the n-way kernel `a := self f1: 1. b := self f2: 2. … ^ last := a + b +
//!   …` for n = 2, 4 and 8 (the store makes the summary reject the kernel itself, so its own send
//!   is never a candidate and its n sends are), bodies of about 10, 100 and 1 000 µs (pure loops
//!   shaped as G.5's bodies inside one method, odd `f`s over Integers and even ones over Floats),
//!   `f1:` … `f8:` as class-side methods (a class receiver) and as instance-side methods of an
//!   ordinary object (which `NO_RECEIVER_READ` admits, C.1), under the reference executor (1.0×
//!   expected) and on 1, 4, 8 and 15 workers; speed-up = flag-off time / flag-on time. Bodies of
//!   about 1 µs (`--bodies 1`, slice WS-P2.2) check what the predictor's floor keeps inline.
//! - `collect`: a pure `collect:` over an `Interval` (a `ValueSequence`) of 1 000 elements, each
//!   block sending a 100 µs body; the speed-up (none expected in M8, D.5).
//! - `corpus`: the corpus's own work — `manytalk test` under each executor, `manytalk verify corpus
//!   --fixpoint --parallel`, the stage-6 soak's selection over 20 parallel seeds (`manytalk test
//!   --parallel --seeds 1..20` with `scripts/stage6-gate.sh`'s soak filters) — wall times flag off
//!   and on; since slice WS-P2.2 `Conformance-LevelZero`'s seeded workloads (`(Level0Workload seed:
//!   s) digest` over `--workload-seeds` seeds, 100 by default, ADR-022 F.3), timed with their
//!   counts under the reference executor and on 15 workers; and the counts of one pass of the
//!   soak's selection composed under `--level0` (one `manytalk run --workers 15 --level0` per test
//!   class, every selected test a `Task`, as `gc_costs`' `soak` composes it): how much the corpus
//!   speculates at all. Since slice WS-P6.1 (ADR-028 L.1) under the flag off, `restricted` and
//!   `broad`: each suite run writes its results file (`--coverage`), and the suite's common tests'
//!   summed `duration_ms` — the tests every run of every form passed, C9.1's and WS-P2.3's method —
//!   stand beside the wall times; the composed pass runs under `restricted` and under `broad`, with
//!   the chain's counts.
//!
//! ADR-028 L.1's sections, each alternating the flag off, `restricted` and `broad` (their order
//! rotated round by round), each printing the three times, each form's ratio to the flag off,
//! `broad` against `restricted`, and both flagged forms' counts:
//!
//! - `segment`: G.1's `kernels` shape with *s* owned stores after each send (`--stores`, default
//!   1, 10 and 100) — instance-variable stores, straight-line, or stores into an Array the receiver
//!   holds, an inlined loop (`--store-kinds ivar,array`) —, n = 2, 4, 8, 100 µs bodies, an ordinary
//!   receiver the doit made, on 15 workers; the speed-up, and the cost of one more store from the
//!   rows at the fewest and the most stores. `restricted` is about 1.0× (its first store resolves
//!   the send, ADR-022 E row 10).
//! - `shared`: the same with *s* reads or *s* writes of the process's own shared cells after each
//!   send (a `SharedStorage` the doit made, each segment its own cells; `--accesses`,
//!   `--access-kinds reads,writes`); the speed-up and the cost per recorded read and per buffered
//!   and released write. `restricted` already gains on the reads (a shared read is no barrier:
//!   the callee writes nothing), and reads about 1.0× on the writes. In `recover` and
//!   `thrash-broad` each segment writes before it reads, so that its read lies after the chain's
//!   first buffered write, where a release validates it (ADR-028 D.3 step 2, D.7).
//! - `release`: a chain of k segments (`--segments`, 1, 2, 4, 8) of w buffered writes each
//!   (`--writes`, 0, 1, 10, 100), observed at once, 10 µs bodies, under the reference executor
//!   (each callee helped by the continuation: the time is the bookkeeping's) and on 15 workers; µs
//!   per released segment and per written orec. The whole-chain validation's share needs the
//!   chain's checkpoints or a profile, and is not separated here.
//! - `recover`: a segment's write of a cell of its own, then its read of a shared cell, then 10 µs
//!   or 500 µs of segment work (`--work`) while its callee (1 000 µs) runs, with a writer `Task` writing the cell every ~50 µs and
//!   without it, on 15 workers; µs per recovery and `broad`'s time against the flag off's with the
//!   writer, the replayed work included.
//! - `thrash-broad`: a chain of four segments of 100 µs bodies, each writing a cell of its own and
//!   then reading a cell a writer `Task` writes continuously, under the reference executor and on 15 workers; `broad` over the flag
//!   off (L.5's rule ii: within 1.5×) and the site's suppression (`recoveredByInterference`,
//!   `suppressed`).
//! - `idle-broad`: `kernels`' rows (100 µs bodies, n = 2, 4, 8, both receivers, 15 workers by
//!   default) and C.1's `Plain` loop with no candidate taken (`--idle-rows`, `plain` by default)
//!   over the environment sizes, `broad` against `restricted` in per cent (L.5's rule ii: within
//!   2 %; ADR-029 G.2); `--ways 0` leaves the kernels out and `--idle-rows none` the loop. Its rows
//!   report µs ([`TimedBy::Micros`]; ADR-029 G.2, G.3, K row 12): the image's one clock counts
//!   whole milliseconds, so the doit counts clock reads across the tick boundaries around its body.
//!   `--clock-twins yes` runs beside each row its twin timed by that clock and the vernier's own
//!   doit read by that clock, both in µs and their labels marked: the check that the vernier
//!   agrees with the clock on rows it can resolve, and what the doit's text alone moves.
//!
//! On slice M9.0's base `broad` speculates as `restricted` (its chain is WS-L2.1's): each section
//! says when no chain opened.
//!
//! Before its table each section prints the candidacy summary (B.3, `summary::candidacy`) of the
//! methods its rows send, computed in-process from this tree's corpus and the bench's sources, with
//! what C.1 and H.2's stream defaults make of each: rejected by the summary, not admitted, under
//! the cost hint, or a candidate.
//!
//! **Every timed run is bracketed** (slice WS-P2.2; G.2, ADR-021 E.2): the machine's total CPU
//! usage read before and after it ([`support::Bracketer`]), a run read at 5 % or more repeated
//! (`--tries N`, default 2) and, when every try was, kept and shown marked; each section prints
//! every run's bracket under its tables, and its ratios with the range over the paired runs (round
//! k's flag-off run against its flag-on run). On slice M8.0's base nothing speculated (every
//! attempt count 0, every ratio the dispatch's cost alone); since slice WS-L1.1 the flag on issues
//! attempts, and each section says how many.
//!
//! Options: `--runs N` (G.2: 5), `--workers a,b,…` (the parallel executor's worker counts of
//! `attempt`, `thrash`, `kernels` and `collect`; defaults 1,15, 15, 1,4,8,15 and 1,15; `handoff`
//! runs on 15), `--executors reference,1,15` (the executors of every section but `corpus`, in place
//! of its defaults), `--pads a,b,…` (`idle`), `--idle-runs N` (`idle`'s runs, `--runs` by
//! default), `--idle-rows plain,rejected,pure,suppressed,full` (`idle`'s rows, all five by
//! default), `--bodies 10,100,1000`, `--ways 2,4,8` and `--shapes class,instance` (the `kernels`
//! rows), `--workload-seeds N` (`corpus`), `--build NAME=MANYTALK,IMAGE`, repeated (every section
//! on several builds, alternating run by run, as `tx_costs`' option has them), `--manytalk PATH`,
//! `--image PATH`, `--tries N` and `--brackets off`, `--quick` (a smoke run: loops a sixteenth as
//! long, three runs, nothing bracketed; `corpus` on the statement's package, the fixpoint of one
//! package, two seeds, ten workload seeds and three composed classes). Every section also brackets
//! itself with CPU readings, as the other benches do.
//!
//! L.1's sections take `--stores`, `--store-kinds`, `--accesses`, `--access-kinds`, `--segments`,
//! `--writes` and `--work` (above), and `--bodies`, `--ways`, `--shapes`, `--executors`, `--pads`
//! and `--idle-rows` as G.1's do. `--dump-runs FILE` (slice WS-P6.2) writes every timed run of the
//! sections that go through `measure_forms` as one JSON line — section, row, executor, build,
//! form, round, environment pad, the doit's answer (milliseconds, then N.1's and R.1's counts) and
//! the run's CPU bracket — for an analysis of a row's runs one by one (ADR-028 L.5; the n = 2
//! kernel's two modes, WS-L2.3's finding). `--corpus-parts suite,fixpoint,soak,composed,workloads`
//! (default all) takes `corpus` in two holds.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench level0_costs
//! -- --runs 5` (`--only attempt,handoff,idle,thrash,kernels,collect,corpus` and ADR-028 L.1's
//! `segment,shared,release,recover,thrash-broad,idle-broad`).

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use mt_boot::{BootOptions, BootPlan, plan_corpus};
use mt_bytecode::summary::{Candidacy, candidacy};
use mt_compiler::{ClassContext, PermissiveGlobals, compile_method_source};
use support::image::{Cli, executor, flags as run_flags, selection_statements, soak_filters};
use support::{Args, Bracket, Bracketer, Section, brackets_summary, f1, f2, f3, median};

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

/// The chain's counts of ADR-028 R.1 (slice M9.0), after N.1's fourteen in the record: a doit of
/// the sections of ADR-028 L.1 answers their deltas too, after `COUNTS`' (fields 16 to 30 of
/// `RuntimeDiagnostics levelZero`, 16 to 29 until slice WS-K13 split `resolvedByBound`, ADR-029 K
/// row 10; an older image's shorter record answers as many as it holds, its sum where the split
/// counts stand, in the column of `resolvedByStepBound`).
const CHAIN_COUNTS: [&str; 15] = [
    "segments",
    "released",
    "recovered",
    "recoveredByInterference",
    "recoveredByDrop",
    "recoveredByEpoch",
    "recoveredByAuthority",
    "recoveredByCancellation",
    "recoveredByExhaustion",
    "storesLogged",
    "sharedReads",
    "sharedWrites",
    "writesReleased",
    "resolvedByStepBound",
    "resolvedAtPickEnd",
];

/// A count's index in a doit's answer (`{ ms. candidates. attempts. … }`, the chain's counts after
/// N.1's where the doit reads them).
fn at(name: &str) -> usize {
    1 + COUNTS
        .iter()
        .chain(&CHAIN_COUNTS)
        .position(|c| *c == name)
        .expect("a count of ADR-022 N.1 or ADR-028 R.1")
}

// ------------------------------------------------------------------------------------------
// The forms a section alternates (ADR-028 A.2, L.1)
// ------------------------------------------------------------------------------------------

/// A form of Level 0 a run takes (ADR-028 A.2; slice M9.0's `Level0Form`): the flag off, bare
/// `--level0` (`restricted`, M8's) or `--level0=broad`. Since slice WS-J5a's review the flag off
/// states `--jit off`: a Level 0 session runs interpreted (ADR-036 D.4 (b)), so that every
/// flag-off/flag-on ratio compares the interpreter with the interpreter, whatever the JIT's
/// default under the parallel executor and whatever `MANYTALK_JIT` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Off,
    Restricted,
    Broad,
}

impl Form {
    /// `manytalk`'s options for the form.
    fn flags(self) -> &'static [&'static str] {
        match self {
            Form::Off => &["--jit", "off"],
            Form::Restricted => &["--level0"],
            Form::Broad => &["--level0=broad"],
        }
    }

    /// The symbol `RuntimeDiagnostics levelZeroMode` answers under the form.
    fn mode(self) -> &'static str {
        match self {
            Form::Off => "disabled",
            Form::Restricted => "restricted",
            Form::Broad => "broad",
        }
    }
}

/// G.1's sections: the flag off against the flag on (`--level0`, `restricted`).
const PAIR: [Form; 2] = [Form::Off, Form::Restricted];

/// ADR-028 L.1's sections: the flag off, `restricted` and `broad`, alternating run by run.
const TRIPLE: [Form; 3] = [Form::Off, Form::Restricted, Form::Broad];

/// The column names of a section's forms: G.1's "flag off" and "flag on", or L.1's "flag off",
/// "restricted" and "broad".
fn form_names(forms: usize) -> &'static [&'static str] {
    if forms == 2 {
        &["flag off", "flag on"]
    } else {
        &["flag off", "restricted", "broad"]
    }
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
    /// The statement that defines `Level0Bench` and installs its methods, binding the doit's
    /// `bench` to the class: `Behavior primDefine:` with its header, sealed and bound (ADR-021
    /// C.3), every method compiled by `Compiler compile:in:classified:` and installed with
    /// `addSelector:withMethod:` — all inside `RuntimeDiagnostics withoutLevelZeroDo:` (N.1;
    /// slice WS-P2.2), whose block answers the class: under the flag a send of the definition
    /// (the in-image compiler's, a class receiver with literal arguments) is a candidate, and
    /// before slice WS-L1.5's lever 2 its accepted slot stayed `Resolved` in the doit's frame for
    /// the whole timed loop (D.5 before its amendment), so that every kernel call had seven slots
    /// of eight; the block keeps such sends out of the loop's counts still.
    fn prelude(&self) -> String {
        let names = |vars: &[&str], form: &str| {
            vars.iter()
                .map(|v| format!("'{form}{v}'"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut out = format!(
            "bench := RuntimeDiagnostics withoutLevelZeroDo: [ | d b | \
             d := Behavior primDefine: {{ #name -> #Level0Bench. #superclass -> #IdentityObject. \
             #instVars -> #({}). #classInstVars -> #({}). #category -> #'Level0-Bench' }}. \
             d privateSealDefined. b := d primBind. ",
            names(self.inst_vars, ""),
            names(self.class_inst_vars, "var ")
        );
        for m in &self.methods {
            let side = if m.class_side { "b class" } else { "b" };
            out.push_str(&format!(
                "{side} addSelector: #{} withMethod: (Compiler compile: '{}' in: {side} classified: #bench). ",
                m.selector,
                m.source.replace('\'', "''")
            ));
        }
        out.push_str("b ]. ");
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

/// A doit: the bench's class, `setup`, a wait until every actor of the image is idle, then `body`
/// timed with the counts read around it, then `check` (a Boolean expression; an `Error` when
/// false); answers `{ ms }` and the fourteen deltas. The wait (slice WS-P2.2; the condition of
/// `Level0Case >> waitForIdleActors`: no actor's turn active, nothing queued) keeps the
/// `SystemChangeNotifier`'s turns that the class's definition starts — which consider candidate
/// sends of their own under the flag — out of the timed loop and its counts; it runs inside
/// `RuntimeDiagnostics withoutLevelZeroDo:` (N.1), since its `allSatisfy:` is itself a candidate,
/// whose accepted slot stayed `Resolved` in the doit's frame for the whole loop before slice
/// WS-L1.5's lever 2 (D.5 before its amendment) and left every kernel call seven slots of eight.
fn doit(bench: &Bench, temps: &str, setup: &str, body: &str, check: &str) -> String {
    doit_with(bench, temps, setup, body, "", check, false)
}

/// How a doit reads the time around its timed body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TimedBy {
    /// `SystemClock monotonicMillis` around the body: the first answer in ms.
    Millis,
    /// A vernier on the same clock, whose reads take about 5 µs (ADR-029 G.2, G.3, K row 12; slice
    /// WS-P7.2): the image has no finer clock, and giving it one is outside the round (L.2: no
    /// corpus change). The doit starts at a tick of the clock, having counted the clock's reads
    /// in one whole tick (`ticks`), and after the body counts the reads until the next tick
    /// (`rest`): the time is `(ticks of the clock read + 1) * 1000 - (rest * 1000 / ticks)` µs. The
    /// counting loops are outside the timed body and read no Level 0 count (a clock read is a
    /// primitive). The first answer is in µs.
    Micros,
    /// The millisecond clock around the body, its reading answered in µs (`--clock-twins`: the
    /// check of [`TimedBy::Micros`] on rows long enough for the clock to resolve them).
    MillisInMicros,
    /// [`TimedBy::Micros`]'s doit answering its own millisecond reading in µs (`--clock-twins`), in
    /// runs of its own beside the vernier's: the same doit read by the clock, so that a difference
    /// from [`TimedBy::MillisInMicros`] is the doit's text and not the reading.
    VernierMillis,
}

/// What a row's label ends with when it is timed by the millisecond clock (`--clock-twins`).
const MS_TWIN: &str = "(the ms clock)";
/// What a row's label ends with when it is the vernier's doit read by that clock (`--clock-twins`).
const VERNIER_MS: &str = "(the vernier's doit, its ms reading)";

/// [`doit`] with `after` — statements run after the timed loop and its counts, before `check`
/// (ADR-028 L.1's `recover` and `thrash-broad`: the writer process stopped and joined) — and,
/// when `chain`, the chain's counts of ADR-028 R.1 answered after N.1's (`CHAIN_COUNTS`; as many
/// as the image's record holds).
fn doit_with(
    bench: &Bench,
    temps: &str,
    setup: &str,
    body: &str,
    after: &str,
    check: &str,
    chain: bool,
) -> String {
    doit_timed(
        TimedBy::Millis,
        bench,
        temps,
        setup,
        body,
        after,
        check,
        chain,
    )
}

/// [`doit_with`] with the body timed by `timed` ([`TimedBy`]).
#[allow(clippy::too_many_arguments)]
fn doit_timed(
    timed: TimedBy,
    bench: &Bench,
    temps: &str,
    setup: &str,
    body: &str,
    after: &str,
    check: &str,
    chain: bool,
) -> String {
    let (clock_temps, start, stop) = match timed {
        TimedBy::Millis => (
            "",
            "t0 := SystemClock monotonicMillis.",
            "ms := SystemClock monotonicMillis - t0.",
        ),
        TimedBy::Micros => (
            "e0 e1 e2 var ticks var rest ",
            "ticks := 0. rest := 0. \
             e0 := SystemClock monotonicMillis. [ SystemClock monotonicMillis = e0 ] whileTrue. \
             e1 := SystemClock monotonicMillis. \
             [ SystemClock monotonicMillis = e1 ] whileTrue: [ ticks := ticks + 1 ]. \
             t0 := SystemClock monotonicMillis.",
            "e2 := SystemClock monotonicMillis. \
             [ SystemClock monotonicMillis = e2 ] whileTrue: [ rest := rest + 1 ]. \
             ms := (e2 - t0 + 1 * 1000) - (rest * 1000 // (ticks max: 1)).",
        ),
        TimedBy::MillisInMicros => (
            "",
            "t0 := SystemClock monotonicMillis.",
            "ms := SystemClock monotonicMillis - t0 * 1000.",
        ),
        TimedBy::VernierMillis => (
            "e0 e1 e2 var ticks var rest ",
            "ticks := 0. rest := 0. \
             e0 := SystemClock monotonicMillis. [ SystemClock monotonicMillis = e0 ] whileTrue. \
             e1 := SystemClock monotonicMillis. \
             [ SystemClock monotonicMillis = e1 ] whileTrue: [ ticks := ticks + 1 ]. \
             t0 := SystemClock monotonicMillis.",
            "e2 := SystemClock monotonicMillis. \
             [ SystemClock monotonicMillis = e2 ] whileTrue: [ rest := rest + 1 ]. \
             ms := e2 - t0 * 1000.",
        ),
    };
    let after = if after.is_empty() {
        String::new()
    } else {
        format!("{after} ")
    };
    let counts = if chain {
        "(2 to: (z1 size min: 30))"
    } else {
        "(2 to: 15)"
    };
    format!(
        "| bench z0 z1 t0 ms {clock_temps}var idleWaits {temps} | {} {setup} \
         idleWaits := 0. \
         RuntimeDiagnostics withoutLevelZeroDo: [ \
             [ (RuntimeDiagnostics actors allSatisfy: [ :e | (e at: 3) isNil and: [ (e at: 4) = 0 ] ]) \
                 or: [ idleWaits > 1000000 ] ] whileFalse: [ idleWaits := idleWaits + 1. Processor yield ] ]. \
         z0 := RuntimeDiagnostics levelZero. {start} \
         {body} \
         {stop} z1 := RuntimeDiagnostics levelZero. \
         {after}({check}) ifFalse: [ Error signal: 'level0_costs check' ]. \
         {{ ms }} , ({counts} collect: [ :i | (z1 at: i) - (z0 at: i) ])",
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
/// before any history: rejected by the summary, not admitted, under the cost hint, or a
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
        return "`MAY_SPECULATE`, not admitted: it reads its ordinary receiver (C.1)".into();
    }
    if !(c.has(Candidacy::HAS_LOOP) || c.sends() >= 4) {
        return format!(
            "`MAY_SPECULATE`, admitted, under the cost hint (H.2: no loop, {} send{})",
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

/// One row of a table: its label, the executor (`None`: the reference executor), the doit and the
/// candidate sends its timed loop makes (0 where a row does not say).
struct Row {
    label: String,
    workers: Option<u32>,
    doit: String,
    sends: u64,
}

/// How a table relates the flag on to the flag off.
#[derive(Clone, Copy)]
enum Ratio {
    /// The flag on's time over the flag off's (a cost, or a thrash factor).
    OnOverOff,
    /// The flag off's time over the flag on's (a speed-up).
    SpeedUp,
}

impl Ratio {
    fn of(self, off: f64, on: f64) -> f64 {
        match self {
            Ratio::OnOverOff => on / off,
            Ratio::SpeedUp => off / on,
        }
    }
}

/// A row's numbers on one build: per form of the section (the flag off first; G.1's sections the
/// flag off and on, ADR-028 L.1's the flag off, `restricted` and `broad`), every timed run's
/// answer in round order (round k's runs a set), every run's CPU bracket, and per value of the
/// doit's answer the median over the runs.
struct Measured {
    runs: Vec<Vec<Vec<f64>>>,
    brackets: Vec<Vec<Bracket>>,
    medians: Vec<Vec<f64>>,
}

impl Measured {
    fn new(runs: Vec<Vec<Vec<f64>>>, brackets: Vec<Vec<Bracket>>) -> Measured {
        Measured {
            medians: runs.iter().map(|r| medians_of(r)).collect(),
            runs,
            brackets,
        }
    }

    /// The flag off's medians.
    fn off(&self) -> &[f64] {
        &self.medians[0]
    }

    /// The flag on's medians: G.1's `--level0` (the second form).
    fn on(&self) -> &[f64] {
        &self.medians[1]
    }

    /// Form `f`'s median time, ms.
    fn time(&self, f: usize) -> f64 {
        self.medians[f][0]
    }

    /// The flag on's median of count `name`.
    fn count(&self, name: &str) -> f64 {
        self.count_in(1, name)
    }

    /// Form `f`'s median of count `name` (NaN where the doit did not answer it).
    fn count_in(&self, f: usize, name: &str) -> f64 {
        self.medians[f].get(at(name)).copied().unwrap_or(f64::NAN)
    }

    /// The range of `ratio` over the paired runs: round k's flag-off run against its flag-on run.
    fn ratio_range(&self, ratio: Ratio) -> (f64, f64) {
        self.ratio_range_of(0, 1, ratio)
    }

    /// The range of `ratio` over the paired runs of forms `a` (its "off" side) and `b`: round k's
    /// run of `a` against its run of `b`.
    fn ratio_range_of(&self, a: usize, b: usize, ratio: Ratio) -> (f64, f64) {
        let values: Vec<f64> = self.runs[a]
            .iter()
            .zip(&self.runs[b])
            .map(|(x, y)| ratio.of(x[0], y[0]))
            .collect();
        range(&values)
    }

    /// Every run's bracket, the flag off's first.
    fn brackets(&self) -> Vec<Bracket> {
        self.brackets.iter().flatten().copied().collect()
    }
}

/// The smallest and the largest of `values` (infinities for none).
fn range(values: &[f64]) -> (f64, f64) {
    (
        values.iter().copied().fold(f64::INFINITY, f64::min),
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

/// `--dump-runs FILE` (slice WS-P6.2): the file every timed run of [`measure_forms`] is appended
/// to as a JSON line, and the section it belongs to ([`section_wanted`] sets it).
static DUMP: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
static DUMP_SECTION: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Appends one timed run to `--dump-runs`' file, if one is open: outside the run's own timing and
/// its brackets, so a dump changes nothing that is measured.
fn dump_run(
    row: &Row,
    build: &Build,
    form: Form,
    round: usize,
    pad: usize,
    values: &[f64],
    bracket: &Bracket,
) {
    use std::io::Write;
    let mut guard = DUMP.lock().unwrap_or_else(|e| e.into_inner());
    let Some(file) = guard.as_mut() else {
        return;
    };
    let section = DUMP_SECTION.lock().unwrap_or_else(|e| e.into_inner());
    let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    let _ = writeln!(
        file,
        "{{\"section\":{:?},\"row\":{:?},\"executor\":{:?},\"build\":{:?},\"form\":{:?},\"round\":{},\"pad\":{},\"values\":[{}],\"before\":{},\"after\":{},\"tries\":{}}}",
        *section,
        row.label,
        executor(row.workers),
        build.name,
        form.mode(),
        round,
        pad,
        values.join(","),
        bracket.before,
        bracket.after,
        bracket.tries,
    );
}

/// `manytalk run`'s options for a row under `form`.
fn form_flags(row: &Row, form: Form) -> Vec<String> {
    run_flags(row.workers, form.flags())
}

/// Runs `rows` on every build with the flag off and on: [`measure_forms`] over G.1's two forms.
fn measure(
    builds: &[Build],
    rows: &[Row],
    runs: usize,
    pad: usize,
    br: &mut Bracketer,
) -> Vec<Vec<Measured>> {
    measure_forms(builds, rows, &PAIR, runs, pad, br)
}

/// Runs `rows` on every build under each of `forms`: one warm-up of each, then `runs` rounds,
/// each running every row on every build under every form — the forms alternating run by run,
/// their order rotated round by round, so that two forms swap places every other round
/// (ADR-022 G.2, ADR-021 E.2; ADR-028 L.1: the flag off, `restricted` and `broad`) —, every timed
/// run bracketed by `br`, the environment grown by `pad` bytes (`MT_PAD`). Answers per build, per
/// row, the runs and their medians, per form in `forms`' order.
fn measure_forms(
    builds: &[Build],
    rows: &[Row],
    forms: &[Form],
    runs: usize,
    pad: usize,
    br: &mut Bracketer,
) -> Vec<Vec<Measured>> {
    for row in rows {
        for b in builds {
            for &form in forms {
                let _ = b.cli.run_padded(&form_flags(row, form), &row.doit, pad);
            }
        }
    }
    br.forget();
    let k = forms.len();
    type Runs = (Vec<Vec<Vec<f64>>>, Vec<Vec<Bracket>>);
    let mut samples: Vec<Vec<Runs>> = (0..builds.len())
        .map(|_| {
            (0..rows.len())
                .map(|_| (vec![Vec::new(); k], vec![Vec::new(); k]))
                .collect()
        })
        .collect();
    for round in 0..runs {
        for (r, row) in rows.iter().enumerate() {
            for (b, build) in builds.iter().enumerate() {
                for i in 0..k {
                    let f = (i + round) % k;
                    let (v, bracket) = br.run(|| {
                        build
                            .cli
                            .run_padded(&form_flags(row, forms[f]), &row.doit, pad)
                    });
                    dump_run(row, build, forms[f], round, pad, &v, &bracket);
                    let (values, brackets) = &mut samples[b][r];
                    values[f].push(v);
                    brackets[f].push(bracket);
                }
            }
        }
    }
    samples
        .into_iter()
        .map(|per_row| {
            per_row
                .into_iter()
                .map(|(values, brackets)| Measured::new(values, brackets))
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

/// Prints `rows` measured on `builds` as one table: the times, the ratio with its range over the
/// paired runs, and the flag-on runs' counts (medians).
fn print_table(builds: &[Build], rows: &[Row], m: &[Vec<Measured>], ratio: Ratio) {
    let ratio_name = match ratio {
        Ratio::OnOverOff => "flag on / flag off",
        Ratio::SpeedUp => "speed-up, off / on",
    };
    println!(
        "| row | executor | build | flag off, ms | flag on, ms | {ratio_name} | paired runs | candidates | attempts | accepted | dropped (by a guard) | helped | waited | rewinds | suppressed |"
    );
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let (off, on) = (x.off()[0], x.on()[0]);
            let (lo, hi) = x.ratio_range(ratio);
            println!(
                "| {} | {} | {} | {} | {} | {}× | {}–{}× | {} | {} | {} | {} ({}) | {} | {} | {} | {} |",
                row.label,
                executor(row.workers),
                build.name,
                f1(off),
                f1(on),
                f2(ratio.of(off, on)),
                f2(lo),
                f2(hi),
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

/// One row of a section's table of brackets: its label, the executor, the build and its runs.
struct BracketRow<'a> {
    label: String,
    executor: String,
    build: String,
    m: &'a Measured,
}

/// The bracket rows of `rows` measured on `builds`, labelled by the rows' labels.
fn bracket_rows<'a>(builds: &[Build], rows: &[Row], m: &'a [Vec<Measured>]) -> Vec<BracketRow<'a>> {
    let mut out = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            out.push(BracketRow {
                label: row.label.clone(),
                executor: executor(row.workers),
                build: build.name.clone(),
                m: &m[b][r],
            });
        }
    }
    out
}

/// Prints every timed run's CPU bracket of a section (G.2), then the section's summary of them.
fn print_brackets(rows: &[BracketRow<'_>], br: &Bracketer) {
    print_brackets_in(rows, br, "ms");
}

/// [`print_brackets`], the runs' first answer in `unit` (`idle-broad`'s µs: [`TimedBy::Micros`]).
fn print_brackets_in(rows: &[BracketRow<'_>], br: &Bracketer, unit: &str) {
    let all: Vec<Bracket> = rows.iter().flat_map(|r| r.m.brackets()).collect();
    if !br.enabled {
        println!("\nThe runs were not bracketed (`--brackets off` or `--quick`).");
        return;
    }
    println!(
        "\nEvery timed run in run order — its time in {unit}, then its CPU bracket: the total CPU usage (user + sys, the second sample of `top -l 2 -n 0 -s 2`) before / after it, %; `×n` a run that took n tries after a reading of 5 % or more, **bold** a run kept marked:\n"
    );
    let names = form_names(rows.first().map_or(2, |r| r.m.runs.len()));
    println!("| row | executor | build | {} |", names.join(" | "));
    println!("|---|---|---|{}", "---|".repeat(names.len()));
    let shown = |runs: &[Vec<f64>], b: &[Bracket]| {
        runs.iter()
            .zip(b)
            .map(|(run, b)| format!("{:.0} {}", run[0], b.shown()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for r in rows {
        let cells: Vec<String> =
            r.m.runs
                .iter()
                .zip(&r.m.brackets)
                .map(|(runs, b)| shown(runs, b))
                .collect();
        println!(
            "| {} | {} | {} | {} |",
            r.label,
            r.executor,
            r.build,
            cells.join(" | ")
        );
    }
    println!("\nThe section's timed runs: {}.", brackets_summary(&all));
}

/// Says under a table whether anything speculated.
fn speculated(m: &[Vec<Measured>]) {
    let attempts: f64 = m.iter().flatten().map(|x| x.count("attempts")).sum();
    let candidates: f64 = m.iter().flatten().map(|x| x.count("candidates")).sum();
    if attempts == 0.0 && candidates == 0.0 {
        println!(
            "\n**Nothing speculated**: every candidate and attempt count is 0 (`RuntimeDiagnostics levelZero`), so the flag on runs every send inline and each ratio is the dispatch's cost alone — `run_for`'s `Level0` arm against its `Plain` arm, 1.0× within the runs' spread (a build without attempts: slice M8.0's skeleton modes)."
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

/// A section's executors: `--executors reference,1,15` when given — each `reference` (the
/// reference executor) or a parallel worker count —, else `default`.
fn executors(args: &Args, default: Vec<Option<u32>>) -> Vec<Option<u32>> {
    match args.option("executors") {
        Some(list) => list
            .split(',')
            .filter_map(|e| {
                if e == "reference" {
                    Some(None)
                } else {
                    e.parse().ok().map(Some)
                }
            })
            .collect(),
        None => default,
    }
}

/// The reference executor, when `reference`, then the parallel worker counts of `--workers` or
/// `default`.
fn with_workers(args: &Args, reference: bool, default: &[u32]) -> Vec<Option<u32>> {
    let mut out = if reference { vec![None] } else { Vec::new() };
    out.extend(workers(args, default).into_iter().map(Some));
    out
}

/// The numbers of option `--key a,b,…`, or `default`.
fn numbers(args: &Args, key: &str, default: &[u64]) -> Vec<u64> {
    args.option(key)
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| default.to_vec())
}

/// The closing paragraph every table shares.
fn method_note(args: &Args, runs: usize, builds: &[Build], br: &Bracketer) {
    println!(
        "\nMedians of {runs}, the flag off and on alternating run by run{} after a warm-up run of each; every doit defines `Level0Bench` first, outside its timed loop.{}{}",
        if builds.len() > 1 {
            ", the builds in turn"
        } else {
            ""
        },
        if br.enabled {
            format!(
                " Every timed run bracketed by CPU readings, a run read at 5 % or more taking up to {} tries.",
                br.tries
            )
        } else {
            String::new()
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

fn attempt(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "speculative bookkeeping (ADR-022 G.1 `attempt`): a pure send of about 1 µs issued and observed at once, the flag on against the flag off, through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: vec![
            Method::class("one:", body_method("one:", 5, false)),
            Method::class("oneVia:", "oneVia: x ^ self one: x"),
        ],
    };
    Summaries::print(&[
        (
            "`Level0Bench class >> one:` (five iterations of G.5's body)".into(),
            bench.summary("one:", true),
            Receiver::Class,
        ),
        (
            "`Level0Bench class >> oneVia:` (`^ self one: x`: the send in a frame of its own)"
                .into(),
            bench.summary("oneVia:", true),
            Receiver::Class,
        ),
    ]);
    let k = args.scaled(200_000);
    let d = doit(
        &bench,
        "var s",
        "s := 0.",
        &format!("1 to: {k} do: [ :i | s := s + (bench oneVia: i) ]."),
        &format!("s = ((30 * {k}) + ({k} * ({k} + 1) // 2))"),
    );
    let rows: Vec<Row> = executors(args, with_workers(args, false, &[1, 15]))
        .into_iter()
        .map(|n| Row {
            label: format!("{k} sends of `one:`, each in a frame of its own and observed at once"),
            workers: n,
            doit: d.clone(),
            sends: k,
        })
        .collect();
    let m = measure(builds, &rows, args.runs, 0, br);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| executor | build | ns per send, (on − off) / K | µs per attempt, (on − off) / attempts | attempts, of K |"
    );
    println!("|---|---|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let attempts = x.count("attempts");
            println!(
                "| {} | {} | {} | {} | {} % |",
                executor(row.workers),
                build.name,
                f1((x.on()[0] - x.off()[0]) * 1e6 / k as f64),
                if attempts > 0.0 {
                    f2((x.on()[0] - x.off()[0]) * 1e3 / attempts)
                } else {
                    "-".into()
                },
                f1(attempts / k as f64 * 100.0)
            );
        }
    }
    speculated(&m);
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nAn attempt's parts — the snapshot, the shell, the deque push, the wake, the acceptance and the relabel (G.1) — are one difference here; telling them apart needs the attempt's checkpoints (N.2) or a profile. A send observed at once has no overlap, so H.2's predictor suppresses the method after four such observations and, after its eleventh back-off, until the epoch moves: with the stream defaults the row measures the flag's cost per send of a suppressed method. An attempt's own cost needs the zero-overlap lesson off — a scratch build beside this one (`--build`), as slice WS-P2.2 measured it — and the counts say which ran."
    );
    method_note(args, args.runs, builds, br);
    s.end();
}

fn handoff(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "speculative bookkeeping (ADR-022 G.1 `handoff`): a send of 0 µs observed at once on 15 workers — the round trip issue → wake → run → publish → wake back — through `manytalk run`",
    );
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: vec![
            Method::class(
                "zero:",
                "zero: x | var acc | acc := 0. 1 to: 0 do: [ :i | acc := acc + i ]. ^ acc + x",
            ),
            Method::class("zeroVia:", "zeroVia: x ^ self zero: x"),
        ],
    };
    Summaries::print(&[
        (
            "`Level0Bench class >> zero:` (a loop of no iteration)".into(),
            bench.summary("zero:", true),
            Receiver::Class,
        ),
        (
            "`Level0Bench class >> zeroVia:` (`^ self zero: x`: the send in a frame of its own)"
                .into(),
            bench.summary("zeroVia:", true),
            Receiver::Class,
        ),
    ]);
    let k = args.scaled(200_000);
    let d = doit(
        &bench,
        "var s",
        "s := 0.",
        &format!("1 to: {k} do: [ :i | s := s + (bench zeroVia: i) ]."),
        &format!("s = ({k} * ({k} + 1) // 2)"),
    );
    let rows: Vec<Row> = executors(args, vec![Some(15)])
        .into_iter()
        .map(|n| Row {
            label: format!("{k} sends of `zero:`, each in a frame of its own and observed at once"),
            workers: n,
            doit: d.clone(),
            sends: k,
        })
        .collect();
    let m = measure(builds, &rows, args.runs, 0, br);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| executor | build | µs per round trip, (on − off) / attempts | helped, of the attempts | waited, of the attempts | ns per send, (on − off) / K |"
    );
    println!("|---|---|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let attempts = x.count("attempts");
            let share = |name: &str| {
                if attempts > 0.0 {
                    format!("{} %", f1(x.count(name) / attempts * 100.0))
                } else {
                    "-".into()
                }
            };
            println!(
                "| {} | {} | {} | {} | {} | {} |",
                executor(row.workers),
                build.name,
                if attempts > 0.0 {
                    f2((x.on()[0] - x.off()[0]) * 1e3 / attempts)
                } else {
                    "-".into()
                },
                share("helped"),
                share("waited"),
                f1((x.on()[0] - x.off()[0]) * 1e6 / k as f64)
            );
        }
    }
    speculated(&m);
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nA 0 µs attempt is under the predictor's floor (H.2: 5 µs of an attempt's own run since slice WS-L1.5) by construction and is suppressed after four: the round trip needs the zero-overlap lesson off (a scratch build beside this one, `--build`), and the counts say how many attempts ran and how many the continuation helped — an entry still `Issued` when the continuation observes is run by the continuation itself (H.1), so a round trip is the share neither helped nor run inline."
    );
    method_note(args, args.runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// idle: the flag on and no candidate taken
// ------------------------------------------------------------------------------------------

/// C.1's dispatch-bound loop as `tx_costs`' `PLAIN` writes it, `n` iterations (one million but in
/// a smoke run) of `at:put:` and `at:`, `max:` and `OrderedCollection` sends; `put` is what
/// `at:put:` stores — `i` in `tx_costs`' loop, a probe's send in the others.
fn plain_loop(n: u64, put: &str) -> String {
    format!(
        "1 to: {n} do: [ :i | \
             a at: i \\\\ 100 + 1 put: {put}. \
             m := m max: (a at: i \\\\ 100 + 1). \
             oc addLast: i. \
             oc size > 10 ifTrue: [ oc removeFirst ] ]."
    )
}

fn idle(builds: &[Build], args: &Args, summaries: &mut Summaries, br: &mut Bracketer) {
    let s = Section::start(
        "the flag on and no candidate taken (ADR-022 G.1 `idle`, D.6, G.5 rule ii): C.1's `Plain` loop under `--level0` against the flag off, through `manytalk run` (the reference executor)",
    );
    let bench = Bench {
        inst_vars: &["last"],
        class_inst_vars: &[],
        methods: vec![
            Method::instance("rejected:", "rejected: n last := n. ^ n"),
            Method::instance("pure:", "pure: n ^ n"),
            Method::instance(
                "looped:",
                "looped: n | var acc | acc := n. 1 to: 1 do: [ :j | acc := acc + j ]. ^ acc - 1",
            ),
            Method::instance("loopedVia:", "loopedVia: n ^ self looped: n"),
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
        (
            "`Level0Bench >> looped:` (a loop of one iteration)".into(),
            bench.summary("looped:", false),
            Receiver::Ordinary,
        ),
        (
            "`Level0Bench >> loopedVia:` (`^ self looped: n`)".into(),
            bench.summary("loopedVia:", false),
            Receiver::Ordinary,
        ),
    ]);
    let setup = "a := Array new: 100. oc := OrderedCollection new. m := 0. probe := bench new.";
    let temps = "a oc var m probe";
    let n = args.scaled(1_000_000);
    let row = |label: &str, put: &str| Row {
        label: label.into(),
        workers: None,
        doit: doit(&bench, temps, setup, &plain_loop(n, put), "oc size = 10"),
        sends: if put == "i" { 0 } else { n },
    };
    // `--idle-rows`: which rows, by key (all five by default).
    let wanted: Vec<String> = args
        .option("idle-rows")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| {
            ["plain", "rejected", "pure", "suppressed", "full"]
                .map(str::to_string)
                .to_vec()
        });
    let rows: Vec<Row> = [
        ("plain", "C.1's `Plain` loop, `tx_costs`' verbatim", "i"),
        (
            "rejected",
            "the same loop over a method the summary rejects: `put: (probe rejected: i)`",
            "(probe rejected: i)",
        ),
        (
            "pure",
            "the same loop over a `MAY_SPECULATE` method under the cost hint: `put: (probe pure: i)`",
            "(probe pure: i)",
        ),
        (
            "suppressed",
            "the same loop over a candidate the predictor suppresses, each send in a frame of its own: `put: (probe loopedVia: i)`",
            "(probe loopedVia: i)",
        ),
        (
            "full",
            "the same loop over a candidate sent from the loop's own frame, its slot freed at each acceptance (slice WS-L1.5's lever 2): `put: (probe looped: i)`",
            "(probe looped: i)",
        ),
    ]
    .into_iter()
    .filter(|(key, _, _)| wanted.iter().any(|w| w == key))
    .map(|(_, label, put)| row(label, put))
    .collect();
    let pads: Vec<usize> = args
        .option("pads")
        .map(|list| list.split(',').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_else(|| vec![0, 1280, 2560]);
    let runs = args
        .option("idle-runs")
        .and_then(|r| r.parse().ok())
        .unwrap_or(args.runs)
        .max(1);
    let per_pad: Vec<Vec<Vec<Measured>>> = pads
        .iter()
        .map(|&pad| measure(builds, &rows, runs, pad, br))
        .collect();
    println!(
        "| row | build | environment, bytes | flag off, ms | flag on, ms | on − off, % of the flag-off loop | paired runs, % | candidates | attempts | suppressed |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            for (p, &pad) in pads.iter().enumerate() {
                let x = &per_pad[p][b][r];
                let (lo, hi) = x.ratio_range(Ratio::OnOverOff);
                println!(
                    "| {} | {} | {pad} | {} | {} | {} % | {} to {} % | {} | {} | {} |",
                    row.label,
                    build.name,
                    f1(x.off()[0]),
                    f1(x.on()[0]),
                    f2((x.on()[0] / x.off()[0] - 1.0) * 100.0),
                    f2((lo - 1.0) * 100.0),
                    f2((hi - 1.0) * 100.0),
                    x.count("candidates"),
                    x.count("attempts"),
                    x.count("suppressed"),
                );
            }
        }
    }
    println!(
        "\n| row | build | flag off, ms: median of the sizes (range) | flag on, ms | **the idle cost**: on − off, % — median of the sizes (range) |"
    );
    println!("|---|---|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let off: Vec<f64> = (0..pads.len()).map(|p| per_pad[p][b][r].off()[0]).collect();
            let on: Vec<f64> = (0..pads.len()).map(|p| per_pad[p][b][r].on()[0]).collect();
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
    let mut brackets = Vec::new();
    for (p, &pad) in pads.iter().enumerate() {
        for mut b in bracket_rows(builds, &rows, &per_pad[p]) {
            b.label = format!("{} ({pad} bytes)", b.label);
            brackets.push(b);
        }
    }
    let flat: Vec<&Measured> = per_pad.iter().flatten().flatten().collect();
    let attempts: f64 = flat.iter().map(|x| x.count("attempts")).sum();
    let candidates: f64 = flat.iter().map(|x| x.count("candidates")).sum();
    println!(
        "\nThe flag on considered {candidates} sends and issued {attempts} attempts over these rows (medians of the runs, summed)."
    );
    print_brackets(&brackets, br);
    println!(
        "\nG.5's rule (ii) keeps the flag when the idle cost of the candidacy test is at most 2 % of the `Plain` loop: under the flag every `Send` of every frame takes C.1's test of the cache entry's summary byte and, past it, the operands' and the process's checks and the predictor's say (D.6: and `live`'s load at a barrier). Two rows beyond G.1's (slice WS-P2.2): a candidate the predictor suppresses (`looped:`, a loop of one iteration observed at once, sent from `loopedVia:`, a frame of its own each time) is attempted four times a back-off — zero overlap under the reference executor, which reads no clock —, its candidacies counted down between them, and after its eleventh back-off has neither bit, when it costs a send what a rejected method costs; and the same candidate sent from the loop's own frame: since slice WS-L1.5's lever 2 an accepted slot is freed at its acceptance (D.5 amended), so the frame's sends are attempted four times a back-off, as the row before's are (the table's counts), until the predictor suppresses the method for good, and from then on each send costs what a suppressed callee's does (before lever 2: eight accepted attempts, then a full table and every send inline after the whole candidacy test, the predictor learning nothing from it). The environment grown by each size in turn (`MT_PAD`, E.2's trap: a stack offset moves this loop by more than the cost measured)."
    );
    method_note(args, runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// thrash: fallback progress
// ------------------------------------------------------------------------------------------

fn thrash(builds: &[Build], args: &Args, br: &mut Bracketer) {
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
            Method::class("pure50Via:", "pure50Via: x ^ self pure50: x"),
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
    let rows_of = |n: Option<u32>| {
        vec![
            Row {
                label: format!(
                    "{k} sends of `Level0Bench class >> guarded:`, a guard drops each attempt; a short prefix"
                ),
                workers: n,
                doit: doit(
                    &bench,
                    "var s",
                    "bench setHits: 0. s := 0.",
                    &format!("1 to: {k} do: [ :i | s := s + (bench guarded: i) ]."),
                    &expected(k),
                ),
                sends: k,
            },
            Row {
                label: format!(
                    "{k2} sends of `Level0Bench class >> guarded:`; a long prefix: 500 µs of pure work between the send and the barrier"
                ),
                workers: n,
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
                sends: k2,
            },
            Row {
                label: format!(
                    "{k} sends of `Level0Bench class >> pure50:`, each in a frame of its own (`pure50Via:`) and observed at once (no overlap)"
                ),
                workers: n,
                doit: doit(
                    &bench,
                    "var s",
                    "s := 0.",
                    &format!("1 to: {k} do: [ :i | s := s + (bench pure50Via: i) ]."),
                    &expected(k),
                ),
                sends: k,
            },
        ]
    };
    let rows: Vec<Row> = executors(args, with_workers(args, true, &[15]))
        .into_iter()
        .flat_map(rows_of)
        .collect();
    let m = measure(builds, &rows, args.runs, 0, br);
    print_table(builds, &rows, &m, Ratio::OnOverOff);
    println!(
        "\n| row | executor | build | **the thrash factor**, on / off (paired runs) | candidates | attempts | dropped by a guard | accepted | suppressed | sends never considered: K − candidates |"
    );
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let (lo, hi) = x.ratio_range(Ratio::OnOverOff);
            println!(
                "| {} | {} | {} | **{}×** ({}–{}×) | {} | {} | {} | {} | {} | {} |",
                row.label,
                executor(row.workers),
                build.name,
                f2(x.on()[0] / x.off()[0]),
                f2(lo),
                f2(hi),
                x.count("candidates"),
                x.count("attempts"),
                x.count("droppedByGuard"),
                x.count("accepted"),
                x.count("suppressed"),
                row.sends as f64 - x.count("candidates"),
            );
        }
    }
    speculated(&m);
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nG.5's rule (iii) keeps the flag when the thrash workload, its long-prefix row included, runs within 1.5× of the flag-off time with the suppression visible. H.2 suppresses a method after its first drop of any cause or refusal of its operands — the next 2^k candidacies inline, k from 1 to 2 (slice WS-L1.5's lever 3; to 10 before it) — and after its third such lesson until the epoch moves, when its send costs one test of the byte and counts as no candidate (slice WS-L1.2); a method observed at once, alone (`pure50:`), is suppressed after four zero-overlap observations a back-off. Each worker's predictor learns on its own, so a continuation that moves between workers is tried again on each."
    );
    method_note(args, args.runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// kernels: the win
// ------------------------------------------------------------------------------------------

/// The kernels' bodies: their name, their µs, the Integer bodies' iterations and the Float
/// bodies'. The 1 µs bodies run only when `--bodies` names them.
const KERNEL_BODIES: [(&str, u64, u64, u64); 4] = [
    ("1 µs", 1, 5, 1),
    ("10 µs", 10, 50, 5),
    ("100 µs", 100, 500, 53),
    ("1 000 µs", 1_000, 5_000, 535),
];

/// The kernels' speed-ups over the environment sizes (`--pads`), a list per row in the rows'
/// order, keyed by the row's table cells (its body, n, receiver, executor and build).
#[derive(Default)]
struct Speedups(Vec<(String, Vec<f64>)>);

impl Speedups {
    /// Adds the speed-up `value` of the row `key` at one more size.
    fn push(&mut self, key: String, value: f64) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, values)) => values.push(value),
            None => self.0.push((key, vec![value])),
        }
    }
}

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

fn kernels(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the win (ADR-022 G.1 `kernels`, G.5 rule i): the n-way kernel of independent pure sends, the flag on against the flag off, through `manytalk run`",
    );
    let execs = executors(args, with_workers(args, true, &[1, 4, 8, 15]));
    let bodies = numbers(args, "bodies", &[10, 100, 1_000]);
    let ways = numbers(args, "ways", &[2, 4, 8]);
    let shapes: Vec<String> = args
        .option("shapes")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| vec!["class".into(), "instance".into()]);
    // `--pads a,b,…` (slice WS-P2.2): the environment sizes, each row measured at each (E.2's
    // trap moves the kernels' flag-off loop by up to a tenth); one size, 0 bytes, by default.
    let pads: Vec<usize> = args
        .option("pads")
        .map(|list| list.split(',').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_else(|| vec![0]);
    let mut over_pads = Speedups::default();
    let mut first = true;
    let mut all: Vec<(String, Vec<Row>, Vec<Vec<Measured>>)> = Vec::new();
    for &(body, us, l_int, l_float) in KERNEL_BODIES.iter().filter(|b| bodies.contains(&b.1)) {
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
                    "`Level0Bench class >> f1:` (an Integer body)".into(),
                    bench.summary("f1:", true),
                    Receiver::Class,
                ),
                (
                    "`Level0Bench >> f2:` (a Float body), on an ordinary receiver".into(),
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
                "| body | n | receiver | repetitions | environment, bytes | executor | build | flag off, ms | flag on, ms | **speed-up**, off / on | paired runs | attempts | accepted | helped | waited | suppressed |"
            );
            println!(
                "|---|---:|---|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
            );
            first = false;
        }
        for n in ways.iter().copied().filter(|n| [2, 4, 8].contains(n)) {
            // About a second of the flag-off loop: n bodies of `us` µs a repetition.
            let reps = args.scaled((1_000_000 / (n * us)).max(1));
            for (shape, receiver) in [("class", "bench"), ("instance", "bench new")] {
                if !shapes.iter().any(|s| s == shape) {
                    continue;
                }
                let d = doit(
                    &bench,
                    "recv expected var s",
                    &format!("recv := {receiver}. expected := recv kernel{n}. s := 0."),
                    &format!("1 to: {reps} do: [ :r | s := s + recv kernel{n} ]."),
                    &format!("s = (expected * {reps})"),
                );
                for &pad in &pads {
                    let rows: Vec<Row> = execs
                        .iter()
                        .map(|&w| Row {
                            label: if pads.len() > 1 {
                                format!("{body}, n = {n}, {shape}, {pad} bytes")
                            } else {
                                format!("{body}, n = {n}, {shape}")
                            },
                            workers: w,
                            doit: d.clone(),
                            sends: n * reps,
                        })
                        .collect();
                    let m = measure(builds, &rows, args.runs, pad, br);
                    for (r, row) in rows.iter().enumerate() {
                        for (b, build) in builds.iter().enumerate() {
                            let x = &m[b][r];
                            let (lo, hi) = x.ratio_range(Ratio::SpeedUp);
                            println!(
                                "| {body} | {n} | {shape} | {reps} | {pad} | {} | {} | {} | {} | **{}×** | {}–{}× | {} | {} | {} | {} | {} |",
                                executor(row.workers),
                                build.name,
                                f1(x.off()[0]),
                                f1(x.on()[0]),
                                f2(x.off()[0] / x.on()[0]),
                                f2(lo),
                                f2(hi),
                                x.count("attempts"),
                                x.count("accepted"),
                                x.count("helped"),
                                x.count("waited"),
                                x.count("suppressed"),
                            );
                            over_pads.push(
                                format!(
                                    "| {body} | {n} | {shape} | {} | {} |",
                                    executor(row.workers),
                                    build.name
                                ),
                                x.off()[0] / x.on()[0],
                            );
                        }
                    }
                    all.push((format!("{body}, n = {n}, {shape}"), rows, m));
                }
            }
        }
    }
    if pads.len() > 1 {
        println!(
            "\nThe speed-ups over the environment sizes ({} bytes; E.2's trap: a stack offset moves the flag-off and the flag-on loops differently):\n",
            pads.iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!(
            "| body | n | receiver | executor | build | speed-ups, size by size | **median of the sizes** (range) |"
        );
        println!("|---|---:|---|---|---|---|---:|");
        for (key, ups) in &over_pads.0 {
            let (lo, hi) = range(ups);
            println!(
                "{key} {} | **{}×** ({}–{}×) |",
                ups.iter()
                    .map(|u| format!("{}×", f2(*u)))
                    .collect::<Vec<_>>()
                    .join(", "),
                f2(median(&mut ups.clone())),
                f2(lo),
                f2(hi)
            );
        }
    }
    let attempts: f64 = all
        .iter()
        .flat_map(|(_, _, m)| m.iter().flatten())
        .map(|x| x.count("attempts"))
        .sum();
    println!(
        "\nThe flag on issued {attempts} attempts over these rows (medians of the runs, summed)."
    );
    let mut brackets = Vec::new();
    for (_, rows, m) in &all {
        brackets.extend(bracket_rows(builds, rows, m));
    }
    print_brackets(&brackets, br);
    println!(
        "\nThe kernel: `kernelN | v1 … vN | v1 := self f1: 1. … vN := self fN: N. ^ last := v1 + … + vN` (the store into `last` — an instance variable, or a class-side `var` slot — makes the summary reject the kernel's own send, so only its N sends are candidates); odd `f`s loop over Integers (L = 50, 500, 5 000), even ones over Floats (L = 5, 53, 535), each about the body's time on the release machine. G.5's rule (i) keeps the flag when the 4-way kernel of 100 µs bodies reaches 2× and the 8-way 3× on 15 workers; 10 µs bodies speculate since slice WS-L1.5's lever 4 (the floor of 5 µs on an attempt's own run) and gain what a 7–13 µs wake leaves them (H.5), 1 000 µs bodies are expected near the ideal; the reference executor is 1.0× by construction (one worker). `paired runs`: the range of the speed-up over the five pairs of runs (round k's flag-off run against its flag-on run)."
    );
    method_note(args, args.runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// collect
// ------------------------------------------------------------------------------------------

fn collect(builds: &[Build], args: &Args, br: &mut Bracketer) {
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
    let rows: Vec<Row> = executors(args, with_workers(args, false, &[1, 15]))
        .into_iter()
        .map(|n| Row {
            label: format!("{reps} × `(1 to: 1000) collect: [ :x \\| bench body: x ]`"),
            workers: n,
            doit: d.clone(),
            sends: reps * 1000,
        })
        .collect();
    let m = measure(builds, &rows, args.runs, 0, br);
    print_table(builds, &rows, &m, Ratio::SpeedUp);
    speculated(&m);
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nThe block's frame issues the send and returns its deferred reference at once, and a frame's return resolves its live slots first (D.5): no overlap, no gain in M8 — measured to say so, and as M9's baseline."
    );
    method_note(args, args.runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// ADR-028 L.1's sections: the flag off, `restricted` and `broad`
// ------------------------------------------------------------------------------------------

/// Checks, once per build, that each of `forms` runs in its mode: `RuntimeDiagnostics
/// levelZeroMode` under the form's option (ADR-028 A.2; slice M9.0), printed before the section's
/// tables.
fn forms_check(builds: &[Build], forms: &[Form]) {
    for b in builds {
        let answered: Vec<String> = forms
            .iter()
            .map(|&form| {
                let code = b
                    .cli
                    .try_run(
                        &run_flags(None, form.flags()),
                        "{ #(#disabled #restricted #broad) indexOf: RuntimeDiagnostics levelZeroMode }",
                    )
                    .ok()
                    .and_then(|v| v.first().copied());
                let got = match code {
                    Some(1.0) => "disabled",
                    Some(2.0) => "restricted",
                    Some(3.0) => "broad",
                    _ => "no mode",
                };
                let shown = if form == Form::Off {
                    "the flag off (`--jit off`)".to_string()
                } else {
                    format!("`{}`", form.flags().join(" "))
                };
                if got == form.mode() {
                    format!("{shown} `#{got}`")
                } else {
                    format!("{shown} **`#{got}`, not `#{}`**", form.mode())
                }
            })
            .collect();
        println!(
            "- {}: `RuntimeDiagnostics levelZeroMode` answers {}",
            b.name,
            answered.join(", ")
        );
    }
    println!();
}

/// Prints `rows` measured under the flag off, `restricted` and `broad` on `builds` as one table:
/// the three times, each form's ratio to the flag off with its range over the paired runs, and
/// `broad` against `restricted`.
fn print_forms_table(builds: &[Build], rows: &[Row], m: &[Vec<Measured>], ratio: Ratio) {
    print_forms_table_in(builds, rows, m, ratio, "ms");
}

/// [`print_forms_table`], the rows' times in `unit` (`idle-broad`'s µs: [`TimedBy::Micros`]).
fn print_forms_table_in(
    builds: &[Build],
    rows: &[Row],
    m: &[Vec<Measured>],
    ratio: Ratio,
    unit: &str,
) {
    let name = match ratio {
        Ratio::OnOverOff => "on / off",
        Ratio::SpeedUp => "speed-up, off / on",
    };
    println!(
        "| row | executor | build | flag off, {unit} | restricted, {unit} | broad, {unit} | restricted: {name} (paired runs) | broad: {name} (paired runs) | broad / restricted, time (paired runs) |"
    );
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let cell = |a: usize, f: usize, ratio: Ratio| {
                let (lo, hi) = x.ratio_range_of(a, f, ratio);
                format!(
                    "{}× ({}–{}×)",
                    f2(ratio.of(x.time(a), x.time(f))),
                    f2(lo),
                    f2(hi)
                )
            };
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                row.label,
                executor(row.workers),
                build.name,
                f1(x.time(0)),
                f1(x.time(1)),
                f1(x.time(2)),
                cell(0, 1, ratio),
                cell(0, 2, ratio),
                cell(1, 2, Ratio::OnOverOff),
            );
        }
    }
}

/// Prints the counts of `restricted`'s and `broad`'s runs of `rows` (medians): ADR-022 N.1's that
/// a chain changes and ADR-028 R.1's of the chain.
fn print_chain_counts(builds: &[Build], rows: &[Row], m: &[Vec<Measured>]) {
    let names = [
        "candidates",
        "attempts",
        "accepted",
        "dropped",
        "suppressed",
        "segments",
        "released",
        "recovered",
        "recoveredByInterference",
        "recoveredByDrop",
        "storesLogged",
        "sharedReads",
        "sharedWrites",
        "writesReleased",
        "resolvedByStepBound",
        "resolvedAtPickEnd",
    ];
    println!(
        "\nThe counts of the timed loop (`RuntimeDiagnostics levelZero`'s deltas, medians of the runs; ADR-022 N.1's and ADR-028 R.1's):\n"
    );
    println!("| row | executor | build | form | {} |", names.join(" | "));
    println!("|---|---|---|---|{}", "---:|".repeat(names.len()));
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            for (f, form) in [(1, "restricted"), (2, "broad")] {
                println!(
                    "| {} | {} | {} | {form} | {} |",
                    row.label,
                    executor(row.workers),
                    build.name,
                    names
                        .iter()
                        .map(|n| f1(x.count_in(f, n)).trim_end_matches(".0").to_string())
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
            }
        }
    }
}

/// Says under a three-form section's tables what speculated: `restricted`'s and `broad`'s attempts
/// and `broad`'s chain, or that no chain opened (slice M9.0's `broad` speculates as `restricted`).
fn chained(m: &[&Measured]) {
    let sum = |f: usize, name: &str| -> f64 {
        m.iter()
            .map(|x| x.count_in(f, name))
            .filter(|v| !v.is_nan())
            .sum()
    };
    println!(
        "\nOver these rows (medians of the runs, summed): `restricted` considered {} sends and issued {} attempts; `broad` considered {} and issued {}, opened {} segments, released {} and recovered {} ({} by interference).",
        sum(1, "candidates"),
        sum(1, "attempts"),
        sum(2, "candidates"),
        sum(2, "attempts"),
        sum(2, "segments"),
        sum(2, "released"),
        sum(2, "recovered"),
        sum(2, "recoveredByInterference"),
    );
    if sum(2, "segments") == 0.0 && sum(2, "released") == 0.0 && sum(2, "recovered") == 0.0 {
        println!(
            "\n**No chain opened** under `broad`: every segment, release and recovery count is 0, so `broad` ran every row as `restricted` — slice M9.0's vocabulary, under which `--level0=broad` speculates as bare `--level0` until slice WS-L2.1 builds the chain (ADR-028 O.3); the `broad` column is then `restricted`'s again, a second sample of it."
        );
    }
}

/// The closing paragraph of a three-form section.
fn forms_note(args: &Args, runs: usize, builds: &[Build], br: &Bracketer) {
    println!(
        "\nMedians of {runs}, the flag off, `restricted` (`--level0`) and `broad` (`--level0=broad`) alternating run by run, their order rotated round by round{}, after a warm-up run of each; every doit defines `Level0Bench` first, outside its timed loop.{}{}",
        if builds.len() > 1 {
            ", the builds in turn"
        } else {
            ""
        },
        if br.enabled {
            format!(
                " Every timed run bracketed by CPU readings, a run read at 5 % or more taking up to {} tries.",
                br.tries
            )
        } else {
            String::new()
        },
        if args.quick {
            " A smoke run (`--quick`): loops a sixteenth as long, not a measurement."
        } else {
            ""
        }
    );
}

/// `names` as `&'static` strings, for a bench class whose variables are generated (the
/// `segment` section's hundred instance variables).
fn leaked(names: Vec<String>) -> &'static [&'static str] {
    let names: Vec<&'static str> = names
        .into_iter()
        .map(|n| &*Box::leak(n.into_boxed_str()))
        .collect();
    Box::leak(names.into_boxed_slice())
}

/// A chain's method (ADR-028 L.1): `prologue`, then `n` sends of the bodies `f1:` … `fn:`, each followed by
/// `gap(i)` — segment *i*'s statements, straight-line code or inlined loops (a non-inlined block
/// ends a chain, L.2) —, their sum and `tail` stored in `last` (which makes the summary reject
/// the method's own send) and answered.
fn chain_method(
    selector: &str,
    n: usize,
    temps: &str,
    prologue: &str,
    gap: impl Fn(usize) -> String,
    tail: &str,
) -> String {
    let names: Vec<String> = (1..=n).map(|i| format!("v{i}")).collect();
    let mut body = prologue.to_string();
    for i in 1..=n {
        body.push_str(&format!("v{i} := self f{i}: {i}. "));
        body.push_str(&gap(i));
    }
    format!(
        "{selector} | {} {temps} | {body}^ last := {}{tail}",
        names.join(" "),
        names.join(" + ")
    )
}

/// The bodies `f1:` … `fn:` of `us` µs as instance-side methods (odd ones over Integers, even
/// ones over Floats, as `kernels`' are).
fn chain_bodies(n: usize, us: u64) -> Vec<Method> {
    let &(_, _, l_int, l_float) = KERNEL_BODIES
        .iter()
        .find(|b| b.1 == us)
        .unwrap_or(&KERNEL_BODIES[2]);
    (1..=n)
        .map(|i| {
            Method::instance(
                &format!("f{i}:"),
                body_method(
                    &format!("f{i}:"),
                    if i % 2 == 1 { l_int } else { l_float },
                    i % 2 == 0,
                ),
            )
        })
        .collect()
}

/// The name of a body of `us` µs in a table (`KERNEL_BODIES`' names).
fn body_name(us: u64) -> &'static str {
    KERNEL_BODIES
        .iter()
        .find(|b| b.1 == us)
        .map_or("100 µs", |b| b.0)
}

/// The per-access slope of a store or access section: for each row key whose counts `low` and
/// `high` (accesses a segment) were both measured, (time at `high` − time at `low`) per
/// additional access, ns, under each form. `rows` are `(key, accesses a segment, segments a
/// repetition, repetitions, the row's index)`.
fn print_slopes(
    what: &str,
    builds: &[Build],
    rows: &[(String, u64, u64, u64, usize)],
    m: &[Vec<Measured>],
) {
    let mut keys: Vec<&String> = Vec::new();
    for (key, ..) in rows {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut printed = false;
    for key in keys {
        let of: Vec<&(String, u64, u64, u64, usize)> =
            rows.iter().filter(|r| &r.0 == key).collect();
        let (Some(lo), Some(hi)) = (
            of.iter().min_by_key(|r| r.1).copied(),
            of.iter().max_by_key(|r| r.1).copied(),
        ) else {
            continue;
        };
        if lo.1 == hi.1 {
            continue;
        }
        if !printed {
            println!(
                "\nThe cost of one more {what} in a segment, from the rows' times at the fewest and the most per segment (ns; (time at the most − time at the fewest) / (the difference × segments × repetitions), medians), and `broad`'s over the flag off's:\n"
            );
            println!(
                "| row | build | per segment | flag off, ns | restricted, ns | broad, ns | broad − flag off, ns |"
            );
            println!("|---|---|---|---:|---:|---:|---:|");
            printed = true;
        }
        for (b, build) in builds.iter().enumerate() {
            let per = |f: usize| {
                let (x, y) = (&m[b][lo.4], &m[b][hi.4]);
                (y.time(f) - x.time(f)) * 1e6 / ((hi.1 - lo.1) * lo.2 * lo.3) as f64
            };
            println!(
                "| {key} | {} | {} to {} | {} | {} | {} | {} |",
                build.name,
                lo.1,
                hi.1,
                f1(per(0)),
                f1(per(1)),
                f1(per(2)),
                f1(per(2) - per(0))
            );
        }
    }
}

/// `segment` (ADR-028 L.1): G.1's `kernels` shape with *s* owned stores after each send — *s*
/// instance-variable stores (`w1 := i. w2 := i. …`, straight-line) or *s* stores into an Array the
/// receiver holds (`slots at: j put: i`, an inlined loop) —, n = 2, 4, 8, bodies of 100 µs, on 15
/// workers; the speed-up of `broad` and of `restricted` over the flag off.
fn segment(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "owned stores between the sends (ADR-028 L.1 `segment`, C.1): the n-way kernel with s instance-variable or Array stores after each send, the flag off, `restricted` and `broad`, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    let execs = executors(args, vec![Some(15)]);
    let bodies = numbers(args, "bodies", &[100]);
    let ways = numbers(args, "ways", &[2, 4, 8]);
    let counts = numbers(args, "stores", &[1, 10, 100]);
    let kinds: Vec<String> = args
        .option("store-kinds")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| vec!["ivar".into(), "array".into()]);
    let max = counts.iter().copied().max().unwrap_or(1).max(1) as usize;
    let mut inst_vars = vec!["last".to_string(), "slots".to_string()];
    inst_vars.extend((1..=max).map(|j| format!("w{j}")));
    let inst_vars = leaked(inst_vars);
    let mut rows: Vec<Row> = Vec::new();
    let mut slopes = Vec::new();
    let mut first = true;
    for &us in &bodies {
        for n in ways.iter().copied().filter(|n| (1..=8).contains(n)) {
            let n = n as usize;
            for kind in &kinds {
                for &stores in &counts {
                    let stores = stores.max(1) as usize;
                    let gap = |i: usize| -> String {
                        if kind == "ivar" {
                            (1..=stores).map(|j| format!("w{j} := {i}. ")).collect()
                        } else if stores == 1 {
                            format!("slots at: 1 put: {i}. ")
                        } else {
                            format!("1 to: {stores} do: [ :j | slots at: j put: {i} ]. ")
                        }
                    };
                    let mut methods = chain_bodies(n, us);
                    methods.push(Method::instance(
                        "kernel",
                        chain_method("kernel", n, "", "", gap, ""),
                    ));
                    methods.push(Method::instance(
                        "setSlots:",
                        "setSlots: anArray slots := anArray",
                    ));
                    let bench = Bench {
                        inst_vars,
                        class_inst_vars: &[],
                        methods,
                    };
                    if first {
                        Summaries::print(&[
                            (
                                "`Level0Bench >> f1:` (an Integer body), on an ordinary receiver"
                                    .into(),
                                bench.summary("f1:", false),
                                Receiver::Ordinary,
                            ),
                            (
                                "`Level0Bench >> kernel` (the sends and the stores; `^ last := …`)"
                                    .into(),
                                bench.summary("kernel", false),
                                Receiver::Ordinary,
                            ),
                        ]);
                        first = false;
                    }
                    let reps = args.scaled((1_000_000 / (n as u64 * us)).max(1));
                    let d = doit_with(
                        &bench,
                        "recv expected var s",
                        &format!(
                            "recv := bench new. recv setSlots: (Array new: {max}). expected := recv kernel. s := 0."
                        ),
                        &format!("1 to: {reps} do: [ :r | s := s + recv kernel ]."),
                        "",
                        &format!("s = (expected * {reps})"),
                        true,
                    );
                    let key = format!("{}, n = {n}, {kind}", body_name(us));
                    for &w in &execs {
                        slopes.push((key.clone(), stores as u64, n as u64, reps, rows.len()));
                        rows.push(Row {
                            label: format!(
                                "{}, n = {n}, {stores} {} a segment",
                                body_name(us),
                                if kind == "ivar" {
                                    "instance-variable stores"
                                } else {
                                    "Array stores"
                                }
                            ),
                            workers: w,
                            doit: d.clone(),
                            sends: n as u64 * reps,
                        });
                    }
                }
            }
        }
    }
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    print_forms_table(builds, &rows, &m, Ratio::SpeedUp);
    print_chain_counts(builds, &rows, &m);
    print_slopes("owned store", builds, &slopes, &m);
    chained(&m.iter().flatten().collect::<Vec<_>>());
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nThe kernel: `kernel | v1 … vN | v1 := self f1: 1. <segment 1's stores> v2 := self f2: 2. <segment 2's stores> … ^ last := v1 + … + vN` on an ordinary receiver the doit made (so every store is an owned store, C.1): `w1 := i. … ws := i.` into s instance variables, or `slots at: j put: i` for j = 1 … s into an Array the receiver holds (an inlined `to:do:`). Under `restricted` a segment's first store is a barrier (ADR-022 E row 10), which resolves the send before it: about 1.0× expected. Under `broad` the stores are logged (`storesLogged`) and the segments released in issue order (D.3): the win where `restricted` stopped (L.2), expected near `kernels`' for few stores."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

/// `shared` (ADR-028 L.1): the same with *s* reads or *s* writes of the process's own shared
/// cells after each send (a `SharedStorage` the doit made; each segment its own cells, so that no
/// read meets an earlier segment's buffered write, C.2), n = 2, 4, 8, bodies of 100 µs, on 15
/// workers; the speed-up, and the cost per recorded read and per buffered write.
fn shared(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "shared reads and writes between the sends (ADR-028 L.1 `shared`, C.2): the n-way kernel with s reads or s writes of the process's own shared cells after each send, the flag off, `restricted` and `broad`, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    let execs = executors(args, vec![Some(15)]);
    let bodies = numbers(args, "bodies", &[100]);
    let ways = numbers(args, "ways", &[2, 4, 8]);
    let counts = numbers(args, "accesses", &[1, 10, 100]);
    let kinds: Vec<String> = args
        .option("access-kinds")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| vec!["reads".into(), "writes".into()]);
    let max = counts.iter().copied().max().unwrap_or(1).max(1);
    let mut rows: Vec<Row> = Vec::new();
    let mut slopes = Vec::new();
    let mut first = true;
    for &us in &bodies {
        for n in ways.iter().copied().filter(|n| (1..=8).contains(n)) {
            let n = n as usize;
            for kind in &kinds {
                for &k in &counts {
                    let k = k.max(1) as usize;
                    let gap = |i: usize| -> String {
                        let base = (i - 1) * k;
                        match (kind.as_str(), k) {
                            ("reads", 1) => format!("acc := acc + (cells at: {}). ", base + 1),
                            ("reads", _) => format!(
                                "1 to: {k} do: [ :j | acc := acc + (cells at: {base} + j) ]. "
                            ),
                            (_, 1) => format!("cells at: {} put: {i}. ", base + 1),
                            _ => format!("1 to: {k} do: [ :j | cells at: {base} + j put: {i} ]. "),
                        }
                    };
                    let mut methods = chain_bodies(n, us);
                    methods.push(Method::instance(
                        "kernel",
                        chain_method("kernel", n, "var acc", "acc := 0. ", gap, " + acc"),
                    ));
                    methods.push(Method::instance(
                        "setCells:",
                        "setCells: aReference cells := aReference",
                    ));
                    let bench = Bench {
                        inst_vars: &["last", "cells"],
                        class_inst_vars: &[],
                        methods,
                    };
                    if first {
                        Summaries::print(&[(
                            "`Level0Bench >> kernel` (the sends and the accesses; `^ last := …`)"
                                .into(),
                            bench.summary("kernel", false),
                            Receiver::Ordinary,
                        )]);
                        first = false;
                    }
                    let reps = args.scaled((1_000_000 / (n as u64 * us)).max(1));
                    let d = doit_with(
                        &bench,
                        "recv cells expected var s",
                        &format!(
                            "cells := SharedStorage size: {} initial: 0. recv := bench new. recv setCells: cells. expected := recv kernel. s := 0.",
                            max as usize * 8
                        ),
                        &format!("1 to: {reps} do: [ :r | s := s + recv kernel ]."),
                        "",
                        &format!("s = (expected * {reps})"),
                        true,
                    );
                    let key = format!("{}, n = {n}, {kind}", body_name(us));
                    for &w in &execs {
                        slopes.push((key.clone(), k as u64, n as u64, reps, rows.len()));
                        rows.push(Row {
                            label: format!(
                                "{}, n = {n}, {k} shared {} a segment",
                                body_name(us),
                                if kind == "reads" { "reads" } else { "writes" }
                            ),
                            workers: w,
                            doit: d.clone(),
                            sends: n as u64 * reps,
                        });
                    }
                }
            }
        }
    }
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    print_forms_table(builds, &rows, &m, Ratio::SpeedUp);
    print_chain_counts(builds, &rows, &m);
    print_slopes("shared access", builds, &slopes, &m);
    chained(&m.iter().flatten().collect::<Vec<_>>());
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nThe kernel: `kernel | v1 … vN var acc | acc := 0. v1 := self f1: 1. <segment 1's accesses> … ^ last := v1 + … + vN + acc` on an ordinary receiver holding a `SharedStorage` reference the doit made (`cells`: the process's own cells, no other process holds them): `acc := acc + (cells at: b + j)` (reads) or `cells at: b + j put: i` (writes) for j = 1 … s, segment i's cells its own (b = (i − 1) s). Under `restricted` a segment's first shared write resolves the send before it (ADR-022 E), while a shared read does not — the callee writes nothing, so the continuation's reads need no placement —: the reads rows gain under `restricted` already (slice WS-P6.1's smoke) and the writes rows read about 1.0×. Under `broad` a read goes through `Tx::read` (`sharedReads`), a write into the redo buffer (`sharedWrites`), released with its segment (`writesReleased`; C.2, D.3): the slope table's `broad − flag off` is the cost of one recorded read or one buffered and released write, over the flag off's plain access."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

/// `release` (ADR-028 L.1, D.3): a chain of 1 to 8 segments of 0, 1, 10 and 100 buffered writes
/// each (each segment its own cells), observed at once — `^ last := v1 + …` right after the last
/// segment —, bodies of 10 µs, under the reference executor (each callee helped by the
/// continuation, so the time is the bookkeeping's) and on 15 workers; µs per release and per
/// written orec.
fn release(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the release (ADR-028 L.1 `release`, D.3): a chain of k segments of w buffered writes each, observed at once, the flag off, `restricted` and `broad`, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    let execs = executors(args, vec![None, Some(15)]);
    let us = numbers(args, "bodies", &[10])[0];
    let segments = numbers(args, "segments", &[1, 2, 4, 8]);
    let writes = numbers(args, "writes", &[0, 1, 10, 100]);
    let max = writes.iter().copied().max().unwrap_or(0).max(1) as usize;
    let mut rows: Vec<Row> = Vec::new();
    // (k, w, reps, row index)
    let mut shape: Vec<(u64, u64, u64, usize)> = Vec::new();
    let mut first = true;
    for k in segments.iter().copied().filter(|k| (1..=8).contains(k)) {
        for &w in &writes {
            let n = k as usize;
            let w_ = w as usize;
            let gap = |i: usize| -> String {
                let base = (i - 1) * w_;
                match w_ {
                    0 => String::new(),
                    1 => format!("cells at: {} put: {i}. ", base + 1),
                    _ => format!("1 to: {w_} do: [ :j | cells at: {base} + j put: {i} ]. "),
                }
            };
            let mut methods = chain_bodies(n, us);
            methods.push(Method::instance(
                "chain",
                chain_method("chain", n, "", "", gap, ""),
            ));
            methods.push(Method::instance(
                "setCells:",
                "setCells: aReference cells := aReference",
            ));
            let bench = Bench {
                inst_vars: &["last", "cells"],
                class_inst_vars: &[],
                methods,
            };
            if first {
                Summaries::print(&[(
                    "`Level0Bench >> chain` (k sends, each followed by w writes; `^ last := …`)"
                        .into(),
                    bench.summary("chain", false),
                    Receiver::Ordinary,
                )]);
                first = false;
            }
            let reps = args.scaled((1_000_000 / (k * us + w * k / 4).max(1)).max(1));
            let d = doit_with(
                &bench,
                "recv cells expected var s",
                &format!(
                    "cells := SharedStorage size: {} initial: 0. recv := bench new. recv setCells: cells. expected := recv chain. s := 0.",
                    max * 8
                ),
                &format!("1 to: {reps} do: [ :r | s := s + recv chain ]."),
                "",
                &format!("s = (expected * {reps})"),
                true,
            );
            for &e in &execs {
                shape.push((k, w, reps, rows.len()));
                rows.push(Row {
                    label: format!("{k} segments of {w} writes, {} bodies", body_name(us)),
                    workers: e,
                    doit: d.clone(),
                    sends: k * reps,
                });
            }
        }
    }
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    print_forms_table(builds, &rows, &m, Ratio::OnOverOff);
    print_chain_counts(builds, &rows, &m);
    println!(
        "\nThe release's costs (`broad`'s medians): µs per released segment, (broad − restricted) / `released` — the same attempts issued, the chain's logging and release beyond `restricted`'s resolution at the first write —, and µs per written orec, (broad's time at w writes − at 0) − (the flag off's at w − at 0), over `writesReleased`'s difference:\n"
    );
    println!(
        "| row | executor | build | released | writes released | µs per released segment | µs per written orec |"
    );
    println!("|---|---|---|---:|---:|---:|---:|");
    for &(k, w, _, r) in &shape {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let released = x.count_in(2, "released");
            let written = x.count_in(2, "writesReleased");
            let per_release = if released > 0.0 {
                f2((x.time(2) - x.time(1)) * 1e3 / released)
            } else {
                "-".into()
            };
            let zero = shape
                .iter()
                .find(|z| z.0 == k && z.1 == 0 && rows[z.3].workers == rows[r].workers);
            let per_orec = match zero {
                Some(z) if w > 0 => {
                    let y = &m[b][z.3];
                    let dw = written - y.count_in(2, "writesReleased");
                    if dw > 0.0 {
                        f3(((x.time(2) - y.time(2)) - (x.time(0) - y.time(0))) * 1e3 / dw)
                    } else {
                        "-".into()
                    }
                }
                _ => "-".into(),
            };
            println!(
                "| {} | {} | {} | {} | {} | {per_release} | {per_orec} |",
                rows[r].label,
                executor(rows[r].workers),
                build.name,
                f1(released),
                f1(written)
            );
        }
    }
    chained(&m.iter().flatten().collect::<Vec<_>>());
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nThe chain: `chain | v1 … vK | v1 := self f1: 1. <w writes> v2 := self f2: 2. <w writes> … ^ last := v1 + … + vK`, segment i's writes `cells at: b + j put: i` into its own cells of the process's `SharedStorage` (b = (i − 1) w), the observation right after the last segment. Under the reference executor the continuation runs each callee itself when it observes (no other worker), so `broad`'s time over the flag off is the bookkeeping's: the attempts, the logs and the releases. The whole-chain validation's share of a release (D.2's step 1 against D.3's per-segment step) is not separable from outside: it needs the chain's checkpoints (R.2's `#level0Validated` and `#level0Published`) or a profile, as G.1's `attempt` says of an attempt's parts."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

/// The writer process of `recover` and `thrash-broad`: a `Task` writing cells 1 … `cells` of the
/// doit's `cells` with increasing integers, `spin` iterations of pure work between two rounds of
/// writes, until `stop`'s cell holds 1; answers its rounds.
fn writer_task(cells: usize, spin: u64) -> String {
    let writes = if cells == 1 {
        "cells at: 1 put: k.".to_string()
    } else {
        format!("1 to: {cells} do: [ :j | cells at: j put: k ].")
    };
    let spin = if spin == 0 {
        String::new()
    } else {
        format!(" q := 0. 1 to: {spin} do: [ :j | q := q + j ].")
    };
    format!(
        "writer := Task execute: [ | var k var q | k := 0. [ (stop at: 1) = 0 ] whileTrue: [ {writes} k := k + 1.{spin} ]. k ]."
    )
}

/// `recover` (ADR-028 L.1, D.4): a segment recovered by another process's write — the chain's
/// read of a shared cell, then 10 µs or 500 µs of segment work, while the callee (1 000 µs) runs —
/// against the same without the writer, on 15 workers; µs per recovery and the time against the
/// flag off, the replayed work included.
fn recover(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "recovery (ADR-028 L.1 `recover`, D.4): a segment's read of a shared cell invalidated by another process's write after 10 µs and 500 µs of segment work, the flag off, `restricted` and `broad`, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    let execs = executors(args, vec![Some(15)]);
    let works = numbers(args, "work", &[10, 500]);
    let mut rows: Vec<Row> = Vec::new();
    // (work µs, with the writer, row index)
    let mut shape: Vec<(u64, bool, usize)> = Vec::new();
    let mut first = true;
    for &work in &works {
        // G.5's body: about 0.2 µs an iteration.
        let l = (work * 5).max(1);
        let method = format!(
            "recover | v r var p | v := self slow: 1. cells at: 2 put: 1. r := cells at: 1. p := 0. 1 to: {l} do: [ :j | p := p + (j * 2) ]. ^ last := v + (r - r) + p"
        );
        let bench = Bench {
            inst_vars: &["last", "cells"],
            class_inst_vars: &[],
            methods: vec![
                Method::instance("slow:", body_method("slow:", 5_000, false)),
                Method::instance("recover", method),
                Method::instance("setCells:", "setCells: aReference cells := aReference"),
            ],
        };
        if first {
            Summaries::print(&[
                (
                    "`Level0Bench >> slow:` (1 000 µs), on an ordinary receiver".into(),
                    bench.summary("slow:", false),
                    Receiver::Ordinary,
                ),
                (
                    "`Level0Bench >> recover` (the send, the read, the work; `^ last := …`)".into(),
                    bench.summary("recover", false),
                    Receiver::Ordinary,
                ),
            ]);
            first = false;
        }
        let reps = args.scaled(1_000);
        for writer in [false, true] {
            let setup = format!(
                "cells := SharedStorage size: 2 initial: 0. stop := SharedStorage size: 1 initial: 0. recv := bench new. recv setCells: cells. expected := recv recover. s := 0. {}",
                if writer {
                    writer_task(1, 250)
                } else {
                    "writer := nil.".into()
                }
            );
            let (after, check) = if writer {
                (
                    "stop at: 1 put: 1. writes := writer value.",
                    format!("(s = (expected * {reps})) and: [ writes > 0 ]"),
                )
            } else {
                ("writes := 0.", format!("s = (expected * {reps})"))
            };
            let d = doit_with(
                &bench,
                "recv cells stop writer writes expected var s",
                &setup,
                &format!("1 to: {reps} do: [ :r | s := s + recv recover ]."),
                after,
                &check,
                true,
            );
            for &e in &execs {
                shape.push((work, writer, rows.len()));
                rows.push(Row {
                    label: format!(
                        "{work} µs of segment work after the read, {}",
                        if writer {
                            "a writer process writing the cell every ~50 µs"
                        } else {
                            "no writer"
                        }
                    ),
                    workers: e,
                    doit: d.clone(),
                    sends: reps,
                });
            }
        }
    }
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    print_forms_table(builds, &rows, &m, Ratio::OnOverOff);
    print_chain_counts(builds, &rows, &m);
    println!(
        "\nThe recovery's cost (`broad`'s medians): µs per recovery, (the time with the writer − without it) / `recovered`, beside `broad`'s time with the writer over the flag off's with it (the replayed work included):\n"
    );
    println!(
        "| work | executor | build | recovered (by interference) | µs per recovery | broad / flag off, with the writer |"
    );
    println!("|---|---|---|---:|---:|---:|");
    for &(work, writer, r) in &shape {
        if !writer {
            continue;
        }
        let Some(&(_, _, r0)) = shape
            .iter()
            .find(|z| z.0 == work && !z.1 && rows[z.2].workers == rows[r].workers)
        else {
            continue;
        };
        for (b, build) in builds.iter().enumerate() {
            let (x, y) = (&m[b][r], &m[b][r0]);
            let recovered = x.count_in(2, "recovered");
            println!(
                "| {work} µs | {} | {} | {} ({}) | {} | {}× |",
                executor(rows[r].workers),
                build.name,
                f1(recovered),
                f1(x.count_in(2, "recoveredByInterference")),
                if recovered > 0.0 {
                    f2((x.time(2) - y.time(2)) * 1e3 / recovered)
                } else {
                    "-".into()
                },
                f2(x.time(2) / x.time(0)),
            );
        }
    }
    chained(&m.iter().flatten().collect::<Vec<_>>());
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nThe chain: `recover | v r var p | v := self slow: 1. cells at: 2 put: 1. r := cells at: 1. p := 0. 1 to: L do: [ :j | p := p + (j * 2) ]. ^ last := v + (r - r) + p` — one segment: a write of a cell of its own (cell 2, which no other process writes), then its read of cell 1 and L iterations of pure work (10 µs or 500 µs) while `slow:` (1 000 µs) runs —, and, in the writer's rows, an independent `Task` writing cell 1 every ~50 µs until the doit stops it after the timed loop, in every form alike. The write comes first so that the read lies after the chain's first buffered write, where its release validates it (D.3 step 2; D.7's shape): a read before that write is placed where it was made and never invalidated. Under `broad` the writer's write invalidates the read, so the release fails and the segment is recovered (`recoveredByInterference`): its work replayed from slot 1's rewind point (D.4). The predictor learns from a recovery (J), so the rows' counts say how many of the sends were attempted at all. Under `restricted` the segment's write resolves the send first (ADR-022 E); its shared read alone would not (slice WS-P6.1's smoke)."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

/// `thrash-broad` (ADR-028 L.1, J): a writer process writing, continuously, every cell a chain of
/// four segments reads, against the chain (bodies of 100 µs), under the reference executor and on
/// 15 workers; `broad`'s time over the flag off's, and the site's suppression.
fn thrash_broad(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "fallback progress under `broad` (ADR-028 L.1 `thrash-broad`, J): a chain of four segments each reading a shared cell another process writes continuously, the flag off, `restricted` and `broad`, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    let execs = executors(args, vec![None, Some(15)]);
    let us = numbers(args, "bodies", &[100])[0];
    // Segment i writes cell 4 + i, its own, before it reads cell i, the writer's (D.7's shape): a read
    // before the chain's first buffered write is placed where it was made and never invalidated.
    let gap = |i: usize| format!("cells at: {} put: {i}. r{i} := cells at: {i}. ", 4 + i);
    let method = chain_method(
        "thrash",
        4,
        "r1 r2 r3 r4",
        "",
        gap,
        " + (r1 - r1) + (r2 - r2) + (r3 - r3) + (r4 - r4)",
    );
    let mut methods = chain_bodies(4, us);
    methods.push(Method::instance("thrash", method));
    methods.push(Method::instance(
        "setCells:",
        "setCells: aReference cells := aReference",
    ));
    let bench = Bench {
        inst_vars: &["last", "cells"],
        class_inst_vars: &[],
        methods,
    };
    Summaries::print(&[(
        "`Level0Bench >> thrash` (four sends, each followed by a shared read; `^ last := …`)"
            .into(),
        bench.summary("thrash", false),
        Receiver::Ordinary,
    )]);
    let reps = args.scaled((1_000_000 / (4 * us)).max(1));
    let d = doit_with(
        &bench,
        "recv cells stop writer writes expected var s",
        &format!(
            "cells := SharedStorage size: 8 initial: 0. stop := SharedStorage size: 1 initial: 0. recv := bench new. recv setCells: cells. expected := recv thrash. s := 0. {}",
            writer_task(4, 0)
        ),
        &format!("1 to: {reps} do: [ :r | s := s + recv thrash ]."),
        "stop at: 1 put: 1. writes := writer value.",
        &format!("(s = (expected * {reps})) and: [ writes > 0 ]"),
        true,
    );
    let rows: Vec<Row> = execs
        .iter()
        .map(|&e| Row {
            label: format!(
                "{reps} chains of four {} segments, each reading a cell a writer process writes continuously",
                body_name(us)
            ),
            workers: e,
            doit: d.clone(),
            sends: 4 * reps,
        })
        .collect();
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    print_forms_table(builds, &rows, &m, Ratio::OnOverOff);
    print_chain_counts(builds, &rows, &m);
    println!(
        "\n| executor | build | **broad / flag off** (paired runs) | recovered by interference | suppressed | attempts | sends never considered: sends − candidates |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let (lo, hi) = x.ratio_range_of(0, 2, Ratio::OnOverOff);
            println!(
                "| {} | {} | **{}×** ({}–{}×) | {} | {} | {} | {} |",
                executor(row.workers),
                build.name,
                f2(x.time(2) / x.time(0)),
                f2(lo),
                f2(hi),
                f1(x.count_in(2, "recoveredByInterference")),
                f1(x.count_in(2, "suppressed")),
                f1(x.count_in(2, "attempts")),
                f1(row.sends as f64 - x.count_in(2, "candidates")),
            );
        }
    }
    chained(&m.iter().flatten().collect::<Vec<_>>());
    print_brackets(&bracket_rows(builds, &rows, &m), br);
    println!(
        "\nL.5's rule (ii) keeps `broad` when `thrash-broad` runs within 1.5× of the flag-off time with the site's suppression visible: the predictor learns from each recovery by interference (J) — `recoveredByInterference` counts the lessons, `suppressed` the suppressions that follow them — and the sends never considered are the site's suppressed ones. The chain: `thrash | v1 … v4 r1 … r4 | v1 := self f1: 1. cells at: 5 put: 1. r1 := cells at: 1. v2 := self f2: 2. cells at: 6 put: 2. r2 := cells at: 2. … ^ last := v1 + … + v4 + (r1 − r1) + …`: each segment writes a cell of its own (5 to 8) before it reads the writer's, so that its read lies after the chain's first buffered write and its release validates it (D.3 step 2; D.7's shape); the writer, an independent `Task`, writes cells 1 to 4 in a loop without pause until the doit stops it, in every form alike. Under `restricted` each segment's write resolves the send before it (ADR-022 E); its reads alone would not (slice WS-P6.1's smoke)."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

/// `idle-broad` (ADR-028 L.1, C.6, L.5 rule ii): G.1's kernels — no store between the sends — and
/// C.1's dispatch-bound `Plain` loop with no candidate taken, under `broad` against `restricted`
/// (and the flag off); the `Level0Chain` mode's cost where it gains nothing, in per cent.
fn idle_broad(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "`broad` where it gains nothing (ADR-028 L.1 `idle-broad`, C.6, L.5 rule ii): G.1's kernels and C.1's `Plain` loop with no candidate taken, `broad` against `restricted` and the flag off, through `manytalk run`",
    );
    forms_check(builds, &TRIPLE);
    // `--clock-twins yes` (ADR-029 G.2, the integrator's condition on slice WS-P7.2): each row's
    // twin timed by the millisecond clock, run beside it.
    let twins = args.option("clock-twins").is_some();
    // The kernels: G.1's, at 100 µs by default (L.5's rule), on 15 workers.
    let execs = executors(args, vec![Some(15)]);
    let bodies = numbers(args, "bodies", &[100]);
    let ways = numbers(args, "ways", &[2, 4, 8]);
    let shapes: Vec<String> = args
        .option("shapes")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| vec!["class".into(), "instance".into()]);
    let mut rows: Vec<Row> = Vec::new();
    for &(body, us, l_int, l_float) in KERNEL_BODIES.iter().filter(|b| bodies.contains(&b.1)) {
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
        for n in ways.iter().copied().filter(|n| [2, 4, 8].contains(n)) {
            let reps = args.scaled((1_000_000 / (n * us)).max(1));
            for (shape, receiver) in [("class", "bench"), ("instance", "bench new")] {
                if !shapes.iter().any(|s| s == shape) {
                    continue;
                }
                let d = |timed| {
                    doit_timed(
                        timed,
                        &bench,
                        "recv expected var s",
                        &format!("recv := {receiver}. expected := recv kernel{n}. s := 0."),
                        &format!("1 to: {reps} do: [ :r | s := s + recv kernel{n} ]."),
                        "",
                        &format!("s = (expected * {reps})"),
                        true,
                    )
                };
                for &w in &execs {
                    let label = format!("the kernel, {body}, n = {n}, {shape}");
                    if twins {
                        rows.push(Row {
                            label: format!("{label} {MS_TWIN}"),
                            workers: w,
                            doit: d(TimedBy::MillisInMicros),
                            sends: n * reps,
                        });
                        rows.push(Row {
                            label: format!("{label} {VERNIER_MS}"),
                            workers: w,
                            doit: d(TimedBy::VernierMillis),
                            sends: n * reps,
                        });
                    }
                    rows.push(Row {
                        label,
                        workers: w,
                        doit: d(TimedBy::Micros),
                        sends: n * reps,
                    });
                }
            }
        }
    }
    // `--ways 0` leaves the kernels out, `--idle-rows none` the `Plain` loop (a hold's parts).
    let m = measure_forms(builds, &rows, &TRIPLE, args.runs, 0, br);
    if !rows.is_empty() {
        print_forms_table_in(builds, &rows, &m, Ratio::SpeedUp, "µs");
        print_chain_counts(builds, &rows, &m);
    }
    // The Plain loop, as `idle`'s rows, over the environment sizes.
    let bench = Bench {
        inst_vars: &["last"],
        class_inst_vars: &[],
        methods: vec![
            Method::instance("rejected:", "rejected: n last := n. ^ n"),
            Method::instance("pure:", "pure: n ^ n"),
        ],
    };
    let setup = "a := Array new: 100. oc := OrderedCollection new. m := 0. probe := bench new.";
    let temps = "a oc var m probe";
    let n = args.scaled(1_000_000);
    let wanted: Vec<String> = args
        .option("idle-rows")
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_else(|| vec!["plain".to_string()]);
    let plain: Vec<Row> = [
        ("plain", "C.1's `Plain` loop, `tx_costs`' verbatim", "i"),
        (
            "rejected",
            "the same loop over a method the summary rejects: `put: (probe rejected: i)`",
            "(probe rejected: i)",
        ),
        (
            "pure",
            "the same loop over a `MAY_SPECULATE` method under the cost hint: `put: (probe pure: i)`",
            "(probe pure: i)",
        ),
    ]
    .into_iter()
    .filter(|(key, _, _)| wanted.iter().any(|w| w == key))
    .flat_map(|(_, label, put)| {
        let row = |label: String, timed| Row {
            label,
            workers: None,
            doit: doit_timed(
                timed,
                &bench,
                temps,
                setup,
                &plain_loop(n, put),
                "",
                "oc size = 10",
                true,
            ),
            sends: if put == "i" { 0 } else { n },
        };
        let mut both = Vec::new();
        if twins {
            both.push(row(format!("{label} {MS_TWIN}"), TimedBy::MillisInMicros));
            both.push(row(format!("{label} {VERNIER_MS}"), TimedBy::VernierMillis));
        }
        both.push(row(label.to_string(), TimedBy::Micros));
        both
    })
    .collect();
    let pads: Vec<usize> = args
        .option("pads")
        .map(|list| list.split(',').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_else(|| vec![0, 1280, 2560]);
    let runs = args
        .option("idle-runs")
        .and_then(|r| r.parse().ok())
        .unwrap_or(args.runs)
        .max(1);
    let per_pad: Vec<Vec<Vec<Measured>>> = pads
        .iter()
        .map(|&pad| measure_forms(builds, &plain, &TRIPLE, runs, pad, br))
        .collect();
    if !plain.is_empty() {
        println!(
            "\nC.1's `Plain` loop under the reference executor, over the environment sizes (`MT_PAD`, E.2's trap):\n"
        );
        println!(
            "| row | build | environment, bytes | flag off, µs | restricted, µs | broad, µs | restricted − off, % | broad − off, % | **broad − restricted, %** (paired runs) | candidates under broad |"
        );
        println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    }
    for (r, row) in plain.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            for (p, &pad) in pads.iter().enumerate() {
                let x = &per_pad[p][b][r];
                let (lo, hi) = x.ratio_range_of(1, 2, Ratio::OnOverOff);
                println!(
                    "| {} | {} | {pad} | {} | {} | {} | {} % | {} % | **{} %** ({} to {} %) | {} |",
                    row.label,
                    build.name,
                    f1(x.time(0)),
                    f1(x.time(1)),
                    f1(x.time(2)),
                    f2((x.time(1) / x.time(0) - 1.0) * 100.0),
                    f2((x.time(2) / x.time(0) - 1.0) * 100.0),
                    f2((x.time(2) / x.time(1) - 1.0) * 100.0),
                    f2((lo - 1.0) * 100.0),
                    f2((hi - 1.0) * 100.0),
                    x.count_in(2, "candidates"),
                );
            }
        }
    }
    // The summary: L.5's rule (ii) reads `broad` against `restricted`, in per cent of the time.
    println!(
        "\n**The idle cost of `broad`** (L.5's rule ii: within 2 % of `restricted`): broad − restricted in per cent of `restricted`'s time — each kernel row, and the `Plain` loop's median of the sizes (range):\n"
    );
    println!("| row | executor | build | broad − restricted, % (paired runs) |");
    println!("|---|---|---|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            let (lo, hi) = x.ratio_range_of(1, 2, Ratio::OnOverOff);
            println!(
                "| {} | {} | {} | **{} %** ({} to {} %) |",
                row.label,
                executor(row.workers),
                build.name,
                f2((x.time(2) / x.time(1) - 1.0) * 100.0),
                f2((lo - 1.0) * 100.0),
                f2((hi - 1.0) * 100.0),
            );
        }
    }
    for (r, row) in plain.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let cost: Vec<f64> = (0..pads.len())
                .map(|p| {
                    let x = &per_pad[p][b][r];
                    (x.time(2) / x.time(1) - 1.0) * 100.0
                })
                .collect();
            let (lo, hi) = range(&cost);
            println!(
                "| {} (median of {} sizes) | reference | {} | **{} %** ({} to {} %) |",
                row.label,
                pads.len(),
                build.name,
                f2(median(&mut cost.clone())),
                f2(lo),
                f2(hi),
            );
        }
    }
    chained(
        &m.iter()
            .flatten()
            .chain(per_pad.iter().flatten().flatten())
            .collect::<Vec<_>>(),
    );
    let mut brackets = bracket_rows(builds, &rows, &m);
    for (p, &pad) in pads.iter().enumerate() {
        for mut b in bracket_rows(builds, &plain, &per_pad[p]) {
            b.label = format!("{} ({pad} bytes)", b.label);
            brackets.push(b);
        }
    }
    print_brackets_in(&brackets, br, "µs");
    println!(
        "\nThe `Level0Chain` mode (B.5) runs only while a chain is open, and no chain opens on these rows: the kernels have no store between their sends, and the `Plain` loop takes no candidate. So `broad`'s cost over `restricted` here is its dispatch's — `run_level0`'s test of the form and of the process's open chain — and is to be within the rows' spread (C.6; L.5's rule ii: within 2 %). The kernels as `kernels`' (G.1), the `Plain` loop as `idle`'s `plain` row (`--idle-rows plain,rejected,pure`), every doit reading the chain's counts too. Every time of this section is in µs (ADR-029 K row 12, slice WS-P7.2): the image has one clock, of whole milliseconds, so the doit starts at a tick of it, having counted its reads over one whole tick, and after the body counts the reads to the next tick (about 190 reads a millisecond here, a resolution of about 5 µs)."
    );
    forms_note(args, args.runs, builds, br);
    s.end();
}

// ------------------------------------------------------------------------------------------
// corpus: the corpus's own work under the flag
// ------------------------------------------------------------------------------------------

/// Runs `manytalk` with `arguments` under `form` (its option after them); answers the wall time
/// in ms, the exit status and the lines of its output that carry its summary (`test`'s counts,
/// `verify`'s fixpoint line) with the tests that failed, by name.
fn command(manytalk: &Path, arguments: &[String], form: Form) -> (f64, i32, String) {
    let mut c = Command::new(manytalk);
    c.args(arguments);
    c.args(form.flags());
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

/// The passing tests of a results file of `manytalk test --coverage` (docs/maintain/conformance.md's
/// version 1, one entry a line) with their `duration_ms`, by name.
fn passed_durations(file: &Path) -> Vec<(String, f64)> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("{\"test\": \"") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once("\", \"status\": \"") else {
            continue;
        };
        if !rest.starts_with("passed\"") {
            continue;
        }
        let ms = rest.rsplit_once("\"duration_ms\": ").and_then(|(_, tail)| {
            tail.split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<f64>().ok())
        });
        if let Some(ms) = ms {
            out.push((name.to_string(), ms));
        }
    }
    out
}

/// One pass of the soak's selection composed under `form` (as `gc_costs`' `soak` composes it):
/// one `manytalk run --workers 15` per test class under the form, every selected test once as a
/// `Task`, the counts read around the class's tests — N.1's fourteen and, where the image's
/// record has them, ADR-028 R.1's fourteen of the chain —; answers the classes, the tests and the
/// counts' sums.
fn composed_counts(
    cli: &Cli,
    filters: &[String],
    classes: usize,
    form: Form,
) -> (usize, f64, Vec<f64>) {
    let fl = run_flags(Some(15), form.flags());
    let mut sums = vec![0.0; COUNTS.len() + CHAIN_COUNTS.len()];
    let mut tests = 0.0;
    let mut ran = 0;
    for index in 1..=classes {
        let doit = format!(
            "| filters selection pair cls z0 z1 var runs | {} \
             pair := selection at: {index}. cls := pair at: 1. runs := 0. \
             z0 := RuntimeDiagnostics levelZero. \
             (pair at: 2) do: [ :s | (Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome. runs := runs + 1 ]. \
             z1 := RuntimeDiagnostics levelZero. \
             {{ runs }} , ((2 to: (z1 size min: 30)) collect: [ :i | (z1 at: i) - (z0 at: i) ])",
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

/// `Conformance-LevelZero`'s seeded workloads (ADR-022 F.3; slice WS-D8.2's families when the
/// image has `Level0WorkloadRun`, WS-D8.1's two kernels otherwise): `(Level0Workload seed: s)
/// digest` for `seeds` seeds in one doit, timed with the counts, under the reference executor and
/// on 15 workers, under each of `forms`.
fn workloads(builds: &[Build], args: &Args, runs: usize, forms: &[Form], br: &mut Bracketer) {
    let seeds: u64 = args
        .option("workload-seeds")
        .and_then(|n| n.parse().ok())
        .unwrap_or(if args.quick { 10 } else { 100 });
    let families = builds.first().is_some_and(|b| {
        b.cli
            .try_run(
                &[],
                "(Smalltalk includesKey: #Level0WorkloadRun) ifTrue: [ 1 ] ifFalse: [ 0 ]",
            )
            .is_ok_and(|v| v.first() == Some(&1.0))
    });
    let bench = Bench {
        inst_vars: &[],
        class_inst_vars: &[],
        methods: Vec::new(),
    };
    let chain = forms.len() > 2;
    let d = doit_with(
        &bench,
        "var n",
        "n := 0.",
        &format!("1 to: {seeds} do: [ :s | n := n + (Level0Workload seed: s) digest size ]."),
        "",
        "n > 0",
        chain,
    );
    let rows: Vec<Row> = [None, Some(15)]
        .into_iter()
        .map(|w| Row {
            label: format!(
                "`(Level0Workload seed: s) digest`, s = 1 … {seeds} ({})",
                if families {
                    "WS-D8.2's eight families"
                } else {
                    "WS-D8.1's two kernels"
                }
            ),
            workers: w,
            doit: d.clone(),
            sends: 0,
        })
        .collect();
    let m = measure_forms(builds, &rows, forms, runs, 0, br);
    println!(
        "\nThe seeded workloads (ADR-022 F.3), every seed's digest in one doit, the flag on against the flag off (the digests' equality is `Level0WorkloadTest`'s and `tools/level0_diff.py`'s; here the time and the counts):\n"
    );
    if chain {
        print_forms_table(builds, &rows, &m, Ratio::OnOverOff);
        print_chain_counts(builds, &rows, &m);
    } else {
        print_table(builds, &rows, &m, Ratio::OnOverOff);
    }
    println!(
        "\n| executor | build | droppedByException | droppedByEpoch | droppedByCancellation | droppedByPressure | live attempts after |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|");
    for (r, row) in rows.iter().enumerate() {
        for (b, build) in builds.iter().enumerate() {
            let x = &m[b][r];
            println!(
                "| {} | {} | {} | {} | {} | {} | {} |",
                executor(row.workers),
                build.name,
                x.count("droppedByException"),
                x.count("droppedByEpoch"),
                x.count("droppedByCancellation"),
                x.count("droppedByPressure"),
                x.count("liveAttempts"),
            );
        }
    }
    print_brackets(&bracket_rows(builds, &rows, &m), br);
}

/// A results file of the bench's own for one suite run (`--coverage -o`), beside the system's
/// temporary files, named by the bench's process.
fn results_file(build: usize, command: usize, form: Form) -> PathBuf {
    std::env::temp_dir().join(format!(
        "level0-costs-{}-{build}-{command}-{}.json",
        std::process::id(),
        form.mode()
    ))
}

fn corpus(builds: &[Build], args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the corpus's own work under the flag (ADR-022 G.1 `corpus`; ADR-028 L.1: `broad` beside it): the suite under each executor with its common tests' summed durations, the whole-corpus fixpoint, the soak's selection over parallel seeds, the seeded workloads, the flag off, `restricted` and `broad`",
    );
    let forms = TRIPLE;
    let names = form_names(forms.len());
    forms_check(builds, &forms);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let filters = soak_filters();
    let seeds = if args.quick { "1..2" } else { "1..20" };
    let runs = if args.quick { 1 } else { args.runs };
    // `--corpus-parts suite,fixpoint,soak,composed,workloads` (slice WS-P6.2; all by default): so
    // that a section longer than one hold can be taken in two.
    let parts: Option<Vec<String>> = args
        .option("corpus-parts")
        .map(|s| s.split(',').map(str::to_string).collect());
    let part = |p: &str| parts.as_ref().is_none_or(|v| v.iter().any(|x| x == p));
    for (bi, build) in builds.iter().enumerate() {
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
        // (name, arguments, whether its results file is read: the suite's two commands).
        let commands: Vec<(&str, Vec<String>, bool)> = vec![
            (
                "the suite, reference executor",
                [
                    vec!["test".to_string(), "--image".into(), image.clone()],
                    package(&[], &["--filter", "Conformance-Statement"]),
                ]
                .concat(),
                true,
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
                true,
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
                false,
            ),
            ("the soak's selection, parallel seeds", soak, false),
        ];
        let commands: Vec<(&str, Vec<String>, bool)> = commands
            .into_iter()
            .zip(["suite", "suite", "fixpoint", "soak"])
            .filter(|(_, p)| part(p))
            .map(|(c, _)| c)
            .collect();
        // Per command, per form: the times, the brackets, the last run's summary and, for the
        // suite's commands, every run's passing tests with their durations.
        struct Runs {
            ms: Vec<Vec<f64>>,
            brackets: Vec<Vec<Bracket>>,
            last: Vec<String>,
            passed: Vec<Vec<Vec<(String, f64)>>>,
        }
        let k = forms.len();
        let mut samples: Vec<Runs> = commands
            .iter()
            .map(|_| Runs {
                ms: vec![Vec::new(); k],
                brackets: vec![Vec::new(); k],
                last: vec![String::new(); k],
                passed: vec![Vec::new(); k],
            })
            .collect();
        br.forget();
        for round in 0..runs {
            for (c, (_, arguments, results)) in commands.iter().enumerate() {
                for i in 0..k {
                    let f = (i + round) % k;
                    let file = results_file(bi, c, forms[f]);
                    let mut arguments = arguments.clone();
                    if *results {
                        arguments.extend([
                            "--coverage".to_string(),
                            "-o".into(),
                            file.display().to_string(),
                        ]);
                    }
                    let ((ms, status, summary), bracket) =
                        br.run(|| command(&build.cli.manytalk, &arguments, forms[f]));
                    let x = &mut samples[c];
                    x.ms[f].push(ms);
                    x.brackets[f].push(bracket);
                    x.last[f] = format!("exit {status}; {summary}");
                    if *results {
                        x.passed[f].push(passed_durations(&file));
                        let _ = std::fs::remove_file(&file);
                    }
                }
            }
        }
        println!(
            "| command | build | {} | restricted / off (paired runs) | broad / off (paired runs) | broad / restricted (paired runs) | {} |",
            names
                .iter()
                .map(|n| format!("{n}, s"))
                .collect::<Vec<_>>()
                .join(" | "),
            names
                .iter()
                .map(|n| format!("{n}: the last run"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        println!(
            "|---|---|{}---:|---:|---:|{}",
            "---:|".repeat(k),
            "---|".repeat(k)
        );
        let ratio_cell = |a: &[f64], b: &[f64]| {
            let ratios: Vec<f64> = a.iter().zip(b).map(|(a, b)| b / a).collect();
            let (lo, hi) = range(&ratios);
            format!(
                "{}× ({}–{}×)",
                f2(median(&mut b.to_vec()) / median(&mut a.to_vec())),
                f2(lo),
                f2(hi)
            )
        };
        for ((name, _, _), x) in commands.iter().zip(&samples) {
            println!(
                "| {name} | {} | {} | {} | {} | {} | {} |",
                build.name,
                x.ms.iter()
                    .map(|v| f2(median(&mut v.clone()) / 1e3))
                    .collect::<Vec<_>>()
                    .join(" | "),
                ratio_cell(&x.ms[0], &x.ms[1]),
                ratio_cell(&x.ms[0], &x.ms[2]),
                ratio_cell(&x.ms[1], &x.ms[2]),
                x.last.join(" | "),
            );
        }
        // The common tests' summed durations (C9.1's and WS-P2.3's method): per run, each test's
        // `duration_ms` summed over the tests every run of every form passed.
        println!(
            "\nThe suite's common tests on {}: per run each test's `duration_ms` (the results file of `--coverage`) summed over the tests that passed in every run under every form (C9.1's and WS-P2.3's method), medians of {runs}, the forms' runs paired by round:\n",
            build.name
        );
        println!(
            "| command | common tests | {} | restricted / off (paired runs) | broad / off (paired runs) | broad / restricted (paired runs) |",
            names
                .iter()
                .map(|n| format!("{n}, ms"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        println!("|---|---:|{}---:|---:|---:|", "---:|".repeat(k));
        for ((name, _, results), x) in commands.iter().zip(&samples) {
            if !*results {
                continue;
            }
            let mut common: Option<std::collections::BTreeSet<String>> = None;
            for run in x.passed.iter().flatten() {
                let names: std::collections::BTreeSet<String> =
                    run.iter().map(|(n, _)| n.clone()).collect();
                common = Some(match common {
                    None => names,
                    Some(c) => c.intersection(&names).cloned().collect(),
                });
            }
            let common = common.unwrap_or_default();
            let sums: Vec<Vec<f64>> = x
                .passed
                .iter()
                .map(|per_form| {
                    per_form
                        .iter()
                        .map(|run| {
                            run.iter()
                                .filter(|(n, _)| common.contains(n))
                                .map(|(_, ms)| ms)
                                .sum()
                        })
                        .collect()
                })
                .collect();
            println!(
                "| {name} | {} | {} | {} | {} | {} |",
                common.len(),
                sums.iter()
                    .map(|v| f1(median(&mut v.clone())))
                    .collect::<Vec<_>>()
                    .join(" | "),
                ratio_cell(&sums[0], &sums[1]),
                ratio_cell(&sums[0], &sums[2]),
                ratio_cell(&sums[1], &sums[2]),
            );
        }
        if br.enabled {
            println!(
                "\nEvery run's CPU bracket, before / after it, % (`×n` n tries, **bold** kept marked):\n"
            );
            println!("| command | build | {} |", names.join(" | "));
            println!("|---|---|{}", "---|".repeat(k));
            let mut all = Vec::new();
            for ((name, _, _), x) in commands.iter().zip(&samples) {
                let shown =
                    |b: &[Bracket]| b.iter().map(Bracket::shown).collect::<Vec<_>>().join(", ");
                println!(
                    "| {name} | {} | {} |",
                    build.name,
                    x.brackets
                        .iter()
                        .map(|b| shown(b))
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
                all.extend(x.brackets.iter().flatten().copied());
            }
            println!("\nThe commands' timed runs: {}.", brackets_summary(&all));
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
        for form in [Form::Restricted, Form::Broad]
            .into_iter()
            .filter(|_| part("composed"))
        {
            let (ran, tests, sums) = composed_counts(&build.cli, &filters, classes, form);
            println!(
                "\nThe soak's selection composed once under `{}` on {}: {ran} of {classes} test classes, {tests} tests — {}.",
                form.flags().join(" "),
                build.name,
                COUNTS
                    .iter()
                    .chain(&CHAIN_COUNTS)
                    .zip(&sums)
                    .map(|(name, sum)| format!("{name} {sum}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if sums[at("attempts") - 1] == 0.0 && sums[at("candidates") - 1] == 0.0 {
                println!(
                    "\n**Nothing speculated** in the composed pass: the build has no attempts (slice M8.0's skeleton modes), so the flag on runs the corpus's work exactly as the flag off, its times within the runs' spread."
                );
            }
            if form == Form::Broad && sums[at("segments") - 1] == 0.0 {
                println!(
                    "\n**No chain opened** in the composed pass under `--level0=broad`: every segment count is 0, so `broad` ran the corpus as `restricted` (slice M9.0's vocabulary: `broad` speculates as `restricted` until slice WS-L2.1 builds the chain)."
                );
            }
        }
    }
    if part("workloads") {
        workloads(builds, args, runs, &forms, br);
    }
    println!(
        "\nMedians of {runs}, the flag off, `restricted` and `broad` alternating run by run (their order rotated round by round), each command's process timed whole; the soak's {} filters read from scripts/stage6-gate.sh, seeds {seeds}. The suite's and the fixpoint's own counts need a hook after their last test (the runner reads no diagnostic then), so the counts come from the composed passes and the workloads' doits. Every outcome under either form is to be the flag off's (F.2's second level; `tools/level0_diff.py` and the stage-7 and stage-8 gates check it): the last runs' summaries are shown beside the times.{}",
        filters.len(),
        if args.quick {
            " A smoke run (`--quick`): the statement's package, the fixpoint of one package, two seeds, ten workload seeds and three composed classes."
        } else {
            ""
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// main
// ------------------------------------------------------------------------------------------

/// The sections, G.1's seven and ADR-028 L.1's six, by name.
const SECTIONS: [&str; 13] = [
    "attempt",
    "handoff",
    "idle",
    "thrash",
    "kernels",
    "collect",
    "corpus",
    "segment",
    "shared",
    "release",
    "recover",
    "thrash-broad",
    "idle-broad",
];

/// Whether section `name` runs: `--only` empty, or a name of it that equals the section's, or is
/// part of it without being another section's whole name — so `--only idle` runs G.1's `idle`
/// and not `idle-broad`, `--only thrash` not `thrash-broad`, and `--only broad` both of L.1's
/// (support's `Args::wants` matches any part).
fn section_wanted(args: &Args, name: &str) -> bool {
    let wanted = args.only.is_empty()
        || args
            .only
            .iter()
            .any(|o| o == name || (name.contains(o.as_str()) && !SECTIONS.iter().any(|s| s == o)));
    if wanted {
        // The section the next timed runs belong to, for `--dump-runs` (slice WS-P6.2).
        *DUMP_SECTION.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
    }
    wanted
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-022 G.1 and ADR-028 L.1: Level 0's costs and gains, `restricted` (`--level0`) and `broad` (`--level0=broad`) against the flag off (mt-conformance bench `level0_costs`)",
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
    if let Some(path) = args.options.iter().find(|(key, _)| key == "dump-runs") {
        let file = std::fs::File::create(&path.1).expect("--dump-runs: the file cannot be created");
        *DUMP.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
        println!("- every timed run dumped to {}", path.1);
    }
    let mut br = Bracketer::from_args(&args);
    println!(
        "- every timed run bracketed by CPU readings: {}",
        if br.enabled {
            format!("yes, up to {} tries a run", br.tries)
        } else {
            "no".to_string()
        }
    );
    if !args.quick {
        // The image, if the bench has just built it, is a fresh file the system looks at.
        let (cpu, waited) = support::settle(60);
        println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
    }
    println!();
    let mut summaries = Summaries::default();
    if section_wanted(&args, "attempt") {
        attempt(&builds, &args, &mut br);
    }
    if section_wanted(&args, "handoff") {
        handoff(&builds, &args, &mut br);
    }
    if section_wanted(&args, "idle") {
        idle(&builds, &args, &mut summaries, &mut br);
    }
    if section_wanted(&args, "thrash") {
        thrash(&builds, &args, &mut br);
    }
    if section_wanted(&args, "kernels") {
        kernels(&builds, &args, &mut br);
    }
    if section_wanted(&args, "collect") {
        collect(&builds, &args, &mut br);
    }
    if section_wanted(&args, "corpus") {
        corpus(&builds, &args, &mut br);
    }
    if section_wanted(&args, "segment") {
        segment(&builds, &args, &mut br);
    }
    if section_wanted(&args, "shared") {
        shared(&builds, &args, &mut br);
    }
    if section_wanted(&args, "release") {
        release(&builds, &args, &mut br);
    }
    if section_wanted(&args, "recover") {
        recover(&builds, &args, &mut br);
    }
    if section_wanted(&args, "thrash-broad") {
        thrash_broad(&builds, &args, &mut br);
    }
    if section_wanted(&args, "idle-broad") {
        idle_broad(&builds, &args, &mut br);
    }
}
