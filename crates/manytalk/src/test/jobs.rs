//! `manytalk test --jobs N` (slice WS-K86; the profiling round's item B1, the administrator's
//! decision D187): the run's tests in N sessions side by side, each a process of its own.
//!
//! # Two kinds of process of one binary
//!
//! The process the person starts is the **parent**. It opens its session and selects the tests as a
//! run of one job does (the class asks of slice WS-K64 included), and runs first, in that session
//! and one at a time, the tests whose method declares `<runsAlone>` ([`super::RUNS_ALONE`]: a test
//! that times itself by the wall clock, or runs under a limit in real time a loaded machine could
//! reach) and the error entries of a failed selection, which run no seed. Then it plans the other
//! tests' shares ([`plan`]) for at most [`SESSIONS_PER_THREAD`] sessions per hardware thread (each
//! holds two of the parent's file descriptors) and starts one **child** per share: its own binary
//! ([`std::env::current_exe`]) with its own arguments, so that every runtime option and variable is
//! the child's too, and [`SHARD_ENV`] set to the share's number. The child reads one line from its
//! standard input, the **start line** (JSON: the image the parent opened, and each test of its
//! share by class-table index, its class's qualified name, selector, name and category, so that the
//! child selects nothing and asks no class), opens a session of its own from that image — and runs
//! none of its tests, exiting 1, unless each index holds the class named, so that an image replaced
//! meanwhile never runs other methods under the parent's names — and runs its share in name order
//! as a run of one job runs its tests — seeds, limits, budgets, knock-ons and fresh sessions alike.
//! It writes one line per test to its standard output, `r ` and the test's aggregate as JSON, and
//! at its end `e ` and the replacements of its session and its transcript; its standard error is
//! the parent's. The start line travels through the pipe, never on a command line, so that no
//! system's limit of a command line's length bounds a share. A child whose standard input ends —
//! its parent gone — ends at once.
//!
//! # What the parent makes of them
//!
//! The parent prints each test's line as its child reports it, through the same
//! [`super::result_line`] as a run of one job, and then the transcript (its own session's, then the
//! children's in the order of their shares), the summary and the reports of a run of one job
//! (`leftover turns`, `fresh sessions`, `knock-ons`, `slow at size`); the summary line adds `--jobs
//! N: A alone, then K sessions side by side`. The results file has the schema of a run of one job,
//! its entries in the order of their names; the exit status is the merged run's. A child that ends
//! before it reported its share — a panic, an abort of a test build's verifier, a signal — is named
//! after the reports with the tests it did not report, and the run ends with its status (128 plus
//! the signal's number for a signal), writing no results file, as a run of one job that ends so
//! writes none.
//!
//! # The plan
//!
//! Units are the test classes, a class's tests together in one share, except that a class whose
//! estimate exceeds the run's total over N is split into its tests: one class holds a third of
//! today's suite (`McpEndpointTest`, 17.7 s of 56 s on the release machine), so whole classes could
//! never come near N sessions' time. The units go longest first to the share with the least time
//! planned so far (longest processing time first), and each share runs its tests in name order, the
//! order a run of one job runs them in. The estimates are the `duration_ms` of an earlier results
//! file of the same tests — `--timings FILE`, else the file `-o` names when an earlier run left it
//! there — a test the file does not name counting the median of those it names. Without such a file
//! the tests are dealt out in name order, one to each share in turn: the classes that take the most
//! time are also those with the most tests, so their tests spread over every share.

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mt_boot::ImageView;
use mt_core::ClassIndex;
use mt_core::layout::class_object;

use crate::journal::json::{self, Value};
use crate::session::Session;

use super::{
    KnockOn, Limits, Outliving, Renewal, Runner, Status, Tally, TestArgs, TestMethod, TestResult,
};

/// The variable that makes a `manytalk test` process one of a parent's sessions under `--jobs`:
/// the number of its share, from 1. Set by the parent for each child; not for people — a process
/// started with it waits for its parent's start line and exits 1 without one. Any other value
/// than a number from 1 is unset.
pub const SHARD_ENV: &str = "MANYTALK_TEST_SHARD";

/// A test knob of every debug build (`MANYTALK_TEST_SHARD_ABORT=N`): the session of share N
/// aborts once it reported its first test, so that `tests/test_cmd.rs` sees the parent's report of
/// a session that ended early. The shipped binary reads no such variable.
const ABORT_ENV: &str = "MANYTALK_TEST_SHARD_ABORT";

/// The most sessions side by side per hardware thread (the review of 70773fe4): every session
/// holds two of the parent's file descriptors for the run, its pipes, so that `--jobs 1024`
/// would need more than two thousand, beyond macOS's default soft limit of 256, where the
/// sessions past about 120 failed to start. Twice the threads keeps a machine busy while one
/// session opens its image or waits, and stays within that limit up to 60 threads.
const SESSIONS_PER_THREAD: usize = 2;

/// The sessions a run of `--jobs jobs` starts at most on a machine of `threads` hardware
/// threads: `jobs`, capped at [`SESSIONS_PER_THREAD`] per thread (at least 2).
fn session_cap(jobs: u32, threads: usize) -> usize {
    (jobs as usize).min(threads.saturating_mul(SESSIONS_PER_THREAD).max(2))
}

/// The share this process runs as a parent's child, read from [`SHARD_ENV`].
pub(super) fn shard_number() -> Option<u32> {
    std::env::var(SHARD_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|n| *n >= 1)
}

/// A run under `--jobs` above 1: the parent's side.
pub(super) struct Run<'a> {
    pub args: &'a TestArgs,
    /// The image the parent opened: the children open it too.
    pub image: &'a Path,
    pub seeds: &'a [u64],
    /// A soak's per-test budget (ADR-022 J row 8).
    pub budget: Option<Duration>,
    pub soak: bool,
}

/// What the sessions side by side gave the run's end.
pub(super) struct Sharded {
    /// The tests the parent ran alone first: those that declare `<runsAlone>`, not a failed
    /// selection's error entries, which it reports first too.
    alone: usize,
    /// The sessions side by side.
    sessions: usize,
    /// Their transcripts, in the order of their shares.
    pub transcript: Vec<u8>,
    /// Their replacements (slice WS-K77), in the order of their shares.
    pub renewals: Vec<Renewal>,
    /// A line per child that ended before it reported its share.
    pub broken: Vec<String>,
    /// The status the run ends with when one did.
    pub exit: Option<u8>,
}

impl Sharded {
    /// What the summary line adds: `, --jobs 8: 3 alone, then 8 sessions side by side`.
    pub fn summary(&self, jobs: u32) -> String {
        format!(
            ", --jobs {jobs}: {} alone, then {} session{} side by side",
            self.alone,
            self.sessions,
            if self.sessions == 1 { "" } else { "s" }
        )
    }
}

/// The estimates of an earlier results file: each test's `duration_ms` by name, and their median
/// for a test it does not name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Timings {
    by_name: BTreeMap<String, u64>,
    median: u64,
}

impl Timings {
    /// The estimates of the results document `text` (`docs/maintain/conformance.md`'s version 1): `Err`
    /// when it is no JSON, has no `results`, or names no test with a duration.
    pub(super) fn parse(text: &[u8]) -> Result<Timings, String> {
        let document = json::parse_message(text).map_err(|error| format!("no JSON: {error}"))?;
        let results = document
            .get("results")
            .and_then(Value::as_array)
            .ok_or("no `results` array")?;
        let mut by_name = BTreeMap::new();
        for entry in results {
            let (Some(name), Some(duration)) = (
                entry.get("test").and_then(Value::as_str),
                entry.get("duration_ms").and_then(milliseconds),
            ) else {
                continue;
            };
            by_name.insert(name.to_string(), duration);
        }
        let mut durations: Vec<u64> = by_name.values().copied().collect();
        if durations.is_empty() {
            return Err("no test with a `duration_ms`".to_string());
        }
        durations.sort_unstable();
        Ok(Timings {
            median: durations[durations.len() / 2],
            by_name,
        })
    }

    /// The estimate of the test `name`: its duration, else the median; at least 1 ms, so that a
    /// share's count of tests weighs too.
    fn estimate(&self, name: &str) -> u64 {
        self.by_name
            .get(name)
            .copied()
            .unwrap_or(self.median)
            .max(1)
    }
}

/// A `duration_ms`: an integer, or a number written otherwise, as milliseconds.
fn milliseconds(value: &Value) -> Option<u64> {
    match value {
        Value::Int(n) => u64::try_from(*n).ok(),
        Value::Number(text) => text
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
            .map(|n| n as u64),
        _ => None,
    }
}

/// The plan of a run's sessions side by side ([`plan`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Each session's share, indices into the planned names, in name order.
    pub shares: Vec<Vec<usize>>,
    /// Each share's estimate in milliseconds, when timings planned them.
    pub loads: Option<Vec<u64>>,
}

/// The shares of `names` — the tests the sessions side by side run, in name order — for `jobs`
/// sessions (the module documentation): with `timings` the test classes longest first to the
/// share with the least planned, a class whose estimate exceeds the total over `jobs` split into
/// its tests; without, the tests dealt out in name order. Never more shares than units, and no
/// empty one.
pub(super) fn plan(names: &[&str], timings: Option<&Timings>, jobs: usize) -> Plan {
    let jobs = jobs.max(1);
    if names.is_empty() {
        return Plan {
            shares: Vec::new(),
            loads: None,
        };
    }
    let Some(timings) = timings else {
        let count = jobs.min(names.len());
        let mut shares = vec![Vec::new(); count];
        for i in 0..names.len() {
            shares[i % count].push(i);
        }
        return Plan {
            shares,
            loads: None,
        };
    };
    let estimates: Vec<u64> = names.iter().map(|name| timings.estimate(name)).collect();
    let total: u64 = estimates.iter().sum();
    let fair = total.div_ceil(jobs as u64);
    // The classes, by `Package.Class`, each with its tests in name order.
    let mut classes: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, name) in names.iter().enumerate() {
        classes.entry(class_part(name)).or_default().push(i);
    }
    let mut units: Vec<(u64, Vec<usize>)> = Vec::new();
    for tests in classes.into_values() {
        let estimate: u64 = tests.iter().map(|&i| estimates[i]).sum();
        if estimate > fair && tests.len() > 1 {
            units.extend(tests.into_iter().map(|i| (estimates[i], vec![i])));
        } else {
            units.push((estimate, tests));
        }
    }
    // Longest first; between equals, the first in name order first.
    units.sort_by(|a, b| b.0.cmp(&a.0).then(a.1[0].cmp(&b.1[0])));
    let count = jobs.min(units.len());
    let mut shares = vec![Vec::new(); count];
    let mut loads = vec![0u64; count];
    for (estimate, tests) in units {
        let least = (0..count).min_by_key(|&j| (loads[j], j)).unwrap_or(0);
        shares[least].extend(tests);
        loads[least] += estimate;
    }
    for share in &mut shares {
        share.sort_unstable();
    }
    Plan {
        shares,
        loads: Some(loads),
    }
}

impl Run<'_> {
    /// Runs `tests`, the selection, under `--jobs`: those that run alone in `runner`'s session
    /// first, then the others' shares in sessions side by side, every result recorded in `tally` as
    /// it comes. `Err` with the status when the run cannot begin: an explicit `--timings` file
    /// that cannot be read.
    pub(super) fn tests(
        &self,
        runner: &mut Runner,
        tests: &[TestMethod],
        tally: &mut Tally,
    ) -> Result<Sharded, ExitCode> {
        let (timings, source) = self.timings()?;
        // A failed selection's entries run no seed and the tests that declare `<runsAlone>` want
        // the machine as alone: both here, first.
        let (first, side): (Vec<&TestMethod>, Vec<&TestMethod>) = tests
            .iter()
            .partition(|test| test.alone || test.unselectable.is_some());
        let alone = first
            .iter()
            .filter(|test| test.unselectable.is_none())
            .count();
        let entries = first.len() - alone;
        let threads = std::thread::available_parallelism().map_or(8, std::num::NonZero::get);
        let jobs = session_cap(self.args.jobs, threads);
        if jobs < self.args.jobs as usize {
            errln!(
                "manytalk test: --jobs {}: at most {jobs} sessions side by side on this machine \
                 ({SESSIONS_PER_THREAD} for each of its {threads} hardware threads)",
                self.args.jobs
            );
        }
        let names: Vec<&str> = side.iter().map(|test| test.name.as_str()).collect();
        let plan = plan(&names, timings.as_ref(), jobs);
        let planned = match (&source, &plan.loads) {
            (Some(path), Some(loads)) => format!(
                "planned from {} (the longest share about {:.1} s of {:.1} s)",
                path.display(),
                loads.iter().max().copied().unwrap_or(0) as f64 / 1000.0,
                loads.iter().sum::<u64>() as f64 / 1000.0
            ),
            _ => "dealt out in name order (no timings: `--timings` or the `-o` file of an earlier \
                  run plans them)"
                .to_string(),
        };
        let entries = match entries {
            0 => String::new(),
            n => format!(
                " (and {n} error entr{} of the selection)",
                if n == 1 { "y" } else { "ies" }
            ),
        };
        errln!(
            "manytalk test: --jobs {}: {alone} test(s) alone first{entries}, then {} in {} \
             session(s) side by side, {planned}",
            self.args.jobs,
            side.len(),
            plan.shares.len()
        );
        for test in &first {
            let result =
                runner.run_one(test, self.seeds, self.budget, self.args.runtime.test_budget);
            tally.record(result, self.soak);
        }
        let mut sharded = Sharded {
            alone,
            sessions: plan.shares.len(),
            transcript: Vec::new(),
            renewals: Vec::new(),
            broken: Vec::new(),
            exit: None,
        };
        if plan.shares.is_empty() {
            return Ok(sharded);
        }
        let shares: Vec<Vec<&TestMethod>> = plan
            .shares
            .iter()
            .map(|share| share.iter().map(|&i| side[i]).collect())
            .collect();
        self.side_by_side(&shares, tally, &mut sharded);
        Ok(sharded)
    }

    /// The estimates and the file they came from: `--timings`, whose failure ends the run (exit
    /// 1), else the file `-o` names when it exists and reads, else none.
    fn timings(&self) -> Result<(Option<Timings>, Option<PathBuf>), ExitCode> {
        if let Some(path) = &self.args.timings {
            return match std::fs::read(path)
                .map_err(|error| error.to_string())
                .and_then(|text| Timings::parse(&text))
            {
                Ok(timings) => Ok((Some(timings), Some(path.clone()))),
                Err(error) => {
                    errln!("manytalk test: --timings {}: {error}", path.display());
                    Err(ExitCode::from(1))
                }
            };
        }
        let Some(path) = self.args.output.as_ref().filter(|_| self.args.coverage) else {
            return Ok((None, None));
        };
        let Ok(text) = std::fs::read(path) else {
            return Ok((None, None));
        };
        match Timings::parse(&text) {
            Ok(timings) => Ok((Some(timings), Some(path.clone()))),
            Err(error) => {
                errln!(
                    "manytalk test: --jobs: {} plans nothing ({error}); the tests are dealt out",
                    path.display()
                );
                Ok((None, None))
            }
        }
    }

    /// Starts a child per share, records what each reports as it comes, and waits for them all.
    fn side_by_side(&self, shares: &[Vec<&TestMethod>], tally: &mut Tally, sharded: &mut Sharded) {
        let (events, received) = mpsc::channel::<(usize, Option<Vec<u8>>)>();
        let mut children: Vec<Option<(Child, ChildStdin)>> = Vec::new();
        let mut states: Vec<ShareState> = Vec::new();
        for (index, share) in shares.iter().enumerate() {
            let mut state = ShareState::new(share);
            match self.spawn(index, share, &events) {
                Ok(child) => children.push(Some(child)),
                Err(error) => {
                    state.failure = Some(format!("could not start: {error}"));
                    children.push(None);
                }
            }
            states.push(state);
        }
        drop(events);
        // Every reader thread sends its child's lines and then `None`; the channel ends once
        // all of them have.
        while let Ok((index, line)) = received.recv() {
            let state = &mut states[index];
            let Some(line) = line else {
                state.closed = true;
                continue;
            };
            match line.split_first_chunk::<2>() {
                Some((b"r ", record)) => match decode_result(record) {
                    Ok(result) => {
                        state.reported.push(result.name.clone());
                        tally.record(result, self.soak);
                    }
                    Err(error) => {
                        state.failure.get_or_insert(format!(
                            "sent a result the run could not read ({error})"
                        ));
                    }
                },
                Some((b"e ", end)) => match decode_end(end) {
                    Ok((renewals, transcript)) => state.end = Some((renewals, transcript)),
                    Err(error) => {
                        state
                            .failure
                            .get_or_insert(format!("sent an end the run could not read ({error})"));
                    }
                },
                // Nothing else is written there; should something be, it is the run's output.
                _ => outln!("{}", String::from_utf8_lossy(&line)),
            }
        }
        for (index, (child, state)) in children.into_iter().zip(&mut states).enumerate() {
            if let Some((mut child, input)) = child {
                let status = child.wait();
                // Its standard input ends only now, so that it never takes its parent for gone.
                drop(input);
                match status {
                    Ok(status) if status.success() && state.end.is_some() => {}
                    Ok(status) => {
                        state.status = Some(status);
                        state.failure.get_or_insert(if status.success() {
                            "without its end line".to_string()
                        } else {
                            String::new()
                        });
                    }
                    Err(error) => {
                        state
                            .failure
                            .get_or_insert(format!("could not be waited for: {error}"));
                    }
                }
            }
            if let Some((renewals, transcript)) = state.end.take() {
                sharded.renewals.extend(renewals);
                sharded.transcript.extend_from_slice(transcript.as_bytes());
            }
            if state.reported.len() < state.assigned.len() && state.failure.is_none() {
                state.failure = Some(String::new());
            }
            if let Some(failure) = &state.failure {
                sharded.broken.push(state.report(index, failure));
                sharded.exit.get_or_insert(exit_status(state.status));
            }
        }
    }

    /// Starts the child of share `index` with its start line, and a thread that sends its lines
    /// to `events`.
    fn spawn(
        &self,
        index: usize,
        share: &[&TestMethod],
        events: &mpsc::Sender<(usize, Option<Vec<u8>>)>,
    ) -> Result<(Child, ChildStdin), String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let image = self
            .image
            .to_str()
            .ok_or("the image's path is not UTF-8, which the start line needs")?;
        let tests: Vec<Value> = share
            .iter()
            .map(|test| {
                Value::object([
                    ("class", Value::count(test.class.get())),
                    ("class_name", Value::str(class_part(&test.name))),
                    ("selector", Value::str(&test.selector)),
                    ("name", Value::str(&test.name)),
                    (
                        "category",
                        test.category.as_ref().map_or(Value::Null, Value::str),
                    ),
                ])
            })
            .collect();
        let start = json::render(&Value::object([
            ("image", Value::str(image)),
            ("tests", Value::Array(tests)),
        ]));
        let mut child = Command::new(exe)
            .args(std::env::args_os().skip(1))
            .env(SHARD_ENV, (index + 1).to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| error.to_string())?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("its pipes were not made".to_string());
        };
        if let Err(error) = input
            .write_all(start.as_bytes())
            .and_then(|()| input.write_all(b"\n"))
            .and_then(|()| input.flush())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("its start line could not be written: {error}"));
        }
        let events = events.clone();
        std::thread::Builder::new()
            .name(format!("test-share-{}", index + 1))
            .spawn(move || {
                let mut output = BufReader::new(output);
                loop {
                    let mut line = Vec::new();
                    match output.read_until(b'\n', &mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            while matches!(line.last(), Some(b'\n' | b'\r')) {
                                line.pop();
                            }
                            if events.send((index, Some(line))).is_err() {
                                break;
                            }
                        }
                    }
                }
                let _ = events.send((index, None));
            })
            .map_err(|error| {
                let _ = child.kill();
                let _ = child.wait();
                format!("its reader could not start: {error}")
            })?;
        Ok((child, input))
    }
}

/// What the parent knows of one child.
struct ShareState {
    assigned: Vec<String>,
    reported: Vec<String>,
    end: Option<(Vec<Renewal>, String)>,
    closed: bool,
    status: Option<ExitStatus>,
    failure: Option<String>,
}

impl ShareState {
    fn new(share: &[&TestMethod]) -> ShareState {
        ShareState {
            assigned: share.iter().map(|test| test.name.clone()).collect(),
            reported: Vec::new(),
            end: None,
            closed: false,
            status: None,
            failure: None,
        }
    }

    /// The report's line of a child that ended before it reported its share.
    fn report(&self, index: usize, failure: &str) -> String {
        let reported: HashSet<&str> = self.reported.iter().map(String::as_str).collect();
        let missing: Vec<&String> = self
            .assigned
            .iter()
            .filter(|name| !reported.contains(name.as_str()))
            .collect();
        let status = match self.status {
            Some(status) => format!(" ended with {}", describe_status(status)),
            None if self.closed => " ended".to_string(),
            None => String::new(),
        };
        let failure = if failure.is_empty() {
            String::new()
        } else {
            format!(", {failure}")
        };
        let named: Vec<&str> = missing.iter().take(5).map(|name| name.as_str()).collect();
        let more = match missing.len().saturating_sub(named.len()) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        let when = if missing.is_empty() {
            // It reported every test and failed at its end (the review of 70773fe4).
            format!("after it reported its {} tests", self.assigned.len())
        } else {
            format!(
                "before it reported {} of its {} tests: {}{more}",
                missing.len(),
                self.assigned.len(),
                named.join(", ")
            )
        };
        format!(
            "--jobs: session {}{status}{failure} {when}; no results file was written",
            index + 1
        )
    }
}

/// How a child ended, for the report.
fn describe_status(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("exit status {code}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("signal {signal}");
        }
    }
    status.to_string()
}

/// The status a run whose child ended before reporting ends with: the child's, an exit code from 2
/// on as it is, a signal as a shell reports it (128 and its number), anything else 1.
fn exit_status(status: Option<ExitStatus>) -> u8 {
    let Some(status) = status else {
        return 1;
    };
    if let Some(code) = status.code() {
        return u8::try_from(code)
            .ok()
            .filter(|code| *code >= 2)
            .unwrap_or(1);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return u8::try_from(128 + signal).unwrap_or(1);
        }
    }
    1
}

/// A child's run: its share of the parent's selection, from the start line, in a session of its
/// own (the module documentation).
pub(super) fn child(args: &TestArgs, shard: u32) -> ExitCode {
    // Standard input's buffer is the process's: what follows the start line stays there for the
    // thread below.
    let mut line = String::new();
    let start = match std::io::stdin().read_line(&mut line) {
        Ok(read) if read > 0 => {
            json::parse_message(line.as_bytes()).map_err(|error| error.to_string())
        }
        Ok(_) => Err("standard input ended".to_string()),
        Err(error) => Err(error.to_string()),
    };
    let (image, tests) = match start.and_then(|start| decode_start(&start)) {
        Ok(start) => start,
        Err(error) => {
            errln!(
                "manytalk test: {SHARD_ENV}={shard}: no start line from a parent's --jobs \
                 ({error}); this process runs only as one of its sessions"
            );
            return ExitCode::from(1);
        }
    };
    // ADR-T01 F row H5: a scratch data directory of the child's own, as a
    // run of one job has one, so that sessions side by side never meet in a test's files; made
    // before the session so that it is removed after it, and removed too when the parent's end
    // ends the child below, which skips every guard's drop.
    let scratch = match crate::host::ScratchData::create() {
        Ok(scratch) => scratch,
        Err(message) => {
            errln!("manytalk test: {message}");
            return ExitCode::from(1);
        }
    };
    let scratch_paths = scratch.paths();
    // Its parent's end — standard input's end — ends it: no session outlives its run.
    let _ = std::thread::Builder::new()
        .name("test-share-parent".to_string())
        .spawn(move || {
            let mut sink = [0u8; 256];
            let mut input = std::io::stdin();
            loop {
                match input.read(&mut sink) {
                    Ok(0) => break,
                    Ok(_) => {}
                    // A signal's interruption is no end (the review of 70773fe4).
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            for path in &scratch_paths {
                let _ = std::fs::remove_dir_all(path);
            }
            std::process::exit(1);
        });
    let session = match Session::open_with(&image, false, &args.runtime) {
        Ok(session) => session,
        Err(error) => {
            errln!("manytalk test: {error}");
            return error.exit_code();
        }
    };
    scratch.grant(&session.settings);
    // The image is opened by its path: one replaced since the parent selected the tests could
    // hold other classes at the start line's indices, whose methods would run under the parent's
    // names. Every class must be the one the parent named (the review of 70773fe4).
    if let Err(error) = check_classes(&session, &tests) {
        errln!(
            "manytalk test: --jobs: session {shard}: {} is not the image the run selected its \
             tests in ({error}); none of this session's tests ran",
            image.display()
        );
        return ExitCode::from(1);
    }
    let limits = Limits::of(&session, &args.runtime, false);
    let seeds: Vec<u64> = args.runtime.seed_range().collect();
    let budget = limits.test_budget(&args.runtime);
    let mut runner = Runner {
        idle_since: session.interp.ledger.next_actor_serial(),
        session,
        image: &image,
        limits,
        outliving: BTreeMap::new(),
        transcript: Vec::new(),
        renewals: Vec::new(),
        watch: super::watch::Watch::default(),
    };
    let abort = cfg!(debug_assertions)
        && std::env::var(ABORT_ENV).is_ok_and(|value| value.trim() == shard.to_string());
    for (test, _) in &tests {
        let result = runner.run_one(test, &seeds, budget, args.runtime.test_budget);
        outln!("r {}", json::render(&encode_result(&result)));
        if abort {
            std::process::abort();
        }
    }
    let limit = runner.limits.timeout;
    runner.finish(|session| session.drain_transcript(limit.map(|limit| Instant::now() + limit)));
    let session = &mut runner.session;
    runner
        .transcript
        .extend_from_slice(&session.reports.transcript.borrow());
    // `MANYTALK_LEDGER_WATCH`'s line at the end of a run, this session's (the parent prints its
    // own session's).
    if std::env::var_os("MANYTALK_LEDGER_WATCH").is_some() {
        errln!(
            "ledger watch: session {shard}: at most {} actor record(s) at once over its share \
             (the actor table's slots), {} exist now",
            session.interp.ledger.actor_slot_marks().len(),
            session.interp.ledger.actor_count()
        );
    }
    runner.finish(Session::stop_workers);
    let renewals: Vec<Value> = runner.renewals.iter().map(encode_renewal).collect();
    outln!(
        "e {}",
        json::render(&Value::object([
            ("renewals", Value::Array(renewals)),
            (
                "transcript",
                Value::str(String::from_utf8_lossy(&runner.transcript))
            ),
        ]))
    );
    ExitCode::SUCCESS
}

/// A test name's class, `Package.Class` of `Package.Class>>selector`.
fn class_part(name: &str) -> &str {
    name.split_once(">>").map_or(name, |(class, _)| class)
}

/// The qualified name, `Package.Class`, of the class at `index` of `session`'s class table.
fn qualified_class_name(session: &Session, view: &ImageView, index: ClassIndex) -> Option<String> {
    let class = session
        .heap
        .classes()
        .get(index)
        .map(|record| record.class_object)
        .filter(|class| class.is_reference())?;
    let package = view
        .slot(class, class_object::PACKAGE)
        .and_then(|package| view.text(package))
        .unwrap_or_default();
    Some(format!("{package}.{}", view.class_name(class)?))
}

/// Whether each test's class index holds, in `session`'s image, the class the parent named:
/// `Err` with the first that does not.
fn check_classes(session: &Session, tests: &[(TestMethod, String)]) -> Result<(), String> {
    let view = ImageView::new(&session.heap).map_err(|error| error.to_string())?;
    for (test, expected) in tests {
        let found = qualified_class_name(session, &view, test.class);
        if found.as_deref() != Some(expected.as_str()) {
            return Err(format!(
                "its class {} is {}, where the run selected {expected}",
                test.class.get(),
                found.unwrap_or_else(|| "no class".to_string())
            ));
        }
    }
    Ok(())
}

/// The image and the tests of a start line, each with the qualified name of its class.
fn decode_start(start: &Value) -> Result<(PathBuf, Vec<(TestMethod, String)>), String> {
    let image = start
        .get("image")
        .and_then(Value::as_str)
        .ok_or("no image")?;
    let mut tests = Vec::new();
    for test in start
        .get("tests")
        .and_then(Value::as_array)
        .ok_or("no tests")?
    {
        let class = test
            .get("class")
            .and_then(Value::as_int)
            .and_then(|n| u32::try_from(n).ok())
            .and_then(ClassIndex::new)
            .ok_or("a test without its class")?;
        let text = |key: &str| test.get(key).and_then(Value::as_str).map(str::to_string);
        tests.push((
            TestMethod {
                class,
                name: text("name").ok_or("a test without its name")?,
                selector: text("selector").ok_or("a test without its selector")?,
                category: text("category"),
                unselectable: None,
                alone: false,
            },
            text("class_name").ok_or("a test without its class's name")?,
        ));
    }
    Ok((PathBuf::from(image), tests))
}

/// A seed or a count as JSON: a string of its digits, so that no `u64` is cut to an `i64`.
fn number(n: u64) -> Value {
    Value::str(n.to_string())
}

/// [`number`]'s reading.
fn read_number(value: Option<&Value>) -> Result<u64, String> {
    value
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<u64>().ok())
        .ok_or_else(|| "a number is missing".to_string())
}

/// Strings as a JSON array.
fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(Value::str).collect())
}

/// [`strings`]' reading.
fn read_strings(value: Option<&Value>) -> Result<Vec<String>, String> {
    value
        .and_then(Value::as_array)
        .ok_or("a list is missing")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| "a list holds no string".to_string())
        })
        .collect()
}

/// A status by its results file's label.
fn status_named(label: Option<&str>) -> Result<Status, String> {
    [
        Status::Skipped,
        Status::Passed,
        Status::Failed,
        Status::Error,
    ]
    .into_iter()
    .find(|status| Some(status.label()) == label)
    .ok_or_else(|| "no status".to_string())
}

/// A test's aggregate as a child sends it: everything the parent's line, summary, reports and
/// results file read.
fn encode_result(result: &TestResult) -> Value {
    let micros = |d: Duration| number(u64::try_from(d.as_micros()).unwrap_or(u64::MAX));
    let seeds = |seeds: &[u64]| Value::Array(seeds.iter().map(|&s| number(s)).collect());
    let knock_on = result.knock_on.as_ref().map_or(Value::Null, |knock| {
        Value::object([
            ("test", Value::str(&knock.of.test)),
            ("what", Value::str(&knock.of.what)),
            ("status", Value::str(knock.status.label())),
            ("message", Value::str(&knock.message)),
        ])
    });
    Value::object([
        ("name", Value::str(&result.name)),
        ("status", Value::str(result.status.label())),
        ("message", Value::str(&result.message)),
        ("seeds_run", number(result.seeds_run as u64)),
        ("failed_seeds", seeds(&result.failed_seeds)),
        ("orders", strings(&result.orders)),
        ("checkpoints", strings(&result.checkpoints)),
        ("duration_us", micros(result.duration)),
        ("left", number(result.left as u64)),
        ("knock_on", knock_on),
        ("slowest_us", micros(result.slowest)),
        ("most_steps", number(result.most_steps)),
        ("turns", number(result.turns as u64)),
        ("spawned_turns", number(result.spawned_turns as u64)),
        ("turn_seeds", seeds(&result.turn_seeds)),
        ("turn_actors", strings(&result.turn_actors)),
    ])
}

/// [`encode_result`]'s reading.
fn decode_result(text: &[u8]) -> Result<TestResult, String> {
    let value = json::parse_message(text).map_err(|error| error.to_string())?;
    let get = |key: &str| value.get(key);
    let text_of = |key: &str| {
        get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("no `{key}`"))
    };
    let count = |key: &str| read_number(get(key)).map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    let micros = |key: &str| read_number(get(key)).map(Duration::from_micros);
    let seeds = |key: &str| -> Result<Vec<u64>, String> {
        get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("no `{key}`"))?
            .iter()
            .map(|seed| read_number(Some(seed)))
            .collect()
    };
    let knock_on = match get("knock_on") {
        None | Some(Value::Null) => None,
        Some(knock) => {
            let text = |key: &str| {
                knock
                    .get(key)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| format!("a knock-on without `{key}`"))
            };
            Some(KnockOn {
                of: Outliving {
                    test: text("test")?,
                    what: text("what")?,
                    turns: None,
                },
                status: status_named(knock.get("status").and_then(Value::as_str))?,
                message: text("message")?,
            })
        }
    };
    Ok(TestResult {
        left: count("left")?,
        knock_on,
        slowest: micros("slowest_us")?,
        most_steps: read_number(get("most_steps"))?,
        name: text_of("name")?,
        status: status_named(get("status").and_then(Value::as_str))?,
        message: text_of("message")?,
        seeds_run: count("seeds_run")?,
        failed_seeds: seeds("failed_seeds")?,
        orders: read_strings(get("orders"))?,
        checkpoints: read_strings(get("checkpoints"))?,
        duration: micros("duration_us")?,
        turns: count("turns")?,
        spawned_turns: count("spawned_turns")?,
        turn_seeds: seeds("turn_seeds")?,
        turn_actors: read_strings(get("turn_actors"))?,
    })
}

/// A replacement of a child's session as it sends it.
fn encode_renewal(renewal: &Renewal) -> Value {
    Value::object([
        ("after", Value::str(&renewal.after)),
        ("left", strings(&renewal.left)),
        (
            "kept",
            renewal.kept.as_ref().map_or(Value::Null, Value::str),
        ),
    ])
}

/// A child's end line: its session's replacements and its transcript.
fn decode_end(text: &[u8]) -> Result<(Vec<Renewal>, String), String> {
    let value = json::parse_message(text).map_err(|error| error.to_string())?;
    let mut renewals = Vec::new();
    for renewal in value
        .get("renewals")
        .and_then(Value::as_array)
        .ok_or("no `renewals`")?
    {
        renewals.push(Renewal {
            after: renewal
                .get("after")
                .and_then(Value::as_str)
                .ok_or("a renewal without `after`")?
                .to_string(),
            left: read_strings(renewal.get("left"))?,
            kept: renewal
                .get("kept")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    let transcript = value
        .get("transcript")
        .and_then(Value::as_str)
        .ok_or("no `transcript`")?
        .to_string();
    Ok((renewals, transcript))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timings(pairs: &[(&str, u64)]) -> Timings {
        let entries: Vec<String> = pairs
            .iter()
            .map(|(name, ms)| format!("{{\"test\": \"{name}\", \"duration_ms\": {ms}}}"))
            .collect();
        Timings::parse(format!("{{\"results\": [{}]}}", entries.join(", ")).as_bytes()).unwrap()
    }

    #[test]
    fn without_timings_the_tests_are_dealt_out_in_name_order() {
        let names = ["P.A>>t1", "P.A>>t2", "P.B>>t1", "P.C>>t1", "P.C>>t2"];
        let plan = plan(&names, None, 2);
        assert_eq!(plan.shares, vec![vec![0, 2, 4], vec![1, 3]]);
        assert_eq!(plan.loads, None);
        // Never more shares than tests, never an empty one.
        assert_eq!(super::plan(&names[..1], None, 8).shares, vec![vec![0]]);
        assert!(super::plan(&[], None, 8).shares.is_empty());
    }

    #[test]
    fn timings_plan_whole_classes_longest_first_and_split_a_class_above_the_fair_share() {
        // B is 600 of 1000 ms: above the fair share of two sessions (500), so its tests go
        // apart; A and C stay whole.
        let names = [
            "P.A>>t1", "P.A>>t2", "P.B>>t1", "P.B>>t2", "P.B>>t3", "P.C>>t1",
        ];
        let t = timings(&[
            ("P.A>>t1", 100),
            ("P.A>>t2", 100),
            ("P.B>>t1", 300),
            ("P.B>>t2", 200),
            ("P.B>>t3", 100),
            ("P.C>>t1", 200),
        ]);
        let plan = plan(&names, Some(&t), 2);
        // The units longest first, between equals the first in name order first: B>>t1 300 to
        // the first share, A 200 and then B>>t2 200 to the second (300 against 0, then 200), C 200
        // to the first (300 against 400), B>>t3 100 to the second (500 against 400).
        assert_eq!(plan.loads, Some(vec![500, 500]));
        assert_eq!(plan.shares, vec![vec![2, 5], vec![0, 1, 3, 4]]);
        // Each share is in name order, and every test is in exactly one.
        let mut all: Vec<usize> = plan.shares.concat();
        all.sort_unstable();
        assert_eq!(all, (0..names.len()).collect::<Vec<_>>());
    }

    #[test]
    fn a_test_the_timings_do_not_name_counts_their_median() {
        let t = timings(&[("P.A>>t1", 10), ("P.A>>t2", 30), ("P.A>>t3", 20)]);
        assert_eq!(t.estimate("P.A>>t2"), 30);
        assert_eq!(t.estimate("P.Z>>new"), 20);
        // At least a millisecond.
        assert_eq!(timings(&[("P.A>>t1", 0)]).estimate("P.A>>t1"), 1);
        assert!(Timings::parse(b"{\"results\": []}").is_err());
        assert!(Timings::parse(b"not json").is_err());
        // A results file's fractions (`limits_scale`) read.
        assert!(
            Timings::parse(
                b"{\"run\": {\"limits_scale\": 1.5}, \"results\": [{\"test\": \"a\", \"duration_ms\": 3}]}"
            )
            .is_ok()
        );
    }

    #[test]
    fn a_result_crosses_the_pipe_whole() {
        let result = TestResult {
            left: 2,
            knock_on: Some(KnockOn {
                of: Outliving {
                    test: "P.A>>t1".to_string(),
                    what: "an active turn of 'A' (process 42)".to_string(),
                    turns: None,
                },
                status: Status::Error,
                message: "[seed 1] timeout after 1 s (process 42 running)".to_string(),
            }),
            slowest: Duration::from_micros(1_234_567),
            most_steps: 99,
            name: "P.A>>t2".to_string(),
            status: Status::Failed,
            message: "[seed 18446744073709551615] \"quoted\"\nsecond line".to_string(),
            seeds_run: 3,
            failed_seeds: vec![u64::MAX],
            orders: vec!["#a".to_string()],
            checkpoints: vec!["one".to_string(), "two".to_string()],
            duration: Duration::from_micros(2_000_001),
            turns: 4,
            spawned_turns: 1,
            turn_seeds: vec![1, 2],
            turn_actors: vec!["'A'".to_string()],
        };
        let line = json::render(&encode_result(&result));
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(decode_result(line.as_bytes()).unwrap(), result);
        let renewal = Renewal {
            after: "P.A>>t1 [seed 1]".to_string(),
            left: vec!["process 41 running".to_string()],
            kept: None,
        };
        let end = json::render(&Value::object([
            ("renewals", Value::Array(vec![encode_renewal(&renewal)])),
            ("transcript", Value::str("hello\r\nworld")),
        ]));
        assert_eq!(
            decode_end(end.as_bytes()).unwrap(),
            (vec![renewal], "hello\r\nworld".to_string())
        );
    }

    #[test]
    fn a_child_that_ended_early_ends_the_run_with_its_status() {
        assert_eq!(exit_status(None), 1);
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            // A panic's 101 as it is; an abort's signal 6 as a shell reports it; an exit 0 or 1
            // before the end line is 1.
            assert_eq!(exit_status(Some(ExitStatus::from_raw(101 << 8))), 101);
            assert_eq!(exit_status(Some(ExitStatus::from_raw(6))), 134);
            assert_eq!(exit_status(Some(ExitStatus::from_raw(0))), 1);
            assert_eq!(describe_status(ExitStatus::from_raw(6)), "signal 6");
            assert_eq!(
                describe_status(ExitStatus::from_raw(101 << 8)),
                "exit status 101"
            );
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            assert_eq!(exit_status(Some(ExitStatus::from_raw(101))), 101);
            assert_eq!(exit_status(Some(ExitStatus::from_raw(0xC000_0409))), 1);
        }
    }

    #[test]
    fn a_report_names_what_a_session_did_not_report_or_that_it_reported_all() {
        // The review of 70773fe4: the names a session reported are a set, and one that reported
        // every test and then failed is not said to have reported none.
        let assigned: Vec<String> = (0..40_000).map(|i| format!("P.C>>test{i:05}")).collect();
        let mut state = ShareState {
            assigned: assigned.clone(),
            reported: assigned[..39_990].to_vec(),
            end: None,
            closed: true,
            status: None,
            failure: None,
        };
        let line = state.report(2, "");
        assert!(
            line.starts_with(
                "--jobs: session 3 ended before it reported 10 of its 40000 tests: \
                 P.C>>test39990, P.C>>test39991, P.C>>test39992, P.C>>test39993, P.C>>test39994 \
                 and 5 more; no results file was written"
            ),
            "{line}"
        );
        state.reported = assigned;
        assert_eq!(
            state.report(2, "without its end line"),
            "--jobs: session 3 ended, without its end line after it reported its 40000 tests; no \
             results file was written"
        );
    }

    #[test]
    fn the_sessions_are_capped_at_twice_the_hardware_threads() {
        // The review of 70773fe4: two of the parent's file descriptors per session.
        assert_eq!(session_cap(8, 16), 8);
        assert_eq!(session_cap(1024, 16), 32);
        assert_eq!(session_cap(64, 1), 2);
        assert_eq!(session_cap(3, 1), 2);
    }

    #[test]
    fn a_start_line_names_each_tests_class() {
        let start = json::parse(
            br#"{"image": "k.mtimage", "tests": [{"class": 7, "class_name": "P.C", "selector": "testA", "name": "P.C>>testA", "category": null}]}"#,
        )
        .unwrap();
        let (image, tests) = decode_start(&start).unwrap();
        assert_eq!(image, PathBuf::from("k.mtimage"));
        assert_eq!(tests.len(), 1);
        assert_eq!((tests[0].0.class.get(), tests[0].1.as_str()), (7, "P.C"));
        let without = json::parse(
            br#"{"image": "k.mtimage", "tests": [{"class": 7, "selector": "testA", "name": "P.C>>testA"}]}"#,
        )
        .unwrap();
        assert!(decode_start(&without).is_err());
        assert_eq!(class_part("P.C>>testA"), "P.C");
    }
}
