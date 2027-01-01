//! `manytalk run`: load (or build) the kernel image, compile an expression into it, run it on
//! `nil` in a fresh process and print the result's `printString`
//! from inside that process (see [`crate::session`]). The image is expected to be post-boot
//! (ADR-009); `run` initialises nothing and warns on a pre-boot image. A deadlock (every process
//! parked, ADR-011 A.1) is reported with its `deadlock:` line and exit status 1. `Transcript`
//! output is asynchronous since M3 (the `Transcript` service actor, ADR-017 J): the command
//! drains the service ([`Session::drain_transcript`]) before it prints the result, so the
//! evaluation's output comes first, complete and ordered per sender.
//!
//! **The executor.** The parallel one on all cores, with compiled code where the platform has it, so
//! processes run at the same time and their order is another one in every run (the administrator's
//! decision D269; [`RuntimeOptions::on_all_cores`]). `--reference`, or `--seed <n>` alone, takes the
//! reference executor, whose order repeats: one worker, and the seed decides every scheduling choice.
//!
//! `SystemClock sleepMillis:` lasts its duration in real time under either: the command runs the
//! reference executor on the monotonic clock ([`Clock::Monotonic`], ADR-011 notes "WS-K3"), rather
//! than on the virtual clock of `manytalk test`, on which a sleep with nothing else to run would end
//! at once. When a sleep ends is the clock's, not the seed's.
//!
//! **How long it runs.** Until it answers, fails or is parked for good, or until the command is
//! stopped (the administrator's decision D271). Under the reference executor alone an evaluation
//! ends after [`STEP_BUDGET`](crate::session::STEP_BUDGET) steps of its own as well, 200 million
//! ("step budget exhausted"), so that a run that repeats also ends in the same place each time
//! ([`Session::run_own_bounded`]; ADR-028 O.4 item 3, slice WS-K12): the work its worker runs for
//! others while it waits, a `parallelCollect:`'s children or a helped producer, spends none of it.
//!
//! # Long-running processes (ADR-T01 F row H12; TESSERA's decision T28)
//!
//! A node of TESSERA's TM3 is a `run --project … --eval …` whose evaluation serves until the
//! process is stopped. Two options of `run` make that possible; everything else stays as it is:
//! the executor (the parallel one, or with `--reference` the other), the Transcript echoed
//! to standard output as it is written and drained before a result line, the exit statuses.
//!
//! - **`--no-step-limit`** lifts the step budget under the reference executor too
//!   ([`Session::run_own_unbounded`]); the parallel one has none. A process without the budget keeps
//!   no copy of its Transcript in memory ([`crate::host::HostSettings::discard_transcript`]); the
//!   echo on standard output is unchanged.
//! - **`--build-dir <dir>`**, under `--project` alone, builds the project's image into
//!   `<dir>/<name>.mtimage` ([`crate::project::ResolvedProject::image_in`]; the directory made
//!   when it is missing) instead of `<project>/build/<name>.mtimage`, so that processes started
//!   together on one project each write and load an image of their own and nothing lands in the
//!   project's `build/`. `run` takes no lock and writes no other file: the build's temporary
//!   file, `.<name>.mtimage.writing-<pid>-<n>`, is beside the image and renamed over it. Given
//!   without `--project` (with `--image`, or with neither), it is a usage error.
//!
//! **Connecting** (TESSERA's decision T32). `netConnect` reaches a loopback port only when one
//! of the image's own open listeners is bound to it or when the port was granted at the start:
//! **`--connect <port>`**, repeatable, a port from 1 to 65535 — a node's peers, a caller's server.
//! Every other port is refused with a `NetError` before any attempt. No other command takes the
//! option, so their images reach their own listeners alone.
//!
//! **Beyond loopback** (TESSERA's decision T70; ADR-008's amendment of slice tessera-network).
//! `--connect <address>:<port>` grants an address of another machine. **`--listen <address>:<port>`**,
//! repeatable too, grants one of this machine's that the image may listen on. An address is literal,
//! an IPv6 one in brackets ([`mt_net::address`]). Without `--listen` an image listens on loopback
//! alone, whatever it asks for. A connection that goes beyond loopback carries no byte before it is
//! secured, whatever the image does (`mt_net`'s rule). No other command takes either option: `serve`
//! and `mcp` listen on loopback, always.
//!
//! **A data directory** (ADR-T01 F row H5; slice tessera-hood-data). **`--data-dir <dir>`**, at
//! most once, grants the image one directory to read and write files in through `SystemData`
//! (the `data*` primitives): the directory is made when it is missing and opened before anything
//! runs ([`crate::host::data_directory`],
//! [`crate::host::HostSettings::data_root`]), and every path the image names stays inside it —
//! relative, at most four plain names, no symbolic link followed. Without the option the image has
//! no data directory, and every `data*` primitive fails. A node keeps its log, its term-and-vote
//! record and its checkpoints there. The directory is **one process's** (TESSERA's decision
//! T48): `run` takes its exclusive lock before the image is built or loaded and holds it until
//! the process ends ([`crate::host::lock_data_directory`]; its lock file `.manytalk+lock`, a name
//! the image cannot hold), and a second `run` over it, by whatever path, is refused (exit 1).
//!
//! **Keys** (ADR-T01 F row H8; slice tessera-hood-trust; TESSERA's decision T69).
//! **`--keys-dir <dir>`** and **`--secrets-dir <dir>`**, each at most once, grant the image a
//! directory of key pairs and one of enrollment secrets, which it uses by name through `SystemTrust`
//! and never reads ([`crate::trust`]). Each is made when it is missing, for its user alone; an
//! existing one that others may enter, or another user's, is refused (on Unix; Windows' rights are
//! not looked at), and so is one that is the other, lies in the data directory or holds it. Each is
//! locked for the process, as the data directory is. Without an option its primitives fail; checking
//! a signature needs neither. The keys are not encrypted by ManyTalk (SECURITY.md).
//!
//! **Stopping.** `run` installs no signal handler and reads no standard input: `SIGINT` and
//! `SIGTERM` (and `SIGKILL`) end the process with the signal's default action, which is its
//! stop — a shell reports 130 and 143 —, and the end of standard input changes nothing. Nothing
//! is left to clean up: the data directory's lock goes with the process (its empty lock file
//! stays and holds nothing), there is no token file, and the Transcript's lines were flushed as
//! they were written. The image stays in the build directory, replaced by the next start's build; a process
//! stopped during its build leaves its temporary file, which a later build into the same
//! directory removes once it is ten minutes old.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use mt_core::layout::special_objects;
use mt_interp::Step;
use mt_process::Termination;
use mt_sched::Clock;

use crate::session::{Outcome, RuntimeOptions, Session, ensure_image};

/// Arguments of `manytalk run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunArgs {
    /// `--image PATH` or the positional image path.
    pub image: Option<PathBuf>,
    /// `--eval EXPR`; without it the image's entry point runs.
    pub eval: Option<String>,
    /// `--project` and `--kernel` (ADR-035 B): the project's image built afresh and run.
    pub project: crate::project::ProjectArgs,
    /// The runtime flags (`--seed`, ...); by default [`RuntimeOptions::on_all_cores`].
    pub runtime: RuntimeOptions,
    /// `--no-step-limit` (ADR-T01 F row H12, TESSERA's decision T28): the evaluation runs
    /// without [`STEP_BUDGET`](crate::session::STEP_BUDGET) under the reference executor too, until
    /// it answers or the process is stopped.
    pub no_step_limit: bool,
    /// `--build-dir <dir>` (H12, T28): under `--project`, the directory the project's image is
    /// built into instead of `<project>/build/`.
    pub build_dir: Option<PathBuf>,
    /// `--connect <port>` or `--connect <address>:<port>`, repeatable (TESSERA's decisions T32 and
    /// T70): what `netConnect` may reach besides the ports of the image's own listeners, a bare port
    /// `127.0.0.1`'s, in the order given.
    pub connect: Vec<SocketAddr>,
    /// `--listen <address>:<port>`, repeatable (T70): where the image may listen beyond loopback, in
    /// the order given.
    pub listen: Vec<SocketAddr>,
    /// `--data-dir <dir>`, at most once (ADR-T01 F row H5): the directory the image may read and
    /// write files in ([`crate::host::HostSettings::data_root`]), made when it is missing.
    pub data_dir: Option<PathBuf>,
    /// `--keys-dir <dir>`, at most once (ADR-T01 F row H8): the directory of the key pairs the
    /// image may have made, used and destroyed by name ([`crate::trust`]), made when it is missing.
    pub keys_dir: Option<PathBuf>,
    /// `--secrets-dir <dir>`, at most once (H8): the directory of the enrollment secrets, likewise.
    pub secrets_dir: Option<PathBuf>,
}

impl Default for RunArgs {
    fn default() -> Self {
        RunArgs {
            image: None,
            eval: None,
            project: crate::project::ProjectArgs::default(),
            runtime: RuntimeOptions::on_all_cores(),
            no_step_limit: false,
            build_dir: None,
            connect: Vec::new(),
            listen: Vec::new(),
            data_dir: None,
            keys_dir: None,
            secrets_dir: None,
        }
    }
}

/// Runs the command.
pub fn run(args: &RunArgs) -> ExitCode {
    // ADR-T01 F row H5: the data directory made and fixed first, so that a path that cannot be
    // one fails before the image is built or loaded.
    let data_root = match args.data_dir.as_deref().map(crate::host::data_directory) {
        None => None,
        Some(Ok(root)) => Some(root),
        Some(Err(message)) => {
            errln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    // TESSERA's decision T48: the data directory locked for this process, held until
    // `run` returns or the process ends, and refused before the image is built or loaded when
    // another process holds it.
    let _data_lock = match (data_root.as_ref(), args.data_dir.as_deref()) {
        (Some(root), Some(given)) => match crate::host::lock_data_directory(root, given) {
            Ok(lock) => Some(lock),
            Err(message) => {
                errln!("manytalk run: {message}");
                return ExitCode::from(1);
            }
        },
        _ => None,
    };
    // ADR-T01 F row H8: the directories of keys and of secrets, opened and locked before the image
    // is built or loaded, too; the session's settings hold them until the process ends.
    let trust = match crate::trust::Grant::open(
        args.keys_dir.as_deref(),
        args.secrets_dir.as_deref(),
        args.data_dir.as_deref(),
    ) {
        Ok(trust) => trust,
        Err(message) => {
            errln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    let project = match crate::project::resolve(&args.project) {
        Ok(project) => project,
        Err(message) => {
            errln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    // D273: what a project runs says its `project.st`, unless `--eval` says it. Nothing is built for a
    // project that says nothing.
    if let Some(project) = &project
        && args.eval.is_none()
        && !project.has_run()
    {
        for unknown in project.unknown_keys() {
            errln!("warning: {unknown}");
        }
        errln!("manytalk run: {}", project.run_missing());
        return ExitCode::from(2);
    }
    let image = match &project {
        Some(project) => {
            let image = match &args.build_dir {
                Some(dir) => project.image_in(dir),
                None => project.image(),
            };
            match args.eval {
                Some(_) => crate::project::build_for_at(project, "run", &image),
                None => crate::project::build_to_run(project, &image),
            }
        }
        None => ensure_image(args.image.as_deref(), "run"),
    };
    let image = match image {
        Ok(image) => image,
        Err(message) => {
            errln!("manytalk run: {message}");
            return ExitCode::from(1);
        }
    };
    // Sleeps in real time (ADR-011 notes "WS-K3"): the virtual clock is `manytalk test`'s.
    let options = RuntimeOptions {
        clock: Clock::Monotonic,
        ..args.runtime.clone()
    };
    let mut session = match Session::open_with(&image, true, &options) {
        Ok(session) => session,
        Err(error) => {
            errln!("manytalk run: {error}");
            return error.exit_code();
        }
    };
    session.warn_if_pre_boot("run");
    let limited = !args.no_step_limit && !args.runtime.is_parallel();
    if !limited {
        // A process that may run until it is stopped keeps no copy of its Transcript: the host's
        // buffer, which nothing under `run` reads, would grow with every line (H12).
        session.settings.discard_transcript.set(true);
    }
    // T32, T70: what is granted besides loopback and the image's own listeners' ports, before
    // anything runs.
    if !(args.connect.is_empty() && args.listen.is_empty()) {
        session.grant_network(mt_net::Reach {
            listen: args.listen.iter().copied().collect(),
            connect: args.connect.iter().copied().collect(),
        });
    }
    // H5: the data directory, open, before anything runs.
    *session.settings.data_root.borrow_mut() = data_root;
    *session.settings.trust.borrow_mut() = trust;
    let nil = session.interp.nil();
    if let Some(source) = &args.eval {
        for warning in session.doit_warnings(source) {
            errln!("warning: {warning}");
        }
    }
    let method = match &args.eval {
        Some(source) => match session.compile(source) {
            Ok(method) => method,
            Err(error) => {
                errln!("manytalk run: {error}");
                return ExitCode::from(1);
            }
        },
        None => {
            let entry = session
                .heap
                .slot(session.heap.image_root(), special_objects::ENTRY_POINT);
            if !entry.is_reference() || entry == nil {
                outln!(
                    "{}: the image has no entry point (#run of a project); use --eval <expression>",
                    image.display()
                );
                return ExitCode::from(2);
            }
            entry
        }
    };
    let pid = match session.spawn_eval(method) {
        Ok(pid) => pid,
        Err(error) => {
            errln!("manytalk run: {error}");
            return ExitCode::from(1);
        }
    };
    let outcome = if limited {
        session.run_own_bounded(pid)
    } else {
        session.run_own_unbounded(pid)
    };
    let printed = match &outcome {
        Outcome::Step(Step::Done(value)) => {
            let budget = limited.then_some(crate::session::STEP_BUDGET);
            Some(session.print_string(pid, *value, budget))
        }
        _ => None,
    };
    // Described before the drain below, which may collect.
    let unreported = match &outcome {
        Outcome::Step(Step::Terminated(Termination::Unhandled(mt_process::Failed {
            exception,
            ..
        }))) if !session.reports.reported.get() => {
            Some(session.describe_exception(pid, *exception))
        }
        _ => None,
    };
    // An exception whose class makes its text itself was reported by its class alone.
    let completed = match &outcome {
        Outcome::Step(Step::Terminated(Termination::Unhandled(failed))) => {
            let report = (unreported.clone()).or_else(|| session.reports.last.borrow().clone());
            report.and_then(|report| session.completed_first_line(pid, failed.exception, &report))
        }
        _ => None,
    };
    // The program is over with its evaluation: processes that still run stop here, as they do
    // under the reference executor, whose one worker is this thread. So nothing is written after
    // the result line.
    session.stop_workers();
    // `Transcript` output is a one-way send to the service actor (ADR-017 J): drain the service,
    // so everything the evaluation wrote is on the terminal before the result line.
    session.drain_transcript(None);
    session.interp.host_mut().transcript_flush();
    // The result, or what is said of another end, begins a line of its own.
    if session.settings.line_open.get() {
        outln!("");
    }
    match outcome {
        Outcome::Step(Step::Done(_)) => {
            outln!("{}", printed.unwrap_or_default());
            ExitCode::SUCCESS
        }
        Outcome::Step(Step::Terminated(Termination::Unhandled(_))) => {
            if let Some(description) = unreported {
                errln!("{description}");
            }
            if let Some(line) = completed {
                errln!("{line}");
            }
            ExitCode::from(1)
        }
        Outcome::Step(Step::Terminated(Termination::Cancelled)) => {
            errln!("manytalk run: the process was cancelled");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Error(error)) => {
            errln!("manytalk run: fatal interpreter error: {error}");
            ExitCode::from(1)
        }
        Outcome::Looped => {
            errln!("manytalk run: step budget exhausted; the expression does not finish");
            ExitCode::from(1)
        }
        Outcome::Deadlock(report) => {
            if args.runtime.is_parallel() {
                errln!("manytalk run: {report} (parallel)");
            } else {
                errln!("manytalk run: {report} (seed {})", args.runtime.seed);
            }
            ExitCode::from(1)
        }
        Outcome::Timeout => {
            errln!("manytalk run: timeout");
            ExitCode::from(1)
        }
        Outcome::Step(Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch) => {
            unreachable!("the executor runs through these")
        }
    }
}
