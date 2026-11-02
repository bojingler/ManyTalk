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
// smt: hyper-threads against real cores (the owner's addition D56)
// ------------------------------------------------------------------------------------------

/// A workload of `smt`: one core's interpreter loop through `manytalk run`, a pure integer loop,
/// the memory chase past an L3 slice, a streaming read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Load {
    Interp,
    Alu,
    Chase,
    Stream,
}

impl Load {
    const ALL: [Load; 4] = [Load::Interp, Load::Alu, Load::Chase, Load::Stream];

    fn name(self) -> &'static str {
        match self {
            Load::Interp => "interp",
            Load::Alu => "alu",
            Load::Chase => "chase",
            Load::Stream => "stream",
        }
    }

    fn parse(text: &str) -> Option<Load> {
        Load::ALL.into_iter().find(|l| l.name() == text)
    }

    fn what(self) -> &'static str {
        match self {
            Load::Interp => {
                "(i) the interpreter: `interp`'s monomorphic send loop, `manytalk run` under the reference executor"
            }
            Load::Alu => {
                "(ii) a pure integer loop in Rust: four independent multiply–xorshift chains"
            }
            Load::Chase => {
                "(iii) the dependent-load chase over 256 MiB, past an L3 slice: latency-bound"
            }
            Load::Stream => {
                "(iv) a streaming read, a sum of every word of 512 MiB: bandwidth-bound"
            }
        }
    }

    /// The unit of its throughput and the factor that scales a rate in units per second to it.
    fn unit(self) -> (&'static str, f64) {
        match self {
            Load::Interp => ("M sends/s", 1e-6),
            Load::Alu => ("G iterations/s", 1e-9),
            Load::Chase => ("M loads/s", 1e-6),
            Load::Stream => ("GB/s", 1e-9),
        }
    }
}

/// One copy's work in `smt`, a sixteenth of it under `--quick`.
struct SmtWork {
    sends: u64,
    alu: u64,
    chase_bytes: usize,
    chase_loads: u64,
    stream_bytes: usize,
    stream_passes: usize,
}

impl SmtWork {
    fn of(args: &Args) -> SmtWork {
        SmtWork {
            sends: args.scaled(4_000_000),
            alu: args.scaled(1 << 30),
            chase_bytes: 256 << 20,
            chase_loads: args.scaled(1 << 23),
            stream_bytes: 512 << 20,
            stream_passes: args.scaled(64) as usize,
        }
    }
}

/// The interpreter copy's doit: `interp`'s send loop of `n`, started at the wall clock's `start`
/// (ms since the epoch) so that two copies in two processes run their loops at once; answers
/// `{ ms }`.
fn smt_interp_doit(n: u64, start: u128) -> String {
    format!(
        "| t0 ms n start var x | n := {n}. start := {start}. x := 0. \
         [ SystemClock wallMillis < start ] whileTrue: [ ]. \
         t0 := SystemClock monotonicMillis. 1 to: n do: [ :i | x := i yourself ]. \
         ms := SystemClock monotonicMillis - t0. \
         (x = n) ifFalse: [ Error signal: 'platform_costs: a wrong result' ]. {{ ms }}"
    )
}

/// Four independent multiply–xorshift chains of `iterations` steps: the integer units' throughput.
fn alu(iterations: u64) -> u64 {
    let (mut a, mut b, mut c, mut d) = (1u64, 2u64, 3u64, 4u64);
    for _ in 0..black_box(iterations) {
        a = a.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
        a ^= a >> 29;
        b = b.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(3);
        b ^= b >> 27;
        c = c.wrapping_mul(0x94D0_49BB_1331_11EB).wrapping_add(5);
        c ^= c >> 31;
        d = d.wrapping_mul(0xD6E8_FEB8_6659_FD93).wrapping_add(7);
        d ^= d >> 32;
    }
    black_box(a ^ b ^ c ^ d)
}

/// One pass of a sum over `buffer`.
fn sum_pass(buffer: &[u64]) -> u64 {
    let mut acc = [0u64; 4];
    for words in buffer.as_chunks::<4>().0 {
        for (a, w) in acc.iter_mut().zip(words) {
            *a = a.wrapping_add(*w);
        }
    }
    acc.iter().fold(0, |a, b| a.wrapping_add(*b))
}

/// Pins the calling thread to `cpu` (Linux: `taskset -p -c` on its own id).
fn pin_self(cpu: usize) -> Result<(), String> {
    let (tid, _) = thread_stat().ok_or("no thread id (/proc/thread-self/stat)")?;
    let out = Command::new("taskset")
        .args(["-p", "-c", &cpu.to_string(), &tid.to_string()])
        .output()
        .map_err(|e| format!("taskset did not start: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "taskset -p -c {cpu} {tid}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// A copy's outcome in the child: its seconds, its units of work, its CPU before and after.
type CopyOutcome = Result<(f64, f64, i64, i64), String>;

/// The child of one `smt` run (`--smt-child interp,bg:chase`, …): its copies, each a thread — the
/// interpreter's thread running `manytalk run` —, inside the affinity the parent started it in; on
/// Linux each copy pinned to its CPU of `--smt-cpus` (an interpreter copy's process by `taskset
/// -c`). Prints a line a copy: `copy I LOAD seconds S units U cpus B A` — an interpreter's copy
/// `cpus CPU -2`, its process placed by `taskset -c` and not read back. A copy marked `bg:` runs
/// until every other copy has finished, its sibling's background.
fn smt_child(args: &Args) {
    let spec = args.option("smt-child").unwrap_or_default();
    let copies: Vec<(Load, bool)> = spec
        .split(',')
        .filter_map(|c| {
            let (background, name) = match c.strip_prefix("bg:") {
                Some(name) => (true, name),
                None => (false, c),
            };
            Load::parse(name).map(|l| (l, background))
        })
        .collect();
    let cpus: Vec<usize> = args
        .option("smt-cpus")
        .map(parse_cpu_list)
        .unwrap_or_default();
    let work = SmtWork::of(args);
    let manytalk = args.option("manytalk").map(std::path::PathBuf::from);
    let image = args.option("image").map(std::path::PathBuf::from);
    // Every copy's buffer is made before the copies start.
    let buffers: Vec<Vec<u64>> = copies
        .iter()
        .enumerate()
        .map(|(i, (load, _))| match load {
            Load::Chase => chase_buffer(work.chase_bytes, 7 + i),
            Load::Stream => (0..work.stream_bytes / 8).map(|w| w as u64).collect(),
            _ => Vec::new(),
        })
        .collect();
    let foreground_threads = copies
        .iter()
        .filter(|(l, bg)| !bg && *l != Load::Interp)
        .count();
    let start = Barrier::new(foreground_threads + 1);
    let wall_start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        + 600;
    let stop = std::sync::atomic::AtomicBool::new(false);
    let results: Vec<CopyOutcome> = thread::scope(|scope| {
        let handles: Vec<_> = copies
            .iter()
            .enumerate()
            .map(|(i, &(load, background))| {
                let (cpus, buffers, start, stop, work) = (&cpus, &buffers, &start, &stop, &work);
                let (manytalk, image) = (&manytalk, &image);
                scope.spawn(move || -> CopyOutcome {
                    let cpu = cpus.get(i).copied();
                    if let Some(cpu) = cpu
                        && load != Load::Interp
                    {
                        pin_self(cpu)?;
                    }
                    let before = thread_stat().map_or(-1, |s| s.1);
                    if !background && load != Load::Interp {
                        start.wait();
                    }
                    let t = Instant::now();
                    let units = match (load, background) {
                        (Load::Interp, _) => {
                            let (Some(manytalk), Some(image)) = (manytalk, image) else {
                                return Err("no manytalk for the interpreter's copy".into());
                            };
                            let doit = smt_interp_doit(work.sends, wall_start);
                            let mut command = match cpu {
                                Some(cpu) => {
                                    let mut c = Command::new("taskset");
                                    c.arg("-c").arg(cpu.to_string()).arg(manytalk);
                                    c
                                }
                                None => Command::new(manytalk),
                            };
                            let out = command
                                .arg("run")
                                .arg("--image")
                                .arg(image)
                                .arg("--eval")
                                .arg(&doit)
                                .env("MT_PAD", "x".repeat(support::inherited_pad()))
                                .output()
                                .map_err(|e| format!("manytalk did not start: {e}"))?;
                            let text = String::from_utf8_lossy(&out.stdout);
                            let ms = support::image::integers(text.lines().last().unwrap_or(""));
                            match ms.first() {
                                Some(&ms) if out.status.success() => {
                                    // The process was started by `taskset -c CPU` (Linux), not
                                    // read back: its CPU and the mark -2.
                                    let pinned = cpu.map_or(-1, |c| c as i64);
                                    return Ok((ms / 1e3, work.sends as f64, pinned, -2));
                                }
                                _ => {
                                    return Err(format!(
                                        "the interpreter's copy failed: {text}{}",
                                        String::from_utf8_lossy(&out.stderr)
                                    ));
                                }
                            }
                        }
                        (Load::Alu, false) => {
                            alu(work.alu);
                            work.alu as f64 * 4.0
                        }
                        (Load::Chase, false) => {
                            chase(&buffers[i], work.chase_loads);
                            work.chase_loads as f64
                        }
                        (Load::Stream, false) => {
                            for _ in 0..work.stream_passes {
                                black_box(sum_pass(&buffers[i]));
                            }
                            (buffers[i].len() * 8 * work.stream_passes) as f64
                        }
                        (load, true) => {
                            let mut units = 0.0;
                            while !stop.load(Ordering::Acquire) {
                                units += match load {
                                    Load::Chase => {
                                        chase(&buffers[i], 1 << 16);
                                        (1u64 << 16) as f64
                                    }
                                    Load::Stream => {
                                        black_box(sum_pass(&buffers[i]));
                                        (buffers[i].len() * 8) as f64
                                    }
                                    _ => {
                                        alu(1 << 20);
                                        (4u64 << 20) as f64
                                    }
                                };
                            }
                            units
                        }
                    };
                    let seconds = t.elapsed().as_secs_f64();
                    Ok((seconds, units, before, thread_stat().map_or(-1, |s| s.1)))
                })
            })
            .collect();
        if foreground_threads > 0 {
            start.wait();
        }
        // The foreground copies first, then the background ones are told to stop.
        let mut out: Vec<Option<CopyOutcome>> = (0..copies.len()).map(|_| None).collect();
        let mut handles: Vec<_> = handles.into_iter().map(Some).collect();
        for (i, (_, background)) in copies.iter().enumerate() {
            if !background && let Some(h) = handles[i].take() {
                out[i] = Some(h.join().unwrap_or_else(|_| Err("a copy panicked".into())));
            }
        }
        stop.store(true, Ordering::Release);
        for (i, h) in handles.iter_mut().enumerate() {
            if let Some(h) = h.take() {
                out[i] = Some(h.join().unwrap_or_else(|_| Err("a copy panicked".into())));
            }
        }
        out.into_iter()
            .map(|r| r.expect("every copy joined"))
            .collect()
    });
    for (i, ((load, background), result)) in copies.iter().zip(results).enumerate() {
        match result {
            Ok((seconds, units, before, after)) => println!(
                "copy {i} {}{} seconds {seconds:.6} units {units:.0} cpus {before} {after}",
                if *background { "bg:" } else { "" },
                load.name()
            ),
            Err(e) => println!("copy {i} failed: {}", e.replace('\n', " ")),
        }
    }
}

/// One copy of an `smt` run as the child reported it.
#[derive(Clone, Debug)]
struct CopyRun {
    background: bool,
    seconds: f64,
    units: f64,
    cpus: (i64, i64),
}

/// A placement of `smt`: its name, its CPUs (the machine's numbering) and, on Windows, the mask
/// `start /affinity` takes.
struct SmtPlace {
    name: &'static str,
    what: &'static str,
    cpus: Vec<usize>,
    mask: Option<String>,
}

/// The three placements from `tools/machine.py topology`: (A) the first CPU of `pair-smt` alone,
/// its sibling idle; (B) `pair-smt`, one core's two threads; (C) `pair-slice`, two cores of one L3
/// slice; on Windows each with its mask (A's the lowest bit of `pair-smt`'s).
fn smt_places() -> Result<Vec<SmtPlace>, String> {
    let read = |name: &str, mask: bool| {
        let mut a = vec!["topology", "--placement", name];
        if mask {
            a.push("--mask");
        }
        support::machine_py(&a)
            .ok_or_else(|| format!("no placement {name} (`tools/machine.py topology`)"))
    };
    let pair = parse_cpu_list(&read("pair-smt", false)?);
    let slice = parse_cpu_list(&read("pair-slice", false)?);
    if pair.len() != 2 || slice.len() != 2 {
        return Err(
            "the topology names no pair of one core's threads or of one slice's cores".into(),
        );
    }
    let masks = if cfg!(windows) {
        let pair_mask = read("pair-smt", true)?;
        let slice_mask = read("pair-slice", true)?;
        let hex = |m: &str| {
            m.split_once(':')
                .map(|(_, h)| h.to_string())
                .unwrap_or_default()
        };
        let pair_bits = u64::from_str_radix(&hex(&pair_mask), 16).map_err(|e| e.to_string())?;
        let lowest = pair_bits.isolate_lowest_one();
        [
            Some(format!("{lowest:x}")),
            Some(hex(&pair_mask)),
            Some(hex(&slice_mask)),
        ]
    } else {
        [None, None, None]
    };
    let [a_mask, b_mask, c_mask] = masks;
    Ok(vec![
        SmtPlace {
            name: "A",
            what: "one copy alone on a core, its sibling idle",
            cpus: vec![pair[0]],
            mask: a_mask,
        },
        SmtPlace {
            name: "B",
            what: "two copies on one core's two hardware threads",
            cpus: pair.clone(),
            mask: b_mask,
        },
        SmtPlace {
            name: "C",
            what: "two copies on two cores of one L3 slice",
            cpus: slice,
            mask: c_mask,
        },
    ])
}

/// Runs one `smt` row once: the child under the placement's affinity — `taskset -c LIST` on Linux,
/// `cmd /c start /b /wait /affinity MASK` on Windows —; answers its copies.
fn smt_run(
    spec: &str,
    place: &SmtPlace,
    cli: Option<&Cli>,
    args: &Args,
) -> Result<Vec<CopyRun>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let list = place
        .cpus
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut command = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", "/b", "/wait", "/affinity"])
            .arg(place.mask.as_deref().unwrap_or("1"))
            .arg(&exe);
        c
    } else {
        let mut c = Command::new("taskset");
        c.arg("-c").arg(&list).arg(&exe);
        c
    };
    command.arg("--smt-child").arg(spec);
    if !cfg!(windows) {
        command.arg("--smt-cpus").arg(&list);
    }
    if args.quick {
        command.arg("--quick");
    }
    if let Some(cli) = cli {
        command
            .arg("--manytalk")
            .arg(&cli.manytalk)
            .arg("--image")
            .arg(&cli.image);
    }
    let out = command
        .output()
        .map_err(|e| format!("the child did not start: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut copies = Vec::new();
    for line in text.lines().filter(|l| l.starts_with("copy ")) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.get(2) == Some(&"failed:") {
            return Err(line.to_string());
        }
        let number = |key: &str| -> Option<f64> {
            let at = words.iter().position(|w| *w == key)?;
            words.get(at + 1)?.parse().ok()
        };
        let cpus_at = words.iter().position(|w| *w == "cpus");
        copies.push(CopyRun {
            background: words.get(2).is_some_and(|w| w.starts_with("bg:")),
            seconds: number("seconds").unwrap_or(f64::NAN),
            units: number("units").unwrap_or(f64::NAN),
            cpus: cpus_at.map_or((-1, -1), |at| {
                (
                    words.get(at + 1).and_then(|w| w.parse().ok()).unwrap_or(-1),
                    words.get(at + 2).and_then(|w| w.parse().ok()).unwrap_or(-1),
                )
            }),
        });
    }
    if copies.is_empty() || !out.status.success() {
        return Err(format!(
            "the child answered nothing (status {:?}): {text}{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(copies)
}

/// An `smt` row measured over its runs: per run the foreground copies' mean time and their summed
/// throughput, the background copy's throughput, and the copies' CPUs.
struct SmtMeasured {
    times: Vec<f64>,
    throughputs: Vec<f64>,
    background: Vec<f64>,
    cpus: Vec<String>,
    brackets: Vec<Bracket>,
    failed: Option<String>,
}

fn smt_measure(
    spec: &str,
    place: &SmtPlace,
    cli: Option<&Cli>,
    args: &Args,
    br: &mut Bracketer,
) -> SmtMeasured {
    let mut m = SmtMeasured {
        times: Vec::new(),
        throughputs: Vec::new(),
        background: Vec::new(),
        cpus: Vec::new(),
        brackets: Vec::new(),
        failed: None,
    };
    for (run, bracket) in bracketed(br, args.runs, || smt_run(spec, place, cli, args)) {
        m.brackets.push(bracket);
        match run {
            Ok(copies) => {
                let fg: Vec<&CopyRun> = copies.iter().filter(|c| !c.background).collect();
                m.times
                    .push(fg.iter().map(|c| c.seconds).sum::<f64>() / fg.len().max(1) as f64);
                m.throughputs
                    .push(fg.iter().map(|c| c.units / c.seconds).sum::<f64>());
                m.background.extend(
                    copies
                        .iter()
                        .filter(|c| c.background)
                        .map(|c| c.units / c.seconds),
                );
                m.cpus.push(
                    copies
                        .iter()
                        .map(|c| match c.cpus {
                            (-1, -1) => "-".to_string(),
                            (cpu, -2) if cpu >= 0 => format!("{cpu} (`taskset -c`)"),
                            (_, -2) => "-".to_string(),
                            (before, after) => format!("{before}→{after}"),
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            Err(e) => m.failed = Some(e),
        }
    }
    m.cpus.dedup();
    m
}

fn smt(cli: Option<&Cli>, args: &Args, br: &mut Bracketer) {
    let s = Section::start(
        "hyper-threads against real cores (the owner's addition D56, `smt`): four workloads alone on a core, on one core's two threads and on two cores of one L3 slice",
    );
    if cfg!(target_os = "macos") {
        println!(
            "_Not applicable: the Mac has no simultaneous multithreading, and macOS pins no thread of a user process to a core (ADR-025 D56)._"
        );
        s.end();
        return;
    }
    let places = match smt_places() {
        Ok(places) => places,
        Err(e) => {
            println!("_Not run: {e}._");
            s.end();
            return;
        }
    };
    for place in &places {
        println!(
            "- ({}) {}: cpus {}{}",
            place.name,
            place.what,
            place
                .cpus
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            place.mask.as_ref().map_or(String::new(), |m| format!(
                " (`start /affinity {m}`, in the group Windows gives the process)"
            ))
        );
    }
    println!();
    let loads: Vec<Load> = Load::ALL
        .into_iter()
        .filter(|l| *l != Load::Interp || cli.is_some())
        .collect();
    let mut bracket_rows = Vec::new();
    // results[load][place]
    let mut results: Vec<Vec<SmtMeasured>> = Vec::new();
    for &load in &loads {
        let mut by_place = Vec::new();
        for place in &places {
            let spec = if place.name == "A" {
                load.name().to_string()
            } else {
                format!("{},{}", load.name(), load.name())
            };
            let m = smt_measure(&spec, place, cli, args, br);
            bracket_rows.push((
                format!("{}, ({})", load.name(), place.name),
                m.brackets.clone(),
            ));
            by_place.push(m);
        }
        results.push(by_place);
    }
    println!(
        "| workload | placement | copies | per-copy time, s, median (range) | total throughput, median | the copies' CPUs, before → after |"
    );
    println!("|---|---|---:|---:|---:|---|");
    for (l, &load) in loads.iter().enumerate() {
        let (unit, scale) = load.unit();
        for (p, place) in places.iter().enumerate() {
            let m = &results[l][p];
            if let Some(e) = &m.failed {
                println!(
                    "| {} | ({}) | - | failed: {e} | | |",
                    load.what(),
                    place.name
                );
                continue;
            }
            let shown = range(&m.times, 3);
            println!(
                "| {} | ({}) {} | {} | {} ({shown}) | {} {unit} | {} |",
                load.what(),
                place.name,
                place.what,
                if place.name == "A" { 1 } else { 2 },
                f3(median(&mut m.times.clone())),
                f2(median(&mut m.throughputs.clone()) * scale),
                if cfg!(target_os = "linux") {
                    m.cpus.join("; ")
                } else {
                    "-".into()
                }
            );
        }
    }
    println!(
        "\n| workload | the SMT yield: throughput (B) / (A) | the per-thread slowdown: time (B) / (A) | two cores of one slice: throughput (C) / (A) |"
    );
    println!("|---|---:|---:|---:|");
    for (l, &load) in loads.iter().enumerate() {
        let med = |p: usize, f: &dyn Fn(&SmtMeasured) -> Vec<f64>| median(&mut f(&results[l][p]));
        let (ta, tb, tc) = (
            med(0, &|m| m.throughputs.clone()),
            med(1, &|m| m.throughputs.clone()),
            med(2, &|m| m.throughputs.clone()),
        );
        let (sa, sb) = (med(0, &|m| m.times.clone()), med(1, &|m| m.times.clone()));
        println!(
            "| {} | {}× | {}× | {}× |",
            load.name(),
            f2(tb / ta),
            f2(sb / sa),
            f2(tc / ta)
        );
    }
    if cli.is_some() {
        println!(
            "\n| the interpreter loop on one core's thread, its sibling running | the loop's time, s, median (range) | slowdown against the loop alone (A) | the sibling's throughput |"
        );
        println!("|---|---:|---:|---:|");
        let alone = median(&mut results[0][0].times.clone());
        for (sibling, label) in [
            (Load::Chase, "(iii) the chase"),
            (Load::Stream, "(iv) the streaming read"),
        ] {
            let spec = format!("interp,bg:{}", sibling.name());
            let m = smt_measure(&spec, &places[1], cli, args, br);
            bracket_rows.push((
                format!("interp beside {}, (B)", sibling.name()),
                m.brackets.clone(),
            ));
            if let Some(e) = &m.failed {
                println!("| {label} | failed: {e} | | |");
                continue;
            }
            let (unit, scale) = sibling.unit();
            let shown = range(&m.times, 3);
            let t = median(&mut m.times.clone());
            println!(
                "| {label} | {} ({shown}) | {}× | {} {unit} |",
                f3(t),
                f2(t / alone),
                f2(median(&mut m.background.clone()) * scale)
            );
        }
    }
    print_brackets(&bracket_rows, br);
    println!(
        "\nMedians of {} runs, after a warm-up run. Each run is a child process of this bench started inside the placement — `taskset -c` with `tools/machine.py topology`'s CPUs on Linux, where each copy is also pinned to its own CPU (a thread by `taskset -p -c` on its id, the interpreter's process by `taskset -c`) and reads its CPU back from `/proc/thread-self/stat`; `cmd /c start /b /wait /affinity` with the placement's mask on Windows, the copies where the system puts them inside it —, so the CPU readings are taken outside the pinned process. The copies of a run start together: threads at a barrier, the interpreter's processes at one instant of the wall clock after their image loads; a copy's time is its own loop's (the doit's clock for the interpreter's). The throughput sums the copies' rates; the SMT yield is what a second hardware thread adds to one core's work, the per-thread slowdown what it costs each thread, and (C) the core-against-core reference. The mixed rows run the interpreter's loop on one thread of a core while its sibling runs the chase or the streaming read for as long as the loop runs.{}",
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
// main
// ------------------------------------------------------------------------------------------

fn main() {
    // The measuring feature `timer-period` (ADR-025 V3): a 1 ms system timer for this bench's life
    // on Windows, so that `timer`'s in-process waits run under it; nothing elsewhere.
    #[cfg(all(windows, feature = "timer-period"))]
    let timer_period = mt_platform::TimerPeriod::begin(1);
    let args = Args::parse();
    // A child of the `smt` section (D56): its copies, inside the affinity its parent gave it.
    if args.option("smt-child").is_some() {
        smt_child(&args);
        return;
    }
    support::header(
        "ADR-025 B.2: one core's interpreter, the system's primitives and the memory (mt-conformance bench `platform_costs`)",
        &args,
    );
    let mut br = Bracketer::from_args(&args);
    let needs_image = ["interp", "timer", "process", "smt"]
        .iter()
        .any(|s| args.wants(s));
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
    if args.wants("smt") {
        smt(cli.as_ref(), &args, &mut br);
    }
}
