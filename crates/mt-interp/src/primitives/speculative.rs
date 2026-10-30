//! The third column of the primitive table (ADR-022 C.4, B.2; slice WS-L1.1): the functions a
//! speculative attempt runs a primitive through ([`super::PrimitiveEntry::fun_speculative`]) where
//! the row's own `fun` is not safe as it is.
//!
//! A row's column is one of three (`corpus/PRIMITIVES.md` states every row's):
//!
//! - **the row's `fun`** — a storage-free row, or one that reads only immediates, completed
//!   values, headers and runtime metadata a code modification alone changes (the moved epoch drops
//!   the attempt at its next safepoint, I), and allocates fresh storage into the attempt's chunks;
//!   the string rows read their bytes through `text::app_bytes_in`, which a shell runs through the
//!   guarded barrier;
//! - **a `Speculative` instantiation** of a row generic over the mode (`inst_var_at::<M>`,
//!   `basic_at::<M>`, …), whose accesses go through the guarded barrier: tag-1 reads and the
//!   attempt's own chunks, every other target a guard;
//! - **a function of this module**: a row whose `fun` reads its receiver's slots by trusted access
//!   — the behaviour rows, the compiled-code rows —, safe only on a receiver the runtime protects
//!   and only code modification changes, so the receiver is checked first (`Tag::RUNTIME` and the
//!   kind: a class or metaclass, a compiled method or block — a home-tagged look-alike, which a
//!   program can build, is a guard); and `valueComplete`, which completes the attempt's own
//!   construction storage alone.
//!
//! A row of the three admitted categories without a column — process state behind an
//! `ImmutableRead` row, authority-table state, shared cells, re-entering rows — is a guard: the
//! attempt is dropped before it runs and the send re-executes inline (C.7). A guard is always
//! sound; a column is an assertion this module and its tests carry.

use mt_core::layout::{class_object, well_known_classes};
use mt_core::{Branch, Oop, Tag};
use mt_heap::Heap;
use mt_process::{DropCause, Process};

use super::{PrimCall, PrimResult};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// Ends the speculative attempt as dropped by a guard (B.2).
fn guard(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process) -> Out {
    Ok(PrimResult::Control(interp.level0_drop(
        heap,
        process,
        DropCause::Guard,
    )))
}

/// Whether `oop` is a class or a metaclass the runtime protects (`Tag::RUNTIME`): what only code
/// modification changes. A home-tagged object of a metaclass's shape (`Foo class basicNew`) is no
/// such receiver.
fn is_runtime_behavior(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    if !oop.is_reference() || heap.tag(oop) != Tag::RUNTIME {
        return false;
    }
    if interp.is_instance_of_well_known(heap, oop, well_known_classes::METACLASS) {
        return true;
    }
    heap.class_index_of(oop)
        .and_then(|index| interp.class_object(heap, index).ok())
        .is_some_and(|class| {
            interp.is_instance_of_well_known(heap, class, well_known_classes::METACLASS)
        })
        && heap.len(oop) >= class_object::SLOT_COUNT
}

/// Whether `oop` is a compiled method or block the runtime protects (`Tag::RUNTIME`).
fn is_runtime_code(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    oop.is_reference()
        && heap.tag(oop) == Tag::RUNTIME
        && (interp.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_METHOD)
            || interp.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_BLOCK))
}

/// A column that runs the row's `fun` once the receiver passes `test`, a guard otherwise.
macro_rules! on_receiver {
    ($(#[$doc:meta])* $name:ident, $test:ident, $fun:path) => {
        $(#[$doc])*
        pub(crate) fn $name(
            interp: &mut Interpreter,
            heap: &mut Heap,
            process: &mut Process,
            call: &PrimCall,
        ) -> Out {
            if !$test(interp, heap, call.receiver(process)) {
                return guard(interp, heap, process);
            }
            $fun(interp, heap, process, call)
        }
    };
}

on_receiver!(
    /// `Behavior >> basicNew` on a runtime class: a fresh instance in the attempt's chunks.
    basic_new,
    is_runtime_behavior,
    super::objects::basic_new
);
on_receiver!(
    /// `Behavior >> basicNew:` on a runtime class.
    basic_new_size,
    is_runtime_behavior,
    super::objects::basic_new_size
);
on_receiver!(
    /// `Behavior >> superclass`.
    behavior_superclass,
    is_runtime_behavior,
    super::objects::behavior_superclass
);
on_receiver!(
    /// `Behavior >> name`.
    behavior_name,
    is_runtime_behavior,
    super::objects::behavior_name
);
on_receiver!(
    /// `Behavior >> instVarNames`.
    behavior_inst_var_names,
    is_runtime_behavior,
    super::objects::behavior_inst_var_names
);
on_receiver!(
    /// `Behavior >> instanceShape`.
    behavior_instance_shape,
    is_runtime_behavior,
    super::objects::behavior_instance_shape
);
on_receiver!(
    /// `Behavior >> subclasses` (republished with the world stopped and the epoch moved).
    behavior_subclasses,
    is_runtime_behavior,
    super::objects::behavior_subclasses
);
on_receiver!(
    /// `Behavior >> compiledMethodAt:`.
    behavior_method_at,
    is_runtime_behavior,
    super::objects::behavior_method_at
);
on_receiver!(
    /// `Behavior >> isAbstract`.
    behavior_is_abstract,
    is_runtime_behavior,
    super::objects::behavior_is_abstract
);
on_receiver!(
    /// `Behavior >> category`.
    behavior_category,
    is_runtime_behavior,
    super::objects::behavior_category
);
on_receiver!(
    /// `Behavior >> comment`.
    behavior_comment,
    is_runtime_behavior,
    super::objects::behavior_comment
);
on_receiver!(
    /// `Behavior >> package`.
    behavior_package,
    is_runtime_behavior,
    super::objects::behavior_package
);
on_receiver!(
    /// `Class >> classVariableNames`.
    class_variable_names,
    is_runtime_behavior,
    super::objects::class_variable_names
);
on_receiver!(
    /// `Metaclass >> soleInstance`.
    metaclass_sole_instance,
    is_runtime_behavior,
    super::objects::metaclass_sole_instance
);
on_receiver!(
    /// `ValueObject class >> valueDescriptor`.
    value_descriptor,
    is_runtime_behavior,
    super::objects::value_descriptor
);
on_receiver!(
    /// `CompiledBlock >> numArgs`.
    compiled_block_num_args,
    is_runtime_code,
    super::blocks::compiled_block_num_args
);
on_receiver!(
    /// `CompiledBlock >> method`.
    compiled_block_method,
    is_runtime_code,
    super::blocks::compiled_block_method
);
on_receiver!(
    /// `CompiledBlock >> manifest`.
    compiled_block_manifest,
    is_runtime_code,
    super::blocks::compiled_block_manifest
);
on_receiver!(
    /// `CompiledMethod >> selector`.
    method_selector,
    is_runtime_code,
    super::blocks::method_selector
);
on_receiver!(
    /// `CompiledMethod >> methodClass`.
    method_class,
    is_runtime_code,
    super::blocks::method_class
);
on_receiver!(
    /// `CompiledMethod >> numArgs`.
    method_num_args,
    is_runtime_code,
    super::blocks::method_num_args
);
on_receiver!(
    /// `CompiledMethod >> category`.
    method_category,
    is_runtime_code,
    super::blocks::method_category
);
on_receiver!(
    /// `CompiledMethod >> sourceCode`.
    method_source,
    is_runtime_code,
    super::blocks::method_source
);
on_receiver!(
    /// `CompiledMethod >> primitiveName`.
    method_primitive_name,
    is_runtime_code,
    super::blocks::method_primitive_name
);
on_receiver!(
    /// `CompiledMethod >> bytecodes`.
    method_bytecodes,
    is_runtime_code,
    super::objects::method_bytecodes
);
on_receiver!(
    /// `CompiledMethod >> literals`.
    method_literals,
    is_runtime_code,
    super::objects::method_literals
);
on_receiver!(
    /// `CompiledMethod >> header`.
    method_header,
    is_runtime_code,
    super::objects::method_header
);
on_receiver!(
    /// `CompiledMethod >> temporaries`.
    method_temps,
    is_runtime_code,
    super::objects::method_temps
);

/// `Compiler class >> primitiveEffectOf: aName` (`primitiveEffect`): the registry's effect
/// category of a name — only on a completed name (a construction-storage `String`'s bytes are
/// mutable storage).
pub(crate) fn primitive_effect(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let name = call.arg(process, 0);
    if name.is_reference() && heap.tag(name) != Tag::VALUE {
        return guard(interp, heap, process);
    }
    super::objects::primitive_effect(interp, heap, process, call)
}

/// `ValueObject >> complete` inside a speculative attempt (ADR-022 B.2: "write them in place and
/// complete values"): an immediate or a completed value answers itself; construction storage the
/// attempt allocated — in its chunks, under no grant, the owner's home being unlent at the issue
/// (C.1) — completes in place, as value construction does, and a discard takes the value away
/// with the chunks; any other receiver is a guard (completion rewrites a header no drop could
/// restore).
pub(crate) fn value_complete(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if receiver.is_immediate() || (receiver.is_reference() && heap.is_completed(receiver)) {
        return Ok(PrimResult::Return(receiver));
    }
    if !receiver.is_reference() || heap.branch(receiver) != Branch::Value {
        return Ok(PrimResult::Fail);
    }
    if !process
        .attempt
        .as_deref_mut()
        .is_some_and(|attempt| attempt.owns(heap, receiver))
    {
        return guard(interp, heap, process);
    }
    let result = if heap.format(receiver).holds_oops() {
        interp.values.complete(heap, receiver)
    } else {
        interp.values.complete_bytes(heap, receiver)
    };
    match result {
        Ok(()) => Ok(PrimResult::Return(receiver)),
        Err(_) => Ok(PrimResult::Fail),
    }
}
