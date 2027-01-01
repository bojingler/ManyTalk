//! `--heap-limit SIZE`, the heap's ceiling, and `--heap-fixed SIZE`, the hold (ADR-032 E.8, slice
//! WS-R1P.3; ADR-031 J.2's hold of slice WS-K15, `--heap-limit` until then) on the built binary
//! against a freshly built kernel image: each option reaches every command's heap, a size below
//! the image is a usage error naming the image's size in the option's unit, and a bound reached
//! ends as heap exhaustion always does — under a lease `ResourceExhausted`, in plain code the
//! existing fatal error — and never in a panic, with a settlement inside the bound still
//! progressing (§27.6.8). Each case of slice WS-K15's runs under both: `--heap-fixed 32M` (its
//! old `--heap-limit 32M`) and `--heap-limit 64M`, twice the size, whose bound was the same 32 MiB
//! (the review's minor finding 8) and is, since slice WS-RC2 and `--gc-compact auto`, C′, about
//! 62.6 MiB (ADR-034 C.1): its cases end at that bound as they did at 32 MiB. Both sizes are those
//! for an image of 21 MiB: they are taken from the kernel image's ([`bounds`]), which grows with the
//! corpus, so that a case has the same room beside it. ADR-034 E.4's checks
//! of this file (slice WS-RC2): a live set above half the ceiling runs under `auto` and is out of
//! memory under `never`; out of memory falls at C′; `--heap-fixed` under `always`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::OnceLock;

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
            if common::kernel_from_check(&image) {
                return Some(image.to_str().unwrap().to_string());
            }
            let image = image.to_str().unwrap().to_string();
            let built = manytalk(&["build", corpus.to_str().unwrap(), "-o", &image]);
            assert!(built.status.success(), "{}", stderr(&built));
            Some(image)
        })
        .as_deref()
}

/// The room the fixed heap leaves beside the image, in MiB: 32 MiB for an image of 21.
const FIXED_ROOM: u64 = 11;
/// The room the ceiling leaves beside the image, in MiB: 64 MiB for an image of 21.
const CEILING_ROOM: u64 = 43;

/// The two bounds beside the kernel image `image`: the fixed heap, and the ceiling (ADR-032 E.8).
fn bounds(image: &str) -> [[&'static str; 2]; 2] {
    static SIZES: OnceLock<[String; 2]> = OnceLock::new();
    let [fixed, ceiling] = SIZES.get_or_init(|| {
        [FIXED_ROOM, CEILING_ROOM].map(|room| format!("{}M", common::mib_beside(image, room)))
    });
    [["--heap-fixed", fixed], ["--heap-limit", ceiling]]
}

/// `run --eval` under `bound` and `extra` runtime options.
fn limited(image: &str, bound: [&str; 2], expression: &str, extra: &[&str]) -> Output {
    let mut args = bound.to_vec();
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
const EXECUTORS: [&[&str]; 2] = [&["--reference"], &["--workers", "4"]];

/// An allocation of 64 MiB, above the limit and below the reservation.
const LARGE: &str = "(Array new: 8000000) size";

/// ADR-031 J.2: the existing fatal error, exit status 1: plain code has no other path, with or
/// without the limit. Since slice WS-K96 the main process's line is the one report: the command's
/// own, once, and no process's report beside it (ADR-011 A.1).
fn assert_fatal_out_of_memory(output: &Output, what: &str) {
    assert_eq!(output.status.code(), Some(1), "{what}: {}", stderr(output));
    let text = stderr(output);
    assert!(
        text.contains("manytalk run: fatal interpreter error: allocation failed: out of memory"),
        "{what}: {text}"
    );
    assert_eq!(
        text.matches("fatal interpreter error").count(),
        1,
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

/// ADR-032 E.8 (ADR-031 J.2's hold): `--heap-fixed` holds the heap: with 11 MiB beside the image the
/// loop's 64 MiB of garbage collects, at 512 MiB it does not, and the option's place on the command
/// line is free. Under the ceiling the rule adapts: `--heap-limit` collects the loop too, the same count
/// wherever the option stands (the reference executor's collection points are counts, E.7).
#[test]
fn the_fixed_heap_holds_the_heap_before_and_after_the_command() {
    let Some(image) = kernel() else { return };
    let collections =
        "1 to: 8000 do: [ :i | Array new: 1000 ]. RuntimeDiagnostics collections first";
    let count = |args: &[&str]| {
        let output = manytalk(args);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        stdout(&output).trim().parse::<u64>().unwrap()
    };
    let [[_, fixed], option] = bounds(image);
    let before = count(&[
        "--heap-fixed",
        fixed,
        "run",
        "--reference",
        "--image",
        image,
        "--eval",
        collections,
    ]);
    let after = count(&[
        "run",
        "--reference",
        "--image",
        image,
        "--eval",
        collections,
        "--heap-fixed",
        fixed,
    ]);
    assert!(before >= 2, "{before} collections under {fixed}");
    assert_eq!(before, after, "the same seed, wherever the option stands");
    let ceiling = |at_end: bool| {
        let run = [
            "run",
            "--reference",
            "--image",
            image,
            "--eval",
            collections,
        ];
        count(&if at_end {
            [&run[..], &option[..]].concat()
        } else {
            [&option[..], &run[..]].concat()
        })
    };
    let (first, second) = (ceiling(false), ceiling(true));
    assert!(first >= 1, "{first} collections under a ceiling");
    assert_eq!(first, second, "the same seed, wherever the option stands");
    let large = count(&[
        "--heap-fixed",
        "512M",
        "run",
        "--reference",
        "--image",
        image,
        "--eval",
        collections,
    ]);
    assert_eq!(large, 0, "no collection under 512 MiB");
}

/// ADR-032 E.8 (ADR-031 J.2): a ceiling or a fixed heap below what the image needs is a usage
/// error, exit status 2, reported at open with the image's size in the option's unit — both
/// semispaces for the ceiling —, for each command that takes the option.
#[test]
fn a_size_below_the_image_is_a_usage_error_naming_its_size() {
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
        for (option, what) in [
            ("--heap-limit", "heap limit"),
            ("--heap-fixed", "fixed heap"),
        ] {
            let args = [&[option, "1M"], command].concat();
            let output = manytalk(&args);
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(2), "{args:?}: {text}");
            assert!(
                text.contains(&format!(
                    "the {what} of 1048576 bytes is below what the image needs:"
                )),
                "{args:?}: {text}"
            );
            assert!(!text.contains("panicked"), "{args:?}: {text}");
        }
    }
}

/// ADR-033 G.2 (slice WS-FC2b, found by 0.6.0's release gate): a fixed heap above the semispace's
/// words but below what the image needs with the frozen code region is refused naming what the
/// image needs with the region counted once — at `on` as at `off`, more than the fixed heap and
/// within a MiB of each other —, where at `on` the figure named the semispace's words alone (1 MiB
/// of a 17 MiB image, "16 MiB below 1 MiB").
#[test]
fn a_fixed_heap_below_the_image_names_what_it_needs_at_both_settings() {
    let Some(image) = kernel() else { return };
    let limit: u64 = 16 << 20;
    let needs = |setting: &str| -> u64 {
        let output = manytalk(&[
            "--heap-fixed",
            "16M",
            "--gc-frozen-code",
            setting,
            "run",
            "--image",
            image,
            "--eval",
            "3",
        ]);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "{setting}: {text}");
        let prefix = format!("the fixed heap of {limit} bytes is below what the image needs: ");
        let at = text
            .find(&prefix)
            .unwrap_or_else(|| panic!("{setting}: {text}"));
        let figure: String = text[at + prefix.len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        figure
            .parse()
            .unwrap_or_else(|_| panic!("{setting}: {text}"))
    };
    let (on, off) = (needs("on"), needs("off"));
    assert!(on > limit && off > limit, "on {on}, off {off}");
    assert!(on.abs_diff(off) < 1 << 20, "on {on}, off {off}");
}

/// ADR-032 E.8, E.9 (the review's minor finding 9; "to be verified by WS-R1P.3"): `--heap-limit`
/// may go beyond a quarter of physical memory and past today's 32 GiB — a ceiling of 64 GiB opens
/// and runs, its reservation address space alone, but on a small Linux machine, which may refuse it —, and a ceiling the system refuses to reserve is
/// a usage error naming the refusal, never an abort: 4095 GiB a semispace, twice, is granted or
/// refused as the system decides, and either way the command ends in order.
#[test]
fn a_ceiling_beyond_a_quarter_opens_and_a_refused_one_is_a_usage_error() {
    let Some(image) = kernel() else { return };
    let output = manytalk(&[
        "--heap-limit",
        "64G",
        "run",
        "--image",
        image,
        "--eval",
        "3 + 4",
    ]);
    let text = stderr(&output);
    if cfg!(target_os = "linux") && output.status.code() == Some(2) {
        // Each of the two semispaces is one mapping of 64 GiB, and Linux by its default refuses one that is
        // larger than memory and swap (E.9): in order, and only for want of memory.
        assert!(
            text.contains("the system refused to reserve") && text.contains("--heap-limit"),
            "{text}"
        );
        let memory =
            std::fs::read_to_string("/proc/meminfo").expect("Linux says how much memory it has");
        let gib: u64 = ["MemTotal:", "SwapTotal:"]
            .iter()
            .filter_map(|name| memory.lines().find_map(|line| line.strip_prefix(name)))
            .filter_map(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            .sum::<u64>()
            >> 20;
        assert!(
            gib <= 64,
            "refused with {gib} GiB of memory and swap: {text}"
        );
        // On standard error itself, since libtest keeps what a passing test prints.
        let line = format!(
            "not run on this system: a heap ceiling of 64 GiB: Linux refuses it with {gib} GiB of memory and swap\n"
        );
        std::io::Write::write_all(&mut std::io::stderr(), line.as_bytes()).unwrap();
    } else {
        assert_eq!(output.status.code(), Some(0), "{text}");
        assert_eq!(stdout(&output).trim(), "7");
    }
    let output = manytalk(&[
        "--heap-limit",
        "4095G",
        "run",
        "--image",
        image,
        "--eval",
        "3 + 4",
    ]);
    let text = stderr(&output);
    match output.status.code() {
        Some(0) => assert_eq!(stdout(&output).trim(), "7"),
        Some(2) => assert!(
            text.contains("the system refused to reserve") && text.contains("--heap-limit"),
            "{text}"
        ),
        other => panic!("{other:?}: {text}"),
    }
    assert!(!text.contains("panicked"), "{text}");
}

/// ADR-031 J.2, brief point 3, ADR-032 E.8: `test` reads each option on its own path: it passes
/// under a bound the image fits, and one below the image ends the command (above) before any test
/// runs.
#[test]
fn the_test_command_runs_under_the_ceiling_and_the_fixed_heap() {
    let Some(image) = kernel() else { return };
    for (executor, bound) in EXECUTORS
        .into_iter()
        .flat_map(|e| [(e, ["--heap-fixed", "64M"]), (e, ["--heap-limit", "128M"])])
    {
        let mut args = bound.to_vec();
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
        for bound in bounds(image) {
            let output = limited(image, bound, LARGE, executor);
            assert_fatal_out_of_memory(&output, "large");
            assert_eq!(requested_words(&output), 8_000_002);
            let output = limited(image, bound, fill, executor);
            assert_fatal_out_of_memory(&output, "fill");
            assert_eq!(requested_words(&output), 1002);
            assert_fatal_out_of_memory(&limited(image, bound, attempt, executor), "attempt");
        }
    }
}

/// ADR-031 J.2 as amended: an allocation made by a bytecode, a block closure, ends the same way.
/// The presized list leaves `add:` nothing to allocate, so the small request is the closure's:
/// a million slots under the fixed heap, 3 million under the ceiling, whose bound C′ holds about
/// twice as many closures under `auto` (ADR-034 C.1; slice WS-RC2). The list has to fit beside the
/// kernel image and to outlast the closures: from 0.3 to 1.4 million slots do under the fixed heap.
#[test]
fn a_bytecode_allocation_at_the_limit_is_the_existing_fatal_error() {
    let Some(image) = kernel() else { return };
    for (bound, presized) in bounds(image).into_iter().zip([1_000_000, 3_000_000]) {
        let closures = format!(
            "| list | list := OrderedCollection new: {presized}. \
             [ true ] whileTrue: [ list add: [ list size ] ]. 1"
        );
        let output = limited(image, bound, &closures, &[]);
        assert_fatal_out_of_memory(&output, "closures");
        assert!(requested_words(&output) < 32, "{}", stderr(&output));
    }
}

/// The semispace capacity an out-of-memory report names: the logical threshold after the last
/// collection, the bound in force at out of memory.
fn capacity_words(output: &Output) -> usize {
    let text = stderr(output);
    let (_, rest) = text.split_once("semispace capacity ").expect("the report");
    let (words, _) = rest.split_once(" words").expect("the report");
    words.parse().expect("a word count")
}

/// ADR-034 E.4 (`heap_limit.rs`' first check; slice WS-RC2): under a ceiling of 43 MiB beside the
/// image a live set of 38 MiB beside it — 5 000 Arrays of 1 000 slots —, above the half a copy
/// holds, runs under `auto`, the default, which switched once (B.2) and compacts the collection
/// requested after it, whose copy would not fit, and is out of memory under `--gc-compact never`,
/// the copy alone; under both executors.
#[test]
fn a_live_set_above_half_the_ceiling_runs_under_auto_and_is_out_of_memory_under_never() {
    let Some(image) = kernel() else { return };
    let keep = "| keep c | keep := (1 to: 5000) collect: [ :i | Array new: 1000 ]. \
                RuntimeDiagnostics collectGarbage. c := RuntimeDiagnostics compactions. \
                (keep size = 5000) & ((c at: 1) > 0) & ((c at: 8) = #auto) & ((c at: 9) = 1)";
    let [_, ceiling] = bounds(image);
    for executor in EXECUTORS {
        let output = limited(image, ceiling, keep, executor);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{executor:?}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output).trim(), "true", "{executor:?}");
        let never = [executor, &["--gc-compact", "never"]].concat();
        assert_fatal_out_of_memory(&limited(image, ceiling, keep, &never), "never");
    }
}

/// ADR-034 E.4, C.1 (`heap_limit.rs`' second check; slice WS-RC2): out of memory falls at C′ — a
/// heap filled under a ceiling reports its capacity at C′ — since slice WS-RC6 the ceiling
/// less the shadow pool, a buffer for each copy thread the machine allows, at most a 128th of the
/// ceiling, and less the side tables' 352 bytes per region: of 64 MiB 8 152 026 words on the
/// release machine (15 buffers), 8 148 016 where the machine allows 16 copy threads or more
/// (8 208 250 before) —, where `--gc-compact never` reports it at half the ceiling, 4 194 304 words —, the
/// request that does not fit the fill's; and the heap's switch is said by `compactions`, read
/// under a lease that catches the exhaustion. The bound is the machine's: no `--gc-threads` pin is
/// needed (the re-check's m1). At `--gc-frozen-code on`, the default since slice WS-FC4 (D136),
/// both bounds are taken over the ceiling less the frozen region's words (ADR-033 G.2; ADR-034's
/// amendment of slice WS-FC1), which `RuntimeDiagnostics frozenCode` reads (none on Windows until
/// slice WS-FC2); at `off` they are the base's.
#[test]
fn out_of_memory_falls_at_c_prime() {
    let Some(image) = kernel() else { return };
    let pool = mt_heap::HeapConfig::with_ceiling(64 << 17).shadow_pool_words();
    let c_prime = mt_heap::compact::compacting_bound_words(64 << 17, pool);
    match pool / mt_heap::compact::SHADOW_BUFFER_WORDS {
        15 => assert_eq!(c_prime, 8_152_026, "the release machine's"),
        16 => assert_eq!(c_prime, 8_148_016, "16 copy threads or more"),
        _ => {}
    }
    // The runs take 96 MiB: half of 64, what `never` has, is no longer more than the kernel needs
    // without the frozen region. That grows by half a MiB at a time: 32 MiB and 16 bytes on 2027-01-01.
    let ceiling = 96 << 17;
    let pool = mt_heap::HeapConfig::with_ceiling(ceiling).shadow_pool_words();
    let words = limited(
        image,
        ["--heap-limit", "96M"],
        "RuntimeDiagnostics frozenCode at: 2",
        &["--gc-frozen-code", "on"],
    );
    let region: usize = stdout(&words)
        .lines()
        .last()
        .and_then(|line| line.trim().parse().ok())
        .expect("the region's words");
    let fill = "| list | list := OrderedCollection new: 100000. \
                [ true ] whileTrue: [ list add: (Array new: 1000) ]. 1";
    for (setting, held) in [("off", ceiling), ("on", ceiling - region)] {
        let c_prime = mt_heap::compact::compacting_bound_words(held, pool);
        for executor in EXECUTORS {
            let what = format!("{setting}, {executor:?}");
            let at = [executor, &["--gc-frozen-code", setting]].concat();
            let output = limited(image, ["--heap-limit", "96M"], fill, &at);
            assert_fatal_out_of_memory(&output, "auto");
            assert_eq!(requested_words(&output), 1002, "{what}");
            assert_eq!(capacity_words(&output), c_prime, "{what}: at C'");
            let never = [&at[..], &["--gc-compact", "never"]].concat();
            let output = limited(image, ["--heap-limit", "96M"], fill, &never);
            assert_fatal_out_of_memory(&output, "never");
            assert_eq!(capacity_words(&output), held / 2, "{what}: at C/2");
        }
    }
}

/// ADR-034 C.3, E.1 (`--heap-fixed` under `always`; slice WS-RC2): the fixed heap's loop collects
/// at the same collection points, under the reference executor, whether it copies (`auto`, which copies a fixed heap) or compacts
/// (`always`) — the iterations at which the collection count moved, compared one by one (the
/// review's n5) —, and under `always` every collection compacted, its side tables held over the
/// carved words alone — at most about 2.2 % of the fixed heap's words, and since slice WS-RC6 the
/// shadow pool beside them, at most a 128th —, the idle semispace never
/// touched (`mt-heap`'s `a_fixed_heap_under_always_holds_about_1_02_times_its_size` reads the
/// pages).
#[test]
fn the_fixed_heap_under_always_compacts_at_the_copys_collection_points() {
    let Some(image) = kernel() else { return };
    let doit = "| points var last c | points := OrderedCollection new. \
                last := RuntimeDiagnostics collections first. \
                1 to: 8000 do: [ :i | | now | Array new: 1000. \
                    now := RuntimeDiagnostics collections first. \
                    now = last ifFalse: [ points add: i. last := now ] ]. \
                c := RuntimeDiagnostics compactions. \
                { c first. c last. points size. points asArray }";
    let [[_, fixed], _] = bounds(image);
    let run = |setting: &str| {
        let output = manytalk(&[
            "--heap-fixed",
            fixed,
            "--gc-compact",
            setting,
            "run",
            "--reference",
            "--image",
            image,
            "--eval",
            doit,
        ]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{setting}: {}",
            stderr(&output)
        );
        stdout(&output)
            .split(|c: char| !c.is_ascii_digit())
            .filter(|w| !w.is_empty())
            .map(|w| w.parse::<u64>().unwrap())
            .collect::<Vec<u64>>()
    };
    let copied = run("auto");
    let compacted = run("always");
    // { compactions. side table words. the points' count. the points ... }
    let points = |v: &[u64]| v[3..].to_vec();
    assert_eq!(copied.len(), 3 + copied[2] as usize, "{copied:?}");
    assert!(copied[2] >= 2, "{copied:?}");
    assert_eq!(copied[0], 0, "auto copies a fixed heap: {copied:?}");
    assert_eq!(
        points(&compacted),
        points(&copied),
        "the same collection points"
    );
    assert!(
        compacted[0] >= compacted[2],
        "every collection compacted: {compacted:?}"
    );
    let side_words = compacted[1];
    let held = common::mib_beside(image, FIXED_ROOM) << 17;
    assert!(
        side_words > 0 && side_words <= held * 22 / 1000 + held / 128,
        "{side_words} words of side tables"
    );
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
        for bound in bounds(image) {
            let output = limited(image, bound, lease, executor);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(stdout(&output).trim(), "#ResourceExhausted");
        }
    }
}

/// ADR-031 J.2 as amended, §27.6.1: a process keeps a copy of the name it gives itself (`Process >>
/// name:`). Where the heap refuses the copy, the process gets `ResourceExhausted`, outside a transaction
/// and inside one, and has its old name.
#[test]
fn a_name_whose_copy_the_heap_refuses_is_resource_exhausted() {
    let Some(image) = kernel() else { return };
    for executor in EXECUTORS {
        // Room for the String and not for a second one.
        for (bound, bytes) in bounds(image).into_iter().zip([7_000_000, 28_000_000]) {
            for (before, after) in [("", ""), ("Transaction atomic: [", "]")] {
                let name = format!(
                    "| text process var refused | process := Processor activeProcess. \
                     process name: 'before'. text := (String basicNew: {bytes}) complete. \
                     {before} refused := [ process name: text. #taken ] \
                         on: ResourceExhausted do: [ :e | e return: e class name ]. \
                     refused asString , ' ' , process name {after}"
                );
                let output = limited(image, bound, &name, executor);
                assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
                assert_eq!(stdout(&output).trim(), "'ResourceExhausted before'");
            }
        }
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
        for bound in bounds(image) {
            let output = limited(image, bound, settle, executor);
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(stdout(&output).trim(), "#settled");
        }
    }
}

/// The executors a process's fatal error is reported under (slice WS-K96): the reference executor
/// and four parallel workers, the JIT off and on.
const EVERY_EXECUTOR: [&[&str]; 3] = [
    &["--reference"],
    &["--workers", "4", "--jit", "off"],
    &["--workers", "4", "--jit", "on"],
];

/// [`limited`] held to a minute: a run still going then is killed and fails the test, so that a
/// program waiting for a process that never settles fails instead of hanging the suite.
fn limited_within(image: &str, bound: [&str; 2], expression: &str, extra: &[&str]) -> Output {
    use std::io::Read;
    use std::time::{Duration, Instant};
    let mut args = bound.to_vec();
    args.extend_from_slice(extra);
    args.extend_from_slice(&["run", "--image", image, "--eval", expression]);
    let mut child = common::manytalk_command()
        .args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the manytalk binary runs");
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    };
    let out = read(Box::new(child.stdout.take().unwrap()));
    let err = read(Box::new(child.stderr.take().unwrap()));
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "{args:?}: still running after 60 s, killed: {}",
                String::from_utf8_lossy(&err.join().unwrap())
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let output = Output {
        status,
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
    };
    assert!(
        !stderr(&output).contains("panicked"),
        "{expression}: {}",
        stderr(&output)
    );
    output
}

/// The one line of `text` that reports a process's fatal error (slice WS-K96).
fn process_report(text: &str) -> &str {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("fatal interpreter error"))
        .collect();
    assert_eq!(lines.len(), 1, "one report: {text}");
    lines[0]
}

/// ADR-011 A.1's "settle(pid, process, VmFault(e)); report" (slice WS-K96; found by WS-K95): a
/// Task that runs out of memory outside a lease ends with the fatal error, which is reported on
/// standard error — its pid, that it is a Task, the words requested and the capacity — where it was
/// dropped before; the Task still settles `Failed`, so the program waiting for it goes on and the
/// command ends with the program's answer; under every executor.
#[test]
fn a_task_out_of_memory_reports_its_fatal_error() {
    let Some(image) = kernel() else { return };
    let task = "| t | t := Task execute: [ (Array new: 8000000) size ]. \
                t awaitOutcome. t observation state";
    for executor in EVERY_EXECUTOR {
        let output = limited_within(image, bounds(image)[0], task, executor);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{executor:?}: {text}");
        assert_eq!(stdout(&output).trim(), "#failed", "{executor:?}");
        let line = process_report(&text);
        let (_, rest) = line
            .split_once("fatal interpreter error in process ")
            .unwrap_or_else(|| panic!("{executor:?}: {line}"));
        let (pid, rest) = rest.split_once(' ').expect("the pid");
        assert!(pid.parse::<u64>().is_ok(), "{executor:?}: {line}");
        assert!(
            rest.starts_with(
                "(a Task): allocation failed: out of memory: 8000002 words requested, \
                 semispace capacity "
            ),
            "{executor:?}: {line}"
        );
        assert!(capacity_words(&output) > 0, "{executor:?}: {line}");
    }
}

/// The same for an actor's turn (slice WS-K96): a request's turn that runs out of memory is
/// reported naming its actor and selector, and its requester learns the failure; a one-way turn's
/// as well, beside the actor's own report of the failed message, and the actor goes on with its
/// next message.
#[test]
fn an_actor_turn_out_of_memory_reports_its_fatal_error() {
    let Some(image) = kernel() else { return };
    let spawn =
        "Actor spawn: OrderedCollection with: (ActorSpec build: [ :spec | spec name: 'hog' ])";
    let request = format!(
        "| c t | c := {spawn}. \
         t := c reference request: #makeRoomAtLast: with: 4000000. \
         t awaitOutcome. t observation state"
    );
    let one_way = format!(
        "| c | c := {spawn}. \
         c reference send: #makeRoomAtLast: with: 4000000. \
         (c reference request: #size) value"
    );
    let turn = "(a turn of actor 'hog' for #makeRoomAtLast:): allocation failed: out of memory: \
                8000002 words requested";
    for executor in EVERY_EXECUTOR {
        for (program, answer) in [(&request, "#failed"), (&one_way, "0")] {
            let output = limited_within(image, bounds(image)[0], program, executor);
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(0), "{executor:?}: {text}");
            assert_eq!(
                stdout(&output).lines().last().map(str::trim),
                Some(answer),
                "{executor:?}: {}",
                stdout(&output)
            );
            if program == &one_way {
                // D199: the actor's reporter is told `ResourceExhausted`.
                assert!(
                    stdout(&output).contains(
                        "actor 'hog': #makeRoomAtLast: failed: ResourceExhausted: process "
                    ),
                    "{executor:?}: {}",
                    stdout(&output)
                );
            }
            let line = process_report(&text);
            let (_, rest) = line
                .split_once("fatal interpreter error in process ")
                .unwrap_or_else(|| panic!("{executor:?}: {line}"));
            let (pid, rest) = rest.split_once(' ').expect("the pid");
            assert!(pid.parse::<u64>().is_ok(), "{executor:?}: {line}");
            assert!(rest.starts_with(turn), "{executor:?}: {line}");
        }
    }
}

/// The administrator's decision of 2026-12-17 (D199; slice WS-K96): a process other than the main
/// one that runs out of memory outside a lease is a resource failure its creator catches where it
/// observes it — `ResourceExhausted` from a Task's or a `future`'s `value` and from an actor's
/// reply, a typed `ResourceExhausted` entry in a `ScopeFailure` or a `CollectionFailure` —, also
/// when the process filled the heap itself, so that nothing of the failure could be allocated
/// before it was gone; its report is printed as before. An element count beyond what any object
/// may have is the same failure (until 0.10 it was the minimal `#vmFault`). Under every executor,
/// each run held to a minute; the main process's out-of-memory is the command's fatal error, exit
/// status 1 (the tests above).
#[test]
fn out_of_memory_in_a_process_is_resource_exhausted_where_it_was_created() {
    let Some(image) = kernel() else { return };
    let caught = |expression: &str| {
        format!(
            "[ {expression}. #noError ] on: ResourceExhausted do: [ :e | e return: e class name ]"
        )
    };
    let task = caught("(Task execute: [ (Array new: 8000000) size ]) value");
    let fill = caught(
        "(Task execute: [ | list | list := OrderedCollection new: 100000. \
         [ true ] whileTrue: [ list add: (Array new: 1000) ] ]) value",
    );
    let future = caught("[ (Array new: 8000000) size ] future value");
    let fork =
        "[ TaskScope run: [ :scope | scope fork: [ (Array new: 8000000) size ]. scope join ] ] \
                on: ScopeFailure do: [ :e | e return: e failures first tag ]"
            .to_string();
    let collect = "[ #(1 2) parallelCollect: [ :x | \
                   x = 2 ifTrue: [ (Array new: 8000000) size ] ifFalse: [ x ] ] ] \
                   on: CollectionFailure do: [ :e | e return: e failures first tag ]"
        .to_string();
    let actor = caught(
        "((Actor spawn: OrderedCollection with: (ActorSpec build: [ :spec | spec name: 'hog' ])) \
         reference request: #makeRoomAtLast: with: 4000000) value",
    );
    let words = |line: &str| {
        let (_, rest) = line.split_once("out of memory: ").expect("the report");
        let (words, _) = rest.split_once(" words requested").expect("the report");
        words.parse::<usize>().expect("a word count")
    };
    let cases: [(&str, &String, &str, usize); 6] = [
        ("task", &task, "#ResourceExhausted", 8_000_002),
        ("fill", &fill, "#ResourceExhausted", 1002),
        ("future", &future, "#ResourceExhausted", 8_000_002),
        ("fork", &fork, "#ResourceExhausted", 8_000_002),
        ("collect", &collect, "#ResourceExhausted", 8_000_002),
        ("actor", &actor, "#ResourceExhausted", 8_000_002),
    ];
    for executor in EVERY_EXECUTOR {
        for (what, program, answer, requested) in cases {
            let output = limited_within(image, bounds(image)[0], program, executor);
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(0), "{what} {executor:?}: {text}");
            assert_eq!(
                stdout(&output).lines().last().map(str::trim),
                Some(answer),
                "{what} {executor:?}: {}",
                stdout(&output)
            );
            let line = process_report(&text);
            assert!(
                line.starts_with("fatal interpreter error in process "),
                "{what} {executor:?}: {line}"
            );
            assert_eq!(words(line), requested, "{what} {executor:?}: {line}");
        }
        // The outcome's description is typed and names the process that ran out as its origin;
        // `exception` answers the reconstruction, whose text names it too.
        let described = "| t d | t := Task execute: [ (Array new: 8000000) size ]. \
                         d := t awaitOutcome failureDescription. \
                         { d tag. d isTyped. d origin. t exception class name. t exception messageText }";
        let output = limited_within(image, bounds(image)[0], described, executor);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{executor:?}: {text}");
        let line = process_report(&text);
        let (_, rest) = line
            .split_once("fatal interpreter error in process ")
            .unwrap_or_else(|| panic!("{executor:?}: {line}"));
        let (pid, _) = rest.split_once(' ').expect("the pid");
        assert_eq!(
            stdout(&output).trim(),
            format!(
                "#(#ResourceExhausted true {pid} #ResourceExhausted \
                 'process {pid} ran out of memory outside an allocation lease')"
            ),
            "{executor:?}"
        );
        // One longer than any object may be: the same failure, and its report says so.
        let too_long = caught("(Task execute: [ (Array new: (1 bitShift: 41)) size ]) value");
        let output = limited_within(image, bounds(image)[0], &too_long, executor);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{executor:?}: {text}");
        assert_eq!(
            stdout(&output).lines().last().map(str::trim),
            Some("#ResourceExhausted"),
            "{executor:?}"
        );
        assert!(
            process_report(&text).contains("exceeds the allocation limit"),
            "{executor:?}: {text}"
        );
    }
}

/// §27.6.8 (F-34.3-908 beside its test in the corpus): a child that has borrowed storage and fills the heap
/// outside a lease ends with `ResourceExhausted` at the scope of its creator, and the storage is its owner's
/// again. Its cleanup blocks do not run, as `docs/use/cli.md` says of `--heap-limit`; after an error that the child
/// signals they do.
#[test]
fn a_child_out_of_memory_returns_its_loan_and_runs_no_cleanup() {
    let Some(image) = kernel() else { return };
    let program = |last: &str| {
        format!(
            "| control cells outcome | control := SharedStorage managedSize: 3 initial: nil. \
             cells := control readWrite. \
             outcome := [ TaskScope run: [ :scope | \
                 scope fork: [ :authority | [ cells at: 1 put: #inside. {last} ] \
                         ensure: [ cells at: 2 put: #cleanup ] ] \
                     under: (BorrowRequest exclusive: control footprint). \
                 scope join. #noFailure ] ] \
                 on: ScopeFailure do: [ :e | e return: e failures first tag ]. \
             cells at: 3 put: #after. {{ outcome. cells at: 1. cells at: 2. cells at: 3 }}"
        )
    };
    let cases = [
        (
            program("(Array new: 8000000) size"),
            "#(#ResourceExhausted #inside nil #after)",
        ),
        (
            program(
                "[ | list | list := OrderedCollection new: 100000. \
                 [ true ] whileTrue: [ list add: (Array new: 1000) ] ] value",
            ),
            "#(#ResourceExhausted #inside nil #after)",
        ),
        (
            program("ZeroDivide signal"),
            "#(#ZeroDivide #inside #cleanup #after)",
        ),
    ];
    for executor in EVERY_EXECUTOR {
        for (program, answer) in &cases {
            let output = limited_within(image, bounds(image)[0], program, executor);
            assert_eq!(
                output.status.code(),
                Some(0),
                "{executor:?}: {}",
                stderr(&output)
            );
            assert_eq!(
                stdout(&output).lines().last().map(str::trim),
                Some(*answer),
                "{executor:?}: {program}"
            );
        }
    }
}

/// D199 for a transactional operation's member (slice WS-K96; the review RV-K96): inside
/// `Transaction atomic:` a member of `parallelCollect:`, `parallelDo:` or
/// `parallelReduceFixed:initial:` that runs out of memory is a typed `ResourceExhausted` entry of
/// the failure its owner meets — the operation's delivery inside the attempt is the member's only
/// observation, a wait on a future being refused there —, also when the transaction then aborts
/// and its attempt's allocations, the description among them, are discarded; under every
/// executor, each run held to a minute.
#[test]
fn a_transactional_member_out_of_memory_is_resource_exhausted_to_its_owner() {
    let Some(image) = kernel() else { return };
    let hog = "[ :x | x = 2 ifTrue: [ (Array new: 8000000) size ] ifFalse: [ x ] ]";
    let entry = "[ :e | e return: { e failures first tag. e failures first isTyped } ]";
    let collect = format!(
        "Transaction atomic: [ [ #(1 2) parallelCollect: {hog} ] \
         on: CollectionFailure do: {entry} ]"
    );
    let each = format!(
        "Transaction atomic: [ [ #(1 2) parallelDo: {hog} ] on: CollectionFailure do: {entry} ]"
    );
    let reduce = format!(
        "Transaction atomic: [ [ #(1 2) parallelReduceFixed: [ :a :b | \
         b = 2 ifTrue: [ (Array new: 8000000) size ] ifFalse: [ a + b ] ] initial: 0 ] \
         on: ReductionFailure do: {entry} ]"
    );
    let aborted = format!(
        "[ Transaction atomic: [ | tag | \
         tag := [ #(1 2) parallelCollect: {hog} ] \
             on: CollectionFailure do: [ :e | e return: e failures first tag ]. \
         Error signal: tag ] ] on: Error do: [ :e | e return: e messageText asString ]"
    );
    let cases = [
        ("collect", &collect, "#(#ResourceExhausted true)"),
        ("do", &each, "#(#ResourceExhausted true)"),
        ("reduce", &reduce, "#(#ResourceExhausted true)"),
        ("aborted", &aborted, "'ResourceExhausted'"),
    ];
    for executor in EVERY_EXECUTOR {
        for (what, program, answer) in cases {
            let output = limited_within(image, bounds(image)[0], program, executor);
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(0), "{what} {executor:?}: {text}");
            assert_eq!(
                stdout(&output).lines().last().map(str::trim),
                Some(answer),
                "{what} {executor:?}: {}",
                stdout(&output)
            );
            assert!(
                text.lines().any(
                    |line| line.starts_with("fatal interpreter error in process ")
                        && line.contains(
                            "(an invocation of a structured operation): allocation \
                                      failed: out of memory: 8000002 words requested"
                        )
                ),
                "{what} {executor:?}: {text}"
            );
        }
    }
}

/// `bitShift:` to the left, whose answer is as long as its argument says (§27.6.1): where the bound has no
/// room for it, the method signals an `Error` that says so, which a handler takes in the main process and in
/// a task alike, and the program goes on. One that has room is answered under the same bound.
#[test]
fn a_shift_beyond_the_limit_is_an_error_that_a_handler_takes() {
    let Some(image) = kernel() else { return };
    // 64 MB, as `LARGE`.
    const SHIFT: &str = "(1 bitShift: 512000000) bitAnd: 1";
    const TEXT: &str = "no room for the answer of bitShift: 512000000";
    let caught = format!("[ {SHIFT} ] on: Error do: [ :e | e return: e messageText ]");
    let in_a_task = format!("(Task execute: [ {caught} ]) value");
    let goes_on = format!("({caught}) size + ((1 bitShift: 800000) bitShift: -799999)");
    for executor in EXECUTORS {
        for bound in bounds(image) {
            for (program, answer) in [
                (&caught, format!("'{TEXT}'")),
                (&in_a_task, format!("'{TEXT}'")),
                (&goes_on, (TEXT.len() + 2).to_string()),
            ] {
                let output = limited(image, bound, program, executor);
                assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
                assert_eq!(stdout(&output).trim(), answer, "{}", stderr(&output));
            }
            let output = limited(image, bound, SHIFT, executor);
            assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
            assert!(stderr(&output).contains(TEXT), "{}", stderr(&output));
        }
    }
}

/// §27.6.1: an answer of arithmetic that has no room is an `Error` that says so, whatever the selector, and
/// not the error of a wrong argument or of a zero divisor; the program goes on. A product longer than the
/// whole heap is refused before it is computed, which would take hours here.
#[test]
fn arithmetic_without_room_is_an_error_that_a_handler_takes() {
    let Some(image) = kernel() else { return };
    let refused =
        |bound: [&str; 2], number: &str, selector: &str, with: &str, executor: &[&str]| {
            let program = format!(
                "| a | a := {number}. \
             [ (a {selector} {with}) class ] on: Error do: [ :e | e return: e messageText ]"
            );
            let output = limited_within(image, bound, &program, executor);
            assert_eq!(
                output.status.code(),
                Some(0),
                "{program}: {}",
                stderr(&output)
            );
            assert_eq!(
                stdout(&output).trim(),
                format!("'no room to compute {selector}'"),
                "{program}: {}",
                stderr(&output)
            );
        };
    let [fixed, ceiling] = bounds(image);
    for executor in EXECUTORS {
        // 8 MB, of which the fixed heap has room for one beside the image and not for two.
        for (selector, with) in [
            ("+", "1"),
            ("-", "1"),
            ("*", "3"),
            ("//", "3"),
            ("quo:", "3"),
            ("bitOr:", "1"),
            ("bitXor:", "1"),
        ] {
            refused(fixed, "1 bitShift: 64000000", selector, with, executor);
        }
    }
    // A little more than half of the ceiling.
    let mib = common::mib_beside(image, CEILING_ROOM) / 2 + 1;
    refused(
        ceiling,
        &format!("1 bitShift: {}", mib << 23),
        "*",
        "a",
        &[],
    );
}

/// ADR-003's amendment "the bound of a process's stacks": at this small ceiling a recursion is found after
/// some hundred thousand levels, whichever process it runs in, and the program goes on. It would end by
/// itself at two million.
#[test]
fn a_recursion_past_the_ceiling_ends_its_process_and_not_the_program() {
    let Some(image) = kernel() else { return };
    let [_, ceiling] = bounds(image);
    let rec =
        "| var r | r := nil. r := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n - 1) ] ].";
    for executor in [
        &["--reference"][..],
        &["--parallel"][..],
        &["--parallel", "--jit", "off"][..],
        &["--parallel", "--workers", "4", "--level0"][..],
        &["--parallel", "--workers", "4", "--level0=broad"][..],
    ] {
        let run = |source: &str| {
            let mut args = vec!["run", "--image", image, "--eval", source];
            args.extend(ceiling);
            args.extend(executor);
            manytalk(&args)
        };
        let handled = run(&format!(
            "| f | f := [ {rec} r value: 2000000 ] future. \
             {{ [ f value ] on: ResourceExhausted do: [ :e | e messageText ]. \
                [ {rec} r value: 2000000 ] on: ResourceExhausted do: [ :e | e class name ]. 3 + 4 }}"
        ));
        assert!(
            handled.status.success(),
            "{executor:?}: {}",
            stderr(&handled)
        );
        let text = stdout(&handled);
        assert!(
            text.contains("nested calls are open, and the stack of a process ends at ")
                && text.contains("#ResourceExhausted 7"),
            "{executor:?}: {text}"
        );
        // One that waits on its way, where the bound is near: it goes on with any of the workers.
        let deepest: u32 = text
            .split_once(" nested calls are open")
            .and_then(|(before, _)| before.rsplit(|c: char| !c.is_ascii_digit()).next())
            .and_then(|levels| levels.parse().ok())
            .unwrap_or_else(|| panic!("{executor:?}: {text}"));
        let waiting = run(&format!(
            "| var r var c | r := nil. c := 0. \
             r := [ :n | (n > {} and: [ n \\\\ 100 = 0 ]) ifTrue: [ SystemClock sleepMillis: 1 ]. \
                 n = 2000000 ifTrue: [ 0 ] ifFalse: [ 1 + (r value: n + 1) ] ]. \
             c := [ [ r value: 0 ] ensure: [ c := 1 ] ] \
                 on: ResourceExhausted do: [ :e | #handled ]. c",
            deepest - 20_000
        ));
        assert_eq!(
            stdout(&waiting).trim(),
            "#handled",
            "{executor:?}: {}",
            stderr(&waiting)
        );
        // With a cleanup at each level, each of which runs, one after the other from this depth. `a` counts
        // the levels, `b` those whose protected block has begun, `c` the cleanups. The bound may be met
        // at any send of the last level: before its `ensure:` stands, so that it has no cleanup, or
        // between the `ensure:` and its block. Which one depends on the image's size to the byte.
        let cleaned = run(
            "| var r var a var b var c | r := nil. a := 0. b := 0. c := 0. \
             r := [ :n | n = 2000000 ifFalse: [ a := a + 1. \
                 [ b := b + 1. r value: n + 1 ] ensure: [ c := c + 1 ] ] ]. \
             [ r value: 0 ] on: ResourceExhausted do: [ :e | a ]. \
             a > 40000 and: [ a >= c and: [ c >= b and: [ a - b <= 1 ] ] ]",
        );
        assert_eq!(
            stdout(&cleaned).trim(),
            "true",
            "{executor:?}: {}",
            stderr(&cleaned)
        );
        // Unhandled in the main process: its failure, reported without the hundred thousand lines.
        let unhandled = run(&format!("{rec} r value: 2000000"));
        assert_eq!(unhandled.status.code(), Some(1), "{executor:?}");
        let text = stderr(&unhandled);
        assert!(
            text.contains("Unhandled ResourceExhausted: "),
            "{executor:?}: {text}"
        );
        assert!(
            text.contains(" more …") && text.lines().count() < 200,
            "{executor:?}: {text}"
        );
    }
}

/// §28.3, "Resources and time": a change of a class's layout has its room before its event, or is
/// refused with `ResourceExhausted` and nothing is changed. The walk counts dead instances too, so the
/// change collects once before it gives up: the same change passes as soon as nothing holds the
/// instances, with no collection asked for in between.
#[test]
fn a_changed_layout_has_its_room_before_or_changes_nothing() {
    let Some(image) = kernel() else { return };
    let ceiling = format!("{}M", common::mib_beside(image, 25));
    let program = "| class change report var keep before |
        class := Behavior primDefine: { #name -> #Crowded. #superclass -> #IdentityObject. #instVars -> #(#alpha) }.
        change := [ [ ((Behavior primReshape: {
            #layoutEpoch -> RuntimeDiagnostics layoutEpoch.
            #classes -> { { class. #(#alpha #beta) } } }) at: 1) at: 2 ]
                on: ResourceExhausted do: [ :e | e return: e messageText ] ].
        report := OrderedCollection new.
        keep := (1 to: 330000) asArray collect: [ :i | class basicNew instVarAt: 1 put: i; yourself ].
        before := RuntimeDiagnostics codeModificationEpoch.
        report add: change value.
        report add: class instSize.
        report add: before = RuntimeDiagnostics codeModificationEpoch.
        report add: ((1 to: keep size) allSatisfy: [ :i | ((keep at: i) instVarAt: 1) = i ]).
        keep := (keep at: 7).
        report add: change value.
        report add: class instSize.
        report add: (keep instVarNamed: #alpha).
        report add: (keep instVarNamed: #beta).
        report asArray";
    for executor in EXECUTORS {
        let output = limited(image, ["--heap-limit", &ceiling], program, executor);
        let text = stdout(&output);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let refused = "#('the instances of Crowded can''t get their new layout: ";
        assert!(text.starts_with(refused), "{executor:?}: {text}");
        assert!(text.contains("more than the heap limit"), "{text}");
        assert!(
            text.trim_end().ends_with(
                "there: start the program with a larger --heap-limit, or with none' 1 true true 1 2 7 nil)"
            ),
            "{executor:?}: {text}"
        );
    }
}

/// §28.3: a change that is made is also told. Forty classes change in one event, with a thousand methods,
/// half of which replace one with a long source, in a heap that the program has filled until the change
/// was refused, and a little more, and lets go bit by bit. It is refused, with everything as it was, until there is room for it and for the
/// records of it (`words_of_the_announcement` in `mt_interp::reshaping`); then it comes, and the notifier
/// has a record of each class and each method.
#[test]
fn a_changed_layout_is_told_or_not_made() {
    let Some(image) = kernel() else { return };
    let ceiling = format!("{}M", common::mib_beside(image, 40));
    let program = "| classes sources methods try var ballast var refused before first var told |
        classes := ((1 to: 40) collect: [ :k |
            Behavior primDefine: { #name -> ('Crowd' , k printString) asSymbol. #superclass -> #IdentityObject. #instVars -> #(#alpha) } ]) asArray.
        sources := ((1 to: 25) collect: [ :k | 'm' , k printString , ' \"' , (String new: 400 withAll: $x) , '\" ^ { self foo. self bar. Object. [ :x | x baz ] }' ]) asArray.
        classes do: [ :class | 1 to: 25 by: 2 do: [ :k | | method |
            method := MethodCompiler compile: (sources at: k) in: class.
            class addSelector: method selector withMethod: method ] ].
        methods := OrderedCollection new.
        classes do: [ :class | sources do: [ :source | methods add: { class. MethodCompiler modelFor: source in: class. source. #told } ] ].
        SystemChangeNotifier flush.
        try := [ :check | [ Behavior primReshape: {
                #layoutEpoch -> RuntimeDiagnostics layoutEpoch.
                #classes -> (classes collect: [ :class | { class. #(#beta #alpha) } ]).
                #methods -> methods asArray.
                #check -> check }. true ] on: ResourceExhausted do: [ :e | e return: false ] ].
        before := RuntimeDiagnostics codeModificationEpoch.
        ballast := nil.
        refused := 0.
        #(200000 20000 2000) do: [ :words |
            [ try value: true ] whileTrue: [ ballast := { Array new: words. ballast } ].
            refused := refused + 1.
            words = 2000 ifFalse: [ ballast := (ballast at: 2) ] ].
        1 to: 4 do: [ :k | ballast := { Array new: 2000. ballast } ].
        [ try value: false ] whileFalse: [
            (RuntimeDiagnostics codeModificationEpoch = before and: [ classes allSatisfy: [ :class | class instSize = 1 ] ])
                ifFalse: [ Error signal: 'refused, and changed' ].
            refused := refused + 1.
            ballast := (ballast at: 2) ].
        first := RuntimeDiagnostics codeModificationEpoch.
        SystemChangeNotifier flush.
        told := 0.
        classes do: [ :class | sources withIndexDo: [ :source :k |
            (SystemChangeNotifier lastChangeEpochOf: class name asSymbol side: #instance selector: ('m' , k printString) asSymbol) = first
                ifTrue: [ told := told + 1 ] ] ].
        { refused > 3. first - before. told. classes allSatisfy: [ :class | class instSize = 2 ] }";
    // It takes more steps than `--reference` gives an evaluation.
    for workers in ["1", "4"] {
        let executor = &["--workers", workers];
        let output = limited(image, ["--heap-limit", &ceiling], program, executor);
        let text = stdout(&output);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(text.trim(), "#(true 1 1000 true)", "{executor:?}");
    }
}

/// §28.3: a change of a class's layout that the heap has no room for is refused, and leaves nothing behind that
/// the next one could meet: the methods that came with it ended the program there (slice WS-LY9).
#[test]
fn a_change_of_a_layout_without_room_is_refused_and_the_next_one_is_made() {
    let Some(image) = kernel() else { return };
    let program = "| t class twin one var kept change answers |
        t := LayoutChangeTest new.
        class := t define: #NoRoom instVars: #(#alpha) classVars: #().
        twin := t define: #NoRoom instVars: #(#alpha #beta #gamma) classVars: #().
        one := class new instVarNamed: #alpha put: 7; yourself.
        kept := (1 to: 1500000) collect: [ :i | class new ].
        change := [ :names :sources |
            LayoutChangeTest try: names of: class methods: sources in: twin and: #() ].
        answers := OrderedCollection new.
        answers add: (change value: #(#alpha #beta #gamma) value: #('gamma ^ [ gamma ]')).
        kept := nil.
        answers add: (change value: #(#zero #alpha) value: #()).
        answers add: (one instVarNamed: #alpha); add: class instSize.
        answers asArray";
    let output = limited(image, ["--heap-limit", "120M"], program, &[]);
    let text = stdout(&output);
    assert!(
        text.contains("#(#ResourceExhausted 0 7 2)"),
        "{text}{}",
        stderr(&output)
    );
}
