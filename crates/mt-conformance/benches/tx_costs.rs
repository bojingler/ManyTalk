//! ADR-019 D.9's measurements on the kernel image (slice WS-T2.3; §34.4 "rollback coverage",
//! "conflict detection", "conflict recovery", "failure publication", the `Plain` path of C.1):
//! what a transaction costs a Smalltalk program, against the same code outside an attempt.
//!
//! Sections (`--only` picks them by name):
//!
//! - `rollback` and `detection` run Smalltalk loops through `manytalk run --eval` on an image built
//!   from `corpus/` (the release binary next to this bench, `cargo build --release -p manytalk`, or
//!   `--manytalk PATH`; the image is built into the target directory at the start, or `--image
//!   PATH`). Each doit times itself with `SystemClock monotonicMillis` outside its loop, so
//!   process start and image load stay outside; a loop of `M` attempts runs `Transaction atomic: [
//!   body ]`, its twin `[ body ] value` — the same block activation outside an attempt. The added
//!   cost per operation is the twins' difference, less the empty transaction's per attempt
//!   (`rollback`: an empty transaction — entry checkpoint, mode switches, read-only commit —, an
//!   owned write undo-logged first and again with the filter's hit; `detection`: reads and writes
//!   of `SharedStorage` cells, `var` class variables and class-side `var` slots, through the
//!   fixtures `TransactionRegionZeroBindings` and `TransactionRegionZeroClassSide`).
//! - `failures`: an exception signalled inside `Transaction atomic:` and handled outside it — its
//!   encoding, the rollback and the reconstruction (L.3–L.4) — against the same exception signalled
//!   and handled outside an attempt, by encoded size (`ConformancePayloadFailure`'s bounded
//!   sequence of 0, 64 and 1 024 elements); and the reserved-failure path (L.7) when
//!   `--fi-manytalk PATH` names a release build with the feature `fault-injection` (built in a
//!   target directory of its own, so that the plain binary stays), against the same abort under a
//!   governor that never fires.
//! - `retry` runs in-process, on the kernel image booted as `tm_support::ExecSession` boots it: a
//!   process is stepped until its attempt has written `k` owned slots and allocated `w` words, and
//!   `Interpreter::retry_attempt` is timed — the frames dropped, the undo log replayed, the logs
//!   dropped, the chunks discarded (B.6 steps 1–2) —, then the steps to the next attempt's entry —
//!   the retry point, the backoff's yields, the next attempt's entry (B.6 step 3); by logged entry,
//!   by discarded byte, and with `k` shared cells read and written.
//! - `plain`: C.1's dispatch-bound loop (`PLAIN`, the loop M5.0 measured: `at:put:` and `at:`
//!   primitives, `max:`, `OrderedCollection` sends and their instance-variable bytecodes) on this
//!   build and, with `--base-manytalk PATH --base-image PATH`, on another — e4b4bfb's release build
//!   in its own target directory —, the runs alternating.
//!
//! **Several builds** (slice WS-P1.2; ADR-021 E.4 a's flag and E.4 c's three builds): `--build
//! NAME=MANYTALK,IMAGE`, repeated, names the release binaries and images the image-level sections
//! run on instead of this build alone — `rollback`, `detection` and `failures` run each twin pair
//! on every build in turn, round by round, and `plain` alternates the builds run by run (the base
//! of `--base-manytalk`, when given, among them); every row is reported per build, and `plain`
//! against the first build. `g5` (with `--build` or alone) runs ADR-018 G.5's program outside a
//! transaction on 1 and 15 workers on every build, alternating — what the flag's rule calls
//! G.5's bodies.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench tx_costs`
//! (`-- --quick` is the smoke run; `--runs N`; the options above).

mod support;
#[path = "../tests/tm_support/mod.rs"]
mod tm_support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use mt_interp::{Executor, Run, Step};
use mt_process::RetryWait;
use support::{Args, Section, f1, f2, median};

/// C.1's dispatch-bound loop: one million iterations of `at:put:` and `at:` primitives, `max:`
/// and `OrderedCollection` sends with their instance-variable bytecodes; answers its own
/// milliseconds. Valid on e4b4bfb's corpus as on this one.
const PLAIN: &str = "| t0 a oc var m | a := Array new: 100. oc := OrderedCollection new. m := 0. \
     t0 := SystemClock monotonicMillis. \
     1 to: 1000000 do: [ :i | \
         a at: i \\\\ 100 + 1 put: i. \
         m := m max: (a at: i \\\\ 100 + 1). \
         oc addLast: i. \
         oc size > 10 ifTrue: [ oc removeFirst ] ]. \
     SystemClock monotonicMillis - t0";

/// The release `manytalk` and the image it runs the doits on.
struct Cli {
    manytalk: PathBuf,
    image: PathBuf,
}

impl Cli {
    /// The binary next to this bench (`target/release/manytalk`, `manytalk.exe` on Windows:
    /// `support::image::beside_bench`) or `--manytalk`, and an image built from `corpus/` into the
    /// same directory, or `--image`.
    fn locate(args: &Args, option: &str) -> Option<Cli> {
        let manytalk = match args.option(option) {
            Some(path) => PathBuf::from(path),
            None if option == "manytalk" => support::image::beside_bench()?,
            None => return None,
        };
        if !manytalk.exists() {
            println!(
                "_{} not found: `cargo build --release -p manytalk` first, or pass --{option} PATH_",
                manytalk.display()
            );
            return None;
        }
        let image_option = match option {
            "manytalk" => "image",
            "fi-manytalk" => "fi-image",
            _ => "base-image",
        };
        let image = match args.option(image_option) {
            Some(path) => PathBuf::from(path),
            None => {
                let image = manytalk.with_file_name("tx-costs-kernel.mtimage");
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

    /// The binary at `manytalk` over the image at `image`, both as given (`--build`).
    fn at(manytalk: PathBuf, image: PathBuf) -> Cli {
        Cli { manytalk, image }
    }

    /// Runs `doit` with the `run` options `flags` and answers every integer of the last line it
    /// printed (an Array of milliseconds).
    fn run_values(&self, flags: &[&str], doit: &str) -> Vec<f64> {
        // The support's doit (ADR-025's amendment, slice WS-P3.7): this command as it was, unless
        // `--perf`, `--warm-ms` or the runs' clock ask for more.
        let (mut run, text) = support::image::Doit::new(&self.manytalk, doit);
        run.command()
            .arg("run")
            .arg("--reference")
            .arg("--image")
            .arg(&self.image)
            .args(flags)
            .arg("--eval")
            .arg(&text);
        let out = run.output().expect("manytalk runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let values: Vec<f64> = text
            .lines()
            .last()
            .unwrap_or("")
            .split(|c: char| !c.is_ascii_digit() && c != '-')
            .filter_map(|w| w.parse::<f64>().ok())
            .collect();
        assert!(
            out.status.success() && values.len() >= 2,
            "{doit}\nanswered: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        values
    }

    /// Runs `doit` and answers the first integer it printed: its own milliseconds.
    fn run(&self, doit: &str) -> f64 {
        let (mut run, text) = support::image::Doit::new(&self.manytalk, doit);
        run.command()
            .arg("run")
            .arg("--reference")
            .arg("--image")
            .arg(&self.image)
            .arg("--eval")
            .arg(&text);
        let out = run.output().expect("manytalk runs");
        let text = String::from_utf8_lossy(&out.stdout);
        text.split(|c: char| !c.is_ascii_digit() && c != '-')
            .find_map(|w| w.parse::<f64>().ok())
            .unwrap_or_else(|| {
                panic!(
                    "{doit}\nanswered: {text}{}",
                    String::from_utf8_lossy(&out.stderr)
                )
            })
    }
}

/// A doit of `m` iterations of `each` (which may use `k`, the iteration, `a`, an Array of 1 000
/// nils, and `s`, a `SharedStorage` of 1 000 cells holding 0), timing itself.
fn doit(m: u64, each: &str) -> String {
    format!(
        "| t0 a s | a := Array new: 1000. s := SharedStorage size: 1000 initial: 0. \
         t0 := SystemClock monotonicMillis. \
         1 to: {m} do: [ :k | {each} ]. \
         SystemClock monotonicMillis - t0"
    )
}

/// A build the image-level sections run on: its name, its binary and its image.
struct Build {
    name: String,
    cli: Cli,
}

/// The builds of `--build NAME=MANYTALK,IMAGE` (repeatable), or `cli` alone as "this build".
fn builds(args: &Args, cli: Cli) -> Vec<Build> {
    let given: Vec<Build> = args
        .options
        .iter()
        .filter(|(key, _)| key == "build")
        .filter_map(|(_, value)| {
            let (name, paths) = value.split_once('=')?;
            let (manytalk, image) = paths.split_once(',')?;
            Some(Build {
                name: name.to_string(),
                cli: Cli::at(PathBuf::from(manytalk), PathBuf::from(image)),
            })
        })
        .collect();
    if given.is_empty() {
        vec![Build {
            name: "this build".into(),
            cli,
        }]
    } else {
        given
    }
}

/// Per build, the medians of `inside` and `outside` in milliseconds: one warm-up of each on every
/// build, then `runs` rounds, each running the pair on every build in turn.
fn twins(builds: &[Build], args: &Args, inside: &str, outside: &str) -> Vec<(f64, f64)> {
    for b in builds {
        let _ = (b.cli.run(inside), b.cli.run(outside));
    }
    let mut samples = vec![(Vec::new(), Vec::new()); builds.len()];
    for _ in 0..args.runs {
        for (b, (i, o)) in builds.iter().zip(samples.iter_mut()) {
            o.push(b.cli.run(outside));
            i.push(b.cli.run(inside));
        }
    }
    samples
        .iter_mut()
        .map(|(i, o)| (median(i), median(o)))
        .collect()
}

/// One row of a twins table.
struct Row {
    name: &'static str,
    /// Attempts, and operations per attempt.
    m: u64,
    ops: u64,
    body: String,
}

/// Runs `rows` as twin loops on every build and prints them, one line per build; answers each
/// build's empty transaction's ns per attempt.
fn twins_table(builds: &[Build], args: &Args, rows: &[Row], empty: Option<&[f64]>) -> Vec<f64> {
    println!(
        "| measurement | attempts × operations | build | outside, ms | inside, ms | outside, ns per operation | added inside, ns per operation |"
    );
    println!("|---|---:|---|---:|---:|---:|---:|");
    let mut per_attempt: Vec<f64> = match empty {
        Some(e) => e.to_vec(),
        None => vec![0.0; builds.len()],
    };
    for row in rows {
        let m = args.scaled(row.m);
        let inside = doit(m, &format!("Transaction atomic: [ {} ]", row.body));
        let outside = doit(m, &format!("[ {} ] value", row.body));
        let medians = twins(builds, args, &inside, &outside);
        let ops = (m * row.ops) as f64;
        for (k, (b, &(t_in, t_out))) in builds.iter().zip(&medians).enumerate() {
            let added = if row.ops == 1 && empty.is_none() {
                per_attempt[k] = (t_in - t_out) * 1e6 / m as f64;
                per_attempt[k]
            } else {
                ((t_in - t_out) * 1e6 - per_attempt[k] * m as f64) / ops
            };
            println!(
                "| {} | {m} × {} | {} | {} | {} | {} | {} |",
                row.name,
                row.ops,
                b.name,
                f1(t_out),
                f1(t_in),
                f2(t_out * 1e6 / ops),
                f2(added)
            );
        }
    }
    per_attempt
}

/// `name value` per build, for a sentence.
fn per_build(builds: &[Build], values: &[f64]) -> String {
    builds
        .iter()
        .zip(values)
        .map(|(b, v)| format!("{} {}", b.name, f1(*v)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn rollback(builds: &[Build], args: &Args) -> Vec<f64> {
    let s =
        Section::start("rollback coverage of owner-only storage (C.2–C.4), through `manytalk run`");
    let rows = [
        Row {
            name: "an empty transaction: entry checkpoint, mode switches, read-only commit (per attempt)",
            m: 400_000,
            ops: 1,
            body: "k".into(),
        },
        Row {
            name: "owned write, first in the attempt (undo-logged; 1 000 slots of an older Array)",
            m: 3_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | a at: i put: k ]".into(),
        },
        Row {
            name: "owned write, repeated (the undo filter's hit; one slot 1 000 times)",
            m: 3_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | a at: 1 put: i ]".into(),
        },
        Row {
            name: "owned read (no instrumentation)",
            m: 3_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | a at: i ]".into(),
        },
    ];
    let empty = twins_table(builds, args, &rows, None);
    println!(
        "\nThe added cost of a write subtracts the empty transaction's ns per attempt: {}.",
        per_build(builds, &empty)
    );
    s.end();
    empty
}

fn detection(builds: &[Build], args: &Args, empty: &[f64]) {
    let s = Section::start(
        "conflict detection on shared storage (D.2–D.5) at the image level, through `manytalk run`",
    );
    let rows = [
        Row {
            name: "`SharedStorage` read (`sharedAt`): with its read-set entry against the ordinary read",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | s at: i ]".into(),
        },
        Row {
            name: "`SharedStorage` write (`sharedAtPut`): buffered, its share of the commit (1 000 locations), against the ordinary write",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | s at: i put: k ]".into(),
        },
        Row {
            name: "`var` class variable read (`pushGlobal` in a class method)",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | TransactionRegionZeroBindings at: 1 ]".into(),
        },
        Row {
            name: "`var` class variable write (`storeGlobal`; one location rewritten, one committed)",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | TransactionRegionZeroBindings at: 1 put: i ]".into(),
        },
        Row {
            name: "class-side `var` slot read (a stripe)",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | TransactionRegionZeroClassSide at: 1 ]".into(),
        },
        Row {
            name: "class-side `var` slot write (a stripe; one location rewritten, one committed)",
            m: 2_000,
            ops: 1000,
            body: "1 to: 1000 do: [ :i | TransactionRegionZeroClassSide at: 1 put: i ]".into(),
        },
    ];
    let _ = twins_table(builds, args, &rows, Some(empty));
    println!(
        "\nThe added cost subtracts the empty transaction's ns per attempt: {}.",
        per_build(builds, empty)
    );
    s.end();
}

/// A loop of `m` failures signalled by `signal`, handled outside by `on: class`.
fn failure_doit(m: u64, inside: bool, signal: &str, class: &str) -> String {
    let protected = if inside {
        format!("Transaction atomic: [ {signal} ]")
    } else {
        format!("[ {signal} ] value")
    };
    doit(
        m,
        &format!("[ {protected} ] on: {class} do: [ :e | e return: k ]"),
    )
}

fn failures(builds: &[Build], fi: Option<&Cli>, args: &Args, empty: &[f64]) {
    let s = Section::start(
        "failure publication (L.3–L.7): an exception crossing the abort boundary, through `manytalk run`",
    );
    println!(
        "| failure | failures | build | outside, µs per failure | inside, µs per failure | added: encoding, rollback, reconstruction, µs |"
    );
    println!("|---|---:|---|---:|---:|---:|");
    let m = args.scaled(20_000);
    let mut cases = vec![(
        "`Error signal: 'boundary'` (typed: `messageText`)".to_string(),
        "Error signal: 'boundary'".to_string(),
        "Error",
    )];
    for n in [0, 64, 1024] {
        // A literal Array is read-only and lies outside the attempt, so the bounded sequence is
        // admissible and copied (typed delivery); the value `1 -> 2`, built in the attempt, is
        // copied out too.
        let items = vec!["0"; n].join(" ");
        cases.push((
            format!(
                "`ConformancePayloadFailure`: a value and a bounded sequence of {n} elements (typed)"
            ),
            format!(
                "ConformancePayloadFailure new setPayload: 1 -> 2 reference: nil items: #({items}); signal: 'payload'"
            ),
            "ConformancePayloadFailure",
        ));
    }
    for (name, signal, class) in &cases {
        let medians = twins(
            builds,
            args,
            &failure_doit(m, true, signal, class),
            &failure_doit(m, false, signal, class),
        );
        for ((b, &(t_in, t_out)), e) in builds.iter().zip(&medians).zip(empty) {
            println!(
                "| {name} | {m} | {} | {} | {} | {} |",
                b.name,
                f2(t_out * 1e3 / m as f64),
                f2(t_in * 1e3 / m as f64),
                f2(((t_in - t_out) * 1e6 / m as f64 - e) / 1e3)
            );
        }
    }
    match fi {
        None => println!(
            "\nThe reserved-failure path (L.7) needs a release build with the feature `fault-injection`: `--fi-manytalk PATH`."
        ),
        Some(fi) => {
            // Every abort under a governor that fails the encoding's first allocation (the
            // reserved TransactionFailure, #encodingExhaustion), against the same abort under one
            // that never fires.
            let governed = |operation: &str, nth: u64| {
                doit(
                    m,
                    &format!(
                        "RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #{operation} nth: {nth} during: [ [ Transaction atomic: [ Error signal: 'reserved' ] ] on: Error do: [ :e | e return: k ] ]"
                    ),
                )
            };
            let fi = [Build {
                name: "fault-injection".into(),
                cli: Cli::at(fi.manytalk.clone(), fi.image.clone()),
            }];
            let (t_reserved, t_normal) = twins(
                &fi,
                args,
                &governed("failureEncode", 1),
                &governed("failureReconstruct", 1_000_000),
            )[0];
            println!(
                "| the reserved failure (L.7: the encoding's first allocation fails), against the same abort under a governor that never fires | {m} | fault-injection | {} | {} | {} |",
                f2(t_normal * 1e3 / m as f64),
                f2(t_reserved * 1e3 / m as f64),
                f2((t_reserved - t_normal) * 1e3 / m as f64)
            );
        }
    }
    println!(
        "\nThe added cost subtracts the empty transaction's ns per attempt ({}); the outside column is the same exception signalled and handled outside an attempt.",
        per_build(builds, empty)
    );
    s.end();
}

/// The internal retry, in-process (B.6): rollback and re-entry by logged entry and discarded byte.
fn retry(args: &Args) {
    let s = Section::start(
        "conflict recovery (B.6): an internal retry, in-process on the booted kernel image, µs",
    );
    let mut session = tm_support::ExecSession::booted(tm_support::Executors::Reference(1));
    println!(
        "| attempt's logs | rollback (`retry_attempt`: frames, undo replay, logs, chunks), µs | re-entry (retry point, backoff, entry), µs | backoff yields |"
    );
    println!("|---|---:|---:|---:|");
    // A transaction asks for the token of §16.8.2 at its `HOLD_AFTER`-th discard, and a wait for the token
    // is the scheduler's to end, not this loop's: a process retries fewer times than that. The samples
    // are the retries that back off 64 yields, the most there are (B.9), as nearly all were before.
    const RETRIES: u32 = mt_authority::precedence::HOLD_AFTER - 2;
    const LONGEST_FROM: u32 = 6;
    let processes = if args.quick { 1 } else { 2 };
    let configs: [(&str, usize, usize, usize); 8] = [
        ("1 undo entry", 0, 0, 0),
        ("101 undo entries", 100, 0, 0),
        ("1 001 undo entries", 1000, 0, 0),
        ("10 001 undo entries", 10_000, 0, 0),
        ("1 undo entry, 8 KiB allocated", 0, 1 << 10, 0),
        ("1 undo entry, 128 KiB allocated", 0, 1 << 14, 0),
        ("1 undo entry, 1 MiB allocated", 0, 1 << 17, 0),
        ("1 undo entry, 1 000 cells read and written", 0, 0, 1000),
    ];
    for (name, k, words, cells) in configs {
        let source = format!(
            "| arr marker cells | arr := Array new: {}. marker := Array new: 1. \
             cells := SharedStorage size: {} initial: 0. \
             Transaction atomic: [ | junk | junk := Array new: {words}. \
                 1 to: {k} do: [ :i | arr at: i put: i ]. \
                 1 to: {cells} do: [ :i | cells at: i put: (cells at: i) + 1 ]. \
                 marker at: 1 put: junk size ]. \
             marker at: 1",
            k.max(1),
            cells.max(1)
        );
        let full = |p: &mt_process::Process| {
            p.attempt
                .as_ref()
                .is_some_and(|a| a.undo.len() == k + 1 && a.census().redo.cells == cells)
        };
        let (mut rollbacks, mut entries, mut yields_seen) = (Vec::new(), Vec::new(), 0u32);
        for _ in 0..processes {
            let mut process = session.spawn(&source);
            for retry in 1..=RETRIES {
                for _ in 0..50_000_000u64 {
                    if full(&process) {
                        break;
                    }
                    match session.interp.step(&mut session.heap, &mut process) {
                        Step::Continue | Step::Yield => {}
                        other => panic!("{name}: the stepped process ended: {other:?}"),
                    }
                }
                assert!(full(&process), "{name}: the attempt never filled its logs");
                let started = Instant::now();
                let step =
                    session
                        .interp
                        .retry_attempt(&mut session.heap, &mut process, RetryWait::None);
                let rollback = started.elapsed();
                assert_eq!(step, Step::ModeSwitch, "{name}");
                let started = Instant::now();
                let mut yields = 0u32;
                while process.txn.is_none() {
                    match session.interp.step(&mut session.heap, &mut process) {
                        Step::Yield => yields += 1,
                        Step::Continue => {}
                        other => panic!("{name}: the retry point ended: {other:?}"),
                    }
                }
                let entry = started.elapsed();
                if retry >= LONGEST_FROM {
                    rollbacks.push(rollback.as_secs_f64() * 1e6);
                    entries.push(entry.as_secs_f64() * 1e6);
                    yields_seen = yields;
                }
            }
            // The last attempt runs to its commit.
            let pid = Executor::new(&mut session.interp, &mut session.heap)
                .admit(process)
                .expect("admitted");
            let done = Executor::new(&mut session.interp, &mut session.heap).run_until(
                pid,
                Some(2_000_000_000),
                None,
            );
            assert!(matches!(done, Run::Done(_)), "{name}: {done:?}");
        }
        println!(
            "| {name} | {} | {} | {yields_seen} |",
            f2(median(&mut rollbacks)),
            f2(median(&mut entries))
        );
    }
    println!(
        "\nEvery attempt also writes one marker slot, its last undo entry. The k-th consecutive retry backs off min(2^k, 64) yields (B.9); the samples are a process's 6th to 14th retry, whose re-entry includes 64. At its 16th a transaction asks for the token (§16.8.2), which only a scheduler hands on."
    );
    s.end();
}

fn plain(builds: &[Build], args: &Args) {
    let s = Section::start(
        "the `Plain` path (C.1): the dispatch-bound loop, ms per million iterations",
    );
    let base = Cli::locate(args, "base-manytalk");
    let runs = args.runs.max(5);
    let mut samples: Vec<Vec<f64>> = vec![Vec::new(); builds.len()];
    let mut other = Vec::new();
    for b in builds {
        let _ = b.cli.run(PLAIN);
    }
    if let Some(b) = &base {
        let _ = b.run(PLAIN);
    }
    for _ in 0..runs {
        if let Some(b) = &base {
            other.push(b.run(PLAIN));
        }
        for (b, v) in builds.iter().zip(samples.iter_mut()) {
            v.push(b.cli.run(PLAIN));
        }
    }
    println!("| build | runs (ms) | median, ms |");
    println!("|---|---|---:|");
    let line = |name: &str, v: &mut Vec<f64>| {
        let shown: Vec<String> = v.iter().map(|x| format!("{x:.0}")).collect();
        let m = median(v);
        println!("| {name} | {} | {:.0} |", shown.join(", "), m);
        m
    };
    let medians: Vec<f64> = builds
        .iter()
        .zip(samples.iter_mut())
        .map(|(b, v)| line(&format!("{} ({})", b.name, b.cli.manytalk.display()), v))
        .collect();
    for (b, m) in builds.iter().zip(&medians).skip(1) {
        println!(
            "\n{} against {}: {:+.1} %.",
            b.name,
            builds[0].name,
            (m / medians[0] - 1.0) * 100.0
        );
    }
    if let Some(b) = &base {
        let base_median = line(&format!("base ({})", b.manytalk.display()), &mut other);
        println!(
            "\n{} against the base: {:+.1} %.",
            builds[0].name,
            (medians[0] / base_median - 1.0) * 100.0
        );
    } else if builds.len() == 1 {
        println!(
            "\nNo base: `--base-manytalk PATH --base-image PATH` names e4b4bfb's release build and its image."
        );
    }
    s.end();
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-019 D.9: what a transaction costs a Smalltalk program (mt-conformance bench `tx_costs`)",
        &args,
    );
    let explicit = args.options.iter().any(|(key, _)| key == "build");
    let cli = if explicit {
        // `--build` names every binary: this build's own is neither built nor looked for.
        Some(Cli::at(PathBuf::new(), PathBuf::new()))
    } else {
        Cli::locate(&args, "manytalk")
    };
    let fi = Cli::locate(&args, "fi-manytalk");
    let builds = cli.map(|cli| builds(&args, cli));
    if let Some(builds) = &builds {
        for b in builds {
            println!(
                "- {}: binary {}; image {}",
                b.name,
                b.cli.manytalk.display(),
                b.cli.image.display()
            );
        }
        println!();
        let mut empty = vec![f64::NAN; builds.len()];
        if args.wants("rollback") || args.wants("detection") || args.wants("failures") {
            empty = rollback(builds, &args);
        }
        if args.wants("detection") {
            detection(builds, &args, &empty);
        }
        if args.wants("failures") {
            failures(builds, fi.as_ref(), &args, &empty);
        }
    }
    if args.wants("retry") {
        retry(&args);
    }
    if let Some(builds) = &builds
        && args.wants("plain")
    {
        plain(builds, &args);
    }
    if let Some(builds) = &builds
        && args.wants("g5")
    {
        g5(builds, &args);
    }
}

/// ADR-018 G.5's program outside a transaction (10 µs bodies, K = 100 000), its inline loop and
/// its operation timed; answers `{ inline. elapsed }`.
const G5: &str = "| k l t0 inline t1 results elapsed var total | k := 100000. l := 50. \
     t0 := SystemClock monotonicMillis. total := 0. \
     1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. \
     inline := SystemClock monotonicMillis - t0. t1 := SystemClock monotonicMillis. \
     results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ]. \
     elapsed := SystemClock monotonicMillis - t1. \
     total = (results inject: 0 into: [ :a :b | a + b ]) ifFalse: [ Error signal: 'G.5 check' ]. \
     { inline. elapsed }";

/// G.5's bodies on the builds (slice WS-P1.2; ADR-021 E.4 a's third measure of the flag): the
/// program on 1 and 15 workers, the builds alternating run by run.
fn g5(builds: &[Build], args: &Args) {
    let s = Section::start(
        "G.5's bodies (ADR-018 G.5's program outside a transaction, 10 µs bodies) on every build, through `manytalk run`",
    );
    println!(
        "| workers | build | inline, ms | elapsed, ms | speed-up | µs per invocation, (elapsed − inline) / K on one worker |"
    );
    println!("|---:|---|---:|---:|---:|---:|");
    for workers in ["1", "15"] {
        for b in builds {
            let _ = b.cli.run_values(&["--workers", workers], G5);
        }
        let mut samples: Vec<(Vec<f64>, Vec<f64>)> = vec![(Vec::new(), Vec::new()); builds.len()];
        for _ in 0..args.runs {
            for (b, (inline, elapsed)) in builds.iter().zip(samples.iter_mut()) {
                let v = b.cli.run_values(&["--workers", workers], G5);
                inline.push(v[0]);
                elapsed.push(v[1]);
            }
        }
        for (b, (inline, elapsed)) in builds.iter().zip(samples.iter_mut()) {
            let (i, e) = (median(inline), median(elapsed));
            println!(
                "| {workers} | {} | {} | {} | {}× | {} |",
                b.name,
                f1(i),
                f1(e),
                f2(i / e),
                if workers == "1" {
                    f2((e - i) * 1e3 / 100_000.0)
                } else {
                    "-".into()
                }
            );
        }
    }
    println!(
        "\nMedians of {}, the builds alternating run by run; K = 100 000 bodies of L = 50 iterations, compute-only callbacks (ADR-018 G.5 verbatim).",
        args.runs
    );
    s.end();
}
