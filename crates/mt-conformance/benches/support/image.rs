//! The kernel image's runner for the benches of the §34.4 baseline that drive Smalltalk programs
//! through the release `manytalk run` (slice WS-P1.1; ADR-021 E.1, E.2): `sched_costs` and
//! `gc_costs`. `family_costs` and `tx_costs` keep their own runners, of the same shape.
//!
//! Every doit times itself with `SystemClock monotonicMillis`, so process start and image load stay
//! outside its numbers, checks its own result (signalling an `Error`, which fails the run and the
//! bench, when it is wrong) and answers an Array of Integers, which [`Cli::run`] reads from the last
//! line `manytalk run` prints. A doit that reads a counter A11.1's diagnostics add is gated on
//! `RuntimeDiagnostics respondsTo:` ([`Cli::responds`]), so the benches run on a tree without them.
//!
//! **The placement follow-up** (ADR-025's amendment "placement", H.2 to H.5; slice WS-P3.7):
//! [`Cli::run_with`] runs a doit with [`RunOptions`] — its environment's size, `MT_PLACEMENT` (the
//! measuring build `placement`'s options), its report (`MANYTALK_PLACEMENT_REPORT=stderr`, the line
//! taken from standard error), and a warm-up ([`warm_doit`]) — and answers its [`RunOutput`]: the
//! values, the report line, the counts of `perf stat` when `--perf` asked for them, and on Linux
//! under `--run-clock on` or `--clock-peak` the run's clock ([`RunClock`]), which [`take_clock`]
//! hands to the bracket of the run — since slice WS-P4.1 judged over the doit's busy threads, every
//! thread that used processor time between two samples, so that a multi-worker doit is judged by
//! the cores its workers ran on rather than by its parked main thread's (ADR-026 B.6 item 1;
//! [`super::clock`]). Every other run of this runner, and every doit of the benches
//! that keep runners of their own (`tx_costs`, `family_costs`: [`Doit`]), takes the process's warm
//! rule and counts the same way and prints one line `- doit: LABEL …` with the counts and the clock
//! when either was read, so that no bench's run loses them. Without those options a doit runs as it
//! did: the same command, `Command::output`, the same output. Since slice WS-P5.1 (ADR-027 C.6)
//! every doit prints its `- doit:` line, which names its command line's length and its
//! environment's size (`argv=N env=M`, [`doit_line`], [`invocation_size`]) before the counts and
//! the clock, so that later sections compare their invocations.
#![allow(dead_code)]

use std::cell::Cell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub use super::clock::RunClock;
use super::clock::{Samples, Source};
use super::{Args, inherited_pad, median, perf_events, warm_ms};

/// The release binary's file name: `manytalk`, `manytalk.exe` on Windows (ADR-024 B.14, F.3).
pub fn binary_name() -> String {
    format!("manytalk{}", std::env::consts::EXE_SUFFIX)
}

/// The release binary beside the running bench, `target/release/manytalk` (`manytalk.exe` on
/// Windows), or `None` where the bench's own path cannot be read; every bench that runs `manytalk`
/// looks for it here unless `--manytalk` names it.
///
/// Cargo up to 1.99 built a bench into `target/release/deps/`, one directory below the binary;
/// Cargo 1.100 builds it into `target/release/build/<package>/<hash>/out/`, four below. The
/// nearest of the five directories above the bench that holds the binary is taken, and where none
/// does, `deps/`'s parent as before, which the caller's not-found message names.
pub fn beside_bench() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = binary_name();
    let found = exe
        .ancestors()
        .skip(1)
        .take(5)
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file());
    found.or_else(|| Some(exe.parent()?.parent()?.join(name)))
}

/// The release `manytalk` and the image it runs the doits on.
pub struct Cli {
    /// The binary.
    pub manytalk: PathBuf,
    /// The image, built from `corpus/` beside the binary unless `--image` names one.
    pub image: PathBuf,
}

impl Cli {
    /// The binary next to this bench (`target/release/manytalk`, [`beside_bench`]) or
    /// `--manytalk PATH`, and an image built from `corpus/` into the binary's directory as `name`,
    /// or `--image PATH`.
    pub fn locate(args: &Args, name: &str) -> Option<Cli> {
        let manytalk = match args.option("manytalk") {
            Some(path) => PathBuf::from(path),
            None => beside_bench()?,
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
                let image = manytalk.with_file_name(name);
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
    /// printed; a failed run fails the bench with the doit and what it printed. The doit's
    /// environment is grown as this bench's own was (`MT_PAD`, [`inherited_pad`]: none unless the
    /// platform study's driver grew it; ADR-025 D.6).
    pub fn run(&self, flags: &[String], doit: &str) -> Vec<f64> {
        self.try_run_padded(flags, doit, inherited_pad())
            .unwrap_or_else(|report| panic!("{flags:?} {doit}\n{report}"))
    }

    /// [`run`](Self::run) with the environment grown by `pad` bytes (one variable, `MT_PAD`),
    /// which moves the process's stack (`RESULTS.md`, "Threats to validity": the environment's
    /// size).
    pub fn run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Vec<f64> {
        self.try_run_padded(flags, doit, pad)
            .unwrap_or_else(|report| panic!("{flags:?} {doit}\n{report}"))
    }

    /// [`run`](Self::run), answering what the run printed instead of failing the bench.
    pub fn try_run(&self, flags: &[String], doit: &str) -> Result<Vec<f64>, String> {
        self.try_run_padded(flags, doit, inherited_pad())
    }

    /// [`try_run`](Self::try_run) of a doit that may never end: after `limit` its process is
    /// stopped, and the report says so.
    pub fn try_run_within(
        &self,
        flags: &[String],
        doit: &str,
        limit: Duration,
    ) -> Result<Vec<f64>, String> {
        let options = RunOptions {
            limit: Some(limit),
            ..RunOptions::default()
        };
        Ok(self.run_with(flags, doit, &options)?.values)
    }

    fn try_run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Result<Vec<f64>, String> {
        let options = RunOptions {
            pad,
            ..RunOptions::default()
        };
        let out = self.run_with(flags, doit, &options)?;
        Ok(out.values)
    }

    /// Runs `doit` with the `run` options `flags` as `options` say ([module documentation](self)):
    /// the values it answered, its report line, its counts and its clock; what it printed when it
    /// failed.
    pub fn run_with(
        &self,
        flags: &[String],
        doit: &str,
        options: &RunOptions,
    ) -> Result<RunOutput, String> {
        let warmed = match options.warm_ms {
            Some(ms) => warm_doit(doit, ms),
            None => doit.to_string(),
        };
        let mut run = Doit::bare(&self.manytalk, doit);
        run.limit = options.limit;
        run.command()
            .arg("run")
            .arg("--reference")
            .arg("--image")
            .arg(&self.image)
            .args(flags)
            .arg("--eval")
            .arg(&warmed)
            .env("MT_PAD", "x".repeat(options.pad));
        if let Some(placement) = &options.placement {
            run.command().env("MT_PLACEMENT", placement);
        }
        if options.report {
            run.command().env("MANYTALK_PLACEMENT_REPORT", "stderr");
        }
        let (out, perf, clock) = run
            .run()
            .map_err(|e| format!("manytalk did not start: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let values = integers(text.lines().last().unwrap_or(""));
        let report = stderr
            .lines()
            .rev()
            .find(|l| l.starts_with("placement: "))
            .map(|l| l.split(" -- ").next().unwrap_or(l).to_string());
        if out.status.success() && !values.is_empty() {
            Ok(RunOutput {
                values,
                report,
                perf,
                clock,
            })
        } else {
            let stopped = match options.limit {
                Some(limit) if out.status.code().is_none() => {
                    format!("stopped, its limit is {} s; ", limit.as_secs())
                }
                _ => String::new(),
            };
            Err(format!("{stopped}answered: {text}{stderr}"))
        }
    }

    /// Whether `RuntimeDiagnostics` answers the class-side message `selector` in this image —
    /// how a doit reading A11.1's counters (`collections`, `tagBudget`) is gated.
    pub fn responds(&self, selector: &str) -> bool {
        self.try_run(
            &[],
            &format!("(RuntimeDiagnostics respondsTo: #{selector}) ifTrue: [ 1 ] ifFalse: [ 0 ]"),
        )
        .is_ok_and(|v| v.first() == Some(&1.0))
    }
}

/// One doit's process for a runner of the benches (ADR-025's amendment "placement", H.2 and
/// question 7; slice WS-P3.7): [`Cli`]'s, and `tx_costs`' and `family_costs`' own, which build its
/// command themselves. [`Doit::new`] answers the command — `manytalk` itself, or under `--perf`
/// `perf stat -x, -e EVENTS -o FILE -- manytalk` — and the doit with the process's warm-up
/// ([`warm_doit`] under `--warm-ms`); [`Doit::output`] runs it — `Command::output` unless `--perf`
/// or the runs' clock asks for more — and prints one line `- doit: LABEL counts and clock` when
/// either was read, `LABEL` a hash of the doit as the bench gave it, so that a row's runs share it.
/// Without those options the command, the doit and the call are what the runner had.
pub struct Doit {
    command: Command,
    perf: Option<PathBuf>,
    label: String,
    limit: Option<Duration>,
}

impl Doit {
    /// The command for `doit` on `manytalk` and the doit to pass it (warmed under `--warm-ms`);
    /// the caller adds `run`, its options and `--eval` with the doit.
    pub fn new(manytalk: &Path, doit: &str) -> (Doit, String) {
        let warmed = match warm_ms() {
            0 => doit.to_string(),
            ms => warm_doit(doit, ms),
        };
        (Doit::bare(manytalk, doit), warmed)
    }

    /// The command for `doit` on `manytalk`, the doit left to the caller.
    fn bare(manytalk: &Path, doit: &str) -> Doit {
        let perf = perf_events().map(perf_output);
        let command = match (perf_events(), &perf) {
            (Some(events), Some(file)) => {
                let mut c = Command::new("perf");
                c.args(["stat", "-x", ",", "-e", events, "-o"])
                    .arg(file)
                    .arg("--")
                    .arg(manytalk);
                c
            }
            _ => Command::new(manytalk),
        };
        Doit {
            command,
            perf,
            label: label_of(doit),
            limit: None,
        }
    }

    /// The command, for the caller's arguments and environment.
    pub fn command(&mut self) -> &mut Command {
        &mut self.command
    }

    /// Runs the doit ([`Doit`]): its output; its `- doit:` line printed ([`Doit::run`]).
    pub fn output(self) -> std::io::Result<std::process::Output> {
        let (out, _, _) = self.run()?;
        Ok(out)
    }

    /// Runs the doit: its output, its counts and its clock; `Command::output` alone when neither
    /// is asked for. Prints the doit's one `- doit:` line ([`doit_line`]): its label, its command
    /// line's length and its environment's size ([`invocation_size`]; ADR-027 C.6, since slice
    /// WS-P5.1 on every doit) and the counts and the clock where read.
    fn run(mut self) -> std::io::Result<DoitRun> {
        // A configuration's runtime options (`--doit-flags`), after the caller's: `run` takes them
        // in any position.
        self.command.args(super::doit_flags());
        let (argv, env) = invocation_size(&self.command);
        let label = self.label.clone();
        let (out, perf, clock) = self.spawn()?;
        let extras = RunOutput {
            values: Vec::new(),
            report: None,
            perf,
            clock,
        };
        println!("{}", doit_line(&label, argv, env, &extras.extras()));
        Ok((out, extras.perf, extras.clock))
    }

    /// Runs the command: `Command::output` alone unless `--perf` or the runs' clock asks for more.
    fn spawn(mut self) -> std::io::Result<DoitRun> {
        if self.perf.is_none() && !super::run_clock() && self.limit.is_none() {
            return Ok((self.command.output()?, Vec::new(), None));
        }
        let child = self
            .command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let sampler = if super::run_clock() {
            ClockSampler::start(child.id(), self.perf.is_some())
        } else {
            None
        };
        let out = wait_within(child, self.limit)?;
        let clock = sampler.and_then(ClockSampler::stop);
        if let Some(clock) = &clock {
            LAST_CLOCK.with(|c| c.set(clock.median_mhz));
        }
        let perf = self.perf.map(|f| read_perf(&f)).unwrap_or_default();
        Ok((out, perf, clock))
    }
}

/// `Child::wait_with_output`, the child killed after `limit` where there is one: its status has no
/// exit code then.
fn wait_within(mut child: Child, limit: Option<Duration>) -> std::io::Result<std::process::Output> {
    let Some(limit) = limit else {
        return child.wait_with_output();
    };
    fn read_all(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    }
    let (stdout, stderr) = (read_all(child.stdout.take()), read_all(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() >= limit {
            child.kill()?;
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(std::process::Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// What a doit's run answers: its output, its counts by event and its clock.
type DoitRun = (std::process::Output, Vec<(String, f64)>, Option<RunClock>);

/// A doit's `- doit:` line (ADR-027 C.6): `- doit: LABEL argv=N env=M` and the counts and the
/// clock where read (`extras`, [`RunOutput::extras`]) — `N` the command line's bytes, `M` the
/// environment's ([`invocation_size`]), so that later sections compare their invocations: a
/// process's stack is placed by both (ADR-025 H.5, D.6).
pub fn doit_line(label: &str, argv: usize, env: usize, extras: &str) -> String {
    let mut line = format!("- doit: {label} argv={argv} env={env}");
    if !extras.is_empty() {
        line.push(' ');
        line.push_str(extras);
    }
    line
}

/// The bytes `command`'s process starts with as its command line and its environment, as an
/// `execve` lays them out: every argument (the program first) with its terminating NUL, and
/// every `KEY=VALUE` of the environment it runs in — this process's, with what the command sets
/// or removes — with its NUL. On Windows the same measure of the strings as Rust holds them.
pub fn invocation_size(command: &Command) -> (usize, usize) {
    let argv = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|a| a.len() + 1)
        .sum();
    let mut env: std::collections::BTreeMap<std::ffi::OsString, std::ffi::OsString> =
        std::env::vars_os().collect();
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => {
                env.insert(key.to_os_string(), value.to_os_string());
            }
            None => {
                env.remove(key);
            }
        }
    }
    let env = env.iter().map(|(k, v)| k.len() + 1 + v.len() + 1).sum();
    (argv, env)
}

/// A doit's label in the `- doit:` lines: its FNV-1a hash, sixteen hexadecimal digits.
pub fn label_of(doit: &str) -> String {
    let hash = doit.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// How [`Cli::run_with`] runs a doit (ADR-025's amendment "placement"; slice WS-P3.7).
#[derive(Clone, Debug)]
pub struct RunOptions {
    /// The environment's growth in bytes (`MT_PAD`): by default the bench's own ([`inherited_pad`]).
    pub pad: usize,
    /// `MT_PLACEMENT`'s value for the measuring build `placement`, if any (the default build reads
    /// none of it, its environment as large).
    pub placement: Option<String>,
    /// Whether the run reports its placement (`MANYTALK_PLACEMENT_REPORT=stderr`).
    pub report: bool,
    /// The warm-up before the doit's clock, ms ([`warm_doit`]); by default the process's warm rule
    /// (`--warm-ms`), none without it, so that the study's doits run verbatim.
    pub warm_ms: Option<u64>,
    /// How long the run may take ([`Cli::try_run_within`]); by default as long as it likes.
    pub limit: Option<Duration>,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            pad: inherited_pad(),
            placement: None,
            report: false,
            warm_ms: (warm_ms() > 0).then(warm_ms),
            limit: None,
        }
    }
}

/// What [`Cli::run_with`] answers: the values the doit printed and what the run read beside them.
#[derive(Clone, Debug, Default)]
pub struct RunOutput {
    /// The integers of the Array the doit answered.
    pub values: Vec<f64>,
    /// The measuring build's report line (`placement: key=value …`), the command line dropped.
    pub report: Option<String>,
    /// `perf stat`'s counts by event, in its order (`--perf`; NaN: not counted).
    pub perf: Vec<(String, f64)>,
    /// The run's clock (Linux).
    pub clock: Option<RunClock>,
}

impl RunOutput {
    /// The counts and the clock as one line's fields: `cycles:u=… … clock=MHz cpus=…`.
    pub fn extras(&self) -> String {
        let mut fields: Vec<String> = self
            .perf
            .iter()
            .map(|(event, value)| {
                if value.is_nan() {
                    format!("{event}=-")
                } else {
                    format!("{event}={value:.0}")
                }
            })
            .collect();
        if let Some(clock) = &self.clock {
            fields.push(clock.shown());
        }
        fields.join(" ")
    }
}

thread_local! {
    /// The last doit's clock on this thread (MHz), for the bracket of its run ([`take_clock`]).
    static LAST_CLOCK: Cell<f64> = const { Cell::new(f64::NAN) };
}

/// The clock the last doit run on this thread read (MHz; NaN when none was read since the last
/// call), cleared: the [`super::Bracketer`] takes it after each run.
pub fn take_clock() -> f64 {
    LAST_CLOCK.with(|c| c.replace(f64::NAN))
}

/// `doit` with a warm-up of `ms` milliseconds before everything else it does (ADR-025 H.2's option
/// b): a statement after its temporaries busy-waits on the monotonic clock, so that the core that
/// runs the doit's own timed loop has been busy that long. The statement is there whatever `ms` is,
/// 0 among it, so that a warm test's configurations run one compiled doit (its literals and size
/// one, its virtual layout one) and differ in the wait alone.
pub fn warm_doit(doit: &str, ms: u64) -> String {
    let warm = format!(
        " [ :deadline | [ SystemClock monotonicMillis < deadline ] whileTrue: [ ] ] value: SystemClock monotonicMillis + {ms}. "
    );
    let trimmed = doit.trim_start();
    let lead = doit.len() - trimmed.len();
    if let Some(rest) = trimmed.strip_prefix('|')
        && let Some(end) = rest.find('|')
    {
        let at = lead + 1 + end + 1;
        return format!("{}{warm}{}", &doit[..at], &doit[at..]);
    }
    format!("{warm}{doit}")
}

/// A fresh file for one run's `perf stat` output, in the temporary directory.
pub fn perf_output(_events: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "mt-perf-{}-{}.csv",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// The counts of a `perf stat -x,` output file by event (`<not counted>` NaN), the file removed.
pub fn read_perf(file: &Path) -> Vec<(String, f64)> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let fields: Vec<&str> = l.split(',').collect();
            let event = fields.get(2)?.trim();
            (!event.is_empty()).then(|| {
                (
                    event.to_string(),
                    fields[0].trim().parse::<f64>().unwrap_or(f64::NAN),
                )
            })
        })
        .collect()
}

/// The sampler of a doit's clock on Linux ([`RunClock`]; ADR-026 B.6 item 1): a thread that
/// reads, every 100 ms, every thread of the doit's process (under `perf stat` the doit is perf's
/// child) and the clock of each busy one's CPU ([`super::clock`]), until stopped.
struct ClockSampler {
    stop: std::sync::Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Option<RunClock>>,
}

/// `/proc` and `/sys` as [`Source`] reads them.
struct Proc;

impl Source for Proc {
    fn threads(&self, pid: u32) -> Vec<u32> {
        std::fs::read_dir(format!("/proc/{pid}/task"))
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn stat(&self, pid: u32, tid: u32) -> Option<String> {
        std::fs::read_to_string(format!("/proc/{pid}/task/{tid}/stat")).ok()
    }

    fn khz(&self, cpu: i64) -> Option<f64> {
        std::fs::read_to_string(format!(
            "/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq"
        ))
        .ok()
        .and_then(|t| t.trim().parse::<f64>().ok())
    }
}

impl ClockSampler {
    /// Starts sampling the process `pid` (or, `under_perf`, its child); `None` off Linux.
    fn start(pid: u32, under_perf: bool) -> Option<ClockSampler> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let mut samples = Samples::default();
            let mut target = (!under_perf).then_some(pid);
            let started = Instant::now();
            while !flag.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(100));
                if target.is_none() {
                    target = std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
                        .ok()
                        .and_then(|t| t.split_whitespace().next()?.parse().ok());
                }
                let Some(target) = target else {
                    if started.elapsed() > Duration::from_secs(5) {
                        break;
                    }
                    continue;
                };
                samples.take(&Proc, target);
            }
            samples.clock()
        });
        Some(ClockSampler { stop, thread })
    }

    /// Stops sampling; the run's clock, or `None` when nothing was read (a run under 100 ms).
    fn stop(self) -> Option<RunClock> {
        self.stop.store(true, Ordering::Release);
        self.thread.join().ok()?
    }
}

/// The integers of a printed line: `#(12 -3 4)` answers 12, −3 and 4. Symbols and words carry no
/// digits; a doit answers Integers only (a Float would split at its point).
pub fn integers(line: &str) -> Vec<f64> {
    line.split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter_map(|w| w.parse::<i64>().ok())
        .map(|v| v as f64)
        .collect()
}

/// `manytalk run`'s options: `--workers n` (the parallel executor) when given, the reference
/// executor otherwise, and `extra` as they are.
pub fn flags(workers: Option<u32>, extra: &[&str]) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(n) = workers {
        flags.extend(["--workers".to_string(), n.to_string()]);
    }
    flags.extend(extra.iter().map(|s| s.to_string()));
    flags
}

/// The executor's name for a table: `reference`, or `n workers`.
pub fn executor(workers: Option<u32>) -> String {
    match workers {
        None => "reference".to_string(),
        Some(1) => "1 worker".to_string(),
        Some(n) => format!("{n} workers"),
    }
}

/// The worker counts of a scaling section: `--workers a,b,…` or `default`.
pub fn worker_counts(args: &Args, default: &[u32]) -> Vec<u32> {
    args.option("workers")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| default.to_vec())
}

/// One warm-up run of every doit, then `runs` rounds that run each once in turn (so that they
/// share the machine's state); answers per doit, per value it answers, the median over the rounds.
pub fn rounds(cli: &Cli, runs: usize, doits: &[(Vec<String>, String)]) -> Vec<Vec<f64>> {
    for (flags, doit) in doits {
        let _ = cli.run(flags, doit);
    }
    let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); doits.len()];
    for _ in 0..runs {
        for (k, (flags, doit)) in doits.iter().enumerate() {
            samples[k].push(cli.run(flags, doit));
        }
    }
    medians(&samples)
}

/// Per doit, per value, the median over its samples.
pub fn medians(samples: &[Vec<Vec<f64>>]) -> Vec<Vec<f64>> {
    samples
        .iter()
        .map(|runs| {
            let width = runs.iter().map(Vec::len).min().unwrap_or(0);
            (0..width)
                .map(|i| median(&mut runs.iter().map(|r| r[i]).collect::<Vec<_>>()))
                .collect()
        })
        .collect()
}

/// A Smalltalk literal Array of `n` zeros, `#(0 0 …)`.
pub fn zeros(n: usize) -> String {
    format!("#({})", vec!["0"; n].join(" "))
}

/// The filters of the stage-6 soak's selection, read from `scripts/stage6-gate.sh`'s
/// `soak_filters=( … )` (the gate's own list, so the benches follow it; `sched_costs`' horizon,
/// `gc_costs`' soak).
pub fn soak_filters() -> Vec<String> {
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

/// One `manytalk run` of [`soak_pass`]'s composition: a class's selected tests (its index among
/// the selection's classes, from 1), the number of them, or one of them (its index, from 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoakRun {
    /// Every selected test of the class, one after the other, in one run.
    Class(usize),
    /// How many tests of the class the selection selects.
    Count(usize),
    /// One test of the class, in a run of its own.
    Test(usize, usize),
}

/// What [`soak_pass`] counted: the tests, those not succeeding, the tests' time in ms, the
/// collections and their pauses in µs — each run's `{ tests. not succeeded. ms. collections.
/// pause µs }` summed —, the tests run apart and the classes whose run was followed by them, and
/// what was not counted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoakPass {
    /// The tests the counted runs ran.
    pub tests: f64,
    /// Those of them not succeeding here.
    pub bad: f64,
    /// The tests' own time, ms.
    pub ms: f64,
    /// The collections around the tests.
    pub collections: f64,
    /// Their pauses, µs.
    pub pause_us: f64,
    /// The tests counted from runs of their own.
    pub apart: usize,
    /// The classes whose run spent the step budget, each followed by its tests apart.
    pub apart_classes: Vec<usize>,
    /// What was not counted: a class's or a test's run that failed otherwise.
    pub failed: Vec<String>,
}

impl SoakPass {
    fn add(&mut self, v: &[f64]) {
        self.tests += v[0];
        self.bad += v[1];
        self.ms += v[2];
        self.collections += v[3];
        self.pause_us += v[4];
    }
}

/// What `manytalk run` prints when a run's interpreter steps reach `session::STEP_BUDGET`.
pub const STEP_BUDGET_EXHAUSTED: &str = "step budget exhausted";

/// One pass of the soak's selection, one run a class (`gc_costs`' soak; ADR-027 C.5, since slice
/// WS-P5.1): `run` runs one [`SoakRun`] and answers the doit's values or what it printed. A class's
/// run that ends at the step budget — 200 million steps of the worker that runs the doit, which
/// counts every process it runs, so that a class's tests share one budget where `manytalk test`
/// gives each its own, and tests that spin while they wait spend it by their wait's wall time
/// (Found 5) — answers nothing, so none of its tests is counted: its tests are each run in a run of
/// their own, as `manytalk test` would give them, and counted from those, the pass counting every
/// selected test and naming how many ran apart. A run that fails otherwise is not counted, as
/// before; the rows of a pass where no class ran apart are the earlier sections'. `run` on several
/// workers has no step budget any more (D271), so there no class ends this way.
pub fn soak_pass(
    classes: usize,
    mut run: impl FnMut(SoakRun) -> Result<Vec<f64>, String>,
) -> SoakPass {
    let mut pass = SoakPass::default();
    let first = |report: &str| report.lines().next().unwrap_or("").to_string();
    for index in 1..=classes {
        match run(SoakRun::Class(index)) {
            Ok(v) => pass.add(&v),
            Err(report) if report.contains(STEP_BUDGET_EXHAUSTED) => {
                let count = match run(SoakRun::Count(index)) {
                    Ok(v) => v.first().copied().unwrap_or(0.0) as usize,
                    Err(report) => {
                        pass.failed.push(format!(
                            "class {index}: its tests not counted: {}",
                            first(&report)
                        ));
                        continue;
                    }
                };
                pass.apart_classes.push(index);
                for test in 1..=count {
                    match run(SoakRun::Test(index, test)) {
                        Ok(v) => {
                            pass.add(&v);
                            pass.apart += 1;
                        }
                        Err(report) => pass
                            .failed
                            .push(format!("class {index}, test {test}: {}", first(&report))),
                    }
                }
            }
            Err(report) => pass
                .failed
                .push(format!("class {index}: {}", first(&report))),
        }
    }
    pass
}

/// The time a run of one class of the soak's selection may take: a class takes a second or two.
pub const SOAK_CLASS_LIMIT: Duration = Duration::from_secs(60);

/// The statement before each test of the soak's selection: a script put in and taken out clears the
/// checkpoints' trace and has it recorded from there on (ADR-021 E.4 d), as `manytalk test` does before
/// every test. Without it a test that waits for a pass in `RuntimeDiagnostics checkpointTrace` waits for
/// ever, and one whose child waits at a checkpoint finds it passed when it runs a second time.
pub const FRESH_TRACE: &str = "(ScheduleScript named: #soak) install; uninstall. ";

/// The statements that bind `selection`: the selection's test classes, sorted by name, each with
/// its selected selectors, `{ class. selectors }` — computed in the image as `manytalk test` names
/// a test, `Package.Class>>selector`, and matched by substring as its `--filter` does. The doit
/// declares `filters` and `selection`.
pub fn selection_statements(filters: &[String]) -> String {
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
