//! Forged receivers and arguments of the trusted primitives (slices WS-K33 and WS-K34; spec §28.2,
//! §28.3, §4.13.3, §4.14.5; ADR-002's runtime-protected storage): each primitive below names its
//! targets through a receiver's or an argument's runtime structures and reads or writes them with
//! the trusted accessors, which refuse a completed value but not a runtime-protected object. A
//! process that forges the object — an instance of a metaclass made by `basicNew` and filled
//! through the barrier, a `RegionControl`, a `SharedRegion` or a `CompiledMethod` made by
//! `basicNew:` — must not reach that access; before the slices each of these doits read or wrote
//! what the forged object named (WS-K33's three were found by the frozen code region's store audit,
//! ADR-033 stage C, slice WS-Z5; WS-K34's by WS-K33's review).
//!
//! WS-K33:
//!
//! - `behaviorInstallMethod` (`Behavior >> primAddSelector:withMethod:`): a forged behavior whose
//!   method dictionary's `METHODS` array is a `CompiledMethod` wrote the new method into its
//!   literal frame;
//! - `behaviorRemoveSelector` (`Behavior >> primRemoveSelector:`): the same dictionary had a
//!   literal slot set to `nil`;
//! - `regionRegisterRange` (`RegionControl >> registerRangeOf:from:length:`, through
//!   `append_registration`): a forged control naming the caller's own region, its `FOOTPRINTS` a
//!   `CompiledMethod`, wrote the new `FootprintDescriptor` into its `NUM_ARGS` slot.
//!
//! WS-K34:
//!
//! - `classSeal` (`Class >> privateSealDefined`): a forged class made whatever its class-variables
//!   slot named read-only;
//! - `classBind` (`Class >> primBind`): a forged class was bound in `Smalltalk` and linked into
//!   `Object`'s subclasses, and `Object class` into `Class`'s;
//! - `classUpdate` (`Class >> primUpdate:`): a forged instance of `Object class` changed the real
//!   metaclass's package (and would have replaced its declarations record);
//! - `behaviorMethodDictionary` and `classVariableNames`: a forged class's slots named a real
//!   `RegionControl`, whose protected slots the snapshot answered;
//! - `basicNew` (`Behavior >> basicNew`): a forged class naming an abstract class's index and an
//!   identity kind instantiated it (a `Boolean`);
//! - `sharedRegionControl`, `regionGrants` and `allocationDomainSelect` (through
//!   `shared_region_of`): a forged `SharedRegion` naming a shared region's id was taken for its
//!   capability, so `allocateDuring:` allocated into a region nobody had handed the process;
//! - the install primitive's method argument: a `CompiledMethod` made by `basicNew:` was installed
//!   without the verifier (§28.3: methods are validated resources);
//! - any method may name any primitive (`<primitive: #behaviorSuperclass>` compiled into `Object`):
//!   the behavior primitives read the slots of whatever receiver they were sent to, a real
//!   `RegionControl`'s protected ones too.
//!
//! The last test runs the legitimate paths these refusals sit on: a class defined, sealed, updated
//! and bound at run time, a method compiled and installed into it, its reflection, a region's
//! registration and a shared region's allocation.

mod common;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The kernel image built from `corpus/` into a scratch directory once for every test of the file,
/// or `None` without a corpus. A run reads the image and never writes it.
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
                .join(format!("manytalk-forged-receivers-{}", std::process::id()));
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
        })
        .as_deref()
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
/// literal slot (`LITERALS_START`, 11), and its `CLASS_INDEX` `Object`'s, 0 ([`FORGED_CLASS`]).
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
     f instVarAt: 10 put: 0. f instVarAt: 11 put: 0. ";

#[test]
fn a_forged_behavior_installs_nothing_into_a_compiled_method() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = format!(
        "{FORGED_BEHAVIOR} r := [ f primAddSelector: #zork withMethod: Object >> #yourself. \
         #installed ] on: Error do: [ :e | #refused ]. \
         {{ r. target literals first == before }}"
    );
    assert_eq!(
        run(image, &doit),
        "#(#refused true)",
        "behaviorInstallMethod refuses a receiver the class table does not record, and the \
         method's literal frame is unchanged"
    );
}

#[test]
fn a_forged_behavior_removes_nothing_from_a_compiled_method() {
    let Some(image) = kernel() else {
        return;
    };
    let doit = format!(
        "{FORGED_BEHAVIOR} r := [ f primRemoveSelector: #zork. #removed ] \
         on: Error do: [ :e | #refused ]. \
         {{ r. target literals first == before }}"
    );
    assert_eq!(
        run(image, &doit),
        "#(#refused true)",
        "behaviorRemoveSelector refuses a receiver the class table does not record, and the \
         method's literal frame is unchanged"
    );
}

#[test]
fn a_forged_region_control_registers_nothing_into_a_compiled_method() {
    let Some(image) = kernel() else {
        return;
    };
    // A forged control (`RegionControl basicNew: 4`, owned by the process): `FOOTPRINTS` a method
    // of arity 0, its count 0, its region id the caller's own region's, which the region's
    // descriptor — a value every holder may read — answers (`instVarAt: 1`; WS-K33's review m1:
    // a search over ids proved nothing once the id passed the search's bound). The owner check
    // then passes and, before WS-K33, the registration was appended into the method's `NUM_ARGS`
    // slot (the test failed with the RUNTIME tag check taken out). The real control still
    // registers a range of the same object.
    let doit = "| var target region data ctl r | \
        Base64Test methodDictionary keysAndValuesDo: [ :s :cm | \
            (target isNil and: [ cm numArgs = 0 ]) ifTrue: [ target := cm ] ]. \
        region := OwnedRegion create. \
        data := region allocateDuring: [ Array new: 2 ]. \
        ctl := RegionControl basicNew: 4. \
        ctl basicAt: 1 put: (region descriptor instVarAt: 1). \
        ctl basicAt: 3 put: target. \
        ctl basicAt: 4 put: 0. \
        r := [ ctl registerRangeOf: data from: 1 length: 1. #registered ] \
            on: Error do: [ :e | #refused ]. \
        { r. target numArgs = 0. \
          (region control registerRangeOf: data from: 2 length: 1) isNil not }";
    assert_eq!(
        run(image, doit),
        "#(#refused true true)",
        "regionRegisterRange refuses a control the runtime did not make, and the method's arity \
         slot is unchanged"
    );
}

/// Asserts that `doit` answers `expected` on the kernel image (skipped without a corpus).
fn check(doit: &str, expected: &str, why: &str) {
    let Some(image) = kernel() else {
        return;
    };
    assert_eq!(run(image, doit), expected, "{why}");
}

/// The prelude of the forged-class doits: `f`, an instance of `Object class` made by `basicNew`,
/// every slot `nil` until the doit stores into it through the barrier (`instVarAt:put:` index =
/// the class layout's slot + 1: 1 SUPERCLASS, 2 METHOD_DICTIONARY, 4 NAME, 6 CLASS_VARIABLES,
/// 10 CLASS_INDEX, 11 KIND) — but its `CLASS_INDEX`, `Object`'s own, 0 (the first class the boot
/// defines), so that the class table has a record at the index and only
/// `is_recorded_behavior`'s comparison of the record's class object with `f` refuses it (the
/// review of slice WS-K34, m4: with the slot `nil` the index read alone refused it).
const FORGED_CLASS: &str = "f := Object class basicNew. f instVarAt: 10 put: 0. ";

#[test]
fn a_forged_class_seals_nothing() {
    // M1 (`classSeal`): every binding the forged class's CLASS_VARIABLES named became read-only
    // under the world stop — a user Array here, ChangeJournal's `var Recorder` binding in the
    // review.
    check(
        &format!(
            "| victim f r | victim := Array with: #zork with: 1. {FORGED_CLASS} \
             f instVarAt: 6 put: (Array with: victim). \
             r := [ f privateSealDefined. #sealed ] on: Error do: [ :e | #refused ]. \
             {{ r. victim isReadOnly }}"
        ),
        "#(#refused false)",
        "classSeal refuses a class the class table does not record, and the Array it named stays \
         writable",
    );
}

#[test]
fn a_forged_class_binds_nothing() {
    // M2 (`classBind`): the forged class was bound as `Zork`, linked into `Object`'s subclasses,
    // and its metaclass `Object class` into `Class`'s.
    check(
        &format!(
            "| f r | {FORGED_CLASS} f instVarAt: 1 put: Object. f instVarAt: 4 put: #Zork. \
             r := [ f primBind. #bound ] on: Error do: [ :e | #refused ]. \
             {{ r. Smalltalk includesKey: #Zork. Object subclasses includes: f. \
                Class subclasses includes: Object class }}"
        ),
        "#(#refused false false false)",
        "classBind refuses a class the class table does not record, and nothing is published",
    );
}

#[test]
fn a_forged_class_updates_no_metaclass() {
    // m3 (`classUpdate`): the update wrote the forged class's metaclass — the real `Object class`
    // —: its package, and its declarations record replaced by a larger one.
    check(
        &format!(
            "| f r before | before := Object class package. {FORGED_CLASS} \
             r := [ f primUpdate: {{ #package -> #Zork }}. #updated ] \
                 on: Error do: [ :e | #refused ]. \
             {{ r. Object class package == before }}"
        ),
        "#(#refused true)",
        "classUpdate refuses a class the class table does not record, and Object class keeps its \
         package",
    );
}

#[test]
fn a_forged_class_reads_no_protected_slots() {
    // M3 (`behaviorMethodDictionary`, `classVariableNames`): the snapshot read whatever the
    // forged class's slots named — a real `RegionControl`'s protected `FOOTPRINTS` Array as the
    // method of `#c`, its region id as a class variable's name.
    check(
        &format!(
            "| ctl f r1 r2 | ctl := OwnedRegion create control. {FORGED_CLASS} \
             f instVarAt: 2 put: (Array with: #(#a #b #c #d) with: ctl with: 4). \
             f instVarAt: 6 put: (Array with: ctl). \
             r1 := [ (f methodDictionary at: #c) class name ] on: Error do: [ :e | #refused ]. \
             r2 := [ f classVariableNames ] on: Error do: [ :e | #refused ]. \
             {{ r1. r2 }}"
        ),
        "#(#refused #refused)",
        "methodDictionary and classVariableNames refuse a class the class table does not record",
    );
}

#[test]
fn a_forged_class_instantiates_no_abstract_class() {
    // m4 (`basicNew`): the abstract flag came from the forged class's KIND slot and the class from
    // its CLASS_INDEX slot, so one index of the search answered a `Boolean`, which
    // `Boolean basicNew` refuses.
    check(
        &format!(
            "| f var hit r | {FORGED_CLASS} f instVarAt: 11 put: 0. \
             1 to: 1000 do: [ :k | hit isNil ifTrue: [ \
                 f instVarAt: 10 put: k. \
                 [ f basicNew class == Boolean ifTrue: [ hit := k ] ] \
                     on: Error do: [ :e | nil ] ] ]. \
             r := [ Boolean basicNew. #instantiated ] on: Error do: [ :e | #refused ]. \
             {{ hit. r }}"
        ),
        "#(nil #refused)",
        "basicNew refuses a class the class table does not record",
    );
}

#[test]
fn a_forged_shared_region_is_no_capability() {
    // M4 (`shared_region_of`): a `SharedRegion basicNew: 4` naming a shared region's id — the
    // manager reads it from the region's descriptor — was taken for the region's capability, so
    // `allocateDuring:` allocated into it; the capability is the runtime's object alone (§4.14.5,
    // ADR-019 J.1–J.2).
    check(
        "| shared fake r | shared := SharedRegion create. fake := SharedRegion basicNew: 4. \
         fake basicAt: 1 put: (shared descriptor instVarAt: 1). \
         r := [ fake allocateDuring: [ Array new: 1 ]. #allocated ] \
             on: Error do: [ :e | #refused ]. \
         { r. (shared allocateDuring: [ Array new: 1 ]) size }",
        "#(#refused 1)",
        "a SharedRegion the runtime did not make selects no allocation domain, and the real one \
         still does",
    );
}

#[test]
fn a_forged_compiled_method_installs_nowhere() {
    // m2 (the install primitive's method argument): a `CompiledMethod basicNew: 12` with its
    // arity set was installed into `Object` without the verifier's say (§28.3; `verifier.rs`).
    check(
        "| m r | m := CompiledMethod basicNew: 12. m basicAt: 1 put: 0. \
         r := [ Object primAddSelector: #zork withMethod: m. #installed ] \
             on: Error do: [ :e | #refused ]. \
         { r. (Object primMethodAt: #zork) isNil }",
        "#(#refused true)",
        "behaviorInstallMethod installs only a method the runtime's compiler or loader made",
    );
}

#[test]
fn a_primitive_any_method_names_reads_no_protected_receiver() {
    // Any method may name any primitive: `behaviorSuperclass` compiled into `Object` and sent to
    // a real `RegionControl` answered the control's protected region id (§28.2). The behavior
    // primitives now take a recorded class or metaclass alone, so the method's body answers.
    check(
        "| ctl | Object addSelector: #zorkSuper withMethod: (Compiler \
             compile: 'zorkSuper <primitive: #behaviorSuperclass> ^ #failed' \
             in: Object classified: #zork). \
         ctl := OwnedRegion create control. \
         { ctl zorkSuper. Object zorkSuper isNil }",
        "#(#failed true)",
        "behaviorSuperclass refuses a receiver the class table does not record, and still \
         answers a class's superclass",
    );
}

#[test]
fn the_legitimate_paths_still_work() {
    // What the refusals above sit on: a class defined, sealed, updated and bound at run time
    // (classDefine, classSeal, classUpdate, classBind), methods compiled into it and its
    // metaclass and installed, an instance made through basicNew, the class's reflection, a
    // region's registration with the runtime's control and an allocation into a shared region
    // through the runtime's capability.
    check(
        "| name class m inst shared region data cvn md | \
         name := ('K34Legit' , (Array new: 1) identityHash printString , 'x') asSymbol. \
         class := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. \
             #instVars -> #(#alpha). #classVars -> { #Limit. 'var Hits' }. \
             #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests' }. \
         class privateSealDefined. \
         class primUpdate: { #comment -> 'updated' }. \
         class primBind. \
         m := Compiler compile: 'alpha ^ alpha' in: class classified: #k34. \
         class addSelector: #alpha withMethod: m. \
         class class addSelector: #make withMethod: \
             (Compiler compile: 'make ^ self basicNew' in: class class classified: #k34). \
         inst := class make. \
         md := class methodDictionary. \
         cvn := class classVariableNames. \
         shared := SharedRegion create. \
         region := OwnedRegion create. \
         data := region allocateDuring: [ Array new: 2 ]. \
         { (Smalltalk at: name) == class. inst alpha. (md at: #alpha) == m. cvn size. \
           class comment. class superclass name. class class soleInstance == class. \
           (class class methodDictionary includesKey: #make). \
           (shared allocateDuring: [ Array new: 1 ]) size. \
           (region registerRangeOf: data from: 1 length: 1) isNil not. class name == name }",
        "#(true nil true 2 'updated' #IdentityObject true true 1 true true)",
        "the run-time definition, compilation, installation, reflection, registration and shared \
         allocation paths are unchanged",
    );
}

#[test]
fn a_copied_closure_writes_no_compiled_method() {
    // The sweep (WS-K34): `blockValue` took a closure by its class, and a closure is its
    // creator's own object, so a `shallowCopy` of a real one could name any object as its outer
    // context — here an Array whose PROCESS slot is the running process and whose OUTER slot is a
    // `CompiledMethod` —, and the block's store into an outer temporary wrote that method's first
    // literal slot.
    check(
        "| var pad var t var target outer inner copy fake before r | \
         Base64Test methodDictionary keysAndValuesDo: [ :s :cm | \
             (target isNil and: [ cm literals size > 1 ]) ifTrue: [ target := cm ] ]. \
         before := target literals copy. \
         pad := 0. outer := [ [ :x | pad. t := x ] ]. \
         inner := outer value. \
         copy := inner shallowCopy. \
         fake := Array new: 10. \
         fake at: 1 put: Processor activeProcess. \
         fake at: 7 put: target. \
         r := [ copy basicAt: 2 put: fake. copy value: 42. #ran ] on: Error do: [ :e | #refused ]. \
         { r. target literals = before. (inner value: 7) = 7 }",
        "#(#refused true true)",
        "a closure whose outer context is not a context the runtime made is not activated, and \
         the real closure still is",
    );
}

#[test]
fn a_forged_closure_runs_no_unverified_code() {
    // The sweep (WS-K34; §28.3): a `BlockClosure basicNew: 3` over a `CompiledBlock basicNew:`
    // ran its bytecodes — nothing verified them — until the interpreter met a stack underflow and
    // ended the run with a fatal error. The refusal names itself (the review's n2: the method
    // body's arity message named a mismatch there was none of).
    check(
        "| fb cb r | fb := BlockClosure basicNew: 3. cb := CompiledBlock basicNew: 12. \
         cb basicAt: 1 put: 0. cb basicAt: 2 put: 0. cb basicAt: 3 put: 4. \
         cb basicAt: 7 put: #[1 2 3 4 5 6 7 8 9 200 201 202]. \
         fb basicAt: 1 put: cb. \
         r := [ fb value. #ran ] on: Error do: [ :e | \
             (e messageText includesSubstring: 'the runtime did not make') \
                 ifTrue: [ #refused ] ifFalse: [ e messageText ] ]. \
         { r. [ 3 + 4 ] value }",
        "#(#refused 7)",
        "a closure over a block the runtime did not make is not activated",
    );
}

#[test]
fn capability_look_alikes_act_on_nothing() {
    // The sweep (WS-K34): the handles of leases, tasks and cancellation took their identity from
    // their class, their length and a holder or principal slot their maker fills, so a
    // `basicNew:` look-alike naming the caller and any record index was returned, cancelled or
    // had its target cancelled (here an index no record has: before the slice each answered as
    // the real handle's no-op does). The runtime allocates every handle runtime-protected.
    check(
        "| me lease task cap r1 r2 r3 | \
         me := (RuntimeDiagnostics ownerOf: (Array new: 1)) at: 2. \
         lease := BorrowLease basicNew: 5. lease basicAt: 1 put: 12345. lease basicAt: 2 put: me. \
         r1 := [ lease return. #returned ] on: Error do: [ :e | #refused ]. \
         task := Task basicNew: 6. task basicAt: 1 put: 12345. task basicAt: 2 put: me. \
         r2 := [ task cancel. #cancelled ] on: Error do: [ :e | #refused ]. \
         cap := CancellationCapability basicNew: 3. cap basicAt: 1 put: 12345. \
         r3 := [ cap cancel. #cancelled ] on: Error do: [ :e | #refused ]. \
         { r1. r2. r3 }",
        "#(#refused #refused #refused)",
        "leaseReturn, taskCancel and cancellationCancel refuse a handle the runtime did not make",
    );
}

#[test]
fn a_forged_superclass_defines_nothing() {
    // The sweep (WS-K34): `classDefine` took its superclass by `is_class_object`, so a forged
    // class — given, or bound under a name by `Smalltalk at:put:` — became a recorded class's
    // SUPERCLASS, and the new class's lookup would walk the forged method dictionary.
    check(
        &format!(
            "| f r | {FORGED_CLASS} f instVarAt: 1 put: Object. \
             r := [ Behavior primDefine: {{ #name -> #K34Evil. #superclass -> f }}. #defined ] \
                 on: Error do: [ :e | #refused ]. \
             {{ r }}"
        ),
        "#(#refused)",
        "classDefine refuses a superclass the class table does not record",
    );
}

#[test]
fn forged_closures_and_contexts_answer_nothing() {
    // The review of slice WS-K34, m3: `blockNumArgs` took its closure's block by the closure's
    // class (a forged closure over a real `RegionControl` answered the control's region id as its
    // arity), and the context rows took their receiver by class (a `Context basicNew: 14` answered
    // its slots as an activation's). A closure's block and a context are the runtime's alone now.
    check(
        "| ctl fb c r1 r2 r3 | ctl := OwnedRegion create control. \
         fb := BlockClosure basicNew: 3. fb basicAt: 1 put: ctl. \
         r1 := [ fb numArgs ] on: Error do: [ :e | #refused ]. \
         c := Context basicNew: 14. \
         c basicAt: 1 put: Processor activeProcess. c basicAt: 3 put: ctl. \
         r2 := [ c tempAt: 1 ] on: Error do: [ :e | #refused ]. \
         r3 := [ c method ] on: Error do: [ :e | #refused ]. \
         { r1. r2. r3. [ :a :b | a ] numArgs. thisContext method notNil }",
        "#(#refused #refused #refused 2 true)",
        "blockNumArgs and the context rows refuse what the runtime did not make, and still \
         answer for what it did",
    );
}

#[test]
fn a_forged_failure_description_reconstructs_nothing() {
    // The review of slice WS-K34, m2: `failureReconstruct` took its description by class and the
    // schema's class by its shape, then allocated an instance of that class raw and
    // runtime-protected — a `FailureDescription basicNew` whose schema named `Boolean` answered a
    // Boolean, which `Boolean basicNew` refuses. The description must be the encoder's (tag 1) and
    // the class a recorded `Exception` class; the encoder's own still reconstructs.
    check(
        "| d s r e | s := Array new: 7. s at: 1 put: Boolean. \
         d := FailureDescription basicNew. \
         d instVarAt: 2 put: s. d instVarAt: 4 put: #typed. \
         r := [ d reconstruct class name ] on: Error do: [ :x | #refused ]. \
         e := (FailureDescription of: (ZeroDivide new messageText: 'k34'; yourself)) reconstruct. \
         { r. e isNil or: [ e isKindOf: Exception ] }",
        "#(#refused true)",
        "failureReconstruct refuses a description the encoder did not make",
    );
}
