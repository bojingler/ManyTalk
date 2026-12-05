//! `manytalk test`: run the image's SUnit tests, one fresh process per test method under the
//! reference executor, once per seed, and optionally write the version-1 results file of
//! `docs/conformance.md` with the M2 additions (ADR-011 A.1 "Seeds").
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
//! by serial, pid and text. Until slice WS-W2.3 the runner closed the idle actors each test
//! spawned (`Ledger::close_idle_actors_since`, ADR-017's amendment "M4 slice 0", kept by D18),
//! reachable ones included, a clean-up that stood in for the weak references it now relies on.
//!
//! Every run has a scratch data directory of its own (ADR-T01 F row H5; slice tessera-hood-data,
//! on the branch TESSERA): made fresh in the system's temporary directory before the session opens
//! ([`crate::host::ScratchData`]), granted to the image as `run --data-dir` grants one, and removed
//! with its files when the run ends — also when a reader of the run's output that went away ends
//! the process early (slice WS-K7's hook). The run's tests and seeds share it, as they share the
//! session and the image's other state: a test names its own files and removes them.
//!
//! Under either form of the Level 0 flag the runner starts the predictor afresh before each
//! test's seed (ADR-028 J.4 item 3, R.1; slice WS-L2.3): its lessons last until their method
//! changes, so without the reset a test or seed would inherit an earlier one's — a method
//! suppressed there no candidate here. Without the flag nothing is reset.
//!
//! A test whose process does not settle — a timeout, a deadlock, an exhausted step budget —
//! leaves its processes behind in the one session every test shares. The runner cancels them
//! (its own process and every independent child started after it, §8.1) and runs them for the
//! test's time limit again so they settle; should some still live after that, the test's
//! remaining seeds are not run and its message says so. Otherwise the leftovers keep the
//! workers busy while the next seeds run, and a test whose operations stop the world (claims,
//! managed discards) then times out seed after seed while the leftovers pile up.
//!
//! Since slice WS-D8.1 (ADR-022 J row 8, the runner WS-K8 recommended; D40 question 8) the
//! runner also says where a soak's time goes and what a test leaves running:
//!
//! - **A test's wall time**: a soak's line (`--seeds A..B`) ends with the seeds run and the
//!   test's wall time over them, `Package.Class>>selector ... ok [1000 seeds, 12.345 s]`, and
//!   every entry of the results file carries `duration_ms`, so a slow test shows in the log
//!   instead of as silence.
//! - **A per-test budget in a soak**: once a test's seeds have used `--test-budget K` times the
//!   per-test limit (`--timeout`, else the parallel executor's 10 s; `K` 20 by default, 0 for
//!   none), its remaining seeds are not run and the test is an error naming its budget
//!   ([`RuntimeOptions::test_budget_limit`]); a soak without a per-test limit — the reference
//!   executor without `--timeout` — has no budget, as its seeds have no limit.
//! - **Leftover turns, a report**: after every seed, an actor turn begun after the test's own
//!   process (a larger pid) that is still active — once the runner has drained the `Transcript`
//!   service — outlived its test. It is counted and named in the
//!   summary (`leftover turns: …`, the test, the seeds, the actors) and in the results entry
//!   (`leftover_turns`), and never fails a test: what a turn outliving a passing test means is
//!   the owner's to decide (D40, question 8). The runner neither waits for it nor cancels it
//!   (actor messages are the actors' business, §8.1).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mt_boot::{ImageView, class_index_of};
use mt_core::layout::class_object;
use mt_core::{ClassIndex, Oop, Pid};
use mt_interp::Step;
use mt_process::Termination;

use crate::session::{
    Outcome, PARALLEL_TIMEOUT, RuntimeOptions, STEP_BUDGET, Session, ensure_image,
};

/// Arguments of `manytalk test`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestArgs {
    /// `--image PATH`.
    pub image: Option<PathBuf>,
    /// `--filter SUBSTRING`, repeatable: run only the tests whose `Package.Class>>selector`
    /// contains one of them (all tests when there is none), and the error entry of a class asked
    /// for its selection (slice WS-K64). The parallel soak of `docs/conformance.md` selects its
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
    /// Processes of the run still live after the runner cancelled them: the test's remaining
    /// seeds are not run.
    leftovers: usize,
    /// Actor turns still active after the seed (reported, never a failure; ADR-022 J row 8).
    turns: Vec<LeftoverTurn>,
}

/// An actor's turn that outlived the seed of a test (ADR-022 J row 8; D40, question 8): begun
/// after the test's own process and still active once the runner drained the `Transcript`
/// service. Kept by pid and as text, never as a reference to the actor (ADR-023 D.4; D47,
/// question 6): the report keeps no actor alive.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LeftoverTurn {
    /// The turn's process.
    pid: u64,
    /// The actor as the report names it: `'name'`, or `an unnamed actor`.
    actor: String,
    /// Whether the test spawned the actor (its spawner's pid at least the test's); otherwise
    /// the turn is an image service's or an earlier test's actor's, run on the test's behalf.
    spawned_by_test: bool,
}

impl LeftoverTurn {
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
    filters: &'a [String],
}

impl Keep<'_> {
    /// Whether the run keeps the test named `name` (`Package.Class>>selector`) whose method, the
    /// one its selector finds, has `category`.
    fn test(&self, name: &str, category: Option<&str>) -> bool {
        self.application.is_none_or(|application| {
            crate::project::is_test_of(name, application)
                || crate::project::is_extension_of(category, application)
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
fn test_methods(session: &mut Session, keep: &Keep) -> Vec<TestMethod> {
    let mut methods = Vec::new();
    for mut class in test_classes(session) {
        let asked = match class.defaults.take() {
            Some(selectors) => Ok(Some(selectors)),
            None if !might_keep(session, &class, keep) => continue,
            None => class_selection(session, &class),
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
            // The category of the method the selector finds, the class first.
            let category = understood
                .get(&selector)
                .and_then(|method| category_of(&view, *method));
            let name = format!("{}.{}>>{selector}", class.package, class.name);
            if keep.test(&name, category.as_deref()) {
                methods.push(TestMethod {
                    class: class.index,
                    name,
                    selector,
                    category,
                    unselectable: None,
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
) -> Result<Option<Vec<String>>, (&'static str, String)> {
    let quiet = session.reports.quiet.get();
    session.reports.quiet.set(true);
    *session.reports.last.borrow_mut() = None;
    let selection = ask_class(session, class);
    session.reports.quiet.set(quiet);
    selection
}

/// [`class_selection`]'s sends.
fn ask_class(
    session: &mut Session,
    class: &TestClass,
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
    // Each send's time limit, a test's (`--timeout`, else none under the reference executor).
    let limit = session.options.effective_timeout();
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
    let outcome = session.run(pid, Some(STEP_BUDGET), until);
    let answer = settled(session, pid, &cancel, &what(is_abstract), Ok(outcome))
        .map_err(|e| (is_abstract, e))?;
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
    let outcome = session.send_with(pid, object, test_selectors, &[], Some(STEP_BUDGET), until);
    let mut selectors = settled(session, pid, &cancel, &what(test_selectors), outcome)
        .map_err(|e| (test_selectors, e))?;
    let array = mt_core::layout::well_known_classes::ARRAY;
    if !session
        .interp
        .is_instance_of_well_known(&session.heap, selectors, array)
    {
        let until = deadline();
        let outcome = session.send_with(pid, selectors, "asArray", &[], Some(STEP_BUDGET), until);
        selectors = settled(
            session,
            pid,
            &cancel,
            &format!("{} asArray", what(test_selectors)),
            outcome,
        )
        .map_err(|e| (test_selectors, e))?;
    }
    session.forget(pid);
    if !session
        .interp
        .is_instance_of_well_known(&session.heap, selectors, array)
    {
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
/// ([`cancel_leftovers`]) and forgotten.
fn settled(
    session: &mut Session,
    pid: Pid,
    cancel: &AtomicBool,
    what: &str,
    outcome: Result<Outcome, mt_interp::VmError>,
) -> Result<Oop, String> {
    let report = match outcome {
        Ok(outcome) => match session.settled(what, pid, outcome) {
            Ok(value) => return Ok(value),
            Err(report) => report,
        },
        Err(error) => format!("cannot send {what}: {error}"),
    };
    if is_live(session, pid) {
        cancel_leftovers(session, pid, cancel);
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

/// Runs one test in a fresh process under `seed`.
fn run_test(
    session: &mut Session,
    test: &TestMethod,
    seed: u64,
    idle_since: &mut u64,
) -> SeedResult {
    reset_level0_predictor(&session.interp.world);
    // `MANYTALK_LEDGER_WATCH`: name the test after which an endpoint record stays live (a
    // diagnostic for leak hunts; docs/development.md).
    let watched = std::env::var_os("MANYTALK_LEDGER_WATCH")
        .is_some()
        .then(|| session.interp.ledger.counts().endpoints);
    let (status, message, leftovers, pid) = run_test_once(session, test);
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
        format!("[seed {seed}] {message}")
    } else {
        message
    };
    // The test's `Transcript` output is a one-way send to the service actor (ADR-017 J): drain
    // the service now, after the trace was read, so the transcript section is complete and the
    // next test starts with an idle service (its turns pass checkpoints and could otherwise run
    // inside the next test's script or trace).
    let deadline = session
        .options
        .effective_timeout()
        .map(|limit| Instant::now() + limit);
    session.drain_transcript(deadline);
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
    let turns = pid.map_or_else(Vec::new, |pid| leftover_turns(session, pid));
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
        leftovers,
        turns,
    }
}

/// The actor turns that outlived the seed of a test whose process was `test` (ADR-022 J row 8;
/// D40, question 8): an active turn begun after the test's process — its pid the larger, as
/// every process the test caused to run is — once the runner drained the `Transcript` service.
/// Read from the ledger's actor records (`ActorRecord::active`) and named by the actor's name,
/// copied as text; counted, never a failure, and neither waited for nor cancelled.
fn leftover_turns(session: &Session, test: Pid) -> Vec<LeftoverTurn> {
    let ledger = &session.interp.ledger;
    let nil = session.interp.nil();
    let view = ImageView::new(&session.heap).ok();
    ledger
        .actor_ids()
        .into_iter()
        .filter_map(|aid| {
            ledger
                .with_actor(aid, |record| {
                    record
                        .active
                        .map(|turn| (turn.pid, record.name, record.spawner))
                })
                .flatten()
        })
        .filter(|(turn, _, _)| turn.0 > test.0)
        .map(|(turn, name, spawner)| LeftoverTurn {
            pid: turn.0,
            actor: view
                .as_ref()
                .filter(|_| name != nil)
                .and_then(|view| view.text(name))
                .map_or_else(
                    || "an unnamed actor".to_string(),
                    |name| format!("'{name}'"),
                ),
            spawned_by_test: spawner.0 >= test.0,
        })
        .collect()
}

/// Runs `test` once: its status, its message, how many of its processes outlived the runner's
/// cancellation, and the pid its process had (none when it could not start).
fn run_test_once(session: &mut Session, test: &TestMethod) -> (Status, String, usize, Option<Pid>) {
    let Some(selector_selector) = session.symbol("selector:") else {
        return (
            Status::Error,
            "the image has no #selector:".to_string(),
            0,
            None,
        );
    };
    let Some(selector) = session.symbol(&test.selector) else {
        return (
            Status::Error,
            "the selector is not interned".to_string(),
            0,
            None,
        );
    };
    let Some(class) = session
        .heap
        .classes()
        .get(test.class)
        .map(|record| record.class_object)
        .filter(|class| class.is_reference())
    else {
        return (
            Status::Error,
            "the test class has no class object".to_string(),
            0,
            None,
        );
    };
    session.reports.quiet.set(true);
    *session.reports.last.borrow_mut() = None;
    session.sched.clear_trace();
    let deadline = session
        .options
        .effective_timeout()
        .map(|limit| Instant::now() + limit);
    let process =
        match session
            .interp
            .spawn_send(&mut session.heap, class, selector_selector, &[selector])
        {
            Ok(process) => process,
            Err(error) => {
                return (Status::Error, format!("cannot start: {error}"), 0, None);
            }
        };
    let cancel = process.cancel.handle();
    let pid = match session.admit(process) {
        Ok(pid) => pid,
        Err(error) => return (Status::Error, format!("cannot start: {error}"), 0, None),
    };
    let (status, message) = run_spawned(session, pid, deadline);
    let leftovers = if is_live(session, pid) {
        cancel_leftovers(session, pid, &cancel)
    } else {
        0
    };
    // The test's process is not re-armed: forget it, so that a long run (a 1000-seed soak)
    // keeps nothing per finished test (ADR-011 A.2). A process that did not settle even when
    // cancelled stays where it is.
    session.forget(pid);
    (status, message, leftovers, Some(pid))
}

/// Whether `pid` exists and has not settled.
fn is_live(session: &Session, pid: Pid) -> bool {
    session
        .sched
        .slot(pid)
        .is_some_and(|slot| slot.state() != mt_sched::SlotState::Terminal)
}

/// After a test whose process `pid` did not settle (see the module documentation): records a
/// cancellation request in it (`cancel` is its request word) and in every independent child
/// started after it (`Ledger::request_cancel_since`; actor messages are the actors' business),
/// wakes them — each accepts the request at its next cancellation point and unwinds, its
/// `ensure:` blocks running — and runs them until they settled or the test's time limit passed
/// once more. Quiet: what the unwinding reports belongs to no test. Answers how many still live.
fn cancel_leftovers(session: &mut Session, pid: Pid, cancel: &AtomicBool) -> usize {
    let grace = Instant::now()
        + session
            .options
            .effective_timeout()
            .unwrap_or(PARALLEL_TIMEOUT);
    let quiet = session.reports.quiet.get();
    session.reports.quiet.set(true);
    cancel.store(true, Ordering::Release);
    let mut pids = vec![pid];
    pids.extend(session.interp.ledger.request_cancel_since(Pid(pid.0 + 1)));
    for &p in &pids {
        session.sched.wake(p);
    }
    for &p in &pids {
        if is_live(session, p)
            && matches!(
                session.run(p, Some(STEP_BUDGET), Some(grace)),
                Outcome::Timeout
            )
        {
            break;
        }
    }
    session.reports.quiet.set(quiet);
    pids.iter().filter(|p| is_live(session, **p)).count()
}

/// Runs `selector:` and then `runCase` in the test's process `pid`.
fn run_spawned(session: &mut Session, pid: Pid, deadline: Option<Instant>) -> (Status, String) {
    let case = match session.run(pid, Some(crate::session::STEP_BUDGET), deadline) {
        Outcome::Step(Step::Done(case)) => case,
        other => return (Status::Error, format!("selector: ended with {other:?}")),
    };
    let outcome = session.send_with(
        pid,
        case,
        "runCase",
        &[],
        Some(crate::session::STEP_BUDGET),
        deadline,
    );
    session.reports.quiet.set(false);
    match outcome {
        Ok(Outcome::Step(Step::Done(_))) => (Status::Passed, String::new()),
        Ok(Outcome::Step(Step::Terminated(Termination::Unhandled(exception)))) => {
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
                (Status::Error, report)
            }
        }
        Ok(Outcome::Step(Step::Terminated(Termination::Cancelled))) => {
            (Status::Error, "the process was cancelled".to_string())
        }
        Ok(Outcome::Step(Step::Error(error))) => {
            (Status::Error, format!("fatal interpreter error: {error}"))
        }
        Ok(Outcome::Looped) => (Status::Error, "step budget exhausted".to_string()),
        Ok(Outcome::Deadlock(report)) => (Status::Error, report),
        Ok(Outcome::Timeout) => (
            Status::Error,
            format!(
                "timeout after {} s ({})",
                session
                    .options
                    .effective_timeout()
                    .map_or(0.0, |limit| limit.as_secs_f64()),
                live_processes(session)
            ),
        ),
        Ok(Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch)) => {
            unreachable!("the executor runs through these")
        }
        Err(error) => (Status::Error, format!("cannot send runCase: {error}")),
    }
}

/// What the live processes are doing (the §31 diagnostic a timeout reports): `pid state[ wait]`
/// per process that is not terminal, and the remaining checkpoints of an installed script.
fn live_processes(session: &Session) -> String {
    let mut parts: Vec<String> = session
        .sched
        .snapshot()
        .into_iter()
        .filter(|p| p.state != mt_sched::SlotState::Terminal)
        .map(|p| match p.wait_kind {
            Some(kind) => format!("process {} {} on a {kind}", p.pid.0, p.state.name()),
            None => format!("process {} {}", p.pid.0, p.state.name()),
        })
        .collect();
    let status = session.sched.script_status();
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
    if let Some(last) = runs.last().filter(|r| r.leftovers > 0) {
        message.push_str(&format!(
            "; after seed {} {} of its processes still lived when cancelled, the remaining seeds \
             were not run",
            last.seed, last.leftovers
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
        turns: runs.iter().map(|r| r.turns.len()).sum(),
        spawned_turns: runs
            .iter()
            .flat_map(|r| &r.turns)
            .filter(|turn| turn.spawned_by_test)
            .count(),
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
        let stop = result.leftovers > 0;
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

/// The line `manytalk test` prints for `result`: `Package.Class>>selector ... ok`, `skipped:
/// reason`, `FAIL: message` or `ERROR: message` (the message's first line), and in a soak the seeds
/// run and the test's wall time over them, `[1000 seeds, 12.345 s]` (ADR-022 J row 8).
fn result_line(result: &TestResult, soak: bool) -> String {
    let first = || result.message.lines().next().unwrap_or("").to_owned();
    let outcome = match result.status {
        Status::Passed => "ok".to_string(),
        Status::Skipped => format!("skipped: {}", first()),
        Status::Failed => format!("FAIL: {}", first()),
        Status::Error => format!("ERROR: {}", first()),
    };
    if soak {
        format!(
            "{} ... {outcome} [{} seeds, {:.3} s]",
            result.name,
            result.seeds_run,
            result.duration.as_secs_f64()
        )
    } else {
        format!("{} ... {outcome}", result.name)
    }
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
         of actors the test spawned, after {} test(s) — a report, not a failure (ADR-022 J row 8):",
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

/// The version-1 results document of `docs/conformance.md` with the M2 additions.
fn results_json(
    image: &str,
    started: &str,
    duration_ms: u128,
    options: &RuntimeOptions,
    results: &[TestResult],
) -> String {
    let mut out = String::new();
    out.push_str("{\n  \"version\": 1,\n  \"run\": {\n");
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
        out.push('}');
        out.push_str(if i + 1 < results.len() { ",\n" } else { "\n" });
    }
    out.push_str("  ]\n}\n");
    out
}

/// Runs the command.
pub fn run(args: &TestArgs) -> ExitCode {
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
    *session.settings.data_root.borrow_mut() = Some(scratch.path().to_path_buf());
    session.warn_if_pre_boot("test");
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
        filters: &args.filters,
    };
    let tests: Vec<TestMethod> = test_methods(&mut session, &keep);
    if tests.is_empty() {
        errln!("manytalk test: no test matches");
        return ExitCode::from(1);
    }
    let seeds: Vec<u64> = args.runtime.seed_range().collect();
    let soak = args.runtime.seeds.is_some();
    // ADR-022 J row 8: a soak's per-test budget, `--test-budget` times the per-test limit.
    let budget = args.runtime.test_budget_limit();
    // The spawn serial from which the runner counts the idle actors the tests leave, until it
    // collects (`run_test`; ADR-023 D.4).
    let mut idle_since = session.interp.ledger.next_actor_serial();
    let mut results: Vec<TestResult> = Vec::with_capacity(tests.len());
    let (mut passed, mut failed, mut errors, mut skipped) = (0usize, 0usize, 0usize, 0usize);
    for test in &tests {
        let began = Instant::now();
        let (runs, spent) = match test.unselectable {
            // The class's selection failed (slice WS-K64): no seed runs, the entry is the error.
            Some(_) => (Vec::new(), false),
            None => run_seeds(
                &seeds,
                budget,
                || began.elapsed(),
                |seed| {
                    session.reseed(seed);
                    run_test(&mut session, test, seed, &mut idle_since)
                },
            ),
        };
        let mut result = aggregate(&test.name, &runs);
        if let Some(message) = &test.unselectable {
            result.message = message.clone();
        }
        result.duration = began.elapsed();
        if spent && let (Some(last), Some(limit)) = (runs.last(), args.runtime.effective_timeout())
        {
            spend_budget(&mut result, last.seed, args.runtime.test_budget, limit);
        }
        match result.status {
            Status::Passed => passed += 1,
            Status::Skipped => skipped += 1,
            Status::Failed => failed += 1,
            Status::Error => errors += 1,
        }
        outln!("{}", result_line(&result, soak));
        results.push(result);
    }
    session.drain_transcript(
        session
            .options
            .effective_timeout()
            .map(|limit| Instant::now() + limit),
    );
    let transcript = session.reports.transcript.borrow();
    if !transcript.is_empty() {
        outln!("transcript:");
        outln!("{}", String::from_utf8_lossy(&transcript).trim_end());
    }
    drop(transcript);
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
    outln!(
        "{} tests: {passed} passed, {failed} failed, {errors} errors, {skipped} skipped ({:.3} s{seeds_summary})",
        tests.len(),
        clock.elapsed().as_secs_f64()
    );
    for line in leftover_report(&results) {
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
    session.stop_workers();
    if let Some(output) = &args.output
        && args.coverage
    {
        let json = results_json(
            &image.display().to_string(),
            &iso8601(started_at),
            clock.elapsed().as_millis(),
            &args.runtime,
            &results,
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
            leftovers: 0,
            turns: vec![],
        }
    }

    fn turn(pid: u64, actor: &str, spawned_by_test: bool) -> LeftoverTurn {
        LeftoverTurn {
            pid,
            actor: actor.into(),
            spawned_by_test,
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
            &[result("P.C>>testA", Status::Passed, ""), failing],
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
        let doc = results_json("k", "t", 1, &options, &[aggregated]);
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
        let doc = results_json("k", "t", 1, &RuntimeOptions::default(), &[single]);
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
        let timed_out = |seed, leftovers| SeedResult {
            leftovers,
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
                "; after seed 2 3 of its processes still lived when cancelled, the remaining \
                 seeds were not run"
            ),
            "{}",
            stopped.message
        );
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
        let doc = results_json("k", "t", 1, &RuntimeOptions::default(), &[skipped]);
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
        let doc = results_json("k", "t", 1, &RuntimeOptions::default(), &[slow]);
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
        let doc = results_json("k", "t", 1, &options, &[stopped]);
        assert!(doc.contains("\"status\": \"error\""), "{doc}");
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
            std::slice::from_ref(&aggregated),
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
                 actors the test spawned, after 1 test(s) — a report, not a failure (ADR-022 J \
                 row 8):"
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
}
