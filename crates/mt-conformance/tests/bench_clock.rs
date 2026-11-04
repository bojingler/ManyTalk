//! The benches' runs' clock on Linux, judged over a doit's busy threads (ADR-026 B.6 item 1; slice
//! WS-P4.1), on fixtures of what the sampler reads: `tests/fixtures/proc-clock/*.txt`, each a run's
//! samples — the files `/proc/PID/task/TID/stat` and `.../cpuN/cpufreq/scaling_cur_freq`, path and
//! content, sample by sample, in `/proc`'s stat format (proc(5); the owner's Linux machine is not
//! needed). The benches are `harness = false`, so their support is tested here, the file included
//! by its path.

#[path = "../benches/support/clock.rs"]
mod clock;

use std::collections::HashMap;
use std::path::Path;

use clock::{RunClock, Samples, Source, busy_clocks, thread_stat};

/// One recorded sample: path → content.
struct Recorded(HashMap<String, String>);

impl Source for Recorded {
    fn threads(&self, pid: u32) -> Vec<u32> {
        let prefix = format!("/proc/{pid}/task/");
        let mut tids: Vec<u32> = self
            .0
            .keys()
            .filter_map(|p| p.strip_prefix(&prefix)?.strip_suffix("/stat")?.parse().ok())
            .collect();
        tids.sort_unstable();
        tids
    }

    fn stat(&self, pid: u32, tid: u32) -> Option<String> {
        self.0.get(&format!("/proc/{pid}/task/{tid}/stat")).cloned()
    }

    fn khz(&self, cpu: i64) -> Option<f64> {
        self.0
            .get(&format!(
                "/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq"
            ))?
            .parse()
            .ok()
    }
}

/// A fixture's samples, in order.
fn recorded(name: &str) -> Vec<Recorded> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/proc-clock")
        .join(format!("{name}.txt"));
    let text = std::fs::read_to_string(&path).expect("the fixture");
    let mut samples = Vec::new();
    for line in text.lines() {
        if line.starts_with("# sample ") {
            samples.push(Recorded(HashMap::new()));
        } else if let (Some(sample), Some((path, content))) =
            (samples.last_mut(), line.split_once(' '))
            && !line.starts_with('#')
        {
            sample.0.insert(path.to_string(), content.to_string());
        }
    }
    assert!(!samples.is_empty(), "{name}: no sample");
    samples
}

/// The run's clock over a fixture's samples, as the sampler takes them.
fn run_clock(name: &str, pid: u32) -> RunClock {
    let mut samples = Samples::default();
    for sample in &recorded(name) {
        samples.take(sample, pid);
    }
    samples.clock().expect("a reading")
}

const PID: u32 = 31200;

#[test]
fn a_thread_s_stat_line_gives_its_ticks_and_cpu() {
    let line = "31202 (odd (name) x) R 31190 31190 30001 34816 31190 4194368 52113 0 3 0 8 0 0 0 20 \
                0 3 0 912400 9123512320 188421 18446744073709551615 94807731216384 94807737531429 \
                140733917336496 0 0 0 0 0 17922 0 0 0 17 6 0 0 0 0 0 94807737542608 94807737620032 \
                94807744356352 140733917344117 140733917344233 140733917344233 140733917347811 0";
    assert_eq!(
        thread_stat(line),
        Some((8, 6)),
        "the name ends at the last parenthesis"
    );
    assert_eq!(thread_stat("31202 (short) R 1 2"), None);
    assert_eq!(thread_stat("no parenthesis"), None);
}

#[test]
fn a_multi_worker_doit_is_judged_by_its_busy_workers_not_its_parked_main_thread() {
    // ADR-025's open finding 1 (P3.8's h8): at 15 workers worker 0, the main thread, parks while
    // the others run, its core at 1 221 MHz; the main thread's clock alone read so marks the run
    // below 95 % of a 5 476 MHz peak (5 202 MHz). Over the busy threads it is the workers'.
    let clock = run_clock("fifteen-workers", PID);
    assert_eq!(
        (clock.ticks, clock.threads),
        (3, 15),
        "the main thread busy in the first sample"
    );
    assert_eq!(clock.samples.len(), 15 + 14 + 14);
    assert_eq!(clock.median_mhz, 5410.0);
    assert!(
        (clock.min_mhz - 4150.01).abs() < 1e-9,
        "the main thread's first sample"
    );
    let peak = 5476.0;
    assert!(clock.median_mhz >= 0.95 * peak, "not marked");
    // The main thread's clock alone, as the sampler read it before (its CPU every sample).
    let main: Vec<f64> = recorded("fifteen-workers")
        .iter()
        .map(|s| {
            let (_, cpu) = thread_stat(&s.stat(PID, PID).unwrap()).unwrap();
            s.khz(cpu).unwrap() / 1000.0
        })
        .collect();
    let mut sorted = main.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        sorted[sorted.len() / 2] < 0.95 * peak,
        "the old reading marked it: {main:?}"
    );
    assert_eq!(
        clock.shown(),
        "clock=5410 min=4150 cpus=7,8,9,10,11,12,13,14,15,16,17,18,19,20,21 samples=43 threads=15"
    );
}

#[test]
fn a_run_of_one_thread_is_judged_as_before() {
    // The reference executor's doit: its one busy thread is the main thread, every sample.
    let clock = run_clock("one-thread", PID);
    assert_eq!((clock.ticks, clock.threads, clock.samples.len()), (3, 1, 3));
    assert_eq!(clock.samples, vec![(4, 5432.1), (4, 5434.9), (5, 5429.7)]);
    assert_eq!((clock.median_mhz, clock.min_mhz), (5432.1, 5429.7));
}

#[test]
fn a_thread_counts_while_it_runs_from_its_start_and_not_after_its_end() {
    // A worker that ends after the first sample, one that starts in the second (counted from
    // zero), the main thread busy in the first sample alone.
    let samples = recorded("changing");
    let mut previous = HashMap::new();
    let busy: Vec<Vec<(i64, f64)>> = samples
        .iter()
        .map(|s| busy_clocks(s, PID, &mut previous))
        .collect();
    assert_eq!(
        busy,
        vec![
            vec![(2, 1400.0), (3, 5300.0)],
            vec![(6, 5100.0)],
            vec![(6, 5100.0)]
        ]
    );
    assert!(
        !previous.contains_key(&(PID + 1)),
        "a thread gone is dropped"
    );
    let clock = run_clock("changing", PID);
    assert_eq!(
        (clock.median_mhz, clock.min_mhz, clock.threads),
        (5100.0, 1400.0, 2)
    );
    // A process with no thread busy reads nothing.
    assert!(RunClock::of(Vec::new(), 3, 0).is_none());
}
