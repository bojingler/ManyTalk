//! Forged receivers of the trusted code-modification and registration primitives (slice WS-K33;
//! spec §28.1, §28.3, §4.13.3; ADR-002's runtime-protected storage): each primitive below names its
//! targets through its receiver's runtime structures and writes them with the trusted writers,
//! which refuse a completed value but not a runtime-protected object. A process that forges the
//! receiver — an instance of a metaclass made by `basicNew` and filled through the barrier, or a
//! `RegionControl` made by `basicNew:` — must not reach that write; before the slice each of these
//! doits overwrote a slot of an existing `CompiledMethod` (found by the frozen code region's store
//! audit, ADR-033 stage C, slice WS-Z5).
//!
//! - `behaviorInstallMethod` (`Behavior >> primAddSelector:withMethod:`): a forged behavior whose
//!   method dictionary's `METHODS` array is a `CompiledMethod` wrote the new method into its
//!   literal frame;
//! - `behaviorRemoveSelector` (`Behavior >> primRemoveSelector:`): the same dictionary had a
//!   literal slot set to `nil`;
//! - `regionRegisterRange` (`RegionControl >> registerRangeOf:from:length:`, through
//!   `append_registration`): a forged control naming the caller's own region, its `FOOTPRINTS` a
//!   `CompiledMethod`, wrote the new `FootprintDescriptor` into its `NUM_ARGS` slot.

mod common;

use std::path::{Path, PathBuf};

/// Builds the kernel image from `corpus/` into a scratch directory, or `None` without a corpus.
fn kernel(name: &str) -> Option<PathBuf> {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    if !corpus.is_dir() {
        println!("skipped: no corpus directory");
        return None;
    }
    let dir = std::env::temp_dir().join(format!(
        "manytalk-forged-receivers-{name}-{}",
        std::process::id()
    ));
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
        .output()
        .expect("the manytalk binary runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(image)
}

/// Runs `doit` on the image and answers its printed result (the last line of standard output).
fn run(image: &Path, doit: &str) -> String {
    let out = common::manytalk_command()
        .args(["run", "--image", image.to_str().unwrap(), "--eval", doit])
        .output()
        .expect("the manytalk binary runs");
    assert!(
        out.status.success(),
        "the doit ran to its end: {}{}",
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

/// The doit's prelude: `target` a `CompiledMethod` of the kernel's tests with a literal, `before`
/// its first literal, and `f` a forged behavior — an instance of `Object class` made by `basicNew`
/// —, its method dictionary a three-slot `Array` whose `METHODS` array is `target` and whose
/// selectors name `#zork` at the twelfth entry, so that the entry's index is `target`'s first
/// literal slot (`LITERALS_START`, 11).
const FORGED_BEHAVIOR: &str = "| var target before sels dict f r | \
     Base64Test methodDictionary keysAndValuesDo: [ :s :cm | \
         (target isNil and: [ cm literals notEmpty ]) ifTrue: [ target := cm ] ]. \
     before := target literals first. \
     sels := Array new: 13. \
     1 to: 11 do: [ :i | sels at: i put: ('zz' , i printString) asSymbol ]. \
     sels at: 12 put: #zork. \
     dict := Array with: sels with: target with: 12. \
     f := Object class basicNew. \
     f instVarAt: 2 put: dict. \
     f instVarAt: 11 put: 0. ";

#[test]
fn a_forged_behavior_installs_nothing_into_a_compiled_method() {
    let Some(image) = kernel("install") else {
        return;
    };
    let doit = format!(
        "{FORGED_BEHAVIOR} r := [ f primAddSelector: #zork withMethod: Object >> #yourself. \
         #installed ] on: Error do: [ :e | #refused ]. \
         {{ r. target literals first == before }}"
    );
    assert_eq!(
        run(&image, &doit),
        "#(#refused true)",
        "behaviorInstallMethod refuses a receiver the class table does not record, and the \
         method's literal frame is unchanged"
    );
}

#[test]
fn a_forged_behavior_removes_nothing_from_a_compiled_method() {
    let Some(image) = kernel("remove") else {
        return;
    };
    let doit = format!(
        "{FORGED_BEHAVIOR} r := [ f primRemoveSelector: #zork. #removed ] \
         on: Error do: [ :e | #refused ]. \
         {{ r. target literals first == before }}"
    );
    assert_eq!(
        run(&image, &doit),
        "#(#refused true)",
        "behaviorRemoveSelector refuses a receiver the class table does not record, and the \
         method's literal frame is unchanged"
    );
}

#[test]
fn a_forged_region_control_registers_nothing_into_a_compiled_method() {
    let Some(image) = kernel("region") else {
        return;
    };
    // A forged control (`RegionControl basicNew: 4`, owned by the process): `FOOTPRINTS` a method
    // of arity 0, its count 0, its region id tried over the ids a fresh session issues until one
    // is the caller's own region's — the owner check then passes and, before the slice, the
    // registration was appended into the method's `NUM_ARGS` slot.
    let doit = "| var target var hit region data ctl | \
        Base64Test methodDictionary keysAndValuesDo: [ :s :cm | \
            (target isNil and: [ cm numArgs = 0 ]) ifTrue: [ target := cm ] ]. \
        region := OwnedRegion create. \
        data := region allocateDuring: [ Array new: 1 ]. \
        ctl := RegionControl basicNew: 4. \
        ctl basicAt: 3 put: target. \
        ctl basicAt: 4 put: 0. \
        1 to: 300 do: [ :k | hit isNil ifTrue: [ \
            ctl basicAt: 1 put: k. \
            [ ctl registerRangeOf: data from: 1 length: 1. hit := k ] on: Error do: [ :e | nil ] ] ]. \
        { hit isNil. target numArgs = 0 }";
    assert_eq!(
        run(&image, doit),
        "#(true true)",
        "regionRegisterRange refuses a control the runtime did not make, and the method's arity \
         slot is unchanged"
    );
}
