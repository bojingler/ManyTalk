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
//! hands to the bracket of the run. Every other run of this runner, and every doit of the benches
//! that keep runners of their own (`tx_costs`, `family_costs`: [`Doit`]), takes the process's warm
//! rule and counts the same way and prints one line `- doit: LABEL …` with the counts and the clock
//! when either was read, so that no bench's run loses them. Without those options a doit runs as it
//! did: the same command, `Command::output`, the same output.
#![allow(dead_code)]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{Args, inherited_pad, median, perf_events, warm_ms};

/// The release binary's file name: `manytalk`, `manytalk.exe` on Windows (ADR-024 B.14, F.3).
pub fn binary_name() -> String {
    format!("manytalk{}", std::env::consts::EXE_SUFFIX)
}

/// The release binary next to the running bench, `target/release/manytalk` (`manytalk.exe` on
/// Windows), or `None` where the bench's own path cannot be read; every bench that runs `manytalk`
/// looks for it here unless `--manytalk` names it.
pub fn beside_bench() -> Option<PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .parent()?
            .parent()?
            .join(binary_name()),
    )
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

    fn try_run_padded(&self, flags: &[String], doit: &str, pad: usize) -> Result<Vec<f64>, String> {
        let options = RunOptions {
            pad,
            ..RunOptions::default()
        };
        let out = self.run_with(flags, doit, &options)?;
        if !out.perf.is_empty() || out.clock.is_some() {
            println!("- doit: {} {}", label_of(doit), out.extras());
        }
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
        run.command()
            .arg("run")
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
            Err(format!("answered: {text}{stderr}"))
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
        }
    }

    /// The command, for the caller's arguments and environment.
    pub fn command(&mut self) -> &mut Command {
        &mut self.command
    }

    /// Runs the doit ([`Doit`]): its output, and the `- doit:` line when counts or a clock were read.
    pub fn output(self) -> std::io::Result<std::process::Output> {
        let label = self.label.clone();
        let (out, perf, clock) = self.run()?;
        let extras = RunOutput {
            values: Vec::new(),
            report: None,
            perf,
            clock,
        };
        if !extras.perf.is_empty() || extras.clock.is_some() {
            println!("- doit: {label} {}", extras.extras());
        }
        Ok(out)
    }

    /// Runs the doit: its output, its counts and its clock; `Command::output` alone when neither
    /// is asked for.
    fn run(mut self) -> std::io::Result<DoitRun> {
        if self.perf.is_none() && !super::run_clock() {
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
        let out = child.wait_with_output()?;
        let clock = sampler.and_then(ClockSampler::stop);
        if let Some(clock) = &clock {
            LAST_CLOCK.with(|c| c.set(clock.median_mhz));
        }
        let perf = self.perf.map(|f| read_perf(&f)).unwrap_or_default();
        Ok((out, perf, clock))
    }
}

/// What a doit's run answers: its output, its counts by event and its clock.
type DoitRun = (std::process::Output, Vec<(String, f64)>, Option<RunClock>);

/// A doit's label in the `- doit:` lines: its FNV-1a hash, sixteen hexadecimal digits.
fn label_of(doit: &str) -> String {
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
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            pad: inherited_pad(),
            placement: None,
            report: false,
            warm_ms: (warm_ms() > 0).then(warm_ms),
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

/// A doit's clock (ADR-025 H.2; Linux): its main thread's CPU and that CPU's `scaling_cur_freq`,
/// sampled every 100 ms while it ran.
#[derive(Clone, Debug, Default)]
pub struct RunClock {
    /// Each sample: the CPU and its frequency in MHz.
    pub samples: Vec<(i64, f64)>,
    /// The samples' median, MHz.
    pub median_mhz: f64,
    /// Their minimum, MHz.
    pub min_mhz: f64,
}

impl RunClock {
    /// `clock=MEDIAN min=MIN cpus=A,B samples=N`.
    pub fn shown(&self) -> String {
        let mut cpus: Vec<i64> = self.samples.iter().map(|s| s.0).collect();
        cpus.sort_unstable();
        cpus.dedup();
        format!(
            "clock={:.0} min={:.0} cpus={} samples={}",
            self.median_mhz,
            self.min_mhz,
            cpus.iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(","),
            self.samples.len()
        )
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

/// The sampler of a doit's clock on Linux ([`RunClock`]): a thread that reads, every 100 ms, the
/// CPU the doit's main thread last ran on (`/proc/PID/stat`'s 39th field; under `perf stat` the
/// doit is perf's child) and that CPU's `scaling_cur_freq`, until stopped.
struct ClockSampler {
    stop: std::sync::Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Vec<(i64, f64)>>,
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
            let mut samples = Vec::new();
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
                let Some(cpu) = std::fs::read_to_string(format!("/proc/{target}/stat"))
                    .ok()
                    .and_then(|t| {
                        let after = &t[t.rfind(')')? + 1..];
                        after.split_whitespace().nth(36)?.parse::<i64>().ok()
                    })
                else {
                    continue;
                };
                let khz = std::fs::read_to_string(format!(
                    "/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq"
                ))
                .ok()
                .and_then(|t| t.trim().parse::<f64>().ok());
                if let Some(khz) = khz {
                    samples.push((cpu, khz / 1000.0));
                }
            }
            samples
        });
        Some(ClockSampler { stop, thread })
    }

    /// Stops sampling; the run's clock, or `None` when nothing was read (a run under 100 ms).
    fn stop(self) -> Option<RunClock> {
        self.stop.store(true, Ordering::Release);
        let samples = self.thread.join().ok()?;
        if samples.is_empty() {
            return None;
        }
        let mut mhz: Vec<f64> = samples.iter().map(|s| s.1).collect();
        let min_mhz = mhz.iter().copied().fold(f64::INFINITY, f64::min);
        Some(RunClock {
            median_mhz: median(&mut mhz),
            min_mhz,
            samples,
        })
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
