//! `manytalk run --eval` on the built binary against a freshly built kernel image: first
//! light.

mod common;

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

fn manytalk(args: &[&str]) -> Output {
    common::manytalk_command()
        .args(args)
        .output()
        .expect("the manytalk binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Builds the kernel image into a per-test temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = mt_scratch::directory(&format!("manytalk-run-{name}"));
    let image = dir.join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = manytalk(&[
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    Some(image)
}

fn eval(image: &Path, expression: &str) -> Output {
    let output = manytalk(&[
        "run",
        "--eval",
        expression,
        "--image",
        image.to_str().unwrap(),
    ]);
    assert!(
        !stderr(&output).contains("panicked"),
        "{expression}: {}",
        stderr(&output)
    );
    output
}

fn expect(image: &Path, expression: &str, printed: &str) {
    let output = eval(image, expression);
    assert!(
        output.status.success(),
        "{expression}: exit {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        stdout(&output),
        stderr(&output)
    );
    assert_eq!(stdout(&output), format!("{printed}\n"), "{expression}");
}

#[test]
fn arithmetic_prints_seven() {
    let Some(image) = kernel("arithmetic") else {
        return;
    };
    expect(&image, "3 + 4", "7");
    expect(&image, "7 - 10", "-3");
    expect(&image, "6 * 7", "42");
}

#[test]
fn the_images_safe_callables_answer_after_the_round_trip() {
    // Slice WS-K91 (ADR-005's amendment): the callables the boot phase made for the class sides'
    // `local` and `once` rules have six slots since the slice; saved by `build` and loaded by
    // `run`, `Exception`'s `local Tags` rule still makes the table a tag is kept in. A callable
    // over immutable bindings made at run time shares its environment across a collection and
    // the parallel executor's workers.
    let Some(image) = kernel("safe-callables") else {
        return;
    };
    expect(&image, "| e | e := Error new. e tag: 42. e tag", "42");
    expect(
        &image,
        "| l c | l := 40. c := [ :x | x + l ] asSafeCallable. RuntimeDiagnostics collectGarbage. c value: 2",
        "42",
    );
    let output = manytalk(&[
        "run",
        "--workers",
        "4",
        "--eval",
        "| l c | l := 1. c := [ :x | x + l ] asSafeCallable. ((1 to: 1000) parallelCollect: [ :i | c value: i ]) inject: 0 into: [ :a :b | a + b ]",
        "--image",
        image.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "501500\n");
}

#[test]
fn strings_and_collections() {
    let Some(image) = kernel("collections") else {
        return;
    };
    expect(&image, "'hello' size", "5");
    expect(&image, "#(3 1 2) size", "3");
    expect(&image, "(1 to: 5) inject: 0 into: [ :a :b | a + b ]", "15");
}

#[test]
fn blocks_and_closures() {
    let Some(image) = kernel("blocks") else {
        return;
    };
    expect(&image, "[ :x | x * 2 ] value: 21", "42");
    expect(
        &image,
        "| var n | n := 0. 1 to: 10 do: [ :i | n := n + i ]. n",
        "55",
    );
}

#[test]
fn the_transcript_global_is_bound() {
    let Some(image) = kernel("transcript-global") else {
        return;
    };
    expect(&image, "Transcript class name", "#TranscriptStream");
    expect(&image, "Transcript isNil", "false");
    expect(&image, "Smalltalk class name", "#SystemDictionary");
    expect(&image, "#(1 2 3) collect: [ :x | x * x ]", "#(1 4 9)");
    expect(&image, "100 factorial printString size", "158");
    expect(&image, "3 / 4", "(3/4)");
}

#[test]
fn transcript_output_precedes_the_result() {
    let Some(image) = kernel("transcript") else {
        return;
    };
    let output = eval(&image, "Transcript show: 'hi'; cr. 42");
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("hi"), "{out}");
    assert!(out.trim_end().ends_with("42"), "{out}");
    assert!(out.find("hi") < out.find("42"), "{out}");
}

/// `Transcript` output is a one-way send to the service actor (ADR-017 J): `run` drains the
/// service before it prints the result, so even output that outpaces the device — more pieces
/// than the service's bounded mailbox holds, whose writer waits for room — is complete and in
/// order, and `Transcript flush` answers once everything written before has been written.
#[test]
fn transcript_output_stays_complete_and_ordered() {
    let Some(image) = kernel("transcript-service") else {
        return;
    };
    let output = eval(
        &image,
        "1 to: 3000 do: [ :i | Transcript show: i printString; show: ' ' ]. Transcript cr. 7",
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    let numbers: Vec<u32> = out
        .split_whitespace()
        .take(3000)
        .map(|n| n.parse().unwrap())
        .collect();
    assert_eq!(numbers, (1..=3000).collect::<Vec<u32>>());
    assert!(out.trim_end().ends_with('7'), "{out}");
    let output = eval(
        &image,
        "Transcript show: 'flushed'. Transcript flush. (Transcript contents includesSubstring: 'flushed') printString",
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.starts_with("flushed"), "{out}");
    assert!(out.trim_end().ends_with("'true'"), "{out}");
}

#[test]
fn does_not_understand_is_an_unhandled_error() {
    let Some(image) = kernel("dnu") else {
        return;
    };
    let output = eval(&image, "nil foo");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("doesNotUnderstand")
            || stderr(&output).contains("MessageNotUnderstood"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn adding_a_string_to_an_integer_is_an_error_not_a_panic() {
    let Some(image) = kernel("type-error") else {
        return;
    };
    let output = eval(&image, "3 + 'a'");
    assert_ne!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(!stderr(&output).is_empty());
}

#[test]
fn compile_errors_and_missing_images_are_reported() {
    let Some(image) = kernel("errors") else {
        return;
    };
    let output = eval(&image, "3 +");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("manytalk run: 1:"),
        "{}",
        stderr(&output)
    );
    let output = eval(&image, "zork + 1");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("undeclared"),
        "{}",
        stderr(&output)
    );
    let missing = manytalk(&["run", "--eval", "3", "--image", "/nonexistent/k.mtimage"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr(&missing).contains("does not exist"));
    // Without --eval the kernel image has no entry point.
    let entry = manytalk(&["run", image.to_str().unwrap()]);
    assert_eq!(entry.status.code(), Some(2), "{}", stderr(&entry));
    assert!(stdout(&entry).contains("no entry point"));
}

#[test]
fn value_classes_can_be_declared_at_run_time() {
    let Some(image) = kernel("value-class") else {
        return;
    };
    expect(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) name",
        "#P2",
    );
    // Instances come from factories; `new` is refused by `ValueObject class >> new` itself.
    expect(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) fromFields: #(1 2)",
        "a P2",
    );
    let output = eval(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) new",
    );
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("shouldNotImplement"),
        "{}",
        stderr(&output)
    );
    expect(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) superclass name",
        "#ValueObject",
    );
    expect(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) valueDescriptor fieldNames",
        "#(#x #y)",
    );
    expect(
        &image,
        "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) == (ValueClass named: #P2 fields: #(x y) equalityKey: #(x y))",
        "false",
    );
    expect(
        &image,
        "((ValueEqualityTest selector: #testIdenticalFieldsUnequal) runCase; yourself) class name",
        "#ValueEqualityTest",
    );
    expect(
        &image,
        "((ValueEqualityTest selector: #testDescriptorChangesRejected) runCase; yourself) class name",
        "#ValueEqualityTest",
    );
    // A rejected declaration is an InvalidDeclaration, not a crash.
    let output = eval(
        &image,
        "ValueClass named: #Bad fields: #(x x) equalityKey: #(x)",
    );
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("InvalidDeclaration"),
        "{}",
        stderr(&output)
    );
}

/// Foundation §1, ADR-021 F.7 (slice WS-K10; ADR-022's notes of slice C9.1, "A row for WS-B
/// (B8)"): the boot planner refuses a second class without a superclass, and no run-time
/// definition path makes one — `Behavior primDefine:` refuses a `#superclass` of `nil` and a
/// definition without one, and `PackageManager` refuses a header declaring `#superclass : nil`
/// as a new class, as a new version and as a header change, each before effect. A guard in
/// Rust, since a corpus test would change the image. `Object` has three subclasses, the roots
/// `ValueObject`, `IdentityObject` and `RemoteObject` (§1 as the
/// administrator revised it; ADR-T01 B.1, F row H1).
#[test]
fn no_run_time_definition_makes_a_class_without_a_superclass() {
    let Some(image) = kernel("second-root") else {
        return;
    };
    expect(
        &image,
        "| nilSuper noSuper | nilSuper := [ Behavior primDefine: { #name -> #K10Root. #superclass -> nil }. nil ] on: InvalidDeclaration do: [ :e | e return: e messageText ]. noSuper := [ Behavior primDefine: { #name -> #K10Root }. nil ] on: InvalidDeclaration do: [ :e | e return: e messageText ]. { nilSuper. noSuper. Smalltalk includesKey: #K10Root. Object subclasses size }",
        "#('superclass: not a class or the name of one' 'superclass: a class definition names its superclass' false 3)",
    );
    expect(
        &image,
        "| defined save version update | defined := PackageManager apply: (ClassSave package: #'Examples-ProgrammingModel' definition: 'Class { #name : #K10Leaf, #superclass : #IdentityObject }' comment: 'A class to re-parent.'). save := PackageManager apply: (ClassSave package: #'Examples-ProgrammingModel' definition: 'Class { #name : #K10Root, #superclass : nil }' comment: 'A second root.') ifRefused: [ :each | each ]. version := PackageManager apply: (ClassSave package: #'Examples-ProgrammingModel' definition: 'Class { #name : #K10Leaf, #superclass : nil }' comment: 'A second root.' newVersion: true methods: #()) ifRefused: [ :each | each ]. update := PackageManager apply: (ClassUpdate className: #K10Leaf definition: 'Class { #name : #K10Leaf, #superclass : nil }' comment: nil) ifRefused: [ :each | each ]. { defined kind. save tag. save text. version tag. version properties. update tag. update properties. Smalltalk includesKey: #K10Root. (Smalltalk at: #K10Leaf) superclass name. Object subclasses size }",
        "#(#classDefined #notFound 'no class named nil to define #K10Root under' #refused #(#superclass) #refused #(#superclass) false #IdentityObject 3)",
    );
}

#[test]
fn pre_boot_images_run_with_a_warning() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        return;
    }
    let dir = mt_scratch::directory("manytalk-run-preboot");
    let image = dir.join("preboot.mtimage");
    let built = manytalk(&[
        "build",
        corpus.to_str().unwrap(),
        "-o",
        image.to_str().unwrap(),
        "--no-boot",
    ]);
    assert!(built.status.success(), "{}", stderr(&built));
    assert!(
        stdout(&built).contains("boot: skipped"),
        "{}",
        stdout(&built)
    );
    let output = eval(&image, "3 + 4");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "7\n");
    assert!(stderr(&output).contains("pre-boot"), "{}", stderr(&output));
    // Without the boot, Transcript's listener list is nil and show: fails.
    let output = eval(&image, "Transcript show: 'hi'. 42");
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
}

#[test]
fn futures_run_and_deadlocks_are_reported_under_either_executor() {
    let Some(image) = kernel("futures") else {
        return;
    };
    // Without an option the parallel executor runs (the administrator's decision D269), whose report
    // names no seed.
    for (executor, ran) in [(&["--reference"][..], "(seed 1)"), (&[][..], "(parallel)")] {
        let eval = |expression: &str| {
            let words = [
                "run",
                "--image",
                image.to_str().unwrap(),
                "--eval",
                expression,
            ];
            manytalk(&[&words[..], executor].concat())
        };
        for (expression, answer) in [
            ("([ 3 + 4 ] future) value", "7\n"),
            (
                "| a b | a := [ 1 to: 3 do: [ :i | Processor yield ]. 20 ] future. b := [ 22 ] future. a value + b value",
                "42\n",
            ),
        ] {
            assert_eq!(stdout(&eval(expression)), answer, "{executor:?}");
        }
        let output = eval("Checkpoint await: #never");
        assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
        assert!(
            stderr(&output).contains(&format!("deadlock: process 1 awaiting #never {ran}")),
            "{}",
            stderr(&output)
        );
        // §19.12.8: a supervised child waits at a division by zero for its creator, who waits for
        // somebody else here. The report names the child.
        let output = eval(
            "| child | child := [ 1 / 0 ] futureSupervised. [ child awaitOutcome isFailed ] future value",
        );
        assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
        assert!(
            stderr(&output).contains(&format!(
                "deadlock: process 1 waiting on a future; process 2 waiting on an offer; \
                 process 3 waiting on a future {ran}"
            )),
            "{}",
            stderr(&output)
        );
    }
    let seeded = manytalk(&[
        "run",
        "--seed",
        "5",
        "--image",
        image.to_str().unwrap(),
        "--eval",
        "Checkpoint await: #never",
    ]);
    assert!(stderr(&seeded).contains("(seed 5)"), "{}", stderr(&seeded));
    // Slice WS-L1a's review: a seed beyond the SmallIntegers is answered as a LargeInteger (the
    // primitive failed there, and with it `TestCase`'s seeding of every test).
    let large = manytalk(&[
        "run",
        "--seed",
        "18446744073709551615",
        "--image",
        image.to_str().unwrap(),
        "--eval",
        "RuntimeDiagnostics seed",
    ]);
    assert!(large.status.success(), "{}", stderr(&large));
    assert_eq!(stdout(&large), "18446744073709551615\n");
}

/// `manytalk run` sleeps in real time (ADR-011 notes "WS-K3"): its reference executor measures
/// sleeps on the monotonic clock, so a sleep with nothing else to run lasts its duration — on
/// the virtual clock of `manytalk test` it ends at once —, so does a sleeping future's, and
/// `--parallel` agrees.
#[test]
fn sleeps_last_their_duration_in_real_time() {
    let Some(image) = kernel("sleep") else {
        return;
    };
    let image = image.to_str().unwrap();
    let cases = [
        (
            "| t | t := SystemClock monotonicMillis. SystemClock sleepMillis: 300. SystemClock monotonicMillis - t",
            300,
        ),
        (
            "| t f | t := SystemClock monotonicMillis. f := [ SystemClock sleepMillis: 200. SystemClock monotonicMillis - t ] future. f value",
            200,
        ),
    ];
    for flags in [&["--reference"][..], &["--parallel"][..]] {
        for (expression, millis) in cases {
            let started = Instant::now();
            let output =
                manytalk(&[&["run", "--image", image, "--eval", expression][..], flags].concat());
            let elapsed = started.elapsed();
            assert!(
                output.status.success(),
                "{flags:?} {expression}: {}",
                stderr(&output)
            );
            let slept: u64 = stdout(&output)
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("{flags:?}: not a duration: {}", stdout(&output)));
            assert!(
                (millis..millis + 5000).contains(&slept),
                "{flags:?} {expression}: slept {slept} ms of {millis}"
            );
            assert!(
                elapsed >= Duration::from_millis(millis),
                "{flags:?} {expression}: the command took {elapsed:?}"
            );
        }
    }
}

/// ADR-026 B.4 (the owner's decision D62), Windows alone: Windows ends the standard library's
/// timed waits on its 15.6 ms tick, so a 1 ms sleep lasted about 15.8 ms under either executor
/// (ADR-024's notes of slice N2.1); the scheduler's timer thread ends it on a high-resolution
/// waitable timer. 50 sleeps of 1 ms take at most 150 ms under each executor — each about 2 ms,
/// its deadline rounded up to a whole millisecond (`Scheduler::deadline_in`) —, where the tick
/// made them 790 ms; the doit times its sleeps by its own clock. A run that misses the bound,
/// on a machine busy with other work, is tried twice more.
#[cfg(windows)]
#[test]
fn a_one_millisecond_sleep_ends_within_three_milliseconds_on_windows() {
    let Some(image) = kernel("timer") else {
        return;
    };
    let image = image.to_str().unwrap();
    let probe = "| t | t := SystemClock monotonicMillis. 50 timesRepeat: [ SystemClock sleepMillis: 1 ]. SystemClock monotonicMillis - t";
    for flags in [&["--reference"][..], &["--parallel"][..]] {
        let mut tries = Vec::new();
        while tries.len() < 3 {
            let output =
                manytalk(&[&["run", "--image", image, "--eval", probe][..], flags].concat());
            assert!(output.status.success(), "{flags:?}: {}", stderr(&output));
            let slept: u64 = stdout(&output)
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("{flags:?}: not a duration: {}", stdout(&output)));
            assert!(slept >= 50, "{flags:?}: 50 sleeps of 1 ms in {slept} ms");
            tries.push(slept);
            if slept <= 150 {
                break;
            }
        }
        assert!(
            tries.last().is_some_and(|&slept| slept <= 150),
            "{flags:?}: 50 sleeps of 1 ms took {tries:?} ms, more than 150"
        );
    }
}

#[test]
fn a_read_only_plan_lends_a_collection_wider_than_the_lease_capacity() {
    // ADR-018 B.7 (WS-F3.6; the integrator's decision on WS-A6's first owner question): a
    // read-only footprint lent to every invocation of a collection is one grant the operation
    // holds, so a collection of 64 positions borrows under `--ledger-leases 8`, on both
    // executors; a lease per position — an allocation request, one lease per invocation — does
    // not fit and is refused before any callback runs (ResourceExhausted, §27.6.10 row 1).
    let Some(image) = kernel("wide") else {
        return;
    };
    let image = image.to_str().unwrap();
    let cases = [
        (
            "| region data cells | region := OwnedRegion create. \
             data := region allocateDuring: [ Array with: 1 ]. \
             cells := region registerRangeOf: data from: 1 length: 1. \
             ((1 to: 64) parallelCollect: [ :i | (data at: 1) + i ] under: (BorrowRequest readOnly: cells)) last",
            "65",
        ),
        (
            "[ (1 to: 64) parallelCollect: [ :i | i ] under: (AllocationRequest into: OwnedRegion create named: #growth). #admitted ] \
             on: ResourceExhausted do: [ :e | e return: #exhausted ]",
            "#exhausted",
        ),
    ];
    for flags in [&["--reference"][..], &["--parallel"][..]] {
        for (expression, printed) in cases {
            let output = manytalk(
                &[
                    &[
                        "run",
                        "--image",
                        image,
                        "--ledger-leases",
                        "8",
                        "--eval",
                        expression,
                    ][..],
                    flags,
                ]
                .concat(),
            );
            assert!(
                output.status.success(),
                "{flags:?} {expression}: {}",
                stderr(&output)
            );
            assert_eq!(
                stdout(&output),
                format!("{printed}\n"),
                "{flags:?} {expression}"
            );
        }
    }
}

/// A frame's stack slots keep nothing alive once the frame is materialised (ADR-032 F item 1;
/// slice WS-R1P.5, WS-P8.0c's finding): `step := [ x ]` moves the doit's temporaries into its
/// `Context`, then `x := nil` clears the `Context`'s slot, so the object is held by the
/// `WeakArray` alone, and the collection clears it. Before the fix the stack slot `x` had moved
/// out of still held it (`Process::trace` reads the whole value stack), and the doit printed
/// `false`. Under the reference executor and the parallel one.
#[test]
fn a_materialised_frames_stack_slots_keep_nothing_alive() {
    let Some(image) = kernel("stale-slots") else {
        return;
    };
    let image = image.to_str().unwrap();
    let doit = "| var x step weak | x := OrderedCollection new. weak := WeakArray with: x. \
                step := [ x ]. x := nil. RuntimeDiagnostics collectGarbage. \
                { (weak at: 1) isNil. step value isNil }";
    for flags in [&["--reference"][..], &["--workers", "2"][..]] {
        let output = manytalk(&[&["run", "--image", image, "--eval", doit][..], flags].concat());
        assert!(output.status.success(), "{flags:?}: {}", stderr(&output));
        assert_eq!(stdout(&output), "#(true true)\n", "{flags:?}");
    }
}

/// The count-up at the session's start (ADR-032 D.4 to D.6; slice WS-R1P.4), end to end: without
/// `--gc-threads` and `MANYTALK_GC_THREADS` the session counts its copy threads up before the image
/// loads, within its budget — `RuntimeDiagnostics copyThreads` reports its knee (at least 1, at
/// most the cores less one), V₀ from the sweep's 64 KiB to a tree past 4 MiB, its reason, its steps
/// from two threads up (D95: V₀ first, then the knee beyond the cache) and its time, which the test
/// bounds loosely (400 ms: the tests run side by side; the 100 ms budget is the count-up's own) —,
/// its placement `compact`; a debug binary whose budget ends before the knee's first step (the
/// tests side by side, a busy machine) keeps D.6's count, placed `spread`, with no step; a ceiling
/// too small for the copy beyond the cache counts no knee (D.6's count, `#memory`), V₀ fixed by the
/// test knob `MANYTALK_COUNT_UP_BREAK_EVEN` so that the count-up reaches the knee's part whatever
/// the machine's speed (slice WS-K88: a sweep left to a busy machine may find no break-even and end
/// at `#noBreakEven` first, as D.4's order has it);
/// `--gc-placement` moves the placement and `--gc-threads` replaces the count-up by the count,
/// placed `spread`; under the reference executor with a Level 0 form nothing is counted and every
/// copy is at one thread, the parallel executor counting up as the flag-off reference does.
#[test]
fn the_session_counts_its_copy_threads_up_at_its_start() {
    let Some(image) = kernel("count-up") else {
        return;
    };
    let image = image.to_str().unwrap();
    let doit = "| r | RuntimeDiagnostics collectGarbage. r := RuntimeDiagnostics copyThreads. \
                { r at: 1. r at: 2. r at: 3. r at: 4. r at: 5. (r at: 6) size. \
                (r at: 6) isEmpty or: [ ((r at: 6) first at: 1) = 2 ]. r at: 7 }";
    let run_with = |flags: &[&str], counted: bool, env: &[(&str, &str)]| -> Vec<String> {
        let mut command = common::manytalk_command();
        if counted {
            command.env_remove("MANYTALK_GC_THREADS");
        }
        command
            .env_remove("MANYTALK_GC_PLACEMENT")
            .env_remove(mt_heap::count_up::BREAK_EVEN_KNOB)
            .envs(env.iter().copied());
        let output = command
            .args(["run", "--image", image, "--eval", doit])
            .args(flags)
            .output()
            .expect("the manytalk binary runs");
        assert!(output.status.success(), "{flags:?}: {}", stderr(&output));
        let printed = stdout(&output);
        let inner = printed
            .trim()
            .trim_start_matches("#(")
            .trim_end_matches(')');
        inner.split_whitespace().map(str::to_string).collect()
    };
    let run = |flags: &[&str], counted: bool| run_with(flags, counted, &[]);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let topology = mt_platform::topology();
    // The session counts up to the cores less one: with two cores (four hardware threads, a small
    // rented machine) there is nothing to count, and D.6's count stays, the hardware threads less
    // one, placed `spread`, with no V₀ and no step (`Ended::OneCore`).
    let counts = topology.cores().min(cores) > 2;
    let uncounted = cores.saturating_sub(1).clamp(1, 16).to_string();
    for flags in [&["--reference"][..], &["--workers", "4"][..]] {
        let r = run(flags, true);
        if !counts {
            assert_eq!(r[..3], [uncounted.as_str(), "0", "#spread"], "{r:?}");
            assert_eq!(r[4..7], ["#oneCore", "0", "true"], "{r:?}");
            continue;
        }
        let knee: usize = r[0].parse().unwrap();
        let v0: usize = r[1].parse().unwrap();
        assert!(knee >= 1 && knee < cores.max(2), "{flags:?} {r:?}");
        let micros: u64 = r[3].parse().unwrap();
        assert!(micros < 400_000, "the count-up took {micros} µs");
        // V₀ is the words the sweep's copy copied, its graph grown by whole trees a little past the
        // size asked (`count_up`'s scratch): up to a tree past the last size, each well under the
        // first size (527 208 words at the last size on the owner's Windows machine, 2026-11-13).
        let sweep = mt_heap::count_up::SWEEP_FIRST_WORDS
            ..=mt_heap::count_up::SWEEP_LAST_WORDS + mt_heap::count_up::SWEEP_FIRST_WORDS;
        if r[4] == "#budget" && r[5] == "0" {
            // A debug binary beside the other tests, on a machine busy with other work, may spend
            // its 100 ms before the knee's first step, even inside the sweep (V₀ then 0): D.6's
            // count, placed `spread`, no step read (`CountUp::falls_back`, the review's m1).
            assert_eq!(r[2], "#spread", "{flags:?} {r:?}");
            assert!(v0 == 0 || sweep.contains(&v0), "{flags:?} {r:?}");
            println!("count-up {flags:?}: its budget spent before a step, D.6's count {knee}");
            continue;
        }
        assert!(sweep.contains(&v0), "{flags:?} {r:?}");
        assert_eq!(r[2], "#compact", "{flags:?}");
        assert!(
            ["#knee", "#cores", "#budget", "#noBreakEven"].contains(&r[4].as_str()),
            "{r:?}"
        );
        assert_eq!(r[6], "true", "the first step two threads: {r:?}");
        println!(
            "count-up {flags:?}: knee {knee}, V0 {v0} words, {micros} µs, {}",
            r[4]
        );
    }
    // The integrator's ruling of 2026-11-13 (the review's M1): a ceiling just above the image, 32 MiB
    // then and 4 MiB beside the kernel since it has outgrown that, holds the sweep's scratch but, on a machine whose copy beyond the cache needs more, not the knee's:
    // no knee is counted, D.6's count placed `spread`, the reason kept, no step read. Slice
    // WS-K88: V₀ fixed by the test knob, the sweep not run, since D.4's order checks the knee's
    // copy only after a sweep that found V₀ — at `opt-level` 1 beside the binary's other tests on
    // the administrator's Windows machine no size gave two threads their 10 % (1 run in 3), and
    // the count-up ended at `#noBreakEven` before the ceiling was looked at.
    let ceiling = common::mib_beside(image, 4);
    let plan = mt_heap::count_up::CountUpPlan {
        ceiling_bytes: ceiling << 20,
        ..mt_heap::count_up::CountUpPlan::for_machine(15, topology.cache_bytes)
    };
    if !plan.knee_fits() {
        let fixed = (4 * mt_heap::count_up::SWEEP_FIRST_WORDS).to_string();
        let bounded = run_with(
            &["--heap-limit", &format!("{ceiling}M")],
            true,
            &[(mt_heap::count_up::BREAK_EVEN_KNOB, &fixed)],
        );
        let (v0, reason) = if counts {
            (fixed.as_str(), "#memory")
        } else {
            ("0", "#oneCore")
        };
        assert_eq!(
            (
                bounded[1].as_str(),
                bounded[2].as_str(),
                bounded[4].as_str(),
                bounded[5].as_str()
            ),
            (v0, "#spread", reason, "0"),
            "{bounded:?}"
        );
        println!("count-up under --heap-limit {ceiling}M: {bounded:?}");
    }
    let spread = run(&["--gc-placement", "spread"], true);
    assert_eq!(spread[2], "#spread");
    assert_ne!(spread[3], "nil", "still counted: {spread:?}");
    let fixed = run(&["--gc-threads", "3"], true);
    assert_eq!(
        &fixed[..6],
        &["3", "0", "#spread", "nil", "nil", "0"],
        "no count-up under --gc-threads"
    );
    for form in ["--level0", "--level0=broad"] {
        let one = run(&[form, "--reference"], true);
        assert_eq!(
            &one[..6],
            &["1", "0", "#spread", "nil", "nil", "0"],
            "{form}"
        );
        assert_eq!(one[7], "1", "{form}: the collection copied at one thread");
    }
}

/// ADR-T01 F row H12 (TESSERA's decision T28): `--no-step-limit` lifts the step budget and
/// changes nothing else about `run` — an answer printed as before under either executor, the
/// Transcript first, an unhandled exception and a deadlock reported with exit status 1. That an
/// evaluation now runs past 200 million steps of its own is the parser's and `run`'s pass-through
/// (`cli::tests::parses_runs_long_running_options`, `Session::run_own_unbounded`): spending the
/// budget takes over a minute in a debug build, too long for this suite.
#[test]
fn without_the_step_limit_run_answers_as_before() {
    let Some(image) = kernel("no-step-limit") else {
        return;
    };
    let image_arg = image.to_str().unwrap();
    for executor in [&["--reference"][..], &["--parallel"][..]] {
        let unlimited = |expression: &str| {
            let output = manytalk(
                &[
                    &[
                        "run",
                        "--no-step-limit",
                        "--image",
                        image_arg,
                        "--eval",
                        expression,
                    ][..],
                    executor,
                ]
                .concat(),
            );
            assert!(
                !stderr(&output).contains("panicked"),
                "{expression}: {}",
                stderr(&output)
            );
            output
        };
        let answered = unlimited(
            "| var n | n := 0. 1 to: 100000 do: [ :i | n := n + i ]. \
             Transcript show: 'counted'; cr. n",
        );
        assert!(
            answered.status.success(),
            "{executor:?}: {}",
            stderr(&answered)
        );
        assert_eq!(stdout(&answered), "counted\n5000050000\n", "{executor:?}");
        let failed = unlimited("nil foo");
        assert_eq!(failed.status.code(), Some(1), "{executor:?}");
        assert!(
            stderr(&failed).contains("doesNotUnderstand")
                || stderr(&failed).contains("MessageNotUnderstood"),
            "{executor:?}: {}",
            stderr(&failed)
        );
        let parked = unlimited("Checkpoint await: #never");
        assert_eq!(parked.status.code(), Some(1), "{executor:?}");
        assert!(
            stderr(&parked).contains("deadlock: "),
            "{executor:?}: {}",
            stderr(&parked)
        );
    }
}

/// The administrator's decision D271: an evaluation of more than 200 million steps of its own ends
/// there under the reference executor, however it was asked for, and answers on several workers and
/// on one worker of the parallel executor.
#[test]
fn only_the_reference_executor_ends_an_evaluation_after_its_steps() {
    let Some(image) = kernel("many-steps") else {
        return;
    };
    let run = |options: &[&str]| {
        let mut args = vec!["run", "--image", image.to_str().unwrap()];
        args.extend(options);
        args.extend([
            "--eval",
            "| var n | n := 0. 1 to: 50000000 do: [ :i | n := n + i ]. n",
        ]);
        manytalk(&args)
    };
    for options in [&["--reference"][..], &["--seed", "2"]] {
        let output = run(options);
        assert_eq!(output.status.code(), Some(1), "{options:?}");
        assert_eq!(
            stderr(&output),
            "manytalk run: step budget exhausted; the expression does not finish\n",
            "{options:?}"
        );
    }
    for options in [&[][..], &["--workers", "1"], &["--no-step-limit"]] {
        let output = run(options);
        assert!(output.status.success(), "{options:?}: {}", stderr(&output));
        assert_eq!(stdout(&output), "1250000025000000\n", "{options:?}");
    }
}

/// Processes that never end spend none of the steps that the command takes for the result's text and
/// for the lines still on their way to standard output. Both are whole: on one worker that has to run
/// all of them, and on several, whose processes are left to the first one at the end.
#[test]
fn a_result_and_the_lines_before_it_are_whole_beside_processes_that_never_end() {
    use std::io::Read;
    let Some(image) = kernel("beside-endless") else {
        return;
    };
    let run = |workers: &str, expression: &str, reads_after: Duration| {
        let expression =
            format!("(1 to: 20) do: [ :k | [ [ true ] whileTrue: [ ] ] future ]. {expression}");
        let mut program = common::manytalk_command()
            .args(["run", "--workers", workers, "--image"])
            .arg(&image)
            .args(["--eval", &expression])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        std::thread::sleep(reads_after);
        let mut text = String::new();
        let mut out = program.stdout.take().unwrap();
        out.read_to_string(&mut text).unwrap();
        assert!(program.wait().unwrap().success(), "{workers} workers");
        text
    };
    for workers in ["1", "2", "5"] {
        let text = run(workers, "(1 to: 100000) asArray", Duration::ZERO);
        assert!(
            text.starts_with("#(1 2 3 ") && text.ends_with(" 99999 100000)\n"),
            "{workers} workers: {text:.40}"
        );
        // More than a pipe holds, for a reader that comes late: most of it waits in the service
        // when the evaluation ends.
        let written = "1 to: 100 do: [ :i | \
             Transcript show: (String new: 2000 withAll: $x), String cr ]. 7";
        let text = run(workers, written, Duration::from_millis(700));
        let lines = text.lines().filter(|line| line.len() == 2000).count();
        assert_eq!(lines, 100, "{workers} workers");
        assert!(text.ends_with("\n7\n"), "{workers} workers");
    }
}

/// What the command says of another end than an answer begins a line too: standard output and
/// standard error meet on a terminal.
#[test]
fn a_line_that_is_open_is_ended_before_the_report_of_any_end() {
    let Some(image) = kernel("open-line") else {
        return;
    };
    for (then, says) in [
        ("Checkpoint await: #never", "deadlock: "),
        ("[ true ] whileTrue: [ ]", "step budget exhausted"),
        ("1 / 0", "ZeroDivide"),
    ] {
        let expression = format!("Transcript show: 'abc'. {then}");
        let image = image.to_str().unwrap();
        let output = manytalk(&[
            "run",
            "--reference",
            "--image",
            image,
            "--eval",
            &expression,
        ]);
        assert_eq!(output.status.code(), Some(1), "{then}");
        assert!(
            stderr(&output).contains(says),
            "{then}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), "abc\n", "{then}");
    }
}

/// The result has the last line to itself, whatever other processes still write: they stop before it
/// is printed, and a line that one of them left open is ended.
#[test]
fn the_result_has_the_last_line_to_itself() {
    let Some(image) = kernel("last-line") else {
        return;
    };
    let writers = "(1 to: 4) do: [ :k | \
         [ [ true ] whileTrue: [ Transcript show: 'c117'; cr ] ] future ]. \
         SystemClock sleepMillis: 50. 7";
    for (options, expression) in [
        (&[][..], writers),
        (&["--workers", "1"], writers),
        (&["--reference"], writers),
        (&["--reference"], "Transcript show: 'c117'. 7"),
    ] {
        // Before, 5 of 6 runs with the default ended otherwise.
        for _ in 0..if options.is_empty() { 8 } else { 3 } {
            let mut args = vec!["run", "--image", image.to_str().unwrap()];
            args.extend(options);
            args.extend(["--eval", expression]);
            let output = manytalk(&args);
            assert!(output.status.success(), "{}", stderr(&output));
            let text = stdout(&output);
            let mut lines = text.lines().rev();
            assert_eq!(lines.next(), Some("7"), "{options:?}: {expression}");
            assert!(text.ends_with('\n'), "{options:?}");
            // Whole lines, but for one that was open.
            assert!(
                lines.all(|line| line.is_empty() || line.len() % 4 == 0),
                "{options:?}: {expression}"
            );
        }
    }
}

/// ADR-T01 F row H12 (T28): an evaluation that serves runs until the process is stopped, its
/// Transcript on standard output while it runs; `SIGTERM` and `SIGINT` stop it with their default
/// action (`run` installs no handler), under either executor. The second is a loop that never
/// waits, without an option, as somebody at a terminal stops it with Ctrl+C (D271).
#[cfg(unix)]
#[test]
fn a_serving_evaluation_runs_until_a_signal_stops_it() {
    use std::io::BufRead;
    use std::os::unix::process::ExitStatusExt;
    use std::process::Stdio;
    let Some(image) = kernel("serving") else {
        return;
    };
    let waits = "[ true ] whileTrue: [ SystemClock sleepMillis: 20 ]";
    let reference = &["--reference", "--no-step-limit"][..];
    for (signal, number, options, goes_on) in [
        ("-TERM", 15, reference, waits),
        ("-INT", 2, &[][..], "[ true ] whileTrue: [ ]"),
    ] {
        let mut node = common::manytalk_command()
            .args([
                "run",
                "--image",
                image.to_str().unwrap(),
                "--eval",
                &format!("Transcript show: 'node up'; cr. {goes_on}"),
            ])
            .args(options)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        let (lines, received) = std::sync::mpsc::channel();
        let out = node.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        let first = received.recv_timeout(Duration::from_secs(60));
        if first.as_deref() != Ok("node up") {
            let _ = node.kill();
            let output = node.wait_with_output().unwrap();
            panic!("{signal}: {first:?}\n{}", stderr(&output));
        }
        // Still serving a while later.
        std::thread::sleep(Duration::from_millis(300));
        assert!(node.try_wait().unwrap().is_none(), "{signal}: it ended");
        let killed = std::process::Command::new("/bin/kill")
            .arg(signal)
            .arg(node.id().to_string())
            .status()
            .unwrap();
        assert!(killed.success());
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = node.try_wait().unwrap() {
                break status;
            }
            if Instant::now() > deadline {
                let _ = node.kill();
                panic!("{signal} did not stop the process");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(status.signal(), Some(number), "{signal}: {status:?}");
    }
}

/// TESSERA's decision T32: `netConnect` reaches the ports of the image's own open listeners and
/// the ports `run --connect` grants, nothing else. Another program's listener — here the test's —
/// is refused before any attempt with a `NetError` that names the rule, and it never sees a
/// connection; granted, it is reached. A granted port nothing listens on answers `nil`, as before
/// the grant. An own listener needs no grant, and once closed its port is refused again. Under
/// both executors, whose workers' hosts share the grant.
#[test]
fn a_connect_reaches_own_listeners_and_granted_ports_alone() {
    use std::io::Read;
    let Some(image) = kernel("connect") else {
        return;
    };
    let image_arg = image.to_str().unwrap();
    let other = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    other.set_nonblocking(true).unwrap();
    let other_port = other.local_addr().unwrap().port().to_string();
    // Nobody listens on port 1, and no system gives it to a program that asks for any free port. One
    // that this test had opened and closed again could belong to another test a moment later.
    let closed_port = "1".to_string();
    for executor in [&["--reference"][..], &["--parallel"][..]] {
        let run = |grants: &[&str], expression: &str| {
            let output = manytalk(
                &[
                    &["run", "--image", image_arg][..],
                    grants,
                    executor,
                    &["--eval", expression][..],
                ]
                .concat(),
            );
            assert!(
                output.status.success(),
                "{executor:?} {grants:?} {expression}: {}",
                stderr(&output)
            );
            stdout(&output)
        };
        // Not granted: refused before any attempt, the error naming the rule.
        let refused = run(
            &[],
            &format!(
                "[ (NetSocket connectToPort: {other_port} timeoutMillis: 2000) printString ] \
                 on: NetError do: [ :e | e return: e messageText ]"
            ),
        );
        assert!(
            refused.contains("not granted")
                && refused.contains(&format!("manytalk run --connect {other_port}")),
            "{executor:?}: {refused}"
        );
        assert!(
            other.accept().is_err(),
            "{executor:?}: the refused connect reached the listener"
        );
        // Granted: reached, and the bytes written arrive.
        let granted = run(
            &["--connect", &closed_port, "--connect", &other_port],
            &format!(
                "| s | s := NetSocket connectToPort: {other_port} timeoutMillis: 5000. \
                 s write: 'hi' utf8Encoded. s close. s isNil"
            ),
        );
        assert_eq!(granted, "false\n", "{executor:?}");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut accepted = loop {
            match other.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("{executor:?}: the granted connect never arrived: {error}"),
            }
        };
        accepted.set_nonblocking(false).unwrap();
        accepted
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        accepted.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"hi", "{executor:?}");
        // Granted, nothing listening: `nil`, a peer that is down.
        let nothing = run(
            &["--connect", &closed_port],
            &format!("(NetSocket connectToPort: {closed_port} timeoutMillis: 2000) isNil"),
        );
        assert_eq!(nothing, "true\n", "{executor:?}");
        // An own listener without a grant; closed since, refused.
        let own = run(
            &[],
            "| l p s closed | l := NetListener on: 0. p := l port. \
             s := NetSocket connectToPort: p timeoutMillis: 5000. s close. l close. \
             closed := [ NetSocket connectToPort: p timeoutMillis: 2000. 'reached' ] \
             on: NetError do: [ :e | e return: 'refused' ]. \
             s isNil printString , ' ' , closed",
        );
        assert_eq!(own, "'false refused'\n", "{executor:?}");
    }
}

/// TESSERA's decision T70, cases M1-01 and M1-02 at the command: a refused form of an address
/// given to `run --listen` or `--connect` ends it with exit status 2 and one sentence, before the
/// image loads — there is none here — and every other command refuses both options.
#[test]
fn an_address_that_names_no_one_machine_ends_run_before_the_image_loads() {
    let refused = [
        "node-2.example:7401",
        "localhost:7401",
        "0.0.0.0:7401",
        "[::]:7401",
        "224.0.0.1:7401",
        "[ff02::1]:7401",
        "255.255.255.255:7401",
        "192.0.2.7:0",
        "192.0.2.7:65536",
        "192.0.2.7:",
        ":7401",
        "",
        "[fe80::1%en0]:7401",
        "[::ffff:192.0.2.7]:7401",
        "2001:db8::7:7401",
        "192.0.2.7",
    ];
    for option in ["--listen", "--connect"] {
        for address in refused {
            let output = manytalk(&[
                "run",
                "--image",
                "no-such.mtimage",
                option,
                address,
                "--eval",
                "3",
            ]);
            let said = stderr(&output);
            assert_eq!(output.status.code(), Some(2), "{option} {address}: {said}");
            let first = said.lines().next().unwrap_or_default();
            // `--connect` without an address takes a loopback port alone.
            assert!(
                first.contains(option)
                    || option == "--connect"
                        && !address.contains(':')
                        && first.contains("is not a port number"),
                "{option} {address}: {said}"
            );
            assert!(!said.contains("no-such.mtimage"), "{said}");
        }
        for command in [
            &["serve", "--image", "no-such.mtimage"][..],
            &["mcp", "--image", "no-such.mtimage"][..],
            &["test", "--image", "no-such.mtimage"][..],
            &["build", "corpus", "-o", "no-such.mtimage"][..],
            &["verify", "corpus", "no-such.mtimage"][..],
        ] {
            let output = manytalk(&[command, &[option, "192.0.2.7:7401"][..]].concat());
            let said = stderr(&output);
            assert_eq!(
                output.status.code(),
                Some(2),
                "{command:?} {option}: {said}"
            );
            assert!(said.contains(option), "{command:?} {option}: {said}");
        }
    }
}

/// TESSERA's decision T70, case M1-03: a grant is for one address and one port, whatever the
/// spelling; anything else is refused before a packet leaves, so the listener here, on the IPv6
/// loopback address, never sees it. A connection that is begun (`netConnectBegin`) keeps the same
/// rule, is there at once, and says when it is made and when nobody took it.
#[test]
fn a_grant_is_for_one_address_in_any_spelling() {
    let Some(image) = kernel("address") else {
        return;
    };
    let Ok(other) = std::net::TcpListener::bind(("::1", 0)) else {
        println!("skipped: no IPv6 loopback address");
        return;
    };
    other.set_nonblocking(true).unwrap();
    let port = other.local_addr().unwrap().port();
    // Port 1, as in the test above: no other test is given it.
    let closed = 1;
    let grant = format!("[::1]:{port}");
    for executor in [&["--reference"][..], &["--parallel"][..]] {
        let run = |grants: &[&str], expression: &str| {
            let output = manytalk(
                &[
                    &["run", "--image", image.to_str().unwrap()][..],
                    grants,
                    executor,
                    &["--eval", expression][..],
                ]
                .concat(),
            );
            assert!(
                output.status.success(),
                "{executor:?} {grants:?} {expression}: {}",
                stderr(&output)
            );
            stdout(&output)
        };
        // Another address, another port, and an IPv4 address in an IPv6 one's clothes.
        for (address, port) in [
            ("127.0.0.1", port),
            ("::1", closed),
            ("192.0.2.7", port),
            ("::ffff:127.0.0.1", port),
        ] {
            for selector in ["connectToAddress", "beginConnectToAddress"] {
                let said = run(
                    &["--connect", &grant],
                    &format!(
                        "[ (NetSocket {selector}: '{address}' port: {port} timeoutMillis: 2000) \
                         printString ] on: NetError do: [ :e | e return: 'refused' ]"
                    ),
                );
                assert_eq!(said, "'refused'\n", "{executor:?} {selector} {address}");
            }
        }
        assert!(other.accept().is_err(), "a refused connect sent a packet");
        for (selector, spelling) in [
            ("connectToAddress", "::1"),
            ("connectToAddress", "0:0:0:0:0:0:0:1"),
            ("beginConnectToAddress", "0000::0001"),
        ] {
            let said = run(
                &["--connect", &grant],
                &format!(
                    "| s | s := NetSocket {selector}: '{spelling}' port: {port} timeoutMillis: \
                     5000. NetSocket readyAmong: {{ s }} timeoutMillis: 200. s write: 'hi' \
                     utf8Encoded. s close. s isNil"
                ),
            );
            assert_eq!(said, "false\n", "{executor:?} {selector} {spelling}");
            let deadline = Instant::now() + Duration::from_secs(5);
            while let Err(error) = other.accept() {
                assert!(Instant::now() < deadline, "{selector} {spelling}: {error}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        // Granted, and nobody listens: the socket is there, is reported, and says why.
        let said = run(
            &["--connect", &closed.to_string()],
            &format!(
                "| s ready | s := NetSocket beginConnectToPort: {closed} timeoutMillis: 5000. \
                 s secureAs: #initiator. ready := NetSocket readyAmong: {{ s }} timeoutMillis: \
                 5000. ready size printString , ' ' , s wasNotMade printString , ' ' , \
                 ([ s isSecured printString ] on: NetError do: [ :e | e return: 'over' ])"
            ),
        );
        assert_eq!(said, "'1 true over'\n", "{executor:?}");
    }
}

/// A connection to `place` once somebody listens there, within a minute.
fn arrive(place: SocketAddr) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match TcpStream::connect(place) {
            // A socket that the system gives the very port it calls is connected to itself.
            Ok(made) if made.local_addr().unwrap() != place => return made,
            other => assert!(Instant::now() < deadline, "{place}: {other:?}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `run` on `image`, granted `place` by `option`.
fn started(image: &Path, executor: &[&str], option: &str, place: SocketAddr, eval: &str) -> Child {
    common::manytalk_command()
        .args(["run", "--image", image.to_str().unwrap()])
        .args([option, &place.to_string()])
        .args(executor)
        .args(["--eval", eval])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs")
}

/// What the image says of `act` on a connection `s` that it makes to `address`, or accepts there
/// when `accepting`, without securing it; and what its peer, which sends five bytes, receives.
fn plain_use(
    image: &Path,
    executor: &[&str],
    (address, accepting): (IpAddr, bool),
    act: &str,
) -> (String, Vec<u8>) {
    let listener = TcpListener::bind((address, 0)).expect("an address of this machine");
    let place = listener.local_addr().unwrap();
    let port = place.port();
    let (option, socket) = if accepting {
        let its = format!("(NetListener onAddress: '{address}' port: {port}) acceptTimeout: 60000");
        ("--listen", its)
    } else {
        let its =
            format!("NetSocket connectToAddress: '{address}' port: {port} timeoutMillis: 5000");
        ("--connect", its)
    };
    let eval = format!(
        "| s | s := {socket}. [ {act}. s close. 'passed' ] on: NetError do: [ :e | e return: 'failed' ]"
    );
    let (child, mut peer) = if accepting {
        drop(listener);
        let child = started(image, executor, option, place, &eval);
        (child, arrive(place))
    } else {
        let child = started(image, executor, option, place, &eval);
        (child, listener.accept().expect("the image connects").0)
    };
    // The image may be done with the connection before either of these.
    let _ = peer.write_all(b"plain");
    let mut received = Vec::new();
    let mut buffer = [0; 64];
    while let Ok(count @ 1..) = peer.read(&mut buffer) {
        received.extend_from_slice(&buffer[..count]);
    }
    let output = child.wait_with_output().expect("the image's end");
    assert!(output.status.success(), "{act}: {}", stderr(&output));
    (stdout(&output), received)
}

/// TESSERA's decision T70, cases M1-04 and M1-05: a plain write, a plain read, and both, on a
/// connection that was not secured, whether the image made it or accepted it. On loopback the bytes
/// pass, which shows that the case sees them. On an address of a network
/// ([`common::network_address`]) each fails, the peer receives nothing, and the connection is
/// closed: the peer reads its end.
#[test]
fn a_plain_byte_passes_on_loopback_and_nowhere_else() {
    let Some(image) = kernel("plain") else {
        return;
    };
    let write = "s write: 'plain' utf8Encoded";
    let read = "s next: 5 timeout: 5000";
    let tried = format!("[ {write} ] on: NetError do: [ :e | e return: nil ]. {read}");
    let network = common::network_address("a plain byte beyond loopback (M1-04, M1-05)");
    for address in [Some(IpAddr::from([127, 0, 0, 1])), network]
        .into_iter()
        .flatten()
    {
        let passes = address.is_loopback();
        for (executor, accepting) in [
            (&["--reference"][..], false),
            (&["--reference"][..], true),
            (&["--parallel"][..], false),
            (&["--parallel"][..], true),
        ] {
            for (act, sent) in [(write, true), (read, false), (&tried, true)] {
                let (said, received) = plain_use(&image, executor, (address, accepting), act);
                let what = format!("{address} {executor:?} {accepting} {act}");
                let expected = if passes { "'passed'\n" } else { "'failed'\n" };
                assert_eq!(said, expected, "{what}");
                let bytes: &[u8] = if passes && sent { b"plain" } else { b"" };
                assert_eq!(received, bytes, "{what}");
            }
        }
    }
}

/// TESSERA's decision T70, case M1-06: a listener listens on the one address it was given. Nobody
/// takes a connection to its port on the machine's other addresses: shown between the two loopback
/// addresses, and between an address of a network ([`common::network_address`]) and loopback.
#[test]
fn a_listener_listens_on_its_one_address() {
    let Some(image) = kernel("one-address") else {
        return;
    };
    let one = IpAddr::from(Ipv6Addr::LOCALHOST);
    let here = TcpListener::bind((one, 0)).is_ok().then_some(one);
    if here.is_none() {
        println!("skipped: no IPv6 loopback address");
    }
    let network = common::network_address("a listener on a network address (M1-06)");
    for address in [here, network].into_iter().flatten() {
        let other = IpAddr::from([127, 0, 0, 1]);
        if address == other {
            continue;
        }
        for attempt in 1.. {
            let port = TcpListener::bind((address, 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let place = SocketAddr::new(address, port);
            let eval = format!(
                "| l first | l := NetListener onAddress: '{address}' port: {port}. \
                 first := l acceptTimeout: 30000. \
                 first isNil ifTrue: [ #nobody ] ifFalse: [ first close. \
                 (l acceptTimeout: 30000) isNil ifTrue: [ #nobody ] ifFalse: [ #both ] ]"
            );
            let child = started(&image, &[], "--listen", place, &eval);
            drop(arrive(place));
            let refused = TcpStream::connect((other, port));
            drop(arrive(place));
            let output = child.wait_with_output().expect("the image's end");
            // Somebody else may take the port before the image listens on it, another test of this
            // binary for one (a full check of 2026-12-31): then it was theirs that was reached. They may
            // have left again when the image comes, which then waits for nobody (2027-01-02).
            let theirs =
                stderr(&output).contains("cannot listen on") || stdout(&output) == "#nobody\n";
            if attempt < 5 && theirs {
                println!(
                    "port {port} was taken before the image listened on it: again with another"
                );
                continue;
            }
            assert_eq!(stdout(&output), "#both\n", "{address}: {}", stderr(&output));
            let refused = refused.expect_err("nobody listens there");
            assert_eq!(refused.kind(), ErrorKind::ConnectionRefused, "{address}");
            break;
        }
    }
}

/// ADR-T01 F row H5: `run --data-dir <dir>` grants the image one directory, made when it is
/// missing, whose files outlive the process: what one process appends, replaces and truncates
/// there, the next one reads back, under both executors, and the bytes are on disk as the image
/// wrote them. Without the option no data directory is granted, and every operation signals
/// `SystemDataError` naming the grant. Given twice or empty, a usage error (exit 2); a path that
/// cannot be a directory, the command's error (exit 1) before the image loads. On Unix a symbolic
/// link put in the directory is never followed.
#[test]
fn a_data_directory_is_granted_by_data_dir_and_outlives_the_process() {
    let Some(image) = kernel("data-dir") else {
        return;
    };
    let image_arg = image.to_str().unwrap();
    let base = image.parent().unwrap().join("nodes");
    let run = |grant: &[&str], executor: &[&str], expression: &str| {
        let output = manytalk(
            &[
                &["run", "--image", image_arg][..],
                grant,
                executor,
                &["--eval", expression][..],
            ]
            .concat(),
        );
        assert!(
            output.status.success(),
            "{grant:?} {executor:?} {expression}: {}",
            stderr(&output)
        );
        stdout(&output)
    };
    // No grant: nothing is reached, and the error names the option that grants one.
    let refused = run(
        &[],
        &[],
        "SystemData isGranted printString, ' ', ([ SystemData sizeOf: 'log/1' ] \
         on: SystemDataError do: [ :e | e return: e messageText ])",
    );
    assert!(
        refused.starts_with("'false cannot size ") && refused.contains("manytalk run --data-dir"),
        "{refused}"
    );
    for (index, executor) in [&["--reference"][..], &["--parallel"][..]]
        .into_iter()
        .enumerate()
    {
        let dir = base.join(format!("node-{index}")).join("data");
        let dir_arg = dir.to_str().unwrap();
        let grant = ["--data-dir", dir_arg];
        let wrote = run(
            &grant,
            executor,
            "(SystemData append: 'log/0001' bytes: 'record-1torn' sync: true) printString, ' ', \
             (SystemData truncate: 'log/0001' to: 8) printString, ' ', \
             (SystemData replace: 'term' bytes: 'term 3 vote 2') printString, ' ', \
             (SystemData append: 'log/0002' bytes: #[1 2 3] sync: false) printString",
        );
        assert_eq!(wrote, "'12 8 13 3'\n", "{executor:?}");
        assert!(dir.is_dir(), "made when it was missing");
        assert_eq!(std::fs::read(dir.join("log/0001")).unwrap(), b"record-1");
        assert_eq!(std::fs::read(dir.join("term")).unwrap(), b"term 3 vote 2");
        // The next process reads back what the last one left.
        let read = run(
            &grant,
            executor,
            "(SystemData list: '') printString, ' ', (SystemData list: 'log') printString, ' ', \
             (SystemData read: 'log/0001' from: 0 count: 100) asString, ' ', \
             (SystemData read: 'term' from: 5 count: 1) asString, ' ', \
             (SystemData delete: 'log/0002') printString, ' ', \
             (SystemData sizeOf: 'log/0002') printString",
        );
        assert_eq!(
            read,
            "'#(''log'' -> true ''term'' -> false) #(''0001'' -> false ''0002'' -> false) \
             record-1 3 true nil'\n",
            "{executor:?}"
        );
        assert!(!dir.join("log/0002").exists());
    }
    // Usage errors, and a path that is no directory.
    let twice = manytalk(&[
        "run",
        "--image",
        image_arg,
        "--data-dir",
        "a",
        "--data-dir",
        "b",
        "--eval",
        "3",
    ]);
    assert_eq!(twice.status.code(), Some(2), "{}", stderr(&twice));
    assert!(stderr(&twice).contains("--data-dir is given twice"));
    let empty = manytalk(&["run", "--image", image_arg, "--data-dir", "", "--eval", "3"]);
    assert_eq!(empty.status.code(), Some(2), "{}", stderr(&empty));
    let file = base.join("a-file");
    std::fs::write(&file, b"").unwrap();
    let not_a_directory = manytalk(&[
        "run",
        "--image",
        image_arg,
        "--data-dir",
        file.join("below").to_str().unwrap(),
        "--eval",
        "3",
    ]);
    assert_eq!(not_a_directory.status.code(), Some(1));
    assert!(
        stderr(&not_a_directory).starts_with("manytalk run: --data-dir "),
        "{}",
        stderr(&not_a_directory)
    );
    // A symbolic link put in the directory, to a directory outside it: never followed.
    #[cfg(unix)]
    {
        let dir = base.join("node-0").join("data");
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret"), b"outside").unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("out")).unwrap();
        let linked = run(
            &["--data-dir", dir.to_str().unwrap()],
            &[],
            "([ SystemData read: 'out/secret' from: 0 count: 7 ] \
             on: SystemDataError do: [ :e | e return: 'refused' ]), ' ', \
             ([ SystemData append: 'out/secret' bytes: 'x' sync: false ] \
             on: SystemDataError do: [ :e | e return: 'refused' ]), ' ', \
             (SystemData list: '') printString",
        );
        assert_eq!(
            linked,
            "'refused refused #(''log'' -> true ''term'' -> false)'\n"
        );
        assert_eq!(std::fs::read(outside.join("secret")).unwrap(), b"outside");
    }
}

/// ADR-T01 F row H8 (TESSERA §6.5.3 "Keys are not home state"): `run --keys-dir <dir>` and
/// `--secrets-dir <dir>` each grant the image a directory of what it names and never reads. A key
/// and a secret outlive the process, under both executors; without an option its operations signal
/// `SystemTrustError` naming the grant, and a signature is checked without either. The directories
/// are apart from the data directory and from each other, and their user's alone; anything else is
/// the command's error (exit 1) before the image loads, given twice a usage error (exit 2).
#[test]
fn key_directories_are_granted_by_name_and_outlive_the_process() {
    let Some(image) = kernel("keys-dir") else {
        return;
    };
    let image_arg = image.to_str().unwrap();
    let base = image.parent().unwrap().join("nodes");
    std::fs::create_dir_all(&base).unwrap();
    let run = |options: &[&str], expression: &str| {
        manytalk(
            &[
                &["run", "--image", image_arg][..],
                options,
                &["--eval", expression][..],
            ]
            .concat(),
        )
    };
    let answer = |options: &[&str], expression: &str| {
        let output = run(options, expression);
        assert!(
            output.status.success(),
            "{options:?} {expression}: {}",
            stderr(&output)
        );
        stdout(&output)
    };
    let refused = answer(
        &["--data-dir", base.join("data").to_str().unwrap()],
        "SystemTrust hasKeys printString, ' ', SystemTrust hasSecrets printString, ' ', \
         ([ SystemTrust publicKeyOf: 'node' ] \
         on: SystemTrustError do: [ :e | e return: e messageText ]), ' ', \
         ([ SystemTrust generateSecret: 'master' ] \
         on: SystemTrustError do: [ :e | e return: e messageText ]), ' ', \
         (SystemTrust verify: #[] of: #[] context: #[] key: #[] scheme: #root) printString",
    );
    assert!(
        refused.starts_with("'false false cannot read the public key of")
            && refused.contains("manytalk run --keys-dir")
            && refused.contains("manytalk run --secrets-dir")
            && refused.ends_with(" false'\n"),
        "{refused}"
    );
    for (index, executor) in [&["--reference"][..], &["--parallel"][..]]
        .into_iter()
        .enumerate()
    {
        let (keys, secrets) = (
            base.join(format!("keys-{index}")),
            base.join(format!("secrets-{index}")),
        );
        let options = [
            &[
                "--keys-dir",
                keys.to_str().unwrap(),
                "--secrets-dir",
                secrets.to_str().unwrap(),
            ][..],
            executor,
        ]
        .concat();
        let made = answer(
            &options,
            "SystemTrust generateSecret: 'master'. \
             (Sha384 hexDigest: (SystemTrust generateKey: 'node' scheme: #composite)), ' ', \
             (Sha384 hexDigest: (SystemTrust macOf: #[1 2 3] with: 'master'))",
        );
        let found = answer(
            &options,
            "(Sha384 hexDigest: (SystemTrust publicKeyOf: 'node')), ' ', \
             (Sha384 hexDigest: (SystemTrust macOf: #[1 2 3] with: 'master'))",
        );
        assert_eq!(made, found, "{executor:?}: what the next process finds");
        let used = answer(
            &options,
            "| s | s := SystemTrust sign: #[1 2 3] context: #[4] with: 'node'. \
             (SystemTrust verify: s of: #[1 2 3] context: #[4] \
             key: (SystemTrust publicKeyOf: 'node') scheme: #composite) printString, ' ', \
             SystemTrust keyNames printString, ' ', SystemTrust secretNames printString",
        );
        assert_eq!(used, "'true #(''node'') #(''master'')'\n", "{executor:?}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &std::path::Path| {
                std::fs::metadata(path).unwrap().permissions().mode() & 0o777
            };
            assert_eq!((mode(&keys), mode(&secrets)), (0o700, 0o700));
            assert_eq!(mode(&keys.join("node")), 0o600);
            assert_eq!(mode(&secrets.join("master")), 0o600);
        }
    }
    // Refused before the image loads: one directory for both, one in the data directory, and on
    // Unix one that others may enter.
    let (keys, data) = (base.join("keys-0"), base.join("data"));
    let (keys, inside) = (keys.to_str().unwrap(), data.join("keys"));
    let mut cases = vec![
        (
            vec!["--keys-dir", keys, "--secrets-dir", keys],
            "given twice",
        ),
        (
            vec![
                "--data-dir",
                data.to_str().unwrap(),
                "--keys-dir",
                inside.to_str().unwrap(),
            ],
            "must not hold the data directory or lie in it",
        ),
    ];
    let open = base.join("open");
    if cfg!(unix) {
        std::fs::create_dir(&open).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        cases.push((
            vec!["--secrets-dir", open.to_str().unwrap()],
            "others than its user",
        ));
    }
    for (options, why) in cases {
        let output = run(&options, "3");
        assert_eq!(output.status.code(), Some(1), "{options:?}");
        let text = stderr(&output);
        assert!(
            text.starts_with("manytalk run: --")
                && text.contains(why)
                && stdout(&output).is_empty(),
            "{options:?}: {text}"
        );
    }
    for option in ["--keys-dir", "--secrets-dir"] {
        let twice = run(&[option, "a", option, "b"], "3");
        assert_eq!(twice.status.code(), Some(2), "{}", stderr(&twice));
        assert!(stderr(&twice).contains(&format!("{option} is given twice")));
    }
}

/// TESSERA's decision T48 (ADR-T01 F row H5): a data directory is one process's. While
/// a `run` holds it, a second `run --data-dir` over it is refused before the image loads (exit 1,
/// "in use by another process"), by whatever path it is named; once the holder is killed — no
/// cleanup, the operating system drops the lock — the next `run` takes it. The lock file is no
/// name of the image's: `SystemData list: ''` leaves it out. On every platform: `flock` on Linux
/// and macOS, `LockFileEx` on Windows.
#[test]
fn a_data_directory_is_held_by_one_process_at_a_time() {
    use std::io::BufRead;
    use std::process::Stdio;
    let Some(image) = kernel("data-lock") else {
        return;
    };
    let image_arg = image.to_str().unwrap();
    let dir = image.parent().unwrap().join("node").join("data");
    let dir_arg = dir.to_str().unwrap();
    let mut holder = common::manytalk_command()
        .args([
            "run",
            "--no-step-limit",
            "--image",
            image_arg,
            "--data-dir",
            dir_arg,
            "--eval",
            "Transcript show: 'holding'; cr. [ true ] whileTrue: [ SystemClock sleepMillis: 20 ]",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let (lines, received) = std::sync::mpsc::channel();
    let out = holder.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let first = received.recv_timeout(Duration::from_secs(60));
    if first.as_deref() != Ok("holding") {
        let _ = holder.kill();
        let output = holder.wait_with_output().unwrap();
        panic!("the holder: {first:?}\n{}", stderr(&output));
    }
    let other_path = dir.join("..").join("data");
    for named in [dir_arg, other_path.to_str().unwrap()] {
        let refused = manytalk(&[
            "run",
            "--image",
            image_arg,
            "--data-dir",
            named,
            "--eval",
            "3",
        ]);
        assert_eq!(
            refused.status.code(),
            Some(1),
            "{named}: {}",
            stderr(&refused)
        );
        assert!(
            stderr(&refused).starts_with("manytalk run: --data-dir ")
                && stderr(&refused).contains("in use by another process"),
            "{named}: {}",
            stderr(&refused)
        );
    }
    assert!(holder.try_wait().unwrap().is_none(), "the holder runs on");
    holder.kill().expect("the holder is killed");
    holder.wait().expect("the holder ends");
    let taken = manytalk(&[
        "run",
        "--image",
        image_arg,
        "--data-dir",
        dir_arg,
        "--eval",
        "(SystemData list: '') printString",
    ]);
    assert!(taken.status.success(), "{}", stderr(&taken));
    assert_eq!(stdout(&taken), "'#()'\n", "the lock file is left out");
    assert!(
        dir.join(".manytalk+lock").is_file(),
        "the empty lock file stays"
    );
}

#[test]
fn the_class_list_primitive_answers_a_class_bound_at_run_time() {
    // Slice WS-K76 (the size audit's F17) and its review: the runtime's list of the linked
    // classes, read through the primitive's own selector (`SystemDictionaryTest >>
    // runtimeClassList`, nil where the primitive fails, so the walk `allClasses` falls back to
    // cannot pass for it), leaves out a class declared but not bound — it links nothing — and
    // holds it once `primBind` publishes it, which moves the code-modification epoch alone; and
    // `linkedClassNamed`'s primitive finds it. `allClasses` answers the same list.
    let Some(image) = kernel("class-list") else {
        return;
    };
    expect(
        &image,
        "| probe before class declared bound named | probe := SystemDictionaryTest new. \
         before := probe runtimeClassList. \
         class := Behavior primDefine: { #name -> #WsK76BoundAtRunTime. \
         #superclass -> #IdentityObject. #category -> #'Kernel-Tests'. \
         #package -> #'Kernel-Tests' }. \
         class privateSealDefined. declared := probe runtimeClassList. class primBind. \
         bound := probe runtimeClassList. named := probe runtimeClassNamed: #WsK76BoundAtRunTime. \
         { before isNil. before includes: class. declared includes: class. bound includes: class. \
         bound size - before size. named == class. Smalltalk allClasses = bound }",
        "#(false false false true 1 true true)",
    );
}

#[test]
fn the_idle_trigger_collects_once_a_quiet_gap() {
    // ADR-032 E.10 (slice WS-K92, round GC0's M1): a program that allocates, then sleeps — no
    // runnable process, no request — gets one idle collection in the sleep once T has passed, and
    // none in a second sleep with nothing carved since (once a gap, worthwhile again only after
    // allocation); under both executors. Off — `run`'s default, `--gc-idle off` — none.
    // `MANYTALK_GC_IDLE` stands in for the option, an unusable value reported and ignored; an
    // unusable option is a usage error.
    let Some(image) = kernel("gc-idle") else {
        return;
    };
    let image = image.to_str().unwrap();
    // `RuntimeDiagnostics idleTrigger` (the review's S2): on, its collections, and the second
    // gap declined as not worthwhile.
    let doit = "| a b c t | 1 to: 3000 do: [ :i | Array new: 100 ]. \
                a := RuntimeDiagnostics collections first. SystemClock sleepMillis: 600. \
                b := RuntimeDiagnostics collections first. SystemClock sleepMillis: 600. \
                c := RuntimeDiagnostics collections first. t := RuntimeDiagnostics idleTrigger. \
                { b - a. c - b. t first. t at: 2. (t at: 6) >= 1. (t at: 11) > 0 }";
    let run = |before: &[&str], env: Option<&str>| {
        let mut command = common::manytalk_command();
        command
            .args(before)
            .args(["run", "--image", image, "--eval", doit]);
        command.env_remove("MANYTALK_GC_IDLE");
        if let Some(value) = env {
            command.env("MANYTALK_GC_IDLE", value);
        }
        let output = command.output().expect("the manytalk binary runs");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{before:?}: {}",
            stderr(&output)
        );
        (stdout(&output).trim().to_string(), stderr(&output))
    };
    let on = ["--gc-idle", "100:grown10:50:0", "--reference"];
    let collected = "#(1 0 true 1 true true)";
    let none = "#(0 0 false 0 false false)";
    assert_eq!(run(&on, None).0, collected, "the reference executor");
    let parallel = [&on[..], &["--workers", "2"]].concat();
    assert_eq!(run(&parallel, None).0, collected, "the parallel executor");
    assert_eq!(run(&[], None).0, none, "run's default is off");
    assert_eq!(run(&["--gc-idle", "off"], None).0, none);
    assert_eq!(
        run(&[], Some("100:grown10:50:0")).0,
        collected,
        "the knob stands in for the option"
    );
    assert_eq!(
        run(&["--gc-idle", "off"], Some("100:grown10:50:0")).0,
        none,
        "the option first"
    );
    let (ignored, said) = run(&[], Some("soon"));
    assert_eq!(ignored, none);
    assert!(said.contains("MANYTALK_GC_IDLE ignored"), "{said}");
    let refused = manytalk(&["--gc-idle", "soon", "run", "--image", image, "--eval", "1"]);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("not an idle trigger's setting"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn the_idle_triggers_backstop_compacts_once_a_long_quiet_gap() {
    // ADR-032 E.10 (slice WS-K92): after the backstop's quiet in a gap whose ordinary decision found
    // nothing worth collecting, an idle semispace of 64 MiB or more is given back by one requested
    // compaction (ADR-034 B.4) — once a gap — and never under `--gc-compact never`, whose
    // collections copy and give nothing back.
    let Some(image) = kernel("gc-idle-backstop") else {
        return;
    };
    let image = image.to_str().unwrap();
    // About 76 MiB live, copied once, so that the idle semispace holds its pages.
    let doit = "| big a b c | big := Array new: 10000000. RuntimeDiagnostics collectGarbage. \
                a := RuntimeDiagnostics compactions first. SystemClock sleepMillis: 1500. \
                b := RuntimeDiagnostics compactions first. SystemClock sleepMillis: 1500. \
                c := RuntimeDiagnostics compactions first. { b - a. c - b. big size }";
    let run = |extra: &[&str]| {
        let output = manytalk(
            &[
                &["--gc-idle", "100:half:100:1"][..],
                extra,
                &["run", "--image", image, "--eval", doit],
            ]
            .concat(),
        );
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        stdout(&output).trim().to_string()
    };
    assert_eq!(run(&[]), "#(1 0 10000000)", "one backstop, once a gap");
    assert_eq!(run(&["--gc-compact", "never"]), "#(0 0 10000000)");
}

/// A value the command reads again after it ran Smalltalk code is a root meanwhile: here a
/// collection runs at every allocation. The first expression answers an object whose `printOn:`
/// fails, so that the class is shown instead; the second fails unhandled, which holds the output
/// alone: the interpreter reports every such exception today, so the command's own description of
/// one is not reached; the third projects a stream whose position is a value of an aborted
/// attempt, which its projection copies out before it projects the stream's collection
/// (ADR-019 L.3).
#[test]
fn what_a_run_reads_again_survives_a_collection() {
    let Some(image) = kernel("collected") else {
        return;
    };
    let run = |expression: &str| {
        let output = common::manytalk_command()
            .env("MANYTALK_GC_STRESS", "1")
            .args(["run", "--eval", expression, "--image"])
            .arg(&image)
            .output()
            .expect("the manytalk binary runs");
        let (out, err) = (stdout(&output), stderr(&output));
        assert!(!err.contains("panicked"), "{expression}: {err}");
        (output.status.code(), out, err)
    };
    let (code, out, err) = run("AssertionOperandFixture new");
    assert_eq!(
        (code, out.as_str()),
        (Some(0), "an AssertionOperandFixture\n"),
        "{err}"
    );
    assert!(err.contains("printString failed"), "{err}");
    let (code, _, err) = run("Transcript show: 'before'. Error signal: 'not handled'");
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("not handled"), "{err}");
    let (code, out, err) = run(
        "| report | report := [ Transaction atomic: [ (ProjectionFailureFixture report: \
         ((ReadStream on: (Array with: 10 with: 20 with: 30)) position: 3 / 2; yourself)) \
         signal: 'aborted' ] ] on: ProjectionFailureFixture do: [ :e | e return: e report ]. \
         (report fieldAt: #position) = (3 / 2) \
         and: [ (report fieldAt: #collection) className = #Array ]",
    );
    assert_eq!((code, out.as_str()), (Some(0), "true\n"), "{err}");
}

/// Runs `expression` with nothing reading the pipe `held` until `line` arrived on the other one;
/// then reads `held` to its end and answers it. A command that brings no `line` within a minute
/// is ended, and the test fails.
fn read_only_after(
    image: &Path,
    flags: &[&str],
    expression: &str,
    line: &'static str,
    held_is_stdout: bool,
) -> String {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;
    let mut child = common::manytalk_command()
        .args(["run", "--image", image.to_str().unwrap(), "--eval"])
        .arg(expression)
        .args(flags)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let out: Box<dyn Read + Send> = Box::new(child.stdout.take().unwrap());
    let err: Box<dyn Read + Send> = Box::new(child.stderr.take().unwrap());
    let (mut held, read) = if held_is_stdout {
        (out, err)
    } else {
        (err, out)
    };
    let (arrived, arrival) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        for got in BufReader::new(read).lines().map_while(Result::ok) {
            if got.contains(line) {
                let _ = arrived.send(());
            }
            text.push_str(&got);
            text.push('\n');
        }
        text
    });
    let waited = arrival.recv_timeout(Duration::from_secs(60));
    if waited.is_err() {
        let _ = child.kill();
    }
    let holder = std::thread::spawn(move || {
        let mut text = String::new();
        held.read_to_string(&mut text).expect("the held pipe");
        text
    });
    // Read now, the command has another minute for its end.
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the command's state") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let text = holder.join().expect("the held pipe's reader");
    let other = reader.join().expect("the reader");
    assert!(waited.is_ok(), "{flags:?}: no {line:?} in {other}");
    assert!(status.success(), "{flags:?}: {status:?}: {other}");
    text
}

#[test]
fn output_nobody_reads_holds_up_no_collection() {
    // A process whose output meets a full pipe waits in the operating system. Its worker lends its
    // roots meanwhile (`Interpreter::in_host`, ADR-011's managed waits), so another process
    // collects beside it; before, the collection's leader spun until somebody read the pipe. The
    // collecting process goes on until the writer made no progress over a pause and five
    // collections, so a writer that was merely slow does not end the wait.
    let Some(image) = kernel("unread") else {
        return;
    };
    let transcript = "| written writer | written := SharedStorage size: 1 initial: 0. \
        writer := [ 1 to: 5000 do: [ :i | Transcript show: 'a line that nobody reads yet, number '; \
            show: i printString; cr. written at: 1 put: i ] ] future. \
        [ | var seen | [ seen := written at: 1. SystemClock sleepMillis: 100. \
            1 to: 5 do: [ :i | RuntimeDiagnostics collectGarbage ]. \
            seen > 0 and: [ seen = (written at: 1) ] ] whileFalse: [ ]. \
            Error signal: 'collected beside the writer' ] future. \
        writer value. written at: 1";
    let reports = "| reported reporter | reported := SharedStorage size: 1 initial: 0. \
        reporter := [ 1 to: 1500 do: [ :i | \
            [ [ Error signal: 'a report that nobody reads yet' ] future value ] \
                on: Error do: [ :e | e return: nil ]. reported at: 1 put: i ] ] future. \
        [ | var seen | [ seen := reported at: 1. SystemClock sleepMillis: 100. \
            1 to: 5 do: [ :i | RuntimeDiagnostics collectGarbage ]. \
            seen > 0 and: [ seen = (reported at: 1) ] ] whileFalse: [ ]. \
            Transcript show: 'collected beside the reporter'; cr ] future value. \
        reporter value. reported at: 1";
    for flags in [
        &["--parallel", "--workers", "2"][..],
        &["--parallel", "--workers", "2", "--low-latency"][..],
    ] {
        let out = read_only_after(&image, flags, transcript, "collected beside", true);
        assert_eq!(out.lines().count(), 5001, "{flags:?}");
        assert!(out.ends_with("number 5000\n5000\n"), "{flags:?}");
        let err = read_only_after(&image, flags, reports, "collected beside", false);
        assert_eq!(
            err.matches("A future ended with Error: a report that nobody reads yet\n")
                .count(),
            1500,
            "{flags:?}"
        );
    }
}

#[test]
fn an_error_is_reported_with_its_text_and_who_receives_it() {
    // §8.3: the report's first line has the text, also the one that four classes of the kernel make
    // themselves: the same words that `messageText` answers.
    let Some(image) = kernel("report") else {
        return;
    };
    let reported = |expression: &str| -> Vec<String> {
        let output = eval(&image, expression);
        stderr(&output).lines().map(str::to_string).collect()
    };
    for (expression, class, text) in [
        (
            "nil foo",
            "MessageNotUnderstood",
            "Message not understood: foo",
        ),
        (
            "nil at: 1 bar: 2",
            "MessageNotUnderstood",
            "Message not understood: at:bar:",
        ),
        ("1 / 0", "ZeroDivide", "division by zero"),
        (
            "#(1 2) at: 5",
            "SubscriptOutOfBounds",
            "subscript out of bounds: 5",
        ),
        (
            "#(1 2) at: 'x'",
            "SubscriptOutOfBounds",
            "subscript out of bounds: 'x'",
        ),
        ("Dictionary new at: #x", "KeyNotFound", "key not found: #x"),
        (
            "Dictionary new at: #at:put:",
            "KeyNotFound",
            "key not found: #at:put:",
        ),
        (
            "Dictionary new at: #+",
            "KeyNotFound",
            "key not found: #'+'",
        ),
        (
            "Dictionary new at: 'it''s'",
            "KeyNotFound",
            "key not found: 'it''s'",
        ),
        ("Dictionary new at: $a", "KeyNotFound", "key not found: $a"),
        (
            "Dictionary new at: nil",
            "KeyNotFound",
            "key not found: nil",
        ),
        ("Error signal: 'boom'", "Error", "boom"),
        (
            "3 + 'a'",
            "MessageNotUnderstood",
            "+ takes a number, not a String",
        ),
        (
            "1.5 < nil",
            "MessageNotUnderstood",
            "< takes a number, not nil",
        ),
    ] {
        let said = reported(expression);
        assert_eq!(
            said[0],
            format!("Unhandled {class}: {text}"),
            "{expression}"
        );
        assert!(
            said[1].starts_with(&format!("  {class}>>signal")),
            "{said:?}"
        );
        let quoted = text.replace('\'', "''");
        expect(
            &image,
            &format!(
                "[ {expression} ] on: Error do: [ :e | e return: e messageText = '{quoted}' ]"
            ),
            "true",
        );
    }
    assert_eq!(reported("Error signal")[0], "Unhandled Error");
    // What is no Integer, text or constant is named by its class: no method runs for the report.
    assert_eq!(
        reported("Dictionary new at: 3 / 4")[0],
        "Unhandled KeyNotFound: key not found: a Fraction"
    );
    // The class side of a class has its name in the stack.
    assert_eq!(reported("Error signal")[2], "  Error class>>signal");

    // How a process ends whose error goes on to somebody, who may handle it.
    let handled = "on: Error do: [ :e | e return: 7 ]";
    for (expression, first, second) in [
        (
            "[ [ 1 / 0 ] future value ]",
            "A future ended with ZeroDivide: division by zero",
            "  (the error arrives where its value is asked for)",
        ),
        (
            "[ (Task execute: [ nil foo ]) value ]",
            "A Task ended with MessageNotUnderstood: Message not understood: foo",
            "  (the error arrives where its value is asked for)",
        ),
        (
            "[ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. scope join ] ]",
            "A child of a task scope ended with ZeroDivide: division by zero",
            "  (the scope receives the error)",
        ),
        (
            "[ #(0) parallelCollect: [ :n | 1 / n ] ]",
            "A call of a parallel operation's block ended with ZeroDivide: division by zero",
            "  (the operation receives the error)",
        ),
        (
            "[ ((Actor spawn: OrderedCollection) reference request: #removeFirst) value ]",
            "A request to an actor ended with Error: Collection is empty",
            "  (the error arrives where the reply is asked for)",
        ),
        (
            "[ (Actor createWith: [ 1 / 0 ] asSafeCallable arguments: #()) initialization value ]",
            "The initialization of an actor ended with ZeroDivide: division by zero",
            "  (the error arrives where the initialization is asked for)",
        ),
    ] {
        let output = eval(&image, &format!("{expression} {handled}"));
        assert_eq!(stdout(&output), "7\n", "{expression}");
        let said = stderr(&output);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[..2], [first, second], "{expression}");
        assert!(!said.contains("Unhandled"), "{said}");
        assert!(!said.contains("newActorBehaviour: failed"), "{said}");
    }
    // Nobody else learns of the error of a one-way message.
    let said = reported(
        "| list | list := (Actor spawn: OrderedCollection) reference. list send: #removeFirst. \
         (list request: #size) value",
    );
    assert_eq!(said[0], "Unhandled Error: Collection is empty");
    // No failed start of an actor is silent, whether or not anybody asks the handle (§15.12.3): an exception is told once, and
    // what is no receiver by the Transcript. `Actor spawn:` has no handle, and both tell of it.
    for (start, ends_with, told) in [
        (
            "Actor createWith: [ 1 / 0 ] asSafeCallable arguments: #()",
            "The initialization of an actor ended with ZeroDivide: division by zero",
            None,
        ),
        (
            "Actor createWith: [ [ 3 ] ] asSafeCallable arguments: #()",
            "",
            Some("actor (unnamed): #initialization failed: BoundaryViolation: "),
        ),
        (
            "Actor spawn: ActorTestFailingInit",
            "Unhandled Error: the init turn failed",
            Some("actor (unnamed): #initialization failed: Error: the init turn failed"),
        ),
        (
            "Actor spawn: [ [ 3 ] ] asSafeCallable",
            "",
            Some("actor (unnamed): #initialization failed: BoundaryViolation: "),
        ),
        (
            "Actor spawn: ConformanceSpawnedActor with: (ActorSpec build: [ :spec | spec arguments: #block ])",
            "",
            Some("actor (unnamed): #initialization failed: BoundaryViolation: "),
        ),
        (
            "Actor spawn: [ Error signal: 'boom' ] asSafeCallable",
            "Unhandled Error: boom",
            Some("actor (unnamed): #initialization failed: Error: boom"),
        ),
    ] {
        let output = eval(
            &image,
            &format!(
                "| made | made := ({start}) reference. \
                 [ made state == #terminated ] whileFalse: [ Processor yield ]. \
                 Transcript flush. 7"
            ),
        );
        assert_eq!(stderr(&output).lines().next().unwrap_or(""), ends_with);
        let shown = stdout(&output);
        let lines: Vec<&str> = shown.lines().filter(|l| l.starts_with("actor ")).collect();
        match told {
            Some(told) => assert!(
                lines.len() == 1 && lines[0].starts_with(told),
                "{start}: {shown}"
            ),
            None => assert_eq!(lines, [""; 0], "{start}"),
        }
    }
}

#[test]
fn output_nobody_reads_holds_up_no_process_queued_behind_it() {
    // §27.2: a write to a full pipe holds up its worker, and beside it eight tasks that only yield
    // keep the other three from ever running out of work, so that none steals. Every task still
    // gets its turns: once the writer stands, each of them takes three more, and only then is the
    // pipe read. Before, those queued on the writer's worker stood until somebody read it.
    let Some(image) = kernel("behind") else {
        return;
    };
    let program = "| turns over written writer | turns := SharedStorage size: 8 initial: 0. \
        over := SharedStorage size: 1 initial: false. \
        written := SharedStorage size: 1 initial: 0. \
        (1 to: 8) do: [ :k | Task execute: [ [ over at: 1 ] whileFalse: [ \
            Processor yield. turns at: k put: (turns at: k) + 1 ] ] ]. \
        writer := [ 1 to: 5000 do: [ :i | Transcript show: 'a line that nobody reads yet, number '; \
            show: i printString; cr. written at: 1 put: i ] ] future. \
        [ | var seen before | [ seen := written at: 1. SystemClock sleepMillis: 100. \
            seen > 0 and: [ seen = (written at: 1) ] ] whileFalse: [ ]. \
            before := (1 to: 8) collect: [ :k | turns at: k ]. \
            [ (1 to: 8) allSatisfy: [ :k | (turns at: k) >= ((before at: k) + 3) ] ] \
                whileFalse: [ SystemClock sleepMillis: 10 ]. \
            Error signal: 'every task had its turns' ] future. \
        writer value. over at: 1 put: true. written at: 1";
    for flags in [
        &["--parallel", "--workers", "4"][..],
        &["--parallel", "--workers", "4", "--jit", "off"][..],
    ] {
        let out = read_only_after(&image, flags, program, "every task had its turns", true);
        assert_eq!(out.lines().count(), 5001, "{flags:?}");
        assert!(out.ends_with("number 5000\n5000\n"), "{flags:?}");
    }
}

/// `DeepCopies` offers `defersCopyOf:` and `afterWalk` to a class extension of an application
/// (`docs/understand/architecture/transactions.md`). Every deep copy walks with `RemoteDeepCopies`, which
/// overrides both (ADR-T01 D.11): it asks the extension's for what is no stand-in and runs its
/// `afterWalk` last.
#[test]
fn an_extension_of_the_deep_copy_goes_on_working() {
    let Some(image) = kernel("deep-copy-extension") else {
        return;
    };
    expect(
        &image,
        "| add original copy | \
         add := [ :source | | method | \
             method := Compiler compile: source in: DeepCopies classified: #'*App'. \
             DeepCopies primAddSelector: method selector withMethod: method ]. \
         add value: 'defersCopyOf: anObject ^ anObject isKindOf: OrderedCollection'. \
         add value: 'afterWalk self deferred do: [ :each | (each at: 1) at: (each at: 4) put: #late ]'. \
         original := { OrderedCollection with: 1. Array with: 2. OrderedCollection with: 3 }. \
         copy := original deepCopy. \
         { copy at: 1. (copy at: 2) == (original at: 2). (copy at: 2) at: 1. copy at: 3 }",
        "#(#late false 2 #late)",
    );
}

/// An extension that copies what it deferred with the same walk may meet stand-ins again, below
/// its referents and beside them as a key or a value (ADR-T01 D.11): each gets its copy, and no
/// placeholder is left. The fixture's copy of a stand-in is an `Array`.
#[test]
fn an_extension_of_the_deep_copy_may_walk_on_over_stand_ins() {
    let Some(image) = kernel("deep-copy-extension-walks") else {
        return;
    };
    expect(
        &image,
        "| add standIn names a b c | \
         add := [ :source | | method | \
             method := Compiler compile: source in: DeepCopies classified: #'*App'. \
             DeepCopies primAddSelector: method selector withMethod: method ]. \
         add value: 'defersCopyOf: anObject ^ anObject isKindOf: OrderedCollection'. \
         add value: 'afterWalk | mine | mine := deferred. deferred := nil. mine isNil ifTrue: [ ^ self ]. \
             mine do: [ :each | | copy role referent extra late | \
                 copy := each at: 1. role := each at: 2. referent := each at: 3. extra := each at: 4. \
                 late := referent deepCopyIn: self. \
                 role == #slot ifTrue: [ copy at: extra put: late ]. \
                 role == #value ifTrue: [ copy at: extra put: late ]. \
                 role == #key ifTrue: [ copy removeKey: referent. copy at: late put: extra ] ]'. \
         standIn := [ :n | RemoteStandIn for: RemoteStandInFixture oid: (ByteArray withAll: (1 to: 16) asArray) timeline: n ]. \
         names := [ :some | (some collect: [ :each | (Behavior classOf: each) name ]) asArray ]. \
         a := (Array with: (OrderedCollection with: (standIn value: 1) with: (Set with: (standIn value: 2)))) deepCopy first. \
         b := (IdentityDictionary new at: (standIn value: 3) put: (OrderedCollection with: 7); yourself) deepCopy. \
         c := (IdentityDictionary new at: (OrderedCollection with: 8) put: (standIn value: 4); yourself) deepCopy. \
         { names value: a asArray. names value: (a at: 2) asArray. \
             b size. names value: b keys. names value: b values. \
             c size. names value: c keys. names value: c values }",
        "#(#(#Array #Set) #(#Array) 1 #(#Array) #(#OrderedCollection) 1 #(#OrderedCollection) #(#Array))",
    );
}

/// The same for an extension that leaves its records in `deferred`: what its `afterWalk` defers by
/// walking on is told from what it had before.
#[test]
fn an_extension_of_the_deep_copy_may_keep_its_records() {
    let Some(image) = kernel("deep-copy-extension-keeps") else {
        return;
    };
    expect(
        &image,
        "| add standIn names a b | \
         add := [ :source | | method | \
             method := Compiler compile: source in: DeepCopies classified: #'*App'. \
             DeepCopies primAddSelector: method selector withMethod: method ]. \
         add value: 'defersCopyOf: anObject ^ anObject isKindOf: OrderedCollection'. \
         add value: 'afterWalk self deferred isNil ifTrue: [ ^ self ]. \
             self deferred asArray do: [ :each | \
                 (each at: 1) at: (each at: 4) put: ((each at: 3) deepCopyIn: self) ]'. \
         standIn := [ :n | RemoteStandIn for: RemoteStandInFixture oid: (ByteArray withAll: (1 to: 16) asArray) timeline: n ]. \
         names := [ :some | (some collect: [ :each | (Behavior classOf: each) name ]) asArray ]. \
         a := (Array with: (OrderedCollection with: (standIn value: 1) with: (Set with: (standIn value: 2))) \
             with: (standIn value: 3)) deepCopy. \
         b := (Array with: (OrderedCollection with: (Set with: (standIn value: 2)))) deepCopy. \
         { names value: a. names value: a first asArray. names value: (a first at: 2) asArray. \
             names value: (b first at: 1) asArray }",
        "#(#(#OrderedCollection #Array) #(#Array #Set) #(#Array) #(#Array))",
    );
}

/// ADR-T01 F row H18: the soft limit that the process was started with, and `nil` on Windows, which
/// has none.
#[test]
fn the_image_knows_how_many_descriptors_the_process_may_open() {
    let Some(image) = kernel("descriptor-limit") else {
        return;
    };
    let output = common::manytalk_with_descriptors(300)
        .args(["run", "--image", image.to_str().unwrap(), "--eval"])
        .arg("Array with: NetSocket descriptorLimit with: NetSocket descriptorLimit")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let limit = if cfg!(unix) { "300" } else { "nil" };
    assert_eq!(stdout(&output).trim(), format!("#({limit} {limit})"));
}

/// It takes a descriptor to read the limit. Asked while connections have them all, the image hears
/// `nil`, and the limit once one is free again: an answer that came of a failure is not kept.
#[cfg(unix)]
#[test]
fn the_limit_on_descriptors_is_read_again_where_none_was_free_to_read_it() {
    let Some(image) = kernel("descriptor-limit-again") else {
        return;
    };
    let asked = "| listener connections full |
        listener := NetListener onAddress: '127.0.0.1' port: 0.
        connections := OrderedCollection new.
        [ [ true ] whileTrue: [ connections add: (NetSocket connectToPort: listener port timeoutMillis: 2000) ] ]
            on: Error do: [ :e | e return: nil ].
        full := NetSocket descriptorLimit.
        connections do: [ :each | each close ].
        Array with: connections size > 5 with: full with: NetSocket descriptorLimit";
    let output = common::manytalk_with_descriptors(60)
        .args(["run", "--image", image.to_str().unwrap(), "--eval", asked])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "#(true nil 60)");
}
