//! Restricted Level 0 at the command line (ADR-022 K.5; slice WS-L1.1): a doit speculating under
//! `--level0` under both executors answers the inline answer — the same doit without the flag —,
//! its attempts counted by `RuntimeDiagnostics levelZero`; without the flag nothing is a
//! candidate (`levelZero candidates = 0`, A.4, F.6). Since slice M9.0 broader Level 0's flag
//! `--level0=broad` (ADR-028 A.2, O.3): the session's mode `#broad`, and since slice WS-L2.1 its
//! continuation running as a chain of segments, released or recovered, the chain's counts counted.
//! Seconds: the image is built once per test.

mod common;

use std::io::{BufRead, BufReader, Read};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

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
    let dir = std::env::temp_dir().join(format!("manytalk-level0-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

/// `expression`'s printed answer under `flags`.
fn run(image: &Path, flags: &[&str], expression: &str) -> String {
    let mut args = vec!["run"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--image", image.to_str().unwrap(), "--eval", expression]);
    let output = manytalk(&args);
    assert!(
        output.status.success(),
        "{flags:?} {expression}: {}",
        stderr(&output)
    );
    stdout(&output).trim().to_owned()
}

/// The counts of `RuntimeDiagnostics levelZero` an answer of `{ value. levelZero }` carries: the
/// record's fields, the mode first — fifteen, since slice M9.0 twenty-nine (ADR-028 R.1), and
/// thirty since slice WS-K13 (ADR-029 K row 10).
fn counts(answer: &str) -> Vec<String> {
    let record = answer
        .rsplit_once("#(#")
        .map(|(_, record)| record)
        .unwrap_or_else(|| panic!("no levelZero record in {answer}"));
    record
        .trim_end_matches(')')
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

const KERNEL: &str = "| a b c d | a := 300 factorial. b := 1071 gcd: 462. c := 250 factorial. \
                      d := 6 factorial. { (a + b + c + d) printString size. \
                      RuntimeDiagnostics levelZero }";

#[test]
fn a_doit_speculates_under_level0_on_both_executors_and_answers_the_inline_answer() {
    // ADR-022 K.5, §21.4: the answer with the flag is the answer without it; with the flag the
    // attempts were issued and accepted, nothing is left live, and the mode is `#restricted`.
    let Some(image) = kernel("speculates") else {
        return;
    };
    let inline = run(&image, &["--reference"], KERNEL);
    let value = |answer: &str| answer.split_whitespace().next().unwrap_or("").to_owned();
    for flags in [
        &["--reference", "--level0"][..],
        &["--level0", "--parallel"][..],
    ] {
        let answer = run(&image, flags, KERNEL);
        assert_eq!(value(&answer), value(&inline), "{flags:?}: {answer}");
        let fields = counts(&answer);
        assert_eq!(fields[0], "restricted", "{flags:?}: {answer}");
        let attempts: u64 = fields[2].parse().unwrap();
        let accepted: u64 = fields[3].parse().unwrap();
        let live: u64 = fields[14].parse().unwrap();
        assert!(attempts >= 1, "{flags:?}: {answer}");
        assert!(accepted >= 1, "{flags:?}: {answer}");
        assert_eq!(live, 0, "{flags:?}: {answer}");
    }
}

/// ADR-028 C.1–C.2's shapes (slice WS-L2.1): candidate sends separated by stores into an Array the
/// doit made and by shared cells' reads and writes, each answer checked against its inline value.
const CHAIN: &str = "| o cell a b c | o := Array new: 3. cell := SharedStorage size: 2 initial: 4. \
                     a := 300 factorial. o at: 1 put: 5. b := 250 factorial. \
                     cell at: 2 put: (cell at: 1) + 1. c := 1071 gcd: 462. o at: 3 put: 7. \
                     { (a + b + c) printString size + (o at: 1) + (o at: 3) + (cell at: 2). \
                     RuntimeDiagnostics levelZero }";

#[test]
fn broad_answers_its_mode_and_runs_its_continuation_as_a_chain_of_segments() {
    // ADR-028 A.2 (slice M9.0) and B–D (slice WS-L2.1): `--level0=broad` is accepted under both
    // executors, `3 + 4` answers 7 and `RuntimeDiagnostics levelZeroMode` `#broad`; the kernel
    // doit and the chain's doit — its sends separated by owned stores and shared accesses —
    // answer the inline answer, their attempts issued and accepted, their segments released or,
    // after a callee's drop, recovered — none by interference: no other process writes —, nothing
    // left live; the chain's doit
    // logs its owned stores, records its shared read and buffers and publishes its shared write
    // (R.1's counts).
    let Some(image) = kernel("broad") else {
        return;
    };
    let value = |answer: &str| answer.split_whitespace().next().unwrap_or("").to_owned();
    let count = |fields: &[String], name: usize| -> u64 { fields[name].parse().unwrap() };
    for flags in [
        &["--reference", "--level0=broad"][..],
        &["--level0=broad", "--parallel"][..],
    ] {
        assert_eq!(run(&image, flags, "3 + 4"), "7", "{flags:?}");
        assert_eq!(
            run(&image, flags, "RuntimeDiagnostics levelZeroMode"),
            "#broad",
            "{flags:?}"
        );
        for doit in [KERNEL, CHAIN] {
            let inline = run(&image, &["--reference"], doit);
            let answer = run(&image, flags, doit);
            assert_eq!(value(&answer), value(&inline), "{flags:?}: {answer}");
            let fields = counts(&answer);
            assert_eq!(fields.len(), 30, "{flags:?}: {answer}");
            assert_eq!(fields[0], "broad", "{flags:?}: {answer}");
            assert!(count(&fields, 2) >= 2, "attempts {flags:?}: {answer}");
            assert!(count(&fields, 3) >= 2, "accepted {flags:?}: {answer}");
            assert_eq!(count(&fields, 14), 0, "liveAttempts {flags:?}: {answer}");
            let (segments, released, recovered) =
                (count(&fields, 15), count(&fields, 16), count(&fields, 17));
            assert!(segments >= 2, "segments {flags:?}: {answer}");
            assert!(released >= 1, "released {flags:?}: {answer}");
            assert!(released + recovered <= segments, "{flags:?}: {answer}");
            // No other process writes: every recovery is a callee's drop (a guard drops one of
            // the kernel's sends, as under `--level0`), none by interference.
            assert_eq!(count(&fields, 18), 0, "byInterference {flags:?}: {answer}");
            assert_eq!(recovered, count(&fields, 19), "byDrop {flags:?}: {answer}");
            assert!(
                recovered <= count(&fields, 4),
                "dropped {flags:?}: {answer}"
            );
            if doit == CHAIN {
                assert!(count(&fields, 24) >= 2, "storesLogged {flags:?}: {answer}");
                assert!(count(&fields, 25) >= 1, "sharedReads {flags:?}: {answer}");
                assert!(count(&fields, 26) >= 1, "sharedWrites {flags:?}: {answer}");
                assert!(
                    count(&fields, 27) >= 1,
                    "writesReleased {flags:?}: {answer}"
                );
            }
        }
    }
}

/// B.7's handshake (`Level0ProgressTest`'s fixtures; ADR-028 B.7): the owner's segment buffers
/// `flag := 1` and polls `ack` with no barrier, the peer waits for `flag` before it sets `ack`, so
/// only the chain's bound publishes the write. Answers the owner's value, the peer's and the deltas
/// of the record's fields 29 and 30, `resolvedByStepBound` and `resolvedAtPickEnd`.
const HANDSHAKE: &str = "| flag ack before peer owner value acked after | \
     flag := SharedStorage size: 1 initial: 0. ack := SharedStorage size: 1 initial: 0. \
     before := RuntimeDiagnostics levelZero. \
     peer := Task execute: [ Level0ProgressTest handshakePeerOf: flag ack: ack ]. \
     owner := Task execute: [ Level0ProgressTest handshakeOwnerOf: flag ack: ack ]. \
     value := owner observation value. acked := peer observation value. \
     after := RuntimeDiagnostics levelZero. \
     { value. acked. (after at: 29) - (before at: 29). (after at: 30) - (before at: 30) }";

#[test]
fn the_step_bound_and_the_picks_end_are_counted_apart_on_the_handshake() {
    // ADR-029 K row 10 (ADR-028 B.7; WS-P6.2's finding 3; slice WS-K13): under the reference
    // executor, which resolves nothing at a pick's end, the handshake's chain is resolved by the
    // step bound alone; on one worker of the parallel executor, the peer queued behind the owner,
    // every pick ends after a quantum, long before the bound, and the pick's end resolves it.
    // Without the flag and under `--level0` nothing opens a chain and both stay 0 (ADR-022 F.6,
    // ADR-028 C.6).
    let Some(image) = kernel("bound-cases") else {
        return;
    };
    let deltas = |flags: &[&str]| -> (u64, u64) {
        let answer = run(&image, flags, HANDSHAKE);
        let fields: Vec<&str> = answer
            .trim_start_matches("#(")
            .trim_end_matches(')')
            .split_whitespace()
            .collect();
        assert_eq!(fields[..2], ["1", "#acked"], "{flags:?}: {answer}");
        (fields[2].parse().unwrap(), fields[3].parse().unwrap())
    };
    let (step_bound, pick_end) = deltas(&["--reference", "--level0=broad"]);
    assert!(step_bound >= 1, "the reference executor: {step_bound}");
    assert_eq!(pick_end, 0, "the reference executor");
    let (step_bound, pick_end) = deltas(&["--level0=broad", "--parallel", "--workers", "1"]);
    assert!(pick_end >= 1, "one worker: {step_bound} {pick_end}");
    assert_eq!(step_bound, 0, "one worker: the pick's end comes first");
    for flags in [
        &["--reference"][..],
        &["--reference", "--level0"][..],
        &["--parallel"][..],
    ] {
        assert_eq!(deltas(flags), (0, 0), "{flags:?}");
    }
}

/// The review's findings 1–3 (ADR-028 B.4, B.5, C.2, I.1; §23.7.3): a barrier of the chain met
/// inside a primitive's function — a read of a location an earlier unreleased segment buffered,
/// the logs full, another process's name — is resolved and never reaches the program as a
/// primitive's failure or an exception, and a primitive that stored before it met the barrier
/// is not executed again over its own stores (the builder's count stored, then the logs full).
const BARRIER_READ: &str = "| x y f g | x := SharedStorage size: 1 initial: 0. \
                            y := SharedStorage size: 1 initial: 0. f := Level0Fixture slowPure: 1. \
                            x at: 1 put: 7. g := Level0Fixture slowPure: 2. y at: 1 put: (x at: 1). \
                            { f + g. y at: 1 }";
const FULL_LOGS: &str = "| c f | c := SharedStorage size: 5000 initial: 0. \
                         f := Level0Fixture slowPure: 1. 1 to: 5000 do: [ :i | c at: i put: i ]. \
                         { f. c at: 1. c at: 5000 }";
const OTHER_NAME: &str = "| other f n | other := Level0Fixture processNamed: 'observed'. \
                          f := Level0Fixture slowPure: 1. n := other name. { f. n }";
const PARTIAL_STORE: &str = "| out | out := OrderedCollection new. 4080 to: 4100 do: [ :k | \
                             | arr b f | arr := Array new: k. b := StringBuilder new. \
                             f := Level0Fixture slowPure: 1. 1 to: k do: [ :i | arr at: i put: i ]. \
                             b nextPutAll: 'abc'. out add: b contents size + f ]. out asArray";

#[test]
fn a_barrier_inside_a_primitive_is_resolved_and_never_signalled_or_repeated() {
    // The review of slice WS-L2.1, findings 1–3: each doit answers the inline answer under
    // `broad` on both executors, its chain opened (`segments` above 0).
    let Some(image) = kernel("barriers") else {
        return;
    };
    let value = |answer: &str| {
        answer
            .rsplit_once("#(#")
            .map(|(value, _)| value.trim().to_owned())
            .unwrap_or_else(|| panic!("no levelZero record in {answer}"))
    };
    for doit in [BARRIER_READ, FULL_LOGS, OTHER_NAME, PARTIAL_STORE] {
        let probe = format!("{{ [ {doit} ] value printString. RuntimeDiagnostics levelZero }}");
        let inline = run(&image, &["--reference"], &probe);
        for flags in [
            &["--reference", "--level0=broad"][..],
            &["--level0=broad", "--parallel"][..],
        ] {
            let answer = run(&image, flags, &probe);
            assert_eq!(value(&answer), value(&inline), "{flags:?} {doit}: {answer}");
            let fields = counts(&answer);
            assert_eq!(fields[0], "broad", "{flags:?}: {answer}");
            let segments: u64 = fields[15].parse().unwrap();
            assert!(segments >= 1, "a chain opened: {flags:?} {doit}: {answer}");
        }
    }
}

/// ADR-028 F.2 (slice WS-L2.4; §27.6.10 row 6): an admission failure injected right after the
/// first release of `ConformanceLevel0ExhaustionTest`'s two-segment chain recovers the second
/// segment (`recoveredByExhaustion`) and re-executes it inline; the same call after the governor's
/// extent opens a chain again — the suppression ended with the issuing frame's return.
#[cfg(feature = "fault-injection")]
const ADMISSION: &str = "| x y r2 fired before after var r1 | x := SharedStorage size: 1 initial: 0. \
     y := SharedStorage size: 1 initial: 0. before := RuntimeDiagnostics levelZero. \
     fired := RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #admission nth: 1 \
     during: [ r1 := ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y ]. \
     after := RuntimeDiagnostics levelZero. \
     r2 := ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y. \
     { fired. r1. r2. x at: 1. y at: 1. (after at: 24) - (before at: 24). \
     (RuntimeDiagnostics levelZero at: 16) - (after at: 16) }";

/// The application class: the continuation's next allocation fails as `ResourceExhausted` after the
/// published prefix, and the same call after the governor's extent allocates — the check taken
/// once, its suppression lifted.
#[cfg(feature = "fault-injection")]
const APPLICATION: &str = "| x y later fired var outcome | x := SharedStorage size: 1 initial: 0. \
     y := SharedStorage size: 1 initial: 0. \
     fired := RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #application nth: 1 \
     during: [ outcome := [ ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y \
     thenAllocating: 64 ] on: ResourceExhausted do: [ :error | error return: #exhausted ] ]. \
     later := ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y thenAllocating: 8. \
     { fired. outcome. later. x at: 1. y at: 1 }";

/// F.2, J.3: the re-execution after the exhaustion runs inline with candidacy suppressed — the
/// suffix's third candidate send issues no segment again (three at most) —, the released write and
/// the suffix's each made once.
#[cfg(feature = "fault-injection")]
const SUFFIX: &str = "| x y fired before after var r | x := SharedStorage size: 1 initial: 0. \
     y := SharedStorage size: 1 initial: 0. before := RuntimeDiagnostics levelZero. \
     fired := RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #admission nth: 1 \
     during: [ | f g h | f := Level0Fixture slowPure: 1. x at: 1 put: (x at: 1) + 1. \
     g := Level0Fixture slowPure: 2. y at: 1 put: (y at: 1) + 1. h := Level0Fixture slowPure: 3. \
     r := f + g + h ]. after := RuntimeDiagnostics levelZero. \
     { fired. r. x at: 1. y at: 1. (after at: 16) - (before at: 16). \
     (after at: 24) - (before at: 24) }";

#[cfg(feature = "fault-injection")]
#[test]
fn an_exhaustion_after_a_release_keeps_the_prefix_and_ends_its_suppression_with_its_frame() {
    // ADR-028 F.1, F.2: under `--level0=broad` on both executors in the fault-injection build,
    // the released increment stands once and the suffix's is made once, inline (x and y 1 after
    // the first call, 2 after the second); no failure reaches the program, which answers 3 both
    // times; the recovery is counted under its cause, and the second call opens segments again.
    // The application class fails the allocation inside the governor's extent only.
    let Some(image) = kernel("exhaustion") else {
        return;
    };
    for flags in [
        &["--reference", "--level0=broad"][..],
        &["--level0=broad", "--parallel"][..],
    ] {
        let answer = run(&image, flags, ADMISSION);
        let fields: Vec<&str> = answer
            .trim_start_matches("#(")
            .trim_end_matches(')')
            .split_whitespace()
            .collect();
        assert_eq!(
            fields[..5],
            ["true", "3", "3", "2", "2"],
            "{flags:?}: {answer}"
        );
        let exhausted: u64 = fields[5].parse().unwrap();
        let segments: u64 = fields[6].parse().unwrap();
        assert!(exhausted >= 1, "recoveredByExhaustion {flags:?}: {answer}");
        assert!(
            segments >= 1,
            "a chain after the suppression {flags:?}: {answer}"
        );
        assert_eq!(
            run(&image, flags, APPLICATION),
            "#(true #exhausted #(3 8) 2 2)",
            "{flags:?}"
        );
        let answer = run(&image, flags, SUFFIX);
        let fields: Vec<&str> = answer
            .trim_start_matches("#(")
            .trim_end_matches(')')
            .split_whitespace()
            .collect();
        assert_eq!(fields[..4], ["true", "6", "1", "1"], "{flags:?}: {answer}");
        let segments: u64 = fields[4].parse().unwrap();
        assert!(segments <= 3, "no segment re-issued {flags:?}: {answer}");
        assert_eq!(fields[5], "1", "recoveredByExhaustion {flags:?}: {answer}");
    }
}

/// Five writes of four bytes, each from the handler of a send that signals while a later send of
/// the same expression, now abandoned, still multiplies on another worker.
const WRITES: &str = "| listener socket large live | listener := NetListener on: 0. \
     Transcript show: 'port '; show: listener port printString; cr. \
     socket := listener acceptTimeout: 60000. large := (1 bitShift: 2000000) - 1. \
     live := (1 to: 5) collect: [ :i | | bytes | \
         bytes := ByteArray with: i with: 0 with: 255 with: i. \
         RuntimeDiagnostics resetLevelZeroPredictor. \
         Level0WaitTest write: bytes to: socket beside: large ]. \
     socket close. listener close. live asArray";

#[test]
fn a_host_call_beside_an_attempt_that_nobody_wants_is_made_once() {
    // ADR-022 H.3 as amended (the slice's second review): the write waits for the host
    // behind a barrier. Taken for a wait beside a live attempt it would be issued again, and the
    // bytes sent again, until the worker has given the abandoned attempt back.
    let Some(image) = kernel("host-call") else {
        return;
    };
    for form in ["--level0", "--level0=broad"] {
        let mut child = common::manytalk_command()
            .args(["run", "--parallel", "--workers", "4", form, "--image"])
            .arg(&image)
            .args(["--eval", WRITES])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the manytalk binary runs");
        let mut out = BufReader::new(child.stdout.take().expect("piped"));
        let mut line = String::new();
        out.read_line(&mut line).expect("the port's line");
        let port = line
            .trim()
            .strip_prefix("port ")
            .and_then(|port| port.parse::<u16>().ok())
            .unwrap_or_else(|| panic!("{form}: no port in {line:?}"));
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("it listens");
        stream
            .set_read_timeout(Some(Duration::from_secs(120)))
            .expect("a timeout");
        let expected: Vec<u8> = (1..=5).flat_map(|i| [i, 0, 255, i]).collect();
        // One byte more than there may be: a write that is made over and over ends the test.
        let mut bytes = Vec::new();
        let read = stream
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut bytes);
        if read.is_err() || bytes != expected {
            let _ = child.kill();
        }
        read.expect("the writes' bytes");
        assert_eq!(bytes, expected, "{form}");
        let mut answer = String::new();
        out.read_to_string(&mut answer).expect("the answer");
        assert!(child.wait().expect("it ends").success(), "{form}: {answer}");
        // After at least one of the writes a worker still ran the multiplication.
        assert!(
            answer.contains(|c: char| ('1'..='9').contains(&c)),
            "{form}: {answer}"
        );
    }
}

#[test]
fn without_the_flag_nothing_is_a_candidate() {
    // ADR-022 A.4, F.6: a flag-off session never runs the `Level0` mode.
    let Some(image) = kernel("off") else {
        return;
    };
    for flags in [&["--reference"][..], &["--parallel"][..]] {
        let answer = run(&image, flags, KERNEL);
        let fields = counts(&answer);
        assert_eq!(fields[0], "disabled", "{flags:?}: {answer}");
        assert!(
            fields[1..].iter().all(|count| count == "0"),
            "{flags:?}: {answer}"
        );
    }
}
