//! The process-local young space's remaining parts (ADR-037 H; slice WS-Y4; the administrator's
//! decisions D193 and D195), driven end to end on the kernel image in every executor — the
//! reference executor, the interpreter (`--parallel --jit off`) and the JIT (`--parallel --jit
//! on`):
//!
//! - **Compaction with space 3** (ADR-034's amendment of slice WS-Y4): under `--low-latency
//!   --gc-compact always` a requested collection compacts, space 3's reached objects evacuated to
//!   the semispace's tail and slid with the rest; under a ceiling (`--heap-limit`) whose copy does
//!   not fit, `auto` compacts with the switch as without it, where before the slice every
//!   collection under the switch copied and the doit ran out of memory.
//! - **Deep recursion through a `Freeze` row** (RV-Y3's hazard 7): a block recursing 8 000 deep,
//!   each level allocating and calling `globalAtPut` (`Smalltalk at:put:`, a `Freeze` row), freezes
//!   its domain at every level; the stack's low-water mark keeps each freeze's roots to the frames
//!   since the last one, so that the frames the local collections read grow with the depth, not
//!   with its square (`RuntimeDiagnostics localSpace`'s `framesRead`).

mod common;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The executors' options: the reference executor, the interpreter, the JIT.
const EXECUTORS: [&[&str]; 3] = [
    &["--reference"],
    &["--parallel", "--jit", "off"],
    &["--parallel", "--jit", "on"],
];

/// `RuntimeDiagnostics localSpace`'s elements this file reads (1-based, the record's order).
const STOP_WORDS: usize = 33;
const FRAMES_READ: usize = 35;

/// The kernel image built from `corpus/` into a scratch directory once for every test of the file,
/// or `None` without a corpus (`young_space_audit.rs`' form).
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
                .join(format!("manytalk-young-space-stops-{}", std::process::id()));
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

/// The Integers of a printed Array, `#(5000 1 true)` → `[5000, 1]` (Booleans as 1 and 0).
fn numbers(printed: &str) -> Vec<i64> {
    printed
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter_map(|word| match word {
            "true" => Some(1),
            "false" => Some(0),
            _ => word.parse().ok(),
        })
        .collect()
}

/// ADR-037 H, ADR-034's amendment (slice WS-Y4): `--gc-compact always` with the switch, in every
/// executor — local objects reached from a global collection and from the doit's frame, global
/// garbage beside them; a requested collection compacts and takes space 3's words; the objects
/// read back whole.
#[test]
fn a_compaction_takes_space_3_in_every_executor() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = format!(
        "| small pairs sum | \
         small := OrderedCollection new. \
         1 to: 4000 do: [ :i | small add: (Array with: i with: i * 2) ]. \
         pairs := (1 to: 300) collect: [ :i | Array with: i with: (Array new: 3) ]. \
         1 to: 300 do: [ :i | Array new: 2000 ]. \
         RuntimeDiagnostics collectGarbage. \
         sum := small inject: 0 into: [ :s :a | s + (a at: 2) ]. \
         {{ sum. pairs size. RuntimeDiagnostics compactions first. \
         (RuntimeDiagnostics localSpace at: {STOP_WORDS}) > 0 }}"
    );
    for executor in EXECUTORS {
        let options = [executor, &["--low-latency", "--gc-compact", "always"]].concat();
        let printed = run(image, &options, &doit);
        let n = numbers(&printed);
        assert_eq!(n[0], 4000 * 4001, "{options:?}: {printed}");
        assert_eq!(n[1], 300, "{options:?}: {printed}");
        assert!(n[2] >= 1, "{options:?}: a compaction ran: {printed}");
        assert_eq!(
            n[3], 1,
            "{options:?}: the stops took space 3's words: {printed}"
        );
    }
}

/// A ceiling under the switch (slice WS-Y4): live words between half the ceiling and the ceiling —
/// 38 MiB beside the image, for which the ceiling leaves 43 —,
/// so that a copy does not fit and `auto` compacts (ADR-034 B.2) — under `--low-latency` too,
/// where every collection copied before the slice and the doit ran out of memory —, in every
/// executor.
#[test]
fn a_ceiling_compacts_with_space_3_in_every_executor() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = "| keep small | \
         keep := (1 to: 50) collect: [ :i | Array new: 100000 ]. \
         small := OrderedCollection new. \
         1 to: 3000 do: [ :i | small add: (Array with: i) ]. \
         1 to: 3000 do: [ :i | Array new: 3000 ]. \
         { keep size. small size. RuntimeDiagnostics compactions first }";
    let ceiling = format!("{}M", common::mib_beside(image, 43));
    for executor in EXECUTORS {
        for switch in [&[][..], &["--low-latency"]] {
            let options = [executor, switch, &["--heap-limit", &ceiling]].concat();
            let printed = run(image, &options, doit);
            let n = numbers(&printed);
            assert_eq!(&n[..2], &[50, 3000], "{options:?}: {printed}");
            assert!(
                n[2] >= 1,
                "{options:?}: the ceiling's collections compacted: {printed}"
            );
        }
    }
}

/// RV-Y3's hazard 7 (ADR-037 D.2's roots; slice WS-Y4): a block recursing 8 000 deep, each level
/// allocating an Array and calling `Smalltalk at:put:` (`globalAtPut`, a `Freeze` row: the domain
/// frozen by marking before it runs). Without the stack's low-water mark each freeze read every
/// frame of the process — about n²/2 frames, 32 million at 8 000 —; with it each reads the
/// frames since the last one, so the frames read stay a few per level. Every executor.
#[test]
fn a_deep_recursion_through_a_freeze_row_reads_few_frames() {
    let Some(image) = kernel() else {
        return;
    };
    let depth = 8000;
    let doit = format!(
        "| var deep before result after | \
         Smalltalk at: #YoungSpaceStopsProbe put: 0. \
         deep := [ :n | | a | a := Array new: 2. \
             n = 0 \
                 ifTrue: [ 0 ] \
                 ifFalse: [ Smalltalk at: #YoungSpaceStopsProbe put: n. \
                     (deep value: n - 1) + a size - 1 ] ]. \
         before := RuntimeDiagnostics localSpace at: {FRAMES_READ}. \
         result := deep value: {depth}. \
         after := RuntimeDiagnostics localSpace at: {FRAMES_READ}. \
         {{ result. after - before }}"
    );
    for executor in EXECUTORS {
        let options = [executor, &["--low-latency"]].concat();
        let printed = run(image, &options, &doit);
        let n = numbers(&printed);
        assert_eq!(n[0], depth, "{options:?}: {printed}");
        assert!(
            n[1] > 0 && n[1] < 16 * depth,
            "{options:?}: frames read {} for {depth} levels (n²/2 would be {})",
            n[1],
            depth * depth / 2
        );
    }
}
