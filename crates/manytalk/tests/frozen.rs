//! The frozen code region in the shipped build (ADR-033 stage C, G.1 to G.8, H.1 to H.3; the
//! administrator's decisions D133, D135 and D136; slices WS-Z5, WS-FC1): `--gc-frozen-code on`
//! (or `MANYTALK_GC_FROZEN_CODE=on`) has a session's load form the region, which
//! `RuntimeDiagnostics frozenCode` reads, the default since slice WS-FC4 (D136, H.4); `off` keeps
//! the heap's semispaces alone; the first collection after the load falls where the base puts it
//! at both settings (the review's M1); a heap with a region does not save (G.5). Under the
//! measuring build `frozen-knobs` the report and the floor's alternative read; under the test build
//! `frozen-verify` the region verifier passes a run under GC stress, and each seeded defect of G.8
//! is caught by the verifier that names it. On every platform since slice WS-FC2 (Windows' arm).

mod common;

use std::path::{Path, PathBuf};

use mt_boot::open_image_bytes_with;
use mt_core::Oop;
use mt_heap::{HeapConfig, ImageError, Roots, Visit};

/// Builds the kernel image from `corpus/` into a scratch directory, or `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("manytalk-frozen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("kernel.mtimage");
    if common::kernel_from_check(&image) {
        return Some(image);
    }
    let built = common::manytalk_command()
        .args([
            "build",
            corpus.to_str().unwrap(),
            "-o",
            image.to_str().unwrap(),
        ])
        .env_remove("MANYTALK_GC_STRESS")
        .env_remove("MANYTALK_GC_FROZEN_CODE")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(image)
}

/// The doit most runs evaluate: an ID observed on a region object (a method), work that
/// collects, a requested collection, the region's record.
const DOIT: &str = "| a | (Object >> #yourself) objectId. \
    a := OrderedCollection new. 1 to: 3000 do: [ :i | a add: i printString ]. \
    RuntimeDiagnostics collectGarbage. { a size. RuntimeDiagnostics frozenCode }";

/// Runs `doit` with the options `args` and the environment `env` (`MANYTALK_GC_FROZEN_CODE`
/// removed unless `env` sets it), answering whether it succeeded, its standard output and its
/// standard error.
fn run(image: &Path, doit: &str, args: &[&str], env: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = common::manytalk_command();
    command
        .args(["run", "--image", image.to_str().unwrap()])
        .args(args)
        .args(["--eval", doit])
        .env_remove("MANYTALK_GC_FROZEN_CODE");
    for (k, v) in env {
        command.env(k, v);
    }
    let out = command.output().expect("the manytalk binary runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// [`run`] held to `limit`: a run still going then is killed and fails the test as hung (slice
/// WS-K88: a seeded defect's run hung on Linux).
#[cfg(feature = "frozen-verify")]
fn run_within(
    image: &Path,
    doit: &str,
    args: &[&str],
    env: &[(&str, &str)],
    limit: std::time::Duration,
) -> (bool, String, String) {
    use std::io::Read;
    let mut command = common::manytalk_command();
    command
        .args(["run", "--image", image.to_str().unwrap()])
        .args(args)
        .args(["--eval", doit])
        .env_remove("MANYTALK_GC_FROZEN_CODE")
        .envs(env.iter().copied())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = command.spawn().expect("the manytalk binary runs");
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = read(Box::new(child.stdout.take().unwrap()));
    let err = read(Box::new(child.stderr.take().unwrap()));
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "{args:?} {env:?}: still running after {} s, killed (a hang): {}",
                limit.as_secs(),
                err.join().unwrap()
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    (status.success(), out.join().unwrap(), err.join().unwrap())
}

/// The region's record, `RuntimeDiagnostics frozenCode`, as the doit printed it:
/// `#(#on 1727628 165899 19535 12.9 21.4 1 0 26553 26549 #(13.2 3.0 0.1 7.5 1.4 1.2))` — the
/// setting, the three counts, the two times, and since slice WS-FC3 the re-forms, the declined,
/// the words reclaimed and folded, and the last re-form's pause and phases.
#[derive(Clone, Debug, PartialEq)]
struct Record {
    setting: String,
    words: u64,
    objects: u64,
    outward: u64,
    form: f64,
    load: f64,
    reforms: u64,
    declined: u64,
    reclaimed: u64,
    folded: u64,
    /// The last re-form's `{ pause. mark. select. slide. fold. copy }` in milliseconds.
    last: Vec<f64>,
}

/// Every record of the doit's last printed line, in order.
fn records(stdout: &str) -> Vec<Record> {
    let line = stdout.lines().last().unwrap_or_default();
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(at) = ["#(#on ", "#(#off "]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
    {
        let tail = &rest[at + 2..];
        let tokens: Vec<&str> = tail.split_whitespace().take(16).collect();
        assert!(tokens.len() >= 16, "a short record in {line}");
        let n = |k: usize| -> u64 {
            tokens[k]
                .trim_end_matches(')')
                .parse()
                .unwrap_or_else(|_| panic!("field {k} of {line}"))
        };
        let f = |k: usize| -> f64 {
            tokens[k]
                .trim_start_matches("#(")
                .trim_end_matches(')')
                .parse()
                .unwrap_or_else(|_| panic!("field {k} of {line}"))
        };
        out.push(Record {
            setting: tokens[0].trim_start_matches('#').to_owned(),
            words: n(1),
            objects: n(2),
            outward: n(3),
            form: f(4),
            load: f(5),
            reforms: n(6),
            declined: n(7),
            reclaimed: n(8),
            folded: n(9),
            last: (10..16).map(f).collect(),
        });
        rest = &tail[1..];
    }
    out
}

/// The last record of the doit's last printed line.
fn record(stdout: &str) -> Record {
    records(stdout)
        .pop()
        .unwrap_or_else(|| panic!("no record in {stdout}"))
}

/// H.1, H.3, H.4: on by default since slice WS-FC4 (D136), `--gc-frozen-code off` — `#off`, no
/// words, the region's cost 0.0, the whole load's time — its opt-out, and `--gc-frozen-code on`
/// forms the region at the load as the default does: most of the image's words, its outward
/// slots, the region's cost within the whole load's (the review of slice WS-FC1, m2); the doit's
/// answer the same at both settings, the ID observed on a region object (G.3's `IdTable` entries)
/// and a requested collection among its work, under both executors.
#[test]
fn the_option_forms_the_region_and_the_record_reads_it() {
    let Some(image) = kernel("record") else {
        return;
    };
    for executor in [&["--reference"][..], &["--parallel", "--workers", "4"]] {
        let (ok, out, err) = run(&image, DOIT, executor, &[]);
        assert!(ok, "{err}");
        assert!(out.contains("#(3000 #(#on "), "the default: {out}");
        let explicit = run(
            &image,
            DOIT,
            &[executor, &["--gc-frozen-code", "off"]].concat(),
            &[],
        );
        assert!(explicit.0, "{}", explicit.2);
        assert!(explicit.1.contains("#(#off 0 0 0 0.0 "), "{}", explicit.1);
        let r = record(&explicit.1);
        assert!(r.form == 0.0 && r.load > 0.0, "{}", explicit.1);
        assert_eq!(
            (r.reforms, r.reclaimed, r.folded),
            (0, 0, 0),
            "{}",
            explicit.1
        );
        let (ok, out, err) = run(
            &image,
            DOIT,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        assert!(out.contains("#(3000 #(#on "), "{out}");
        let r = record(&out);
        assert_eq!(r.setting, "on");
        assert!(
            r.words > 1_000_000,
            "the region holds most of the image: {out}"
        );
        assert!(r.objects > 100_000, "{out}");
        assert!(r.outward > 1_000, "{out}");
        assert!(r.form > 0.0 && r.load > r.form, "{out}");
        assert_eq!(
            r.reforms, 0,
            "a requested collection re-forms nothing: {out}"
        );
        assert!(r.last.iter().all(|&ms| ms == 0.0), "{out}");
    }
}

/// H.3: `MANYTALK_GC_FROZEN_CODE` stands in for the option when it is absent; the option wins; a
/// value that is no setting is reported on standard error and ignored, the default then deciding
/// (`on` since slice WS-FC4, D136).
#[test]
fn the_environment_variable_stands_in_for_the_option() {
    let Some(image) = kernel("env") else {
        return;
    };
    let doit = "RuntimeDiagnostics frozenCode first";
    let (ok, out, err) = run(&image, doit, &[], &[("MANYTALK_GC_FROZEN_CODE", "on")]);
    assert!(ok && out.trim_end().ends_with("#on"), "{out}{err}");
    let (ok, out, err) = run(
        &image,
        doit,
        &["--gc-frozen-code", "off"],
        &[("MANYTALK_GC_FROZEN_CODE", "on")],
    );
    assert!(
        ok && out.trim_end().ends_with("#off"),
        "the option wins: {out}{err}"
    );
    let (ok, out, err) = run(
        &image,
        doit,
        &["--gc-frozen-code", "on"],
        &[("MANYTALK_GC_FROZEN_CODE", "off")],
    );
    assert!(
        ok && out.trim_end().ends_with("#on"),
        "the option wins: {out}{err}"
    );
    let (ok, out, err) = run(&image, doit, &[], &[("MANYTALK_GC_FROZEN_CODE", "yes")]);
    assert!(
        ok && out.trim_end().ends_with("#on"),
        "ignored, the default: {out}{err}"
    );
    assert!(
        err.contains("manytalk: MANYTALK_GC_FROZEN_CODE ignored: `yes` is not"),
        "{err}"
    );
}

/// The review's M1 (ADR-033 stage C, G.2): with the region's words counted in the floor the first
/// collection after the load falls where a heap without the region puts it (`--gc-frozen-code
/// off`, the base's placement), within an allocation or two. The measuring build `frozen-knobs`'
/// `MANYTALK_FROZEN_FLOOR=own`, the floor on the semispace's own L, is retired (H.2; the
/// administrator's decision D138; slice WS-FC6): in that build the variable moves nothing.
#[test]
fn the_first_collection_falls_where_the_base_puts_it() {
    let Some(image) = kernel("first") else {
        return;
    };
    let doit = "| var n c0 | c0 := RuntimeDiagnostics collections at: 1. n := 0. \
        [ (RuntimeDiagnostics collections at: 1) = c0 ] whileTrue: [ Array new: 1000. n := n + 1 ]. \
        n";
    let count = |args: &[&str], env: &[(&str, &str)]| -> i64 {
        let (ok, out, err) = run(&image, doit, args, env);
        assert!(ok, "{err}");
        out.lines()
            .last()
            .unwrap_or_default()
            .trim()
            .parse()
            .expect("the doit answers a count")
    };
    let base = count(&["--reference", "--gc-frozen-code", "off"], &[]);
    let frozen = count(&["--reference", "--gc-frozen-code", "on"], &[]);
    assert!(
        (frozen - base).abs() <= 2,
        "the first collection after {frozen} arrays of 1 000 slots, the base's after {base}"
    );
    #[cfg(feature = "frozen-knobs")]
    {
        let retired = count(
            &["--reference", "--gc-frozen-code", "on"],
            &[("MANYTALK_FROZEN_FLOOR", "own")],
        );
        assert_eq!(
            retired, frozen,
            "the retired variable moves the first collection: {retired}, {frozen}"
        );
    }
}

/// A run under GC stress at both settings: the region's outward slots as roots of every
/// collection, the address test in the copy and the compaction (`--gc-compact always`).
#[test]
fn a_run_under_gc_stress_passes_at_both_settings() {
    let Some(image) = kernel("stress") else {
        return;
    };
    for setting in ["off", "on"] {
        for compact in ["auto", "always"] {
            let (ok, out, err) = run(
                &image,
                DOIT,
                &["--gc-frozen-code", setting, "--gc-compact", compact],
                &[("MANYTALK_GC_STRESS", "100")],
            );
            assert!(ok, "{setting} {compact}: {err}");
            assert!(out.contains("#(3000 #(#"), "{setting} {compact}: {out}");
        }
    }
}

/// Oops a test holds across the save.
struct Held(Vec<Oop>);

impl Roots for Held {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.iter_mut().for_each(visitor);
    }
}

/// G.5, H.1 (slice WS-FC1, where the prototype asserted): a heap whose load formed the region does
/// not save — the error names G.5 —, and the same image loaded without one saves as before. The
/// heap's `region_words` is the region's, a caller's value ignored (the review's n4).
#[test]
fn a_heap_with_a_frozen_region_does_not_save() {
    let Some(image) = kernel("save") else {
        return;
    };
    let bytes = std::fs::read(&image).unwrap();
    let frozen = HeapConfig {
        frozen: true,
        region_words: 1,
        ..HeapConfig::default()
    };
    let opened = open_image_bytes_with(&bytes, frozen).expect("the image opens");
    let code = opened.heap.frozen_code();
    assert!(code.formed && code.words > 1_000_000);
    assert_eq!(opened.heap.config().region_words, code.words);
    assert!(code.form_nanos > 0 && code.load_nanos > code.form_nanos);
    let mut heap = opened.heap;
    let mut persisted = Held(opened.roots.clone());
    let refused = heap
        .save(&mut [&mut persisted], &opened.meta)
        .expect_err("a heap with a frozen region does not save");
    assert_eq!(refused, ImageError::FrozenRegion);
    assert!(
        refused.to_string().contains("a frozen code region"),
        "{refused}"
    );
    // The heap goes on: a collection after the refusal, the region still there.
    let collections = heap.collections();
    heap.collect(&mut [&mut persisted]);
    assert_eq!(heap.collections(), collections + 1);
    assert!(heap.frozen_code().formed);
    drop(heap);
    let opened = open_image_bytes_with(
        &bytes,
        HeapConfig {
            region_words: 1,
            ..HeapConfig::default()
        },
    )
    .expect("the image opens again");
    assert!(!opened.heap.frozen_code().formed);
    assert_eq!(opened.heap.config().region_words, 0);
    let mut heap = opened.heap;
    let mut persisted = Held(opened.roots.clone());
    let saved = heap
        .save(&mut [&mut persisted], &opened.meta)
        .expect("a heap without a region saves");
    assert!(
        open_image_bytes_with(&saved, frozen).is_ok(),
        "and loads with one"
    );
}

/// H.2 (the measuring build `frozen-census`; the review of slice WS-FC1, n2): the census follows
/// the rule's selection through the base's collections, so it is refused with the region formed
/// and writes its load line at `off`.
#[cfg(feature = "frozen-census")]
#[test]
fn the_census_is_refused_with_the_region_formed() {
    let Some(image) = kernel("census") else {
        return;
    };
    let file = image.with_file_name("census.txt");
    let census = file.to_str().unwrap();
    let (ok, out, err) = run(
        &image,
        "3 + 4",
        &["--gc-frozen-code", "on"],
        &[("MANYTALK_FROZEN_CENSUS", census)],
    );
    assert!(!ok, "{out}{err}");
    assert!(err.contains("run it at --gc-frozen-code off"), "{err}");
    let (ok, _, err) = run(
        &image,
        "3 + 4",
        &["--gc-frozen-code", "off"],
        &[("MANYTALK_FROZEN_CENSUS", census)],
    );
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("load\timage_words="), "{text}");
}

/// H.2 (the measuring build `frozen-knobs`): `MANYTALK_FROZEN_REPORT` reports the region the load
/// formed, and no region under `--gc-frozen-code off`.
#[cfg(feature = "frozen-knobs")]
#[test]
fn the_report_names_the_region() {
    let Some(image) = kernel("report") else {
        return;
    };
    let field = |text: &str, key: &str| -> Option<u64> {
        let line = text
            .lines()
            .find(|l| l.starts_with("frozen: region_words="))?;
        line.split_whitespace()
            .find_map(|w| w.strip_prefix(&format!("{key}=")))
            .and_then(|v| v.parse().ok())
    };
    let (ok, _, err) = run(
        &image,
        DOIT,
        &["--gc-frozen-code", "on"],
        &[("MANYTALK_FROZEN_REPORT", "stderr")],
    );
    assert!(ok, "{err}");
    assert!(field(&err, "region_words").unwrap() > 1_000_000, "{err}");
    assert!(field(&err, "outward_slots").unwrap() > 1_000, "{err}");
    assert!(field(&err, "traces").unwrap() >= 1, "{err}");
    let (ok, _, err) = run(
        &image,
        DOIT,
        &["--gc-frozen-code", "off"],
        &[("MANYTALK_FROZEN_REPORT", "stderr")],
    );
    assert!(ok, "{err}");
    assert!(err.contains("frozen: no region"), "{err}");
}

/// G.8 (the test build `frozen-verify`): the region verifier and the heap verifier pass a run
/// under GC stress with the region formed, the garbage mark counted at the requested collection;
/// the verifier's exit line says what it checked (WS-FC4's review, m1).
#[cfg(feature = "frozen-verify")]
#[test]
fn the_region_verifier_passes_a_run_under_gc_stress() {
    let Some(image) = kernel("verify") else {
        return;
    };
    let (ok, _, err) = run(
        &image,
        DOIT,
        &["--gc-frozen-code", "on"],
        &[
            ("MANYTALK_GC_STRESS", "100"),
            ("MANYTALK_FROZEN_REPORT", "stderr"),
        ],
    );
    assert!(ok, "{err}");
    let marks = err
        .lines()
        .find(|l| l.starts_with("frozen: region_words="))
        .and_then(|l| {
            l.split_whitespace()
                .find_map(|w| w.strip_prefix("garbage_marks="))
        })
        .and_then(|v| v.parse::<u64>().ok());
    assert!(marks.unwrap_or(0) >= 1, "{err}");
    // WS-FC4's review, m1: the verifier's exit line says what it checked, and at `off` that it
    // checked nothing.
    assert!(
        err.contains("frozen-verify: the region checked after "),
        "{err}"
    );
    let (ok, _, err) = run(&image, "3 + 4", &["--gc-frozen-code", "off"], &[]);
    assert!(ok, "{err}");
    assert!(
        err.contains("frozen-verify: nothing checked: no heap formed the frozen region"),
        "{err}"
    );
}

/// G.8 (the test build `frozen-verify`): each seeded defect is caught by its verifier.
#[cfg(feature = "frozen-verify")]
#[test]
fn every_seeded_defect_is_caught_by_its_verifier() {
    let Some(image) = kernel("defects") else {
        return;
    };
    for (defect, caught) in [
        ("store", "a store into"),
        ("outward", "outside the active semispace"),
        ("ids", "the IdTable"),
        ("symbols", "region Symbols"),
    ] {
        let (ok, out, err) = run(
            &image,
            DOIT,
            &["--gc-frozen-code", "on"],
            &[("MANYTALK_FROZEN_DEFECT", defect)],
        );
        assert!(!ok, "the defect {defect} went unnoticed: {out}{err}");
        assert!(
            err.contains(caught),
            "the defect {defect} caught by another check: {err}"
        );
    }
}

/// Slice WS-K87 (the test build `frozen-verify`): the region verifier keeps its bitmaps from one
/// collection to the next, built again only after a re-take of its snapshot or when the lists
/// they were built from change. A corruption made after they were built, at the first check that
/// finds them so, is caught by the region verifier at that check: a region word no list names
/// changed (`cached-word`), an object's header changed, a shape the kept bits no longer match
/// (`cached-header`), and an outward slot dropped from the list without a re-take
/// (`cached-outward`: the bits built again, then the slot's word against the snapshot, or the
/// list's exactness where the word is still the snapshot's).
#[cfg(feature = "frozen-verify")]
#[test]
fn a_corruption_made_after_the_region_verifiers_bits_were_kept_is_caught() {
    let Some(image) = kernel("cached-defects") else {
        return;
    };
    // Two requested collections at least: the first check builds the bits, the next finds them.
    let doit = "RuntimeDiagnostics collectGarbage. RuntimeDiagnostics collectGarbage. 3 + 4";
    for (defect, caught) in [
        ("cached-word", &["at the load"][..]),
        ("cached-header", &["at the load"][..]),
        (
            "cached-outward",
            &[
                "at the load",
                "refers out of the region and is no outward slot",
            ][..],
        ),
    ] {
        let (ok, out, err) = run(
            &image,
            doit,
            &["--gc-frozen-code", "on"],
            &[("MANYTALK_FROZEN_DEFECT", defect)],
        );
        assert!(!ok, "the defect {defect} went unnoticed: {out}{err}");
        assert!(
            err.contains("frozen-verify (ADR-033 stage C, G.8) after ")
                && caught.iter().any(|c| err.contains(c)),
            "the defect {defect} caught by another check: {err}"
        );
    }
    // And without a defect the same doit passes, the region checked after each collection.
    let (ok, out, err) = run(&image, doit, &["--gc-frozen-code", "on"], &[]);
    assert!(ok && out.contains('7'), "{out}{err}");
}

/// The review of slice WS-K87 (D187: the same first fault): a word changed in the first part of the
/// region verifier's comparison and one in its last, the parts spread over the collection's threads
/// (four workers stopped beside the leader, the copy threads woken for the round), and the fault
/// named is the lower word's, as WS-FC4's loop over every word in order named it; and an object's
/// header put into the outward list, where the comparison would let it change, is named when the
/// bits are built again from the list. Since slice WS-K88 each fault, a panic of the stop's leader
/// with the other workers stopped, ends the process at once with the stop named (`mt_heap`'s
/// `handshake::or_abort_in_stop`), under the JIT and without it: the process hung on Linux (the
/// leader unwound, the session's drop joined workers waiting for the round's release) and aborted
/// where the JIT compiles only because the doit's collection was a JIT helper's send, which cannot
/// unwind; each run is held to five minutes, so that a hang fails the test instead of the lane, and
/// a slow machine that writes the aborted process's memory to a crash reporter doesn't.
#[cfg(feature = "frozen-verify")]
#[test]
fn of_two_faults_in_two_parts_the_lower_is_named_and_a_listed_header_is_caught() {
    let Some(image) = kernel("cached-parts") else {
        return;
    };
    let doit = "RuntimeDiagnostics collectGarbage. RuntimeDiagnostics collectGarbage. 3 + 4";
    for jit in ["on", "off"] {
        let parallel = [
            "--gc-frozen-code",
            "on",
            "--parallel",
            "--workers",
            "4",
            "--jit",
            jit,
        ];
        let defect = |name| {
            let (ok, out, err) = run_within(
                &image,
                doit,
                &parallel,
                &[("MANYTALK_FROZEN_DEFECT", name)],
                std::time::Duration::from_secs(300),
            );
            // The stop's line names the stop, the workers it held and the verifier's fault.
            let line = err
                .lines()
                .find(|l| l.starts_with("mt-heap: worker "))
                .unwrap_or_else(|| panic!("--jit {jit}, {name}: no stop's abort: {err}"));
            assert!(
                line.contains(" panicked inside a collection's round, ")
                    && line.contains(" other workers stopped: ")
                    && line.contains("frozen-verify (ADR-033 stage C, G.8) after ")
                    && line.contains("so the process aborts")
                    && !err.contains("panic in a function that cannot unwind"),
                "--jit {jit}, {name}: not the stop's abort: {err}"
            );
            (ok, out, err)
        };
        two_faults(&image, doit, &parallel, defect);
    }
}

/// [`of_two_faults_in_two_parts_the_lower_is_named_and_a_listed_header_is_caught`]'s checks under
/// the options `parallel`, `defect` the run of a seeded defect.
#[cfg(feature = "frozen-verify")]
fn two_faults(
    image: &Path,
    doit: &str,
    parallel: &[&str],
    defect: impl Fn(&'static str) -> (bool, String, String),
) {
    let (ok, out, err) = defect("cached-two-parts");
    assert!(!ok, "the defect went unnoticed: {out}{err}");
    let words = err
        .lines()
        .find_map(|l| l.strip_prefix("frozen-verify: cached-two-parts changed words "))
        .unwrap_or_else(|| panic!("the defect's words: {err}"));
    let (low, high) = words.split_once(" and ").expect("two words");
    let (low, high): (u64, u64) = (low.parse().unwrap(), high.parse().unwrap());
    assert!(low + (1 << 15) <= high, "{low} {high}");
    assert!(
        err.contains("frozen-verify (ADR-033 stage C, G.8) after ")
            && err.contains(&format!(": word {low} is "))
            && !err.contains(&format!("word {high} is ")),
        "not the lower word named: {err}"
    );
    let (ok, out, err) = defect("cached-header-outward");
    assert!(!ok, "the defect went unnoticed: {out}{err}");
    assert!(
        err.contains("frozen-verify (ADR-033 stage C, G.8) after ")
            && err.contains("no oop slot of the region's objects"),
        "caught by another check: {err}"
    );
    // And without a defect the same doit passes under the same executor.
    let (ok, out, err) = run(image, doit, parallel, &[]);
    assert!(ok && out.contains('7'), "{out}{err}");
}

/// The re-compile workload of ADR-033 G.6 and H.9 over the package `package`: every method of its
/// classes, both sides, saved again from its own source `passes` times through `PackageManager`,
/// each pass followed by `collect` (a `RuntimeDiagnostics` selector), the region's record after
/// each; then `tail`, an expression whose answer the doit prints first.
fn recompile(package: &str, passes: u32, collect: &str, tail: &str) -> String {
    format!(
        "| names report | report := OrderedCollection new. \
         report add: RuntimeDiagnostics frozenCode. \
         names := PackageManager classNamesInPackage: #'{package}'. \
         1 to: {passes} do: [ :pass | \
           names do: [ :n | | cls | cls := Smalltalk at: n. \
             (Array with: cls with: cls class) do: [ :beh | \
               beh methodDictionary keysAndValuesDo: [ :sel :m | \
                 PackageManager apply: (MethodSave behavior: beh source: m sourceCode \
                   category: m category) ifRefused: [ :answer | ^ answer ] ] ] ]. \
           RuntimeDiagnostics {collect}. \
           report add: RuntimeDiagnostics frozenCode ]. \
         {{ {tail}. report asArray }}"
    )
}

/// G.7, H.9 (slice WS-FC3; the administrator's decision D136): `RuntimeDiagnostics
/// collectCodeGarbage` re-forms the region — the methods a recompile replaced reclaimed, the
/// methods it installed folded in —, so that after two passes the region holds about the words it
/// held at the load and the second re-form reclaims what the first folded; the recompiled code
/// runs; under both executors. At `off` the request is a requested collection.
#[test]
fn a_request_reforms_the_region_reclaiming_replaced_code_and_folding_new_code() {
    let Some(image) = kernel("reform") else {
        return;
    };
    let doit = recompile(
        "Kernel-Values",
        2,
        "collectCodeGarbage",
        "(3 -> 4) value printString",
    );
    for executor in [&["--reference"][..], &["--parallel", "--workers", "4"]] {
        let (ok, out, err) = run(
            &image,
            &doit,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        assert!(
            out.contains("#('4' #(#(#on "),
            "the recompiled code runs: {out}"
        );
        let r = records(&out);
        assert_eq!(r.len(), 3, "{out}");
        assert_eq!(
            (r[0].reforms, r[1].reforms, r[2].reforms),
            (0, 1, 2),
            "{out}"
        );
        assert!(
            r[1].reclaimed > 1_000 && r[1].folded > 1_000,
            "the first re-form reclaims the replaced methods and folds the new ones: {out}"
        );
        let second = r[2].reclaimed - r[1].reclaimed;
        assert!(
            second > 1_000 && second <= r[1].folded && r[2].folded - r[1].folded > 1_000,
            "the second reclaims what the first folded: {out}"
        );
        assert!(
            r[2].words.abs_diff(r[0].words) * 100 <= r[0].words,
            "the region holds about its load's words: {out}"
        );
        assert!(
            r[2].objects.abs_diff(r[0].objects) * 100 <= r[0].objects,
            "and about its load's objects: {out}"
        );
        assert!(
            r[2].last.iter().all(|&ms| ms > 0.0),
            "every phase timed: {out}"
        );
        let (ok, out, err) = run(
            &image,
            &doit,
            &[executor, &["--gc-frozen-code", "off"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        assert!(out.contains("#('4' #(#(#off 0 0 0 0.0 "), "{out}");
        assert!(records(&out).iter().all(|r| r.reforms == 0), "{out}");
    }
}

/// G.7, H.9: under a ceiling the region's garbage is counted in ADR-034 B.2's test — the
/// ceiling's pressure tries a re-form only where the estimate of the region's garbage (the
/// replaced methods' words) covers the copy's shortfall, none here, and a request whose copy still
/// fails the test with the garbage counted is declined, counted, and the collection compacts as it
/// would have. The run completes.
///
/// The ceiling follows the image, as the release gate's fixed heap does (`gc_fixed_heap`): its
/// bytes rounded up to a MiB and 4 MiB above. The constant before, 20M, ran out of memory once the
/// kernel had grown to it. The copy needs the region a second time, far above these 4 MiB.
#[test]
fn under_a_ceiling_a_re_form_the_copy_cannot_hold_is_declined() {
    let Some(image) = kernel("ceiling") else {
        return;
    };
    let doit = recompile(
        "Kernel-Processes",
        1,
        "collectGarbage. 1 to: 200 do: [ :k | Array new: 20000 ]. \
         RuntimeDiagnostics collectCodeGarbage",
        "3 + 4",
    );
    let bytes = std::fs::metadata(&image).unwrap().len();
    let ceiling = format!("{}M", bytes.div_ceil(1 << 20) + 4);
    let (ok, out, err) = run(
        &image,
        &doit,
        &["--gc-frozen-code", "on", "--heap-limit", &ceiling],
        &[],
    );
    assert!(ok, "{err}");
    let r = record(&out);
    assert_eq!(r.reforms, 0, "{out}");
    assert!(r.declined >= 1, "the request declined: {out}");
}

/// The review of the batch of slices WS-FC3 and WS-FC4, m3 (the reviewer's doit): a `WeakArray`
/// holding region methods and a block's code across a re-form whose slide moves them — `Object >>
/// #yourself` re-saved, so that its old region copy dies early in the region — keeps them, each
/// slot mapped by the weak pass to the object's new address, under both executors.
#[test]
fn a_weak_array_keeps_region_methods_mapped_across_a_re_form() {
    let Some(image) = kernel("weak") else {
        return;
    };
    let doit = "| w m p b before after | \
        m := String >> #size. p := Object >> #printString. \
        b := (Iterable >> #anySatisfy:) literals detect: [ :e | e isKindOf: CompiledBlock ]. \
        w := WeakArray new: 3. w at: 1 put: m. w at: 2 put: p. w at: 3 put: b. \
        PackageManager apply: (MethodSave behavior: Object source: (Object >> #yourself) \
          sourceCode category: (Object >> #yourself) category) ifRefused: [ :a | ^ a ]. \
        before := RuntimeDiagnostics frozenCode. RuntimeDiagnostics collectCodeGarbage. \
        after := RuntimeDiagnostics frozenCode. \
        { (w at: 1) == m. (w at: 2) == p. (w at: 3) == b. (w at: 1) == (String >> #size). \
          ((after at: 9) - (before at: 9)) > 0 }";
    for executor in [&["--reference"][..], &["--parallel", "--workers", "4"]] {
        let (ok, out, err) = run(
            &image,
            doit,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        assert!(
            out.trim_end().ends_with("#(true true true true true)"),
            "{out}{err}"
        );
    }
}

/// H.9's checks (the measuring build `frozen-knobs`, `MANYTALK_FROZEN_REFORM`): GC stress with a
/// re-form every third collection, under both executors, copying and under `--gc-compact always`.
#[cfg(feature = "frozen-knobs")]
#[test]
fn a_run_under_gc_stress_with_re_forms_passes() {
    let Some(image) = kernel("stress-reform") else {
        return;
    };
    for executor in [&["--reference"][..], &["--parallel", "--workers", "4"]] {
        for compact in ["auto", "always"] {
            let (ok, out, err) = run(
                &image,
                DOIT,
                &[
                    executor,
                    &["--gc-frozen-code", "on", "--gc-compact", compact],
                ]
                .concat(),
                &[
                    ("MANYTALK_GC_STRESS", "100"),
                    ("MANYTALK_FROZEN_REFORM", "3"),
                ],
            );
            assert!(ok, "{compact}: {err}");
            let r = record(&out);
            assert!(r.reforms >= 10, "{compact}: {out}");
        }
    }
}

/// H.9's cut (the batch review's n3; the measuring build `frozen-knobs`, `MANYTALK_FROZEN_ROOM`):
/// a fold-in that would pass the room folds what fits, in address order, and counts the rest, which
/// stays in the semispace behind outward slots; the recompiled code runs, and a second re-form
/// folds more of what was cut.
#[cfg(feature = "frozen-knobs")]
#[test]
fn a_fold_in_past_its_room_folds_what_fits_and_counts_the_rest() {
    let Some(image) = kernel("cut") else {
        return;
    };
    let doit = recompile(
        "Kernel-Values",
        1,
        "collectCodeGarbage. RuntimeDiagnostics collectCodeGarbage",
        "(3 -> 4) value printString",
    );
    let (ok, out, err) = run(
        &image,
        &doit,
        &["--gc-frozen-code", "on"],
        &[
            ("MANYTALK_FROZEN_ROOM", "1000"),
            ("MANYTALK_FROZEN_REPORT", "stderr"),
        ],
    );
    assert!(ok, "{err}");
    assert!(out.contains("#('4' #(#(#on "), "{out}");
    let r = records(&out);
    assert_eq!(r[1].reforms, 2, "{out}");
    assert!(
        r[1].folded > 0 && r[1].folded <= 2_000,
        "two folds of at most 1 000: {out}"
    );
    let cut = err
        .lines()
        .find(|l| l.starts_with("frozen: region_words="))
        .and_then(|l| {
            l.split_whitespace()
                .find_map(|w| w.strip_prefix("cut_words="))
        })
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or_else(|| panic!("no cut_words in {err}"));
    assert!(cut > 0, "the rest counted: {err}");
}

/// The doit of H.9's seeded defects: IDs on region methods late in the region, a global, a method
/// replaced and a new one that reads the global installed, a re-form, the global assigned, the new
/// method sent.
#[cfg(feature = "frozen-verify")]
const DEFECTS: &str = "| y | \
    ((Smalltalk at: #ToolSession) methodDictionary values) do: [ :each | each objectId ]. \
    Smalltalk at: #FcThreeGlobal put: 0. \
    y := Object >> #yourself. \
    PackageManager apply: (MethodSave behavior: Object source: y sourceCode category: y category) \
      ifRefused: [ :a | ^ a ]. \
    PackageManager apply: (MethodSave behavior: Object source: 'fcThreeRead ^ FcThreeGlobal' \
      category: #fc3) ifRefused: [ :a | ^ a ]. \
    RuntimeDiagnostics collectCodeGarbage. \
    Smalltalk at: #FcThreeGlobal put: 1. \
    { 3 fcThreeRead. RuntimeDiagnostics frozenCode }";

/// H.9's checks (the test build `frozen-verify`): the heap and region verifiers pass a recompile
/// with re-forms under GC stress, both executors, and the doit of the seeded defects without one.
#[cfg(feature = "frozen-verify")]
#[test]
fn the_verifiers_pass_re_forms_under_gc_stress() {
    let Some(image) = kernel("verify-reform") else {
        return;
    };
    let doit = recompile("Kernel-Processes", 2, "collectCodeGarbage", "3 + 4");
    for executor in [&["--reference"][..], &["--parallel", "--workers", "4"]] {
        let (ok, out, err) = run(
            &image,
            &doit,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[
                ("MANYTALK_GC_STRESS", "100"),
                ("MANYTALK_FROZEN_REFORM", "4"),
            ],
        );
        assert!(ok, "{err}");
        assert!(record(&out).reforms >= 2, "{out}");
        let (ok, out, err) = run(
            &image,
            DEFECTS,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        let r = record(&out);
        assert!(out.contains("#(1 #(#on "), "{out}");
        assert!(r.reforms == 1 && r.folded > 0, "{out}");
    }
}

/// H.9's seeded defects (the test build `frozen-verify`), each caught by the verifier that names
/// it: a binding folded whatever its tag (the write guard at its next store), a folded object's
/// forwarding header not followed (the heap verifier), an outward slot kept after its target was
/// folded (the outward list's exactness), a folded Symbol dropped from the symbol table (the region
/// verifier's count); and the reclaim's three: the copy's references to the slid objects left at
/// their old addresses (the heap verifier), the region's IDs carried at their old keys (its
/// IdTable check) and a slid reference left unmapped by the slide (the slide's layout oracle).
#[cfg(feature = "frozen-verify")]
#[test]
fn every_seeded_defect_of_the_re_form_is_caught_by_its_verifier() {
    let Some(image) = kernel("reform-defects") else {
        return;
    };
    for (defect, caught) in [
        ("fold-tag", "a store into"),
        ("fold-forward", "outside the active semispace"),
        ("fold-outward", "refers into the region"),
        ("fold-symbols", "region Symbols"),
        (
            "reform-map",
            "not an object's first word in the frozen region",
        ),
        ("reform-ids", "the IdTable"),
        ("reform-slide", "the slide's layout oracle"),
    ] {
        let (ok, out, err) = run(
            &image,
            DEFECTS,
            &["--gc-frozen-code", "on"],
            &[("MANYTALK_FROZEN_DEFECT", defect)],
        );
        assert!(!ok, "the defect {defect} went unnoticed: {out}{err}");
        assert!(
            err.contains(caught),
            "the defect {defect} caught by another check: {err}"
        );
    }
}
