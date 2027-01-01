//! `manytalk test`: run the image's SUnit tests, one fresh process per test method under the
//! reference executor, once per seed, and optionally write the version-1 results file of
//! `docs/maintain/conformance.md` with the M2 additions (ADR-011 A.1 "Seeds").
//!
//! Test classes are the class objects of the `CLASS_TABLE` whose superclass chain contains
//! `TestCase` (not `TestCase` itself) and which answer `false` to `isAbstract`; their tests are the
//! selectors their `testSelectors` answers — the MCP tool `run_tests`' selection (`TestRunner
//! class >> testClassesIn:` and `casesOf:selector:`; ADR-035 E.3), so that both runners select the
//! same tests, each selector once. Since slice WS-K64 a class whose metaclass finds a class method
//! `isAbstract`, `testSelectors`, `selectors` or `withAllSuperclasses` other than the one `TestCase
//! class` finds — an override of the selection or of what its defaults send, in the class or a
//! superclass below `TestCase` — is sent `isAbstract` and `testSelectors`, in a process of its own
//! under the session's executor, before the first test; every other class's answers are the
//! defaults' (`TestCase class >> isAbstract` and `testSelectors`), read from the class table as
//! they compute them: not abstract, and the unary `test*` selectors of every class in the chain but
//! `TestCase`. A class is asked only when a test of a selector its instances understand, or one of
//! its error entries below by name, would pass the project's filter and `--filter`, so that an
//! unrelated class's override never runs. A class whose `isAbstract` or `testSelectors` fails — an
//! unhandled exception, a time-out, an answer that is no Boolean, a selector that is no Symbol — is
//! one entry, named `Package.Class>>isAbstract` or `Package.Class>>testSelectors`, an error with
//! the report, which runs no seed and which the filters keep; it is never read as the default. A
//! test runs as `(Class selector: #sel) runCase` in a process of its own against the post-boot
//! image (no initialisation here, ADR-009); other processes the test creates (futures, tasks) run
//! interleaved under the scheduler with the quantum and the choices the seed decides. Under the
//! reference executor sleeps end on the virtual clock (`mt_sched::Clock::Virtual`, ADR-011 notes
//! "WS-K3"): as soon as nothing else can run and no service operation is pending, so a test's
//! interleaving, sleeps included, is a function of its seed; `--parallel` sleeps in real time.
//! Outcomes: `Done` → passed; an unhandled `TestSkipped` (`TestCase >> skip:`) → skipped with
//! the exception's `messageText` as the reason (never counted as passing by
//! `tools/conformance_results.py`; the fault-injection rows skip in a build without the cargo
//! feature); an unhandled `TestFailure` → failed with the exception's `messageText`; any other
//! unhandled exception, a fatal interpreter error, an exhausted step budget, a deadlock
//! (`deadlock: parked at #x waiting for #y`) or a wall-clock timeout (`--timeout`) → error with
//! the message. Every failure message names the seed; a skip message is the plain reason. Tests
//! are named `Package.Class>>selector`, the package from the class object's `PACKAGE` slot.
//!
//! `--seeds A..B` runs every selected test once per seed and reports the worst outcome per test
//! with `seeds_run` and `failed_seeds`; `--seed N` is a single-seed run. Per result the host
//! records `orders` (the schedule scripts the test completed) and, for a failing entry,
//! `checkpoints` (the names passed, in order) — since slice WS-D8.2 also for a passing entry of a
//! single-seed run whose test completed a script, the pass trace `tools/level0_diff.py --traces`
//! compares with the flag and without it for the single-process scripted tests (ADR-022 F.2).
//!
//! `--jobs N` (slice WS-K86; [`jobs`]) runs the selection in N sessions side by side, each a
//! process of this binary that runs its share as above, and merges what they report into one
//! run's lines, summary, results file and exit status.
//!
//! `Transcript` output is asynchronous since M3 (the `Transcript` service actor, ADR-017 J): after
//! every test — once its trace is read — and before the transcript section, the runner drains
//! the service ([`Session::drain_transcript`]), so the section holds every test's output, in
//! order per sender, and no transcript turn of one test runs inside the next.
//!
//! The runner keeps nothing about a test's actors strongly (ADR-023 D.4; the owner's decision
//! D47, question 6; slice WS-W2.3): a finished test's idle actors that nothing reaches are
//! reclaimed by the collections, which trace an idle, unheld actor's record as an ephemeron root,
//! so a run of many seeds keeps only the image's actors, those still busy and those something
//! still reaches — as it would outside the runner —, and a spawn that finds the table full
//! collects once before it refuses, so `--ledger-actors` bounds the actors alive at once rather
//! than those of the whole run. Once the tests since its last collection have left
//! `retirement::ACTOR_BATCH` idle, unheld actors (counted by spawn serial,
//! `Ledger::collectable_actors_since`), the runner collects between two tests and retires their
//! regions at once: fewer leftovers can never start a retirement batch inside a later test by
//! themselves, so a later test's footprint checks (`RuntimeDiagnostics ledgerCounts`) never see
//! an earlier test's actors' regions retired under them — the isolation the close gave. What the
//! runner keeps about a test's actors — that mark, and the leftover-turn report below — it keeps
//! by serial, pid, text and, since slice WS-K79, actor id, a value that names nobody once its actor
//! is reclaimed. Until slice WS-W2.3 the runner closed the idle actors each test
//! spawned (`Ledger::close_idle_actors_since`, ADR-017's amendment "M4 slice 0", kept by D18),
//! reachable ones included, a clean-up that stood in for the weak references it now relies on.
//!
//! Every run has a scratch data directory of its own (ADR-T01 F row H5; slice tessera-hood-data):
//! made fresh in the system's temporary directory before the session opens
//! ([`crate::host::ScratchData`]), granted to the image as `run --data-dir` grants one, and removed
//! with its files when the run ends — also when a reader of the run's output that went away ends
//! the process early (slice WS-K7's hook). The run's tests and seeds share it, as they share the
//! session and the image's other state: a test names its own files and removes them. A session
//! the runner opens afresh (`Runner::renew`, slice WS-K77) is granted the same directory; under
//! `--jobs` each child has one of its own ([`jobs`]), so that sessions side by side never meet in a
//! test's files. Beside it the run has a scratch directory of key pairs and one of secrets, as
//! `run --keys-dir` and `--secrets-dir` grant them (F row H8; slice tessera-hood-trust), made,
//! shared and removed as it is.
//!
//! Under either form of the Level 0 flag the runner starts the predictor afresh before each
//! test's seed (ADR-028 J.4 item 3, R.1; slice WS-L2.3): its lessons last until their method
//! changes, so without the reset a test or seed would inherit an earlier one's — a method
//! suppressed there no candidate here. Without the flag nothing is reset.
//!
//! **What a test leaves running** (slice WS-K77; the size-sensitivity audit's F19). After every
//! seed the runner cancels what the test began: its own process when it did not settle — a timeout,
//! a deadlock, an exhausted step budget — and every live child it began and every child those began
//! (§8.1; `Ledger::request_cancel_descendants`, by each record's origin — the process whose work it
//! is part of, copied from its creator at creation, so that a grandchild whose creator settled is
//! found all the same), the children of a test that settled included, never an actor's turn nor
//! what a turn began (D40); it runs them for the grace (`Limits`: the test's time limit once more)
//! so that they unwind and settle. What still lives after that — a process that ignores its
//! cancellation, and, after a failure, an actor turn accepted after the test's process began,
//! active or queued (a service's turn the test asked for: the audit's leftover was
//! `PackageManager`'s walk behind a timed-out `sendersOf:`), which the runner never cancels, as
//! actor messages are the actors' business — ends with the session: the runner stops its workers
//! and drops it, its processes ended without unwinding as at the end of a run, opens a fresh
//! session from the same image with the same options, and runs the next tests there (the
//! transcripts of the sessions it replaced come first in the transcript section). The test's
//! remaining seeds are not run; its message names what lived (`process 41 running`, `an active turn
//! of 'PackageManager' (process 42)`), the results entry counts it (`leftovers`), and the summary
//! lists every fresh session and after which test (`fresh sessions: …`). A fresh session costs what
//! opening the image costs (0.05 s today, 0.19 s at application size) and a normal run opens none;
//! ending a leftover inside a live session instead would leave an image service's turn half-done
//! for every later test. Should the image no longer open, the run goes on in the old session and
//! says so. A passing test's leftover turns, active or queued, are reported and neither waited for
//! nor cancelled (below; D40, question 8); should a later test end at its time limit, a deadlock or
//! the step budget's `SINCE_CAP` (its own budget counts no earlier process's steps, so its end is
//! the test's own) while one of them, or a process a session the runner could not replace keeps, is
//! live — that process's work could have caused it; a queued turn is live until it has run, though
//! it has no process yet (slice WS-K79: a passing test that ended while its actor's init turn ran
//! left the turn of the message it sent queued, which then spun inside the next test unrecorded);
//! an actor's turns are one entry, live while one of them is, named by the pid of one of them —,
//! or fail naming one of them, that failure is a **knock-on**: the runner replaces the session and
//! runs the seed once more, and the test's line, the summary (`knock-ons: …`) and its results entry
//! (`knock_on_of`, `knock_on_process`, `knock_on_status`, `knock_on_message`) report both runs, the
//! rerun's outcome counted. An assertion's failure, or an error naming none of them, is the test's
//! own, never run again, whatever lives beside it: today's suite leaves a `SystemChangeNotifier`
//! turn after nearly a hundred passing tests. The step budget counts the quanta of the test's
//! process and of every process begun after it (`Session::run_since`), never an earlier process's,
//! up to four budgets of every step (`mt_interp::executor::SINCE_CAP`), so that a test waiting on
//! one still ends.
//!
//! **Limits in proportion to the image** (slice WS-K77; the audit's F10). A test whose own work
//! grows with the image — a walk of every class or method, the corpus's sources — ended at the
//! fixed step budget or time limit once the image was large enough. The step budget, the parallel
//! executor's default time limit and the grace are multiplied by the image's scale, its methods
//! over 20 000 or its classes over 1 300, whichever is larger, at least 1 (`Limits`); an explicit
//! `--timeout` is not scaled. Today's image lies below both, so its limits are the unscaled ones. A
//! scale above 1 is stated in the summary line (`limits ×23.6 for 30667 classes and 310000
//! methods`, the audit's application size) and the results (`run.limits_scale`), and every test
//! that passed only within the scaled limits — its slowest seed past the unscaled time limit, or
//! its budget past the unscaled step budget — is listed after the summary with its time and steps
//! (`slow at size: …`) and marked in its results entry (`slow_at_size`, `steps`): a report, not a
//! failure, so that a walk whose cost grows faster than the image still shows. The test knob
//! `MANYTALK_TEST_STEP_BUDGET` sets a smaller step budget at scale 1, for the runner's own tests.
//!
//! Since slice WS-D8.1 (ADR-022 J row 8, the runner WS-K8 recommended; D40 question 8) the
//! runner also says where a soak's time goes and what a test leaves running:
//!
//! - **A test's wall time**: a soak's line (`--seeds A..B`) ends with the seeds run and the
//!   test's wall time over them, `Package.Class>>selector ... ok [1000 seeds, 12.345 s]`, and
//!   every entry of the results file carries `duration_ms`, so a slow test shows in the log
//!   instead of as silence.
//! - **A per-test budget in a soak**: once a test's seeds have used `--test-budget K` times the
//!   per-test limit (`--timeout`, else the parallel executor's 10 s, scaled for the image since
//!   slice WS-K77; `K` 20 by default, 0 for none), its remaining seeds are not run and the test
//!   is an error naming its budget (`Limits::test_budget`, over
//!   [`RuntimeOptions::test_budget_limit`]'s rule); a soak without a per-test limit — the reference
//!   executor without `--timeout` — has no budget, as its seeds have no limit.
//! - **Leftover turns, a report**: after every seed, an actor turn accepted after the test's own
//!   process began (a larger pid: a message's turn has its pid from its acceptance on) that is
//!   still active or, since slice WS-K79, still queued — once the runner has drained the
//!   `Transcript` service, whose turn for the runner's own flush is not counted (slice WS-WK) —
//!   outlived its test. It is counted and named in the summary
//!   (`leftover turns: …`, the test, the seeds, the actors; an actor's turns one entry however
//!   many messages wait, `an active turn and 3 queued turns of 'A' (processes 42 to 47)`, but
//!   counted one by one) and in the results entry
//!   (`leftover_turns`), and never fails a test: what a turn outliving a passing test means is
//!   the owner's to decide (D40, question 8). The runner neither waits for it nor cancels it
//!   (actor messages are the actors' business, §8.1).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mt_boot::{ImageView, class_index_of};
use mt_core::layout::{actor_message, class_object};
use mt_core::{ActorId, ClassIndex, Oop, Pid};
use mt_interp::Step;
use mt_ledger::Queued;
use mt_process::Termination;

use crate::session::{
    Outcome, PARALLEL_TIMEOUT, RuntimeOptions, STEP_BUDGET, Session, ensure_image,
};

mod jobs;
mod watch;

/// The most sessions `--jobs` runs side by side (slice WS-K86).
pub const MAX_JOBS: u32 = 1024;

/// Arguments of `manytalk test`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestArgs {
    /// `--image PATH`.
    pub image: Option<PathBuf>,
    /// `--filter SUBSTRING`, repeatable: run only the tests whose `Package.Class>>selector`
    /// contains one of them (all tests when there is none), and the error entry of a class asked
    /// for its selection (slice WS-K64). The parallel soak of `docs/maintain/conformance.md` selects its
    /// packages this way.
    pub filters: Vec<String>,
    /// `--coverage`: write the results file.
    pub coverage: bool,
    /// `-o FILE`: where the results go.
    pub output: Option<PathBuf>,
    /// The runtime flags (`--seed`, `--seeds`, `--timeout`, ...).
    pub runtime: RuntimeOptions,
    /// `--project` and `--kernel` (ADR-035 B): the project's image built afresh and its
    /// application's tests run.
    pub project: crate::project::ProjectArgs,
    /// `--jobs N` (slice WS-K86): the sessions the tests run in side by side, each a process of
    /// its own ([`jobs`]); 1, the default, runs them all in this process's one session.
    pub jobs: u32,
    /// `--timings FILE` (slice WS-K86): the earlier results file `--jobs` plans its sessions from;
    /// by default the file `-o` names, when it exists.
    pub timings: Option<PathBuf>,
}

impl Default for TestArgs {
    fn default() -> TestArgs {
        TestArgs {
            image: None,
            filters: Vec::new(),
            coverage: false,
            output: None,
            runtime: RuntimeOptions::default(),
            project: crate::project::ProjectArgs::default(),
            jobs: 1,
            timings: None,
        }
    }
}

/// One test method of the image. The class is kept as its class-table index, never as an
/// oop: objects move at every collection, and the class record is updated by the collector.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TestMethod {
    class: ClassIndex,
    name: String,
    selector: String,
    /// The category of the method the selector finds, which names the package of an extension
    /// (`*Package`): an application's test added to a kernel test class (ADR-035 B; the review's
    /// n5 on slice WS-AP1).
    category: Option<String>,
    /// Why the class's tests could not be selected (slice WS-K64): its `isAbstract` or its
    /// `testSelectors`, the selector this entry is named after, failed or answered what the
    /// selection cannot use. Such an entry runs no seed and is an error.
    unselectable: Option<String>,
    /// Whether the method the selector finds declares `<runsAlone>` ([`RUNS_ALONE`]; slice
    /// WS-K86): under `--jobs` above 1 the test runs before the sessions side by side, alone.
    alone: bool,
}

/// The pragma of a test that wants the machine as alone (slice WS-K86): it times itself by the
/// wall clock, or runs under a limit in real time that a loaded machine could reach. Under
/// `--jobs` above 1 such a test runs first, in this process's session, with no other session
/// beside it; with one job every test runs alone anyway.
pub const RUNS_ALONE: &str = "runsAlone";

/// Whether the compiled method `method` declares the pragma `name` (its `PRAGMAS` slot: `nil` or
/// an Array of `[selector, arguments]` pairs).
fn declares_pragma(view: &ImageView, method: Oop, name: &str) -> bool {
    view.slot(method, mt_bytecode::layout::method::PRAGMAS)
        .map(|pragmas| view.slots(pragmas))
        .unwrap_or_default()
        .into_iter()
        .any(|pragma| {
            view.slot(pragma, mt_core::layout::pragma_object::SELECTOR)
                .and_then(|selector| view.text(selector))
                .as_deref()
                == Some(name)
        })
}

/// The status of one run, least severe first (the order the results schema aggregates by:
/// `error` > `failed` > `passed` > `skipped`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Status {
    Skipped,
    Passed,
    Failed,
    Error,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Skipped => "skipped",
            Status::Passed => "passed",
            Status::Failed => "failed",
            Status::Error => "error",
        }
    }

    /// Whether the run counts against the suite (a skip does not).
    fn is_failing(self) -> bool {
        matches!(self, Status::Failed | Status::Error)
    }
}

/// What one test produced under one seed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SeedResult {
    seed: u64,
    status: Status,
    message: String,
    /// Scripts the test completed (`orders`).
    orders: Vec<String>,
    /// Checkpoints passed, recorded for a failing entry and for a passing one that completed a
    /// script (its pass trace, ADR-022 F.2).
    checkpoints: Vec<String>,
    /// What the test began that still lived after the runner's cancellation (slice WS-K77): its
    /// processes the cancellation did not settle and, after a failure, its leftover turns, active
    /// or queued, one entry per actor (slice WS-K79). The session ends with them, and the test's
    /// remaining seeds are not run.
    left: Vec<Lived>,
    /// Why the session could not be replaced after [`left`](Self::left), when it could not.
    kept: Option<String>,
    /// Actor turns still active or queued after the seed, per actor (reported, never a failure;
    /// ADR-022 J row 8).
    turns: Vec<LeftoverTurns>,
    /// The test's wall time and the steps its step budget counted (the "slow at size" report).
    elapsed: Duration,
    steps: u64,
    /// A process an earlier test left that this seed's failure is taken to be a knock-on of
    /// ([`knock_on_suspect`]), which the runner runs again in a fresh session
    /// ([`Runner::run_seed`]).
    suspect: Option<Outliving>,
    /// Set on the rerun of a knock-on: the first run's failure.
    knock_on: Option<KnockOn>,
}

/// A process an earlier test left running in the session (slice WS-K77): a passing test's turns of
/// one actor, active or queued (slice WS-K79) — reported, neither waited for nor cancelled
/// (ADR-022 J row 8; D40, question 8) —, or what a session the runner could not replace keeps.
/// Kept as text, and turns by their actor's id and pids ([`TurnSpan`]).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Outliving {
    /// The test that left it.
    test: String,
    /// The process as the report names it.
    what: String,
    /// The turns it stands for, when they are an actor's (slice WS-K79).
    turns: Option<TurnSpan>,
}

impl Outliving {
    /// Whether a failure naming the process `pid` names this one: the process kept under `key`,
    /// or, for an actor's turns (slice WS-K79), one of them still active or queued (`turn`, asked
    /// of a pid in the span: [`span_holds_turn`]). Pids are the session's, not the actor's: the
    /// span may also hold other actors' turns, processes a test began and the image services'
    /// processes, none of them this entry's (the slice's review).
    fn holds(&self, key: u64, pid: u64, turn: impl FnOnce(TurnSpan, u64) -> bool) -> bool {
        match self.turns {
            None => key == pid,
            Some(span) => (span.first..=span.last).contains(&pid) && turn(span, pid),
        }
    }
}

/// The turns a test left at one actor (slice WS-K79): the actor by its id — a value, never a
/// reference: a reclaimed actor's id names nobody, so the runner keeps no actor alive by it
/// (ADR-023 D.4) —, the smallest and the largest of their pids, and how many there were. The
/// span is live while the actor's active turn or one of its queued turns lies in it
/// ([`span_is_live`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TurnSpan {
    aid: ActorId,
    first: u64,
    last: u64,
    turns: usize,
}

/// What a test left live after the runner's cancellation (slice WS-K77): a process, or since slice
/// WS-K79 a failing test's turns of one actor, by pid (an actor's first) and as the reports name
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lived {
    pid: u64,
    what: String,
    turns: Option<TurnSpan>,
}

impl Lived {
    /// How many processes or turns it stands for.
    fn count(&self) -> usize {
        self.turns.map_or(1, |span| span.turns)
    }
}

/// A failure the runner took for a knock-on (slice WS-K77; the size audit's F19): the test ended
/// at a limit while a process an earlier test left was live, or failed naming one
/// ([`knock_on_suspect`]), and ran once more in a fresh session; both runs are reported.
#[derive(Clone, Debug, PartialEq, Eq)]
struct KnockOn {
    /// The earlier test and what of it lived.
    of: Outliving,
    /// The first run's status and message.
    status: Status,
    message: String,
}

/// An actor's turns that outlived the seed of a test (ADR-022 J row 8; D40, question 8): accepted
/// after the test's own process began and still active, or still queued (since slice WS-K79),
/// once the runner drained the `Transcript` service. One entry per actor however many messages
/// wait in its mailbox (slice WS-K79), so that neither the reports nor the runner's record of
/// what earlier tests left grow with them. Kept by pid, id and text, never as a reference to the
/// actor (ADR-023 D.4; D47, question 6): the report keeps no actor alive.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LeftoverTurns {
    /// The actor as the report names it: `'name'`, or `an unnamed actor`.
    actor: String,
    /// Whether the test spawned the actor (its spawner's pid at least the test's); otherwise
    /// the turns are an image service's or an earlier test's actor's, run on the test's behalf.
    spawned_by_test: bool,
    /// Whether the actor's active turn is among them; the rest were queued behind it.
    active: bool,
    /// The actor, their pids (a queued turn's fixed at its message's acceptance) and how many.
    span: TurnSpan,
}

impl LeftoverTurns {
    /// The turns as the reports of what a test left name them (slice WS-K77): `an active turn of
    /// 'A' (process 42)`, and since slice WS-K79 `a queued turn of 'A' (process 43)`, `3 queued
    /// turns of 'A' (processes 43 to 47)` or `an active turn and 1 queued turn of 'A' (processes
    /// 42 to 43)`; the state is the one the runner read at the end of the test that left them.
    fn description(&self) -> String {
        let TurnSpan { first, last, .. } = self.span;
        let actor = &self.actor;
        match (self.active, self.queued()) {
            (true, 0) => format!("an active turn of {actor} (process {first})"),
            (false, 1) => format!("a queued turn of {actor} (process {first})"),
            (false, n) => format!("{n} queued turns of {actor} (processes {first} to {last})"),
            (true, n) => format!(
                "an active turn and {n} queued turn{} of {actor} (processes {first} to {last})",
                if n == 1 { "" } else { "s" }
            ),
        }
    }

    /// How many of them were queued.
    fn queued(&self) -> usize {
        self.span.turns - usize::from(self.active)
    }

    /// The entry the runner keeps of them: in what a failing test left, or as what a passing
    /// test left running (`outliving`).
    fn lived(&self) -> Lived {
        Lived {
            pid: self.span.first,
            what: self.description(),
            turns: Some(self.span),
        }
    }

    /// The actor as the summary names it.
    fn label(&self) -> String {
        if self.spawned_by_test {
            self.actor.clone()
        } else {
            format!("{} (an actor the test did not spawn)", self.actor)
        }
    }
}

/// The aggregate of one test over every seed (worst outcome; ADR-011 "Seeds").
#[derive(Clone, Debug, PartialEq, Eq)]
struct TestResult {
    /// How many of the processes it began outlived their cancellation in its last seed, an
    /// actor's turns counted one by one (the results' `leftovers`; slice WS-K77).
    left: usize,
    /// The first knock-on among its seeds (slice WS-K77).
    knock_on: Option<KnockOn>,
    /// Its slowest seed's wall time and the most steps a seed's budget counted (the "slow at
    /// size" report; slice WS-K77).
    slowest: Duration,
    most_steps: u64,
    name: String,
    status: Status,
    message: String,
    seeds_run: usize,
    failed_seeds: Vec<u64>,
    orders: Vec<String>,
    checkpoints: Vec<String>,
    /// The test's wall time over its seeds (the soak's line, `duration_ms`).
    duration: Duration,
    /// Leftover turns over its seeds, how many of them were of actors the test spawned, the seeds
    /// that left them and the actors they were turns of (at most five, each once): the report of
    /// ADR-022 J row 8.
    turns: usize,
    spawned_turns: usize,
    turn_seeds: Vec<u64>,
    turn_actors: Vec<String>,
}

/// How many seeds the leftover-turn report names per test (the rest are counted).
const REPORTED_TURN_SEEDS: usize = 10;
/// How many actors the leftover-turn report names per test.
const REPORTED_TURN_ACTORS: usize = 5;

/// The image size the per-test limits are made for (slice WS-K77; the size-sensitivity audit's
/// F10): an image of at most this many methods and classes runs its tests under the unscaled
/// limits, a larger one under limits in proportion ([`Limits`]). Today's image (0.12: about 15 400
/// methods, 990 classes) lies below both, so its limits are the unscaled ones. 12 000 methods until
/// 0.9, for an image of about 10 000; 16 000 and 1 000 classes until 0.11, for 12 100 and 810.
const REFERENCE_METHODS: usize = 20_000;
/// See [`REFERENCE_METHODS`].
const REFERENCE_CLASSES: usize = 1_300;

/// A run's per-test limits (slice WS-K77; the size-sensitivity audit's F10): the step budget
/// ([`STEP_BUDGET`]), the parallel executor's time limit ([`PARALLEL_TIMEOUT`]) and the grace
/// the runner gives a test's cancelled processes, each multiplied by the image's scale — its
/// methods over [`REFERENCE_METHODS`] or its classes over [`REFERENCE_CLASSES`], whichever is
/// larger, at least 1, rounded up to a tenth —, so that a test whose own work grows with the image
/// (a walk of every class or method, the corpus's sources) keeps the headroom it has today. An
/// explicit `--timeout` is the caller's and is not scaled. The summary states a scale above 1
/// and lists the tests that passed only within the scaled limits ([`slow_report`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Limits {
    /// The image's scale, at least 1.
    scale: f64,
    /// The image's classes and methods it was computed from.
    classes: usize,
    methods: usize,
    /// The wall-clock limit of one test: `--timeout`, else the parallel executor's scaled
    /// default; none under the reference executor without `--timeout`.
    timeout: Option<Duration>,
    /// The limit at scale 1 (`--timeout`, or the parallel executor's 10 s).
    unscaled_timeout: Option<Duration>,
    /// The step budget of one run, and at scale 1 ([`STEP_BUDGET`], or the test knob
    /// `MANYTALK_TEST_STEP_BUDGET`'s).
    budget: u64,
    unscaled_budget: u64,
    /// How long the runner runs a test's cancelled processes before it gives up on them: the
    /// time limit, else the parallel executor's scaled default.
    grace: Duration,
}

impl Limits {
    /// The limits of `options` for an image of `classes` classes and `methods` methods.
    fn new(options: &RuntimeOptions, classes: usize, methods: usize) -> Limits {
        let ratio = |count: usize, reference: usize| count as f64 / reference as f64;
        let scale = (ratio(methods, REFERENCE_METHODS).max(ratio(classes, REFERENCE_CLASSES))
            * 10.0)
            .ceil()
            .max(10.0)
            / 10.0;
        let scaled = |limit: Duration| {
            if scale > 1.0 {
                limit.mul_f64(scale)
            } else {
                limit
            }
        };
        let unscaled_timeout = options.effective_timeout();
        let timeout = options.timeout.or_else(|| unscaled_timeout.map(scaled));
        Limits {
            scale,
            classes,
            methods,
            timeout,
            unscaled_timeout,
            budget: 0,
            unscaled_budget: 0,
            grace: timeout.unwrap_or_else(|| scaled(PARALLEL_TIMEOUT)),
        }
        .with_unscaled_budget(STEP_BUDGET)
    }

    /// These limits with `budget` the step budget at scale 1.
    fn with_unscaled_budget(self, budget: u64) -> Limits {
        Limits {
            budget: if self.scaled() {
                (budget as f64 * self.scale) as u64
            } else {
                budget
            },
            unscaled_budget: budget,
            ..self
        }
    }

    /// The limits of `options` for the image `session` opened: its class table's classes and
    /// methods (`ImageView::method_count`), read once. `announce`: whether the step budget's test
    /// knob is stated — once a run, by the process started, never by the sessions of `--jobs`.
    fn of(session: &Session, options: &RuntimeOptions, announce: bool) -> Limits {
        let (classes, methods) = ImageView::new(&session.heap).map_or((0, 0), |view| {
            let nil = view.nil();
            let classes = view
                .class_table()
                .into_iter()
                .filter(|class| view.slot(*class, class_object::THIS_CLASS) == Some(nil))
                .count();
            (classes, view.method_count())
        });
        let limits = Limits::new(options, classes, methods);
        // A test knob (the runner's own tests, slice WS-K77): a smaller step budget at scale 1.
        match std::env::var("MANYTALK_TEST_STEP_BUDGET") {
            Err(_) => limits,
            Ok(value) => match value.trim().parse::<u64>() {
                Ok(budget) if budget > 0 => {
                    // Visible, so that a value inherited from the environment is never silent;
                    // once a run: the sessions of `--jobs` say nothing (slice WS-K86).
                    if announce {
                        errln!(
                            "manytalk test: MANYTALK_TEST_STEP_BUDGET={budget}: the step budget \
                             at scale 1 is {budget} steps, not {STEP_BUDGET} (a test knob)"
                        );
                    }
                    limits.with_unscaled_budget(budget)
                }
                _ => {
                    if announce {
                        errln!(
                            "manytalk test: MANYTALK_TEST_STEP_BUDGET={value} is no whole number \
                             above 0; ignored"
                        );
                    }
                    limits
                }
            },
        }
    }

    /// Whether the image scaled the limits.
    fn scaled(&self) -> bool {
        self.scale > 1.0
    }

    /// What a step budget's message adds when the limits are scaled: the budget and the scale.
    fn scaled_note(&self) -> String {
        if self.scaled() {
            format!(
                " ({} steps, the limits scaled ×{:.1})",
                self.budget, self.scale
            )
        } else {
            String::new()
        }
    }

    /// Whether a run that took `elapsed` and whose budget counted `steps` went past the unscaled
    /// limits — possible only within scaled ones.
    fn past_unscaled(&self, elapsed: Duration, steps: u64) -> bool {
        self.scaled()
            && (steps > self.unscaled_budget
                || self.unscaled_timeout.is_some_and(|limit| elapsed > limit))
    }

    /// The per-test budget of a soak (ADR-022 J row 8, [`RuntimeOptions::test_budget_limit`])
    /// over the scaled time limit: an explicit `--timeout`'s as it is, the default's scaled.
    fn test_budget(&self, options: &RuntimeOptions) -> Option<Duration> {
        let budget = options.test_budget_limit()?;
        Some(match options.timeout {
            Some(_) => budget,
            None if self.scaled() => budget.mul_f64(self.scale),
            None => budget,
        })
    }
}

/// A class whose superclass chain holds `TestCase`, `TestCase` itself left out: a candidate of
/// the selection (slice WS-K64), kept by its class-table index, never as an oop.
struct TestClass {
    index: ClassIndex,
    name: String,
    package: String,
    /// Its tests' selectors when its class side finds `TestCase class`'s own methods of
    /// [`DECIDING`]: the defaults' answers, read from the class table ([`default_selectors`]).
    /// `None` when it overrides one: then the image is asked.
    defaults: Option<Vec<String>>,
}

/// Which tests a run keeps: under a project the application's (ADR-035 B, slice WS-AP1), and
/// those that `--filter` names, when it is given.
struct Keep<'a> {
    application: Option<&'a [String]>,
    /// The packages of the image that have a class: a category names one of them or of the
    /// application's ([`crate::project::is_extension_of`]).
    packages: BTreeSet<String>,
    filters: &'a [String],
}

impl Keep<'_> {
    /// Whether the run keeps the test named `name` (`Package.Class>>selector`) whose method, the
    /// one its selector finds, has `category`.
    fn test(&self, name: &str, category: Option<&str>) -> bool {
        self.application.is_none_or(|application| {
            crate::project::is_test_of(name, application)
                || crate::project::is_extension_of(category, application, |name| {
                    self.packages.contains(name)
                        || application.iter().any(|package| package == name)
                })
        }) && (self.filters.is_empty() || self.filters.iter().any(|f| name.contains(f.as_str())))
    }

    /// Whether the run might keep a test of `class` (slice WS-K64): a test of one of the
    /// selectors its instances understand, with the category of the method that selector
    /// finds, would be kept, or one of its error entries, `Package.Class>>isAbstract` and
    /// `Package.Class>>testSelectors`, by the name a run printed. Only such a class is asked its
    /// selection. A test whose selector its instances do not understand (one an instance-side
    /// `doesNotUnderstand:` answers) is kept by a filter its class's name passes, never by one
    /// only its selector passes: a recorded limit (ADR-035's notes of WS-K64).
    fn might_keep(&self, view: &ImageView, class: &TestClass, chain: &[Oop]) -> bool {
        if self.application.is_none() && self.filters.is_empty() {
            return true;
        }
        let name = |selector: &str| format!("{}.{}>>{selector}", class.package, class.name);
        SELECTION
            .iter()
            .any(|selector| self.test(&name(selector), None))
            || understood(view, chain).iter().any(|(selector, method)| {
                self.test(&name(selector), category_of(view, *method).as_deref())
            })
    }
}

/// The selectors the instances of the class whose superclass chain, root first, is `chain`
/// understand, each with the method dispatch finds for it, the class first.
fn understood(view: &ImageView, chain: &[Oop]) -> BTreeMap<String, Oop> {
    let mut methods = BTreeMap::new();
    for (selector, method) in chain.iter().rev().flat_map(|c| view.methods(*c)) {
        if let Some(selector) = view.text(selector) {
            methods.entry(selector).or_insert(method);
        }
    }
    methods
}

/// The packages of the image's classes.
fn package_names(session: &Session) -> BTreeSet<String> {
    let Ok(view) = ImageView::new(&session.heap) else {
        return BTreeSet::new();
    };
    let classes = view.class_table().into_iter();
    classes
        .filter_map(|class| view.slot(class, class_object::PACKAGE))
        .filter_map(|package| view.text(package))
        .collect()
}

/// The category of a compiled method, which `--project`'s extension test reads.
fn category_of(view: &ImageView, method: Oop) -> Option<String> {
    view.slot(method, mt_bytecode::layout::method::CATEGORY)
        .and_then(|category| view.text(category))
}

/// The test methods of the image that the run keeps, sorted by name — `TestCase >>
/// qualifiedName`'s order, which `TestRunner class >> casesOf:selector:` sorts by too (ADR-035
/// E.3). Since slice WS-K64 the selection is the MCP tool `run_tests`' (`TestRunner class >>
/// testClassesIn:` and `casesOf:selector:`): a class below `TestCase` whose class side overrides
/// one of [`DECIDING`] is asked `isAbstract` and `testSelectors` ([`class_selection`]) when the
/// run might keep one of its tests ([`Keep::might_keep`]), and every other class's tests are the
/// selectors `TestCase class >> testSelectors` would answer, read from the class table
/// ([`default_selectors`]) — the same answers without running the default for each of the
/// kernel's two hundred classes, which in a debug build took seconds. A class whose selection
/// fails is one erroneous entry ([`TestMethod::unselectable`]), which the filters keep.
///
/// `left` counts the processes an asked class's sends left running after their cancellation
/// (slice WS-K77): the runner then starts the tests in a fresh session.
fn test_methods(
    session: &mut Session,
    keep: &Keep,
    limits: &Limits,
    left: &mut usize,
) -> Vec<TestMethod> {
    let mut methods = Vec::new();
    for mut class in test_classes(session) {
        let asked = match class.defaults.take() {
            Some(selectors) => Ok(Some(selectors)),
            None if !might_keep(session, &class, keep) => continue,
            None => class_selection(session, &class, limits, left),
        };
        let selectors = match asked {
            Ok(Some(selectors)) => selectors,
            Ok(None) => continue,
            Err((failed, message)) => {
                methods.push(TestMethod {
                    class: class.index,
                    name: format!("{}.{}>>{failed}", class.package, class.name),
                    selector: failed.to_string(),
                    category: None,
                    unselectable: Some(message),
                    alone: false,
                });
                continue;
            }
        };
        let Ok(view) = ImageView::new(&session.heap) else {
            continue;
        };
        let Some(chain) = session
            .heap
            .classes()
            .get(class.index)
            .map(|record| view.superclass_chain(record.class_object))
        else {
            continue;
        };
        let understood = understood(&view, &chain);
        for selector in selectors {
            // The category of the method the selector finds, the class first, and whether it
            // declares `<runsAlone>` (slice WS-K86).
            let method = understood.get(&selector);
            let category = method.and_then(|method| category_of(&view, *method));
            let alone = method.is_some_and(|method| declares_pragma(&view, *method, RUNS_ALONE));
            let name = format!("{}.{}>>{selector}", class.package, class.name);
            if keep.test(&name, category.as_deref()) {
                methods.push(TestMethod {
                    class: class.index,
                    name,
                    selector,
                    category,
                    unselectable: None,
                    alone,
                });
            }
        }
    }
    methods.sort_by(|a, b| a.name.cmp(&b.name));
    methods
}

/// [`Keep::might_keep`] for the class at `class.index`, read from the image.
fn might_keep(session: &Session, class: &TestClass, keep: &Keep) -> bool {
    let Ok(view) = ImageView::new(&session.heap) else {
        return true;
    };
    let Some(record) = session.heap.classes().get(class.index) else {
        return true;
    };
    keep.might_keep(&view, class, &view.superclass_chain(record.class_object))
}

/// The candidates of the selection: the class objects of the `CLASS_TABLE` (not metaclasses)
/// whose superclass chain holds `TestCase`, `TestCase` itself left out — `TestCase
/// allSubclasses`, which `TestRunner class >> testClassesIn:` filters —, each with the defaults'
/// answers unless its class side overrides one of [`DECIDING`].
fn test_classes(session: &Session) -> Vec<TestClass> {
    let Ok(view) = ImageView::new(&session.heap) else {
        return Vec::new();
    };
    let nil = view.nil();
    let deciding = DECIDING.map(|selector| view.find_symbol(selector));
    let mut classes = Vec::new();
    for class in view.class_table() {
        if view.slot(class, class_object::THIS_CLASS) != Some(nil) {
            continue;
        }
        let chain = view.superclass_chain(class);
        let names: Vec<String> = chain
            .iter()
            .map(|c| view.class_name(*c).unwrap_or_default())
            .collect();
        let Some(test_case) = names.iter().position(|n| n == "TestCase").map(|i| chain[i]) else {
            continue;
        };
        let name = names.last().cloned().unwrap_or_default();
        if name == "TestCase" {
            continue;
        }
        let package = view
            .slot(class, class_object::PACKAGE)
            .and_then(|p| view.text(p))
            .unwrap_or_default();
        let defaults = (!overrides_selection(&view, class, test_case, &deciding))
            .then(|| default_selectors(&view, &chain, test_case));
        if let Some(index) = class_index_of(&view, class) {
            classes.push(TestClass {
                index,
                name,
                package,
                defaults,
            });
        }
    }
    classes
}

/// The class-side selectors whose answers make the selection (`TestRunner`'s, ADR-035 E.3).
const SELECTION: [&str; 2] = ["isAbstract", "testSelectors"];

/// The class methods whose override makes the runner ask a class its selection (slice WS-K64):
/// the selection's own, and the two `TestCase class >> testSelectors` sends to the class and to
/// each of its superclasses (`withAllSuperclasses`, `selectors`), which [`default_selectors`]
/// reads in their place.
const DECIDING: [&str; 4] = [
    "isAbstract",
    "testSelectors",
    "selectors",
    "withAllSuperclasses",
];

/// Whether the metaclass of `class` finds a method of [`DECIDING`] (its Symbols `deciding`, `None`
/// for one the image never interned) other than the one the metaclass of `test_case` (`TestCase
/// class`) finds: an override in the class or in a superclass below `TestCase`, whose answers the
/// image is asked for (slice WS-K64). The metaclass of each superclass below `TestCase` lies on
/// that lookup path, so an override of `selectors` there, which the default sends to that
/// superclass, is found too.
fn overrides_selection(
    view: &ImageView,
    class: Oop,
    test_case: Oop,
    deciding: &[Option<Oop>],
) -> bool {
    let (Some(side), Some(test_case_side)) = (view.class_of(class), view.class_of(test_case))
    else {
        return true;
    };
    // The method dispatch finds for `symbol` from `behavior`, by Symbol identity.
    let found = |behavior: Oop, symbol: Oop| {
        view.superclass_chain(behavior).iter().rev().find_map(|c| {
            view.methods(*c)
                .into_iter()
                .find_map(|(selector, method)| (selector == symbol).then_some(method))
        })
    };
    deciding
        .iter()
        .flatten()
        .any(|symbol| found(side, *symbol) != found(test_case_side, *symbol))
}

/// What `TestCase class >> isAbstract` and `testSelectors` answer for a class below `TestCase`
/// whose superclass chain, root first, is `chain`: not abstract (`self == TestCase`), and the
/// unary `test*` selectors of every class of the chain but `test_case`, without repeats —
/// `withAllSuperclasses`, `selectors`, `beginsWith: 'test'`, `numArgs = 0`. The slice compared
/// these with the image's answers for every class of the kernel (ADR-035's notes of WS-K64).
fn default_selectors(view: &ImageView, chain: &[Oop], test_case: Oop) -> Vec<String> {
    let mut selectors = BTreeSet::new();
    for class in chain.iter().filter(|c| **c != test_case) {
        for selector in view.selectors(*class) {
            if selector.starts_with("test") && !selector.contains(':') {
                selectors.insert(selector);
            }
        }
    }
    selectors.into_iter().collect()
}

/// What the image selects of `class`, whose class side overrides one of [`DECIDING`] (slice
/// WS-K64; ADR-035 E.3): `None` when it answers `true` to `isAbstract`, else the Symbols
/// its `testSelectors` answers (sent `asArray` first when the answer is another collection, as
/// `casesOf:selector:` enumerates any), without repeats. Both are sent in one process of its own
/// under the session's executor, as a test runs, quietly; `Err` names the selector that failed
/// and why: an unhandled exception, a time-out, an answer that is no Boolean, or a selector that
/// is no Symbol — reported, never taken for the default.
fn class_selection(
    session: &mut Session,
    class: &TestClass,
    limits: &Limits,
    left: &mut usize,
) -> Result<Option<Vec<String>>, (&'static str, String)> {
    let quiet = session.reports.quiet.get();
    session.reports.quiet.set(true);
    *session.reports.last.borrow_mut() = None;
    let selection = ask_class(session, class, limits, left);
    session.reports.quiet.set(quiet);
    selection
}

/// [`class_selection`]'s sends.
fn ask_class(
    session: &mut Session,
    class: &TestClass,
    limits: &Limits,
    left: &mut usize,
) -> Result<Option<Vec<String>>, (&'static str, String)> {
    let [is_abstract, test_selectors] = SELECTION;
    let class_object = |session: &Session| {
        session
            .heap
            .classes()
            .get(class.index)
            .map(|record| record.class_object)
            .filter(|object| object.is_reference())
    };
    let Some(object) = class_object(session) else {
        return Err((
            is_abstract,
            "the test class has no class object".to_string(),
        ));
    };
    let Some(selector) = session.symbol(is_abstract) else {
        return Err((is_abstract, format!("the image has no #{is_abstract}")));
    };
    // Each send's time limit and step budget, a test's (`--timeout`, else the parallel
    // executor's scaled default, none under the reference executor; [`Limits`]).
    let limit = limits.timeout;
    let budget = Some(limits.budget);
    let deadline = || limit.map(|limit| Instant::now() + limit);
    let until = deadline();
    let process = session
        .interp
        .spawn_send(&mut session.heap, object, selector, &[])
        .map_err(|error| (is_abstract, format!("cannot start: {error}")))?;
    let cancel = process.cancel.handle();
    let pid = session
        .admit(process)
        .map_err(|error| (is_abstract, format!("cannot start: {error}")))?;
    let what = |sent: &str| format!("`{} {sent}`", class.name);
    let outcome = session.run_since(pid, pid, budget, until).0;
    let mut settle = |session: &mut Session, what: &str, outcome| {
        settled(session, pid, &cancel, what, outcome, limits, left)
    };
    let answer = settle(session, &what(is_abstract), Ok(outcome)).map_err(|e| (is_abstract, e))?;
    if answer == session.interp.true_object() {
        session.forget(pid);
        return Ok(None);
    }
    if answer != session.interp.false_object() {
        session.forget(pid);
        let answered = session.describe(answer);
        return Err((
            is_abstract,
            format!("{} answered {answered}, not a Boolean", what(is_abstract)),
        ));
    }
    let Some(object) = class_object(session) else {
        session.forget(pid);
        return Err((
            test_selectors,
            "the test class has no class object".to_string(),
        ));
    };
    let until = deadline();
    let outcome = session
        .send_since(pid, object, test_selectors, &[], budget, until)
        .map(|(outcome, _)| outcome);
    let mut selectors =
        settle(session, &what(test_selectors), outcome).map_err(|e| (test_selectors, e))?;
    if !session.interp.is_array(&session.heap, selectors) {
        let until = deadline();
        let outcome = session
            .send_since(pid, selectors, "asArray", &[], budget, until)
            .map(|(outcome, _)| outcome);
        selectors = settle(
            session,
            &format!("{} asArray", what(test_selectors)),
            outcome,
        )
        .map_err(|e| (test_selectors, e))?;
    }
    session.forget(pid);
    if !session.interp.is_array(&session.heap, selectors) {
        let answered = session.describe(selectors);
        return Err((
            test_selectors,
            format!(
                "{} answered {answered}, not a collection",
                what(test_selectors)
            ),
        ));
    }
    let view = ImageView::new(&session.heap)
        .map_err(|error| (test_selectors, format!("cannot read the answer: {error}")))?;
    let symbol = mt_core::layout::well_known_classes::SYMBOL;
    let mut names = BTreeSet::new();
    for element in view.slots(selectors) {
        match view.text(element) {
            Some(name)
                if session
                    .interp
                    .is_instance_of_well_known(&session.heap, element, symbol) =>
            {
                names.insert(name);
            }
            _ => {
                let held = session.describe(element);
                return Err((
                    test_selectors,
                    format!("{} holds {held}, not a Symbol", what(test_selectors)),
                ));
            }
        }
    }
    Ok(Some(names.into_iter().collect()))
}

/// The value the run of `pid` answered ([`Session::settled`]), or the report naming `what`; a
/// process that did not settle is cancelled with the children it started
/// ([`cancel_leftovers`]) and forgotten, and `left` counts those of them still live.
fn settled(
    session: &mut Session,
    pid: Pid,
    cancel: &AtomicBool,
    what: &str,
    outcome: Result<Outcome, mt_interp::VmError>,
    limits: &Limits,
    left: &mut usize,
) -> Result<Oop, String> {
    let report = match outcome {
        Ok(outcome) => match session.settled(what, pid, outcome) {
            Ok(value) => return Ok(value),
            Err(report) => report,
        },
        Err(error) => format!("cannot send {what}: {error}"),
    };
    if is_live(session, pid) {
        *left += cancel_leftovers(session, pid, cancel, limits).len();
    }
    session.forget(pid);
    Err(report)
}

/// Starts Level 0's predictor afresh before a test's seed (ADR-028 J.4 item 3, R.1; slice
/// WS-L2.3) under either form of the flag — `World::reset_level0_predictor`, what
/// `RuntimeDiagnostics resetLevelZeroPredictor` does —, so that no test or seed inherits an
/// earlier one's lessons, which since slice WS-L2.3 last until their method changes (C9.1's row
/// 3). With the flag off it does nothing: no worker consults the predictor. Answers whether it
/// reset.
fn reset_level0_predictor(world: &mt_interp::World) -> bool {
    if !world.level0() {
        return false;
    }
    world.reset_level0_predictor();
    true
}

/// Runs one test in a fresh process under `seed` with the run's `limits`. `outliving` is what
/// earlier tests left in this session — passing tests' actor turns, active or queued, one entry
/// per actor (slice WS-K79), and the processes a session that could not be replaced keeps —: a
/// failure at a limit while one of them is live, or naming one, is a knock-on suspect
/// ([`SeedResult::suspect`]; slice WS-K77).
fn run_test(
    session: &mut Session,
    test: &TestMethod,
    seed: u64,
    idle_since: &mut u64,
    limits: &Limits,
    outliving: &BTreeMap<u64, Outliving>,
) -> SeedResult {
    reset_level0_predictor(&session.interp.world);
    // `MANYTALK_LEDGER_WATCH`: name the test after which an endpoint record stays live (a
    // diagnostic for leak hunts; docs/maintain/development.md).
    let watched = std::env::var_os("MANYTALK_LEDGER_WATCH")
        .is_some()
        .then(|| session.interp.ledger.counts().endpoints);
    let once = run_test_once(session, test, limits, outliving);
    let status = once.status;
    // A test that left a script installed (it ended inside `runSchedule:during:` without the
    // ensure block running) must not constrain the next one; neither must a fault governor whose
    // `during:` block ended with the test's process.
    if session.sched.has_script() {
        session.sched.uninstall_script();
    }
    session.interp.clear_fault_scope();
    let orders = session.sched.take_completed_scripts();
    // The checkpoints belong to a failing entry, and to a test that completed a script: its pass
    // trace, which `tools/level0_diff.py --traces` compares flag on against off for the
    // single-process scripted tests (ADR-022 F.2, slice WS-D8.2; a single-seed run keeps it,
    // `aggregate`). The seed prefix is a failure's; a skip carries its plain reason
    // (`--require-soak` lists it).
    let checkpoints = if status.is_failing() || (status == Status::Passed && !orders.is_empty()) {
        session.sched.script_status().trace
    } else {
        Vec::new()
    };
    let message = if status.is_failing() {
        format!("[seed {seed}] {}", once.message)
    } else {
        once.message
    };
    // The test's `Transcript` output is a one-way send to the service actor (ADR-017 J): drain
    // the service now, after the trace was read, so the transcript section is complete and the
    // next test starts with an idle service (its turns pass checkpoints and could otherwise run
    // inside the next test's script or trace).
    let deadline = limits.timeout.map(|limit| Instant::now() + limit);
    let flush = session.drain_transcript(deadline);
    // The idle actors the test left behind are not closed (ADR-023 D.4; D47, question 6): a
    // collection reclaims those nothing reaches, as outside the runner, and an actor something
    // still reaches lives on. Once the tests since the runner's last collection have left
    // `retirement::ACTOR_BATCH` idle, unheld actors (counted by spawn serial), the runner collects
    // and retires their regions at once (ADR-018 G.3): fewer than that can never start a
    // retirement batch inside a later test by themselves, so a collection there reclaiming them
    // never changes the ledger's footprint (`RuntimeDiagnostics ledgerCounts`' regions) under that
    // test's before-and-after checks, which the close's reclaims between tests never did either.
    // Nothing below keeps an actor alive.
    let batch = usize::try_from(mt_interp::retirement::ACTOR_BATCH).unwrap_or(usize::MAX);
    if session.interp.ledger.collectable_actors_since(*idle_since) >= batch {
        session.collect();
        session.interp.retire_settled(true);
        *idle_since = session.interp.ledger.next_actor_serial();
    }
    // ADR-022 J row 8 (D40, question 8): the turns that outlived the seed, a report.
    let turns = once
        .pid
        .map_or_else(Vec::new, |pid| leftover_turns(session, pid, flush));
    // What the test began that still lives (slice WS-K77): its processes the cancellation did
    // not settle and, after a failure — a time-out on a service's turn the test asked for, the
    // size audit's F19 —, its leftover turns, active or queued, one entry per actor (slice
    // WS-K79). The runner ends them with the session.
    let mut left = once.left;
    if status.is_failing() {
        left.extend(turns.iter().map(LeftoverTurns::lived));
    }
    if let Some(before) = watched {
        let after = session.interp.ledger.counts();
        if after.endpoints > before {
            errln!(
                "ledger watch: {} [seed {seed}] left {} endpoint record(s) live (pending {}, ready {}, abandoned {})",
                test.name,
                after.endpoints - before,
                after.pending_endpoints,
                after.ready_endpoints,
                after.abandoned_endpoints
            );
        }
    }
    SeedResult {
        seed,
        status,
        message,
        orders,
        checkpoints,
        left,
        kept: None,
        turns,
        elapsed: once.elapsed,
        steps: once.steps,
        suspect: once.suspect,
        knock_on: None,
    }
}

/// The actor turns that outlived the seed of a test whose process was `test` (ADR-022 J row 8;
/// D40, question 8), one entry per actor: the turns it accepted after the test's process began —
/// their pids the larger, as every process the test caused to run is: a message's turn has its
/// pid from its acceptance on —, active or still queued, once the runner drained the `Transcript`
/// service. Read from the ledger's actor records (`ActorRecord::active` and `queue`) and named by
/// the actor's name, copied as text; counted, never a failure, and neither waited for nor
/// cancelled. Queued turns count since slice WS-K79: a passing test that ends while its actor's
/// init turn still runs leaves the turn of the message it sent queued behind it, and that turn
/// runs inside a later test as an active one would. However many wait, an actor's entry is one
/// (its span of pids and their count), so that a test that sends many messages to a slow actor
/// is named in one line.
///
/// The turn of the runner's own `Transcript flush`, sent by its process `flush`, is no turn of
/// the test (slice WS-WK). The parallel executor settles the reply before the turn's end, so the
/// turn may still be active here, and a flush that met its deadline may still be queued. It is
/// told by its message's sender (`actor_message::SENDER`), which no turn a test caused shares:
/// the flush's process is the runner's and sends this one message.
fn leftover_turns(session: &Session, test: Pid, flush: Option<Pid>) -> Vec<LeftoverTurns> {
    let ledger = &session.interp.ledger;
    let nil = session.interp.nil();
    let view = ImageView::new(&session.heap).ok();
    let outlived = |turn: &Queued| {
        turn.pid.0 > test.0
            && flush.is_none_or(|flush| {
                let sender = session.heap.slot(turn.message, actor_message::SENDER);
                sender.small_integer_value() != Some(flush.as_small())
            })
    };
    let mut turns = Vec::new();
    for aid in ledger.actor_ids() {
        ledger.with_actor(aid, |record| {
            let active = record
                .active
                .filter(|turn| outlived(turn))
                .map(|turn| turn.pid.0);
            let mut span = active.map(|pid| TurnSpan {
                aid,
                first: pid,
                last: pid,
                turns: 1,
            });
            for pid in record
                .queue
                .iter()
                .filter(|turn| outlived(turn))
                .map(|turn| turn.pid.0)
            {
                let span = span.get_or_insert(TurnSpan {
                    aid,
                    first: pid,
                    last: pid,
                    turns: 0,
                });
                span.first = span.first.min(pid);
                span.last = span.last.max(pid);
                span.turns += 1;
            }
            let Some(span) = span else {
                return;
            };
            let actor = view
                .as_ref()
                .filter(|_| record.name != nil)
                .and_then(|view| view.text(record.name))
                .map_or_else(
                    || "an unnamed actor".to_string(),
                    |name| format!("'{name}'"),
                );
            turns.push(LeftoverTurns {
                actor,
                spawned_by_test: record.spawner.0 >= test.0,
                active: active.is_some(),
                span,
            });
        });
    }
    turns
}

/// Whether the turns of `span` have not all ended (slice WS-K79): the actor's active turn or one
/// of its queued turns — which has its pid but no process yet — lies in the span. A gone actor's
/// span is not live. Reads one actor's record, and its queue only until a turn of the span.
fn span_is_live(session: &Session, span: TurnSpan) -> bool {
    let turns = span.first..=span.last;
    session
        .interp
        .ledger
        .with_actor(span.aid, |record| {
            record
                .active
                .iter()
                .chain(&record.queue)
                .any(|turn| turns.contains(&turn.pid.0))
        })
        .unwrap_or(false)
}

/// Whether `pid` is one of the turns of `span` not yet ended (slice WS-K79 and its review): the
/// actor's active turn or one of its queued turns has that pid. A pid in the span that is not the
/// actor's — another actor's turn, a process a test began, a service's process — is not one.
/// Reads one actor's record.
fn span_holds_turn(session: &Session, span: TurnSpan, pid: u64) -> bool {
    (span.first..=span.last).contains(&pid)
        && session
            .interp
            .ledger
            .with_actor(span.aid, |record| {
                record
                    .active
                    .iter()
                    .chain(&record.queue)
                    .any(|turn| turn.pid.0 == pid)
            })
            .unwrap_or(false)
}

/// Whether a process an earlier test left, `outlived` under `pid`, may still work (slice WS-K79):
/// live in the scheduler, or turns of an actor not all ended ([`span_is_live`]).
fn outliving_is_live(session: &Session, pid: u64, outlived: &Outliving) -> bool {
    is_live(session, Pid(pid))
        || outlived
            .turns
            .is_some_and(|span| span_is_live(session, span))
}

/// What one run of a test's process did ([`run_test_once`]).
struct Once {
    status: Status,
    message: String,
    /// What it began that its cancellation did not settle, by pid and as the report names it.
    left: Vec<Lived>,
    /// The pid its process had (none when it could not start).
    pid: Option<Pid>,
    /// Its wall time and the steps its step budget counted.
    elapsed: Duration,
    steps: u64,
    /// A process an earlier test left that was live when it failed.
    suspect: Option<Outliving>,
}

impl Once {
    /// A test that could not start, for `message`.
    fn unstarted(message: String) -> Once {
        Once {
            status: Status::Error,
            message,
            left: Vec::new(),
            pid: None,
            elapsed: Duration::ZERO,
            steps: 0,
            suspect: None,
        }
    }
}

/// Runs `test` once under `limits`: its outcome, what of it outlived the runner's cancellation
/// ([`cancel_leftovers`]), and, should its failure be a knock-on of a process of `outliving`, that
/// process ([`knock_on_suspect`]; slice WS-K77).
fn run_test_once(
    session: &mut Session,
    test: &TestMethod,
    limits: &Limits,
    outliving: &BTreeMap<u64, Outliving>,
) -> Once {
    let Some(selector_selector) = session.symbol("selector:") else {
        return Once::unstarted("the image has no #selector:".to_string());
    };
    let Some(selector) = session.symbol(&test.selector) else {
        return Once::unstarted("the selector is not interned".to_string());
    };
    let Some(class) = session
        .heap
        .classes()
        .get(test.class)
        .map(|record| record.class_object)
        .filter(|class| class.is_reference())
    else {
        return Once::unstarted("the test class has no class object".to_string());
    };
    session.reports.quiet.set(true);
    *session.reports.last.borrow_mut() = None;
    session.sched.clear_trace();
    let began = Instant::now();
    let deadline = limits.timeout.map(|limit| began + limit);
    let process =
        match session
            .interp
            .spawn_send(&mut session.heap, class, selector_selector, &[selector])
        {
            Ok(process) => process,
            Err(error) => return Once::unstarted(format!("cannot start: {error}")),
        };
    let cancel = process.cancel.handle();
    let pid = match session.admit(process) {
        Ok(pid) => pid,
        Err(error) => return Once::unstarted(format!("cannot start: {error}")),
    };
    let Ended {
        status,
        message,
        steps,
        at_limit,
    } = run_spawned(session, pid, deadline, limits);
    let elapsed = began.elapsed();
    // Turns an earlier test left queued are live too, and named only by their own pids (slice
    // WS-K79 and its review).
    let suspect = knock_on_suspect(
        status,
        &message,
        at_limit,
        outliving,
        |p, outlived| outliving_is_live(session, p, outlived),
        |span, p| span_holds_turn(session, span, p),
    );
    let still = cancel_leftovers(session, pid, &cancel, limits);
    let left = describe_processes(session, &still);
    // The test's process is not re-armed: forget it, so that a long run (a 1000-seed soak)
    // keeps nothing per finished test (ADR-011 A.2). A process that did not settle even when
    // cancelled stays where it is, until the runner replaces the session.
    session.forget(pid);
    Once {
        status,
        message,
        left,
        pid: Some(pid),
        elapsed,
        steps,
        suspect,
    }
}

/// The process an earlier test left that a failure is taken to be a knock-on of (slice WS-K77): one
/// of `outliving` the failure's message names (`process 42 running`; since slice WS-K79 one of an
/// actor's turns still active or queued, `turn` — [`span_holds_turn`] —, never another process
/// whose pid lies in their span: [`Outliving::holds`]), or, for a failure at a limit (`at_limit`:
/// the time limit, a deadlock, `SINCE_CAP`), the first of them that is live (`live`, by pid and
/// entry: [`outliving_is_live`]) — its work could have caused the failure. An assertion's failure
/// or an error that names none of them is the test's own, never run again, whatever lives beside
/// it: today's suite leaves a `SystemChangeNotifier` turn after nearly a hundred passing tests.
fn knock_on_suspect(
    status: Status,
    message: &str,
    at_limit: bool,
    outliving: &BTreeMap<u64, Outliving>,
    live: impl Fn(u64, &Outliving) -> bool,
    turn: impl Fn(TurnSpan, u64) -> bool,
) -> Option<Outliving> {
    if !status.is_failing() || outliving.is_empty() {
        return None;
    }
    let named = message
        .split("process ")
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u64>().ok()
        })
        .find_map(|pid| {
            outliving
                .iter()
                .find(|(key, outlived)| outlived.holds(**key, pid, &turn))
                .map(|(_, outlived)| outlived)
        });
    named.cloned().or_else(|| {
        at_limit
            .then(|| {
                outliving
                    .iter()
                    .find(|(p, outlived)| live(**p, outlived))
                    .map(|(_, outlived)| outlived.clone())
            })
            .flatten()
    })
}

/// Whether `pid` exists and has not settled.
fn is_live(session: &Session, pid: Pid) -> bool {
    session
        .sched
        .slot(pid)
        .is_some_and(|slot| slot.state() != mt_sched::SlotState::Terminal)
}

/// The processes `pids` as a report names them, by pid: `process 41 running`, `process 42
/// waiting on a semaphore`.
fn describe_processes(session: &Session, pids: &[Pid]) -> Vec<Lived> {
    if pids.is_empty() {
        return Vec::new();
    }
    let snapshot = session.sched.snapshot();
    pids.iter()
        .map(|pid| {
            let what = snapshot.iter().find(|p| p.pid == *pid).map_or_else(
                || format!("process {}", pid.0),
                |p| match p.wait_kind {
                    Some(kind) => format!("process {} {} on a {kind}", pid.0, p.state.name()),
                    None => format!("process {} {}", pid.0, p.state.name()),
                },
            );
            Lived {
                pid: pid.0,
                what,
                turns: None,
            }
        })
        .collect()
}

/// After a test whose process is `pid` (see the module documentation): records a cancellation
/// request in its process, when it did not settle (`cancel` is its request word), and in every live
/// child it began and every child those began, by their records' origin, however many of the
/// creators in between settled (`Ledger::request_cancel_descendants`; actor messages, and what
/// their turns began, are the actors' business: D40), the children of a test that settled included
/// (slice WS-K77), wakes them — each accepts the request at its next cancellation point and
/// unwinds, its `ensure:` blocks running — and runs them until they settled or the grace passed
/// ([`Limits::grace`]: the test's time limit once more). Quiet: what the unwinding reports belongs
/// to no test. Answers those still live. A settled test that left nothing live costs one load:
/// nothing is live at all (`Scheduler::live_count`).
fn cancel_leftovers(
    session: &mut Session,
    pid: Pid,
    cancel: &AtomicBool,
    limits: &Limits,
) -> Vec<Pid> {
    let own = is_live(session, pid);
    if !own && session.sched.live_count() == 0 {
        return Vec::new();
    }
    let mut pids = if own { vec![pid] } else { Vec::new() };
    if own {
        cancel.store(true, Ordering::Release);
    }
    pids.extend(session.interp.ledger.request_cancel_descendants(pid));
    if pids.is_empty() {
        return Vec::new();
    }
    let grace = Instant::now() + limits.grace;
    let quiet = session.reports.quiet.get();
    session.reports.quiet.set(true);
    for &p in &pids {
        session.sched.wake(p);
    }
    for &p in &pids {
        if is_live(session, p)
            && matches!(
                session
                    .run_since(p, pid, Some(limits.budget), Some(grace))
                    .0,
                Outcome::Timeout
            )
        {
            break;
        }
    }
    session.reports.quiet.set(quiet);
    pids.retain(|p| is_live(session, *p));
    pids
}

/// How a test's run ended, beside its status and message: the steps its step budget counted
/// for `runCase`, and whether it ended at a limit — the time limit, the step budget (or
/// `SINCE_CAP`) or a deadlock — which an earlier test's live process could have caused, where an
/// assertion or an error cannot (slice WS-K77: only such a failure, or one naming that process,
/// is a knock-on).
struct Ended {
    status: Status,
    message: String,
    steps: u64,
    at_limit: bool,
}

/// Whether `outcome` is the end at a limit an earlier process's work can cause ([`Ended`]): the
/// time limit, a deadlock, or the step budget's `SINCE_CAP` — every step counted, an earlier
/// process's too. The budget proper (`steps`, the test's own, reached `budget`) is the test's
/// own end: under the since-count no earlier process spends it.
fn at_limit(outcome: &Outcome, steps: u64, budget: u64) -> bool {
    match outcome {
        Outcome::Timeout | Outcome::Deadlock(_) => true,
        Outcome::Looped => steps < budget,
        _ => false,
    }
}

/// Runs `selector:` and then `runCase` in the test's process `pid` under `limits`, the step
/// budget counting the quanta of `pid` and of every process begun after it (slice WS-K77).
fn run_spawned(
    session: &mut Session,
    pid: Pid,
    deadline: Option<Instant>,
    limits: &Limits,
) -> Ended {
    let budget = Some(limits.budget);
    let case = match session.run_since(pid, pid, budget, deadline) {
        (Outcome::Step(Step::Done(case)), _) => case,
        (other, steps) => {
            return Ended {
                status: Status::Error,
                message: format!("selector: ended with {other:?}"),
                steps,
                at_limit: at_limit(&other, steps, limits.budget),
            };
        }
    };
    let outcome = session.send_since(pid, case, "runCase", &[], budget, deadline);
    session.reports.quiet.set(false);
    let (outcome, steps) = match outcome {
        Ok((outcome, steps)) => (Ok(outcome), steps),
        Err(error) => (Err(error), 0),
    };
    let ended_at_limit = outcome
        .as_ref()
        .is_ok_and(|outcome| at_limit(outcome, steps, limits.budget));
    let (status, message) = match outcome {
        Ok(Outcome::Step(Step::Done(_))) => (Status::Passed, String::new()),
        Ok(Outcome::Step(Step::Terminated(Termination::Unhandled(mt_process::Failed {
            exception,
            ..
        })))) => {
            if session.is_kind_of(exception, "TestSkipped") {
                let reason = session
                    .message_text(exception)
                    .unwrap_or_else(|| "skipped".to_string());
                (Status::Skipped, reason)
            } else if session.is_kind_of(exception, "TestFailure") {
                let message = session
                    .message_text(exception)
                    .unwrap_or_else(|| "test failure".to_string());
                (Status::Failed, message)
            } else {
                let report = session
                    .reports
                    .last
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| session.describe_exception(pid, exception));
                let report = match session.completed_first_line(pid, exception, &report) {
                    Some(first) => report.replacen(report.lines().next().unwrap_or(""), &first, 1),
                    None => report,
                };
                (Status::Error, report)
            }
        }
        Ok(Outcome::Step(Step::Terminated(Termination::Cancelled))) => {
            (Status::Error, "the process was cancelled".to_string())
        }
        Ok(Outcome::Step(Step::Error(error))) => {
            (Status::Error, format!("fatal interpreter error: {error}"))
        }
        Ok(Outcome::Looped) => (
            Status::Error,
            format!("step budget exhausted{}", limits.scaled_note()),
        ),
        Ok(Outcome::Deadlock(report)) => (Status::Error, report),
        Ok(Outcome::Timeout) => (
            Status::Error,
            format!(
                "timeout after {} s ({})",
                limits.timeout.map_or(0.0, |limit| limit.as_secs_f64()),
                live_processes(&session.sched)
            ),
        ),
        Ok(Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch)) => {
            unreachable!("the executor runs through these")
        }
        Err(error) => (Status::Error, format!("cannot send runCase: {error}")),
    };
    Ended {
        status,
        message,
        steps,
        at_limit: ended_at_limit,
    }
}

/// What the live processes are doing (the §31 diagnostic a timeout reports): `pid state[ wait]`
/// per process that is not terminal, and the remaining checkpoints of an installed script.
fn live_processes(sched: &mt_sched::Scheduler) -> String {
    let mut parts: Vec<String> = sched
        .snapshot()
        .into_iter()
        .filter(|p| p.state != mt_sched::SlotState::Terminal)
        .map(|p| match p.wait_kind {
            Some(kind) => format!("process {} {} on a {kind}", p.pid.0, p.state.name()),
            None => format!("process {} {}", p.pid.0, p.state.name()),
        })
        .collect();
    let status = sched.script_status();
    if status.installed && !status.complete {
        parts.push(format!(
            "script remaining #{}",
            status.remaining.join(", #")
        ));
    }
    if parts.is_empty() {
        "no live process".to_string()
    } else {
        parts.join("; ")
    }
}

/// The worst outcome of `runs` (all of one test), with the message of the first failing seed —
/// and its checkpoints; a passing single-seed run keeps the pass trace of the script it completed
/// (ADR-022 F.2, slice WS-D8.2), a passing soak none.
fn aggregate(name: &str, runs: &[SeedResult]) -> TestResult {
    let worst = runs
        .iter()
        .max_by_key(|r| r.status)
        .map_or(Status::Error, |r| r.status);
    let first_bad = runs
        .iter()
        .find(|r| r.status == worst && worst != Status::Passed);
    let failed_seeds: Vec<u64> = runs
        .iter()
        .filter(|r| r.status.is_failing())
        .map(|r| r.seed)
        .collect();
    let mut orders: Vec<String> = Vec::new();
    for run in runs {
        for order in &run.orders {
            if !orders.contains(order) {
                orders.push(order.clone());
            }
        }
    }
    let mut message = first_bad.map(|r| r.message.clone()).unwrap_or_default();
    let last_left = runs.last().filter(|r| !r.left.is_empty());
    if let Some(last) = last_left {
        let named: Vec<&str> = last.left.iter().map(|lived| lived.what.as_str()).collect();
        let session = match &last.kept {
            None => "the next tests ran in a fresh session".to_string(),
            Some(reason) => {
                format!("the session could not be replaced ({reason}), the run went on in it")
            }
        };
        message.push_str(&format!(
            "; after seed {} {} of what it began still lived when cancelled ({}): the remaining \
             seeds were not run and {session}",
            last.seed,
            last.left.iter().map(Lived::count).sum::<usize>(),
            named.join("; ")
        ));
    }
    let mut turn_actors: Vec<String> = Vec::new();
    for turn in runs.iter().flat_map(|r| &r.turns) {
        let label = turn.label();
        if turn_actors.len() < REPORTED_TURN_ACTORS && !turn_actors.contains(&label) {
            turn_actors.push(label);
        }
    }
    TestResult {
        left: last_left.map_or(0, |last| last.left.iter().map(Lived::count).sum()),
        knock_on: runs.iter().find_map(|r| r.knock_on.clone()),
        slowest: runs.iter().map(|r| r.elapsed).max().unwrap_or_default(),
        most_steps: runs.iter().map(|r| r.steps).max().unwrap_or_default(),
        name: name.to_owned(),
        status: worst,
        message,
        seeds_run: runs.len(),
        failed_seeds,
        orders,
        checkpoints: match (first_bad, runs) {
            (Some(bad), _) => bad.checkpoints.clone(),
            (None, [only]) if only.status == Status::Passed => only.checkpoints.clone(),
            (None, _) => Vec::new(),
        },
        duration: Duration::ZERO,
        turns: runs
            .iter()
            .flat_map(|r| &r.turns)
            .map(|t| t.span.turns)
            .sum(),
        spawned_turns: runs
            .iter()
            .flat_map(|r| &r.turns)
            .filter(|turn| turn.spawned_by_test)
            .map(|turn| turn.span.turns)
            .sum(),
        turn_seeds: runs
            .iter()
            .filter(|r| !r.turns.is_empty())
            .map(|r| r.seed)
            .collect(),
        turn_actors,
    }
}

/// Runs `seeds` of one test with `run`, stopping early (ADR-022 J row 8) when a seed left
/// processes the runner's cancellation did not settle, or when — a seed having run — the
/// test's seeds have used up `budget` by `elapsed`, the wall time since the test's first seed
/// began. Answers the seeds' results and whether the budget stopped them; a test whose last seed
/// ran past the budget completed its seeds and is not stopped.
fn run_seeds(
    seeds: &[u64],
    budget: Option<Duration>,
    elapsed: impl Fn() -> Duration,
    mut run: impl FnMut(u64) -> SeedResult,
) -> (Vec<SeedResult>, bool) {
    let mut runs: Vec<SeedResult> = Vec::with_capacity(seeds.len());
    for &seed in seeds {
        if let Some(budget) = budget
            && !runs.is_empty()
            && elapsed() >= budget
        {
            return (runs, true);
        }
        let result = run(seed);
        let stop = !result.left.is_empty();
        runs.push(result);
        if stop {
            break;
        }
    }
    (runs, false)
}

/// Fails `result` for its spent budget (ADR-022 J row 8): its seeds used `factor` times the
/// per-test limit `limit` before its last seed, `last_seed`, so its remaining seeds were not run.
/// The test is an error, as a timeout is; a failure it already had keeps its message, the budget's
/// note appended.
fn spend_budget(result: &mut TestResult, last_seed: u64, factor: u32, limit: Duration) {
    let note = format!(
        "the test's budget is spent: its {} seed(s) took {:.1} s, past {factor} times the \
         per-test limit of {} s (--test-budget {factor}); the remaining seeds were not run",
        result.seeds_run,
        result.duration.as_secs_f64(),
        limit.as_secs_f64()
    );
    result.message = if result.status.is_failing() {
        format!("{}; {note}", result.message)
    } else {
        format!("[seed {last_seed}] {note}")
    };
    result.status = Status::Error;
}

/// `status` with the first line of `message` as a test's line shows it: `ok`, `skipped: reason`,
/// `FAIL: message` or `ERROR: message`.
fn outcome_text(status: Status, message: &str) -> String {
    let first = message.lines().next().unwrap_or("");
    match status {
        Status::Passed => "ok".to_string(),
        Status::Skipped => format!("skipped: {first}"),
        Status::Failed => format!("FAIL: {first}"),
        Status::Error => format!("ERROR: {first}"),
    }
}

/// The line `manytalk test` prints for `result`: `Package.Class>>selector ... ok`, `skipped:
/// reason`, `FAIL: message` or `ERROR: message` (the message's first line), and in a soak the seeds
/// run and the test's wall time over them, `[1000 seeds, 12.345 s]` (ADR-022 J row 8); a
/// knock-on's rerun names the first run and what it ran beside (slice WS-K77), `[a knock-on
/// beside an active turn of 'PackageManager' (process 77) left by P.C>>testX, rerun in a fresh
/// session; first run ERROR: …]`.
fn result_line(result: &TestResult, soak: bool) -> String {
    let outcome = outcome_text(result.status, &result.message);
    let line = if soak {
        format!(
            "{} ... {outcome} [{} seeds, {:.3} s]",
            result.name,
            result.seeds_run,
            result.duration.as_secs_f64()
        )
    } else {
        format!("{} ... {outcome}", result.name)
    };
    match &result.knock_on {
        None => line,
        Some(knock) => format!(
            "{line} [a knock-on beside {} left by {}, rerun in a fresh session; first run {}]",
            knock.of.what,
            knock.of.test,
            outcome_text(knock.status, &knock.message)
        ),
    }
}

/// The summary's report of the run's fresh sessions and knock-ons (slice WS-K77; the size
/// audit's F19): nothing when the run kept its session, else a line per replacement — after
/// which test and seed, and what still lived — and per knock-on, both of its runs.
fn session_report(renewals: &[Renewal], results: &[TestResult]) -> Vec<String> {
    let mut lines = Vec::new();
    if !renewals.is_empty() {
        lines.push(format!(
            "fresh sessions: {} — what a test began outlived its cancellation, so the next tests \
             ran in a session opened afresh from the image:",
            renewals.len()
        ));
        for renewal in renewals {
            let kept = match &renewal.kept {
                None => String::new(),
                Some(reason) => {
                    format!(" — not replaced ({reason}), the run went on in the same session")
                }
            };
            lines.push(format!(
                "  after {}: {}{kept}",
                renewal.after,
                renewal.left.join("; ")
            ));
        }
    }
    let knocks: Vec<&TestResult> = results.iter().filter(|r| r.knock_on.is_some()).collect();
    if !knocks.is_empty() {
        lines.push(format!(
            "knock-ons: {} test(s) failed while a process an earlier test left lived, and ran once \
             more in a fresh session:",
            knocks.len()
        ));
        for result in knocks {
            if let Some(knock) = &result.knock_on {
                lines.push(format!(
                    "  {}: first run {}, beside {} left by {}; rerun {}",
                    result.name,
                    outcome_text(knock.status, &knock.message),
                    knock.of.what,
                    knock.of.test,
                    outcome_text(result.status, &result.message)
                ));
            }
        }
    }
    lines
}

/// The summary's report of the tests that passed only within limits scaled for the image (slice
/// WS-K77; the coordinator's safeguard): those whose slowest seed took longer than the unscaled
/// time limit or whose budget counted more than the unscaled step budget, with their time and
/// steps — a report, never a failure, so that a walk whose cost grows faster than the image still
/// shows. Nothing at scale 1.
fn slow_report(limits: &Limits, results: &[TestResult]) -> Vec<String> {
    let slow: Vec<&TestResult> = results
        .iter()
        .filter(|r| r.status == Status::Passed && limits.past_unscaled(r.slowest, r.most_steps))
        .collect();
    if slow.is_empty() {
        return Vec::new();
    }
    let unscaled = match limits.unscaled_timeout {
        Some(limit) => format!(
            "{} s or {} steps",
            limit.as_secs_f64(),
            limits.unscaled_budget
        ),
        None => format!("{} steps", limits.unscaled_budget),
    };
    let mut lines = vec![format!(
        "slow at size: {} test(s) passed only within the limits scaled ×{:.1} for the image's {} \
         classes and {} methods, past the unscaled {unscaled} — a report, not a failure:",
        slow.len(),
        limits.scale,
        limits.classes,
        limits.methods
    )];
    for result in slow {
        lines.push(format!(
            "  {}: {:.3} s, {} steps",
            result.name,
            result.slowest.as_secs_f64(),
            result.most_steps
        ));
    }
    lines
}

/// The summary's report of the turns that outlived their tests (ADR-022 J row 8; D40, question
/// 8: a report, never a failure): nothing when no test left one, else a line with the totals —
/// how many of the turns were of actors the tests spawned, the rest an image service's or an
/// earlier test's actor's serving them — and one line per test naming its turns' seeds and actors.
fn leftover_report(results: &[TestResult]) -> Vec<String> {
    let reported: Vec<&TestResult> = results.iter().filter(|r| r.turns > 0).collect();
    if reported.is_empty() {
        return Vec::new();
    }
    let total: usize = reported.iter().map(|r| r.turns).sum();
    let spawned: usize = reported.iter().map(|r| r.spawned_turns).sum();
    let mut lines = vec![format!(
        "leftover turns: {total} actor turn(s) outlived the seed of their test, {spawned} of them \
         of actors the test spawned, after {} test(s) — a report, not a failure:",
        reported.len()
    )];
    for result in reported {
        let seeds: Vec<String> = result
            .turn_seeds
            .iter()
            .take(REPORTED_TURN_SEEDS)
            .map(u64::to_string)
            .collect();
        let more = match result.turn_seeds.len().saturating_sub(REPORTED_TURN_SEEDS) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        lines.push(format!(
            "  {}: {} turn(s) after seed(s) {}{more} ({})",
            result.name,
            result.turns,
            seeds.join(", "),
            result.turn_actors.join("; ")
        ));
    }
    lines
}

/// `seconds` since the Unix epoch as `YYYY-MM-DDThh:mm:ssZ`.
pub fn iso8601(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// A JSON string literal.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A JSON array of string literals.
fn json_strings(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| json_string(s)).collect();
    format!("[{}]", inner.join(", "))
}

/// The version-1 results document of `docs/maintain/conformance.md` with the M2 additions.
fn results_json(
    image: &str,
    started: &str,
    duration_ms: u128,
    options: &RuntimeOptions,
    limits: &Limits,
    results: &[TestResult],
    low_space: Option<(u64, u64)>,
) -> String {
    let mut out = String::new();
    out.push_str("{\n  \"version\": 1,\n  \"run\": {\n");
    // ADR-032 E.11.4 part 1 (slice WS-LS1): the run's low-space episodes and entries into
    // critical, when the caller read them.
    if let Some((episodes, criticals)) = low_space {
        out.push_str(&format!(
            "    \"low_space\": {{\"episodes\": {episodes}, \"criticals\": {criticals}}},\n"
        ));
    }
    out.push_str("    \"tool\": \"manytalk test --coverage\",\n");
    out.push_str(&format!(
        "    \"manytalk\": {},\n",
        json_string(env!("CARGO_PKG_VERSION"))
    ));
    out.push_str(&format!("    \"image\": {},\n", json_string(image)));
    out.push_str(&format!(
        "    \"mode\": {},\n",
        json_string(options.mode_name())
    ));
    match options.seeds {
        Some((a, b)) => out.push_str(&format!("    \"seeds\": \"{a}..{b}\",\n")),
        None => out.push_str(&format!("    \"seed\": {},\n", options.seed)),
    }
    out.push_str("    \"schedules\": true,\n");
    out.push_str(&format!("    \"started\": {},\n", json_string(started)));
    // Slice WS-K77: the limits' scale, when the image made it larger than 1.
    if limits.scaled() {
        out.push_str(&format!("    \"limits_scale\": {:.1},\n", limits.scale));
    }
    out.push_str(&format!("    \"duration_ms\": {duration_ms}\n"));
    out.push_str("  },\n  \"results\": [\n");
    for (i, result) in results.iter().enumerate() {
        out.push_str("    {\"test\": ");
        out.push_str(&json_string(&result.name));
        out.push_str(", \"status\": ");
        out.push_str(&json_string(result.status.label()));
        if result.status != Status::Passed {
            out.push_str(", \"message\": ");
            out.push_str(&json_string(&result.message));
        }
        match options.seeds {
            Some(_) => {
                out.push_str(&format!(", \"seeds_run\": {}", result.seeds_run));
                let shown: Vec<String> = result
                    .failed_seeds
                    .iter()
                    .take(10)
                    .map(u64::to_string)
                    .collect();
                out.push_str(&format!(", \"failed_seeds\": [{}]", shown.join(", ")));
            }
            None => out.push_str(&format!(", \"seed\": {}", options.seed)),
        }
        out.push_str(", \"orders\": ");
        out.push_str(&json_strings(&result.orders));
        // A failing entry's trace, or a passing single-seed scripted test's (slice WS-D8.2).
        if !result.checkpoints.is_empty() {
            out.push_str(", \"checkpoints\": ");
            out.push_str(&json_strings(&result.checkpoints));
        }
        // ADR-022 J row 8: the test's wall time over its seeds, and the turns that outlived them.
        out.push_str(&format!(
            ", \"duration_ms\": {}",
            result.duration.as_millis()
        ));
        if result.turns > 0 {
            out.push_str(&format!(", \"leftover_turns\": {}", result.turns));
        }
        // Slice WS-K77: what outlived the test's cancellation (the session ended with it), a
        // knock-on's first run, and a pass only within the scaled limits.
        if result.left > 0 {
            out.push_str(&format!(", \"leftovers\": {}", result.left));
        }
        if let Some(knock) = &result.knock_on {
            out.push_str(&format!(
                ", \"knock_on_of\": {}, \"knock_on_process\": {}, \"knock_on_status\": {}, \
                 \"knock_on_message\": {}",
                json_string(&knock.of.test),
                json_string(&knock.of.what),
                json_string(knock.status.label()),
                json_string(&knock.message)
            ));
        }
        if result.status == Status::Passed
            && limits.past_unscaled(result.slowest, result.most_steps)
        {
            out.push_str(&format!(
                ", \"slow_at_size\": true, \"steps\": {}",
                result.most_steps
            ));
        }
        out.push('}');
        out.push_str(if i + 1 < results.len() { ",\n" } else { "\n" });
    }
    out.push_str("  ]\n}\n");
    out
}

/// A replacement of the run's session (slice WS-K77), for the summary's report.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Renewal {
    /// After what: `Package.Class>>selector [seed N]`, a knock-on's first run, or the selection.
    after: String,
    /// What still lived, as the report names it.
    left: Vec<String>,
    /// Why the session could not be replaced, when it could not.
    kept: Option<String>,
}

/// The run's session and what the runner keeps across its replacements (slice WS-K77; the size
/// audit's F19): the image a fresh session is opened from (with the session's options), the
/// limits, what earlier tests left in the session (their actor turns, active or queued, and the
/// processes a session that could not be replaced keeps), the transcripts of the sessions replaced
/// and the replacements made.
struct Runner<'a> {
    session: Session,
    image: &'a Path,
    limits: Limits,
    /// The spawn serial from which the runner counts the idle actors the tests leave, until it
    /// collects (`run_test`; ADR-023 D.4).
    idle_since: u64,
    /// What earlier tests left in this session, by pid: passing tests' actor turns, active or
    /// queued, one entry per actor, keyed by its first turn's pid and live while one of its turns
    /// is (ADR-022 J row 8; D40, question 8; slice WS-K79), and what a session that could not be
    /// replaced keeps.
    outliving: BTreeMap<u64, Outliving>,
    /// The transcripts of the sessions replaced, in order.
    transcript: Vec<u8>,
    renewals: Vec<Renewal>,
    watch: watch::Watch,
}

impl Runner<'_> {
    /// Replaces the session by one opened afresh from the same image with the same options: the
    /// old one's pool workers are stopped and joined first, so that the fresh session's start
    /// (its collector's count-up, D107) finds the machine as the first one found it; its
    /// transcript is kept, and once the fresh one is open it is dropped, its processes with it —
    /// ended without unwinding, as at the end of a run. `Err` with the reason when the image
    /// cannot be opened again; the run then goes on in the old session, its pool's workers
    /// stopped.
    fn renew(&mut self) -> Result<(), String> {
        let options = self.session.options.clone();
        self.session.stop_workers();
        self.transcript
            .append(&mut self.session.reports.transcript.borrow_mut());
        let fresh = Session::open_with(self.image, false, &options).map_err(|e| e.to_string())?;
        // ADR-T01 F row H5: the fresh session is granted the run's scratch
        // data directory, as the one it replaces was; the files the run's tests left stay there.
        let data_root = self.session.settings.data_root.borrow().clone();
        *fresh.settings.data_root.borrow_mut() = data_root;
        // And its scratch key directories (F row H8).
        let trust = self.session.settings.trust.borrow().clone();
        *fresh.settings.trust.borrow_mut() = trust;
        drop(std::mem::replace(&mut self.session, fresh));
        self.idle_since = self.session.interp.ledger.next_actor_serial();
        self.outliving.clear();
        Ok(())
    }

    /// Replaces the session after `after` because of `left` (what still lived), and records the
    /// replacement; when the session cannot be replaced, `left` stays in `outliving` under `test`'s
    /// name, so that a later failure at a limit beside it, or naming it, is a knock-on. Answers why
    /// it was kept, if it was.
    fn renew_after(&mut self, after: String, test: &str, left: &[Lived]) -> Option<String> {
        let kept = self.renew().err();
        if kept.is_some() {
            for lived in left {
                self.outliving.insert(
                    lived.pid,
                    Outliving {
                        test: test.to_string(),
                        what: lived.what.clone(),
                        turns: lived.turns,
                    },
                );
            }
        }
        self.renewals.push(Renewal {
            after,
            left: left.iter().map(|lived| lived.what.clone()).collect(),
            kept: kept.clone(),
        });
        kept
    }

    /// Runs one seed of `test` (slice WS-K77): a knock-on ([`knock_on_suspect`]: a failure at a
    /// limit while a process an earlier test left lives, or naming one) has the session replaced
    /// and the seed run once more — the rerun's result the seed's, the first run's kept in
    /// [`SeedResult::knock_on`] —; what the seed left still live ends with the session; a passing
    /// test's leftover turns, active or queued, are kept as `outliving` while they live
    /// ([`outliving_is_live`]; slice WS-K79).
    fn run_seed(&mut self, test: &TestMethod, seed: u64) -> SeedResult {
        // Until the session is replaced, if it is: that waits for its workers.
        let mut _watched = self.watch_over(test);
        self.session.reseed(seed);
        let mut result = self.run_test(test, seed);
        if let Some(of) = result.suspect.take() {
            let after = format!("the first run of {} [seed {seed}], a knock-on", test.name);
            let mut left = vec![Lived {
                pid: 0,
                what: format!("{} left by {}", of.what, of.test),
                turns: None,
            }];
            left.extend(result.left.iter().cloned());
            match self.renew_after(after, &of.test, &left) {
                None => {
                    let first = result;
                    _watched = self.watch_over(test);
                    self.session.reseed(seed);
                    result = self.run_test(test, seed);
                    result.knock_on = Some(KnockOn {
                        of,
                        status: first.status,
                        message: first.message,
                    });
                }
                Some(reason) => {
                    result.message.push_str(&format!(
                        "; it failed beside {} left by {}, and the session could not be replaced \
                         to run it again ({reason})",
                        of.what, of.test
                    ));
                    result.left.clear();
                }
            }
        }
        if result.left.is_empty() {
            let session = &self.session;
            // A turn still queued has no process yet, and lives all the same (slice WS-K79).
            self.outliving
                .retain(|pid, outlived| outliving_is_live(session, *pid, outlived));
            for lived in result.turns.iter().map(LeftoverTurns::lived) {
                self.outliving.insert(
                    lived.pid,
                    Outliving {
                        test: test.name.clone(),
                        what: lived.what,
                        turns: lived.turns,
                    },
                );
            }
        } else {
            let after = format!("{} [seed {seed}]", test.name);
            let left = result.left.clone();
            result.kept = self.renew_after(after, &test.name, &left);
        }
        result
    }

    /// The watch over `test` from now on.
    fn watch_over(&mut self, test: &TestMethod) -> watch::Watched {
        self.watch.over(
            watch::Of::Test(&test.name),
            self.limits.timeout,
            &self.session.sched,
            self.session.heap.shared(),
        )
    }

    /// The Transcript's last text, and then no worker of the session any more but this one, watched over,
    /// since a test may have left a worker in an operation that doesn't come back.
    fn finish<T>(&mut self, step: impl FnOnce(&mut Session) -> T) -> T {
        let _watched = self.watch.over(
            watch::Of::TheEnd,
            self.limits.timeout,
            &self.session.sched,
            self.session.heap.shared(),
        );
        step(&mut self.session)
    }

    /// [`run_test`] in the current session.
    fn run_test(&mut self, test: &TestMethod, seed: u64) -> SeedResult {
        run_test(
            &mut self.session,
            test,
            seed,
            &mut self.idle_since,
            &self.limits,
            &self.outliving,
        )
    }
}

impl Runner<'_> {
    /// Runs `test` over `seeds` in the run's session (ADR-022 J row 8's budget, `budget`, of the
    /// per-test limit times `factor`) and answers its aggregate: a class's failed selection runs
    /// no seed and is the error (slice WS-K64).
    fn run_one(
        &mut self,
        test: &TestMethod,
        seeds: &[u64],
        budget: Option<Duration>,
        factor: u32,
    ) -> TestResult {
        let began = Instant::now();
        let (runs, spent) = match test.unselectable {
            // The class's selection failed (slice WS-K64): no seed runs, the entry is the error.
            Some(_) => (Vec::new(), false),
            None => run_seeds(
                seeds,
                budget,
                || began.elapsed(),
                |seed| self.run_seed(test, seed),
            ),
        };
        let mut result = aggregate(&test.name, &runs);
        if let Some(message) = &test.unselectable {
            result.message = message.clone();
        }
        result.duration = began.elapsed();
        if spent && let (Some(last), Some(limit)) = (runs.last(), self.limits.timeout) {
            spend_budget(&mut result, last.seed, factor, limit);
        }
        result
    }
}

/// The run's results as they come, each test's line printed as it is recorded, and their counts.
#[derive(Default)]
struct Tally {
    results: Vec<TestResult>,
    passed: usize,
    failed: usize,
    errors: usize,
    skipped: usize,
}

impl Tally {
    /// Counts `result`, prints its line (a soak's with its seeds and wall time) and keeps it.
    fn record(&mut self, result: TestResult, soak: bool) {
        match result.status {
            Status::Passed => self.passed += 1,
            Status::Skipped => self.skipped += 1,
            Status::Failed => self.failed += 1,
            Status::Error => self.errors += 1,
        }
        outln!("{}", result_line(&result, soak));
        self.results.push(result);
    }
}

/// Runs the command.
pub fn run(args: &TestArgs) -> ExitCode {
    // Slice WS-K86: one of the sessions of a parent's `--jobs`, started with its share of the
    // parent's selection.
    if let Some(shard) = jobs::shard_number() {
        return jobs::child(args, shard);
    }
    if args.coverage && args.output.is_none() {
        errln!("manytalk test: --coverage needs -o <results.json>");
        return ExitCode::from(2);
    }
    let project = match crate::project::resolve(&args.project) {
        Ok(project) => project,
        Err(message) => {
            errln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    let image = match project.as_ref().map_or_else(
        || ensure_image(args.image.as_deref(), "test"),
        |project| crate::project::build_for(project, "test"),
    ) {
        Ok(image) => image,
        Err(message) => {
            errln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    // ADR-T01 F row H5: the run's scratch data directory, made before the session so that it is
    // removed after it, once no process of the run can reach it any more.
    let scratch = match crate::host::ScratchData::create() {
        Ok(scratch) => scratch,
        Err(message) => {
            errln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    let mut session = match Session::open_with(&image, false, &args.runtime) {
        Ok(session) => session,
        Err(error) => {
            errln!("manytalk test: {error}");
            return error.exit_code();
        }
    };
    scratch.grant(&session.settings);
    session.warn_if_pre_boot("test");
    // Slice WS-K77 (the size audit's F10): the per-test limits, in proportion to the image.
    let limits = Limits::of(&session, &args.runtime, true);
    let started_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let clock = Instant::now();
    // ADR-035 B (slice WS-AP1): under a project the application's tests, those of the packages
    // under its sources root; the kernel's are the release's. Since slice WS-K64 the selection
    // applies both filters, so that it asks no class whose tests the run would not keep, and
    // keeps an asked class's error entry.
    let keep = Keep {
        application: project.as_ref().map(|p| p.application.as_slice()),
        packages: package_names(&session),
        filters: &args.filters,
    };
    let mut selection_left = 0;
    let tests: Vec<TestMethod> = test_methods(&mut session, &keep, &limits, &mut selection_left);
    if tests.is_empty() {
        // A project that has no test class yet, as `manytalk new` makes it, is run like any other: 0
        // tests and no failure. A filter that keeps none is a mistake.
        if project.is_none() || !args.filters.is_empty() {
            errln!("manytalk test: no test matches");
            return ExitCode::from(1);
        }
        errln!(
            "manytalk test: the project has no test yet: a test is a method whose name begins with `test`, in a class below TestCase"
        );
    }
    let seeds: Vec<u64> = args.runtime.seed_range().collect();
    let soak = args.runtime.seeds.is_some();
    // ADR-022 J row 8: a soak's per-test budget, `--test-budget` times the per-test limit.
    let budget = limits.test_budget(&args.runtime);
    let mut runner = Runner {
        idle_since: session.interp.ledger.next_actor_serial(),
        session,
        image: &image,
        limits,
        outliving: BTreeMap::new(),
        transcript: Vec::new(),
        renewals: Vec::new(),
        watch: watch::Watch::new(args.output.clone().filter(|_| args.coverage)),
    };
    // Slice WS-K77: what a class's selection left running never reaches the first test.
    if selection_left > 0 {
        let left = [Lived {
            pid: 0,
            what: format!("{selection_left} process(es)"),
            turns: None,
        }];
        let _watched = runner.watch.over(
            watch::Of::Test("the selection of the tests"),
            limits.timeout,
            &runner.session.sched,
            runner.session.heap.shared(),
        );
        runner.renew_after("the selection of the test classes".to_string(), "", &left);
    }
    let mut tally = Tally::default();
    // Slice WS-K86: under `--jobs` above 1 the tests that declare `<runsAlone>` run here first,
    // the others in sessions side by side, each a process of its own; one job runs every test
    // here, in name order, as before the option.
    let sharded = if args.jobs > 1 {
        let run = jobs::Run {
            args,
            image: &image,
            seeds: &seeds,
            budget,
            soak,
        };
        match run.tests(&mut runner, &tests, &mut tally) {
            Ok(sharded) => Some(sharded),
            Err(code) => return code,
        }
    } else {
        for test in &tests {
            let result = runner.run_one(test, &seeds, budget, args.runtime.test_budget);
            tally.record(result, soak);
        }
        None
    };
    let Tally {
        mut results,
        passed,
        failed,
        errors,
        skipped,
    } = tally;
    let limit = runner.limits.timeout;
    runner.finish(|session| session.drain_transcript(limit.map(|limit| Instant::now() + limit)));
    let session = &mut runner.session;
    // The transcripts of the sessions the run replaced come first (slice WS-K77); under `--jobs`
    // the sessions side by side follow this one's, in the order of their shares (slice WS-K86).
    runner
        .transcript
        .extend_from_slice(&session.reports.transcript.borrow());
    if let Some(sharded) = &sharded {
        runner.transcript.extend_from_slice(&sharded.transcript);
    }
    if !runner.transcript.is_empty() {
        outln!("transcript:");
        outln!("{}", String::from_utf8_lossy(&runner.transcript).trim_end());
    }
    // The default pool's workers, and a secondary pool's apart (`--secondary-pool N` adds
    // worker threads of its own, ADR-011 H.1).
    let workers = match session.sched.worker_threads() - session.sched.workers() {
        0 => format!("{} workers", session.sched.workers()),
        secondary => format!(
            "{} workers + {secondary} in the secondary pool",
            session.sched.workers()
        ),
    };
    let seeds_summary = match (args.runtime.is_parallel(), args.runtime.seeds) {
        (true, Some((a, b))) => format!(", parallel, {workers}, seeds {a}..{b}"),
        (true, None) => format!(", parallel, {workers}"),
        (false, Some((a, b))) => format!(", seeds {a}..{b}"),
        (false, None) => format!(", seed {}", args.runtime.seed),
    };
    // Slice WS-K77: a scale above 1 is stated.
    let scale_summary = if runner.limits.scaled() {
        format!(
            ", limits ×{:.1} for {} classes and {} methods",
            runner.limits.scale, runner.limits.classes, runner.limits.methods
        )
    } else {
        String::new()
    };
    // Slice WS-K86: the sessions side by side.
    let jobs_summary = sharded
        .as_ref()
        .map_or_else(String::new, |sharded| sharded.summary(args.jobs));
    outln!(
        "{} tests: {passed} passed, {failed} failed, {errors} errors, {skipped} skipped ({:.3} s{seeds_summary}{scale_summary}{jobs_summary})",
        tests.len(),
        clock.elapsed().as_secs_f64()
    );
    let mut renewals = std::mem::take(&mut runner.renewals);
    if let Some(sharded) = &sharded {
        renewals.extend(sharded.renewals.iter().cloned());
    }
    for line in leftover_report(&results)
        .into_iter()
        .chain(session_report(&renewals, &results))
        .chain(slow_report(&runner.limits, &results))
        .chain(
            sharded
                .iter()
                .flat_map(|sharded| sharded.broken.iter().cloned()),
        )
    {
        outln!("{line}");
    }
    // `MANYTALK_LEDGER_WATCH`: the actor table's slots over the run — a freed slot is reused
    // before a new one is made (ADR-017 A.2 as amended), so they are the most actor records that
    // existed at once (or the slots the image's marks restored, if more) — beside the records that
    // exist now; with the runner's close gone, collections bound them (ADR-023 D.4).
    if std::env::var_os("MANYTALK_LEDGER_WATCH").is_some() {
        errln!(
            "ledger watch: at most {} actor record(s) at once over the run (the actor table's slots), {} exist now",
            session.interp.ledger.actor_slot_marks().len(),
            session.interp.ledger.actor_count()
        );
    }
    runner.finish(Session::stop_workers);
    let session = &runner.session;
    // A session of `--jobs` that ended before it reported its share ends the run with its status,
    // and with no results file, as a crash of a run in one session writes none (slice WS-K86).
    if let Some(status) = sharded.as_ref().and_then(|sharded| sharded.exit) {
        return ExitCode::from(status);
    }
    if sharded.is_some() {
        // The results in the order of their names, the selection's, as one session lists them.
        results.sort_by(|a, b| a.name.cmp(&b.name));
    }
    if let Some(output) = &args.output
        && args.coverage
    {
        // ADR-032 E.11.4 part 1 (slice WS-LS1): the run's low-space episodes and entries into
        // critical, the session's heap's (a `--jobs` run's shards report theirs on standard error).
        let low = session.heap.low_space();
        let json = results_json(
            &image.display().to_string(),
            &iso8601(started_at),
            clock.elapsed().as_millis(),
            &args.runtime,
            &runner.limits,
            &results,
            Some((low.episodes, low.criticals)),
        );
        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            errln!("manytalk test: cannot create {}: {error}", parent.display());
            return ExitCode::from(1);
        }
        if let Err(error) = std::fs::write(output, json) {
            errln!("manytalk test: cannot write {}: {error}", output.display());
            return ExitCode::from(1);
        }
        outln!("results written to {}", output.display());
    }
    if failed + errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_predictor_is_reset_before_a_seed_under_either_form_of_the_flag_only() {
        // ADR-028 J.4 item 3, R.1 (slice WS-L2.3; the integrator's ruling): without the flag the
        // runner's reset does nothing — the shared table's generation stays —; under `--level0`
        // and `--level0=broad` it moves the generation, which every worker's predictor compares
        // at its next quantum under Level 0.
        let world = mt_interp::World::new();
        let generation = world.level0_lessons().generation();
        assert!(!reset_level0_predictor(&world));
        assert_eq!(
            world.level0_lessons().generation(),
            generation,
            "the flag off"
        );
        for (n, form) in [
            mt_interp::Level0Form::Restricted,
            mt_interp::Level0Form::Broad,
        ]
        .into_iter()
        .enumerate()
        {
            world.set_level0_form(form);
            assert!(reset_level0_predictor(&world), "{form:?}");
            assert_eq!(
                world.level0_lessons().generation(),
                generation + n as u64 + 1
            );
        }
    }

    #[test]
    fn timestamps_are_iso_8601_utc() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_792_229_400), "2026-10-17T09:30:00Z");
    }

    fn result(name: &str, status: Status, message: &str) -> TestResult {
        TestResult {
            left: 0,
            knock_on: None,
            slowest: Duration::ZERO,
            most_steps: 0,
            name: name.into(),
            status,
            message: message.into(),
            seeds_run: 1,
            failed_seeds: if status == Status::Passed {
                vec![]
            } else {
                vec![1]
            },
            orders: vec![],
            checkpoints: vec![],
            duration: Duration::ZERO,
            turns: 0,
            spawned_turns: 0,
            turn_seeds: vec![],
            turn_actors: vec![],
        }
    }

    /// A seed's result with no orders, checkpoints, leftovers or turns.
    fn seed_result(seed: u64, status: Status, message: &str) -> SeedResult {
        SeedResult {
            seed,
            status,
            message: message.into(),
            orders: vec![],
            checkpoints: vec![],
            left: vec![],
            kept: None,
            turns: vec![],
            elapsed: Duration::ZERO,
            steps: 0,
            suspect: None,
            knock_on: None,
        }
    }

    /// The limits of the default options for an image of today's size (scale 1).
    fn unscaled() -> Limits {
        Limits::new(&RuntimeOptions::default(), 656, 9_884)
    }

    /// An actor's active turn `pid` left by a test.
    fn turn(pid: u64, actor: &str, spawned_by_test: bool) -> LeftoverTurns {
        LeftoverTurns {
            actor: actor.into(),
            spawned_by_test,
            active: true,
            span: TurnSpan {
                aid: ActorId::new(1, 0),
                first: pid,
                last: pid,
                turns: 1,
            },
        }
    }

    #[test]
    fn json_strings_are_escaped_and_the_run_names_its_seed() {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(json_string("\u{1}"), "\"\\u0001\"");
        assert_eq!(json_strings(&["a".into(), "b".into()]), "[\"a\", \"b\"]");
        let mut failing = result("P.C>>testB", Status::Failed, "[seed 1] boom");
        failing.orders = vec!["aThenB".into()];
        failing.checkpoints = vec!["a".into(), "b".into()];
        failing.duration = Duration::from_micros(2_750);
        let doc = results_json(
            "k.mtimage",
            "2026-10-17T09:30:00Z",
            12,
            &RuntimeOptions::default(),
            &unscaled(),
            &[result("P.C>>testA", Status::Passed, ""), failing],
            None,
        );
        assert!(doc.contains("\"version\": 1"));
        assert!(doc.contains("\"mode\": \"reference\""));
        assert!(doc.contains("\"seed\": 1,\n"));
        assert!(doc.contains("\"schedules\": true"));
        assert!(
            doc.contains(
                "{\"test\": \"P.C>>testA\", \"status\": \"passed\", \"seed\": 1, \"orders\": [], \"duration_ms\": 0}"
            ),
            "{doc}"
        );
        assert!(doc.contains("\"status\": \"failed\", \"message\": \"[seed 1] boom\", \"seed\": 1, \"orders\": [\"aThenB\"], \"checkpoints\": [\"a\", \"b\"], \"duration_ms\": 2}"), "{doc}");
        assert!(!doc.contains("leftover_turns"), "{doc}");
    }

    #[test]
    fn soak_results_aggregate_the_worst_outcome_over_seeds() {
        let mut first = seed_result(3, Status::Passed, "");
        first.orders = vec!["x".into()];
        let mut second = seed_result(
            4,
            Status::Error,
            "[seed 4] deadlock: parked at #a waiting for #b",
        );
        second.orders = vec!["x".into(), "y".into()];
        second.checkpoints = vec!["a".into()];
        let mut third = seed_result(5, Status::Failed, "[seed 5] Assertion failed");
        third.checkpoints = vec!["a".into(), "b".into()];
        let aggregated = aggregate("P.C>>testX", &[first, second, third]);
        assert_eq!(aggregated.status, Status::Error);
        assert_eq!(aggregated.seeds_run, 3);
        assert_eq!(aggregated.failed_seeds, vec![4, 5]);
        assert_eq!(aggregated.orders, vec!["x", "y"]);
        assert_eq!(aggregated.checkpoints, vec!["a"]);
        assert!(aggregated.message.starts_with("[seed 4] deadlock"));
        assert_eq!((aggregated.turns, aggregated.turn_seeds.len()), (0, 0));
        let options = RuntimeOptions {
            seeds: Some((3, 5)),
            ..RuntimeOptions::default()
        };
        let doc = results_json("k", "t", 1, &options, &unscaled(), &[aggregated], None);
        assert!(doc.contains("\"seeds\": \"3..5\""), "{doc}");
        assert!(
            doc.contains("\"seeds_run\": 3, \"failed_seeds\": [4, 5]"),
            "{doc}"
        );
        assert!(!doc.contains("\"seed\": "), "{doc}");
        let all_passed = aggregate("P.C>>testY", &[seed_result(1, Status::Passed, "")]);
        assert_eq!(all_passed.status, Status::Passed);
        assert!(all_passed.failed_seeds.is_empty() && all_passed.message.is_empty());
        assert_eq!(aggregate("P.C>>testZ", &[]).status, Status::Error);
    }

    #[test]
    fn a_passing_single_seed_scripted_test_keeps_its_pass_trace() {
        // ADR-022 F.2 (slice WS-D8.2): the pass trace of a passing scripted test in a single-seed
        // run is written, for tools/level0_diff.py --traces; a passing soak keeps none.
        let mut scripted = seed_result(1, Status::Passed, "");
        scripted.orders = vec!["aThenB".into()];
        scripted.checkpoints = vec!["a".into(), "level0Issued".into(), "b".into()];
        let single = aggregate("P.C>>testS", std::slice::from_ref(&scripted));
        assert_eq!(single.checkpoints, vec!["a", "level0Issued", "b"]);
        let doc = results_json(
            "k",
            "t",
            1,
            &RuntimeOptions::default(),
            &unscaled(),
            &[single],
            None,
        );
        assert!(
            doc.contains("\"status\": \"passed\", \"seed\": 1, \"orders\": [\"aThenB\"], \"checkpoints\": [\"a\", \"level0Issued\", \"b\"]"),
            "{doc}"
        );
        let mut again = scripted.clone();
        again.seed = 2;
        let soak = aggregate("P.C>>testS", &[scripted, again]);
        assert_eq!(soak.status, Status::Passed);
        assert!(soak.checkpoints.is_empty(), "{:?}", soak.checkpoints);
    }

    #[test]
    fn a_run_stopped_by_live_leftovers_says_so() {
        let timed_out = |seed, left: usize| SeedResult {
            left: (0..left as u64)
                .map(|i| Lived {
                    pid: 40 + i,
                    what: format!("process {} running", 40 + i),
                    turns: None,
                })
                .collect(),
            ..seed_result(
                seed,
                Status::Error,
                &format!("[seed {seed}] timeout after 10 s (process 9 running)"),
            )
        };
        let stopped = aggregate("P.C>>testSlow", &[timed_out(1, 0), timed_out(2, 3)]);
        assert_eq!(
            (stopped.seeds_run, stopped.failed_seeds.clone()),
            (2, vec![1, 2])
        );
        assert!(
            stopped.message.starts_with("[seed 1] timeout"),
            "{}",
            stopped.message
        );
        assert!(
            stopped.message.ends_with(
                "; after seed 2 3 of what it began still lived when cancelled (process 40 \
                 running; process 41 running; process 42 running): the remaining seeds were not \
                 run and the next tests ran in a fresh session"
            ),
            "{}",
            stopped.message
        );
        assert_eq!(stopped.left, 3);
        assert!(
            !aggregate("P.C>>testSlow", &[timed_out(1, 0)])
                .message
                .contains("cancelled")
        );
        // The seeds stop at the first one that left live processes.
        let (runs, spent) = run_seeds(
            &[1, 2, 3, 4],
            None,
            || Duration::ZERO,
            |seed| timed_out(seed, usize::from(seed == 2)),
        );
        assert_eq!((runs.len(), spent), (2, false));
    }

    #[test]
    fn skipped_tests_keep_their_reason_and_never_count_as_failed() {
        let skip = |seed| seed_result(seed, Status::Skipped, "needs feature fault-injection");
        // Every seed skipped: the entry is skipped with its plain reason, no failed seeds.
        let skipped = aggregate("P.C>>testFi", &[skip(1), skip(2)]);
        assert_eq!(skipped.status, Status::Skipped);
        assert_eq!(skipped.message, "needs feature fault-injection");
        assert!(skipped.failed_seeds.is_empty());
        assert_eq!(skipped.seeds_run, 2);
        // A pass outranks a skip, a failure outranks both (error > failed > passed > skipped).
        assert_eq!(
            aggregate(
                "P.C>>testMixed",
                &[skip(1), seed_result(3, Status::Passed, "")]
            )
            .status,
            Status::Passed
        );
        assert!(Status::Skipped < Status::Passed && Status::Passed < Status::Failed);
        assert!(!Status::Skipped.is_failing() && Status::Error.is_failing());
        let doc = results_json(
            "k",
            "t",
            1,
            &RuntimeOptions::default(),
            &unscaled(),
            &[skipped],
            None,
        );
        assert!(
            doc.contains(
                "{\"test\": \"P.C>>testFi\", \"status\": \"skipped\", \"message\": \"needs feature fault-injection\", \"seed\": 1, \"orders\": [], \"duration_ms\": 0}"
            ),
            "{doc}"
        );
    }

    #[test]
    fn a_soaks_line_carries_the_seeds_and_the_tests_wall_time() {
        // ADR-022 J row 8 (WS-K8's recommendation (a)): a soak's line ends with the seeds run and
        // the test's wall time over them, so a slow test shows in the log; a single seed's line
        // is as before.
        let mut passed = result("P.C>>testA", Status::Passed, "");
        passed.seeds_run = 1000;
        passed.duration = Duration::from_millis(12_345);
        assert_eq!(
            result_line(&passed, true),
            "P.C>>testA ... ok [1000 seeds, 12.345 s]"
        );
        assert_eq!(result_line(&passed, false), "P.C>>testA ... ok");
        let mut failed = result("P.C>>testB", Status::Failed, "[seed 7] boom\nmore");
        failed.seeds_run = 7;
        failed.duration = Duration::from_millis(1_500);
        assert_eq!(
            result_line(&failed, true),
            "P.C>>testB ... FAIL: [seed 7] boom [7 seeds, 1.500 s]"
        );
        assert_eq!(
            result_line(&result("P.C>>testC", Status::Error, "x"), false),
            "P.C>>testC ... ERROR: x"
        );
        assert_eq!(
            result_line(
                &result("P.C>>testD", Status::Skipped, "needs WS-L1.1 (ADR-022 L)"),
                true
            ),
            "P.C>>testD ... skipped: needs WS-L1.1 (ADR-022 L) [1 seeds, 0.000 s]"
        );
        let mut slow = result("P.C>>testE", Status::Passed, "");
        slow.duration = Duration::from_millis(207_400);
        let doc = results_json(
            "k",
            "t",
            1,
            &RuntimeOptions::default(),
            &unscaled(),
            &[slow],
            None,
        );
        assert!(doc.contains("\"duration_ms\": 207400}"), "{doc}");
    }

    #[test]
    fn a_soaks_budget_stops_the_remaining_seeds_and_fails_the_test() {
        // ADR-022 J row 8 (WS-K8's recommendation (b)): once the seeds have used the budget the
        // remaining ones are not run and the test is an error naming the budget; a test whose
        // last seed ends past the budget has run its seeds and is not stopped.
        let clock = std::cell::Cell::new(Duration::ZERO);
        let three_seconds_each = |seed| {
            clock.set(clock.get() + Duration::from_secs(3));
            seed_result(seed, Status::Passed, "")
        };
        let seeds: Vec<u64> = (1..=100).collect();
        let budget = Some(Duration::from_secs(20));
        let (runs, spent) = run_seeds(&seeds, budget, || clock.get(), three_seconds_each);
        assert!(spent);
        assert_eq!(
            runs.len(),
            7,
            "21 s for seven seeds of 3 s: the eighth is not run"
        );
        let mut stopped = aggregate("P.C>>testSlow", &runs);
        stopped.duration = clock.get();
        spend_budget(
            &mut stopped,
            runs.last().unwrap().seed,
            2,
            Duration::from_secs(10),
        );
        assert_eq!(stopped.status, Status::Error);
        assert_eq!(stopped.seeds_run, 7);
        assert!(stopped.failed_seeds.is_empty());
        assert_eq!(
            stopped.message,
            "[seed 7] the test's budget is spent: its 7 seed(s) took 21.0 s, past 2 times the \
             per-test limit of 10 s (--test-budget 2); the remaining seeds were not run"
        );
        let options = RuntimeOptions {
            seeds: Some((1, 100)),
            ..RuntimeOptions::default()
        };
        let doc = results_json("k", "t", 1, &options, &unscaled(), &[stopped.clone()], None);
        assert!(doc.contains("\"status\": \"error\""), "{doc}");
        // Slice WS-LS1 (RV-LS's note 3): the run's low-space counts, in the run's object, when
        // the caller read them.
        assert!(!doc.contains("low_space"), "{doc}");
        let low = results_json("k", "t", 1, &options, &unscaled(), &[stopped], Some((2, 1)));
        assert!(
            low.contains("\"run\": {\n    \"low_space\": {\"episodes\": 2, \"criticals\": 1},\n"),
            "{low}"
        );
        assert!(
            doc.contains("\"seeds_run\": 7, \"failed_seeds\": []"),
            "{doc}"
        );
        // A failure it already had keeps its message, the budget's note appended.
        let mut failing = aggregate(
            "P.C>>testF",
            &[seed_result(1, Status::Failed, "[seed 1] boom")],
        );
        spend_budget(&mut failing, 1, 20, Duration::from_secs(10));
        assert_eq!(failing.status, Status::Error);
        assert!(
            failing
                .message
                .starts_with("[seed 1] boom; the test's budget is spent"),
            "{}",
            failing.message
        );
        // Seven seeds that end exactly at the budget, and no more of them: nothing is stopped.
        clock.set(Duration::ZERO);
        let (runs, spent) = run_seeds(&seeds[..7], budget, || clock.get(), three_seconds_each);
        assert_eq!((runs.len(), spent), (7, false));
        // No budget (a single seed, the reference executor without --timeout, --test-budget 0).
        clock.set(Duration::ZERO);
        let (runs, spent) = run_seeds(&seeds, None, || clock.get(), three_seconds_each);
        assert_eq!((runs.len(), spent), (100, false));
        // A first seed past the budget still runs: the budget stops seeds, it never prevents one.
        clock.set(Duration::from_secs(1_000));
        let (runs, spent) = run_seeds(&seeds, budget, || clock.get(), three_seconds_each);
        assert_eq!((runs.len(), spent), (1, true));
    }

    #[test]
    fn the_limits_grow_in_proportion_to_the_image_from_the_reference_size_on() {
        // Slice WS-K77 (the size audit's F10): today's image keeps the unscaled limits; past
        // 20 000 methods or 1 300 classes they grow by the larger ratio, rounded up to a tenth;
        // an explicit `--timeout` is never scaled; the reference executor has no time limit.
        let parallel = RuntimeOptions {
            executor: crate::session::ExecutorMode::Parallel { workers: 2 },
            ..RuntimeOptions::default()
        };
        let today = Limits::new(&parallel, 991, 15_409);
        assert!(!today.scaled());
        assert_eq!(
            (today.timeout, today.budget, today.grace),
            (Some(PARALLEL_TIMEOUT), STEP_BUDGET, PARALLEL_TIMEOUT)
        );
        assert_eq!(today.scaled_note(), "");
        let app = Limits::new(&parallel, 30_667, 310_000);
        assert_eq!(
            app.scale, 23.6,
            "classes 23.59 > methods 15.5, up to a tenth"
        );
        assert_eq!(app.timeout, Some(Duration::from_secs_f64(236.0)));
        assert_eq!(app.unscaled_timeout, Some(PARALLEL_TIMEOUT));
        assert_eq!(app.budget, 4_720_000_000);
        assert_eq!(app.grace, Duration::from_secs_f64(236.0));
        assert_eq!(
            app.scaled_note(),
            " (4720000000 steps, the limits scaled ×23.6)"
        );
        assert_eq!(Limits::new(&parallel, 1_656, 109_884).scale, 5.5);
        let explicit = RuntimeOptions {
            timeout: Some(Duration::from_secs(3)),
            ..parallel.clone()
        };
        let pinned = Limits::new(&explicit, 30_667, 310_000);
        assert_eq!(
            (pinned.timeout, pinned.grace, pinned.budget),
            (
                Some(Duration::from_secs(3)),
                Duration::from_secs(3),
                4_720_000_000
            )
        );
        let reference = Limits::new(&RuntimeOptions::default(), 30_667, 310_000);
        assert_eq!(reference.timeout, None);
        assert_eq!(reference.grace, Duration::from_secs_f64(236.0));
        // A soak's budget over the scaled limit, an explicit one's as it is.
        let soak = |options: &RuntimeOptions| RuntimeOptions {
            seeds: Some((1, 10)),
            ..options.clone()
        };
        assert_eq!(
            app.test_budget(&soak(&parallel)),
            Some(Duration::from_secs_f64(236.0 * 20.0))
        );
        assert_eq!(
            pinned.test_budget(&soak(&explicit)),
            Some(Duration::from_secs(60))
        );
        assert_eq!(app.test_budget(&parallel), None, "no soak, no budget");
        // Past the unscaled limits only under scaled ones.
        assert!(app.past_unscaled(Duration::from_secs(11), 1));
        assert!(app.past_unscaled(Duration::from_secs(1), STEP_BUDGET + 1));
        assert!(!app.past_unscaled(Duration::from_secs(10), STEP_BUDGET));
        assert!(!today.past_unscaled(Duration::from_secs(11), STEP_BUDGET + 1));
    }

    #[test]
    fn a_scaled_run_lists_the_tests_that_passed_only_within_the_scale() {
        // Slice WS-K77, the coordinator's safeguard: a report, not a failure, and nothing at
        // scale 1; the results file states the scale and marks such a test.
        let parallel = RuntimeOptions {
            executor: crate::session::ExecutorMode::Parallel { workers: 2 },
            ..RuntimeOptions::default()
        };
        let app = Limits::new(&parallel, 30_667, 310_000);
        let mut slow = result("P.C>>testWalk", Status::Passed, "");
        slow.slowest = Duration::from_millis(35_250);
        slow.most_steps = 1_234;
        let mut busy = result("P.C>>testParse", Status::Passed, "");
        busy.slowest = Duration::from_millis(1_500);
        busy.most_steps = 900_000_000;
        let quick = result("P.C>>testQuick", Status::Passed, "");
        let mut failing = result("P.C>>testFails", Status::Error, "[seed 1] timeout");
        failing.slowest = Duration::from_secs(236);
        let all = [slow, busy, quick, failing];
        assert_eq!(
            slow_report(&app, &all),
            vec![
                "slow at size: 2 test(s) passed only within the limits scaled ×23.6 for the \
                 image's 30667 classes and 310000 methods, past the unscaled 10 s or 200000000 \
                 steps — a report, not a failure:"
                    .to_string(),
                "  P.C>>testWalk: 35.250 s, 1234 steps".to_string(),
                "  P.C>>testParse: 1.500 s, 900000000 steps".to_string(),
            ]
        );
        assert!(slow_report(&unscaled(), &all).is_empty());
        let doc = results_json("k", "t", 1, &parallel, &app, &all, None);
        assert!(doc.contains("\"limits_scale\": 23.6,\n"), "{doc}");
        assert!(
            doc.contains("\"duration_ms\": 0, \"slow_at_size\": true, \"steps\": 1234}"),
            "{doc}"
        );
        assert_eq!(doc.matches("slow_at_size").count(), 2, "{doc}");
        let plain = results_json("k", "t", 1, &parallel, &unscaled(), &all, None);
        assert!(!plain.contains("limits_scale") && !plain.contains("slow_at_size"));
    }

    #[test]
    fn a_knock_on_and_the_fresh_sessions_are_reported_with_both_runs() {
        // Slice WS-K77 (the size audit's F19; the coordinator's condition): the rerun's outcome
        // is counted and the first run's failure stays in the line, the summary and the entry.
        let mut rerun = result("P.C>>testLater", Status::Passed, "");
        rerun.knock_on = Some(KnockOn {
            of: Outliving {
                test: "P.C>>testEarlier".into(),
                what: "an active turn of 'PackageManager' (process 77)".into(),
                turns: None,
            },
            status: Status::Error,
            message: "[seed 1] timeout after 10 s (process 77 running)".into(),
        });
        let mut left = result("P.C>>testEarlier", Status::Error, "[seed 1] timeout");
        left.left = 1;
        assert_eq!(
            result_line(&rerun, false),
            "P.C>>testLater ... ok [a knock-on beside an active turn of 'PackageManager' \
             (process 77) left by P.C>>testEarlier, rerun in a fresh session; first run ERROR: \
             [seed 1] timeout after 10 s (process 77 running)]"
        );
        let renewals = [Renewal {
            after: "P.C>>testEarlier [seed 1]".into(),
            left: vec!["process 41 running".into()],
            kept: None,
        }];
        let results = [left, rerun];
        assert_eq!(
            session_report(&renewals, &results),
            vec![
                "fresh sessions: 1 — what a test began outlived its cancellation, so the next \
                 tests ran in a session opened afresh from the image:"
                    .to_string(),
                "  after P.C>>testEarlier [seed 1]: process 41 running".to_string(),
                "knock-ons: 1 test(s) failed while a process an earlier test left lived, and ran \
                 once more in a fresh session:"
                    .to_string(),
                "  P.C>>testLater: first run ERROR: [seed 1] timeout after 10 s (process 77 \
                 running), beside an active turn of 'PackageManager' (process 77) left by \
                 P.C>>testEarlier; rerun ok"
                    .to_string(),
            ]
        );
        assert!(session_report(&[], &[result("P.C>>testA", Status::Passed, "")]).is_empty());
        let kept = [Renewal {
            kept: Some("the image is gone".into()),
            ..Renewal {
                after: "P.C>>testEarlier [seed 1]".into(),
                left: vec!["process 41 running".into()],
                kept: None,
            }
        }];
        assert!(
            session_report(&kept, &[])[1].ends_with(
                " — not replaced (the image is gone), the run went on in the same session"
            )
        );
        let doc = results_json(
            "k",
            "t",
            1,
            &RuntimeOptions::default(),
            &unscaled(),
            &results,
            None,
        );
        assert!(doc.contains("\"leftovers\": 1}"), "{doc}");
        assert!(
            doc.contains(
                "\"status\": \"passed\", \"seed\": 1, \"orders\": [], \"duration_ms\": 0, \
                 \"knock_on_of\": \"P.C>>testEarlier\", \"knock_on_process\": \"an active turn \
                 of 'PackageManager' (process 77)\", \"knock_on_status\": \"error\", \
                 \"knock_on_message\": \"[seed 1] timeout after 10 s (process 77 running)\"}"
            ),
            "{doc}"
        );
        // The aggregate keeps a seed's knock-on.
        let mut seed = seed_result(1, Status::Passed, "");
        seed.knock_on = results[1].knock_on.clone();
        assert_eq!(
            aggregate("P.C>>testLater", &[seed]).knock_on,
            results[1].knock_on
        );
    }

    #[test]
    fn the_step_budget_proper_is_the_tests_own_end_its_cap_a_limit() {
        // Slice WS-K77, the review of 669bff7e: under the since-count no earlier process spends
        // the test's budget, so a `Looped` with the budget reached is the test's own end; one short
        // of it ended at `SINCE_CAP`, which every step counts towards.
        assert!(!at_limit(&Outcome::Looped, 1_000, 1_000));
        assert!(at_limit(&Outcome::Looped, 999, 1_000));
        assert!(at_limit(&Outcome::Timeout, 0, 1_000));
        assert!(at_limit(&Outcome::Deadlock("deadlock".into()), 0, 1_000));
    }

    #[test]
    fn only_a_failure_at_a_limit_or_naming_a_leftover_is_a_knock_on() {
        // Slice WS-K77, the review of a7ea1b0d: an assertion's failure or an error naming no
        // leftover is the test's own, whatever lives beside it; a failure at a limit beside a live
        // leftover, or one naming a leftover, is a knock-on.
        let turn = |pid: u64| Outliving {
            test: "P.C>>testEarlier".into(),
            what: format!("an active turn of 'SystemChangeNotifier' (process {pid})"),
            turns: None,
        };
        let outliving: BTreeMap<u64, Outliving> = [(42, turn(42)), (77, turn(77))].into();
        let live = |pid: u64, _: &Outliving| pid == 77;
        let suspect = |status, message: &str, at_limit| {
            knock_on_suspect(status, message, at_limit, &outliving, live, |_, _| false)
        };
        assert_eq!(
            suspect(Status::Failed, "[seed 1] test1 leaked its class", false),
            None
        );
        assert_eq!(
            suspect(
                Status::Error,
                "[seed 1] MessageNotUnderstood: nil foo",
                false
            ),
            None
        );
        assert_eq!(
            suspect(Status::Error, "[seed 1] process 7 failed", false),
            None
        );
        assert_eq!(
            suspect(Status::Passed, "", true),
            None,
            "a pass is no failure"
        );
        assert_eq!(
            suspect(
                Status::Error,
                "[seed 1] timeout after 10 s (process 5 running)",
                true
            ),
            Some(turn(77)),
            "at a limit: the live leftover"
        );
        assert_eq!(
            suspect(
                Status::Error,
                "[seed 1] deadlock: process 42 awaiting #x",
                true
            ),
            Some(turn(42)),
            "the leftover the failure names first"
        );
        assert_eq!(
            suspect(Status::Failed, "[seed 1] waited for process 42", false),
            Some(turn(42)),
            "an assertion naming a leftover"
        );
        let none_live = knock_on_suspect(
            Status::Error,
            "[seed 1] step budget exhausted",
            true,
            &outliving,
            |_, _| false,
            |_, _| false,
        );
        assert_eq!(none_live, None, "at a limit with no leftover live");
        assert_eq!(
            knock_on_suspect(
                Status::Error,
                "timeout",
                true,
                &BTreeMap::new(),
                |_, _| true,
                |_, _| { true }
            ),
            None
        );
    }

    #[test]
    fn leftover_turns_are_counted_and_named_never_failures() {
        // ADR-022 J row 8, D40 question 8: a turn outliving the seed of a passing test is counted
        // and named in the summary, and the test still passes.
        let mut first = seed_result(1, Status::Passed, "");
        first.turns = vec![turn(41, "'keeper'", true)];
        let second = seed_result(2, Status::Passed, "");
        let mut third = seed_result(3, Status::Passed, "");
        third.turns = vec![
            turn(57, "'keeper'", true),
            turn(58, "'TranscriptService'", false),
        ];
        let aggregated = aggregate("P.C>>testKeeps", &[first, second, third]);
        assert_eq!(aggregated.status, Status::Passed);
        assert_eq!(aggregated.turns, 3);
        assert_eq!(aggregated.spawned_turns, 2);
        assert_eq!(aggregated.turn_seeds, vec![1, 3]);
        assert_eq!(
            aggregated.turn_actors,
            vec![
                "'keeper'".to_string(),
                "'TranscriptService' (an actor the test did not spawn)".to_string()
            ]
        );
        let doc = results_json(
            "k",
            "t",
            1,
            &RuntimeOptions::default(),
            &unscaled(),
            std::slice::from_ref(&aggregated),
            None,
        );
        assert!(
            doc.contains("\"duration_ms\": 0, \"leftover_turns\": 3}"),
            "{doc}"
        );
        let quiet = result("P.C>>testQuiet", Status::Passed, "");
        assert!(leftover_report(std::slice::from_ref(&quiet)).is_empty());
        let report = leftover_report(&[quiet, aggregated]);
        assert_eq!(
            report,
            vec![
                "leftover turns: 3 actor turn(s) outlived the seed of their test, 2 of them of \
                 actors the test spawned, after 1 test(s) — a report, not a failure:"
                    .to_string(),
                "  P.C>>testKeeps: 3 turn(s) after seed(s) 1, 3 ('keeper'; 'TranscriptService' \
                 (an actor the test did not spawn))"
                    .to_string(),
            ]
        );
        // Many seeds: the first ten are named, the rest counted.
        let runs: Vec<SeedResult> = (1..=13)
            .map(|seed| SeedResult {
                turns: vec![turn(100 + seed, "an unnamed actor", true)],
                ..seed_result(seed, Status::Passed, "")
            })
            .collect();
        let many = aggregate("P.C>>testMany", &runs);
        assert_eq!(
            leftover_report(&[many])[1],
            "  P.C>>testMany: 13 turn(s) after seed(s) 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 and 3 more \
             (an unnamed actor)"
        );
    }

    #[test]
    fn the_turn_of_the_runners_own_flush_is_no_leftover_of_the_test() {
        // Slice WS-WK (ADR-022 J row 8): the runner drains the `Transcript` service with a
        // request of its own, whose turn has a pid above the test's. While that turn is queued or
        // active — the parallel executor settles the reply before it ends the turn; here the
        // flush is stopped as soon as its request is accepted — it is not counted. The same
        // request of a process the test left is: the sender tells them apart, nothing else does.
        let dir = std::env::temp_dir().join(format!("manytalk-flush-turn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("kernel.mtimage");
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = mt_boot::BootOptions {
            primitive_effects: crate::session::primitive_effects(),
            ..mt_boot::BootOptions::default()
        };
        let plan = mt_boot::plan_corpus(&corpus, &options).unwrap();
        crate::build::build(&plan, &options, true, &image).unwrap();
        let mut session = match Session::open_with(&image, false, &RuntimeOptions::default()) {
            Ok(session) => session,
            Err(error) => panic!("{}", error.to_string()),
        };

        let evaluate = |session: &mut Session, source: &str| {
            let method = session.compile(source).unwrap_or_else(|e| panic!("{e:?}"));
            session.spawn_eval(method).unwrap()
        };
        // Runs until the service has accepted a message of `sender`, its turn not yet ended.
        let until_accepted = |session: &mut Session, sender: Pid| {
            for _ in 0..100_000 {
                let ledger = &session.interp.ledger;
                let accepted = ledger.actor_ids().into_iter().any(|aid| {
                    let turns = |record: &mut mt_ledger::ActorRecord| {
                        record.active.iter().chain(&record.queue).any(|turn| {
                            let slot = session.heap.slot(turn.message, actor_message::SENDER);
                            slot.small_integer_value() == Some(sender.as_small())
                        })
                    };
                    ledger.with_actor(aid, turns) == Some(true)
                });
                if accepted {
                    return;
                }
                session.run(sender, Some(1), None);
            }
            panic!("process {} never sent its request", sender.0);
        };
        let named = |turns: &[LeftoverTurns]| {
            let names = turns.iter().map(LeftoverTurns::description);
            names.collect::<Vec<_>>().join("; ")
        };

        let test = evaluate(&mut session, "3 + 4");
        session.run(test, None, None);
        let transcript = session.interp.global(&session.heap, "Transcript").unwrap();
        let flush = session.symbol("flush").unwrap();
        let flush = session.spawn_send(transcript, flush, &[]).unwrap();
        until_accepted(&mut session, flush);
        let counted = named(&leftover_turns(&session, test, None));
        assert!(
            counted.contains(" turn of 'Transcript' (process "),
            "the turn is there to be counted: {counted}"
        );
        assert_eq!(named(&leftover_turns(&session, test, Some(flush))), "");
        session.run(flush, None, None);

        let left = evaluate(&mut session, "Transcript flush");
        until_accepted(&mut session, left);
        let counted = named(&leftover_turns(&session, test, Some(flush)));
        assert!(
            counted.contains(" turn of 'Transcript' (process "),
            "a turn the test caused stays counted: {counted:?}"
        );
        drop(session);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_actors_queued_turns_are_one_entry_however_many_wait() {
        // Slice WS-K79 and its review: turns an actor accepted after the test began and had not
        // started when the seed ended — queued behind its init turn, or behind each other — count
        // among the leftover turns one by one, and the reports name them as one entry per actor,
        // so that a test that sends 100 000 one-way messages to a slow actor is named in one line.
        let with = |active, first, last, turns| LeftoverTurns {
            active,
            span: TurnSpan {
                aid: ActorId::new(3, 1),
                first,
                last,
                turns,
            },
            ..turn(first, "'probeSpinner'", true)
        };
        assert_eq!(
            with(true, 57, 57, 1).description(),
            "an active turn of 'probeSpinner' (process 57)"
        );
        assert_eq!(
            with(false, 58, 58, 1).description(),
            "a queued turn of 'probeSpinner' (process 58)"
        );
        assert_eq!(
            with(false, 58, 61, 3).description(),
            "3 queued turns of 'probeSpinner' (processes 58 to 61)"
        );
        assert_eq!(
            with(true, 57, 58, 2).description(),
            "an active turn and 1 queued turn of 'probeSpinner' (processes 57 to 58)"
        );
        let many = with(true, 57, 100_100, 100_001);
        assert_eq!(
            many.description(),
            "an active turn and 100000 queued turns of 'probeSpinner' (processes 57 to 100100)"
        );
        // A passing test's seed: counted one by one, named once.
        let mut seed = seed_result(1, Status::Passed, "");
        seed.turns = vec![many.clone(), turn(30, "'TranscriptService'", false)];
        let aggregated = aggregate("P.C>>testSends", &[seed]);
        assert_eq!(
            (aggregated.turns, aggregated.spawned_turns),
            (100_002, 100_001)
        );
        assert_eq!(aggregated.turn_actors.len(), 2);
        // A failing test's seed: one entry in what lived, its turns counted.
        let mut failing = seed_result(1, Status::Error, "[seed 1] timeout after 10 s");
        failing.left = vec![many.lived()];
        let failed = aggregate("P.C>>testFlood", &[failing]);
        assert_eq!(failed.left, 100_001);
        assert!(
            failed.message.ends_with(
                "; after seed 1 100001 of what it began still lived when cancelled (an active \
                 turn and 100000 queued turns of 'probeSpinner' (processes 57 to 100100)): the \
                 remaining seeds were not run and the next tests ran in a fresh session"
            ),
            "{}",
            failed.message
        );
        // What a passing test left running: one entry. A failure naming one of the actor's turns
        // still active or queued is a knock-on of it; a pid in the span that is not one of them is
        // not, since pids are the session's: another actor's turn, a process a test began, a
        // service's process parked since (the slice's review). At a limit, the entry's liveness
        // is asked.
        let lived = many.lived();
        let outlived = Outliving {
            test: "P.C>>testSends".into(),
            what: lived.what,
            turns: lived.turns,
        };
        let outliving: BTreeMap<u64, Outliving> = [(lived.pid, outlived.clone())].into();
        // The actor's turns still there: process 90000 (the active one) and those after 100000.
        let actors_turn = |span: TurnSpan, pid: u64| {
            span.aid == ActorId::new(3, 1) && (pid == 90_000 || pid > 100_000)
        };
        let names = |pid| outlived.holds(57, pid, actors_turn);
        assert!(names(90_000) && names(100_100));
        assert!(
            !names(57) && !names(90_001),
            "in the span, not the actor's turns now"
        );
        assert!(!names(56) && !names(100_101), "outside the span");
        assert!(
            !outlived.holds(57, 100_200, |_, _| true),
            "outside the span, whatever"
        );
        let not_live = |_: u64, _: &Outliving| false;
        let named = "[seed 1] timeout after 10 s (process 90000 running; process 100200 runnable)";
        assert_eq!(
            knock_on_suspect(
                Status::Error,
                named,
                true,
                &outliving,
                not_live,
                actors_turn
            ),
            Some(outlived.clone()),
            "one of the actor's turns named"
        );
        // The review's case: the actor's turns ended during the test, which times out naming a
        // service's process parked with a pid in their span: the test's own failure.
        let ended = |_: TurnSpan, _: u64| false;
        let other = "[seed 1] timeout after 10 s (process 90001 waiting on a semaphore)";
        assert_eq!(
            knock_on_suspect(Status::Error, other, true, &outliving, not_live, ended),
            None,
            "a pid in the span that is not the actor's, at a limit, nothing live"
        );
        let waited = "[seed 1] waited for process 90001";
        assert_eq!(
            knock_on_suspect(
                Status::Failed,
                waited,
                false,
                &outliving,
                |_, _| true,
                ended
            ),
            None,
            "an assertion naming a pid in the span that is not the actor's"
        );
        let unnamed = "[seed 1] step budget exhausted";
        assert_eq!(
            knock_on_suspect(
                Status::Error,
                unnamed,
                true,
                &outliving,
                |pid, entry| pid == 57 && entry.turns.is_some_and(|span| span.turns == 100_001),
                ended
            ),
            Some(outlived),
            "at a limit: the entry's liveness"
        );
    }
}
