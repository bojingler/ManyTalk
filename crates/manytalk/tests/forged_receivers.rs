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
//!
//! WS-K40 (WS-K34's open m1; §6.8.1, §6.8.4, §28.2): WS-K34 took a closure's block and outer
//! context each as the runtime's, not as the pair the closure was made over, and a closure is its
//! creator's own object, whose slots the barrier let the process write. A closure's copy given
//! another context of its own process wrote that context's argument slots, returned from a live
//! activation it was never given a block of and, given another method's block, ended the run with
//! a fatal error; a method compiled for another class and installed in `BlockClosure` wrote the
//! closure's outer context through its receiver-variable store, and one naming `exceptionSignal`
//! made the signalling context the closure's outer one. Every writer on a program's behalf now
//! refuses a closure, so a closure is bound to the block, context and receiver the runtime made it
//! over, and its copy to the same ones: the doits run under both executors and both Level 0 forms.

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
    run_with(image, &[], doit)
}

/// [`run`] with the runtime options `flags` (an executor, a Level 0 form).
fn run_with(image: &Path, flags: &[&str], doit: &str) -> String {
    let mut args = vec!["run"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--image", image.to_str().unwrap(), "--eval", doit]);
    let out = common::manytalk_command()
        .args(&args)
        .output()
        .expect("the manytalk binary runs");
    assert!(
        out.status.success(),
        "{flags:?}: the doit ran to its end: {}{}",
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
    // literal slot. Since slice WS-K40 the store into the copy is refused before the activation.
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
    // body's arity message named a mismatch there was none of). Since slice WS-K40 the store of
    // the forged block is refused too (a closure's slots are the runtime's), so the closure keeps
    // the `nil` block `basicNew:` gave it, which the activation refuses.
    check(
        "| fb cb r s | fb := BlockClosure basicNew: 3. cb := CompiledBlock basicNew: 12. \
         cb basicAt: 1 put: 0. cb basicAt: 2 put: 0. cb basicAt: 3 put: 4. \
         cb basicAt: 7 put: #[1 2 3 4 5 6 7 8 9 200 201 202]. \
         s := [ fb basicAt: 1 put: cb. #stored ] on: OwnershipError do: [ :e | #refused ]. \
         r := [ fb value. #ran ] on: Error do: [ :e | \
             (e messageText includesSubstring: 'the runtime did not make') \
                 ifTrue: [ #refused ] ifFalse: [ e messageText ] ]. \
         { s. r. [ 3 + 4 ] value }",
        "#(#refused #refused 7)",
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
    // its slots as an activation's). A closure's block and a context are the runtime's alone now;
    // since slice WS-K40 the store of the control into the closure is refused first.
    check(
        "| ctl fb c r0 r1 r2 r3 | ctl := OwnedRegion create control. \
         fb := BlockClosure basicNew: 3. \
         r0 := [ fb basicAt: 1 put: ctl. #stored ] on: OwnershipError do: [ :e | #refused ]. \
         r1 := [ fb numArgs ] on: Error do: [ :e | #refused ]. \
         c := Context basicNew: 14. \
         c basicAt: 1 put: Processor activeProcess. c basicAt: 3 put: ctl. \
         r2 := [ c tempAt: 1 ] on: Error do: [ :e | #refused ]. \
         r3 := [ c method ] on: Error do: [ :e | #refused ]. \
         { r0. r1. r2. r3. [ :a :b | a ] numArgs. thisContext method notNil }",
        "#(#refused #refused #refused #refused 2 true)",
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

/// The runtime options the WS-K40 doits run under: both executors, and both Level 0 forms on the
/// reference executor and on the parallel one.
const EXECUTORS_AND_LEVEL0: [&[&str]; 6] = [
    &[],
    &["--parallel"],
    &["--level0"],
    &["--level0=broad"],
    &["--parallel", "--level0"],
    &["--parallel", "--level0=broad"],
];

/// Asserts that `doit` answers `expected` under every option set of [`EXECUTORS_AND_LEVEL0`].
fn check_everywhere(doit: &str, expected: &str, why: &str) {
    let Some(image) = kernel() else {
        return;
    };
    for flags in EXECUTORS_AND_LEVEL0 {
        assert_eq!(run_with(image, flags, doit), expected, "{flags:?}: {why}");
    }
}

/// The WS-K40 doit's methods: `k40ctx:` answers its activation (an argument and an immutable
/// binding), `k40blk` a closure over another method's eleven cells, `k40live:` hands its own live
/// activation to a block, and two methods installed in `BlockClosure` — `k40poke:` compiled for
/// `OrderedCollection` (its `firstIndex` is a closure's slot 2, the outer context) and
/// `k40signal` naming `exceptionSignal`.
const K40_METHODS: &str = "Object addSelector: #k40ctx: withMethod: (Compiler compile: \
         'k40ctx: a | b := (a printString) | ^ thisContext' in: Object classified: #k40). \
     Object addSelector: #k40blk withMethod: (Compiler compile: 'k40blk | var a var b var c \
         var d var e var f var g var h var i var j var k | ^ [ :x | k := x ]' \
         in: Object classified: #k40). \
     Object addSelector: #k40live: withMethod: (Compiler compile: \
         'k40live: aBlock ^ aBlock value: thisContext' in: Object classified: #k40). \
     BlockClosure addSelector: #k40poke: withMethod: (Compiler compile: \
         'k40poke: x firstIndex := x' in: OrderedCollection classified: #k40). \
     BlockClosure addSelector: #k40signal withMethod: (Compiler compile: \
         'k40signal <primitive: #exceptionSignal> ^ #failed' in: BlockClosure classified: #k40). ";

#[test]
fn a_closure_is_bound_to_the_block_and_context_it_was_made_over() {
    // WS-K34's open m1 (slice WS-K40; §6.8.1, §6.8.4, §28.2). Before the slice, each forgery on a
    // closure's copy took: (1) another method's context as its outer one, through `basicAt:put:`
    // — the block's store wrote that context's argument `a`, which `tempAt:put:` refuses with
    // `ImmutableError`; (2) another method's runtime block — its outer store of the eleventh cell
    // ended the run with a fatal error; (3) a live activation as its outer one — the block's `^`
    // returned `#forgedReturn` from `k40live:`, an activation it was never given a block of; (4)
    // the outer context through a receiver-variable store of a method compiled for another class;
    // (5) the signalling context as its outer one, written by `exceptionSignal`. Each store is
    // refused now (`OwnershipError`, and the signal primitive fails into its method), the copy's
    // three slots are still the original's, the context's argument is untouched, and the copy
    // still writes its own outer cell.
    check_everywhere(
        &format!(
            "| var t blk ret ctx other copy back r1 r2 r3 r4 r5 same | \
             t := 0. blk := [ :x | t := x ]. ret := [ :x | ^ x ]. {K40_METHODS} \
             ctx := 3 k40ctx: #original. other := 3 k40blk compiledBlock. \
             copy := blk shallowCopy. back := ret shallowCopy. \
             r1 := [ copy basicAt: 2 put: ctx. copy value: #forged. #stored ] \
                 on: OwnershipError do: [ :e | #refused ]. \
             r2 := [ copy basicAt: 1 put: other. copy value: #forged. #stored ] \
                 on: OwnershipError do: [ :e | #refused ]. \
             r3 := 3 k40live: [ :c | [ back basicAt: 2 put: c. back value: #forgedReturn. \
                 #stored ] on: OwnershipError do: [ :e | #refused ] ]. \
             r4 := [ copy k40poke: ctx. copy value: #forged. #stored ] \
                 on: OwnershipError do: [ :e | #refused ]. \
             r5 := copy k40signal. \
             same := (1 to: 3) allSatisfy: [ :i | (copy basicAt: i) == (blk basicAt: i) ]. \
             {{ r1. r2. r3. r4. r5. same. ctx tempAt: 1. copy value: 7. t }}"
        ),
        "#(#refused #refused #refused #refused #failed true #original 7 7)",
        "no program-reachable store rebinds a closure's block, outer context or receiver",
    );
}

#[test]
fn a_closure_without_the_runtime_slots_is_refused() {
    // Slice WS-K40: WS-K34's checks read a closure's block with a slot read that ended the run
    // with a fatal error for a `BlockClosure basicNew` (no slot) and for the copy of a closure
    // `basicResize:` shrank; the activation and the block rows refuse a closure without the
    // runtime's three slots. `instVarAt:put:` refuses every index of a closure, and the string
    // builder primitive, named by a method installed in `BlockClosure`, fails into the method
    // and writes nothing.
    check_everywhere(
        "| var t blk resized r1 r2 r3 r4 r5 r6 | t := 0. blk := [ :x | t := x ]. \
         BlockClosure addSelector: #k40append: withMethod: (Compiler compile: \
             'k40append: s <primitive: #stringBuilderNextPutAll> ^ #failed' \
             in: BlockClosure classified: #k40). \
         r1 := [ BlockClosure basicNew value. #ran ] on: Error do: [ :e | #refused ]. \
         r2 := [ BlockClosure basicNew numArgs ] on: Error do: [ :e | #refused ]. \
         r3 := [ BlockClosure basicNew compiledBlock ] on: Error do: [ :e | #refused ]. \
         resized := blk shallowCopy. \
         r4 := [ resized basicResize: 1. resized shallowCopy value: 5. #ran ] \
             on: Error do: [ :e | #refused ]. \
         r5 := [ blk instVarAt: 1 put: nil. #stored ] on: OwnershipError do: [ :e | #refused ]. \
         r6 := blk k40append: 'abc'. \
         { r1. r2. r3. r4. r5. r6. (blk basicAt: 1) == blk compiledBlock. blk value: 3. t }",
        "#(#refused #refused #refused #refused #refused #failed true 3 3)",
        "a closure without the runtime's three slots is refused, and no reflective store or \
         misapplied primitive writes a closure",
    );
}

#[test]
fn ordinary_closures_their_copies_non_local_return_and_ensure_are_unchanged() {
    // What WS-K40's refusals sit on, the same before and after the slice: closures over a doit's
    // cell and nested ones, `copy` and `shallowCopy` of a closure (bound to the same block,
    // context and receiver: they write the same cell), a non-local return from a closure and from
    // its copy, `ensure:` and `ifCurtailed:` on a normal and a non-local exit, a handler block,
    // `valueWithArguments:` and `numArgs`.
    check_everywhere(
        "| var t log b c nested r1 r2 r3 r4 r5 | t := 0. log := OrderedCollection new. \
         b := [ :x | t := t + x ]. c := b copy. \
         c value: 2. b value: 3. (b shallowCopy) value: 4. \
         nested := [ :x | [ :y | t := t + x + y ] ]. (nested value: 10) value: 20. \
         Object addSelector: #k40find: withMethod: (Compiler compile: 'k40find: aCollection \
             aCollection do: [ :x | x > 2 ifTrue: [ ^ x ] ]. ^ nil' \
             in: Object classified: #k40). \
         Object addSelector: #k40copied: withMethod: (Compiler compile: 'k40copied: aCollection \
             | blk | blk := [ :x | x > 2 ifTrue: [ ^ x * 10 ] ]. aCollection do: blk copy. ^ nil' \
             in: Object classified: #k40). \
         Object addSelector: #k40ensure: withMethod: (Compiler compile: \
             'k40ensure: aLog [ ^ #returned ] ensure: [ aLog add: #ensured ]' \
             in: Object classified: #k40). \
         Object addSelector: #k40curtailed: withMethod: (Compiler compile: \
             'k40curtailed: aLog [ ^ #curtailed ] ifCurtailed: [ aLog add: #unwound ]' \
             in: Object classified: #k40). \
         r1 := 3 k40find: #(1 2 5 7). r2 := 3 k40copied: #(1 2 5 7). \
         r3 := 3 k40ensure: log. r4 := 3 k40curtailed: log. \
         [ log add: #body ] ensure: [ log add: #after ]. \
         r5 := [ 1 / 0 ] on: ZeroDivide do: [ :e | #caught ]. \
         { t. r1. r2. r3. r4. log asArray. r5. ([ :p :q | p + q ] valueWithArguments: #(1 2)). \
           c numArgs. c compiledBlock == b compiledBlock. [ :p | p ] copy numArgs }",
        "#(39 5 50 #returned #curtailed #(#ensured #unwound #body #after) #caught 3 1 true 1)",
        "closures, their copies, non-local returns and unwind blocks behave as before",
    );
}
