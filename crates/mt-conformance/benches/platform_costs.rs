//! ADR-025 B.2's bench (slice WS-P3.1): what the platform study measures that the §34.4 benches do
//! not — one core's interpreter throughput, the system's primitives and the memory —, so that each
//! ratio between the release machine, the owner's Linux machine and the owner's Windows machine can
//! be split into the processor's share and the system's (A.2, A.3). Measuring only: std only, never
//! run by `scripts/check.sh`, every timed run bracketed by CPU readings ([`support::Bracketer`]: a
//! run read at the marking level or more — 5 %, or `--mark-at`'s: the driver passes 1 % on the two
//! x86 machines, the owner's decision D55 (ADR-025 D.4) — repeated, up to `--tries N`, default 2),
//! and every section bracketed as the other benches' are. The numbers go into `benches/RESULTS.md`'s platform sections (E),
//! whose headings do not name the §34.4 baseline.
//!
//! Sections (`--only` picks them by name):
//!
//! - `interp`: through `manytalk run`, under the reference executor and on one worker of the
//!   parallel executor (`--executors reference,1`), loops that each time themselves with
//!   `SystemClock monotonicMillis` — the empty `to:do:` loop storing its index, a monomorphic send
//!   (`Object >> yourself`), SmallInteger and Float arithmetic (a Float is boxed: its sum
//!   allocates), a small object's allocation (`Message basicNew`, two slots) and an Array's
//!   (`Array new: 16`), a loop allocating garbage until it has collected many times (`Array new:
//!   1000`, the collections and their pauses from `RuntimeDiagnostics collections`) — and
//!   `tx_costs`' `Plain` loop verbatim (C.1's dispatch-bound loop); ns per iteration and, over the
//!   empty loop, ns per operation (S1, S5). `sched_costs --only strings` runs beside it in the
//!   driver's set of the additions. `--pads a,b,…` runs the rows at those environment sizes
//!   (`MT_PAD`, D.6).
//! - `wake`: a token handed between two threads and back — by `thread::park`/`unpark`, the parker
//!   the parallel executor's idle workers wait in (`Scheduler::idle_parallel`), and by spinning on
//!   one cache line, the hardware's floor (A11.6's probe) —, where the system puts the pair and,
//!   on Linux, on one core's two threads, on two cores of one L3 slice and on two slices
//!   (`tools/machine.py topology`'s `pair-smt`, `pair-slice` and `pair-cross`): each thread pinned
//!   by `taskset -p -c` on its own thread id and its CPU read back from `/proc/thread-self/stat`
//!   before and after, so a placement is checked; µs per round trip, median and 90th percentile,
//!   and the system's wake as the difference (S4, S5). Elsewhere the pair runs where the system
//!   puts it (inside the process's affinity, which the driver's `start /affinity` sets on Windows).
//! - `timer`: the overshoot of `thread::sleep`, `thread::park_timeout` and `Condvar::wait_timeout`
//!   of 1, 2 and 10 ms — minimum, median, 90th and 99th percentile, maximum and the early returns
//!   — and slice N2.1's probe, 200 sleeps of `SystemClock sleepMillis: 1` through `manytalk run`
//!   under each executor (S4). The measuring feature `timer-period` raises the bench's own timer
//!   resolution for its life on Windows (V3).
//! - `spawn`: one thread spawned and joined; a pool of 15, 63 and 127 (`--pools`) spawned until
//!   every thread runs, then joined; µs (S4).
//! - `process`: `manytalk --version`, and `manytalk run --eval '0'` with its image's load, from
//!   start to exit; ms per start (S4).
//! - `commit`: first touch through the heap's own semispace — a fresh heap's words written by
//!   allocation (the zeroed allocation off Windows; on Windows the reservation committed 16 MiB at
//!   a time, ADR-024 B.6, or the zeroed allocation in the `zeroed-semispaces` build, V4), the other
//!   semispace after a collection, then the first one again, warm —, a heap's creation, and first
//!   touch through the system allocator (a zeroed `Vec`, a byte a page written, then again); µs per
//!   MB; a small allocation and its free through the system allocator on one thread and on 15; ns
//!   per allocation (S4).
//! - `memory`, required on both x86 machines (S3, the third factor): a dependent-load chase over
//!   16 KiB to 4 GiB (`--max-mib`), one random cycle through the buffer's cache lines (Sattolo's
//!   algorithm), ns per load; a streaming read and a copy (`--stream-mib`, 2 GiB by default) on one
//!   thread, on 8 and on one per core (`--threads`), GB/s (the copy counting the bytes read and
//!   written, as STREAM does).
//!
//! Options: `--runs N` (5 for a measurement, D.6), `--only a,b`, `--executors reference,1`, `--pads
//! a,b,…`, `--pools 15,63,127`, `--max-mib N`, `--stream-mib N`, `--threads a,b,…`, `--manytalk
//! PATH`, `--image PATH`, `--tries N`, `--brackets off`, `--mark-at P`, `--quick` (a smoke run:
//! workloads a sixteenth as long, three runs, nothing bracketed, the chase up to 64 MiB and the
//! streams over 256 MiB).
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench
//! platform_costs -- --runs 5` (`--only interp,wake,timer,spawn,process,commit,memory`); the
//! platform study runs it through `tools/platform_study.py` (ADR-025 B.2, D).

mod support;

use std::hint::black_box;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier, Condvar, Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mt_core::{ClassIndex, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};
use support::image::{Cli, executor, flags as run_flags};
use support::{Args, Bracket, Bracketer, Section, brackets_summary, f1, f2, f3, median, par};

// ------------------------------------------------------------------------------------------
// shared helpers
// ------------------------------------------------------------------------------------------

/// The quantiles of `samples` (sorted in place): minimum, median, 90th and 99th percentile,
/// maximum; NaN for none.
#[derive(Clone, Copy, Debug)]
struct Quantiles {
    min: f64,
    median: f64,
    p90: f64,
    p99: f64,
    max: f64,
}

impl Quantiles {
    fn of(samples: &mut [f64]) -> Quantiles {
        if samples.is_empty() {
            return Quantiles {
                min: f64::NAN,
                median: f64::NAN,
                p90: f64::NAN,
                p99: f64::NAN,
                max: f64::NAN,
            };
        }
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
        Quantiles {
            min: samples[0],
            median: at(0.5),
            p90: at(0.9),
            p99: at(0.99),
            max: samples[samples.len() - 1],
        }
    }
}

/// The range of `values` as `lo–hi` with `digits` decimals; `-` for none.
fn range(values: &[f64], digits: usize) -> String {
    let read: Vec<f64> = values.iter().copied().filter(|v| !v.is_nan()).collect();
    if read.is_empty() {
        return "-".into();
    }
    let lo = read.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = read.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    format!("{lo:.digits$}–{hi:.digits$}")
}

/// The numbers of option `--key a,b,…`, or `default`.
fn numbers(args: &Args, key: &str, default: &[u64]) -> Vec<u64> {
    args.option(key)
        .map(|list| {
            list.split(',')
                .filter_map(|w| w.trim().parse().ok())
                .collect()
        })
        .unwrap_or_else(|| default.to_vec())
}

/// The CPUs of a list in `/sys`'s and `taskset`'s syntax, `0-7,64-71`.
fn parse_cpu_list(text: &str) -> Vec<usize> {
    let mut cpus = Vec::new();
    for part in text
        .trim()
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let (low, high) = part.split_once('-').unwrap_or((part, part));
        if let (Ok(low), Ok(high)) = (low.parse::<usize>(), high.parse::<usize>()) {
            cpus.extend(low..=high);
        }
    }
    cpus
}

/// One warm-up call of `f`, then `runs` calls, each bracketed by `br`; answers every run's value
/// and bracket.
fn bracketed<T>(br: &mut Bracketer, runs: usize, mut f: impl FnMut() -> T) -> Vec<(T, Bracket)> {
    let _ = f();
    br.forget();
    (0..runs).map(|_| br.run(&mut f)).collect()
}

/// Prints the brackets of a section's timed runs: every run's, then the summary.
fn print_brackets(rows: &[(String, Vec<Bracket>)], br: &Bracketer) {
    if !br.enabled {
        println!("\nThe runs were not bracketed (`--brackets off` or `--quick`).");
        return;
    }
    println!(
        "\nEvery timed run's CPU bracket in run order: the total CPU usage (user + sys, a two-second sample) before / after it, %; `×n` a run that took n tries after a reading at the marking level ({} %) or more, **bold** a run kept marked:\n",
        f2(support::mark_at())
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

/// The machine's cores: `hw.physicalcpu` on macOS, elsewhere `tools/machine.py describe --json`'s
/// count; `available_parallelism` where neither answers.
fn core_count() -> usize {
    let parallelism = thread::available_parallelism().map_or(1, |n| n.get());
    let read = if cfg!(target_os = "macos") {
        Command::new("sysctl")
            .args(["-n", "hw.physicalcpu"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
    } else {
        support::machine_py(&["describe", "--json"]).and_then(|json| {
            let at = json.find("\"cores\":")? + "\"cores\":".len();
            json[at..]
                .trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        })
    };
    read.filter(|&n: &usize| n > 0).unwrap_or(parallelism)
}

// ------------------------------------------------------------------------------------------
// interp: one core's interpreter throughput
// ------------------------------------------------------------------------------------------

/// C.1's dispatch-bound loop, `tx_costs`' `PLAIN` verbatim: one million iterations of `at:put:` and
/// `at:` primitives, `max:` and `OrderedCollection` sends with their instance-variable bytecodes;
/// answers its own milliseconds.
const PLAIN: &str = "| t0 a oc var m | a := Array new: 100. oc := OrderedCollection new. m := 0. \
     t0 := SystemClock monotonicMillis. \
     1 to: 1000000 do: [ :i | \
         a at: i \\\\ 100 + 1 put: i. \
         m := m max: (a at: i \\\\ 100 + 1). \
         oc addLast: i. \
         oc size > 10 ifTrue: [ oc removeFirst ] ]. \
     SystemClock monotonicMillis - t0";

/// One row of `interp`: its label, what it does, its iterations, its doit, and whether its cost
/// over the empty loop is an operation's.
struct InterpRow {
    label: &'static str,
    what: &'static str,
    n: u64,
    doit: String,
    per_op: bool,
}

/// A loop of `n` iterations of `body` with the temporaries `temps` set up by `setup`, timed by
/// the doit's clock; the result checked by `check` (an `Error` fails the run and the bench);
/// answers `{ ms }`, or `{ ms . extra }` when `extra` names more.
fn timed_loop(temps: &str, setup: &str, n: u64, body: &str, check: &str, extra: &str) -> String {
    format!(
        "| t0 ms n {temps} | n := {n}. {setup} t0 := SystemClock monotonicMillis. \
         1 to: n do: [ :i | {body} ]. ms := SystemClock monotonicMillis - t0. \
         ({check}) ifFalse: [ Error signal: 'platform_costs: a wrong result' ]. {{ ms{extra} }}"
    )
}

fn interp_rows(args: &Args) -> Vec<InterpRow> {
    let n4 = args.scaled(4_000_000);
    let n2 = args.scaled(2_000_000);
    let garbage = args.scaled(100_000);
    vec![
        InterpRow {
            label: "loop",
            what: "`1 to: n do: [ :i | x := i ]`: the loop and a store",
            n: n4,
            doit: timed_loop("var x", "x := 0.", n4, "x := i", "x = n", ""),
            per_op: false,
        },
        InterpRow {
            label: "send",
            what: "`x := i yourself`: a monomorphic send of `Object >> yourself` (`^ self`)",
            n: n4,
            doit: timed_loop("var x", "x := 0.", n4, "x := i yourself", "x = n", ""),
            per_op: true,
        },
        InterpRow {
            label: "SmallInteger",
            what: "`x := x + i`: SmallInteger addition",
            n: n4,
            doit: timed_loop(
                "var x",
                "x := 0.",
                n4,
                "x := x + i",
                "x = (n * (n + 1) // 2)",
                "",
            ),
            per_op: true,
        },
        InterpRow {
            label: "Float",
            what: "`f := f + 1.5`: Float addition, a boxed Float allocated",
            n: n2,
            doit: timed_loop(
                "var f",
                "f := 0.0.",
                n2,
                "f := f + 1.5",
                "f = (n * 1.5)",
                "",
            ),
            per_op: true,
        },
        InterpRow {
            label: "object",
            what: "`x := Message basicNew`: a small object's allocation (two slots)",
            n: n2,
            doit: timed_loop(
                "var x",
                "x := nil.",
                n2,
                "x := Message basicNew",
                "x class == Message",
                "",
            ),
            per_op: true,
        },
        InterpRow {
            label: "Array",
            what: "`x := Array new: 16`: an Array's allocation",
            n: n2,
            doit: timed_loop(
                "var x",
                "x := nil.",
                n2,
                "x := Array new: 16",
                "x size = 16",
                "",
            ),
            per_op: true,
        },
        InterpRow {
            label: "garbage",
            what: "`x := Array new: 1000` until it has collected many times: allocation with its collections",
            n: garbage,
            doit: format!(
                "| t0 ms n c0 c1 var x | n := {garbage}. x := nil. c0 := RuntimeDiagnostics collections. \
                 t0 := SystemClock monotonicMillis. 1 to: n do: [ :i | x := Array new: 1000 ]. \
                 ms := SystemClock monotonicMillis - t0. c1 := RuntimeDiagnostics collections. \
                 (x size = 1000) ifFalse: [ Error signal: 'platform_costs: a wrong result' ]. \
                 {{ ms. (c1 at: 1) - (c0 at: 1). ((c1 at: 2) - (c0 at: 2)) rounded }}"
            ),
            per_op: true,
        },
        InterpRow {
            label: "Plain",
            what: "`tx_costs`' `Plain` loop verbatim (C.1), one million iterations",
            n: 1_000_000,
            doit: PLAIN.to_string(),
            per_op: false,
        },
    ]
}

/// The executors of `interp` and `timer`'s doits: `--executors reference,1,…` or reference and
/// one worker.
fn executors(args: &Args) -> Vec<Option<u32>> {
    match args.option("executors") {
        Some(list) => list
            .split(',')
            .filter_map(|e| {
                if e == "reference" {
                    Some(None)
                } else {
                    e.parse().ok().map(Some)
                }
            })
            .collect(),
        None => vec![None, Some(1)],
    }
}

fn interp(cli: &Cli, args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "one core's interpreter throughput (ADR-025 B.2 `interp`): loops through `manytalk run`, under the reference executor and on one worker",
    );
    let rows = interp_rows(args);
    let execs = executors(args);
    let pads: Vec<Option<usize>> = match args.option("pads") {
        Some(_) => numbers(args, "pads", &[])
            .into_iter()
            .map(|p| Some(p as usize))
            .collect(),
        None => vec![None],
    };
    let run = |row: &InterpRow, workers: Option<u32>, pad: Option<usize>| -> Vec<f64> {
        let flags = run_flags(workers, &[]);
        match pad {
            Some(pad) => cli.run_padded(&flags, &row.doit, pad),
            None => cli.run(&flags, &row.doit),
        }
    };
    // samples[pad][row][executor]: every run's values and brackets.
    type Runs = (Vec<Vec<f64>>, Vec<Bracket>);
    let mut samples: Vec<Vec<Vec<Runs>>> = Vec::new();
    for &pad in &pads {
        for row in &rows {
            for &workers in &execs {
                let _ = run(row, workers, pad);
            }
        }
        br.forget();
        let mut at_pad: Vec<Vec<Runs>> = rows
            .iter()
            .map(|_| execs.iter().map(|_| (Vec::new(), Vec::new())).collect())
            .collect();
        for _ in 0..args.runs {
            for (r, row) in rows.iter().enumerate() {
                for (e, &workers) in execs.iter().enumerate() {
                    let (v, bracket) = br.run(|| run(row, workers, pad));
                    at_pad[r][e].0.push(v);
                    at_pad[r][e].1.push(bracket);
                }
            }
        }
        samples.push(at_pad);
    }
    let pad_name = |pad: Option<usize>| match pad {
        Some(p) => format!("{p} bytes"),
        None => format!("{} bytes (inherited)", support::inherited_pad()),
    };
    // Per pad, per row, per executor: the median ms and its range.
    let ms_of = |runs: &Runs| -> (f64, String) {
        let mut ms: Vec<f64> = runs.0.iter().map(|v| v[0]).collect();
        let shown = range(&ms, 0);
        (median(&mut ms), shown)
    };
    println!(
        "| row | what | executor | environment | iterations | ms, median (range) | ns per iteration | ns per operation, over `loop` |"
    );
    println!("|---|---|---|---|---:|---:|---:|---:|");
    for (p, &pad) in pads.iter().enumerate() {
        for (e, &workers) in execs.iter().enumerate() {
            let (loop_ms, _) = ms_of(&samples[p][0][e]);
            let loop_ns = loop_ms * 1e6 / rows[0].n as f64;
            for (r, row) in rows.iter().enumerate() {
                let (ms, shown) = ms_of(&samples[p][r][e]);
                let per_iteration = ms * 1e6 / row.n as f64;
                let per_op = if row.per_op {
                    f1(per_iteration - loop_ns)
                } else {
                    "-".into()
                };
                println!(
                    "| {} | {} | {} | {} | {} | {} ({shown}) | {} | {per_op} |",
                    row.label,
                    row.what,
                    executor(workers),
                    pad_name(pad),
                    row.n,
                    f1(ms),
                    f1(per_iteration),
                );
            }
        }
    }
    // The garbage row's collections.
    if let Some(g) = rows.iter().position(|r| r.label == "garbage") {
        println!(
            "\n| executor | environment | collections in the garbage loop | their pauses, ms | ns per allocation of 1 000 slots | µs per collection, wall |"
        );
        println!("|---|---|---:|---:|---:|---:|");
        for (p, &pad) in pads.iter().enumerate() {
            for (e, &workers) in execs.iter().enumerate() {
                let runs = &samples[p][g][e].0;
                let mut ms: Vec<f64> = runs.iter().map(|v| v[0]).collect();
                let mut collections: Vec<f64> =
                    runs.iter().filter_map(|v| v.get(1).copied()).collect();
                let mut pauses: Vec<f64> = runs.iter().filter_map(|v| v.get(2).copied()).collect();
                let (ms, c, pause) = (
                    median(&mut ms),
                    median(&mut collections),
                    median(&mut pauses),
                );
                println!(
                    "| {} | {} | {} | {} | {} | {} |",
                    executor(workers),
                    pad_name(pad),
                    f1(c),
                    f1(pause),
                    f1(ms * 1e6 / rows[g].n as f64),
                    if c > 0.0 {
                        f1(ms * 1e3 / c)
                    } else {
                        "-".into()
                    }
                );
            }
        }
    }
    let mut bracket_rows = Vec::new();
    for (p, &pad) in pads.iter().enumerate() {
        for (r, row) in rows.iter().enumerate() {
            for (e, &workers) in execs.iter().enumerate() {
                bracket_rows.push((
                    format!("{}, {}, {}", row.label, executor(workers), pad_name(pad)),
                    samples[p][r][e].1.clone(),
                ));
            }
        }
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians of {}, every row on every executor in turn, round by round, after a warm-up run of each; each doit times its own loop (process start and the image's load stay outside). The operation's cost is the row's ns per iteration less the `loop` row's on the same executor and environment. `sched_costs --only strings` gives the String rows beside these (the driver's set of the additions).{}",
        args.runs,
        if args.quick {
            " A smoke run (`--quick`): loops a sixteenth as long, not a measurement."
        } else {
            ""
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// wake: a token handed between two threads
// ------------------------------------------------------------------------------------------

/// How the token travels: by the parker, or by spinning on its cache line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Park,
    Spin,
}

impl Hand {
    fn name(self) -> &'static str {
        match self {
            Hand::Park => "park/unpark",
            Hand::Spin => "spin",
        }
    }
}

/// This thread's id and the CPU it last ran on, from `/proc/thread-self/stat` (Linux; `None`
/// elsewhere): the first field and the 39th, `processor`.
fn thread_stat() -> Option<(u64, i64)> {
    let text = std::fs::read_to_string("/proc/thread-self/stat").ok()?;
    let tid = text.split_whitespace().next()?.parse().ok()?;
    let after = &text[text.rfind(')')? + 1..];
    // The fields after the command's name start at the third, the state: the 39th is the 36th.
    let cpu = after.split_whitespace().nth(36)?.parse().ok()?;
    Some((tid, cpu))
}

/// One run of `wake`: `k` round trips after a warm-up of `k / 10`, every round trip timed by the
/// first thread; the pair pinned to `pin`'s two CPUs first where given (Linux).
struct WakeRun {
    /// Every round trip, µs.
    samples: Vec<f64>,
    /// The mean round trip from the whole span, µs (no clock read inside).
    mean: f64,
    /// Each thread's CPU before and after its loop, when read (Linux).
    cpus: [(i64, i64); 2],
}

fn wake_run(hand: Hand, k: usize, pin: Option<(usize, usize)>) -> Result<WakeRun, String> {
    let warm = (k / 10).max(100);
    let turn = AtomicU32::new(0);
    let first_thread: OnceLock<thread::Thread> = OnceLock::new();
    let second_thread: OnceLock<thread::Thread> = OnceLock::new();
    let start = Barrier::new(3);
    let (tids_tx, tids_rx) = mpsc::channel::<(usize, Option<u64>)>();
    let placed: Mutex<Result<(), String>> = Mutex::new(Ok(()));
    let wait_for = |want: u32| match hand {
        Hand::Park => {
            while turn.load(Ordering::Acquire) != want {
                thread::park();
            }
        }
        Hand::Spin => {
            let mut spins = 0u32;
            while turn.load(Ordering::Acquire) != want {
                spins = spins.wrapping_add(1);
                // A pair placed on one logical processor would spin through its time slices: give
                // the other a turn now and then (never on a round trip that takes its usual time).
                if spins % 4096 == 4095 {
                    thread::yield_now();
                } else {
                    std::hint::spin_loop();
                }
            }
        }
    };
    let hand_to = |other: &OnceLock<thread::Thread>| {
        if hand == Hand::Park
            && let Some(t) = other.get()
        {
            t.unpark();
        }
    };
    let result = thread::scope(|scope| {
        let first = scope.spawn(|| {
            let _ = first_thread.set(thread::current());
            let _ = tids_tx.send((0, thread_stat().map(|s| s.0)));
            start.wait();
            let before = thread_stat().map_or(-1, |s| s.1);
            let mut samples = Vec::with_capacity(k);
            let mut span = Duration::ZERO;
            for i in 0..warm + k {
                if i == warm {
                    span = Duration::ZERO;
                }
                let t = Instant::now();
                turn.store(1, Ordering::Release);
                hand_to(&second_thread);
                wait_for(0);
                let dt = t.elapsed();
                if i >= warm {
                    samples.push(dt.as_secs_f64() * 1e6);
                    span += dt;
                }
            }
            let after = thread_stat().map_or(-1, |s| s.1);
            (samples, span, (before, after))
        });
        let second = scope.spawn(|| {
            let _ = second_thread.set(thread::current());
            let _ = tids_tx.send((1, thread_stat().map(|s| s.0)));
            start.wait();
            let before = thread_stat().map_or(-1, |s| s.1);
            for _ in 0..warm + k {
                wait_for(1);
                turn.store(0, Ordering::Release);
                hand_to(&first_thread);
            }
            (before, thread_stat().map_or(-1, |s| s.1))
        });
        let mut tids = [None, None];
        for _ in 0..2 {
            if let Ok((which, tid)) = tids_rx.recv() {
                tids[which] = tid;
            }
        }
        if let Some((a, b)) = pin {
            for (tid, cpu) in [(tids[0], a), (tids[1], b)] {
                let outcome = match tid {
                    None => Err("no thread id (/proc/thread-self/stat)".to_string()),
                    Some(tid) => Command::new("taskset")
                        .args(["-p", "-c", &cpu.to_string(), &tid.to_string()])
                        .output()
                        .map_err(|e| format!("taskset did not start: {e}"))
                        .and_then(|o| {
                            if o.status.success() {
                                Ok(())
                            } else {
                                Err(format!(
                                    "taskset -p -c {cpu} {tid}: {}",
                                    String::from_utf8_lossy(&o.stderr).trim()
                                ))
                            }
                        }),
                };
                if let Err(e) = outcome {
                    *placed.lock().unwrap_or_else(|p| p.into_inner()) = Err(e);
                }
            }
        }
        start.wait();
        let (samples, span, first_cpus) = first.join().expect("the first wake thread");
        let second_cpus = second.join().expect("the second wake thread");
        (samples, span, [first_cpus, second_cpus])
    });
    placed.into_inner().unwrap_or_else(|p| p.into_inner())?;
    let (samples, span, cpus) = result;
    Ok(WakeRun {
        mean: span.as_secs_f64() * 1e6 / k as f64,
        samples,
        cpus,
    })
}

fn wake(args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the wake (ADR-025 B.2 `wake`): a token handed between two threads and back by park/unpark and by spinning on one cache line, by placement",
    );
    let mut pairs: Vec<(String, Option<(usize, usize)>)> =
        vec![("where the system puts it".into(), None)];
    if cfg!(target_os = "linux") {
        for name in ["pair-smt", "pair-slice", "pair-cross"] {
            match support::machine_py(&["topology", "--placement", name])
                .map(|list| parse_cpu_list(&list))
            {
                Some(cpus) if cpus.len() == 2 => {
                    pairs.push((
                        format!("{name} (cpus {} and {})", cpus[0], cpus[1]),
                        Some((cpus[0], cpus[1])),
                    ));
                }
                _ => {
                    println!("_no placement {name} on this machine (`tools/machine.py topology`)_")
                }
            }
        }
    } else {
        println!(
            "_The pair runs where the system puts it: pinning a thread needs `taskset` (Linux); on Windows the driver may start the bench inside an affinity mask (`cmd /c start /affinity`, ADR-025 V2)._\n"
        );
    }
    let k_park = args.scaled(20_000) as usize;
    let k_spin = args.scaled(200_000) as usize;
    println!(
        "| pair | hand | round trips a run | µs per round trip, median (range over runs) | 90th percentile | mean from the span | the threads' CPUs, before → after |"
    );
    println!("|---|---|---:|---:|---:|---:|---|");
    let mut bracket_rows = Vec::new();
    let mut medians_by_pair: Vec<(String, f64, f64)> = Vec::new();
    for (label, pin) in &pairs {
        let mut park_median = f64::NAN;
        let mut spin_median = f64::NAN;
        for hand in [Hand::Park, Hand::Spin] {
            let k = if hand == Hand::Park { k_park } else { k_spin };
            let runs = bracketed(br, args.runs, || wake_run(hand, k, *pin));
            let mut failed = None;
            let mut run_medians = Vec::new();
            let mut run_p90 = Vec::new();
            let mut means = Vec::new();
            let mut cpus = Vec::new();
            let mut brackets = Vec::new();
            for (run, bracket) in runs {
                brackets.push(bracket);
                match run {
                    Ok(mut run) => {
                        let q = Quantiles::of(&mut run.samples);
                        run_medians.push(q.median);
                        run_p90.push(q.p90);
                        means.push(run.mean);
                        cpus.push(format!(
                            "{}→{}, {}→{}",
                            run.cpus[0].0, run.cpus[0].1, run.cpus[1].0, run.cpus[1].1
                        ));
                    }
                    Err(e) => failed = Some(e),
                }
            }
            if let Some(e) = failed {
                println!(
                    "| {label} | {} | {k} | not placed: {e} | | | |",
                    hand.name()
                );
                continue;
            }
            let shown = range(&run_medians, 3);
            let m = median(&mut run_medians);
            let p90 = median(&mut run_p90);
            let mean = median(&mut means);
            if hand == Hand::Park {
                park_median = m;
            } else {
                spin_median = m;
            }
            cpus.dedup();
            let cpus = if cfg!(target_os = "linux") {
                cpus.join("; ")
            } else {
                "-".into()
            };
            println!(
                "| {label} | {} | {k} | {} ({shown}) | {} | {} | {cpus} |",
                hand.name(),
                f3(m),
                f3(p90),
                f3(mean)
            );
            bracket_rows.push((format!("{label}, {}", hand.name()), brackets));
        }
        medians_by_pair.push((label.clone(), park_median, spin_median));
    }
    println!(
        "\n| pair | the system's wake: park/unpark less spin, µs per round trip (two wakes) |"
    );
    println!("|---|---:|");
    for (label, park, spin) in &medians_by_pair {
        println!("| {label} | {} |", f3(park - spin));
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians over {} runs of each run's median (and 90th percentile) of its round trips, each timed by the first thread with `Instant` (a clock read, tens of ns, inside every timed round trip; the mean from the span has it once per round trip too, without the median's filter); a warm-up of a tenth of the round trips first. On Linux each thread of a placed pair is pinned with `taskset -p -c CPU TID` before the round trips start and reads its CPU from `/proc/thread-self/stat` before and after them, so a placement that did not hold shows in the last column.{}",
        args.runs,
        if args.quick {
            " A smoke run (`--quick`): not a measurement."
        } else {
            ""
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// timer: the overshoot of timed waits
// ------------------------------------------------------------------------------------------

/// A timed wait: `thread::sleep`, `thread::park_timeout`, `Condvar::wait_timeout`.
#[derive(Clone, Copy, Debug)]
enum Wait {
    Sleep,
    ParkTimeout,
    CondvarTimeout,
}

impl Wait {
    fn name(self) -> &'static str {
        match self {
            Wait::Sleep => "`thread::sleep`",
            Wait::ParkTimeout => "`thread::park_timeout`",
            Wait::CondvarTimeout => "`Condvar::wait_timeout`",
        }
    }
}

/// `count` waits of `wait` for `d` each; answers every wait's overshoot, µs (negative: early).
fn waits(wait: Wait, d: Duration, count: usize) -> Vec<f64> {
    let lock = Mutex::new(());
    let condvar = Condvar::new();
    (0..count)
        .map(|_| {
            let t = Instant::now();
            match wait {
                Wait::Sleep => thread::sleep(d),
                Wait::ParkTimeout => thread::park_timeout(d),
                Wait::CondvarTimeout => {
                    let guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                    let _ = condvar
                        .wait_timeout(guard, d)
                        .unwrap_or_else(|p| p.into_inner());
                }
            }
            (t.elapsed().as_secs_f64() - d.as_secs_f64()) * 1e6
        })
        .collect()
}

/// N2.1's probe (ADR-024's notes of slice N2.1, B.8): 200 sleeps of 1 ms; answers `{ ms }`.
const SLEEPS: &str = "| t0 ms | t0 := SystemClock monotonicMillis. \
     200 timesRepeat: [ SystemClock sleepMillis: 1 ]. \
     ms := SystemClock monotonicMillis - t0. { ms }";

fn timer(cli: Option<&Cli>, args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the timer (ADR-025 B.2 `timer`): the overshoot of timed waits of 1, 2 and 10 ms, and 200 sleeps of 1 ms through `manytalk run`",
    );
    println!(
        "| wait | asked, ms | waits | overshoot µs: minimum | median (range of the runs' medians) | 90th percentile | 99th percentile | maximum | early returns |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut bracket_rows = Vec::new();
    for wait in [Wait::Sleep, Wait::ParkTimeout, Wait::CondvarTimeout] {
        for (ms, count) in [(1u64, 200u64), (2, 100), (10, 40)] {
            let count = args.scaled(count).max(4) as usize;
            let d = Duration::from_millis(ms);
            let runs = bracketed(br, args.runs, || waits(wait, d, count));
            let mut pooled = Vec::new();
            let mut run_medians = Vec::new();
            let mut brackets = Vec::new();
            for (mut samples, bracket) in runs {
                brackets.push(bracket);
                run_medians.push(Quantiles::of(&mut samples).median);
                pooled.extend(samples);
            }
            let early = pooled.iter().filter(|&&x| x < 0.0).count();
            let q = Quantiles::of(&mut pooled);
            println!(
                "| {} | {ms} | {} | {} | {} ({}) | {} | {} | {} | {early} |",
                wait.name(),
                count * args.runs,
                f1(q.min),
                f1(q.median),
                range(&run_medians, 1),
                f1(q.p90),
                f1(q.p99),
                f1(q.max)
            );
            bracket_rows.push((format!("{}, {ms} ms", wait.name()), brackets));
        }
    }
    if let Some(cli) = cli {
        println!(
            "\n| `SystemClock sleepMillis: 1` × 200 | executor | ms, median (range) | ms per sleep | overshoot per sleep, µs |"
        );
        println!("|---|---|---:|---:|---:|");
        for workers in executors(args) {
            let flags = run_flags(workers, &[]);
            let runs = bracketed(br, args.runs, || cli.run(&flags, SLEEPS)[0]);
            let mut ms: Vec<f64> = runs.iter().map(|(v, _)| *v).collect();
            let shown = range(&ms, 0);
            let m = median(&mut ms);
            println!(
                "| N2.1's probe | {} | {} ({shown}) | {} | {} |",
                executor(workers),
                f1(m),
                f3(m / 200.0),
                f1((m / 200.0 - 1.0) * 1e3)
            );
            bracket_rows.push((
                format!("200 sleeps, {}", executor(workers)),
                runs.into_iter().map(|(_, b)| b).collect(),
            ));
        }
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nThe overshoot is each wait's duration by `Instant` less the time asked; the quantiles pool the waits of {} runs (after a warm-up run), the range is the runs' medians'. A `park_timeout` or a `wait_timeout` may return early (a spurious wake-up, counted); nothing unparks or notifies here. The probe's doit times its 200 sleeps by its own clock.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// spawn: threads
// ------------------------------------------------------------------------------------------

/// `count` threads spawned and joined one after another; every spawn-and-join, µs.
fn spawn_one(count: usize) -> Vec<f64> {
    (0..count)
        .map(|i| {
            let t = Instant::now();
            let handle = thread::spawn(move || black_box(i));
            let _ = handle.join();
            t.elapsed().as_secs_f64() * 1e6
        })
        .collect()
}

/// `pools` pools of `n` threads, each spawned until all run (a barrier), then joined; every
/// pool's time to run and its time to join, µs.
fn spawn_pools(n: usize, pools: usize) -> Vec<(f64, f64)> {
    (0..pools)
        .map(|_| {
            let barrier = Arc::new(Barrier::new(n + 1));
            let t = Instant::now();
            let handles: Vec<_> = (0..n)
                .map(|_| {
                    let barrier = Arc::clone(&barrier);
                    thread::spawn(move || {
                        barrier.wait();
                    })
                })
                .collect();
            barrier.wait();
            let up = t.elapsed().as_secs_f64() * 1e6;
            for h in handles {
                let _ = h.join();
            }
            (up, t.elapsed().as_secs_f64() * 1e6)
        })
        .collect()
}

fn spawn(args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "thread spawn (ADR-025 B.2 `spawn`): one thread spawned and joined, and pools spawned until every thread runs, then joined",
    );
    let mut bracket_rows = Vec::new();
    let count = args.scaled(2_000).max(16) as usize;
    let runs = bracketed(br, args.runs, || spawn_one(count));
    let mut run_medians = Vec::new();
    let mut run_p90 = Vec::new();
    let mut brackets = Vec::new();
    for (mut samples, bracket) in runs {
        let q = Quantiles::of(&mut samples);
        run_medians.push(q.median);
        run_p90.push(q.p90);
        brackets.push(bracket);
    }
    bracket_rows.push(("one thread".to_string(), brackets));
    let shown = range(&run_medians, 1);
    let (m, p90) = (median(&mut run_medians), median(&mut run_p90));
    println!("| one thread spawned and joined | a run | µs, median (range) | 90th percentile |");
    println!("|---|---:|---:|---:|");
    println!(
        "| `thread::spawn(…).join()` | {count} | {} ({shown}) | {} |",
        f1(m),
        f1(p90)
    );
    println!(
        "\n| a pool of threads | pools a run | µs until every thread runs, median (range) | µs until every one is joined | µs per thread |"
    );
    println!("|---:|---:|---:|---:|---:|");
    let pools = args.scaled(20).max(2) as usize;
    for n in numbers(args, "pools", &[15, 63, 127]) {
        let n = n as usize;
        let runs = bracketed(br, args.runs, || spawn_pools(n, pools));
        let mut ups = Vec::new();
        let mut totals = Vec::new();
        let mut brackets = Vec::new();
        for (pool_times, bracket) in runs {
            let mut up: Vec<f64> = pool_times.iter().map(|p| p.0).collect();
            let mut total: Vec<f64> = pool_times.iter().map(|p| p.1).collect();
            ups.push(median(&mut up));
            totals.push(median(&mut total));
            brackets.push(bracket);
        }
        let shown = range(&ups, 0);
        let (up, total) = (median(&mut ups), median(&mut totals));
        println!(
            "| {n} | {pools} | {} ({shown}) | {} | {} |",
            f1(up),
            f1(total),
            f2(total / n as f64)
        );
        bracket_rows.push((format!("a pool of {n}"), brackets));
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians over {} runs of each run's median, after a warm-up run; a pool's threads each wait at a barrier the main thread waits at too, so the first time is until every thread has started running, the second until every one is joined.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// process: process start and the image's load
// ------------------------------------------------------------------------------------------

/// `count` starts of `manytalk` with `arguments`, each to its exit; every start's ms.
fn starts(cli: &Cli, arguments: &[&str], count: usize) -> Vec<f64> {
    (0..count)
        .map(|_| {
            let t = Instant::now();
            let out = Command::new(&cli.manytalk)
                .args(arguments)
                .env("MT_PAD", "x".repeat(support::inherited_pad()))
                .output()
                .expect("manytalk starts");
            assert!(
                out.status.success(),
                "manytalk {arguments:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect()
}

fn process(cli: &Cli, args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "process start (ADR-025 B.2 `process`): `manytalk --version`, and `manytalk run --eval '0'` with its image's load, from start to exit",
    );
    let image = cli.image.to_string_lossy().into_owned();
    let rows: Vec<(&str, Vec<&str>, usize)> = vec![
        (
            "`manytalk --version`",
            vec!["--version"],
            args.scaled(40).max(4) as usize,
        ),
        (
            "`manytalk run --image … --eval '0'`",
            vec!["run", "--image", image.as_str(), "--eval", "0"],
            args.scaled(20).max(4) as usize,
        ),
    ];
    println!(
        "| command | starts a run | ms per start, median (range) | 90th percentile | minimum |"
    );
    println!("|---|---:|---:|---:|---:|");
    let mut bracket_rows = Vec::new();
    for (label, arguments, count) in &rows {
        let runs = bracketed(br, args.runs, || starts(cli, arguments, *count));
        let mut medians = Vec::new();
        let mut p90 = Vec::new();
        let mut mins = Vec::new();
        let mut brackets = Vec::new();
        for (mut samples, bracket) in runs {
            let q = Quantiles::of(&mut samples);
            medians.push(q.median);
            p90.push(q.p90);
            mins.push(q.min);
            brackets.push(bracket);
        }
        let shown = range(&medians, 2);
        println!(
            "| {label} | {count} | {} ({shown}) | {} | {} |",
            f2(median(&mut medians)),
            f2(median(&mut p90)),
            f2(mins.iter().copied().fold(f64::INFINITY, f64::min))
        );
        bracket_rows.push((label.to_string(), brackets));
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians over {} runs of each run's median, after a warm-up run; each start from `Command::output` to the exit, the image {} bytes.",
        args.runs,
        std::fs::metadata(&cli.image).map_or(0, |m| m.len())
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// commit: first touch through the heap and the system allocator; small allocations
// ------------------------------------------------------------------------------------------

/// Words of each object the heap rows allocate: 1 024 slots, 8 KiB and its header.
const OBJECT_WORDS: usize = 1024;

/// One run of the heap rows over `mib` MiB: a fresh heap's first semispace written by allocation,
/// the second after a collection, the first again after another (warm), each µs per MiB, and the
/// heap's creation in µs.
fn heap_touch(mib: usize) -> [f64; 4] {
    let words = (mib << 20) / 8;
    let objects = words / (OBJECT_WORDS + 2);
    let t = Instant::now();
    let mut heap = Heap::new(HeapConfig {
        initial_words: words + (8 << 20) / 8,
        ..HeapConfig::default()
    });
    let created = t.elapsed().as_secs_f64() * 1e6;
    let class = ClassIndex::new(1).expect("a class index");
    let mut roots = RootSet::new();
    let fill = |heap: &mut Heap, roots: &mut RootSet| -> f64 {
        let before = heap.shared().collections();
        let t = Instant::now();
        for _ in 0..objects {
            let object = heap
                .alloc(WorkerId(0), roots, AllocRequest::words(class, OBJECT_WORDS))
                .expect("the bench's objects fit the heap");
            black_box(object);
        }
        let us = t.elapsed().as_secs_f64() * 1e6;
        assert_eq!(
            heap.shared().collections(),
            before,
            "the heap rows allocate below the threshold"
        );
        us * 1024.0 * 1024.0 / (objects * (OBJECT_WORDS + 2) * 8) as f64
    };
    let first = fill(&mut heap, &mut roots);
    heap.collect(&mut [&mut roots]);
    let second = fill(&mut heap, &mut roots);
    heap.collect(&mut [&mut roots]);
    let warm = fill(&mut heap, &mut roots);
    [created, first, second, warm]
}

/// One run of the system allocator's row over `mib` MiB: a zeroed `Vec` allocated, a byte of every
/// 4 KiB written, then written again; µs for the allocation, µs per MiB for each pass, and the
/// buffer, which the caller keeps until the row ends — so that every run's is fresh memory: a block
/// freed and allocated again may come back with its pages resident (macOS's allocator does).
fn allocator_touch(mib: usize) -> ([f64; 3], Vec<u8>) {
    let bytes = mib << 20;
    let t = Instant::now();
    let mut buffer = black_box(vec![0u8; bytes]);
    let allocated = t.elapsed().as_secs_f64() * 1e6;
    let mut pass = |value: u8| {
        let t = Instant::now();
        for at in (0..bytes).step_by(4096) {
            buffer[at] = value;
        }
        black_box(&buffer);
        t.elapsed().as_secs_f64() * 1e6 / mib as f64
    };
    let first = pass(1);
    let warm = pass(2);
    ([allocated, first, warm], buffer)
}

/// `count` small allocations and frees (64 bytes) through the system allocator on each of
/// `threads` threads at once; ns per allocation and free on a thread (the span over `count`).
fn small_allocations(threads: usize, count: u64) -> f64 {
    let mut states = vec![0u64; threads];
    let span = par(&mut states, |_, sum| {
        for i in 0..count {
            let b = black_box(Box::new([i; 8]));
            *sum = sum.wrapping_add(b[3]);
        }
    });
    black_box(states);
    span.as_secs_f64() * 1e9 / count as f64
}

fn commit(args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "commit and first touch (ADR-025 B.2 `commit`): the heap's own semispaces, the system allocator, small allocations",
    );
    let mib = (args.scaled(256) as usize).max(16);
    let arm = if cfg!(all(windows, not(feature = "zeroed-semispaces"))) {
        "the reservation committed ahead of its carves, 16 MiB at a time (ADR-024 B.6)"
    } else if cfg!(windows) {
        "the zeroed allocation (the measuring feature `zeroed-semispaces`, ADR-025 V4)"
    } else {
        "the zeroed allocation"
    };
    println!("_The heap's semispaces here: {arm}._\n");
    let mut bracket_rows = Vec::new();
    let runs = bracketed(br, args.runs, || heap_touch(mib));
    let mut columns: [Vec<f64>; 4] = Default::default();
    let mut brackets = Vec::new();
    for (values, bracket) in runs {
        for (column, value) in columns.iter_mut().zip(values) {
            column.push(value);
        }
        brackets.push(bracket);
    }
    bracket_rows.push(("the heap".to_string(), brackets));
    let shown: Vec<String> = columns.iter().map(|c| range(c, 1)).collect();
    let [created, first, second, warm] = columns.map(|mut c| median(&mut c));
    println!(
        "| path | MiB | µs to create | µs per MiB, first touch (first semispace) | first touch (second semispace) | written again (warm) | first touch less warm |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|");
    println!(
        "| the heap's semispaces (objects of {OBJECT_WORDS} words) | {mib} | {} ({}) | {} ({}) | {} ({}) | {} ({}) | {} |",
        f1(created),
        shown[0],
        f1(first),
        shown[1],
        f1(second),
        shown[2],
        f1(warm),
        shown[3],
        f1((first + second) / 2.0 - warm)
    );
    let mut kept: Vec<Vec<u8>> = Vec::new();
    let runs = bracketed(br, args.runs, || {
        let (values, buffer) = allocator_touch(mib);
        kept.push(buffer);
        values
    });
    drop(kept);
    let mut columns: [Vec<f64>; 3] = Default::default();
    let mut brackets = Vec::new();
    for (values, bracket) in runs {
        for (column, value) in columns.iter_mut().zip(values) {
            column.push(value);
        }
        brackets.push(bracket);
    }
    bracket_rows.push(("the system allocator".to_string(), brackets));
    let shown: Vec<String> = columns.iter().map(|c| range(c, 1)).collect();
    let [allocated, first, warm] = columns.map(|mut c| median(&mut c));
    println!(
        "| the system allocator (a zeroed `Vec`, a byte every 4 KiB) | {mib} | {} ({}) | {} ({}) | - | {} ({}) | {} |",
        f1(allocated),
        shown[0],
        f1(first),
        shown[1],
        f1(warm),
        shown[2],
        f1(first - warm)
    );
    println!(
        "\n| small allocations (64 bytes, allocated and freed) | threads | per thread | ns per allocation and free, median (range) |"
    );
    println!("|---|---:|---:|---:|");
    for threads in [1usize, 15] {
        let count = args.scaled(if threads == 1 { 20_000_000 } else { 5_000_000 });
        let runs = bracketed(br, args.runs, || small_allocations(threads, count));
        let mut ns: Vec<f64> = runs.iter().map(|(v, _)| *v).collect();
        let shown = range(&ns, 2);
        println!(
            "| the system allocator | {threads} | {count} | {} ({shown}) |",
            f2(median(&mut ns))
        );
        bracket_rows.push((
            format!("small allocations, {threads} thread(s)"),
            runs.into_iter().map(|(_, b)| b).collect(),
        ));
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians over {} runs, after a warm-up run. The heap rows: a fresh `Heap` (`HeapConfig::default()`'s reservation, its threshold above {mib} MiB) filled by allocating word objects, which writes every word; a collection with no roots makes the other semispace active, a second one the first again, whose pages were touched: the last column is first touch's own cost. A heap's creation allocates its tables and reserves (off Windows: allocates zeroed) both semispaces. The system allocator's row keeps every run's buffer until the row ends, so that each run writes fresh memory.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// memory: latency and bandwidth
// ------------------------------------------------------------------------------------------

/// Words in a cache line of 64 bytes.
const LINE_WORDS: usize = 8;

/// A buffer of `bytes` whose cache lines form one random cycle (Sattolo's algorithm): the first word
/// of each line holds the index of the next line.
fn chase_buffer(bytes: usize, seed: usize) -> Vec<u64> {
    let lines = (bytes / 64).max(2);
    let mut buffer = vec![0u64; lines * LINE_WORDS];
    for (i, line) in buffer
        .as_chunks_mut::<LINE_WORDS>()
        .0
        .iter_mut()
        .enumerate()
    {
        line[0] = i as u64;
    }
    let mut rng = support::Rng::of(seed);
    for i in (1..lines).rev() {
        let j = (rng.next() % i as u64) as usize;
        buffer.swap(i * LINE_WORDS, j * LINE_WORDS);
    }
    buffer
}

/// `loads` dependent loads through `buffer`'s cycle; ns per load.
fn chase(buffer: &[u64], loads: u64) -> f64 {
    let mut at = 0usize;
    let t = Instant::now();
    for _ in 0..loads {
        at = buffer[at * LINE_WORDS] as usize;
    }
    black_box(at);
    t.elapsed().as_secs_f64() * 1e9 / loads as f64
}

/// `passes` streaming reads of `buffer` split among `threads` threads at once; GB/s.
fn stream_read(buffer: &[u64], threads: usize, passes: usize) -> f64 {
    let chunk = buffer.len() / threads;
    let mut sums = vec![0u64; threads];
    let span = par(&mut sums, |i, sum| {
        let part = &buffer[i * chunk..(i + 1) * chunk];
        for _ in 0..passes {
            let mut acc = [0u64; 4];
            for words in part.as_chunks::<4>().0 {
                for (a, w) in acc.iter_mut().zip(words) {
                    *a = a.wrapping_add(*w);
                }
            }
            *sum = sum.wrapping_add(acc.iter().fold(0, |a, b| a.wrapping_add(*b)));
        }
    });
    black_box(sums);
    (chunk * threads * 8 * passes) as f64 / span.as_secs_f64() / 1e9
}

/// `passes` copies of `source` into `target`, split among `threads` threads at once; GB/s counting
/// the bytes read and written.
fn stream_copy(source: &[u64], target: &mut [u64], threads: usize, passes: usize) -> f64 {
    let chunk = source.len() / threads;
    let mut parts: Vec<&mut [u64]> = target.chunks_mut(chunk).take(threads).collect();
    let span = par(&mut parts, |i, part| {
        for _ in 0..passes {
            part.copy_from_slice(&source[i * chunk..(i + 1) * chunk]);
            black_box(&part);
        }
    });
    (2 * chunk * threads * 8 * passes) as f64 / span.as_secs_f64() / 1e9
}

fn memory(args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "the memory (ADR-025 B.2 `memory`): a dependent-load chase over 16 KiB to 4 GiB, and streaming reads and copies on 1, 8 and one thread per core",
    );
    let max_mib = args
        .option("max-mib")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(if args.quick { 64 } else { 4096 });
    let loads = args.scaled(1 << 24);
    let mut bracket_rows = Vec::new();
    println!("| buffer | lines | loads a run | ns per load, median (range) |");
    println!("|---:|---:|---:|---:|");
    let mut size = 16usize << 10;
    while size <= max_mib << 20 {
        let buffer = chase_buffer(size, size.trailing_zeros() as usize);
        let runs = bracketed(br, args.runs, || chase(&buffer, loads));
        let mut ns: Vec<f64> = runs.iter().map(|(v, _)| *v).collect();
        let shown = range(&ns, 2);
        let label = if size >= 1 << 30 {
            format!("{} GiB", size >> 30)
        } else if size >= 1 << 20 {
            format!("{} MiB", size >> 20)
        } else {
            format!("{} KiB", size >> 10)
        };
        println!(
            "| {label} | {} | {loads} | {} ({shown}) |",
            size / 64,
            f2(median(&mut ns))
        );
        bracket_rows.push((
            format!("chase, {label}"),
            runs.into_iter().map(|(_, b)| b).collect(),
        ));
        drop(buffer);
        size *= 2;
    }
    let stream_mib = args
        .option("stream-mib")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(if args.quick { 256 } else { 2048 });
    let cores = core_count();
    let threads: Vec<usize> = numbers(args, "threads", &[1, 8, cores as u64])
        .into_iter()
        .map(|t| t as usize)
        .filter(|&t| t > 0)
        .collect();
    let passes = (args.scaled(4) as usize).max(1);
    println!("\n| stream | MiB | threads | passes a run | GB/s, median (range) |");
    println!("|---|---:|---:|---:|---:|");
    let words = (stream_mib << 20) / 8;
    {
        let mut buffer = vec![0u64; words];
        for (i, w) in buffer.iter_mut().enumerate() {
            *w = i as u64;
        }
        for &t in &threads {
            let runs = bracketed(br, args.runs, || stream_read(&buffer, t, passes));
            let mut gb: Vec<f64> = runs.iter().map(|(v, _)| *v).collect();
            let shown = range(&gb, 1);
            println!(
                "| read (a sum of every word) | {stream_mib} | {t} | {passes} | {} ({shown}) |",
                f1(median(&mut gb))
            );
            bracket_rows.push((
                format!("read, {t} threads"),
                runs.into_iter().map(|(_, b)| b).collect(),
            ));
        }
    }
    {
        let source: Vec<u64> = (0..words / 2).map(|i| i as u64).collect();
        let mut target = vec![0u64; words / 2];
        for &t in &threads {
            let runs = bracketed(br, args.runs, || {
                stream_copy(&source, &mut target, t, passes)
            });
            let mut gb: Vec<f64> = runs.iter().map(|(v, _)| *v).collect();
            let shown = range(&gb, 1);
            println!(
                "| copy (`copy_from_slice`, read + written) | {} + {} | {t} | {passes} | {} ({shown}) |",
                stream_mib / 2,
                stream_mib / 2,
                f1(median(&mut gb))
            );
            bracket_rows.push((
                format!("copy, {t} threads"),
                runs.into_iter().map(|(_, b)| b).collect(),
            ));
        }
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians over {} runs, after a warm-up run. The chase: one random cycle through every cache line of the buffer, each load's address the word it loaded (the latency, the TLB's reach included: 4 KiB pages on both x86 systems, 16 KiB on the Mac); the streams split their buffer among the threads, released together, the span from the first thread's start to the last one's end; one thread per core is {cores} here.",
        args.runs
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// main
// ------------------------------------------------------------------------------------------

fn main() {
    // The measuring feature `timer-period` (ADR-025 V3): a 1 ms system timer for this bench's life
    // on Windows, so that `timer`'s in-process waits run under it; nothing elsewhere.
    #[cfg(all(windows, feature = "timer-period"))]
    let timer_period = mt_platform::TimerPeriod::begin(1);
    let args = Args::parse();
    support::header(
        "ADR-025 B.2: one core's interpreter, the system's primitives and the memory (mt-conformance bench `platform_costs`)",
        &args,
    );
    let mut br = Bracketer::from_args(&args);
    let needs_image = ["interp", "timer", "process"].iter().any(|s| args.wants(s));
    let cli = if needs_image {
        Cli::locate(&args, "platform-costs-kernel.mtimage")
    } else {
        None
    };
    if let Some(cli) = &cli {
        println!(
            "- binary {}; image {}",
            cli.manytalk.display(),
            cli.image.display()
        );
        if !args.quick {
            // The image, if the bench has just built it, is a fresh file the system looks at.
            let (cpu, waited) = support::settle(60);
            println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
        }
    }
    #[cfg(all(windows, feature = "timer-period"))]
    println!(
        "- the measuring feature `timer-period`: {}",
        match &timer_period {
            Ok(period) => format!(
                "a {} ms system timer asked of Windows for this bench's life (`timeBeginPeriod`, ADR-025 V3)",
                period.period()
            ),
            Err(error) => format!("refused: {error}"),
        }
    );
    let features: Vec<&str> = [
        ("timer-period", cfg!(feature = "timer-period")),
        ("zeroed-semispaces", cfg!(feature = "zeroed-semispaces")),
    ]
    .into_iter()
    .filter_map(|(name, on)| on.then_some(name))
    .collect();
    println!(
        "- features: {}",
        if features.is_empty() {
            "none".to_string()
        } else {
            features.join(", ")
        }
    );
    println!();
    if let Some(cli) = &cli
        && args.wants("interp")
    {
        interp(cli, &args, &mut br);
    }
    if args.wants("wake") {
        wake(&args, &mut br);
    }
    if args.wants("timer") {
        timer(cli.as_ref(), &args, &mut br);
    }
    if args.wants("spawn") {
        spawn(&args, &mut br);
    }
    if let Some(cli) = &cli
        && args.wants("process")
    {
        process(cli, &args, &mut br);
    }
    if args.wants("commit") {
        commit(&args, &mut br);
    }
    if args.wants("memory") {
        memory(&args, &mut br);
    }
}
