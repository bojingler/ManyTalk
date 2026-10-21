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
    /// The binary next to this bench (`target/release/manytalk`) or `--manytalk`, and an image
    /// built from `corpus/` into the same directory, or `--image`.
    fn locate(args: &Args, option: &str) -> Option<Cli> {
        let manytalk = match args.option(option) {
            Some(path) => PathBuf::from(path),
            None if option == "manytalk" => std::env::current_exe()
                .ok()?
                .parent()?
                .parent()?
                .join("manytalk"),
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

    /// Runs `doit` and answers the first integer it printed: its own milliseconds.
    fn run(&self, doit: &str) -> f64 {
        let out = Command::new(&self.manytalk)
            .arg("run")
            .arg("--image")
            .arg(&self.image)
            .arg("--eval")
            .arg(doit)
            .output()
            .expect("manytalk runs");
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

/// The medians of `inside` and `outside`, the runs alternating, in milliseconds.
fn twins(cli: &Cli, args: &Args, inside: &str, outside: &str) -> (f64, f64) {
    let _ = (cli.run(inside), cli.run(outside));
    let (mut i, mut o) = (Vec::new(), Vec::new());
    for _ in 0..args.runs {
        o.push(cli.run(outside));
        i.push(cli.run(inside));
    }
    (median(&mut i), median(&mut o))
}

/// One row of a twins table.
struct Row {
    name: &'static str,
    /// Attempts, and operations per attempt.
    m: u64,
    ops: u64,
    body: String,
}

/// Runs `rows` as twin loops and prints them; answers the empty transaction's ns per attempt.
fn twins_table(cli: &Cli, args: &Args, rows: &[Row], empty: Option<f64>) -> f64 {
    println!(
        "| measurement | attempts × operations | outside, ms | inside, ms | outside, ns per operation | added inside, ns per operation |"
    );
    println!("|---|---:|---:|---:|---:|---:|");
    let mut per_attempt = empty.unwrap_or(0.0);
    for row in rows {
        let m = args.scaled(row.m);
        let inside = doit(m, &format!("Transaction atomic: [ {} ]", row.body));
        let outside = doit(m, &format!("[ {} ] value", row.body));
        let (t_in, t_out) = twins(cli, args, &inside, &outside);
        let ops = (m * row.ops) as f64;
        let added = if row.ops == 1 && empty.is_none() {
            per_attempt = (t_in - t_out) * 1e6 / m as f64;
            per_attempt
        } else {
            ((t_in - t_out) * 1e6 - per_attempt * m as f64) / ops
        };
        println!(
            "| {} | {m} × {} | {} | {} | {} | {} |",
            row.name,
            row.ops,
            f1(t_out),
            f1(t_in),
            f2(t_out * 1e6 / ops),
            f2(added)
        );
    }
    per_attempt
}

fn rollback(cli: &Cli, args: &Args) -> f64 {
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
    let empty = twins_table(cli, args, &rows, None);
    println!(
        "\nThe added cost of a write subtracts the empty transaction's {} ns per attempt.",
        f1(empty)
    );
    s.end();
    empty
}

fn detection(cli: &Cli, args: &Args, empty: f64) {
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
    let _ = twins_table(cli, args, &rows, Some(empty));
    println!(
        "\nThe added cost subtracts the empty transaction's {} ns per attempt.",
        f1(empty)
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

fn failures(cli: &Cli, fi: Option<&Cli>, args: &Args, empty: f64) {
    let s = Section::start(
        "failure publication (L.3–L.7): an exception crossing the abort boundary, through `manytalk run`",
    );
    println!(
        "| failure | failures | outside, µs per failure | inside, µs per failure | added: encoding, rollback, reconstruction, µs |"
    );
    println!("|---|---:|---:|---:|---:|");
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
        let (t_in, t_out) = twins(
            cli,
            args,
            &failure_doit(m, true, signal, class),
            &failure_doit(m, false, signal, class),
        );
        println!(
            "| {name} | {m} | {} | {} | {} |",
            f2(t_out * 1e3 / m as f64),
            f2(t_in * 1e3 / m as f64),
            f2(((t_in - t_out) * 1e6 / m as f64 - empty) / 1e3)
        );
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
            let (t_reserved, t_normal) = twins(
                fi,
                args,
                &governed("failureEncode", 1),
                &governed("failureReconstruct", 1_000_000),
            );
            println!(
                "| the reserved failure (L.7: the encoding's first allocation fails), against the same abort under a governor that never fires | {m} | {} | {} | {} |",
                f2(t_normal * 1e3 / m as f64),
                f2(t_reserved * 1e3 / m as f64),
                f2((t_reserved - t_normal) * 1e3 / m as f64)
            );
        }
    }
    println!(
        "\nThe added cost subtracts the empty transaction's {} ns per attempt; the outside column is the same exception signalled and handled outside an attempt.",
        f1(empty)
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
    let samples = if args.quick { 4 } else { 15 };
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
        let mut process = session.spawn(&source);
        let full = |p: &mt_process::Process| {
            p.attempt
                .as_ref()
                .is_some_and(|a| a.undo.len() == k + 1 && a.census().redo.cells == cells)
        };
        let (mut rollbacks, mut entries, mut yields_seen) = (Vec::new(), Vec::new(), 0u32);
        for sample in 0..=samples {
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
            if sample > 0 {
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
        println!(
            "| {name} | {} | {} | {yields_seen} |",
            f2(median(&mut rollbacks)),
            f2(median(&mut entries))
        );
    }
    println!(
        "\nEvery attempt also writes one marker slot, its last undo entry. The k-th consecutive retry backs off min(2^k, 64) yields (B.9), so the later samples' re-entry includes 64."
    );
    s.end();
}

fn plain(cli: &Cli, args: &Args) {
    let s = Section::start(
        "the `Plain` path (C.1): the dispatch-bound loop, ms per million iterations",
    );
    let base = Cli::locate(args, "base-manytalk");
    let runs = args.runs.max(5);
    let (mut slice, mut other) = (Vec::new(), Vec::new());
    let _ = cli.run(PLAIN);
    if let Some(b) = &base {
        let _ = b.run(PLAIN);
    }
    for _ in 0..runs {
        if let Some(b) = &base {
            other.push(b.run(PLAIN));
        }
        slice.push(cli.run(PLAIN));
    }
    println!("| build | runs (ms) | median, ms |");
    println!("|---|---|---:|");
    let line = |name: &str, v: &mut Vec<f64>| {
        let shown: Vec<String> = v.iter().map(|x| format!("{x:.0}")).collect();
        let m = median(v);
        println!("| {name} | {} | {:.0} |", shown.join(", "), m);
        m
    };
    let slice_median = line(
        &format!("this build ({})", cli.manytalk.display()),
        &mut slice,
    );
    if let Some(b) = &base {
        let base_median = line(&format!("base ({})", b.manytalk.display()), &mut other);
        println!(
            "\nThis build against the base: {:+.1} %.",
            (slice_median / base_median - 1.0) * 100.0
        );
    } else {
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
    let cli = Cli::locate(&args, "manytalk");
    let fi = Cli::locate(&args, "fi-manytalk");
    let mut empty = f64::NAN;
    if let Some(cli) = &cli {
        println!(
            "- binary {}; image {}\n",
            cli.manytalk.display(),
            cli.image.display()
        );
        if args.wants("rollback") || args.wants("detection") || args.wants("failures") {
            empty = rollback(cli, &args);
        }
        if args.wants("detection") {
            detection(cli, &args, empty);
        }
        if args.wants("failures") {
            failures(cli, fi.as_ref(), &args, empty);
        }
    }
    if args.wants("retry") {
        retry(&args);
    }
    if let Some(cli) = &cli
        && args.wants("plain")
    {
        plain(cli, &args);
    }
}
