//! The objects `basicResize:` shrank (§4.13.4; the administrator's decision D205; slice WS-PF6,
//! round PF's C2), driven end to end on the kernel image: a resized object carries its logical
//! length — H0's RESIZED and the length in its dropped tail (ADR-001's amendment of slice WS-PF6)
//! — where the interpreter's world table held it before, a strong root behind a lock that kept
//! every resized object alive.
//!
//! - **Collected once unreachable**, under the reference executor, the parallel one and the
//!   process-local young space (`--low-latency`): a weak slot naming a resized Array and a resized
//!   ByteBuffer reads `nil` after a collection, as one naming an Array never resized does.
//! - **The length follows the object while it is reachable**, across a copy, a compaction
//!   (`--gc-compact always`) and local collections (`--low-latency` under a small budget), with
//!   each format's encoding of the tail — an Array's SmallInteger, a ByteBuffer's dropped count
//!   below 255 and its eight-byte length beyond —, and a growth back within the physical size
//!   (its slots `nil` or 0) and beyond it (refused into the body).
//!
//! The image save and load are `mt-interp`'s `executor.rs`'s
//! (`a_resized_object_keeps_its_logical_length_in_the_image`).

mod common;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// `RuntimeDiagnostics localSpace`'s element `collections` (1-based, the record's order).
const LOCAL_COLLECTIONS: usize = 5;

/// The kernel image built from `corpus/` into a scratch directory once for every test of the file,
/// or `None` without a corpus (`young_space_stops.rs`' form).
fn kernel() -> Option<&'static Path> {
    static KERNEL: OnceLock<Option<PathBuf>> = OnceLock::new();
    KERNEL
        .get_or_init(|| {
            let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
            if !corpus.is_dir() {
                println!("skipped: no corpus directory");
                return None;
            }
            let dir = std::env::temp_dir()
                .join(format!("manytalk-resized-objects-{}", std::process::id()));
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
                .output()
                .expect("the manytalk binary runs");
            assert!(
                built.status.success(),
                "{}",
                String::from_utf8_lossy(&built.stderr)
            );
            Some(image)
        })
        .as_deref()
}

/// Runs `doit` on the image with `options` and answers its printed result.
fn run(image: &Path, options: &[&str], doit: &str) -> String {
    let out = common::manytalk_command()
        .args(["run", "--image", image.to_str().unwrap()])
        .args(options)
        .args(["--eval", doit])
        .env_remove("MANYTALK_GC_STRESS")
        .output()
        .expect("the manytalk binary runs");
    assert!(
        out.status.success(),
        "{options:?}: the doit ran to its end: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// D205 (round PF's C2): the world's table was a strong root, so a resized object outlived every
/// reference to it. A weak slot naming a resized Array or ByteBuffer now reads `nil` after a
/// collection, as the control's, never resized, does — under the reference executor, the parallel
/// one (the JIT on, its default) and the process-local young space under each. The objects are
/// made in a block run with candidacy off (`WeakArrayTest withoutSpeculation:`, as that test's
/// `storeTransientAt:in:`), so that only the weak slots reach them once it returned.
#[test]
fn a_resized_object_nothing_reaches_is_collected() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| weak | \
         weak := WeakArray new: 3. \
         WeakArrayTest withoutSpeculation: [ | a b c | \
           a := Array new: 100. a basicResize: 10. \
           b := ByteBuffer new: 1000. b basicResize: 3. \
           c := Array new: 100. \
           weak at: 1 put: a; at: 2 put: b; at: 3 put: c ]. \
         RuntimeDiagnostics collectGarbage. \
         RuntimeDiagnostics collectGarbage. \
         { (weak at: 1) isNil. (weak at: 2) isNil. (weak at: 3) isNil }";
    for options in [
        &["--reference"][..],
        &["--parallel"],
        &["--reference", "--low-latency"],
        &["--parallel", "--low-latency"],
    ] {
        assert_eq!(
            run(image, options, doit),
            "#(true true true)",
            "{options:?}: the resized objects and the control were collected"
        );
    }
}

/// D205: the logical length lives in the object, so a copy (the default), a compaction
/// (`--gc-compact always`) and local collections (`--low-latency` under a 64K budget, the
/// garbage between them) carry it; each format's tail — an Array's SmallInteger, a ByteBuffer's
/// count dropped below 255 (one byte) and from 255 up (the eight-byte length) —, the slots
/// dropped read back as `nil` after a growth within the physical size, a growth to the physical
/// size clears the mark and a growth beyond it fails into the body.
#[test]
fn a_resized_objects_logical_length_survives_collections() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = format!(
        "| a small large keep before after grown | \
         a := Array new: 100. a at: 9 put: 9; at: 10 put: 10; at: 11 put: 11; at: 100 put: 100. \
         a basicResize: 10. \
         small := ByteBuffer new: 1000. small at: 3 put: 3; at: 4 put: 4. small basicResize: 997. \
         large := ByteBuffer new: 1000. large at: 3 put: 3. large basicResize: 3. \
         keep := OrderedCollection new. \
         before := RuntimeDiagnostics localSpace at: {LOCAL_COLLECTIONS}. \
         1 to: 3000 do: [ :i | | junk | junk := Array new: 200. i \\\\ 100 = 0 ifTrue: [ keep add: i ] ]. \
         RuntimeDiagnostics collectGarbage. \
         after := RuntimeDiagnostics localSpace at: {LOCAL_COLLECTIONS}. \
         grown := OrderedCollection new. \
         grown add: a size; add: (a at: 10); add: small size; add: (small at: 4); \
             add: large size; add: (large at: 3). \
         a basicResize: 12. \
         grown add: a size; add: (a at: 10); add: (a at: 11) isNil; add: (a at: 12) isNil. \
         a basicResize: 100. \
         grown add: a size; add: (a at: 100) isNil. \
         grown add: ([ a basicResize: 101. #grown ] on: Error do: [ :e | e return: #refused ]). \
         large basicResize: 1000. \
         grown add: large size; add: (large at: 1000); add: (large at: 992). \
         grown add: keep size; add: after - before. \
         grown asArray"
    );
    for executor in [&["--reference"][..], &["--parallel", "--jit", "off"]] {
        for (form, extra) in [
            ("copy", &[][..]),
            ("compaction", &["--gc-compact", "always"]),
            ("local", &["--low-latency", "--gc-local-budget", "64K"]),
        ] {
            let options = [executor, extra].concat();
            let printed = run(image, &options, &doit);
            let fixed = "#(10 10 997 4 3 3 12 10 true true 100 true #refused 1000 0 0 30 ";
            assert!(
                printed.starts_with(fixed),
                "{options:?} ({form}): the lengths followed the objects: {printed}"
            );
            if form == "local" {
                let collections: i64 = printed[fixed.len()..]
                    .trim_end_matches(')')
                    .trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("{options:?}: {printed}"));
                assert!(
                    collections > 0,
                    "{options:?}: local collections ran while the objects were reachable: {printed}"
                );
            }
        }
    }
}

/// The executors and forms the review's refusals run under: both executors, and the reference
/// executor once with the process-local young space.
const FORMS: [&[&str]; 3] = [
    &["--reference"],
    &["--parallel"],
    &["--reference", "--low-latency"],
];

/// RV-PF6's finding 1 (slice WS-K40's rule, §6.8.1, §28.2): a closure's slots are the runtime's
/// alone, so `basicResize:` refuses one with `OwnershipError`, as `basicAt:put:` does, before any
/// effect — the shrink cleared its outer context and receiver, and the closure's next activation
/// ended the run with a fatal error; main recorded the size and the closure ran on. The closure
/// still runs, its variable updated.
#[test]
fn a_closure_refuses_basic_resize() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| var t blk refused | t := 0. blk := [ :x | t := t + x ]. \
         refused := [ blk basicResize: 1. #resized ] on: OwnershipError do: [ :e | e return: #refused ]. \
         blk value: 5. { refused. t. blk numArgs }";
    for options in FORMS {
        assert_eq!(
            run(image, options, doit),
            "#(#refused 5 1)",
            "{options:?}: the closure refused the resize and ran"
        );
    }
}

/// RV-PF6's finding 2: a region-0 object (`TransactionRegionZeroMixed slots`, an Array the boot
/// process allocated) is no owned storage — every process reads and writes its slots, an
/// attempt's buffered stores among them —, so `basicResize:` refuses it with `OwnershipError`
/// before any effect, its size unchanged; main recorded a length any process's store could
/// overwrite.
#[test]
fn a_region_0_object_refuses_basic_resize() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| a n refused | a := TransactionRegionZeroMixed slots. n := a size. \
         refused := [ a basicResize: 1. #resized ] on: OwnershipError do: [ :e | e return: #refused ]. \
         { refused. a size = n. (a at: n) isNil not }";
    for options in FORMS {
        assert_eq!(
            run(image, options, doit),
            "#(#refused true true)",
            "{options:?}: region 0 refused the resize"
        );
    }
}

/// RV-PF6's finding 2, the review's program on four workers: a writer storing into a region-0
/// Array's last slot, a reader collecting its sizes and the doit resizing it, side by side. With
/// the resize refused every size read is the one size and the run ends normally; on main the
/// sizes moved and a store landed on the stored length (wrong sizes, a panic, an abort).
#[test]
fn a_region_0_object_resized_beside_writers_and_readers_keeps_its_size() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| a n w r var refusals | a := TransactionRegionZeroMixed slots. n := a size. refusals := 0. \
         w := [ 1 to: 20000 do: [ :i | [ a at: n put: i ] on: Error do: [ :e | nil ] ]. #w ] future. \
         r := [ | s | s := IdentitySet new. 1 to: 20000 do: [ :i | s add: a size ]. s size ] future. \
         1 to: 20000 do: [ :i | [ a basicResize: 1 ] on: OwnershipError do: [ :e | refusals := refusals + 1 ] ]. \
         w value. { r value. a size = n. refusals }";
    assert_eq!(
        run(image, &["--parallel", "--workers", "4"], doit),
        "#(1 true 20000)",
        "every size read was the one size, every resize refused"
    );
}

/// RV-PF6's finding 3: `valueWithArguments:` (a closure's and a safe callable's) and
/// `perform:withArguments:` spread an Array by its logical size, so a resized Array spreads the
/// elements Smalltalk sees; main read the physical size and refused them as of the wrong arity.
#[test]
fn a_resized_array_spreads_its_logical_elements() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| a b c | a := Array new: 4. a at: 1 put: 3; at: 2 put: 4. a basicResize: 2. \
         b := Array new: 3. b at: 1 put: 10. b basicResize: 1. \
         c := [ :x :y | x * y ] asSafeCallable. \
         { [ :x :y | x + y ] valueWithArguments: a. 5 perform: #+ withArguments: b. c valueWithArguments: a }";
    for options in FORMS {
        assert_eq!(
            run(image, options, doit),
            "#(7 15 12)",
            "{options:?}: the arguments spread by the logical size"
        );
    }
}
