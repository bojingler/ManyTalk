//! The staged-conformance statement's refusals at the command line and the image's own copy of
//! the statement (ADR-021 A.2, J.2; slice WS-D7.1): the rows `R-21.1-01`, `R-21.1-02` and
//! `R-21.1-04` of `docs/maintain/conformance.md` name these tests beside the corpus tests of
//! `Conformance-Statement`. `manytalk pack`'s refusal (`R-21.1-07`) and a build's refusal to save
//! an image while a shared region is live (`R-21.1-06`) are in `cli.rs`. Since slices M8.0 and
//! WS-D8.1 (ADR-022 A.1, A.3) `R-21.1-01` is "Level 0 off by default, behind `--level0`": the
//! flag's forms and refusals, the session's mode under both executors and the primitives of
//! Level 0 all diagnostics. Since slice WS-D9.1 (ADR-028 A.2, A.4) the row's text names both forms,
//! `--level0` (`--level0=restricted`) and `--level0=broad`, and these tests their legs for the
//! value `broad`: accepted by `run`, `test`, `serve` and `verify`, refused by `build`, every other
//! value refused, the help naming it.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use mt_interp::PrimitiveRegistry;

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
    let dir =
        std::env::temp_dir().join(format!("manytalk-statement-{name}-{}", std::process::id()));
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

fn eval(image: &Path, expression: &str) -> String {
    let output = manytalk(&[
        "run",
        "--eval",
        expression,
        "--image",
        image.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{expression}: {}", stderr(&output));
    stdout(&output).trim().to_owned()
}

/// A usage error: exit status 2 and a message naming the option as unknown.
fn refused(args: &[&str], message: &str) {
    let output = manytalk(args);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{args:?}: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains(message),
        "{args:?}: {}",
        stderr(&output)
    );
}

// conforms: R-21.1-01
#[test]
fn level0_is_one_session_flag_off_by_default() {
    // ADR-022 A.1, A.3 (slice M8.0; ADR-021 A.2 as amended): restricted Level 0's one entry
    // point is the session flag `--level0`, off by default, `--level0=restricted` its explicit
    // form; since slice M9.0 (ADR-028 A.2) `--level0=broad` beside them, broader Level 0's; any
    // other value is a usage error, `--level-0` stays unknown, and `build` refuses the flag in
    // either form before the command as after it — each a usage error, exit status 2, before
    // anything runs. The help of `run`, `test` and `serve` names it, and since slice WS-D9.1
    // (ADR-028 A.4) the help of the global options, `run`, `test`, `serve` and `verify` names
    // `--level0=broad` while `help build` names neither form. That the commands accept both
    // forms, and what the session's mode answers, is
    // `the_image_carries_the_statement_the_binary_prints`.
    for command in ["run", "test", "serve", "verify"] {
        for value in ["wide", "Broad", ""] {
            let flag = format!("--level0={value}");
            refused(
                &[command, &flag],
                &format!("`{flag}` is not a form of Level 0"),
            );
        }
    }
    refused(
        &["--level0=wide", "run"],
        "`--level0=wide` is not a form of Level 0",
    );
    refused(
        &["build", "corpus", "-o", "never.mtimage", "--level0=broad"],
        "unknown build option `--level0=broad`",
    );
    refused(
        &["--level0=broad", "build", "corpus", "-o", "never.mtimage"],
        "`--level0` is not a build option",
    );
    refused(&["run", "--level-0"], "unknown run option `--level-0`");
    refused(&["test", "--level-0"], "unknown test option `--level-0`");
    refused(
        &["--level-0", "run", "--eval", "3"],
        "unknown global option `--level-0`",
    );
    refused(
        &["build", "corpus", "-o", "never.mtimage", "--level0"],
        "unknown build option `--level0`",
    );
    refused(
        &["--level0", "build", "corpus", "-o", "never.mtimage"],
        "`--level0` is not a build option",
    );
    for command in ["run", "test", "serve"] {
        let help = manytalk(&["help", command]);
        assert!(help.status.success());
        assert!(
            stdout(&help).contains("--level0"),
            "help {command} names --level0"
        );
    }
    for command in ["run", "test", "serve", "verify"] {
        let help = manytalk(&["help", command]);
        assert!(
            stdout(&help).contains("--level0=broad"),
            "help {command} names --level0=broad"
        );
    }
    assert!(stdout(&manytalk(&["help"])).contains("--level0=broad"));
    assert!(!stdout(&manytalk(&["help", "build"])).contains("--level0"));
}

// conforms: R-21.1-01
#[test]
fn level0_primitives_are_diagnostics() {
    // ADR-022 A.3, N.1, N.3 (slice WS-D8.1): restricted Level 0 has no application primitive.
    // Every primitive of the binary's three tables whose name begins with `level0` is a
    // diagnostic — an application that reads it, or turns candidacy off with the third, is outside
    // the whole-execution refinement guarantee (§21.6) —, and they are N.1's three: the session's
    // mode (`RuntimeDiagnostics levelZeroMode`), its counts (`levelZero`) and
    // `withoutLevelZeroDo:`'s, which slice M8.0 registered as a placeholder for WS-L1.2 —, and
    // since slice M9.0 ADR-028 R.1's fourth, `level0ResetPredictor`, the predictor's reset, a
    // placeholder that slice WS-L2.3 built with its façade `resetLevelZeroPredictor`.
    // `StagedConformanceTest >> testLevelZeroIsOffByDefaultAndHasOneEntryPoint` checks the image's
    // side: the methods that declare them are `RuntimeDiagnostics`' readers.
    let tables = [
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ];
    let level0: Vec<_> = tables
        .iter()
        .flat_map(|table| table.iter())
        .filter(|entry| entry.name.starts_with("level0"))
        .collect();
    let mut names: Vec<&str> = level0.iter().map(|entry| entry.name).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "level0Mode",
            "level0ResetPredictor",
            "level0Stats",
            "level0WithoutDo"
        ]
    );
    for entry in level0 {
        assert_eq!(
            entry.effect,
            mt_bytecode::EffectCategory::Diagnostics,
            "{} is a primitive of Level 0 an application could reach",
            entry.name
        );
    }
}

// conforms: R-21.1-02
#[test]
fn replay_and_record_have_no_option() {
    // ADR-021 A.2: replay has no manifest and no recording. Each spelling is a usage error, exit
    // status 2, before anything runs.
    refused(
        &["run", "--replay", "trace.mtreplay"],
        "unknown run option `--replay`",
    );
    refused(
        &["run", "--record", "trace.mtreplay"],
        "unknown run option `--record`",
    );
    refused(
        &["test", "--replay", "trace.mtreplay"],
        "unknown test option `--replay`",
    );
    refused(
        &["test", "--record", "trace.mtreplay"],
        "unknown test option `--record`",
    );
    refused(
        &["--replay", "x", "run"],
        "unknown global option `--replay`",
    );
    refused(
        &["--record", "x", "run"],
        "unknown global option `--record`",
    );
    // The help texts offer neither.
    for command in ["run", "test", "serve"] {
        let help = manytalk(&["help", command]);
        assert!(help.status.success());
        let text = stdout(&help);
        for option in ["--replay", "--record"] {
            assert!(
                !text.contains(option),
                "help {command} offers {option}: {text}"
            );
        }
    }
}

// conforms: R-21.1-01
#[test]
fn the_image_carries_the_statement_the_binary_prints() {
    // ADR-021 A.2: the image's read-only record `StagedConformance current` states what 0.1 is;
    // no primitive answers the binary's version in the image, so the record's version is stated
    // and checked here against `manytalk --version`'s line.
    let Some(image) = kernel("record") else {
        return;
    };
    let version_line = stdout(&manytalk(&["--version"]));
    let version = version_line
        .strip_prefix("manytalk ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_else(|| panic!("an unexpected version line: {version_line}"));
    assert_eq!(
        eval(&image, "StagedConformance current version"),
        format!("'{version}'")
    );
    assert_eq!(
        eval(&image, "StagedConformance current levelZero"),
        "#disabled"
    );
    assert_eq!(
        eval(&image, "StagedConformance current stages"),
        "#(1 2 3 4 5 6)"
    );
    assert_eq!(eval(&image, "StagedConformance current replay"), "#absent");
    assert_eq!(eval(&image, "StagedConformance current isValue"), "true");
    // R-21.1-10 (the Foundation revision of 2026-12-24): what is left out and what is not met yet are
    // two lists; tools/tests/test_spec_matrix.py compares both with the matrix.
    assert_eq!(
        eval(
            &image,
            "StagedConformance current leftOut includesAll: #(#'condition waits' #'finalizers')"
        ),
        "true"
    );
    assert_eq!(
        eval(
            &image,
            "StagedConformance current deviations includes: #'direct shared allocation by children'"
        ),
        "true"
    );
    // ADR-022 A.1, A.3 (slice M8.0): `run`, `test`, `serve` and `verify --fixpoint` accept
    // `--level0` under both executors; the session's mode is the record's one fact of the session —
    // `#restricted` with the flag, `#disabled` without —, and nothing speculates yet, so a doit
    // answers as without it. Since slice M9.0 (ADR-028 A.2, A.4) `--level0=broad` is accepted too
    // and answered as `#broad`, the record's 30 fields (R.1; ADR-029 K row 10); since slice WS-D9.1
    // its statement legs: `test`, `serve` and `verify --fixpoint` accept each form under both
    // executors, and a session under either form that runs a doit counts nothing in the chain's
    // fifteen fields (`restricted` never opens a chain, ADR-028 C.6, K.5; `broad`'s doit makes no
    // candidate send).
    for executor in [&["--reference"][..], &["--workers", "2"][..]] {
        let with = |flag: &str, expression: &str| {
            let mut args = vec!["run", flag, "--eval", expression, "--image"];
            args.push(image.to_str().unwrap());
            args.extend_from_slice(executor);
            let output = manytalk(&args);
            assert!(
                output.status.success(),
                "{executor:?} {flag} {expression}: {}",
                stderr(&output)
            );
            stdout(&output).trim().to_owned()
        };
        for (flag, mode, printed) in [
            ("--level0", "#restricted", "restricted Level 0 (--level0)"),
            (
                "--level0=restricted",
                "#restricted",
                "restricted Level 0 (--level0)",
            ),
            (
                "--level0=broad",
                "#broad",
                "broader Level 0 (--level0=broad)",
            ),
        ] {
            assert_eq!(with(flag, "3 + 4"), "7", "{executor:?} {flag}");
            assert_eq!(with(flag, "RuntimeDiagnostics levelZeroMode"), mode);
            assert_eq!(with(flag, "StagedConformance current levelZero"), mode);
            assert_eq!(
                with(flag, "StagedConformance current"),
                format!("ManyTalk 0.11.0 (the reference language, stages 1 to 6, {printed})")
            );
            assert_eq!(with(flag, "RuntimeDiagnostics levelZero first"), mode);
            assert_eq!(with(flag, "RuntimeDiagnostics levelZero size"), "30");
            assert_eq!(
                with(
                    flag,
                    "RuntimeDiagnostics levelZero allButFirst allSatisfy: [ :each | each = 0 ]"
                ),
                "true",
                "a doit without a candidate send counts nothing"
            );
            assert_eq!(
                with(
                    flag,
                    "(RuntimeDiagnostics levelZero copyFrom: 16 to: 30) allSatisfy: [ :each | each = 0 ]"
                ),
                "true",
                "{executor:?} {flag}: the chain's counts"
            );
        }
        let mut plain = vec![
            "run",
            "--eval",
            "RuntimeDiagnostics levelZeroMode",
            "--image",
        ];
        plain.push(image.to_str().unwrap());
        plain.extend_from_slice(executor);
        assert_eq!(
            stdout(&manytalk(&plain)).trim(),
            "#disabled",
            "{executor:?}"
        );
        for flag in ["--level0", "--level0=restricted", "--level0=broad"] {
            let mut test = vec![
                "test",
                flag,
                "--filter",
                "StagedConformanceTest>>testBecomeRefusesBeforeEffect",
                "--image",
            ];
            test.push(image.to_str().unwrap());
            test.extend_from_slice(executor);
            let tested = manytalk(&test);
            assert!(
                tested.status.success(),
                "{executor:?} {flag}: {}",
                stderr(&tested)
            );
            assert!(
                stdout(&tested).contains("1 tests: 1 passed, 0 failed, 0 errors"),
                "{flag}: {}",
                stdout(&tested)
            );
        }
        for flag in ["--level0", "--level0=broad"] {
            serves_and_stops(&image, executor, flag);
        }
    }
    // `verify` takes the flag for the fixpoint's session alone (slice WS-K25): over one small
    // package here, the whole corpus being the release gate's; without `--fixpoint` it is a usage
    // error, exit status 2.
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    for flag in ["--level0", "--level0=restricted", "--level0=broad"] {
        let verified = manytalk(&[
            "verify",
            corpus.to_str().unwrap(),
            image.to_str().unwrap(),
            "--fixpoint",
            "--package",
            "Kernel-Transfer",
            flag,
        ]);
        assert!(verified.status.success(), "{flag}: {}", stderr(&verified));
        assert!(
            stdout(&verified).contains(" 0 differences"),
            "{flag}: {}",
            stdout(&verified)
        );
        let refused = manytalk(&[
            "verify",
            corpus.to_str().unwrap(),
            image.to_str().unwrap(),
            flag,
        ]);
        assert_eq!(refused.status.code(), Some(2), "{flag}");
        assert!(
            stderr(&refused).contains(&format!("`{flag}` needs `--fixpoint`")),
            "{flag}: {}",
            stderr(&refused)
        );
    }
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}

/// `manytalk serve <flag> --port 0` on `image` with `executor`'s flags starts, prints its URL —
/// read here and never printed: it carries the session token — and stops cleanly at the end of
/// its standard input, a pipe (ADR-022 A.1: a served image inherits the session's flag; ADR-028
/// A.2: `flag` is `--level0` or, since slice WS-D9.1's leg, `--level0=broad`).
fn serves_and_stops(image: &Path, executor: &[&str], flag: &str) {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut child = common::manytalk_command()
        .args(["serve", flag, "--port", "0", "--image"])
        .arg(image)
        .args(executor)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let stdin = child.stdin.take();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let serving = line.starts_with("serving http://127.0.0.1:");
    drop(stdin);
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        serving,
        "{executor:?}: serve {flag} printed no serving line"
    );
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(0),
        "{executor:?}: serve {flag} did not stop cleanly at the end of its input"
    );
}

// conforms: R-21.1-04
#[test]
fn every_primitive_the_image_uses_is_implemented() {
    // ADR-021 A.2: the native surface is the primitive table alone. `manytalk inspect` reports
    // the primitives the image uses; every one of them is an entry of this binary's registry
    // (`session::primitive_registry`'s three tables) and implemented — not the always-failing
    // placeholder a vocabulary slice registers for a later stream (M7.0) — or one of the three
    // exception markers the interpreter resolves itself (`send::resolve_primitive`).
    let Some(image) = kernel("primitives") else {
        return;
    };
    let bytes = std::fs::read(&image).unwrap();
    let report = mt_boot::inspect_image(&bytes).expect("the image inspects");
    assert!(
        report.primitive_names.len() > 200,
        "{:?}",
        report.primitive_names
    );
    let registry = PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ]);
    let markers = [
        "handlerMarker",
        "unwindMarker",
        "restartMarker",
        "planMarker",
        "deliveryMarker",
    ];
    let unimplemented: Vec<&str> = report
        .primitive_names
        .iter()
        .map(String::as_str)
        .filter(|name| !markers.contains(name) && !registry.is_implemented(name))
        .collect();
    assert!(
        unimplemented.is_empty(),
        "primitives the image uses but this binary does not implement: {unimplemented:?}"
    );
    let inspected = manytalk(&["inspect", image.to_str().unwrap()]);
    assert!(inspected.status.success(), "{}", stderr(&inspected));
    assert!(
        stdout(&inspected).contains(&format!(
            "primitives used:  {}",
            report.primitive_names.len()
        )),
        "{}",
        stdout(&inspected)
    );
    let _ = std::fs::remove_dir_all(image.parent().unwrap());
}
