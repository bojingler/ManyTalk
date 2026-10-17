//! The primitive table: every name of `corpus/PRIMITIVES.md` (and the `Web-*` host primitives)
//! with its effect category (§30.1, ADR-006 hook 9) and implementation. A primitive answers
//! [`PrimResult::Return`], fails into its method body ([`PrimResult::Fail`]), or transfers
//! control after pushing frames ([`PrimResult::Pushed`] / [`PrimResult::Control`]); a fatal
//! runtime error is an `Err`. No primitive exposes an address or a worker identity (hook 10).

mod blocks;
mod exceptions;
pub mod facilities;
mod numbers;
mod objects;
mod ownership;
mod processes;
mod system;
mod text;

use std::collections::HashMap;
use std::sync::OnceLock;

use mt_authority::AccessFault;
use mt_bytecode::EffectCategory as E;
use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{FaultCompletion, Process};

use crate::{Interpreter, Step, VmError};

/// How a primitive ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimResult {
    /// Replace receiver and arguments by this value.
    Return(Oop),
    /// Fall through to the method body (`corpus/PRIMITIVES.md` "Fails").
    Fail,
    /// The primitive pushed frames; the loop continues with them.
    Pushed,
    /// The primitive transferred control; report this step.
    Control(Step),
}

/// The receiver and arguments of a primitive send: positions in the process's value stack
/// (never copies, because the primitive may allocate and the collector may move them).
#[derive(Clone, Copy, Debug)]
pub struct PrimCall {
    /// The primitive name from the table.
    pub name: &'static str,
    /// Scratch slot of the `CompiledMethod` whose primitive runs (a slot, not an oop: the
    /// primitive may allocate, and the interpreter's scratch holder is a root).
    pub method_slot: usize,
    /// Scratch slot of the selector of the send (several methods share one primitive).
    pub selector_slot: usize,
    /// Stack index of the first argument; the receiver sits at `base - 1`.
    pub base: usize,
    /// Number of arguments.
    pub arity: usize,
}

impl PrimCall {
    /// The method whose primitive runs.
    pub fn method(&self, interp: &Interpreter) -> Oop {
        interp.scratch[self.method_slot]
    }

    /// The selector of the send.
    pub fn selector(&self, interp: &Interpreter) -> Oop {
        interp.scratch[self.selector_slot]
    }

    /// The receiver.
    pub fn receiver(&self, process: &Process) -> Oop {
        process.stack[self.base - 1]
    }

    /// Argument `i` (0-based).
    pub fn arg(&self, process: &Process, i: usize) -> Oop {
        process.stack[self.base + i]
    }
}

/// A primitive implementation. `Err` is fatal to the process.
pub type PrimFn =
    fn(&mut Interpreter, &mut Heap, &mut Process, &PrimCall) -> Result<PrimResult, VmError>;

/// One row of the table.
pub struct PrimitiveEntry {
    /// The symbolic name used in `<primitive: #name>` pragmas.
    pub name: &'static str,
    /// The effect category (§30.1); parenthesised effects of `PRIMITIVES.md` ("that of the
    /// block") are `Unclassified`.
    pub effect: E,
    /// The implementation.
    pub fun: PrimFn,
}

const fn entry(name: &'static str, effect: E, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry { name, effect, fun }
}

/// A primitive this slice does not implement: it always fails into its method body.
pub fn not_implemented(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// The table, in `corpus/PRIMITIVES.md` order, followed by the `Web-*` host primitives.
pub static PRIMITIVES: &[PrimitiveEntry] = &[
    // Objects and reflection
    entry("identityEqual", E::Pure, objects::identity_equal),
    entry("semanticEqual", E::Pure, objects::semantic_equal),
    entry("semanticHash", E::Pure, objects::semantic_hash),
    entry("identityHash", E::Pure, objects::identity_hash),
    entry("objectClass", E::ImmutableRead, objects::object_class),
    entry(
        "objectIsReadOnly",
        E::ImmutableRead,
        objects::object_is_read_only,
    ),
    entry(
        "performWithArguments",
        E::Unclassified,
        objects::perform_with_arguments,
    ),
    entry("instVarAt", E::ManagedReadWrite, objects::inst_var_at),
    entry(
        "instVarAtPut",
        E::ManagedReadWrite,
        objects::inst_var_at_put,
    ),
    entry("basicAt", E::ManagedReadWrite, objects::basic_at),
    entry("basicAtPut", E::ManagedReadWrite, objects::basic_at_put),
    entry("basicSize", E::ImmutableRead, objects::basic_size),
    entry("basicResize", E::ManagedReadWrite, ownership::basic_resize),
    entry("shallowCopy", E::ManagedReadWrite, objects::shallow_copy),
    entry("basicNew", E::ManagedReadWrite, objects::basic_new),
    entry("basicNewSize", E::ManagedReadWrite, objects::basic_new_size),
    entry(
        "behaviorSuperclass",
        E::ImmutableRead,
        objects::behavior_superclass,
    ),
    entry("behaviorName", E::ImmutableRead, objects::behavior_name),
    entry(
        "behaviorInstVarNames",
        E::ImmutableRead,
        objects::behavior_inst_var_names,
    ),
    entry(
        "behaviorSubclasses",
        E::ManagedReadWrite,
        objects::behavior_subclasses,
    ),
    entry(
        "behaviorMethodDictionary",
        E::ManagedReadWrite,
        objects::behavior_method_dictionary,
    ),
    entry(
        "behaviorMethodAt",
        E::ManagedReadWrite,
        objects::behavior_method_at,
    ),
    entry(
        "behaviorInstallMethod",
        E::ReflectiveModification,
        objects::behavior_install_method,
    ),
    entry(
        "behaviorRemoveSelector",
        E::ReflectiveModification,
        objects::behavior_remove_selector,
    ),
    entry(
        "behaviorIsAbstract",
        E::ImmutableRead,
        objects::behavior_is_abstract,
    ),
    entry(
        "behaviorCategory",
        E::ImmutableRead,
        objects::behavior_category,
    ),
    entry(
        "behaviorComment",
        E::ImmutableRead,
        objects::behavior_comment,
    ),
    entry(
        "behaviorPackage",
        E::ImmutableRead,
        objects::behavior_package,
    ),
    entry(
        "classVariableNames",
        E::ImmutableRead,
        objects::class_variable_names,
    ),
    entry(
        "metaclassSoleInstance",
        E::ImmutableRead,
        objects::metaclass_sole_instance,
    ),
    // Values
    entry(
        "valueComplete",
        E::ManagedReadWrite,
        objects::value_complete,
    ),
    entry(
        "valueFromFields",
        E::ManagedReadWrite,
        objects::value_from_fields,
    ),
    entry(
        "valueDescriptor",
        E::ImmutableRead,
        objects::value_descriptor,
    ),
    entry(
        "valueIsCompleted",
        E::ImmutableRead,
        objects::value_is_completed,
    ),
    entry(
        "valueClassDeclare",
        E::ReflectiveModification,
        objects::value_class_declare,
    ),
    // Numbers
    entry("integerArithmetic", E::Pure, numbers::integer_arithmetic),
    entry("integerCompare", E::Pure, numbers::integer_compare),
    entry("integerAsFloat", E::Pure, numbers::integer_as_float),
    entry(
        "smallIntegerMaxVal",
        E::Pure,
        numbers::small_integer_max_val,
    ),
    entry("floatArithmetic", E::Pure, numbers::float_arithmetic),
    entry("floatCompare", E::Pure, numbers::float_compare),
    entry("floatFunction", E::Pure, numbers::float_function),
    entry("floatTruncated", E::Pure, numbers::float_truncated),
    entry("floatPrintString", E::Pure, numbers::float_print_string),
    // Text, symbols, bytes, characters
    entry(
        "characterFromCodePoint",
        E::Pure,
        text::character_from_code_point,
    ),
    entry("characterCodePoint", E::Pure, text::character_code_point),
    entry("stringAt", E::ImmutableRead, text::string_at),
    entry("stringSize", E::ImmutableRead, text::string_size),
    entry("stringAsSymbol", E::Pure, text::string_as_symbol),
    entry("symbolAsString", E::Pure, text::symbol_as_string),
    entry("stringEncodeUtf8", E::Pure, text::string_encode_utf8),
    entry(
        "bytesDecodeUtf8",
        E::ManagedReadWrite,
        text::bytes_decode_utf8,
    ),
    entry(
        "byteBufferAsByteArray",
        E::ManagedReadWrite,
        text::byte_buffer_as_byte_array,
    ),
    entry(
        "stringBuilderNextPut",
        E::ManagedReadWrite,
        text::string_builder_next_put,
    ),
    entry(
        "stringBuilderNextPutAll",
        E::ManagedReadWrite,
        text::string_builder_next_put_all,
    ),
    // Processes, contexts, dynamic bindings, process-local state
    entry("activeProcess", E::ProcessState, processes::active_process),
    entry("processYield", E::Suspension, processes::process_yield),
    entry("processName", E::ImmutableRead, processes::process_name),
    entry(
        "processSetName",
        E::ProcessState,
        processes::process_set_name,
    ),
    entry(
        "processPriority",
        E::ProcessState,
        processes::process_priority,
    ),
    entry(
        "processIsTerminated",
        E::ProcessState,
        processes::process_is_terminated,
    ),
    entry("contextSender", E::ProcessState, processes::context_sender),
    entry("contextMethod", E::ProcessState, processes::context_method),
    entry(
        "contextReceiver",
        E::ProcessState,
        processes::context_receiver,
    ),
    entry("contextPC", E::ProcessState, processes::context_pc),
    entry("contextHome", E::ProcessState, processes::context_home),
    entry(
        "contextTempAt",
        E::ManagedReadWrite,
        processes::context_temp_at,
    ),
    entry(
        "contextTempAtPut",
        E::ManagedReadWrite,
        processes::context_temp_at_put,
    ),
    entry(
        "dynamicBindingIsBound",
        E::ProcessState,
        processes::dynamic_binding_is_bound,
    ),
    entry(
        "dynamicBindingValue",
        E::ProcessState,
        processes::dynamic_binding_value,
    ),
    entry(
        "dynamicBindingBind",
        E::ProcessState,
        processes::dynamic_binding_bind,
    ),
    entry(
        "dynamicBindingUnbind",
        E::ProcessState,
        processes::dynamic_binding_unbind,
    ),
    entry(
        "processLocalIsBound",
        E::ProcessState,
        processes::process_local_is_bound,
    ),
    entry(
        "processLocalValue",
        E::ProcessState,
        processes::process_local_value,
    ),
    entry(
        "processLocalSet",
        E::ProcessState,
        processes::process_local_set,
    ),
    // Blocks, compiled code, safe callables
    entry("blockValue", E::Unclassified, blocks::block_value),
    entry(
        "blockValueWithArguments",
        E::Unclassified,
        blocks::block_value_with_arguments,
    ),
    entry("blockNumArgs", E::ImmutableRead, blocks::block_num_args),
    entry(
        "blockCompiledBlock",
        E::ImmutableRead,
        blocks::block_compiled_block,
    ),
    entry(
        "compiledBlockNumArgs",
        E::ImmutableRead,
        blocks::compiled_block_num_args,
    ),
    entry(
        "compiledBlockMethod",
        E::ImmutableRead,
        blocks::compiled_block_method,
    ),
    entry(
        "compiledBlockManifest",
        E::ImmutableRead,
        blocks::compiled_block_manifest,
    ),
    entry("methodSelector", E::ImmutableRead, blocks::method_selector),
    entry("methodClass", E::ImmutableRead, blocks::method_class),
    entry("methodNumArgs", E::ImmutableRead, blocks::method_num_args),
    entry("methodCategory", E::ImmutableRead, blocks::method_category),
    entry("methodSource", E::ImmutableRead, blocks::method_source),
    entry(
        "methodPrimitiveName",
        E::ImmutableRead,
        blocks::method_primitive_name,
    ),
    entry("methodPragmas", E::ManagedReadWrite, blocks::method_pragmas),
    entry(
        "safeCallableCreate",
        E::ManagedReadWrite,
        blocks::safe_callable_create,
    ),
    entry(
        "safeCallableValue",
        E::Unclassified,
        blocks::safe_callable_value,
    ),
    entry(
        "safeCallableValueWithArguments",
        E::Unclassified,
        blocks::safe_callable_value_with_arguments,
    ),
    entry(
        "safeCallableNumArgs",
        E::ImmutableRead,
        blocks::safe_callable_num_args,
    ),
    entry(
        "safeCallableCaptureNames",
        E::ImmutableRead,
        blocks::safe_callable_capture_names,
    ),
    // Exceptions and unwinding
    entry("handlerMarker", E::Pure, not_implemented),
    entry("unwindMarker", E::Pure, not_implemented),
    entry(
        "exceptionSignal",
        E::Unclassified,
        exceptions::exception_signal,
    ),
    entry(
        "exceptionReturn",
        E::ProcessState,
        exceptions::exception_return,
    ),
    entry(
        "exceptionRetry",
        E::ProcessState,
        exceptions::exception_retry,
    ),
    entry(
        "exceptionRetryUsing",
        E::ProcessState,
        exceptions::exception_retry_using,
    ),
    entry(
        "exceptionResume",
        E::ProcessState,
        exceptions::exception_resume,
    ),
    entry(
        "exceptionOuter",
        E::Unclassified,
        exceptions::exception_outer,
    ),
    entry(
        "unhandledException",
        E::External,
        exceptions::unhandled_exception,
    ),
    entry(
        "escapeSchemaFor",
        E::ImmutableRead,
        objects::escape_schema_for,
    ),
    // Ownership
    entry("regionCreate", E::Authority, ownership::region_create),
    entry(
        "regionControlDescriptor",
        E::ImmutableRead,
        ownership::region_control_descriptor,
    ),
    entry(
        "regionIsSealed",
        E::ManagedReadWrite,
        ownership::region_is_sealed,
    ),
    entry(
        "regionRegisterSubregion",
        E::Authority,
        ownership::region_register_subregion,
    ),
    entry(
        "regionRegisterRange",
        E::Authority,
        ownership::region_register_range,
    ),
    entry(
        "regionRegisterDisjointRanges",
        E::Authority,
        ownership::region_register_disjoint_ranges,
    ),
    entry(
        "regionUnregister",
        E::Authority,
        ownership::region_unregister,
    ),
    entry(
        "regionRegisteredFootprints",
        E::ManagedReadWrite,
        ownership::region_registered_footprints,
    ),
    entry(
        "footprintIsValid",
        E::ManagedReadWrite,
        ownership::footprint_is_valid,
    ),
    entry(
        "footprintUnion",
        E::ManagedReadWrite,
        ownership::footprint_union,
    ),
    entry(
        "allocationDomainCurrent",
        E::ProcessState,
        ownership::allocation_domain_current,
    ),
    entry(
        "allocationDomainSelect",
        E::Authority,
        ownership::allocation_domain_select,
    ),
    // System
    entry("globalAt", E::ManagedReadWrite, system::global_at),
    entry(
        "globalAtPut",
        E::ReflectiveModification,
        system::global_at_put,
    ),
    entry(
        "globalIncludesKey",
        E::ManagedReadWrite,
        system::global_includes_key,
    ),
    entry("globalKeys", E::ManagedReadWrite, system::global_keys),
    entry("transcriptWrite", E::External, system::transcript_write),
    entry("transcriptFlush", E::External, system::transcript_flush),
    entry(
        "compilerEvaluate",
        E::ReflectiveModification,
        system::compiler_evaluate,
    ),
    // Shared storage, transfer units, boundary assessment and failure publication (ADR-011 C.4,
    // E, F): implemented in `mt-facilities`, reached through the `facilities` stand-in until the
    // primitive registry lands (see `primitives::facilities`).
    entry(
        "sharedStorageCreate",
        E::ManagedReadWrite,
        facilities::forward,
    ),
    entry("sharedAt", E::ManagedReadWrite, facilities::forward),
    entry("sharedAtPut", E::ManagedReadWrite, facilities::forward),
    entry("sharedReadOnly", E::ManagedReadWrite, facilities::forward),
    entry("sharedSize", E::ImmutableRead, facilities::forward),
    entry("sharedMode", E::ImmutableRead, facilities::forward),
    entry(
        "sharedControlReference",
        E::ManagedReadWrite,
        facilities::forward,
    ),
    entry("transferUnitDefine", E::Authority, facilities::forward),
    entry("transferUnitUnseal", E::Authority, facilities::forward),
    entry("boundaryAssess", E::ProcessState, facilities::forward),
    entry("failureEncode", E::ManagedReadWrite, facilities::forward),
    entry(
        "failureReconstruct",
        E::ManagedReadWrite,
        facilities::forward,
    ),
    // Web-* host primitives (corpus/Web-Server/PRIMITIVES.md), served by `Host::net_operation`.
    entry("clockMonotonicMillis", E::External, system::host_operation),
    entry("clockSleepMillis", E::Suspension, system::host_operation),
    entry("clockWallMillis", E::External, system::host_operation),
    entry("entropyBytes", E::External, system::host_operation),
    entry("fileRead", E::External, system::host_operation),
    entry("netAccept", E::Suspension, system::host_operation),
    entry("netClose", E::External, system::host_operation),
    entry("netListen", E::External, system::host_operation),
    entry("netLocalPort", E::External, system::host_operation),
    entry("netRead", E::Suspension, system::host_operation),
    entry("netShutdown", E::External, system::host_operation),
    entry("netWrite", E::External, system::host_operation),
];

/// Number of entries that are implemented (not [`not_implemented`]).
pub fn implemented_count() -> usize {
    PRIMITIVES
        .iter()
        .filter(|e| !std::ptr::fn_addr_eq(e.fun, not_implemented as PrimFn))
        .count()
}

/// `name → effect` for every entry, for `mt_boot::BootOptions::primitive_effects`.
pub fn primitive_table() -> &'static [(&'static str, E)] {
    static TABLE: OnceLock<Vec<(&'static str, E)>> = OnceLock::new();
    TABLE.get_or_init(|| PRIMITIVES.iter().map(|e| (e.name, e.effect)).collect())
}

/// The table index of the primitive named `name`.
pub fn lookup(name: &[u8]) -> Option<u16> {
    static INDEX: OnceLock<HashMap<&'static [u8], u16>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            PRIMITIVES
                .iter()
                .enumerate()
                .map(|(i, e)| (e.name.as_bytes(), i as u16))
                .collect()
        })
        .get(name)
        .copied()
}

/// A barrier fault inside a primitive: drop receiver and arguments and signal the exception;
/// the resumption value, if any, becomes the value of the send.
pub(crate) fn fault(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    fault: AccessFault,
) -> PrimResult {
    process.stack.truncate(call.base - 1);
    PrimResult::Control(interp.raise_fault(heap, process, fault, FaultCompletion::PushValue))
}

/// A SmallInteger argument, or `None` (the primitive fails).
pub(crate) fn int_arg(call: &PrimCall, process: &Process, i: usize) -> Option<i64> {
    call.arg(process, i).small_integer_value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete_and_unique() {
        let names: Vec<&str> = PRIMITIVES.iter().map(|e| e.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "duplicate primitive names");
        assert_eq!(PRIMITIVES.len(), 123 + 12 + 12);
        assert!(
            PRIMITIVES
                .iter()
                .filter(|e| std::ptr::fn_addr_eq(e.fun, facilities::forward as PrimFn))
                .count()
                == 12,
            "the facility rows forward to mt-facilities"
        );
        assert_eq!(primitive_table().len(), PRIMITIVES.len());
        assert_eq!(
            lookup(b"blockValue"),
            Some(names.iter().position(|n| *n == "blockValue").unwrap() as u16)
        );
        assert_eq!(lookup(b"nope"), None);
        assert!(
            implemented_count() >= 80,
            "{} implemented",
            implemented_count()
        );
        assert_eq!(
            primitive_table()
                .iter()
                .find(|(n, _)| *n == "processYield")
                .map(|(_, e)| *e),
            Some(E::Suspension)
        );
    }
}
