//! `--heap-limit SIZE` (ADR-031 J.2, slice WS-K15) on the built binary against a freshly built
//! kernel image: the option reaches every command's heap, a limit below the image is a usage
//! error naming the image's size, and a limit reached ends as heap exhaustion always does — under
//! a lease `ResourceExhausted`, in plain code the existing fatal error — and never in a panic,
//! with a settlement inside the limit still progressing (§27.6.8).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

fn manytalk(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_manytalk"))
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

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// The kernel image, built once for this test binary; `None` without a corpus.
fn kernel() -> Option<&'static str> {
    static IMAGE: OnceLock<Option<String>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let corpus = corpus();
            if !corpus.is_dir() {
                println!("skipped: no corpus directory");
                return None;
            }
            let dir = std::env::temp_dir().join(format!("manytalk-limit-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let image = dir.join("kernel.mtimage");
            let image = image.to_str().unwrap().to_string();
            let built = manytalk(&["build", corpus.to_str().unwrap(), "-o", &image]);
            assert!(built.status.success(), "{}", stderr(&built));
            Some(image)
        })
        .as_deref()
}

/// `run --eval` under a 32 MiB limit, about 2.5 times the image, and `extra` runtime options.
fn limited(image: &str, expression: &str, extra: &[&str]) -> Output {
    let mut args = vec!["--heap-limit", "32M"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["run", "--image", image, "--eval", expression]);
    let output = manytalk(&args);
    assert!(
        !stderr(&output).contains("panicked"),
        "{expression}: {}",
        stderr(&output)
    );
    output
}

/// The executors a limit is read under: the reference executor and four parallel workers.
const EXECUTORS: [&[&str]; 2] = [&[], &["--workers", "4"]];

/// An allocation of 64 MiB, above the limit and below the reservation.
const LARGE: &str = "(Array new: 8000000) size";

/// ADR-031 J.2: the existing fatal error, exit status 1: plain code has no other path, with or
/// without the limit.
fn assert_fatal_out_of_memory(output: &Output, what: &str) {
    assert_eq!(output.status.code(), Some(1), "{what}: {}", stderr(output));
    let text = stderr(output);
    assert!(
        text.contains("fatal interpreter error: allocation failed: out of memory"),
        "{what}: {text}"
    );
}

/// The words of the request an out-of-memory report names.
fn requested_words(output: &Output) -> usize {
    let text = stderr(output);
    let (_, rest) = text.split_once("out of memory: ").expect("the report");
    let (words, _) = rest.split_once(" words requested").expect("the report");
    words.parse().expect("a word count")
}

/// ADR-031 J.2: the option holds the heap: at 32 MiB the loop's 64 MiB of garbage collects, at
/// 512 MiB it does not, and the option's place on the command line is free.
#[test]
fn the_limit_holds_the_heap_before_and_after_the_command() {
    let Some(image) = kernel() else { return };
    let collections =
        "1 to: 8000 do: [ :i | Array new: 1000 ]. RuntimeDiagnostics collections first";
    let count = |args: &[&str]| {
        let output = manytalk(args);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        stdout(&output).trim().parse::<u64>().unwrap()
    };
    let before = count(&[
        "--heap-limit",
        "32M",
        "run",
        "--image",
        image,
        "--eval",
        collections,
    ]);
    let after = count(&[
        "run",
        "--image",
        image,
        "--eval",
        collections,
        "--heap-limit",
        "32M",
    ]);
    assert!(before >= 2, "{before} collections under 32 MiB");
    assert_eq!(before, after, "the same seed, wherever the option stands");
    let large = count(&[
        "--heap-limit",
        "512M",
        "run",
        "--image",
        image,
        "--eval",
        collections,
    ]);
    assert_eq!(large, 0, "no collection under 512 MiB");
}

/// ADR-031 J.2: a limit below what the image needs is a usage error, exit status 2, reported at
/// open with the image's size, for each command that takes the option; a positive limit opens.
#[test]
fn a_limit_below_the_image_is_a_usage_error_naming_its_size() {
    let Some(image) = kernel() else { return };
    let corpus = corpus();
    let corpus = corpus.to_str().unwrap();
    let commands: [&[&str]; 4] = [
        &["run", "--image", image, "--eval", "3"],
        &["test", "--image", image, "--filter", "nothing"],
        &["serve", "--image", image, "--port", "0"],
        &[
            "verify",
            corpus,
            image,
            "--fixpoint",
            "--package",
            "Kernel-Objects",
        ],
    ];
    for command in commands {
        let args = [&["--heap-limit", "1M"], command].concat();
        let output = manytalk(&args);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{command:?}: {text}");
        assert!(
            text.contains("the heap limit of 1048576 bytes is below what the image needs:"),
            "{command:?}: {text}"
        );
        assert!(!text.contains("panicked"), "{command:?}: {text}");
    }
}

/// ADR-031 J.2, brief point 3: `test` reads the option on its own path: it passes under a limit
/// the image fits, and a limit below the image ends the command (above) before any test runs.
#[test]
fn the_test_command_runs_under_the_limit() {
    let Some(image) = kernel() else { return };
    for executor in EXECUTORS {
        let mut args = vec!["--heap-limit", "64M"];
        args.extend_from_slice(executor);
        args.extend_from_slice(&["test", "--image", image, "--filter", "WeakArrayTest"]);
        let output = manytalk(&args);
        let (out, err) = (stdout(&output), stderr(&output));
        assert_eq!(output.status.code(), Some(0), "{args:?}: {out}\n{err}");
        assert!(
            out.contains("passed, 0 failed, 0 errors"),
            "{args:?}: {out}"
        );
    }
}

/// ADR-031 J.2 as amended (the integrator's ruling): in plain code a limit reached is today's
/// fatal `VmError::Allocation(OutOfMemory)`, exit 1 with the existing message, never a panic, for
/// a request above the limit, a heap filled to it and inside an attempt, under both executors.
#[test]
fn in_plain_code_a_limit_reached_is_the_existing_fatal_error() {
    let Some(image) = kernel() else { return };
    let fill = "| list | list := OrderedCollection new: 100000. \
                [ true ] whileTrue: [ list add: (Array new: 1000) ]. 1";
    let attempt = "Transaction atomic: [ (Array new: 8000000) size ]";
    for executor in EXECUTORS {
        let output = limited(image, LARGE, executor);
        assert_fatal_out_of_memory(&output, "large");
        assert_eq!(requested_words(&output), 8_000_002);
        let output = limited(image, fill, executor);
        assert_fatal_out_of_memory(&output, "fill");
        assert_eq!(requested_words(&output), 1002);
        assert_fatal_out_of_memory(&limited(image, attempt, executor), "attempt");
    }
}

/// ADR-031 J.2 as amended: an allocation made by a bytecode, a block closure, ends the same way.
/// The presized list leaves `add:` nothing to allocate, so the small request is the closure's.
#[test]
fn a_bytecode_allocation_at_the_limit_is_the_existing_fatal_error() {
    let Some(image) = kernel() else { return };
    let closures = "| list | list := OrderedCollection new: 1500000. \
                    [ true ] whileTrue: [ list add: [ list size ] ]. 1";
    let output = limited(image, closures, &[]);
    assert_fatal_out_of_memory(&output, "closures");
    assert!(requested_words(&output) < 32, "{}", stderr(&output));
}

/// ADR-031 J.2 as amended: under a lease the heap's refusal is the existing path to
/// `ResourceExhausted` (ADR-018 C.6), an exception the program handles.
#[test]
fn under_a_lease_a_limit_reached_signals_resource_exhausted() {
    let Some(image) = kernel() else { return };
    let lease = "| region | region := OwnedRegion create. \
                 TaskScope run: [ :scope | | child | \
                     child := scope \
                         fork: [ :authority | | lease | \
                             lease := authority allocationNamed: #growth. \
                             [ lease allocateDuring: [ Array new: 8000000 ]. #noError ] \
                                 on: ResourceExhausted do: [ :e | e class name ] ] \
                         under: (AllocationRequest into: region named: #growth). \
                     scope join. \
                     child value ]";
    for executor in EXECUTORS {
        let output = limited(image, lease, executor);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output).trim(), "#ResourceExhausted");
    }
}

/// ADR-031 J.2, §27.6.8: a child that fills the heap to the limit under its lease fails with
/// `ResourceExhausted`, and its settlement still progresses: the lease returns, the scope settles
/// and delivers its failure, and the program goes on with the heap full up to that moment.
#[test]
fn a_settlement_at_the_limit_still_progresses() {
    let Some(image) = kernel() else { return };
    let settle = "| region | region := OwnedRegion create. \
                  [ TaskScope run: [ :scope | \
                      scope \
                          fork: [ :authority | | lease list | \
                              lease := authority allocationNamed: #growth. \
                              list := OrderedCollection new: 100000. \
                              [ true ] whileTrue: [ \
                                  list add: (lease allocateDuring: [ Array new: 1000 ]) ] ] \
                          under: (AllocationRequest into: region named: #growth). \
                      scope join ]. \
                    #noFailure ] on: ScopeFailure do: [ :e | #settled ]";
    for executor in EXECUTORS {
        let output = limited(image, settle, executor);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output).trim(), "#settled");
    }
}
