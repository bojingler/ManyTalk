//! `manytalk test`: run the image's SUnit tests, one fresh process per test method under the
//! reference executor, once per seed, and optionally write the version-1 results file of
//! `docs/conformance.md` with the M2 additions (ADR-011 A.1 "Seeds").
//!
//! Test classes are the class objects of the `CLASS_TABLE` whose superclass chain contains
//! `TestCase` (not `TestCase` itself); their test selectors are the unary `test*` selectors of
//! every class in the chain except `TestCase` (as `TestCase class >> testSelectors` does). A
//! test runs as `(Class selector: #sel) runCase` in a process of its own against the post-boot
//! image (no initialisation here, ADR-009); other processes the test creates (futures, tasks)
//! run interleaved under the scheduler with the quantum and the choices the seed decides. Under
//! the reference executor sleeps end on the virtual clock (`mt_sched::Clock::Virtual`, ADR-011
//! notes "WS-K3"): as soon as nothing else can run and no service operation is pending, so a
//! test's interleaving, sleeps included, is a function of its seed; `--parallel` sleeps in real
//! time.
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
//! `checkpoints` (the names passed, in order).
//!
//! `Transcript` output is asynchronous since M3 (the `Transcript` service actor, ADR-017 J): after
//! every test — once its trace is read — and before the transcript section, the runner drains
//! the service ([`Session::drain_transcript`]), so the section holds every test's output, in
//! order per sender, and no transcript turn of one test runs inside the next.
//!
//! After the drain the runner closes the actors the test spawned that are still accepting and
//! idle (`Ledger::close_idle_actors_since`, ADR-017 amendment "M4 slice 0"): their records are
//! reclaimed, so a run of many seeds keeps only the image's actors and those still busy, and
//! `--ledger-actors` bounds the actors of one test rather than those of the whole run.
//!
//! A test whose process does not settle — a timeout, a deadlock, an exhausted step budget —
//! leaves its processes behind in the one session every test shares. The runner cancels them
//! (its own process and every independent child started after it, §8.1) and runs them for the
//! test's time limit again so they settle; should some still live after that, the test's
//! remaining seeds are not run and its message says so. Otherwise the leftovers keep the
//! workers busy while the next seeds run, and a test whose operations stop the world (claims,
//! managed discards) then times out seed after seed while the leftovers pile up.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use mt_boot::{ImageView, class_index_of};
use mt_core::layout::class_object;
use mt_core::{ClassIndex, Pid};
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
    /// contains one of them (all tests when there is none). The parallel soak of
    /// `docs/conformance.md` selects its packages this way.
    pub filters: Vec<String>,
    /// `--coverage`: write the results file.
    pub coverage: bool,
    /// `-o FILE`: where the results go.
    pub output: Option<PathBuf>,
    /// The runtime flags (`--seed`, `--seeds`, `--timeout`, ...).
    pub runtime: RuntimeOptions,
}

/// One test method of the image. The class is kept as its class-table index, never as an
/// oop: objects move at every collection, and the class record is updated by the collector.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TestMethod {
    class: ClassIndex,
    name: String,
    selector: String,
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
    /// Checkpoints passed, recorded for a failing entry.
    checkpoints: Vec<String>,
    /// Processes of the run still live after the runner cancelled them: the test's remaining
    /// seeds are not run.
    leftovers: usize,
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
}

/// Every test method of the image, sorted by name.
fn test_methods(session: &Session) -> Vec<TestMethod> {
    let Ok(view) = ImageView::new(&session.heap) else {
        return Vec::new();
    };
    let nil = view.nil();
    let mut methods = Vec::new();
    for class in view.class_table() {
        if view.slot(class, class_object::THIS_CLASS) != Some(nil) {
            continue;
        }
        let chain = view.superclass_chain(class);
        let names: Vec<String> = chain
            .iter()
            .map(|c| view.class_name(*c).unwrap_or_default())
            .collect();
        let Some(test_case) = names.iter().position(|n| n == "TestCase") else {
            continue;
        };
        let class_name = names.last().cloned().unwrap_or_default();
        if class_name == "TestCase" {
            continue;
        }
        let package = view
            .slot(class, class_object::PACKAGE)
            .and_then(|p| view.text(p))
            .unwrap_or_default();
        let mut selectors = BTreeSet::new();
        for (c, name) in chain.iter().zip(&names) {
            if name == "TestCase" || chain.iter().position(|x| x == c) < Some(test_case) {
                continue;
            }
            for selector in view.selectors(*c) {
                if selector.starts_with("test") && !selector.contains(':') {
                    selectors.insert(selector);
                }
            }
        }
        let Some(index) = class_index_of(&view, class) else {
            continue;
        };
        for selector in selectors {
            methods.push(TestMethod {
                class: index,
                name: format!("{package}.{class_name}>>{selector}"),
                selector,
            });
        }
    }
    methods.sort_by(|a, b| a.name.cmp(&b.name));
    methods
}

/// Runs one test in a fresh process under `seed`.
fn run_test(session: &mut Session, test: &TestMethod, seed: u64) -> SeedResult {
    // The actors the test spawns are those accepted after this mark.
    let actors = session.interp.ledger.next_actor_serial();
    // `MANYTALK_LEDGER_WATCH`: name the test after which an endpoint record stays live (a
    // diagnostic for leak hunts; docs/development.md).
    let watched = std::env::var_os("MANYTALK_LEDGER_WATCH")
        .is_some()
        .then(|| session.interp.ledger.counts().endpoints);
    let (status, message, leftovers) = run_test_once(session, test);
    // A test that left a script installed (it ended inside `runSchedule:during:` without the
    // ensure block running) must not constrain the next one; neither must a fault governor whose
    // `during:` block ended with the test's process.
    if session.sched.has_script() {
        session.sched.uninstall_script();
    }
    session.interp.clear_fault_scope();
    let orders = session.sched.take_completed_scripts();
    // The checkpoints and the seed prefix belong to a failing entry; a skip carries its plain
    // reason (`--require-soak` lists it).
    let checkpoints = if status.is_failing() {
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
    // The idle actors the test left behind are closed and reclaimed (ADR-017 amendment "M4
    // slice 0"): a finished test's actors are not meant to outlive it, and unreachable idle
    // actors are not reclaimed otherwise (that needs weak references), so a long run of seeds
    // keeps no record of them and `RuntimeDiagnostics actors` stays as short as one test's
    // actors. An idle actor's closing drains, wakes, reports and cancels nothing (§15.7); a busy
    // one is left as it is.
    session.interp.ledger.close_idle_actors_since(actors);
    if let Some(before) = watched {
        let after = session.interp.ledger.counts();
        if after.endpoints > before {
            eprintln!(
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
    }
}

fn run_test_once(session: &mut Session, test: &TestMethod) -> (Status, String, usize) {
    let Some(selector_selector) = session.symbol("selector:") else {
        return (Status::Error, "the image has no #selector:".to_string(), 0);
    };
    let Some(selector) = session.symbol(&test.selector) else {
        return (Status::Error, "the selector is not interned".to_string(), 0);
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
            Err(error) => return (Status::Error, format!("cannot start: {error}"), 0),
        };
    let cancel = process.cancel.handle();
    let pid = match session.admit(process) {
        Ok(pid) => pid,
        Err(error) => return (Status::Error, format!("cannot start: {error}"), 0),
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
    (status, message, leftovers)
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

/// The worst outcome of `runs` (all of one test), with the message of the first failing seed.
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
    TestResult {
        name: name.to_owned(),
        status: worst,
        message,
        seeds_run: runs.len(),
        failed_seeds,
        orders,
        checkpoints: first_bad.map(|r| r.checkpoints.clone()).unwrap_or_default(),
    }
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
        if result.status != Status::Passed && !result.checkpoints.is_empty() {
            out.push_str(", \"checkpoints\": ");
            out.push_str(&json_strings(&result.checkpoints));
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
        eprintln!("manytalk test: --coverage needs -o <results.json>");
        return ExitCode::from(2);
    }
    let image = match ensure_image(args.image.as_deref(), "test") {
        Ok(image) => image,
        Err(message) => {
            eprintln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    let mut session = match Session::open_with(&image, false, &args.runtime) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    session.warn_if_pre_boot("test");
    let started_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let clock = Instant::now();
    let tests: Vec<TestMethod> = test_methods(&session)
        .into_iter()
        .filter(|t| {
            args.filters.is_empty() || args.filters.iter().any(|f| t.name.contains(f.as_str()))
        })
        .collect();
    if tests.is_empty() {
        eprintln!("manytalk test: no test matches");
        return ExitCode::from(1);
    }
    let seeds: Vec<u64> = args.runtime.seed_range().collect();
    let soak = args.runtime.seeds.is_some();
    let mut results: Vec<TestResult> = Vec::with_capacity(tests.len());
    let (mut passed, mut failed, mut errors, mut skipped) = (0usize, 0usize, 0usize, 0usize);
    for test in &tests {
        let mut runs = Vec::with_capacity(seeds.len());
        for &seed in &seeds {
            session.reseed(seed);
            let run = run_test(&mut session, test, seed);
            let stop = run.leftovers > 0;
            runs.push(run);
            if stop {
                break;
            }
        }
        let result = aggregate(&test.name, &runs);
        let seeds_note = if soak {
            format!(" [{} seeds]", result.seeds_run)
        } else {
            String::new()
        };
        match result.status {
            Status::Passed => {
                passed += 1;
                println!("{} ... ok{seeds_note}", test.name);
            }
            Status::Skipped => {
                skipped += 1;
                println!(
                    "{} ... skipped: {}",
                    test.name,
                    result.message.lines().next().unwrap_or("")
                );
            }
            Status::Failed => {
                failed += 1;
                println!(
                    "{} ... FAIL: {}",
                    test.name,
                    result.message.lines().next().unwrap_or("")
                );
            }
            Status::Error => {
                errors += 1;
                println!(
                    "{} ... ERROR: {}",
                    test.name,
                    result.message.lines().next().unwrap_or("")
                );
            }
        }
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
        println!("transcript:");
        println!("{}", String::from_utf8_lossy(&transcript).trim_end());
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
    println!(
        "{} tests: {passed} passed, {failed} failed, {errors} errors, {skipped} skipped ({:.3} s{seeds_summary})",
        tests.len(),
        clock.elapsed().as_secs_f64()
    );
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
            eprintln!("manytalk test: cannot create {}: {error}", parent.display());
            return ExitCode::from(1);
        }
        if let Err(error) = std::fs::write(output, json) {
            eprintln!("manytalk test: cannot write {}: {error}", output.display());
            return ExitCode::from(1);
        }
        println!("results written to {}", output.display());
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
                "{\"test\": \"P.C>>testA\", \"status\": \"passed\", \"seed\": 1, \"orders\": []}"
            ),
            "{doc}"
        );
        assert!(doc.contains("\"status\": \"failed\", \"message\": \"[seed 1] boom\", \"seed\": 1, \"orders\": [\"aThenB\"], \"checkpoints\": [\"a\", \"b\"]}"), "{doc}");
    }

    #[test]
    fn soak_results_aggregate_the_worst_outcome_over_seeds() {
        let runs = vec![
            SeedResult {
                seed: 3,
                status: Status::Passed,
                message: String::new(),
                orders: vec!["x".into()],
                checkpoints: vec![],
                leftovers: 0,
            },
            SeedResult {
                seed: 4,
                status: Status::Error,
                message: "[seed 4] deadlock: parked at #a waiting for #b".into(),
                orders: vec!["x".into(), "y".into()],
                checkpoints: vec!["a".into()],
                leftovers: 0,
            },
            SeedResult {
                seed: 5,
                status: Status::Failed,
                message: "[seed 5] Assertion failed".into(),
                orders: vec![],
                checkpoints: vec!["a".into(), "b".into()],
                leftovers: 0,
            },
        ];
        let aggregated = aggregate("P.C>>testX", &runs);
        assert_eq!(aggregated.status, Status::Error);
        assert_eq!(aggregated.seeds_run, 3);
        assert_eq!(aggregated.failed_seeds, vec![4, 5]);
        assert_eq!(aggregated.orders, vec!["x", "y"]);
        assert_eq!(aggregated.checkpoints, vec!["a"]);
        assert!(aggregated.message.starts_with("[seed 4] deadlock"));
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
        let all_passed = aggregate(
            "P.C>>testY",
            &[SeedResult {
                seed: 1,
                status: Status::Passed,
                message: String::new(),
                orders: vec![],
                checkpoints: vec![],
                leftovers: 0,
            }],
        );
        assert_eq!(all_passed.status, Status::Passed);
        assert!(all_passed.failed_seeds.is_empty() && all_passed.message.is_empty());
        assert_eq!(aggregate("P.C>>testZ", &[]).status, Status::Error);
    }

    #[test]
    fn a_run_stopped_by_live_leftovers_says_so() {
        let timed_out = |seed, leftovers| SeedResult {
            seed,
            status: Status::Error,
            message: format!("[seed {seed}] timeout after 10 s (process 9 running)"),
            orders: vec![],
            checkpoints: vec![],
            leftovers,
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
    }

    #[test]
    fn skipped_tests_keep_their_reason_and_never_count_as_failed() {
        let skip = |seed| SeedResult {
            seed,
            status: Status::Skipped,
            message: "needs feature fault-injection".into(),
            orders: vec![],
            checkpoints: vec![],
            leftovers: 0,
        };
        // Every seed skipped: the entry is skipped with its plain reason, no failed seeds.
        let skipped = aggregate("P.C>>testFi", &[skip(1), skip(2)]);
        assert_eq!(skipped.status, Status::Skipped);
        assert_eq!(skipped.message, "needs feature fault-injection");
        assert!(skipped.failed_seeds.is_empty());
        assert_eq!(skipped.seeds_run, 2);
        // A pass outranks a skip, a failure outranks both (error > failed > passed > skipped).
        let passed = SeedResult {
            seed: 3,
            status: Status::Passed,
            message: String::new(),
            orders: vec![],
            checkpoints: vec![],
            leftovers: 0,
        };
        assert_eq!(
            aggregate("P.C>>testMixed", &[skip(1), passed]).status,
            Status::Passed
        );
        assert!(Status::Skipped < Status::Passed && Status::Passed < Status::Failed);
        assert!(!Status::Skipped.is_failing() && Status::Error.is_failing());
        let doc = results_json("k", "t", 1, &RuntimeOptions::default(), &[skipped]);
        assert!(
            doc.contains(
                "{\"test\": \"P.C>>testFi\", \"status\": \"skipped\", \"message\": \"needs feature fault-injection\", \"seed\": 1, \"orders\": []}"
            ),
            "{doc}"
        );
    }
}
