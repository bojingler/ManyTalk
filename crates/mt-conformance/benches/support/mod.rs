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
//! was 5 % or more: such a run is repeated or reported as marked.
#![allow(dead_code)]

pub mod image;

use std::process::Command;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

/// The total CPU usage, in per cent, at or above which a measurement is marked (and repeated).
pub const QUIET_CPU: f64 = 5.0;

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
/// `/proc/loadavg` reports them; `None` where neither is available.
pub fn load_averages() -> Option<[f64; 3]> {
    let text = Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .or_else(|| std::fs::read_to_string("/proc/loadavg").ok())?;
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

/// The machine, the compiler and the build, for a bench's header.
pub fn machine() -> String {
    let cpu = sysctl("machdep.cpu.brand_string").unwrap_or_else(|| std::env::consts::ARCH.into());
    let cores = thread::available_parallelism().map_or(0, |n| n.get());
    let split = match (
        sysctl("hw.perflevel0.physicalcpu"),
        sysctl("hw.perflevel1.physicalcpu"),
    ) {
        (Some(p), Some(e)) => format!(" ({p} performance, {e} efficiency)"),
        _ => String::new(),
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
    format!("{cpu}, {cores} hardware threads{split}; {rustc}; {build}")
}

/// Prints a bench's header: what it measures, the machine, the date's load; then lets the machine
/// settle ([`settle`]).
pub fn header(title: &str, args: &Args) {
    println!("# {title}\n");
    println!("- machine: {}", machine());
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
    }
    if !args.quick {
        let (cpu, waited) = settle(60);
        println!("- the start's settling: CPU usage {cpu:.1} % after {waited} s");
    }
    println!();
}

/// Waits until the CPU usage is below [`QUIET_CPU`], reading it again and again (each reading is
/// `top`'s two-second sample, so the wait polls every two seconds), for at most `limit` seconds;
/// answers the last reading and the seconds waited. A bench's first section otherwise often
/// reads the bustle its own start leaves — `cargo bench`'s checks of the target directory and what
/// the system makes of them, an image the bench has just written — and is marked for a repeat
/// (slice WS-P1.1, `RESULTS.md`'s "The §34.4 baseline, pass 1").
pub fn settle(limit: u64) -> (f64, u64) {
    let started = Instant::now();
    loop {
        let cpu = cpu_usage();
        let waited = started.elapsed().as_secs();
        if cpu < QUIET_CPU || cpu.is_nan() || waited >= limit {
            return (cpu, waited);
        }
    }
}

/// The machine's total CPU usage in per cent, user + sys of the second sample of
/// `top -l 2 -n 0 -s 2` (two seconds; the first sample has no interval behind it). Where user and
/// sys disagree with the idle share by more than a point (a formatting quirk), 100 − idle. NaN
/// where `top` is unavailable.
pub fn cpu_usage() -> f64 {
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
/// marked when the CPU usage before or after was [`QUIET_CPU`] or more.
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

    /// Ends the section: prints the CPU usage and the load before and after it and its duration.
    pub fn end(self) {
        let elapsed = self.started.elapsed().as_secs_f64();
        let (cpu_after, load_after) = (cpu_usage(), load1());
        let quiet = self.cpu_before < QUIET_CPU && cpu_after < QUIET_CPU;
        let mark = if quiet {
            ""
        } else {
            " — **marked: CPU usage 5 % or more, repeat**"
        };
        println!(
            "\n_{}: CPU usage (user + sys) {:.1} % before, {:.1} % after; load {:.2} before, {:.2} after; {elapsed:.1} s{mark}_",
            self.name, self.cpu_before, cpu_after, self.load_before, load_after,
        );
    }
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
