//! `manytalk test` on the built binary: a filtered run of the image's SUnit tests and the
//! results file it writes, validated with `tools/conformance_results.py --dry-run`; a soak's lines
//! with each test's wall time and the entries' `duration_ms` (ADR-022 J row 8, slice WS-D8.1);
//! and the cost of a seed staying the same however many seeds ran before it (WS-K2).

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Builds the kernel image into a temporary directory; `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = repo_root().join("corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-test-{name}-{}", std::process::id()));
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

#[test]
fn filtered_suite_passes_and_writes_valid_results() {
    let Some(image) = kernel("filtered") else {
        return;
    };
    let results = image.with_file_name("results.json");
    let output = manytalk(&[
        "test",
        "--image",
        image.to_str().unwrap(),
        "--filter",
        "SafeCallableTest",
        "--coverage",
        "-o",
        results.to_str().unwrap(),
    ]);
    let out = stdout(&output);
    assert!(
        output.status.success(),
        "exit {:?}\n{out}\n{}",
        output.status.code(),
        stderr(&output)
    );
    assert!(
        out.contains("Conformance-SafeCallables.SafeCallableTest>>test"),
        "{out}"
    );
    assert!(out.contains(" ... ok"), "{out}");
    assert!(!out.contains("FAIL") && !out.contains("ERROR"), "{out}");
    assert!(out.contains("0 failed, 0 errors"), "{out}");
    let json = std::fs::read_to_string(&results).unwrap();
    assert!(json.contains("\"version\": 1"), "{json}");
    assert!(json.contains("\"mode\": \"reference\""), "{json}");
    assert!(
        json.contains("\"test\": \"Conformance-SafeCallables.SafeCallableTest>>test"),
        "{json}"
    );
    // The results file follows the schema: the conformance tool reads it in a dry run.
    let tool = repo_root().join("tools/conformance_results.py");
    if tool.is_file() {
        let checked = Command::new("python3")
            .arg(&tool)
            .arg(&results)
            .arg("--dry-run")
            .current_dir(repo_root())
            .output();
        match checked {
            // Windows' Store stub answers 9009 where no Python is installed (ADR-024 C.1).
            Ok(checked) if cfg!(windows) && checked.status.code() == Some(9009) => {
                println!("python3 not available, schema check skipped");
            }
            Ok(checked) => {
                let code = checked.status.code();
                assert!(
                    matches!(code, Some(0) | Some(1)),
                    "conformance_results.py rejected the file (exit {code:?}):\n{}\n{}",
                    String::from_utf8_lossy(&checked.stdout),
                    String::from_utf8_lossy(&checked.stderr)
                );
            }
            Err(error) => println!("python3 not available, schema check skipped: {error}"),
        }
    }
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

#[test]
fn usage_errors_and_empty_filters() {
    let output = manytalk(&["test", "--coverage"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--coverage needs -o"));
    let output = manytalk(&["test", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    let Some(image) = kernel("empty") else {
        return;
    };
    let output = manytalk(&[
        "test",
        "--image",
        image.to_str().unwrap(),
        "--filter",
        "NoSuchTestAnywhere",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no test matches"));
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// Runs the scheduler tests under `extra` flags and answers standard output.
fn scheduler_run(image: &Path, extra: &[&str]) -> (Output, String) {
    let output = manytalk(
        &[
            &[
                "test",
                "--image",
                image.to_str().unwrap(),
                "--filter",
                "SchedulerTest",
            ][..],
            extra,
        ]
        .concat(),
    );
    let out = stdout(&output);
    (output, out)
}

#[test]
fn seeds_replay_and_soak_runs_aggregate() {
    let Some(image) = kernel("seeds") else {
        return;
    };
    // The same seed reproduces the same checkpoint trace (the test logs it to the Transcript).
    let (first, out_a) = scheduler_run(&image, &["--seed", "7"]);
    assert!(first.status.success(), "{out_a}\n{}", stderr(&first));
    assert!(out_a.contains("0 failed, 0 errors"), "{out_a}");
    assert!(out_a.contains("seed 7)"), "{out_a}");
    let trace_a = out_a
        .lines()
        .find(|l| l.starts_with("checkpointTrace:"))
        .expect("the seeded-trace test logs its trace")
        .to_owned();
    let (_, out_b) = scheduler_run(&image, &["--seed", "7"]);
    let trace_b = out_b
        .lines()
        .find(|l| l.starts_with("checkpointTrace:"))
        .unwrap()
        .to_owned();
    assert_eq!(trace_a, trace_b, "seed 7 replays");
    // A soak over three seeds aggregates per test and writes the schema additions.
    let results = image.with_file_name("soak.json");
    let (soak, out) = scheduler_run(
        &image,
        &[
            "--seeds",
            "1..3",
            "--coverage",
            "-o",
            results.to_str().unwrap(),
        ],
    );
    assert!(soak.status.success(), "{out}\n{}", stderr(&soak));
    assert!(out.contains("seeds 1..3)"), "{out}");
    // ADR-022 J row 8 (slice WS-D8.1): every soak line ends with the seeds run and the test's
    // wall time over them, `[3 seeds, 0.012 s]`, and every results entry carries `duration_ms`.
    let soak_lines: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("Kernel-Tests.SchedulerTest>>"))
        .collect();
    assert!(!soak_lines.is_empty(), "{out}");
    for line in &soak_lines {
        let (_, note) = line
            .rsplit_once(" [3 seeds, ")
            .unwrap_or_else(|| panic!("no seeds and wall time on {line}"));
        let seconds: f64 = note
            .strip_suffix(" s]")
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("no wall time on {line}"));
        assert!(seconds >= 0.0, "{line}");
    }
    let json = std::fs::read_to_string(&results).unwrap();
    assert!(json.contains("\"mode\": \"reference\""), "{json}");
    assert!(json.contains("\"seeds\": \"1..3\""), "{json}");
    assert!(json.contains("\"schedules\": true"), "{json}");
    assert!(
        json.contains("\"seeds_run\": 3, \"failed_seeds\": []"),
        "{json}"
    );
    assert_eq!(
        json.matches("\"duration_ms\": ").count(),
        soak_lines.len() + 1,
        "the run's duration and one per test: {json}"
    );
    assert!(
        json.contains("\"orders\": [\"leftFirst\"]"),
        "the completed script is recorded: {json}"
    );
    let tool = repo_root().join("tools/conformance_results.py");
    if tool.is_file() {
        let checked = Command::new("python3")
            .arg(&tool)
            .arg(&results)
            .arg("--dry-run")
            .arg("--require-mode")
            .arg("reference")
            .current_dir(repo_root())
            .output();
        // Windows' Store stub answers 9009 where no Python is installed (ADR-024 C.1).
        let checked = checked
            .ok()
            .filter(|checked| !(cfg!(windows) && checked.status.code() == Some(9009)));
        if let Some(checked) = checked {
            assert!(
                matches!(checked.status.code(), Some(0) | Some(1)),
                "{}\n{}",
                String::from_utf8_lossy(&checked.stdout),
                String::from_utf8_lossy(&checked.stderr)
            );
            assert!(
                String::from_utf8_lossy(&checked.stdout).contains("mode gate passed"),
                "{}",
                String::from_utf8_lossy(&checked.stdout)
            );
        }
    }
    // A single-seed coverage file names the seed per entry.
    let single = image.with_file_name("single.json");
    let (run, _) = scheduler_run(
        &image,
        &["--seed", "4", "--coverage", "-o", single.to_str().unwrap()],
    );
    assert!(run.status.success());
    let json = std::fs::read_to_string(&single).unwrap();
    assert!(json.contains("\"seed\": 4,\n"), "{json}");
    assert!(json.contains("\"seed\": 4, \"orders\""), "{json}");
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

#[test]
fn a_soaks_budget_stops_a_tests_remaining_seeds() {
    // ADR-022 J row 8 (slice WS-D8.1; WS-K8's recommendation (b)): under the parallel executor
    // `SchedulerTest >> testSleepReturnsOnTheVirtualClock` sleeps 5 ms a seed in real time, so 1000
    // seeds would take 5 s; with a per-test limit of 1 s and `--test-budget 1` the runner stops the
    // test's remaining seeds once 1 s is spent and fails the test, naming its budget. With
    // `--test-budget 0` a budget that would have stopped it sets none.
    let Some(image) = kernel("budget") else {
        return;
    };
    let soak = |seeds: &str, timeout: &str, budget: &str| {
        manytalk(&[
            "test",
            "--image",
            image.to_str().unwrap(),
            "--parallel",
            "--workers",
            "2",
            "--seeds",
            seeds,
            "--timeout",
            timeout,
            "--test-budget",
            budget,
            "--filter",
            "SchedulerTest>>testSleepReturnsOnTheVirtualClock",
        ])
    };
    let stopped = soak("1..1000", "1", "1");
    let out = stdout(&stopped);
    assert_eq!(
        stopped.status.code(),
        Some(1),
        "{out}\n{}",
        stderr(&stopped)
    );
    let line = out
        .lines()
        .find(|l| l.contains("testSleepReturnsOnTheVirtualClock ... ERROR: "))
        .unwrap_or_else(|| panic!("the test was not stopped by its budget:\n{out}"));
    assert!(line.contains("the test's budget is spent"), "{line}");
    assert!(
        line.contains("past 1 times the per-test limit of 1 s (--test-budget 1)"),
        "{line}"
    );
    let seeds_run: usize = line
        .rsplit_once(" [")
        .and_then(|(_, note)| note.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no seeds on {line}"));
    assert!((1..1000).contains(&seeds_run), "{line}");
    assert!(out.contains("0 failed, 1 errors"), "{out}");
    // The same budget factor of 0 sets none: 100 seeds of 5 ms against a limit of 0.2 s, which a
    // budget of one limit would have stopped, all run.
    let unbounded = soak("1..100", "0.2", "0");
    let out = stdout(&unbounded);
    assert!(unbounded.status.success(), "{out}\n{}", stderr(&unbounded));
    assert!(out.contains(" ... ok [100 seeds, "), "{out}");
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The seconds the runner reports for its tests, from its summary line `N tests: … (S s, …)`.
fn reported_seconds(out: &str) -> f64 {
    let line = out
        .lines()
        .find(|l| l.contains(" tests: "))
        .unwrap_or_else(|| panic!("no summary line:\n{out}"));
    let open = line.rfind('(').expect("the summary names its duration");
    line[open + 1..]
        .split(" s")
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no duration in {line}"))
}

#[test]
fn a_seed_of_the_transcript_service_tests_costs_the_same_however_many_ran_before() {
    // WS-K2 (ADR-017 J): `TranscriptServiceTest >> testContentsKeepsTheRecentOutput` searches
    // the service's recent output, which every earlier run of the session adds to (up to
    // `TranscriptService bufferLimit`, 16384 characters). With a `String >> at:` that copied
    // and decoded the whole string at every call and an `indexOfSubstring:` that copied the
    // candidate at every position, a seed cost more than the one before it: 64 seeds took 168
    // times as long as 4 (release build, fd163e2), and the stage-3 soak grew from 76 s for 40
    // seeds to 540 s for 200. Now the search is linear in the bounded buffer: the cost per seed
    // over 64 seeds stays within four times the cost per seed over 4 (about 1.4 times).
    let Some(image) = kernel("per-seed") else {
        return;
    };
    let seconds = |seeds: &str| {
        let output = manytalk(&[
            "test",
            "--image",
            image.to_str().unwrap(),
            "--seeds",
            seeds,
            "--filter",
            "TranscriptServiceTest",
        ]);
        let out = stdout(&output);
        assert!(
            output.status.success(),
            "exit {:?}\n{out}\n{}",
            output.status.code(),
            stderr(&output)
        );
        reported_seconds(&out)
    };
    let few = seconds("1..4") / 4.0;
    let many = seconds("1..64") / 64.0;
    assert!(
        many < 4.0 * few,
        "{many:.4} s per seed over 64 seeds against {few:.4} s over 4: the cost of a seed grows \
         with the seeds that ran before it"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// ADR-T01 F row H5: every `manytalk test` run grants the image a scratch data directory of its
/// own, in the system's temporary directory, and removes it with its files when the run ends —
/// also when a reader of its output that went away ends it early; under `--jobs` each session side
/// by side has one of its own (slice WS-K86's children). The temporary directory is the test's own
/// here, so that what the run leaves there shows.
#[test]
fn a_runs_scratch_data_directory_is_granted_and_removed_at_its_end() {
    let Some(image) = kernel("scratch-data") else {
        return;
    };
    let temporary = image.parent().unwrap().join("tmp");
    std::fs::create_dir_all(&temporary).unwrap();
    for executor in [&[][..], &["--parallel"][..], &["--jobs", "2"][..]] {
        let output = common::manytalk_command()
            .args(
                [
                    &[
                        "test",
                        "--image",
                        image.to_str().unwrap(),
                        "--filter",
                        "SystemDataTest",
                        "--filter",
                        "SystemTrustTest",
                    ][..],
                    executor,
                ]
                .concat(),
            )
            .env("TMPDIR", &temporary)
            .env("TMP", &temporary)
            .env("TEMP", &temporary)
            .output()
            .expect("the manytalk binary runs");
        let out = stdout(&output);
        assert!(
            output.status.success(),
            "{executor:?}\n{out}\n{}",
            stderr(&output)
        );
        assert!(
            out.contains("SystemDataTest>>testAnAppendIsReadBack ... ok"),
            "{out}"
        );
        // ADR-T01 F row H8: and beside it scratch directories of keys and of secrets.
        assert!(
            out.contains("SystemTrustTest>>testAMachinesCodeIsItsIssuersToCheck ... ok"),
            "{out}"
        );
        assert!(out.contains(" 0 failed, 0 errors, 0 skipped"), "{out}");
        assert_eq!(
            std::fs::read_dir(&temporary).unwrap().count(),
            0,
            "{executor:?}: the scratch directory is removed at the run's end"
        );
    }
    // A reader that goes away after the first line ends the run at the next (exit 141, slice
    // WS-K7), and the scratch directory goes with it: 20 seeds a test keep the run busy long
    // after the first line, so the next one meets the closed pipe.
    let mut child = common::manytalk_command()
        .args([
            "test",
            "--image",
            image.to_str().unwrap(),
            "--filter",
            "SystemDataTest",
            "--seeds",
            "1..20",
        ])
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .stdout(Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the manytalk binary runs");
    let mut first = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(child.stdout.take().unwrap()),
        &mut first,
    )
    .unwrap();
    assert!(first.contains("SystemDataTest>>"), "{first}");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(141), "{status:?}");
    assert_eq!(
        std::fs::read_dir(&temporary).unwrap().count(),
        0,
        "the scratch directory is removed when a closed reader ends the run"
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// The probe project of the next tests (slice WS-K77): test classes run in name order, each test
/// leaving what the runner must keep from the next, or checking that nothing of an earlier one
/// lives or failed — a process named `probeLeftover`, an active turn of the actor `probeSpinner`,
/// a class bound, a turn's own Task, a turn that spins beside a test's step budget, a grandchild
/// whose creator settled, and since slice WS-K79 a thousand turns queued behind an init turn that
/// outlasts its test.
const PROBE_FILES: [(&str, &str); 11] = [
    (
        "project.st",
        r#"Project { #name : 'Probe', #sources : 'st' }
"#,
    ),
    (
        "st/Probe/package.st",
        r#""The test runner's leftover probes (slice WS-K77)."
Package { #name : #Probe, #requires : [ #SUnit, #System, #'Kernel-Actors', #'Kernel-Concurrency', #'Kernel-Processes', #'Kernel-Objects', #'Kernel-Structured' ] }
"#,
    ),
    (
        "st/Probe/ProbeSpinner.class.st",
        r#""An actor whose spin turn never ends."
Class {
	#name : #ProbeSpinner,
	#superclass : #IdentityObject,
	#category : 'Probe'
}

{ #category : #turns }
ProbeSpinner >> spin [
	[ true ] whileTrue
]
"#,
    ),
    (
        "st/Probe/ProbeLateSpinner.class.st",
        r#""An actor whose turns wait for the next tests: its init turn lasts until a process named probeFirstReleaser exists, its hold turn until one named probeReleaser does; its tick turns do nothing, and its spin turn never ends."
Class {
	#name : #ProbeLateSpinner,
	#superclass : #IdentityObject,
	#category : 'Probe'
}

{ #category : #waiting }
ProbeLateSpinner class >> awaitProcessNamed: aString [
	[ RuntimeDiagnostics processes anySatisfy: [ :each | (each at: 2) = aString ] ] whileFalse: [ Processor yield ]
]

{ #category : #'instance creation' }
ProbeLateSpinner class >> newActorBehaviour: arguments [
	self awaitProcessNamed: 'probeFirstReleaser'.
	^ self new
]

{ #category : #turns }
ProbeLateSpinner >> hold [
	self class awaitProcessNamed: 'probeReleaser'
]

{ #category : #turns }
ProbeLateSpinner >> tick [
	^ self
]

{ #category : #turns }
ProbeLateSpinner >> spin [
	[ true ] whileTrue
]
"#,
    ),
    (
        "st/Probe/QueuedTurnProbeTest.class.st",
        r#""A passing test ends while its actor's init turn runs, the turns of the messages it sent queued behind it — a thousand of them; the next test passes once the init turn has ended, the hold turn active and the rest still queued; the last waits for all of them to end, the spin turn never does: a knock-on."
Class {
	#name : #QueuedTurnProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #helpers }
QueuedTurnProbeTest >> lateSpinnerRowSatisfies: aBlock [
	^ RuntimeDiagnostics actors anySatisfy: [ :each | (each at: 1) = 'probeLateSpinner' and: [ aBlock value: each ] ]
]

{ #category : #tests }
QueuedTurnProbeTest >> test1PassesLeavingTurnsQueuedBehindItsInitTurn [
	| spinner |
	spinner := (Actor spawn: ProbeLateSpinner with: (ActorSpec named: 'probeLateSpinner')) reference.
	spinner send: #hold.
	1 to: 1000 do: [ :k | spinner send: #tick ].
	spinner send: #spin
]

{ #category : #tests }
QueuedTurnProbeTest >> test2PassesOnceTheInitTurnHasEnded [
	"Releases the init turn and passes once it has ended (at once without the actor): the hold turn is active, the others still queued."
	Processor activeProcess name: 'probeFirstReleaser'.
	[ self lateSpinnerRowSatisfies: [ :row | (row at: 7) = 0 ] ] whileTrue: [ Processor yield ]
]

{ #category : #tests }
QueuedTurnProbeTest >> test3AwaitsTheEndOfTheQueuedTurns [
	"Releases the hold turn: the ticks run, the spin turn starts and never ends, and this run ends at its limit beside it."
	Processor activeProcess name: 'probeReleaser'.
	[ self lateSpinnerRowSatisfies: [ :row | (row at: 3) notNil or: [ (row at: 4) > 0 ] ] ] whileTrue: [ Processor yield ]
]
"#,
    ),
    (
        "st/Probe/ProbeWorker.class.st",
        r#""An actor whose work turn awaits a child Task."
Class {
	#name : #ProbeWorker,
	#superclass : #IdentityObject,
	#category : 'Probe'
}

{ #category : #turns }
ProbeWorker >> work [
	^ (Task execute: [ | var n | Processor activeProcess name: 'probeWorkerTask'. n := 0. 1 to: 200000 do: [ :k | n := n + 1 ]. n ]) value
]
"#,
    ),
    (
        "st/Probe/LeftoverProbeTest.class.st",
        r#""What one test leaves, and the next finding none of it."
Class {
	#name : #LeftoverProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #helpers }
LeftoverProbeTest >> deny: aBlock unlessFresh: aString [
	self deny: aBlock value description: aString
]

{ #category : #helpers }
LeftoverProbeTest >> leftoverIs: aSymbol [
	^ RuntimeDiagnostics processes anySatisfy: [ :each | (each at: 2) = 'probeLeftover' and: [ (each at: 4) == aSymbol ] ]
]

{ #category : #helpers }
LeftoverProbeTest >> leftoverLives [
	^ #(#runnable #running #waiting) anySatisfy: [ :each | self leftoverIs: each ]
]

{ #category : #helpers }
LeftoverProbeTest >> awaitTheLeftover [
	"Until the child parked at its checkpoint: one cancelled before it ran would never run."
	[ self leftoverIs: #waiting ] whileFalse: [ Processor yield ]
]

{ #category : #helpers }
LeftoverProbeTest >> spinnerTurns [
	^ RuntimeDiagnostics actors anySatisfy: [ :each | (each at: 1) = 'probeSpinner' and: [ (each at: 3) notNil ] ]
]

{ #category : #tests }
LeftoverProbeTest >> test1EndsAtItsLimitBesideAChildIgnoringItsCancellation [
	Task execute: [ Processor activeProcess name: 'probeLeftover'. [ Checkpoint await: #probeNeverReached ] ensure: [ [ true ] whileTrue ] ].
	Checkpoint await: #probeNeverReachedEither
]

{ #category : #tests }
LeftoverProbeTest >> test2FindsNoLeftover [
	self deny: [ self leftoverLives ] unlessFresh: 'a process of test1 lives'
]

{ #category : #tests }
LeftoverProbeTest >> test3PassesLeavingALiveChild [
	Task execute: [ Processor activeProcess name: 'probeLeftover'. Checkpoint await: #probeNeverReached ].
	self awaitTheLeftover
]

{ #category : #tests }
LeftoverProbeTest >> test4FindsNoLeftover [
	self deny: [ self leftoverLives ] unlessFresh: 'a process of test3 lives'
]

{ #category : #tests }
LeftoverProbeTest >> test5PassesLeavingAChildIgnoringItsCancellation [
	Task execute: [ Processor activeProcess name: 'probeLeftover'. [ Checkpoint await: #probeNeverReached ] ensure: [ [ true ] whileTrue ] ].
	self awaitTheLeftover
]

{ #category : #tests }
LeftoverProbeTest >> test6FindsNoLeftover [
	self deny: [ self leftoverLives ] unlessFresh: 'a process of test5 lives'
]

{ #category : #tests }
LeftoverProbeTest >> test7PassesLeavingATurnThatNeverEnds [
	(Actor spawn: ProbeSpinner with: (ActorSpec named: 'probeSpinner')) reference send: #spin
]

{ #category : #tests }
LeftoverProbeTest >> test8AwaitsTheEndOfEverySpinningTurn [
	"Ends at its limit while test7's turn spins: a knock-on, run once more in a fresh session."
	[ self spinnerTurns ] whileTrue: [ Processor yield ]
]
"#,
    ),
    (
        "st/Probe/KnockOnProbeTest.class.st",
        r#""A passing test binds a class (a SystemChangeNotifier turn follows); the next test's assertion fails because the class is there: its own failure, never a knock-on."
Class {
	#name : #KnockOnProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #tests }
KnockOnProbeTest >> test1BindsAClass [
	| class |
	class := Behavior primDefine: { #name -> #ProbeLeakedClass. #superclass -> #IdentityObject. #category -> #Probe }.
	class privateSealDefined.
	class primBind
]

{ #category : #tests }
KnockOnProbeTest >> test2FindsNoLeakedClass [
	self deny: (Smalltalk includesKey: #ProbeLeakedClass) description: 'test1 leaked its class'
]
"#,
    ),
    (
        "st/Probe/HalfTurnProbeTest.class.st",
        r#""A passing test leaves an actor's turn awaiting a Task the turn began; the next test finds the turn ended without a failure: the runner never cancels what a turn began."
Class {
	#name : #HalfTurnProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #helpers }
HalfTurnProbeTest >> workerRecord [
	^ RuntimeDiagnostics actors detect: [ :each | (each at: 1) = 'probeWorker' ] ifNone: [ nil ]
]

{ #category : #helpers }
HalfTurnProbeTest >> workerTurnEnded [
	| record |
	record := self workerRecord.
	^ record notNil and: [ (record at: 3) isNil and: [ (record at: 7) >= 1 ] ]
]

{ #category : #tests }
HalfTurnProbeTest >> test1LeavesAWorkingTurn [
	"Ends once it sees the turn's Task run; or once the turn has ended, when the Task ran to its end before this process looked (a busy machine under the parallel executor)."
	(Actor spawn: ProbeWorker with: (ActorSpec named: 'probeWorker')) reference send: #work.
	[ (RuntimeDiagnostics processes anySatisfy: [ :each | (each at: 2) = 'probeWorkerTask' and: [ (each at: 4) ~~ #terminal ] ]) or: [ self workerTurnEnded ] ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
HalfTurnProbeTest >> test2TheTurnDidNotFail [
	| var record |
	record := self workerRecord.
	self assert: record notNil description: 'no worker'.
	[ (record := self workerRecord) notNil and: [ (record at: 3) notNil ] ] whileTrue: [ Processor yield ].
	self assert: (record at: 8) = 0 description: 'the worker turn failed: ', (record at: 8) printString, ' failure(s)'
]
"#,
    ),
    (
        "st/Probe/BudgetProbeTest.class.st",
        r#""A passing test leaves an actor's turn that spins; the next test's work fits its step budget, which counts its own steps, never the turn's."
Class {
	#name : #BudgetProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #tests }
BudgetProbeTest >> test1LeavesASpinningTurn [
	(Actor spawn: ProbeSpinner with: (ActorSpec named: 'budgetSpinner')) reference send: #spin
]

{ #category : #tests }
BudgetProbeTest >> test2WorksWithinItsBudget [
	| var n |
	n := 0.
	1 to: 100000 do: [ :k | n := n + 1 ].
	self assert: n = 100000
]
"#,
    ),
    (
        "st/Probe/OrphanProbeTest.class.st",
        r#""A test whose child begins a grandchild and settles; the next test finds no grandchild."
Class {
	#name : #OrphanProbeTest,
	#superclass : #TestCase,
	#category : 'Probe'
}

{ #category : #helpers }
OrphanProbeTest >> state: aName [
	| row |
	row := RuntimeDiagnostics processes detect: [ :each | (each at: 2) = aName ] ifNone: [ nil ].
	^ row isNil ifTrue: [ #absent ] ifFalse: [ row at: 4 ]
]

{ #category : #helpers }
OrphanProbeTest >> grandchildLives [
	^ #(#runnable #running #waiting) includes: (self state: 'probeGrandchild')
]

{ #category : #tests }
OrphanProbeTest >> test1LeavesAGrandchildOfASettledTask [
	Task execute: [ Processor activeProcess name: 'probeMiddle'. Task execute: [ Processor activeProcess name: 'probeGrandchild'. Checkpoint await: #probeNeverReached ]. #done ].
	[ (self state: 'probeGrandchild') == #waiting and: [ #(#terminal #absent) includes: (self state: 'probeMiddle') ] ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
OrphanProbeTest >> test2FindsNoGrandchild [
	self deny: self grandchildLives description: 'the grandchild of test1 lives'
]

{ #category : #tests }
OrphanProbeTest >> test3LeavesAGrandchildOfAFinishedFuture [
	| f |
	f := [ Processor activeProcess name: 'probeMiddle2'. Task execute: [ Processor activeProcess name: 'probeGrandchild'. Checkpoint await: #probeNeverReached ]. 3 ] future.
	self assert: 3 equals: f value.
	[ (self state: 'probeGrandchild') == #waiting and: [ #(#terminal #absent) includes: (self state: 'probeMiddle2') ] ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
OrphanProbeTest >> test4FindsNoGrandchild [
	self deny: self grandchildLives description: 'the grandchild of test3 lives'
]

{ #category : #tests }
OrphanProbeTest >> test5LeavesATaskOfAScopeFork [
	TaskScope run: [ :scope | scope fork: [ Processor activeProcess name: 'probeFork'. Task execute: [ Processor activeProcess name: 'probeGrandchild'. Checkpoint await: #probeNeverReached ]. 1 ] ].
	[ (self state: 'probeGrandchild') == #waiting ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
OrphanProbeTest >> test6FindsNoGrandchild [
	self deny: self grandchildLives description: 'the grandchild of test5 lives'
]

{ #category : #tests }
OrphanProbeTest >> test7LeavesATaskOfAParallelCallback [
	#(1 2 3 4) parallelCollect: [ :k | k = 1 ifTrue: [ Task execute: [ Processor activeProcess name: 'probeGrandchild'. Checkpoint await: #probeNeverReached ] ]. k ].
	[ (self state: 'probeGrandchild') == #waiting ] whileFalse: [ Processor yield ]
]

{ #category : #tests }
OrphanProbeTest >> test8FindsNoGrandchild [
	self deny: self grandchildLives description: 'the grandchild of test7 lives'
]
"#,
    ),
];

/// Writes the probe project into a temporary directory and builds its image: the project's
/// directory and the image, `None` without a corpus.
fn probe_image(name: &str) -> Option<(PathBuf, PathBuf)> {
    let Some(kernel) = repo_root().join("corpus").canonicalize().ok() else {
        println!("skipped: no corpus directory");
        return None;
    };
    let project = std::env::temp_dir().join(format!("manytalk-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    for (path, contents) in PROBE_FILES {
        let path = project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let built = manytalk(&["build", "--project", p, "--kernel", k]);
    assert!(built.status.success(), "{}", stderr(&built));
    let image = project.join("build/Probe.mtimage");
    Some((project, image))
}

/// The executors the probes run under: the reference one, `--parallel` and `--workers 2`.
const EXECUTORS: [&[&str]; 3] = [&[], &["--parallel"], &["--workers", "2"]];

/// `manytalk test` of the probe image under `executor`, `filter` and `--timeout timeout`, with
/// `env` set: its output, its standard output and a context for assertions.
fn probe_run(
    image: &Path,
    filter: &str,
    timeout: &str,
    executor: &[&str],
    env: &[(&str, &str)],
    extra: &[&str],
) -> (Output, String, String) {
    let output = common::manytalk_command()
        .envs(env.iter().copied())
        .args(
            [
                &[
                    "test",
                    "--image",
                    image.to_str().unwrap(),
                    "--timeout",
                    timeout,
                    "--filter",
                    filter,
                ][..],
                executor,
                extra,
            ]
            .concat(),
        )
        .output()
        .expect("the manytalk binary runs");
    let out = stdout(&output);
    let context = format!("{executor:?}\n{out}\n{}", stderr(&output));
    (output, out, context)
}

/// The line of `test` in `out`.
fn line_of(out: &str, test: &str, context: &str) -> String {
    out.lines()
        .find(|l| l.contains(test))
        .unwrap_or_else(|| panic!("no line of {test}:\n{context}"))
        .to_string()
}

/// Whether the line of a knock-on's rerun names the first run's end at a limit: the time limit of
/// 1 s, or the step budget's cap of every step (`SINCE_CAP`), which a turn spinning beside the test
/// can reach first on a loaded machine (seen under `--workers 2` in slice WS-K79's load run).
fn first_run_at_its_limit(knock: &str) -> bool {
    ["timeout after 1 s (", "step budget exhausted"]
        .iter()
        .any(|end| knock.contains(&format!("; first run ERROR: [seed 1] {end}")))
}

#[test]
fn what_a_test_leaves_never_reaches_the_next() {
    // Slice WS-K77 (the size-sensitivity audit's F19). test1 ends at its limit beside a child
    // whose cancellation never ends (its `ensure:` block loops); test3 passes leaving a child that
    // accepts its cancellation; test5 passes leaving one that does not; test7 passes leaving an
    // actor's turn that never ends, which the runner neither waits for nor cancels (ADR-022 J row
    // 8; D40, question 8). Under either executor test2, test4 and test6 find no process of an
    // earlier test: the leftovers of test1 and test5 ended with their session and the next tests
    // ran in a fresh one, both named in the report; test3's child was cancelled after it passed.
    // test8 waits for every spinning turn to end, so its first run ends at its limit beside
    // test7's turn (the time limit, or the step budget's cap of every step): a knock-on, run once
    // more in a fresh session, where it passes, both runs reported. Before the slice test2, test4,
    // test6 and test8 failed.
    let Some((project, image)) = probe_image("probe-leftovers") else {
        return;
    };
    let results = project.join("results.json");
    let coverage = ["--coverage", "-o", results.to_str().unwrap()];
    for executor in [&["--workers", "2"][..], &[][..]] {
        let (output, out, context) =
            probe_run(&image, "LeftoverProbeTest", "1", executor, &[], &coverage);
        assert_eq!(output.status.code(), Some(1), "{context}");
        let line = |test: &str| line_of(&out, &format!("LeftoverProbeTest>>{test}"), &context);
        // The line shows the message's first line (a deadlock's report may hold several); the
        // results entry holds all of it.
        let first = line("test1");
        assert!(first.contains(" ... ERROR: [seed 1] "), "{first}");
        for test in ["test2", "test3", "test4", "test5", "test6", "test7"] {
            assert!(line(test).ends_with(" ... ok"), "{context}");
        }
        // test7's turn is active when the runner looks, or still queued behind the actor's init
        // turn when test7's process ended first (slice WS-K79): a knock-on beside either, one entry
        // for the actor's turns.
        let spinner_turns = [
            "an active turn of 'probeSpinner' (process ",
            "an active turn and 1 queued turn of 'probeSpinner' (processes ",
        ];
        let knock = line("test8");
        assert!(
            spinner_turns
                .iter()
                .any(|turns| knock.contains(&format!(" ... ok [a knock-on beside {turns}")))
                && knock.contains(
                    ") left by Probe.LeftoverProbeTest>>test7PassesLeavingATurnThatNeverEnds, \
                     rerun in a fresh session; first run ERROR: [seed 1] "
                )
                && first_run_at_its_limit(&knock),
            "{knock}\n{context}"
        );
        assert!(
            out.contains("8 tests: 7 passed, 0 failed, 1 errors"),
            "{context}"
        );
        assert!(out.contains("fresh sessions: 3 — "), "{context}");
        for after in [
            "  after Probe.LeftoverProbeTest>>test1EndsAtItsLimitBesideAChildIgnoringItsCancellation [seed 1]: process ",
            "  after Probe.LeftoverProbeTest>>test5PassesLeavingAChildIgnoringItsCancellation [seed 1]: process ",
        ] {
            assert!(out.contains(after), "{after}\n{context}");
        }
        let knock_after = "  after the first run of \
             Probe.LeftoverProbeTest>>test8AwaitsTheEndOfEverySpinningTurn [seed 1], a knock-on: ";
        assert!(
            spinner_turns
                .iter()
                .any(|turns| out.contains(&format!("{knock_after}{turns}"))),
            "{context}"
        );
        assert!(
            out.contains("knock-ons: 1 test(s) failed while"),
            "{context}"
        );
        assert!(!out.contains("slow at size"), "{context}");
        // The results file: the leftovers, the knock-on's first run beside its rerun's outcome.
        let json = std::fs::read_to_string(&results).unwrap();
        assert!(json.contains("\"leftovers\": 1"), "{json}");
        assert!(
            json.contains("; after seed 1 1 of what it began still lived when cancelled (process ")
                && json.contains(
                    "): the remaining seeds were not run and the next tests ran in a fresh session"
                ),
            "{json}"
        );
        assert!(
            json.contains("\"status\": \"passed\"")
                && json.contains("\"knock_on_of\": \"Probe.LeftoverProbeTest>>test7PassesLeavingATurnThatNeverEnds\"")
                && json.contains("\"knock_on_status\": \"error\""),
            "{json}"
        );
        assert!(!json.contains("limits_scale"), "{json}");
    }
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn turns_queued_behind_an_init_turn_are_a_knock_on_suspect() {
    // Slice WS-K79 (0.8.1's first check after its release, under load: test8 above failed as its
    // own) and its review. A message's turn has its pid from its acceptance on, so a passing test
    // that ends while its actor's init turn runs leaves the turns of the messages it sent queued;
    // the runner kept only the active one, the init turn, which had ended by the next test's
    // limit. test1 leaves that state whatever the load — its actor's init turn lasts until test2's
    // process is there —, with a thousand and two messages queued: a hold, a thousand ticks, a
    // spin. test2 releases the init turn and passes once it has ended: the hold turn is active,
    // the rest queued, and none of them has the pid the runner keys test1's entry by — kept only
    // because an actor's turns are live while one of them is. test3 releases the hold turn; the
    // ticks run, the spin turn starts and spins, and the first run ends at its limit beside it —
    // a knock-on, run once more in a fresh session, where it passes —, under every executor.
    // test1's turns are counted one by one and named as one entry. Before the slice test3 failed
    // as its own.
    let Some((project, image)) = probe_image("probe-queued") else {
        return;
    };
    let results = project.join("results.json");
    let coverage = ["--coverage", "-o", results.to_str().unwrap()];
    for executor in EXECUTORS {
        let (output, out, context) =
            probe_run(&image, "QueuedTurnProbeTest", "1", executor, &[], &coverage);
        assert_eq!(output.status.code(), Some(0), "{context}");
        let line = |test: &str| line_of(&out, &format!("QueuedTurnProbeTest>>{test}"), &context);
        assert!(line("test1").ends_with(" ... ok"), "{context}");
        assert!(line("test2").ends_with(" ... ok"), "{context}");
        let knock = line("test3");
        let turns = "an active turn and 1002 queued turns of 'probeLateSpinner' (processes ";
        assert!(
            knock.contains(&format!(" ... ok [a knock-on beside {turns}"))
                && knock.contains(
                    ") left by Probe.QueuedTurnProbeTest>>\
                     test1PassesLeavingTurnsQueuedBehindItsInitTurn, rerun in a fresh session; \
                     first run ERROR: [seed 1] "
                )
                && first_run_at_its_limit(&knock),
            "{knock}\n{context}"
        );
        assert_eq!(knock.matches("queued turn").count(), 1, "{knock}");
        assert!(
            out.contains("3 tests: 3 passed, 0 failed, 0 errors"),
            "{context}"
        );
        assert!(
            out.contains("knock-ons: 1 test(s) failed while"),
            "{context}"
        );
        assert!(
            out.contains(
                "leftover turns: 1003 actor turn(s) outlived the seed of their test, 1003 of them \
                 of actors the test spawned, after 1 test(s)"
            ),
            "{context}"
        );
        assert!(
            out.len() < 20_000,
            "{} bytes of output\n{context}",
            out.len()
        );
        let json = std::fs::read_to_string(&results).unwrap();
        assert!(
            json.contains("\"leftover_turns\": 1003")
                && json.contains(&format!(
                    "\"knock_on_of\": \"Probe.QueuedTurnProbeTest>>\
                     test1PassesLeavingTurnsQueuedBehindItsInitTurn\", \"knock_on_process\": \
                     \"{turns}"
                )),
            "{json}"
        );
    }
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_failure_beside_what_an_earlier_test_left_is_the_tests_own() {
    // Slice WS-K77, the review of a7ea1b0d: test1 passes binding a class, which leaves a
    // `SystemChangeNotifier` turn; test2's assertion fails because the class is there. An
    // assertion names no leftover and ends at no limit, so it is test2's own failure, never a
    // knock-on run again in a fresh session (where it would pass), under every executor; a soak
    // keeps every failing seed.
    let Some((project, image)) = probe_image("probe-knock") else {
        return;
    };
    let results = project.join("results.json");
    for executor in EXECUTORS {
        let soak = [
            "--seeds",
            "1..2",
            "--coverage",
            "-o",
            results.to_str().unwrap(),
        ];
        for seeds in [&[][..], &soak[..]] {
            let (output, out, context) =
                probe_run(&image, "KnockOnProbeTest", "10", executor, &[], seeds);
            assert_eq!(output.status.code(), Some(1), "{context}");
            assert!(
                line_of(&out, "test1BindsAClass", &context).contains(" ... ok"),
                "{context}"
            );
            let failed = line_of(&out, "test2FindsNoLeakedClass", &context);
            assert!(
                failed.contains(" ... FAIL: [seed 1] test1 leaked its class"),
                "{context}"
            );
            assert!(
                out.contains("2 tests: 1 passed, 1 failed, 0 errors"),
                "{context}"
            );
            assert!(!out.contains("knock-on"), "{context}");
        }
        let json = std::fs::read_to_string(&results).unwrap();
        assert!(json.contains("\"failed_seeds\": [1, 2]"), "{json}");
    }
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn what_an_actors_turn_began_is_never_cancelled() {
    // Slice WS-K77, the review of a7ea1b0d: test1 passes leaving an actor's turn that awaits a
    // Task the turn began. The runner cancels only what the test's process began (its creator
    // chain), so the turn completes and test2 finds no failure of it, under every executor.
    // Cancelling every child begun after the test made the turn fail (`ProducerCancelled`).
    // test1 also ends once the turn has ended: under the parallel executor on a busy machine the
    // Task can run to its end before test1 looks, and test1 waited for it to its time limit
    // (0.8.1's release gate).
    let Some((project, image)) = probe_image("probe-turn") else {
        return;
    };
    for executor in EXECUTORS {
        let (output, out, context) =
            probe_run(&image, "HalfTurnProbeTest", "30", executor, &[], &[]);
        assert_eq!(output.status.code(), Some(0), "{context}");
        assert!(
            out.contains("2 tests: 2 passed, 0 failed, 0 errors"),
            "{context}"
        );
        assert!(
            !out.contains("fresh sessions") && !out.contains("knock-on"),
            "{context}"
        );
    }
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_tests_step_budget_counts_none_of_an_earlier_tests_steps() {
    // Slice WS-K77, the review of a7ea1b0d: test1 passes leaving an actor's turn that spins
    // (never cancelled: D40); test2's own work takes about 1.35 million steps, its budget 2
    // million (`MANYTALK_TEST_STEP_BUDGET`). Under the reference executor the turn takes about as
    // many steps beside it; a budget counting every step ends test2's first run, a knock-on, where
    // a budget counting its own passes it at once.
    let Some((project, image)) = probe_image("probe-budget") else {
        return;
    };
    let (output, out, context) = probe_run(
        &image,
        "BudgetProbeTest",
        "60",
        &[],
        &[("MANYTALK_TEST_STEP_BUDGET", "2000000")],
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{context}");
    assert!(
        stderr(&output).contains(
            "MANYTALK_TEST_STEP_BUDGET=2000000: the step budget at scale 1 is 2000000 steps"
        ),
        "the knob is never silent:\n{context}"
    );
    assert!(
        line_of(&out, "test2WorksWithinItsBudget", &context).ends_with(" ... ok"),
        "{context}"
    );
    assert!(!out.contains("knock-on"), "{context}");
    // The knob's floor: alone, a budget below test2's own steps ends it.
    let (output, out, context) = probe_run(
        &image,
        "BudgetProbeTest>>test2",
        "60",
        &[],
        &[("MANYTALK_TEST_STEP_BUDGET", "1000000")],
        &[],
    );
    assert_eq!(output.status.code(), Some(1), "{context}");
    assert!(
        out.contains(" ... ERROR: [seed 1] step budget exhausted"),
        "{context}"
    );
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn what_a_test_began_is_cancelled_however_many_creators_settled() {
    // Slice WS-K77, the review of 669bff7e: test1 begins a Task that begins a grandchild and
    // settles; test3 a grandchild inside a completed `future`; test5 one inside a scope's fork;
    // test7 a Task inside a `parallelCollect:` callback, whose invocation a driver materialises
    // with a pid-0 anchor as creator (the review of 2ff8068d). Each grandchild's record carries
    // the test's process as its origin (`Process::origin`, copied at creation; an invocation
    // takes its operation's, recorded at admission), so the runner cancels it after its test
    // passed, its creator's record freed or not, and test2, test4, test6 and test8 find none,
    // under every executor. A walk of the live records' creators missed the first three.
    let Some((project, image)) = probe_image("probe-orphan") else {
        return;
    };
    for executor in EXECUTORS {
        let (output, out, context) = probe_run(&image, "OrphanProbeTest", "10", executor, &[], &[]);
        assert_eq!(output.status.code(), Some(0), "{context}");
        assert!(
            out.contains("8 tests: 8 passed, 0 failed, 0 errors"),
            "{context}"
        );
        assert!(
            !out.contains("fresh sessions") && !out.contains("knock-on"),
            "{context}"
        );
    }
    let _ = std::fs::remove_dir_all(&project);
}

/// The probe project of `--jobs` (slice WS-K86): four test classes — passing tests, one writing
/// to the Transcript, a failure, a skip, and a test that declares `<runsAlone>`.
const JOBS_FILES: [(&str, &str); 6] = [
    (
        "project.st",
        r#"Project { #name : 'JobsProbe', #sources : 'st' }
"#,
    ),
    (
        "st/JobsProbe/package.st",
        r#""The probes of manytalk test --jobs (slice WS-K86)."
Package { #name : #JobsProbe, #requires : [ #SUnit, #System ] }
"#,
    ),
    (
        "st/JobsProbe/JobsProbeATest.class.st",
        r#""Passing tests, one of them writing to the Transcript."
Class {
	#name : #JobsProbeATest,
	#superclass : #TestCase,
	#category : 'JobsProbe'
}

{ #category : #tests }
JobsProbeATest >> testOne [
	self assert: 3 + 4 equals: 7
]

{ #category : #tests }
JobsProbeATest >> testTranscript [
	Transcript show: 'jobs probe A'; cr
]

{ #category : #tests }
JobsProbeATest >> testTwo [
	self assert: 'ab' , 'c' equals: 'abc'
]
"#,
    ),
    (
        "st/JobsProbe/JobsProbeBTest.class.st",
        r#""A failure, a skip and a pass."
Class {
	#name : #JobsProbeBTest,
	#superclass : #TestCase,
	#category : 'JobsProbe'
}

{ #category : #tests }
JobsProbeBTest >> testFails [
	self assert: false description: 'the probe fails'
]

{ #category : #tests }
JobsProbeBTest >> testPasses [
	self assert: true
]

{ #category : #tests }
JobsProbeBTest >> testSkips [
	self skip: 'the probe skips'
]
"#,
    ),
    (
        "st/JobsProbe/JobsProbeCTest.class.st",
        r#""A test that runs alone under --jobs, and one that does not."
Class {
	#name : #JobsProbeCTest,
	#superclass : #TestCase,
	#category : 'JobsProbe'
}

{ #category : #tests }
JobsProbeCTest >> testAlone [
	<runsAlone>
	self assert: 1 equals: 1
]

{ #category : #tests }
JobsProbeCTest >> testBeside [
	self assert: 2 equals: 2
]
"#,
    ),
    (
        "st/JobsProbe/JobsProbeDTest.class.st",
        r#""Passing tests."
Class {
	#name : #JobsProbeDTest,
	#superclass : #TestCase,
	#category : 'JobsProbe'
}

{ #category : #tests }
JobsProbeDTest >> testD1 [
	self assert: #(1 2) size equals: 2
]

{ #category : #tests }
JobsProbeDTest >> testD2 [
	self deny: nil notNil
]
"#,
    ),
];

/// Writes the `--jobs` probe project into a temporary directory and builds its image: the
/// project's directory, the kernel's and the image, `None` without a corpus.
fn jobs_image(name: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    project_image(name, &JOBS_FILES, "JobsProbe")
}

/// The same for the project named `named` whose files are `files`.
fn project_image(
    name: &str,
    files: &[(&str, &str)],
    named: &str,
) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let Some(kernel) = repo_root().join("corpus").canonicalize().ok() else {
        println!("skipped: no corpus directory");
        return None;
    };
    let project = std::env::temp_dir().join(format!("manytalk-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    for (path, contents) in files {
        let path = project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let built = manytalk(&["build", "--project", p, "--kernel", k]);
    assert!(built.status.success(), "{}", stderr(&built));
    let image = project.join(format!("build/{named}.mtimage"));
    Some((project, kernel, image))
}

/// The lines of the tests in `out`, sorted.
fn test_lines(out: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = out.lines().filter(|l| l.contains(">>test")).collect();
    lines.sort_unstable();
    lines
}

/// A results file's entries without their `duration_ms`.
fn entries(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .filter(|l| l.trim_start().starts_with("{\"test\""))
        .map(|l| {
            let start = l.find(", \"duration_ms\"").unwrap();
            // The duration is the entry's last field: to its closing brace, whether a comma
            // follows the entry or, the file's last, none does (the last test's milliseconds
            // leaked into the comparison when the two runs took different times).
            let end = l[start + 2..]
                .find(", ")
                .map_or_else(|| l.rfind('}').unwrap(), |e| start + 2 + e);
            format!("{}{}", &l[..start], &l[end..])
        })
        .collect()
}

#[test]
fn jobs_run_the_selection_in_sessions_side_by_side_as_one_job_does() {
    // Slice WS-K86: `--jobs 3` runs the probe's tests in three sessions side by side, the test
    // that declares `<runsAlone>` first in the process started; its lines, summary counts,
    // transcript, results entries (in name order) and exit status are those of one job, and the
    // summary adds the sessions. Without timings the tests are dealt out; the results file `-o`
    // names, or `--timings`, plans the next run.
    let Some((project, kernel, image)) = jobs_image("jobs") else {
        return;
    };
    let one = project.join("one.json");
    let three = project.join("three.json");
    let run = |extra: &[&str]| {
        manytalk(
            &[
                &[
                    "test",
                    "--image",
                    image.to_str().unwrap(),
                    "--filter",
                    "JobsProbe",
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let single = run(&["--coverage", "-o", one.to_str().unwrap()]);
    let side = run(&["--jobs", "3", "--coverage", "-o", three.to_str().unwrap()]);
    let (out1, out3) = (stdout(&single), stdout(&side));
    let context = format!("{out1}\n{}\n{out3}\n{}", stderr(&single), stderr(&side));
    assert_eq!(single.status.code(), Some(1), "{context}");
    assert_eq!(side.status.code(), Some(1), "{context}");
    assert_eq!(test_lines(&out1), test_lines(&out3), "{context}");
    assert!(
        out3.contains("JobsProbe.JobsProbeBTest>>testFails ... FAIL: [seed 1] the probe fails"),
        "{context}"
    );
    assert!(
        out3.contains("JobsProbe.JobsProbeBTest>>testSkips ... skipped: the probe skips"),
        "{context}"
    );
    let counts = "10 tests: 8 passed, 1 failed, 0 errors, 1 skipped";
    assert!(out1.contains(counts) && out3.contains(counts), "{context}");
    assert!(
        out3.contains(", --jobs 3: 1 alone, then 3 sessions side by side)"),
        "{context}"
    );
    assert!(!out1.contains("--jobs"), "{context}");
    // The test that runs alone runs first, before any session beside it began.
    let first = out3.lines().find(|l| l.contains(">>test")).unwrap();
    assert!(
        first.starts_with("JobsProbe.JobsProbeCTest>>testAlone ... ok"),
        "{context}"
    );
    assert!(out3.contains("transcript:\njobs probe A"), "{context}");
    assert!(
        stderr(&side).contains("1 test(s) alone first, then 9 in 3 session(s) side by side, dealt"),
        "{context}"
    );
    assert_eq!(entries(&one), entries(&three), "{context}");
    assert_eq!(entries(&one).len(), 10);
    // The file of the last run plans the next one: `-o`'s, or `--timings`'.
    let again = run(&["--jobs", "3", "--coverage", "-o", three.to_str().unwrap()]);
    assert!(
        stderr(&again).contains(&format!("planned from {}", three.display())),
        "{}",
        stderr(&again)
    );
    // More sessions than the machine's cap (the review of 70773fe4) runs the cap's, two for each
    // hardware thread: as many as the tests beside from five threads on, and fewer below.
    let many = run(&["--jobs", "1024"]);
    assert_eq!(many.status.code(), Some(1));
    let cap = 2 * std::thread::available_parallelism().map_or(1, usize::from);
    let sessions = cap.min(9);
    assert!(
        stderr(&many).contains(&format!("--jobs 1024: at most {cap} sessions"))
            && stderr(&many).contains(&format!("then 9 in {sessions} session(s) side by side")),
        "{}",
        stderr(&many)
    );
    assert_eq!(test_lines(&stdout(&many)), test_lines(&out1));
    let timed = run(&["--jobs", "2", "--timings", one.to_str().unwrap()]);
    assert_eq!(timed.status.code(), Some(1));
    assert!(
        stderr(&timed).contains(&format!("planned from {}", one.display())),
        "{}",
        stderr(&timed)
    );
    assert_eq!(test_lines(&stdout(&timed)), test_lines(&out1));
    // An explicit file that cannot be read ends the run before any test; `--timings` without
    // `--jobs` above 1, or a job count out of range, is a usage error.
    let missing = project.join("missing.json");
    let unread = run(&["--jobs", "2", "--timings", missing.to_str().unwrap()]);
    assert_eq!(unread.status.code(), Some(1));
    assert!(stderr(&unread).contains("--timings"), "{}", stderr(&unread));
    assert!(!stdout(&unread).contains(">>test"), "{}", stdout(&unread));
    for usage in [
        &["--timings", one.to_str().unwrap()][..],
        &["--jobs", "1", "--timings", one.to_str().unwrap()],
        &["--jobs", "0"],
        &["--jobs", "1025"],
    ] {
        let output = run(usage);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{usage:?}: {}",
            stderr(&output)
        );
    }
    // Under a project the process started builds the image; the sessions open it.
    let (p, k) = (project.to_str().unwrap(), kernel.to_str().unwrap());
    let built = manytalk(&[
        "test",
        "--project",
        p,
        "--kernel",
        k,
        "--filter",
        "JobsProbeA",
        "--jobs",
        "2",
    ]);
    assert_eq!(built.status.code(), Some(0), "{}", stderr(&built));
    assert!(
        stdout(&built).contains("3 tests: 3 passed, 0 failed, 0 errors, 0 skipped"),
        "{}",
        stdout(&built)
    );
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_session_that_ends_early_ends_the_run_with_its_status() {
    // Slice WS-K86: a session of `--jobs` that ends before it reported its share — here the debug
    // knob `MANYTALK_TEST_SHARD_ABORT` aborts the second after its first test — is named with the
    // tests it did not report; the others run to their end, and the run ends with the session's
    // status (a signal's as a shell reports it) and writes no results file. A process started as
    // a session without a parent's start line refuses to run.
    if !cfg!(debug_assertions) {
        println!("skipped: the knob is a debug build's");
        return;
    }
    let Some((project, _, image)) = jobs_image("jobs-abort") else {
        return;
    };
    let results = project.join("results.json");
    let output = common::manytalk_command()
        .env("MANYTALK_TEST_SHARD_ABORT", "2")
        .args([
            "test",
            "--image",
            image.to_str().unwrap(),
            "--filter",
            "JobsProbe",
            "--jobs",
            "2",
            "--coverage",
            "-o",
            results.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let out = stdout(&output);
    let context = format!("{out}\n{}", stderr(&output));
    if cfg!(unix) {
        assert_eq!(output.status.code(), Some(134), "{context}");
        assert!(
            out.contains("--jobs: session 2 ended with signal 6"),
            "{context}"
        );
    } else {
        assert!(!output.status.success(), "{context}");
        assert!(
            out.contains("--jobs: session 2 ended with exit status"),
            "{context}"
        );
    }
    // The nine tests beside the one that runs alone are dealt out in name order: share 2 holds
    // A>>testTranscript, B>>testFails, B>>testSkips and D>>testD1, and reported the first.
    assert!(
        out.contains(
            "before it reported 3 of its 4 tests: JobsProbe.JobsProbeBTest>>testFails, \
             JobsProbe.JobsProbeBTest>>testSkips, JobsProbe.JobsProbeDTest>>testD1; no results \
             file was written"
        ),
        "{context}"
    );
    assert!(
        out.contains("JobsProbe.JobsProbeATest>>testTranscript ... ok"),
        "{context}"
    );
    assert!(!results.exists(), "{context}");
    // The first session's tests all reported.
    for test in [
        "ATest>>testOne",
        "ATest>>testTwo",
        "BTest>>testPasses",
        "CTest>>testBeside",
    ] {
        assert!(
            out.contains(&format!("JobsProbe.JobsProbe{test} ... ok")),
            "{context}"
        );
    }
    let orphan = common::manytalk_command()
        .env("MANYTALK_TEST_SHARD", "1")
        .args(["test", "--image", image.to_str().unwrap()])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(orphan.status.code(), Some(1));
    assert!(
        stderr(&orphan).contains("no start line"),
        "{}",
        stderr(&orphan)
    );
    // A session whose image holds another class at a test's class index — the image replaced
    // since the run selected its tests — runs none of them (the review of 70773fe4).
    let mut child = common::manytalk_command()
        .env("MANYTALK_TEST_SHARD", "1")
        .args(["test", "--image", image.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = format!(
        "{{\"image\": {:?}, \"tests\": [{{\"class\": 1, \"class_name\": \"JobsProbe.NoSuchTest\", \
         \"selector\": \"testOne\", \"name\": \"JobsProbe.NoSuchTest>>testOne\"}}]}}\n",
        image.to_str().unwrap()
    );
    let mut input = child.stdin.take().unwrap();
    std::io::Write::write_all(&mut input, start.as_bytes()).unwrap();
    // Held open until the session ended, as a parent holds it.
    let replaced = child.wait_with_output().unwrap();
    drop(input);
    assert_eq!(replaced.status.code(), Some(1));
    let text = stderr(&replaced);
    assert!(
        text.contains("is not the image the run selected its tests in")
            && text.contains("where the run selected JobsProbe.NoSuchTest")
            && text.contains("none of this session's tests ran"),
        "{text}"
    );
    assert!(stdout(&replaced).is_empty(), "{}", stdout(&replaced));
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn what_a_test_leaves_is_reported_from_a_session_side_by_side() {
    // Slice WS-K86: the leftover probes of slice WS-K77 in one of two sessions side by side. The
    // timings name LeftoverProbeTest's tests at a millisecond each, so OrphanProbeTest's count
    // their median: each class is 8 ms of 16, at most the fair share of two sessions, so each stays
    // whole in a session of its own, and LeftoverProbeTest's runs the class in name order as one
    // job does: its fresh sessions, its knock-on and the line of test8's rerun reach the run's
    // report.
    let Some((project, image)) = probe_image("probe-jobs") else {
        return;
    };
    let names = [
        "test1EndsAtItsLimitBesideAChildIgnoringItsCancellation",
        "test2FindsNoLeftover",
        "test3PassesLeavingALiveChild",
        "test4FindsNoLeftover",
        "test5PassesLeavingAChildIgnoringItsCancellation",
        "test6FindsNoLeftover",
        "test7PassesLeavingATurnThatNeverEnds",
        "test8AwaitsTheEndOfEverySpinningTurn",
    ];
    let entries: Vec<String> = names
        .iter()
        .map(|name| {
            format!("{{\"test\": \"Probe.LeftoverProbeTest>>{name}\", \"duration_ms\": 1}}")
        })
        .collect();
    let timings = project.join("timings.json");
    std::fs::write(
        &timings,
        format!("{{\"results\": [{}]}}", entries.join(", ")),
    )
    .unwrap();
    let (output, out, context) = probe_run(
        &image,
        "LeftoverProbeTest",
        "1",
        &[],
        &[],
        &[
            "--filter",
            "OrphanProbeTest",
            "--jobs",
            "2",
            "--timings",
            timings.to_str().unwrap(),
        ],
    );
    assert_eq!(output.status.code(), Some(1), "{context}");
    assert!(
        out.contains("16 tests: 15 passed, 0 failed, 1 errors"),
        "{context}"
    );
    assert!(out.contains("fresh sessions: 3 — "), "{context}");
    assert!(
        out.contains("knock-ons: 1 test(s) failed while"),
        "{context}"
    );
    let knock = line_of(
        &out,
        "LeftoverProbeTest>>test8AwaitsTheEndOfEverySpinningTurn",
        &context,
    );
    assert!(
        knock.contains(" ... ok [a knock-on beside ") && first_run_at_its_limit(&knock),
        "{knock}\n{context}"
    );
    let _ = std::fs::remove_dir_all(&project);
}

/// A project whose tests' children fail (decision D245).
const CHILDREN_FILES: &[(&str, &str)] = &[
    (
        "project.st",
        r#"Project { #name : 'ChildrenProbe', #sources : 'st' }
"#,
    ),
    (
        "st/ChildrenProbe/package.st",
        r#""The children probe of manytalk test's tests."
Package { #name : #ChildrenProbe, #requires : [ #SUnit, #System ] }
"#,
    ),
    (
        "st/ChildrenProbe/ChildrenProbeTest.class.st",
        r#""Tests whose children fail. One that must have begun when another fails says so at a checkpoint."
Class {
	#name : #ChildrenProbeTest,
	#superclass : #TestCase,
	#category : 'ChildrenProbe'
}

{ #category : #children }
ChildrenProbeTest class >> beginAt: aSymbol cleaningUp: aBlock [
	"Wait to be cancelled, and evaluate aBlock then."
	[ Checkpoint reach: aSymbol.
	  [ true ] whileTrue: [ Processor yield ] ] ensure: aBlock
]

{ #category : #running }
ChildrenProbeTest >> tearDown [
	self selector == #testAnErrorBeforeAnAssertion ifTrue: [ self fail: 'the tearDown' ].
	self selector == #testAnErrorBeforeASkip ifTrue: [ self skip: 'the tearDown' ]
]

{ #category : #tests }
ChildrenProbeTest >> testAnErrorBeforeAnAssertion [
	#() first
]

{ #category : #tests }
ChildrenProbeTest >> testAnErrorBeforeASkip [
	Error signal: 'the test'
]

{ #category : #tests }
ChildrenProbeTest >> testASkipAfterAHandledAssertion [
	[ TaskScope run: [ :scope | self fail: 'handled' ] ] on: ScopeFailure do: [ :e | e return: nil ].
	self skip: 'later'
]

{ #category : #tests }
ChildrenProbeTest >> testABodyBesideAnError [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ tests beginAt: #body cleaningUp: [ Error signal: 'the cleanup' ] ].
		Checkpoint await: #body.
		self assert: false description: 'the body' ]
]

{ #category : #tests }
ChildrenProbeTest >> testACallback [
	| tests |
	tests := self class.
	#(1 2) parallelCollect: [ :each | tests new assert: 1 equals: each ]
]

{ #category : #tests }
ChildrenProbeTest >> testAFork [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ tests beginAt: #fork cleaningUp: [ ] ].
		scope fork: [ Checkpoint await: #fork. tests new assert: 3 equals: 4 ].
		scope join ]
]

{ #category : #tests }
ChildrenProbeTest >> testAForkBesideAnError [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ tests beginAt: #beside cleaningUp: [ Error signal: 'the cleanup' ] ].
		scope fork: [ Checkpoint await: #beside. tests new fail: 'the fork' ].
		scope join ]
]

{ #category : #tests }
ChildrenProbeTest >> testAFuture [
	| tests |
	tests := self class.
	[ tests new fail: 'the future' ] future value
]

{ #category : #tests }
ChildrenProbeTest >> testANestedScope [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner | inner fork: [ tests new fail: 'the inner fork' ] ] ] ]
]

{ #category : #tests }
ChildrenProbeTest >> testAnInnerBody [
	| tests |
	tests := self class.
	[ TaskScope run: [ :outer | TaskScope run: [ :inner | tests new fail: 'the inner body' ] ] ] future value
]

{ #category : #tests }
ChildrenProbeTest >> testASkip [
	| tests |
	tests := self class.
	TaskScope run: [ :scope | scope fork: [ tests new skip: 'not here' ] ]
]

{ #category : #tests }
ChildrenProbeTest >> testATransaction [
	| tests |
	tests := self class.
	Transaction atomic: [ #(1 2) parallelCollect: [ :each | each = 2 ifTrue: [ tests new fail: 'the callback' ] ] ]
]
"#,
    ),
];

#[test]
fn a_failed_assertion_in_a_child_is_a_failure_of_the_test() {
    // Decision D245: the test case tells what a combined failure says of the test, and the runner
    // shows it, under the reference executor and the parallel one, with compiled code and without:
    // the outcome, and a text that names the child, in the line as in the results file.
    let Some((project, _, image)) = project_image("children", CHILDREN_FILES, "ChildrenProbe")
    else {
        return;
    };
    let expected = [
        (
            "testABodyBesideAnError",
            "ERROR: [seed 1] Unhandled ScopeFailure: the task scope failed: TestFailure; \
             in child 1: Error: the cleanup; failed assertion: the body",
        ),
        (
            "testACallback",
            "FAIL: [seed 1] in child 2 of the parallel collection: Expected 1 but was 2",
        ),
        (
            "testAFork",
            "FAIL: [seed 1] in child 2: Expected 3 but was 4",
        ),
        (
            "testAForkBesideAnError",
            "ERROR: [seed 1] Unhandled ScopeFailure: the task scope failed: 2 child failure(s), \
             0 operation failure(s); in child 1: Error: the cleanup; in child 2: failed \
             assertion: the fork",
        ),
        ("testAFuture", "FAIL: [seed 1] the future"),
        (
            "testANestedScope",
            "FAIL: [seed 1] in child 1, in its task scope: the inner fork",
        ),
        ("testASkip", "skipped: in child 1: not here"),
        ("testASkipAfterAHandledAssertion", "skipped: later"),
        (
            "testAnErrorBeforeASkip",
            "ERROR: [seed 1] Unhandled Error: Error: the test; in tearDown: skipped: the tearDown",
        ),
        (
            "testAnInnerBody",
            "FAIL: [seed 1] in a task scope, in its task scope: the inner body",
        ),
        (
            "testATransaction",
            "FAIL: [seed 1] in a parallel collection: the callback",
        ),
    ];
    let results = project.join("results.json");
    for mode in [
        &[][..],
        &["--parallel", "--jit", "on"],
        &["--parallel", "--jit", "off"],
    ] {
        let output = manytalk(
            &[
                &[
                    "test",
                    "--image",
                    image.to_str().unwrap(),
                    "--filter",
                    "ChildrenProbe",
                    "--coverage",
                    "-o",
                    results.to_str().unwrap(),
                ][..],
                mode,
            ]
            .concat(),
        );
        let out = stdout(&output);
        let context = format!("{mode:?}\n{out}\n{}", stderr(&output));
        assert_eq!(output.status.code(), Some(1), "{context}");
        for (test, line) in expected {
            let line = format!("ChildrenProbe.ChildrenProbeTest>>{test} ... {line}");
            assert!(
                out.lines().any(|l| l == line),
                "no line {line}\nin {context}"
            );
        }
        assert!(
            out.contains("12 tests: 0 passed, 6 failed, 4 errors, 2 skipped"),
            "{context}"
        );
        // The text of an error of the kernel's is its own to compute; the line names it all the same.
        assert!(
            out.lines().any(|l| l.starts_with(
                "ChildrenProbe.ChildrenProbeTest>>testAnErrorBeforeAnAssertion ... ERROR: "
            ) && l.ends_with("; in tearDown: failed assertion: the tearDown")),
            "{context}"
        );
        let json = std::fs::read_to_string(&results).unwrap();
        let entry = json
            .lines()
            .find(|l| l.contains("ChildrenProbeTest>>testAFork\""))
            .unwrap_or_else(|| panic!("no entry in {json}"));
        assert!(
            entry.contains("\"status\": \"failed\"")
                && entry.contains("in child 2: Expected 3 but was 4"),
            "{entry}"
        );
    }
    let _ = std::fs::remove_dir_all(project);
}

const ENDLESS_FILES: &[(&str, &str)] = &[
    (
        "project.st",
        r#"Project { #name : 'Endless', #sources : 'st' }
"#,
    ),
    (
        "st/Endless/package.st",
        r#""A test whose operation takes hours."
Package { #name : #Endless, #requires : [ #SUnit, #System, #'Kernel-Actors', #'Kernel-Concurrency', #'Kernel-Objects' ] }
"#,
    ),
    (
        "st/Endless/EndlessTest.class.st",
        r#""A test whose operation takes hours."
Class {
	#name : #EndlessTest,
	#superclass : #TestCase,
	#category : 'Endless'
}

{ #category : #tests }
EndlessTest >> testAProductOfTwoLongIntegers [
	| long |
	long := (1 bitShift: 200000000) - 1.
	self assert: (long * long) even not
]

{ #category : #tests }
EndlessTest >> testInAnotherProcess [
	| long |
	long := (1 bitShift: 200000000) - 1.
	self assert: [ (long * long) even ] future value not
]

{ #category : #tests }
EndlessTest >> testLeavesAnActorAtIt [
	"The test passes, and what its actor does is not cancelled."
	(Actor spawn: EndlessActor) reference send: #multiply.
	Checkpoint await: #multiplies
]
"#,
    ),
    (
        "st/Endless/EndlessActor.class.st",
        r#""An actor whose operation takes hours."
Class {
	#name : #EndlessActor,
	#superclass : #IdentityObject,
	#category : 'Endless'
}

{ #category : #turns }
EndlessActor >> multiply [
	| long |
	long := (1 bitShift: 200000000) - 1.
	Checkpoint reach: #multiplies.
	^ long * long
]
"#,
    ),
];

/// ADR-011 A.2 as amended: a test whose worker doesn't come back from an operation ends with the run, which
/// names it. The worker looks at the limit between two quanta, and a primitive that takes hours has none; and
/// where another worker is in it, the run waits for that one when it replaces the session, or at its end. So
/// another thread watches. It leaves no directory behind, and says that the results file is not there.
#[test]
fn a_test_whose_worker_never_comes_back_ends_the_run() {
    let Some((project, _, image)) = project_image("endless", ENDLESS_FILES, "Endless") else {
        return;
    };
    let runs = [
        ("testAProductOfTwoLongIntegers", "--reference", "1"),
        ("testAProductOfTwoLongIntegers", "--parallel", "1"),
        ("testInAnotherProcess", "--parallel", "2"),
        ("testInAnotherProcess", "--parallel", "4"),
        ("testLeavesAnActorAtIt", "--parallel", "4"),
    ];
    let children = runs.map(|(test, executor, workers)| {
        let temporary = project.join(format!("tmp {test} {executor} {workers}"));
        std::fs::create_dir(&temporary).unwrap();
        let mut command = common::manytalk_command();
        command
            .args(["test", "--image", image.to_str().unwrap()])
            .args(["--timeout", "0.5", "--filter", test])
            .args(["--coverage", "-o"])
            .arg(temporary.with_extension("json"))
            .arg(executor)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if executor == "--parallel" {
            command.args(["--workers", workers]);
        }
        for name in ["TMPDIR", "TMP", "TEMP"] {
            command.env(name, &temporary);
        }
        (
            temporary,
            command.spawn().expect("the manytalk binary runs"),
        )
    });
    let begun = Instant::now();
    for ((test, executor, workers), (temporary, mut child)) in runs.into_iter().zip(children) {
        while child.try_wait().unwrap().is_none() {
            if begun.elapsed() > Duration::from_secs(600) {
                child.kill().unwrap();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let output = child.wait_with_output().unwrap();
        let err = stderr(&output);
        let context = format!("{test} {executor} {workers}: {err}");
        assert_eq!(output.status.code(), Some(1), "{context}");
        let of = match test {
            // Worker 0 may be the one that takes the actor's turn, and then it is the test.
            "testLeavesAnActorAtIt" => " is not over 20".to_string(),
            test => format!("EndlessTest>>{test}, with a limit of 0.5 s, is not over 20.5 s after"),
        };
        for said in [
            &of[..],
            "The run ends here",
            ".json is not written",
            " running",
        ] {
            assert!(err.contains(said), "{said:?}: {context}");
        }
        let left: Vec<_> = std::fs::read_dir(&temporary).unwrap().collect();
        assert!(left.is_empty(), "{left:?}: {context}");
    }
    let _ = std::fs::remove_dir_all(project);
}
