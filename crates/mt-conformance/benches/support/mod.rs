//! What the benches of ADR-019 D.8 and D.9 share (slice WS-T2.3; §34.4): the command line, the
//! timing method, the machine and its load, seeded indices; and, since slice WS-P1.1 (ADR-021
//! E.1), the image runner of the benches that drive Smalltalk programs through `manytalk run`
//! ([`image`]).
//!
//! **The timing method is the spike's** (`spikes/versioned-cell`, `RESULTS.md` (6), "Harness
//! change"), as WS-T2.0 fixed it: the origin is taken before the threads are spawned, the threads
//! are released together by a `Barrier`, and each stamps its own start after the barrier and its
//! own end, so a parallel phase is the span from the earliest worker start to the latest worker
//! end — never the main thread's view, which can come late. A measurement is one warm-up and the
//! median of the timed runs (7 by default, `--runs N`).
//!
//! **A quiet machine** is one whose total CPU usage is below [`QUIET_CPU`] (5 %, the owner's
//! definition): `top -l 2 -n 0 -s 2`'s second sample, user + sys. Every section prints that value
//! taken just before it and just after it — the bench's own threads have ended by then — beside
//! the one-minute load average (`sysctl -n vm.loadavg`, which on macOS stays near 3 on an idle
//! machine and counts the bench's own threads), and is marked when the CPU usage before or after it
//! was 5 % or more: such a run is repeated or reported as marked. Since slice WS-P2.2 a bench may
//! bracket **every run** the same way ([`Bracketer`], ADR-022 G.2): a reading before and after each
//! timed run, a run read at 5 % or more repeated (`--tries N`, default 2) and, when every try was,
//! kept and reported as marked ([`Bracket`], [`brackets_summary`]); since slice WS-P5.1 (ADR-027
//! C.2) also the runs of `family_costs`' scaling ([`bracketed_rounds`], [`print_brackets`]).
//!
//! **On every system but macOS** the Mac's `top -l` and `sysctl` keys are not there: the CPU usage
//! and the machine are read through `tools/machine.py` — the usage as `top`'s second sample is,
//! two readings two seconds apart: on Windows of every processor group (ADR-024 F.3; slice
//! WS-N1.2), so the quiet rule and the brackets hold in any display language, on Linux two
//! `/proc/stat` samples (ADR-025 Found 4; slice WS-P3.1: before it every reading on Linux was NaN,
//! no run was ever marked, [`settle`] returned at once and the header named the machine `x86_64`).
//! Linux's load average is `/proc/loadavg`'s; Windows has none, which the header says. The binary
//! is `manytalk.exe` on Windows ([`image::binary_name`]).
//!
//! **The marking level** (ADR-025 D.4; slice WS-P3.1): a reading at [`QUIET_CPU`] or more marks a
//! run, unless `--mark-at P` names a lower level, which every bench's [`Args::parse`] reads for the
//! whole process ([`mark_at`]): the platform study's driver (`tools/platform_study.py`) passes its
//! machine's quiet limit, 1 % on the owner's Linux and Windows machines (the owner's decision D55,
//! in place of 5 % there), so that a run read at 1 % or more is repeated and marked as one read at
//! 5 % is on the Mac. A level above [`QUIET_CPU`] is ignored: the owner's rule stays the bound.
//!
//! **The placement follow-up's options** (ADR-025's amendment "placement", H.2 and question 7;
//! slice WS-P3.7), each read by [`Args::parse`] for the whole process and inert unless given:
//! `--warm-ms N`, the warm rule — every doit [`image::Cli`] runs busy-waits N ms before its own
//! clock starts ([`image::warm_doit`]) and an in-process bench may spin as long on its timing
//! thread ([`spin`]), so that the core has left its ramp when the timed part begins (H.2's option
//! b); `--perf EVENTS`, every doit's process counted by `perf stat -x, -e EVENTS` (Linux,
//! `kernel.perf_event_paranoid` 2: user-space counts of our own processes, the owner's decision
//! D58); `--run-clock on`, every doit's clock read during it on Linux — the child's CPU and that
//! CPU's `scaling_cur_freq` every 100 ms ([`image::RunClock`]); since slice WS-P4.1 every thread of
//! the doit's process that used processor time between two samples, the run's clock their
//! readings' median, ADR-026 B.6 item 1, [`clock`] —; and `--clock-peak MHZ`, the hold's peak
//! clock, which reads the clock so too and below 95 % of which a run's clock marks the run as a
//! busy reading does, so that the [`Bracketer`] repeats it once. Without them every doit
//! runs as it did before: the same command, the same call, the same output. Since slice WS-P4.1
//! also `--doit-flags "A B"` (ADR-026's owner's addition D62): runtime options of `manytalk` —
//! the switch of the zeroed semispaces, `--zeroed-semispaces` — appended to every doit's `manytalk
//! run` ([`doit_flags`]; `run` takes its runtime options in any position), for a lever set's
//! configuration that runs a build under its switch.
#![allow(dead_code)]

pub mod clock;
pub mod image;

use std::path::Path;
use std::process::Command;
use std::sync::{Barrier, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// The total CPU usage, in per cent, at or above which a measurement is marked (and repeated):
/// the owner's quiet rule, and the bound of [`mark_at`].
pub const QUIET_CPU: f64 = 5.0;

/// The level `--mark-at` set for this process ([`Args::parse`]).
static MARK_AT: OnceLock<f64> = OnceLock::new();

/// The warm-up `--warm-ms` set for this process ([`Args::parse`]; one value).
static WARM_MS: OnceLock<u64> = OnceLock::new();

/// The events `--perf` set for this process ([`Args::parse`]).
static PERF: OnceLock<String> = OnceLock::new();

/// The hold's peak clock `--clock-peak` set for this process, MHz ([`Args::parse`]).
static CLOCK_PEAK: OnceLock<f64> = OnceLock::new();

/// Whether `--run-clock on` asked for every doit's clock ([`Args::parse`]).
static RUN_CLOCK: OnceLock<bool> = OnceLock::new();

/// The cap `--settle-limit S` puts on every settling wait ([`settle`], [`Args::parse`]).
static SETTLE_LIMIT: OnceLock<u64> = OnceLock::new();

/// The runtime options `--doit-flags` gives every doit's `manytalk run` ([`Args::parse`]).
static DOIT_FLAGS: OnceLock<Vec<String>> = OnceLock::new();

/// The runtime options every doit's `manytalk run` gets (`--doit-flags`, space-separated; none by
/// default).
pub fn doit_flags() -> &'static [String] {
    DOIT_FLAGS.get().map_or(&[], Vec::as_slice)
}

/// The share of the hold's peak below which a run's clock marks it (ADR-025 H.2).
pub const CLOCK_SHARE: f64 = 0.95;

/// The warm-up every doit and in-process timed run gets, ms: `--warm-ms N`, else 0 (the study's
/// runs as they were).
pub fn warm_ms() -> u64 {
    WARM_MS.get().copied().unwrap_or(0)
}

/// The `perf stat` events every doit's process is counted by (`--perf`), if any.
pub fn perf_events() -> Option<&'static str> {
    PERF.get().map(String::as_str)
}

/// The hold's peak clock in MHz (`--clock-peak`), if given.
pub fn clock_peak() -> Option<f64> {
    CLOCK_PEAK.get().copied()
}

/// Whether every doit's clock is read during it (Linux): `--run-clock on`, or `--clock-peak`.
pub fn run_clock() -> bool {
    cfg!(target_os = "linux")
        && (RUN_CLOCK.get().copied().unwrap_or(false) || clock_peak().is_some())
}

/// Spins on this thread for `ms` milliseconds, busy (the warm rule of an in-process timed run).
pub fn spin(ms: u64) {
    if ms == 0 {
        return;
    }
    let until = Instant::now() + Duration::from_millis(ms);
    let mut x = 0u64;
    while Instant::now() < until {
        for _ in 0..1024 {
            x = std::hint::black_box(x.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1));
        }
    }
    std::hint::black_box(x);
}

/// The total CPU usage, in per cent, at or above which a reading marks a run: `--mark-at P` when a
/// bench was given one below [`QUIET_CPU`] (the platform study's 1 % on the two x86 machines, the
/// owner's decision D55), else [`QUIET_CPU`].
pub fn mark_at() -> f64 {
    MARK_AT.get().copied().unwrap_or(QUIET_CPU)
}

/// A marking level for a text: `5` for the owner's rule, else two decimals.
fn level_shown(level: f64) -> String {
    if level == QUIET_CPU {
        format!("{QUIET_CPU}")
    } else {
        format!("{level:.2}")
    }
}

/// The size of the environment variable `MT_PAD` this process was started with, in bytes (0 when
/// unset): the environment size the platform study's driver grows a command's environment by
/// (ADR-025 D.6, D.7), which [`image::Cli::run`] hands on to its doits.
pub fn inherited_pad() -> usize {
    std::env::var_os("MT_PAD").map_or(0, |pad| pad.len())
}

/// A bench's command line. `cargo bench` passes `--bench` to a `harness = false` target, which is
/// ignored, as is anything unknown.
#[derive(Clone, Debug)]
pub struct Args {
    /// `--quick`: the smoke run — workloads a sixteenth as long, three timed runs.
    pub quick: bool,
    /// `--warm` (slice WS-P2.1; ADR-022 J row 2): a section with a warm shape measures it too —
    /// `family_costs`' `scaling`: three operations in one process, the first discarded. A flag
    /// without a value, like `--quick`.
    pub warm: bool,
    /// `--runs N`: the timed runs per measurement (default 7, quick 3).
    pub runs: usize,
    /// `--only a,b`: the sections to run (all when empty), matched as substrings.
    pub only: Vec<String>,
    /// Every other `--key value` pair, for the bench's own options.
    pub options: Vec<(String, String)>,
}

impl Args {
    /// The process's arguments.
    pub fn parse() -> Args {
        let mut args = std::env::args().skip(1);
        let mut quick = false;
        let mut warm = false;
        let mut runs = None;
        let mut only = Vec::new();
        let mut options = Vec::new();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--quick" => quick = true,
                "--warm" => warm = true,
                "--bench" => {}
                "--runs" => runs = args.next().and_then(|n| n.parse().ok()),
                "--only" => {
                    if let Some(list) = args.next() {
                        only.extend(list.split(',').map(str::to_string));
                    }
                }
                other if other.starts_with("--") => {
                    if let Some(value) = args.next() {
                        options.push((other.trim_start_matches("--").to_string(), value));
                    }
                }
                _ => {}
            }
        }
        if let Some(level) = options
            .iter()
            .find(|(k, _)| k == "mark-at")
            .and_then(|(_, v)| v.parse::<f64>().ok())
            .filter(|level| level.is_finite() && *level > 0.0)
        {
            let _ = MARK_AT.set(level.min(QUIET_CPU));
        }
        let option = |key: &str| options.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        if let Some(ms) = option("warm-ms").and_then(|v| v.parse::<u64>().ok()) {
            let _ = WARM_MS.set(ms);
        }
        if let Some(events) = option("perf").filter(|v| !v.is_empty()) {
            let _ = PERF.set(events.clone());
        }
        if let Some(peak) = option("clock-peak")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|p| p.is_finite() && *p > 0.0)
        {
            let _ = CLOCK_PEAK.set(peak);
        }
        if option("run-clock").is_some_and(|v| v == "on") {
            let _ = RUN_CLOCK.set(true);
        }
        if let Some(limit) = option("settle-limit").and_then(|v| v.parse::<u64>().ok()) {
            let _ = SETTLE_LIMIT.set(limit);
        }
        if let Some(flags) = option("doit-flags") {
            let _ = DOIT_FLAGS.set(flags.split_whitespace().map(str::to_string).collect());
        }
        Args {
            quick,
            warm,
            runs: runs.unwrap_or(if quick { 3 } else { 7 }).max(1),
            only,
            options,
        }
    }

    /// Whether section `name` runs.
    pub fn wants(&self, name: &str) -> bool {
        self.only.is_empty() || self.only.iter().any(|o| name.contains(o.as_str()))
    }

    /// The value of option `--key`, if given.
    pub fn option(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// A workload size: `full`, or a sixteenth of it (at least 1) under `--quick`.
    pub fn scaled(&self, full: u64) -> u64 {
        if self.quick { (full / 16).max(1) } else { full }
    }
}

/// The one-, five- and fifteen-minute load averages, as `sysctl -n vm.loadavg` (macOS) or
/// `/proc/loadavg` reports them; `None` where neither is available, and on Windows, which has no
/// load average.
pub fn load_averages() -> Option<[f64; 3]> {
    if cfg!(windows) {
        return None;
    }
    let text = if cfg!(target_os = "macos") {
        sysctl("vm.loadavg")?
    } else {
        std::fs::read_to_string("/proc/loadavg").ok()?
    };
    let numbers: Vec<f64> = text
        .split(|c: char| c.is_whitespace() || c == '{' || c == '}')
        .filter_map(|w| w.parse().ok())
        .collect();
    (numbers.len() >= 3).then(|| [numbers[0], numbers[1], numbers[2]])
}

/// The one-minute load average, or NaN.
pub fn load1() -> f64 {
    load_averages().map_or(f64::NAN, |l| l[0])
}

/// A `sysctl -n` value on macOS, or `None`.
fn sysctl(key: &str) -> Option<String> {
    Command::new("sysctl")
        .args(["-n", key])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// `tools/machine.py`'s answer to `args` (`cpu`, `describe`, `describe --json`, `topology
/// --json`), its standard output trimmed, or `None` where it cannot run or fails (ADR-024 F.3:
/// Windows' readings; ADR-025 Found 4: Linux's).
pub fn machine_py(args: &[&str]) -> Option<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/machine.py");
    Command::new("python3")
        .arg("-B")
        .arg(script)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// The machine, the compiler and the build, for a bench's header. On every system but macOS the
/// machine as `tools/machine.py describe` names it, each count for what it counts — the cores, the
/// logical processors (on Windows in their processor groups), the parallelism a process sees
/// (D52) —; on macOS the processor, `available_parallelism`'s hardware threads and the two
/// performance levels.
pub fn machine() -> String {
    let cores = thread::available_parallelism().map_or(0, |n| n.get());
    let described = if !cfg!(target_os = "macos") {
        machine_py(&["describe"]).unwrap_or_else(|| {
            format!(
                "{}, {cores} hardware threads (available_parallelism)",
                std::env::consts::ARCH
            )
        })
    } else {
        let cpu =
            sysctl("machdep.cpu.brand_string").unwrap_or_else(|| std::env::consts::ARCH.into());
        let split = match (
            sysctl("hw.perflevel0.physicalcpu"),
            sysctl("hw.perflevel1.physicalcpu"),
        ) {
            (Some(p), Some(e)) => format!(" ({p} performance, {e} efficiency)"),
            _ => String::new(),
        };
        format!("{cpu}, {cores} hardware threads{split}")
    };
    let rustc = Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let build = if cfg!(debug_assertions) {
        "debug build (not a measurement)"
    } else {
        "release build"
    };
    format!("{described}; {rustc}; {build}")
}

/// The JIT's setting the bench's `manytalk` children run under (ADR-036 F; slice WS-J5a's
/// review), for the header: `MANYTALK_JIT` as the bench's environment passes it on, else the
/// default — since 0.8 the JIT on under the parallel executor (`--workers N`, `--parallel`) where
/// the binary compiles, the reference executor's doits interpreted. A row that states `--jit`
/// itself (level0_costs' flag-off arm) says so in its own section. The §34.4 baseline reads both
/// arms with `MANYTALK_JIT=on` and `MANYTALK_JIT=off`.
pub fn jit_setting() -> String {
    match std::env::var("MANYTALK_JIT") {
        Ok(value) => {
            format!("JIT: `MANYTALK_JIT={value}` for every doit that states no `--jit` (ADR-036 F)")
        }
        Err(_) => "JIT: `MANYTALK_JIT` unset, the default: on under the parallel executor \
                   where the binary compiles, the reference executor interpreted (ADR-036 F)"
            .to_string(),
    }
}

/// Prints a bench's header: what it measures, the machine, the date's load; then lets the machine
/// settle ([`settle`]).
pub fn header(title: &str, args: &Args) {
    println!("# {title}\n");
    println!("- machine: {}", machine());
    println!("- {}", jit_setting());
    println!(
        "- runs: one warm-up and the median of {} timed runs{}",
        args.runs,
        if args.quick {
            "; --quick (a smoke run: workloads a sixteenth as long, not a measurement)"
        } else {
            ""
        }
    );
    if let Some([a, b, c]) = load_averages() {
        println!("- load average at the start: {a:.2} {b:.2} {c:.2}");
    } else if cfg!(windows) {
        println!(
            "- load average: none on Windows; the quiet rule reads the CPU usage of every processor group (tools/machine.py cpu, ADR-024 F.3)"
        );
    }
    if MARK_AT.get().is_some() {
        println!(
            "- marking level: a CPU reading at {:.2} % or more marks a run (`--mark-at`; ADR-025 D.4, the owner's decision D55)",
            mark_at()
        );
    }
    if let Some(ms) = WARM_MS.get() {
        println!(
            "- warm rule: every doit busy-waits {ms} ms before its own clock starts, every in-process timed run spins as long (`--warm-ms`; ADR-025 H.2)"
        );
    }
    if let Some(events) = perf_events() {
        println!(
            "- counts: every doit's process under `perf stat -x, -e {events}` (`--perf`; ADR-025 question 7, the owner's decision D58)"
        );
    }
    if let Some(peak) = clock_peak() {
        println!(
            "- the hold's peak clock: {peak:.0} MHz; a doit whose clock reads below {:.0} % of it is marked and repeated as a busy run is (`--clock-peak`; ADR-025 H.2)",
            CLOCK_SHARE * 100.0
        );
    }
    if !doit_flags().is_empty() {
        println!(
            "- every doit's `manytalk run` also takes `{}` (`--doit-flags`; ADR-026, the owner's decision D62)",
            doit_flags().join(" ")
        );
    }
    if run_clock() {
        println!(
            "- the runs' clock: every doit's CPU and that CPU's `scaling_cur_freq` read every 100 ms while it runs (ADR-025 H.2)"
        );
    }
    if !args.quick {
        let (cpu, waited) = settle(60);
        println!("- the start's settling: CPU usage {cpu:.1} % after {waited} s");
    }
    println!();
}

/// Waits until the CPU usage is below the marking level ([`mark_at`]), reading it again and again
/// (each reading is a two-second sample, so the wait polls every two seconds), for at most `limit`
/// seconds — or `--settle-limit S`'s, when lower (slice WS-P4.1: the platform study's smoke runs
/// pass 0, one reading, so that a busy machine's settling does not stretch a run whose times plan
/// the holds; ADR-026 B.6 item 3) —;
/// answers the last reading and the seconds waited. A bench's first section otherwise often
/// reads the bustle its own start leaves — `cargo bench`'s checks of the target directory and what
/// the system makes of them, an image the bench has just written — and is marked for a repeat
/// (slice WS-P1.1, `RESULTS.md`'s "The §34.4 baseline, pass 1").
pub fn settle(limit: u64) -> (f64, u64) {
    let limit = SETTLE_LIMIT.get().map_or(limit, |&cap| cap.min(limit));
    let started = Instant::now();
    loop {
        let cpu = cpu_usage();
        let waited = started.elapsed().as_secs();
        if cpu < mark_at() || cpu.is_nan() || waited >= limit {
            return (cpu, waited);
        }
    }
}

/// The machine's total CPU usage in per cent, user + sys of the second sample of
/// `top -l 2 -n 0 -s 2` on macOS (two seconds; the first sample has no interval behind it). Where
/// user and sys disagree with the idle share by more than a point (a formatting quirk), 100 −
/// idle. On every other system `tools/machine.py cpu`, two readings two seconds apart — on Windows
/// of every processor group (ADR-024 F.3), on Linux of `/proc/stat` (ADR-025 Found 4). NaN where
/// nothing answers.
pub fn cpu_usage() -> f64 {
    if !cfg!(target_os = "macos") {
        return machine_py(&["cpu"])
            .and_then(|text| text.parse().ok())
            .unwrap_or(f64::NAN);
    }
    let Some(out) = Command::new("top")
        .args(["-l", "2", "-n", "0", "-s", "2"])
        .output()
        .ok()
        .filter(|o| o.status.success())
    else {
        return f64::NAN;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().rev().find(|l| l.contains("CPU usage")) else {
        return f64::NAN;
    };
    let share = |what: &str| -> Option<f64> {
        let at = line.find(what)?;
        line[..at]
            .rsplit([' ', ':', ','])
            .find(|w| !w.is_empty())?
            .trim_end_matches('%')
            .parse()
            .ok()
    };
    match (share("% user"), share("% sys"), share("% idle")) {
        (Some(user), Some(sys), Some(idle)) if (user + sys + idle - 100.0).abs() <= 1.0 => {
            user + sys
        }
        (_, _, Some(idle)) => 100.0 - idle,
        _ => f64::NAN,
    }
}

/// A section's quiet bracket: [`Section::start`] reads the CPU usage and the load before the
/// section and prints its title, [`Section::end`] reads them after it and prints both pairs,
/// marked when the CPU usage before or after was at the marking level or more ([`mark_at`]:
/// [`QUIET_CPU`] unless `--mark-at` lowered it).
pub struct Section {
    name: String,
    cpu_before: f64,
    load_before: f64,
    started: Instant,
}

impl Section {
    /// Starts section `name` (its CPU reading takes two seconds).
    pub fn start(name: &str) -> Section {
        let (cpu_before, load_before) = (cpu_usage(), load1());
        println!("\n## {name}\n");
        Section {
            name: name.to_string(),
            cpu_before,
            load_before,
            started: Instant::now(),
        }
    }

    /// Ends the section: prints the CPU usage and the load before and after it and its duration
    /// (no load where none is read: Windows).
    pub fn end(self) {
        let elapsed = self.started.elapsed().as_secs_f64();
        let (cpu_after, load_after) = (cpu_usage(), load1());
        let level = mark_at();
        let quiet = self.cpu_before < level && cpu_after < level;
        let mark = if quiet {
            String::new()
        } else {
            format!(
                " — **marked: CPU usage {} % or more, repeat**",
                level_shown(level)
            )
        };
        let load = if self.load_before.is_nan() && load_after.is_nan() {
            String::new()
        } else {
            format!(
                "; load {:.2} before, {:.2} after",
                self.load_before, load_after
            )
        };
        println!(
            "\n_{}: CPU usage (user + sys) {:.1} % before, {:.1} % after{load}; {elapsed:.1} s{mark}_",
            self.name, self.cpu_before, cpu_after,
        );
    }
}

/// One timed run's CPU bracket (ADR-021 E.2, ADR-022 G.2; slice WS-P2.2): the machine's total CPU
/// usage read just before the run and just after it, and the tries the run took — a try read at
/// the marking level or more ([`mark_at`]) before or after is repeated, up to the [`Bracketer`]'s
/// limit, and the last try is kept, marked, when every try was.
#[derive(Clone, Copy, Debug)]
pub struct Bracket {
    /// The reading before the kept try, in per cent (NaN: not read).
    pub before: f64,
    /// The reading after it.
    pub after: f64,
    /// The tries the run took, the kept one included.
    pub tries: usize,
    /// The kept try's clock, the median of its doit's samples in MHz (Linux; NaN: not read).
    pub clock: f64,
}

impl Bracket {
    /// Whether a reading of the kept try was at the marking level or more ([`mark_at`]), or its
    /// clock below [`CLOCK_SHARE`] of the hold's peak ([`clock_peak`]).
    pub fn marked(&self) -> bool {
        let level = mark_at();
        self.before >= level || self.after >= level || self.slow()
    }

    /// Whether the kept try's clock read below [`CLOCK_SHARE`] of the hold's peak.
    pub fn slow(&self) -> bool {
        clock_peak().is_some_and(|peak| !self.clock.is_nan() && self.clock < CLOCK_SHARE * peak)
    }

    /// `before/after` with one decimal, `×n` after a repeated run, in bold when marked; `-` when
    /// nothing was read.
    pub fn shown(&self) -> String {
        if self.before.is_nan() && self.after.is_nan() {
            return "-".into();
        }
        let mut pair = format!("{:.1}/{:.1}", self.before, self.after);
        if !self.clock.is_nan() {
            pair.push_str(&format!("@{:.0}", self.clock));
        }
        let pair = if self.marked() {
            format!("**{pair}**")
        } else {
            pair
        };
        if self.tries > 1 {
            format!("{pair}×{}", self.tries)
        } else {
            pair
        }
    }
}

/// Brackets every timed run with CPU readings (ADR-021 E.2, ADR-022 G.2: "every run bracketed by
/// CPU readings, a run read at 5 % or more marked and repeated"; slice WS-P2.2): a reading before
/// the run — the reading after the run before it, when that one ran at once before — and a reading
/// after it, each a two-second sample ([`cpu_usage`]); a try read at the marking level or more
/// ([`mark_at`]) is repeated, up to `tries` tries a run. Disabled, it runs once and reads nothing.
pub struct Bracketer {
    /// Whether runs are bracketed at all (`--brackets off` and `--quick` turn it off).
    pub enabled: bool,
    /// The tries a run may take (`--tries N`, at least 1).
    pub tries: usize,
    last: Option<f64>,
    /// The reading: [`cpu_usage`], or a script's in the support's tests ([`Bracketer::scripted`]).
    read: fn() -> f64,
}

impl Bracketer {
    /// A bracketer from the command line: `--brackets off` (or `--quick`) disables it, `--tries N`
    /// (default 2: one repeat) bounds the tries.
    pub fn from_args(args: &Args) -> Bracketer {
        Bracketer {
            enabled: !args.quick && args.option("brackets") != Some("off"),
            tries: args
                .option("tries")
                .and_then(|n| n.parse().ok())
                .unwrap_or(2usize)
                .max(1),
            last: None,
            read: cpu_usage,
        }
    }

    /// An enabled bracketer of `tries` tries whose readings `read` answers (the support's tests:
    /// scripted readings in place of the machine's).
    pub fn scripted(tries: usize, read: fn() -> f64) -> Bracketer {
        Bracketer {
            enabled: true,
            tries: tries.max(1),
            last: None,
            read,
        }
    }

    /// Forgets the last reading: work ran since without a bracket (a warm-up), so the next run
    /// reads before it again.
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// Runs `f` bracketed, repeating a marked try while tries are left; answers the kept try's
    /// value and bracket.
    pub fn run<T>(&mut self, mut f: impl FnMut() -> T) -> (T, Bracket) {
        if !self.enabled {
            image::take_clock();
            let value = f();
            return (
                value,
                Bracket {
                    before: f64::NAN,
                    after: f64::NAN,
                    tries: 1,
                    clock: image::take_clock(),
                },
            );
        }
        let mut tries = 0;
        loop {
            tries += 1;
            let before = self.last.take().unwrap_or_else(self.read);
            image::take_clock();
            let value = f();
            let clock = image::take_clock();
            let after = (self.read)();
            self.last = Some(after);
            let bracket = Bracket {
                before,
                after,
                tries,
                clock,
            };
            if !bracket.marked() || tries >= self.tries {
                return (value, bracket);
            }
        }
    }
}

/// Whether `family_costs`' scaling measures the body named `name` (`"10 µs"`): `--bodies 1,10,100`
/// names the bodies a run measures by their µs, every one without it (ADR-027 C.2 as the integrator
/// ruled for slice WS-P5.1: the scaling split by body, so that a lever set's command of it fits a
/// hold).
pub fn wants_body(args: &Args, name: &str) -> bool {
    args.option("bodies")
        .is_none_or(|list| list.split(',').any(|b| name == format!("{} µs", b.trim())))
}

/// One warm-up run of every doit, then `runs` rounds that run each once in turn (so that they share
/// the machine's state), every timed run through `br` (ADR-027 C.2; slice WS-P5.1: before it the
/// scaling section repeated nothing, P4.3's finding 2): a run read at the marking level is
/// repeated, the last try kept marked when every try was. Answers per doit, per value it answers,
/// the median over the rounds, and every doit's brackets in run order. `run` runs one doit.
pub fn bracketed_rounds<D>(
    br: &mut Bracketer,
    runs: usize,
    doits: &[D],
    mut run: impl FnMut(&D) -> Vec<f64>,
) -> (Vec<Vec<f64>>, Vec<Vec<Bracket>>) {
    for doit in doits {
        let _ = run(doit);
    }
    br.forget();
    let mut samples: Vec<Vec<Vec<f64>>> = vec![Vec::new(); doits.len()];
    let mut brackets: Vec<Vec<Bracket>> = vec![Vec::new(); doits.len()];
    for _ in 0..runs {
        for (k, doit) in doits.iter().enumerate() {
            let (values, bracket) = br.run(|| run(doit));
            samples[k].push(values);
            brackets[k].push(bracket);
        }
    }
    (image::medians(&samples), brackets)
}

/// Prints the brackets of a section's timed runs, every row's in run order, then the summary
/// ([`brackets_summary`]); or that the runs were not bracketed.
pub fn print_brackets(rows: &[(String, Vec<Bracket>)], br: &Bracketer) {
    if !br.enabled {
        println!("\nThe runs were not bracketed (`--brackets off` or `--quick`).");
        return;
    }
    println!(
        "\nEvery timed run's CPU bracket in run order: the total CPU usage (user + sys, a two-second sample) before / after it, %; `×n` a run that took n tries after a reading at the marking level ({} %) or more, **bold** a run kept marked:\n",
        f2(mark_at())
    );
    println!("| row | brackets |");
    println!("|---|---|");
    for (label, brackets) in rows {
        let shown: Vec<String> = brackets.iter().map(Bracket::shown).collect();
        println!("| {label} | {} |", shown.join(", "));
    }
    let all: Vec<Bracket> = rows.iter().flat_map(|(_, b)| b.iter().copied()).collect();
    println!("\nThe section's timed runs: {}.", brackets_summary(&all));
}

/// A summary of `brackets`: the runs, how many were repeated, how many were kept marked, and the
/// range of the readings (`-` when none was read).
pub fn brackets_summary(brackets: &[Bracket]) -> String {
    let read: Vec<f64> = brackets
        .iter()
        .flat_map(|b| [b.before, b.after])
        .filter(|x| !x.is_nan())
        .collect();
    if read.is_empty() {
        return format!("{} runs, not bracketed", brackets.len());
    }
    let lo = read.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = read.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let clocks: Vec<f64> = brackets
        .iter()
        .map(|b| b.clock)
        .filter(|c| !c.is_nan())
        .collect();
    let clock = if clocks.is_empty() {
        String::new()
    } else {
        let lo = clocks.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = clocks.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        format!(
            "; clocks {lo:.0} to {hi:.0} MHz, {} below {:.0} % of the peak",
            brackets.iter().filter(|b| b.slow()).count(),
            CLOCK_SHARE * 100.0
        )
    };
    format!(
        "{} runs, {} repeated, {} kept marked; readings {lo:.1} to {hi:.1} %{clock}",
        brackets.len(),
        brackets.iter().filter(|b| b.tries > 1).count(),
        brackets.iter().filter(|b| b.marked()).count(),
    )
}

/// The median of `values` (sorted in place); NaN for none.
pub fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    values[values.len() / 2]
}

/// Runs `f(i, &mut states[i])` on one thread per state, released together by a barrier, and
/// answers the span from the earliest worker start to the latest worker end, each stamped by its
/// worker; the origin is taken before the threads are spawned (the spike's `par` as WS-T2.0 fixed
/// it).
pub fn par<S: Send, F: Fn(usize, &mut S) + Sync>(states: &mut [S], f: F) -> Duration {
    let barrier = Barrier::new(states.len() + 1);
    let origin = Instant::now();
    let spans: Vec<(Duration, Duration)> = thread::scope(|scope| {
        let handles: Vec<_> = states
            .iter_mut()
            .enumerate()
            .map(|(i, state)| {
                let (barrier, f) = (&barrier, &f);
                scope.spawn(move || {
                    barrier.wait();
                    let start = origin.elapsed();
                    f(i, state);
                    (start, origin.elapsed())
                })
            })
            .collect();
        barrier.wait();
        handles
            .into_iter()
            .map(|h| h.join().expect("a bench thread"))
            .collect()
    });
    let start = spans.iter().map(|s| s.0).min().unwrap_or_default();
    spans.iter().map(|s| s.1).max().unwrap_or_default() - start
}

/// Times `f` once: its wall-clock duration.
pub fn time(f: impl FnOnce()) -> Duration {
    let start = Instant::now();
    f();
    start.elapsed()
}

/// One warm-up call and the median of `runs` timed calls of `f`, in nanoseconds per operation of
/// the `ops` each call performs.
pub fn ns_per_op(runs: usize, ops: u64, mut f: impl FnMut()) -> f64 {
    f();
    let mut samples: Vec<f64> = (0..runs)
        .map(|_| time(&mut f).as_secs_f64() * 1e9 / ops as f64)
        .collect();
    median(&mut samples)
}

/// A seeded xorshift64 stream (the spike's `next`) and its multiply-shift reduction to `0..n`.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    /// The stream of thread `t`, as the spike seeds it.
    pub fn of(t: usize) -> Rng {
        Rng(0x9E37_79B9_7F4A_7C15u64.wrapping_mul(t as u64 + 1) | 1)
    }

    /// The next word.
    #[inline(always)]
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// An index in `0..n` (`n` below 2³²).
    #[inline(always)]
    pub fn below(&mut self, n: usize) -> usize {
        (((self.next() >> 32) * n as u64) >> 32) as usize
    }
}

/// `x` with two decimals, or `-` for NaN.
pub fn f2(x: f64) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{x:.2}")
    }
}

/// `x` with three decimals, or `-` for NaN.
pub fn f3(x: f64) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{x:.3}")
    }
}

/// `x` with one decimal, or `-` for NaN.
pub fn f1(x: f64) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{x:.1}")
    }
}
