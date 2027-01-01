//! Compiled sends and returns (ADR-036 F's J1b; slice WS-J1b) through the binary, whose host
//! compiles methods at run time (`Compiler compile:in:classified:`): doits that define a class
//! and its methods, then send through inline caches, return to compiled callers, return
//! non-locally, unwind through `ensure:`, signal and resume through compiled frames, materialise
//! a compiled caller's context, and replace a method under a compiled loop — B.6's tests —,
//! answer under `--workers 1 --jit on`, the exit stress, the smallest code budget (the region
//! flushed many times, A.4) and four workers as under the reference executor; and an epoch
//! advanced on one worker takes effect at another's compiled send. Where the system gives no
//! executable memory the session runs interpreted (C.1), and the answers are the same. A session
//! under either Level 0 form with the JIT on runs no compiled code (D.4 (b), slice WS-J4). Since
//! slice WS-J5a the JIT is on by default under the parallel executor alone (D164 (2)), and C.1's
//! notice follows the session's asking.

mod common;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The kernel image, built once per test binary into its own temporary directory.
fn image() -> &'static Path {
    static IMAGE: OnceLock<PathBuf> = OnceLock::new();
    IMAGE.get_or_init(|| {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let dir = std::env::temp_dir().join(format!("manytalk-jit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("kernel.mtimage");
        if common::kernel_from_check(&image) {
            return image;
        }
        let built = common::manytalk_command()
            .args([
                "build",
                corpus.to_str().unwrap(),
                "-o",
                image.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        image
    })
}

/// `manytalk run --eval expression` with `args` and the environment `env`: its standard output,
/// trimmed (no panic on standard error).
fn run(args: &[&str], env: &[(&str, &str)], expression: &str) -> String {
    let mut command = common::manytalk_command();
    command
        .arg("run")
        .args(args)
        .args(["--image", image().to_str().unwrap(), "--eval", expression])
        .env_remove("MANYTALK_JIT")
        .env_remove("MANYTALK_JIT_STRESS")
        .env_remove("MANYTALK_JIT_CODE_BUDGET")
        .env_remove("MANYTALK_JIT_STATS");
    for (k, v) in env {
        command.env(k, v);
    }
    let output = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{args:?} {env:?}: {stderr}");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// A doit that defines the identity class `name` with `methods` (selector and source, quotes as
/// in a Smalltalk string literal), bound to `c`, then evaluates `body`, an error answered as its
/// class's name and message.
fn class_doit(name: &str, methods: &[(&str, &str)], body: &str) -> String {
    let mut s = format!(
        "[ | c | c := Behavior primDefine: {{ #name -> #{name}. #superclass -> #IdentityObject. \
         #instVars -> #(). #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests'. \
         #comment -> 'a JIT probe' }}. "
    );
    for (selector, source) in methods {
        s.push_str(&format!(
            "c addSelector: #{selector} withMethod: (Compiler compile: '{source}' in: c \
             classified: #probe). "
        ));
    }
    s.push_str(body);
    s.push_str(" ] on: Error do: [ :e | e class name , ': ' , e messageText asString ]");
    s
}

/// The doits, one array: the answers' order is the doits'.
fn send_doits() -> String {
    let deep = (
        "deep:with:",
        "deep: k with: b k = 0 ifTrue: [ b value: 99 ]. ^ (self deep: k - 1 with: b) + 1",
    );
    let doits = [
        class_doit(
            "JitFib",
            &[(
                "fib:",
                "fib: n ^ n < 2 ifTrue: [ n ] ifFalse: [ (self fib: n - 1) + (self fib: n - 2) ]",
            )],
            "c new fib: 20",
        ),
        class_doit(
            "JitFind",
            &[(
                "find:in:",
                "find: n in: coll coll do: [ :e | e = n ifTrue: [ ^ e * 10 ] ]. ^ 0",
            )],
            "{ c new find: 3 in: #(1 2 3 4). c new find: 9 in: #(1 2 3) }",
        ),
        class_doit(
            "JitEscape",
            &[deep, ("run", "run ^ self deep: 50 with: [ :v | ^ v ]")],
            "c new run",
        ),
        class_doit(
            "JitEnsure",
            &[
                deep,
                (
                    "inner:",
                    "inner: log [ self deep: 10 with: [ :v | log add: v. ^ v ] ] ensure: [ log \
                     add: #done ]",
                ),
                (
                    "ensureLog",
                    "ensureLog | log | log := OrderedCollection new. self inner: log. ^ log \
                     asArray",
                ),
            ],
            "c new ensureLog",
        ),
        class_doit(
            "JitSignal",
            &[
                (
                    "zeroDeep:",
                    "zeroDeep: k k = 0 ifTrue: [ ^ 1 / 0 ]. ^ (self zeroDeep: k - 1) + 1",
                ),
                (
                    "warnDeep:",
                    "warnDeep: k k = 0 ifTrue: [ ^ Warning signal: ''w'' ]. ^ (self warnDeep: k \
                     - 1) + 1",
                ),
            ],
            "{ [ c new zeroDeep: 30 ] on: ZeroDivide do: [ :e | e return: -1 ]. [ c new \
             warnDeep: 30 ] on: Warning do: [ :e | e resume: 5 ] }",
        ),
        class_doit(
            "JitContext",
            &[
                ("peek", "peek ^ thisContext sender"),
                ("poke", "poke thisContext sender tempAt: 1 put: 40"),
                (
                    "outer",
                    "outer | var a | a := 3. self peek. a := a + 1. ^ a",
                ),
                ("peekTemp", "peekTemp | var a | a := 3. self poke. ^ a"),
            ],
            "{ c new outer. c new peekTemp }",
        ),
        class_doit(
            "JitReplaced",
            &[
                ("probe", "probe ^ 1"),
                (
                    "loop",
                    "loop | var s | s := 0. 1 to: 1000 do: [ :k | s := s + self probe. k = 500 \
                     ifTrue: [ self class addSelector: #probe withMethod: (Compiler compile: \
                     ''probe ^ 2'' in: self class classified: #probe) ] ]. ^ s",
                ),
            ],
            "c new loop",
        ),
        class_doit(
            "JitFinishing",
            &[(
                "run",
                "run | var s | s := 0. 1 to: 100 do: [ :k | s := s + 1. k = 50 ifTrue: [ self \
                 class addSelector: #run withMethod: (Compiler compile: ''run ^ 0'' in: self \
                 class classified: #probe) ] ]. ^ s",
            )],
            "{ c new run. c new run }",
        ),
    ];
    format!("{{ {} }}", doits.join(". "))
}

/// The answers, in the doits' order: fib, a non-local return out of `do:`, one across 50
/// compiled frames, `ensure:` run by it, ZeroDivide returned and Warning resumed through 30
/// compiled frames, a compiled caller's context materialised by its callee and written through,
/// B.6's method replaced under a compiled loop (500 sends of the old, 500 of the new) and its
/// compiled frame finishing in the old code.
const ANSWERS: &str = "#(6765 #(30 0) 99 #(99 #done) #(-1 35) #(4 40) 1500 #(100 0))";

#[test]
fn compiled_sends_and_returns_answer_as_the_reference_executor() {
    let doits = send_doits();
    assert_eq!(
        run(&["--reference"], &[], &doits),
        ANSWERS,
        "the reference executor"
    );
    let jit = ["--workers", "1", "--jit", "on"];
    let stats = std::env::temp_dir().join(format!("manytalk-jit-stats-{}", std::process::id()));
    let stats_path = stats.to_str().unwrap();
    let _ = std::fs::remove_file(&stats);
    assert_eq!(
        run(&jit, &[("MANYTALK_JIT_STATS", stats_path)], &doits),
        ANSWERS,
        "--jit on"
    );
    // Where the JIT compiles: macOS on arm64, Windows and Linux on x86-64 (slices WS-J2a, WS-JL).
    if cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )) {
        let line = std::fs::read_to_string(&stats).unwrap();
        let count = |name: &str| -> u64 {
            line.split_whitespace()
                .find_map(|w| w.strip_prefix(name))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
        };
        assert!(
            count("ic_fills=") > 10 && count("entered=") > 10 && count("compiled=") > 10,
            "inline caches filled, callees entered: {line}"
        );
    }
    let _ = std::fs::remove_file(&stats);
    let stress = [("MANYTALK_JIT_STRESS", "exit")];
    assert_eq!(run(&jit, &stress, &doits), ANSWERS, "the exit stress");
    let small = [("MANYTALK_JIT_CODE_BUDGET", "16K")];
    assert_eq!(run(&jit, &small, &doits), ANSWERS, "a small code budget");
    let small_stress = [
        ("MANYTALK_JIT_CODE_BUDGET", "16K"),
        ("MANYTALK_JIT_STRESS", "exit"),
    ];
    assert_eq!(
        run(&jit, &small_stress, &doits),
        ANSWERS,
        "a small code budget under the exit stress"
    );
    assert_eq!(
        run(&["--workers", "4", "--jit", "on"], &[], &doits),
        ANSWERS,
        "four workers"
    );
}

/// Allocation under a selected region, from compiled code (ADR-018's notes of slice WS-RG; spec
/// §4.12.2, §4.17): a compiled loop's instantiation and copy, both compiled sends of a primitive,
/// succeed 300 times, are refused 300 times with `RegionSealed` while a unit seals the region,
/// succeed 300 times after `unseal`, and are refused 300 times with `OwnershipError` once the unit
/// was sent to an actor. Every refusal is handled inside the selection: its exception is in the
/// process's own region, and the exception set is made before the selection. Before the slice the
/// first refused instantiation never ended.
#[test]
fn compiled_allocation_is_refused_under_a_sealed_and_a_handed_over_region() {
    let doit = class_doit(
        "JitSealed",
        &[
            ("make:", "make: n ^ Array new: n"),
            ("copyOf:", "copyOf: anArray ^ anArray shallowCopy"),
            (
                "run",
                "run | region sample arguments receiver errors var unit var made var sealed var \
                 foreign | \
                 region := OwnedRegion create. sample := Array with: 1. arguments := Array new: 1. \
                 receiver := (Actor spawn: ActorTestRecorder with: (ActorSpec named: ''r'')) \
                 reference. errors := RegionSealed, OwnershipError. made := 0. sealed := 0. \
                 foreign := 0. \
                 region allocateDuring: [ | root | root := Array with: 1. \
                 1 to: 1200 do: [ :i | \
                 i = 301 ifTrue: [ unit := TransferUnit define: region ]. \
                 i = 601 ifTrue: [ unit unseal ]. \
                 i = 901 ifTrue: [ arguments at: 1 put: (TransferArgument root: root unit: \
                 (TransferUnit define: region)). \
                 receiver send: #receive: withArguments: arguments ]. \
                 [ self make: 1. made := made + 1 ] on: errors do: [ :e | \
                 e class == RegionSealed ifTrue: [ sealed := sealed + 1 ] ifFalse: [ foreign := \
                 foreign + 1 ]. e return: nil ]. \
                 [ self copyOf: sample. made := made + 1 ] on: errors do: \
                 [ :e | e class == RegionSealed ifTrue: [ sealed := sealed + 1 ] ifFalse: [ \
                 foreign := foreign + 1 ]. e return: nil ] ] ]. \
                 ^ { made. sealed. foreign }",
            ),
        ],
        "c new run",
    );
    let want = "#(1200 600 600)";
    assert_eq!(
        run(&["--reference"], &[], &doit),
        want,
        "the reference executor"
    );
    let interpreted = ["--workers", "1", "--jit", "off"];
    assert_eq!(run(&interpreted, &[], &doit), want, "--jit off");
    let stats = std::env::temp_dir().join(format!("manytalk-jit-sealed-{}", std::process::id()));
    let stats_path = stats.to_str().unwrap();
    let _ = std::fs::remove_file(&stats);
    let jit = ["--workers", "1", "--jit", "on"];
    let answer = run(&jit, &[("MANYTALK_JIT_STATS", stats_path)], &doit);
    assert_eq!(answer, want, "--jit on");
    if cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )) {
        let line = std::fs::read_to_string(&stats).unwrap();
        assert!(
            stat(&line, "compiled") > Some(10) && stat(&line, "entries") > Some(1000),
            "the loop and its sends ran compiled: {line}"
        );
    }
    let _ = std::fs::remove_file(&stats);
    let stress = [("MANYTALK_JIT_STRESS", "exit")];
    assert_eq!(run(&jit, &stress, &doit), want, "the exit stress");
    let four = ["--workers", "4", "--jit", "on"];
    assert_eq!(run(&four, &[], &doit), want, "four workers");
}

/// The count `name` (`compiled`, `entries`, …) of a `MANYTALK_JIT_STATS` line; `None` when the
/// line has none.
fn stat(line: &str, name: &str) -> Option<u64> {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(name)?.strip_prefix('='))
        .and_then(|n| n.parse().ok())
}

/// ADR-036 D.4 (b), the administrator's decision D164 (question 3; slice WS-J4): `--level0` and
/// `--level0=broad` beside `--jit on` run without compiled code — `run_for` gives a Level 0
/// session's quanta to Level 0's modes before it looks at the JIT —: the answers are the
/// reference executor's, and `MANYTALK_JIT_STATS`' line counts nothing compiled, entered or
/// stepped by the JIT, on one worker and on four, for a doit that sends Level 0's candidates,
/// `perform:`, creates processes (a future, `parallelCollect:`'s children) and runs a loop inside
/// an attempt (`run_for`'s attempts' arm, which tests Level 0 itself: slice WS-J3b1), with `--jit
/// on` and, since slice WS-J5a, under the default; since WS-J5a's review such a session makes no
/// code region either (`RuntimeOptions::jit`), `run_for`'s order staying `mt-interp`'s
/// `a_level0_session_runs_no_compiled_code`'s to prove. `--jit on` alone compiles the same doit
/// where the JIT compiles (macOS on arm64, Windows and Linux on x86-64), the attempt's `InAttempt` code with
/// it (slices WS-J3b1 and WS-J3b2).
#[test]
fn a_level0_session_with_the_jit_on_runs_no_compiled_code() {
    let doit = "| a b | a := 30 factorial. b := 1071 gcd: 462. { a + b. [ (1 to: 3000) inject: 0 \
                into: [ :x :y | x + y ] ] future value. 3 perform: #factorial. ((1 to: 4) \
                parallelCollect: [ :i | (1 to: 300) inject: i into: [ :x :y | x + y ] ]) asArray. \
                Transaction atomic: [ | var s | s := 0. 1 to: 3000 do: [ :i | s := s + i ]. s ] }";
    let want = run(&["--reference"], &[], doit);
    assert_eq!(
        want, "#(265252859812191058636308480000021 4501500 6 #(45151 45152 45153 45154) 4501500)",
        "the reference executor"
    );
    let stats = std::env::temp_dir().join(format!("manytalk-jit-level0-{}", std::process::id()));
    let stats_path = stats.to_str().unwrap();
    let with_stats = |args: &[&str]| -> (String, String) {
        let _ = std::fs::remove_file(&stats);
        let answer = run(args, &[("MANYTALK_JIT_STATS", stats_path)], doit);
        let line = std::fs::read_to_string(&stats).unwrap_or_default();
        let _ = std::fs::remove_file(&stats);
        (answer, line)
    };
    for args in [
        &["--workers", "1", "--level0", "--jit", "on"][..],
        &["--workers", "1", "--level0=broad", "--jit", "on"],
        &["--workers", "4", "--level0", "--jit", "on"],
        &["--workers", "4", "--level0=broad", "--jit", "on"],
        // Slice WS-J5a: the JIT on by default beside either form, interpreted alike.
        &["--workers", "1", "--level0"],
        &["--workers", "4", "--level0=broad"],
    ] {
        let (answer, line) = with_stats(args);
        assert_eq!(answer, want, "{args:?}");
        for name in ["compiled", "entries", "interpreted", "helper_sends"] {
            assert_eq!(stat(&line, name), Some(0), "{args:?}, {name}: {line}");
        }
    }
    if cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )) {
        let (answer, line) = with_stats(&["--workers", "1", "--jit", "on"]);
        assert_eq!(answer, want, "--jit on alone");
        assert!(
            stat(&line, "compiled") > Some(10) && stat(&line, "entries") > Some(10),
            "--jit on alone compiles the doit: {line}"
        );
        // Slices WS-J3b1 and WS-J3b2: both architectures' templates compile the attempt.
        assert!(
            stat(&line, "attempt_entries") > Some(0),
            "--jit on alone enters the attempt's InAttempt code: {line}"
        );
    }
}

/// B.6's third case: a future loops on a compiled send until the method it resolves to answers
/// 2, which the doit's own process installs, on another worker; without the epoch's compare at the
/// inline cache's hit the loop would never end.
#[test]
fn an_epoch_advanced_on_one_worker_takes_effect_at_anothers_compiled_send() {
    let doit = class_doit(
        "JitWorkers",
        &[],
        "c privateSealDefined. c primBind. c class addSelector: #probe withMethod: (Compiler \
         compile: 'probe ^ 1' in: c class classified: #probe). [ :f | 1 to: 300000 do: [ :k | k \
         ]. c class addSelector: #probe withMethod: (Compiler compile: 'probe ^ 2' in: c class \
         classified: #probe). f value >= 0 ] value: [ | var n | n := 0. [ (Smalltalk at: \
         #JitWorkers) probe = 1 ] whileTrue: [ n := n + 1 ]. n ] future",
    );
    let jit = ["--workers", "4", "--jit", "on"];
    assert_eq!(run(&jit, &[], &doit), "true", "--jit on");
    assert_eq!(
        run(&jit, &[("MANYTALK_JIT_STRESS", "exit")], &doit),
        "true",
        "the exit stress"
    );
}

/// Slice WS-J1c (the re-review of ae6551b6): a `MANYTALK_GC_STRESS` that is no whole number is
/// reported ignored on standard error, as the JIT's own settings are, instead of being dropped
/// unseen; and `MANYTALK_JIT_STATS`' line counts the collections GC stress forced (`gc_stress`),
/// none without it — what `scripts/check.sh`'s JIT gates read to know that a run's GC stress took
/// effect. Any executor, any platform.
#[test]
fn gc_stress_is_reported_ignored_when_malformed_and_counted_when_in_force() {
    let run = |stress: &str| {
        let output = common::manytalk_command()
            .args(["run", "--image", image().to_str().unwrap()])
            .args([
                "--eval",
                "((1 to: 2000) collect: [ :i | i printString ]) size",
            ])
            .env_remove("MANYTALK_JIT")
            .env_remove("MANYTALK_JIT_STRESS")
            .env_remove("MANYTALK_JIT_CODE_BUDGET")
            .env("MANYTALK_JIT_STATS", "stderr")
            .env("MANYTALK_GC_STRESS", stress)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let forced: u64 = stderr
            .split(" gc_stress=")
            .nth(1)
            .and_then(|rest| rest.trim().parse().ok())
            .unwrap_or_else(|| panic!("{stress}: no gc_stress count: {stderr}"));
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (stdout, stderr, forced)
    };
    for malformed in ["10k", "1e4"] {
        let (out, err, forced) = run(malformed);
        assert_eq!(out, "2000", "{malformed}: {err}");
        assert!(
            err.contains(&format!(
                "manytalk: MANYTALK_GC_STRESS ignored: `{malformed}` is not a whole number"
            )),
            "{malformed}: {err}"
        );
        assert_eq!(forced, 0, "{malformed}: {err}");
    }
    let (out, err, forced) = run("50");
    assert_eq!(out, "2000", "{err}");
    assert!(!err.contains("ignored"), "{err}");
    assert!(forced > 0, "{err}");
}

/// `manytalk <command> args… --image <the image>` with the `MANYTALK_JIT*` settings cleared and
/// `env` set, its counts in a `MANYTALK_JIT_STATS` file of its own: its standard output trimmed,
/// its standard error, its exit status and the stats line.
fn session(command: &str, args: &[&str], env: &[(&str, &str)]) -> (String, String, i32, String) {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let stats = std::env::temp_dir().join(format!(
        "manytalk-jit-default-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_file(&stats);
    let mut cmd = common::manytalk_command();
    cmd.arg(command)
        .args(["--image", image().to_str().unwrap()])
        .args(args)
        .env_remove("MANYTALK_JIT")
        .env_remove("MANYTALK_JIT_STRESS")
        .env_remove("MANYTALK_JIT_CODE_BUDGET")
        .env("MANYTALK_JIT_STATS", &stats);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd.output().unwrap();
    let line = std::fs::read_to_string(&stats).unwrap_or_default();
    let _ = std::fs::remove_file(&stats);
    (
        String::from_utf8_lossy(&output.stdout).trim().to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code().unwrap_or(-1),
        line,
    )
}

/// Where the system refuses executable memory — here a sandbox that forbids generated code, or on Linux a
/// limit on the size of files, which the region's file in memory passes; elsewhere a virtual machine, or a
/// rule of SELinux's — a plain `run` runs interpreted without a word, since nobody asked for compiled
/// code. `--jit on` and `MANYTALK_JIT=on` ask, and are told. `RuntimeDiagnostics jit` answers `#off`
/// in each case.
#[cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64")))]
#[test]
fn a_system_that_refuses_code_is_named_to_those_who_asked_for_it() {
    #[cfg(target_os = "macos")]
    let sandboxed = |program: &str| {
        let profile = "(version 1)(allow default)(deny dynamic-code-generation)";
        let mut command = std::process::Command::new("/usr/bin/sandbox-exec");
        command.args(["-p", profile, program]);
        command
    };
    #[cfg(target_os = "linux")]
    let sandboxed = |program: &str| {
        let mut command = std::process::Command::new("/bin/sh");
        command.args(["-c", r#"ulimit -f 1024 && exec "$0" "$@""#, program]);
        command
    };
    if !sandboxed("/usr/bin/true")
        .status()
        .is_ok_and(|status| status.success())
    {
        println!("skipped: this process may start no sandbox");
        return;
    }
    let run = |options: &[&str], environment: Option<&str>| {
        let mut command = sandboxed(env!("CARGO_BIN_EXE_manytalk"));
        command
            .args(["run", "--image", image().to_str().unwrap()])
            .args(options)
            .args(["--eval", "RuntimeDiagnostics jit first"])
            .env_remove("MANYTALK_JIT");
        if let Some(value) = environment {
            command.env("MANYTALK_JIT", value);
        }
        let output = command.output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{options:?}: {stderr}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "#off\n",
            "{options:?}"
        );
        stderr
    };
    for options in [&[][..], &["--parallel"], &["--jit", "off"]] {
        assert_eq!(run(options, None), "", "{options:?}");
    }
    for (options, environment) in [(&["--jit", "on"][..], None), (&[], Some("on"))] {
        let stderr = run(options, environment);
        assert!(stderr.starts_with("manytalk: the JIT is off: "), "{stderr}");
        assert!(
            stderr.ends_with("; the program runs interpreted\n"),
            "{stderr}"
        );
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
    }
}

/// ADR-036 F, the administrator's decision D164 (2) (slice WS-J5a, the candidate J5's go/no-go
/// reads): with neither `--jit` nor `MANYTALK_JIT`, the parallel executor — `run`'s default too
/// (D269) — runs the JIT — a loop and an attempt compiled and entered, where the JIT compiles (macOS
/// on arm64, Windows and Linux on x86-64) —, while the reference executor runs none, with no error and no
/// notice; `--jit off` and `MANYTALK_JIT=off` are the opt-outs, the option before the environment;
/// `MANYTALK_JIT=on` beside the reference executor is ignored, as before. Where the JIT is not
/// built the default runs interpreted without a word (D164 (5)), and an explicit `--jit on` gives
/// C.1's notice. `manytalk test` takes the same default.
#[test]
fn the_default_compiles_under_the_parallel_executor_alone() {
    let doit = "| var s | s := 0. 1 to: 3000 do: [ :i | s := s + i ]. \
                { s. Transaction atomic: [ | var t | t := 0. 1 to: 3000 do: [ :i | t := t + i ]. t ] }";
    let built = cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    ));
    let want = "#(4501500 4501500)";
    let eval = |args: &[&str], env: &[(&str, &str)]| {
        session("run", &[args, &["--eval", doit]].concat(), env)
    };
    let quiet = |stderr: &str, what: &str| {
        assert!(!stderr.contains("the JIT is off"), "{what}: {stderr}");
        assert!(!stderr.contains("panicked"), "{what}: {stderr}");
    };
    // `run`'s default and the parallel executor's: compiled where built, silent where not.
    for args in [&[][..], &["--workers", "1"], &["--parallel"]] {
        let (answer, stderr, status, line) = eval(args, &[]);
        assert_eq!((answer.as_str(), status), (want, 0), "{args:?}: {stderr}");
        quiet(&stderr, &format!("{args:?}"));
        if built {
            for name in ["compiled", "entries", "attempt_entries"] {
                assert!(stat(&line, name) > Some(0), "{args:?}, {name}: {line}");
            }
        } else {
            assert_eq!(stat(&line, "compiled"), Some(0), "{args:?}: {line}");
        }
    }
    // The reference executor, also for a seed alone, and every opt-out: nothing compiled.
    for (args, env) in [
        (&["--reference"][..], &[][..]),
        (&["--seed", "3"][..], &[][..]),
        (&["--reference"][..], &[("MANYTALK_JIT", "on")][..]),
        (&["--jit", "off"][..], &[][..]),
        (&[][..], &[("MANYTALK_JIT", "off")][..]),
        (&["--workers", "1", "--jit", "off"][..], &[][..]),
        (&["--workers", "1"][..], &[("MANYTALK_JIT", "off")][..]),
    ] {
        let (answer, stderr, status, line) = eval(args, env);
        assert_eq!(
            (answer.as_str(), status),
            (want, 0),
            "{args:?} {env:?}: {stderr}"
        );
        quiet(&stderr, &format!("{args:?} {env:?}"));
        assert_eq!(stat(&line, "compiled"), Some(0), "{args:?} {env:?}: {line}");
        assert_eq!(stat(&line, "entries"), Some(0), "{args:?} {env:?}: {line}");
    }
    // The option before the environment; asked for where not built, the notice (C.1).
    let (answer, stderr, status, line) = eval(
        &["--workers", "1", "--jit", "on"],
        &[("MANYTALK_JIT", "off")],
    );
    assert_eq!((answer.as_str(), status), (want, 0), "{stderr}");
    if built {
        quiet(&stderr, "--jit on over MANYTALK_JIT=off");
        assert!(stat(&line, "compiled") > Some(0), "{line}");
    } else {
        assert!(stderr.contains("manytalk: the JIT is off: "), "{stderr}");
    }
    // `manytalk test` under the parallel executor compiles by default too.
    let (out, stderr, status, line) = session(
        "test",
        &["--workers", "1", "--filter", "IntervalIterableTest"],
        &[],
    );
    assert_eq!(status, 0, "{out}\n{stderr}");
    quiet(&stderr, "test --workers 1");
    if built {
        assert!(stat(&line, "compiled") > Some(0), "test: {line}");
    } else {
        assert_eq!(stat(&line, "compiled"), Some(0), "test: {line}");
    }
}
