//! A doit's clock on Linux, judged over its busy threads (ADR-025 H.2's runs' clock; ADR-026 B.6
//! item 1, slice WS-P4.1). Every 100 ms the sampler ([`super::image`]'s `ClockSampler`) reads
//! every thread of the doit's process (`/proc/PID/task/*/stat`: its processor and its times) and
//! the clock of each one's CPU (`scaling_cur_freq`); a thread counts in a sample when it used
//! processor time since the sample before — a thread first seen counts from its start —, and the
//! run's clock is the median over those threads' readings, so that a run of one thread is judged as
//! before (its readings are the main thread's) and worker 0 parked beside fourteen busy workers no
//! longer marks a multi-worker doit (ADR-025's open finding 1: 141 of `sched_costs`' 223 doits at
//! 15 workers read below 95 % of the peak through the parked main thread's core).
//!
//! The functions here read nothing themselves: [`Source`] answers what a sample reads, `/proc` and
//! `/sys` on Linux ([`super::image`]) and recorded files in the tests
//! (`crates/mt-conformance/tests/bench_clock.rs`, which includes this file), so that the judgement
//! is tested on every system.
#![allow(dead_code)]

use std::collections::HashMap;

/// What one sample reads.
pub trait Source {
    /// The thread ids of process `pid` (`/proc/PID/task/`'s entries).
    fn threads(&self, pid: u32) -> Vec<u32>;
    /// Thread `tid`'s stat line (`/proc/PID/task/TID/stat`).
    fn stat(&self, pid: u32, tid: u32) -> Option<String>;
    /// CPU `cpu`'s current clock, kHz as `scaling_cur_freq` gives it.
    fn khz(&self, cpu: i64) -> Option<f64>;
}

/// A thread's processor time in clock ticks (`utime` + `stime`, fields 14 and 15) and the CPU it
/// last ran on (`processor`, field 39) from its stat line; the command's name, which may hold
/// spaces and parentheses, ends at the last `)`.
pub fn thread_stat(text: &str) -> Option<(u64, i64)> {
    let after = &text[text.rfind(')')? + 1..];
    let fields: Vec<&str> = after.split_whitespace().collect();
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    let cpu: i64 = fields.get(36)?.parse().ok()?;
    Some((utime + stime, cpu))
}

/// One sample of process `pid`: the CPU and its clock in MHz of every thread whose processor time
/// grew since `previous` — a thread not in it counts from zero — and `previous` brought up to date
/// (a thread gone since is dropped). A thread whose stat or CPU clock cannot be read is left out.
pub fn busy_clocks(
    source: &impl Source,
    pid: u32,
    previous: &mut HashMap<u32, u64>,
) -> Vec<(i64, f64)> {
    let mut now = HashMap::new();
    let mut busy = Vec::new();
    for tid in source.threads(pid) {
        let Some((ticks, cpu)) = source.stat(pid, tid).as_deref().and_then(thread_stat) else {
            continue;
        };
        if ticks > previous.get(&tid).copied().unwrap_or(0)
            && let Some(khz) = source.khz(cpu)
        {
            busy.push((cpu, khz / 1000.0));
        }
        now.insert(tid, ticks);
    }
    *previous = now;
    busy
}

/// A doit's clock: every busy thread's reading over its samples, their median and minimum, the
/// samples taken and the most threads busy in one of them.
#[derive(Clone, Debug, Default)]
pub struct RunClock {
    /// Each reading: a busy thread's CPU and its clock in MHz.
    pub samples: Vec<(i64, f64)>,
    /// The readings' median, MHz.
    pub median_mhz: f64,
    /// Their minimum, MHz.
    pub min_mhz: f64,
    /// The samples taken (every 100 ms), busy threads or none.
    pub ticks: usize,
    /// The most threads busy in one sample.
    pub threads: usize,
}

impl RunClock {
    /// The clock of `readings` over `ticks` samples, the most busy threads in one `threads`;
    /// `None` without a reading (a run under 100 ms, or no thread busy).
    pub fn of(readings: Vec<(i64, f64)>, ticks: usize, threads: usize) -> Option<RunClock> {
        if readings.is_empty() {
            return None;
        }
        let mut mhz: Vec<f64> = readings.iter().map(|r| r.1).collect();
        mhz.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(RunClock {
            median_mhz: mhz[mhz.len() / 2],
            min_mhz: mhz[0],
            samples: readings,
            ticks,
            threads,
        })
    }

    /// `clock=MEDIAN min=MIN cpus=A,B samples=N threads=K`: N readings, K the most busy threads
    /// in one sample (one for a single-threaded doit, whose N are its samples as before).
    pub fn shown(&self) -> String {
        let mut cpus: Vec<i64> = self.samples.iter().map(|s| s.0).collect();
        cpus.sort_unstable();
        cpus.dedup();
        format!(
            "clock={:.0} min={:.0} cpus={} samples={} threads={}",
            self.median_mhz,
            self.min_mhz,
            cpus.iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(","),
            self.samples.len(),
            self.threads
        )
    }
}

/// A run's samples as the sampler takes them: each [`Samples::take`] one sample of the doit's
/// process ([`busy_clocks`]), [`Samples::clock`] the run's clock.
#[derive(Debug, Default)]
pub struct Samples {
    previous: HashMap<u32, u64>,
    readings: Vec<(i64, f64)>,
    ticks: usize,
    threads: usize,
}

impl Samples {
    /// Takes one sample of process `pid`.
    pub fn take(&mut self, source: &impl Source, pid: u32) {
        let busy = busy_clocks(source, pid, &mut self.previous);
        self.ticks += 1;
        self.threads = self.threads.max(busy.len());
        self.readings.extend(busy);
    }

    /// The run's clock over the samples taken; `None` without a reading.
    pub fn clock(self) -> Option<RunClock> {
        RunClock::of(self.readings, self.ticks, self.threads)
    }
}
