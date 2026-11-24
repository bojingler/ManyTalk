//! The frozen code region in the shipped build (ADR-033 stage C, G.1 to G.8, H.1 to H.3; the
//! administrator's decisions D133, D135 and D136; slices WS-Z5, WS-FC1): `--gc-frozen-code on`
//! (or `MANYTALK_GC_FROZEN_CODE=on`) has a session's load form the region, which
//! `RuntimeDiagnostics frozenCode` reads; `off`, the default until slice WS-FC4 (H.4), keeps the
//! heap's semispaces alone; the first collection after the load falls where the base puts it at
//! both settings (the review's M1); a heap with a region does not save (G.5). Under the measuring
//! build `frozen-knobs` the report and the floor's alternative read; under the test build
//! `frozen-verify` the region verifier passes a run under GC stress, and each seeded defect of G.8
//! is caught by the verifier that names it. Windows compiles the region off until slice WS-FC2.

#![cfg(not(windows))]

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

/// The region's record, `RuntimeDiagnostics frozenCode`, parsed from the doit's last printed
/// Array `#(#on 1727628 165899 19535 12.9 21.4)`: the setting, the three counts and the two times.
type Record = (String, u64, u64, u64, f64, f64);

fn record(stdout: &str) -> Record {
    let line = stdout.lines().last().unwrap_or_default();
    let start = line
        .rfind("#(#")
        .unwrap_or_else(|| panic!("no record in {stdout}"));
    let inner = line[start + 2..].trim_end_matches(')');
    let fields: Vec<&str> = inner.split_whitespace().collect();
    assert_eq!(fields.len(), 6, "{line}");
    (
        fields[0].trim_start_matches('#').to_owned(),
        fields[1].parse().unwrap(),
        fields[2].parse().unwrap(),
        fields[3].parse().unwrap(),
        fields[4].parse().unwrap(),
        fields[5].trim_end_matches(')').parse().unwrap(),
    )
}

/// H.1, H.3: off by default — `#off`, no words, the region's cost 0.0, the whole load's time —,
/// and `--gc-frozen-code on` forms the region at the load: most of the image's words, its outward
/// slots, the region's cost within the whole load's (the review of slice WS-FC1, m2); the doit's
/// answer the same at both settings, the ID observed on a region object (G.3's `IdTable` entries)
/// and a requested collection among its work, under both executors.
#[test]
fn the_option_forms_the_region_and_the_record_reads_it() {
    let Some(image) = kernel("record") else {
        return;
    };
    for executor in [&[][..], &["--parallel", "--workers", "4"]] {
        let (ok, out, err) = run(&image, DOIT, executor, &[]);
        assert!(ok, "{err}");
        assert!(out.contains("#(3000 #(#off 0 0 0 0.0 "), "{out}");
        let (_, _, _, _, form, load) = record(&out);
        assert!(form == 0.0 && load > 0.0, "{out}");
        let explicit = run(
            &image,
            DOIT,
            &[executor, &["--gc-frozen-code", "off"]].concat(),
            &[],
        );
        assert!(explicit.0, "{}", explicit.2);
        assert!(explicit.1.contains("#(#off 0 0 0 0.0 "), "{}", explicit.1);
        let (ok, out, err) = run(
            &image,
            DOIT,
            &[executor, &["--gc-frozen-code", "on"]].concat(),
            &[],
        );
        assert!(ok, "{err}");
        assert!(out.contains("#(3000 #(#on "), "{out}");
        let (setting, words, objects, outward, form, load) = record(&out);
        assert_eq!(setting, "on");
        assert!(
            words > 1_000_000,
            "the region holds most of the image: {out}"
        );
        assert!(objects > 100_000, "{out}");
        assert!(outward > 1_000, "{out}");
        assert!(form > 0.0 && load > form, "{out}");
    }
}

/// H.3: `MANYTALK_GC_FROZEN_CODE` stands in for the option when it is absent; the option wins; a
/// value that is no setting is reported on standard error and ignored.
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
    assert!(ok && out.trim_end().ends_with("#off"), "{out}{err}");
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
    let base = count(&["--gc-frozen-code", "off"], &[]);
    let frozen = count(&["--gc-frozen-code", "on"], &[]);
    assert!(
        (frozen - base).abs() <= 2,
        "the first collection after {frozen} arrays of 1 000 slots, the base's after {base}"
    );
    #[cfg(feature = "frozen-knobs")]
    {
        let retired = count(
            &["--gc-frozen-code", "on"],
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
    assert!(refused.to_string().contains("(ADR-033 G.5)"), "{refused}");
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
/// under GC stress with the region formed, the garbage mark counted at the requested collection.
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
