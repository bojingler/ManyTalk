//! The primitive table: every name of `corpus/PRIMITIVES.md` (and the `Web-*` host primitives)
//! with its effect category (§30.1, ADR-006 hook 9) and implementation. A primitive answers
//! [`PrimResult::Return`], fails into its method body ([`PrimResult::Fail`]), transfers
//! control after pushing frames ([`PrimResult::Pushed`] / [`PrimResult::Control`]) or parks the
//! process on a wait ([`PrimResult::Park`], ADR-011 B.2); a fatal runtime error is an `Err`. No
//! primitive exposes an address or a worker identity (hook 10).
//!
//! [`PrimitiveRegistry`] is the table the interpreter resolves `<primitive: #name>` against:
//! this crate's [`PRIMITIVES`] first, then the tables other crates contribute
//! (`mt-facilities`, ADR-011 C.4); `manytalk` assembles it for the interpreter and for the
//! image builder's effect categories.

mod blocks;
pub mod concurrency;
mod exceptions;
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
use mt_process::{FaultCompletion, Process, WaitReason};

use crate::{Interpreter, Step, VmError};

/// The acceptance and return of grants (ADR-018 B.3, B.6; WS-A6): what a compound acceptance
/// answers and how a return step ends.
pub use ownership::{
    BorrowAssignment, BorrowPlan, BorrowRefusal, FootprintCoverage, GrantSet, LeaseReturn,
    SequentialLending,
};
/// The lease, footprint and grant primitives of structured execution (ADR-018 J), implemented
/// beside the ownership primitives and registered by `mt_facilities::structured`; each fails
/// into its method body until its stream (WS-A6, WS-A8) fills it.
pub use ownership::{
    footprint_release, lease_return, lease_state, lease_temporary_footprints, leases_snapshot,
    region_grants, region_whole_footprint, shared_storage_footprint,
};

/// The activation of a one-shot callable for a process other than the running one, which
/// structured execution shares with `childCreate` (ADR-018 E.3, F.3).
pub(crate) use blocks::activate_safe_callable_for;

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
    /// The condition is unsatisfied: the waiter is registered, receiver and arguments stay in
    /// place, the send is re-executed on wake (ADR-011 B.2).
    Park(WaitReason),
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
    entry("numberCompare", E::Pure, numbers::number_compare),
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
    entry(
        "exportProjectionFor",
        E::ImmutableRead,
        objects::export_projection_for,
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
    entry(
        "allocationDomainDefaultLease",
        E::ProcessState,
        ownership::allocation_domain_default_lease,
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
    entry(
        "bindingsSeal",
        E::ReflectiveModification,
        system::bindings_seal,
    ),
    entry(
        "codeModificationState",
        E::Diagnostics,
        system::code_modification_state,
    ),
    entry("transcriptWrite", E::External, system::transcript_write),
    entry("transcriptFlush", E::External, system::transcript_flush),
    entry(
        "compilerEvaluate",
        E::ReflectiveModification,
        system::compiler_evaluate,
    ),
    entry(
        "compilerWarnings",
        E::Diagnostics,
        system::compiler_warnings,
    ),
    // Web-* host primitives (corpus/Web-Server/PRIMITIVES.md), served by `Host::net_operation`.
    entry("clockMonotonicMillis", E::External, system::host_operation),
    entry("clockSleepMillis", E::Suspension, system::clock_sleep),
    entry("clockWallMillis", E::External, system::host_operation),
    entry("entropyBytes", E::External, system::host_operation),
    entry("fileRead", E::External, system::host_service),
    entry("netAccept", E::Suspension, system::host_service),
    entry("netClose", E::External, system::host_operation),
    entry("netListen", E::External, system::host_operation),
    entry("netLocalPort", E::External, system::host_operation),
    entry("netRead", E::Suspension, system::host_service),
    entry("netShutdown", E::External, system::host_operation),
    entry("netWrite", E::External, system::host_service),
    // Concurrency and scheduling (ADR-011 A.1, B, C.4, G; M2 slice 1)
    entry(
        "checkpointReach",
        E::Suspension,
        concurrency::checkpoint_reach,
    ),
    entry(
        "checkpointAwait",
        E::Suspension,
        concurrency::checkpoint_await,
    ),
    entry(
        "scheduleInstall",
        E::Diagnostics,
        concurrency::schedule_install,
    ),
    entry(
        "scheduleUninstall",
        E::Diagnostics,
        concurrency::schedule_uninstall,
    ),
    entry(
        "scheduleStatus",
        E::Diagnostics,
        concurrency::schedule_status,
    ),
    entry(
        "processCheckCancellation",
        E::ProcessState,
        concurrency::process_check_cancellation,
    ),
    entry(
        "processesSnapshot",
        E::Diagnostics,
        concurrency::processes_snapshot,
    ),
    entry("ledgerCounts", E::Diagnostics, concurrency::ledger_counts),
    entry(
        "collectGarbage",
        E::Diagnostics,
        concurrency::collect_garbage,
    ),
    entry(
        "classTableIncludes",
        E::Diagnostics,
        objects::class_table_includes,
    ),
    entry(
        "valueIsReferenceFree",
        E::Diagnostics,
        objects::value_is_reference_free,
    ),
    entry("faultInject", E::Diagnostics, concurrency::fault_inject),
    entry(
        "childCreate",
        E::IndependentCreation,
        concurrency::child_create,
    ),
    entry(
        "taskObservation",
        E::ProcessState,
        concurrency::task_observation,
    ),
    entry("taskCancel", E::ProcessState, concurrency::task_cancel),
];

/// The primitive registry of one interpreter (ADR-011 C.4): the tables in order, every name
/// resolving to the first table that defines it (a later table may not redefine a kernel
/// primitive; debug builds assert it).
#[derive(Clone)]
pub struct PrimitiveRegistry {
    entries: Vec<&'static PrimitiveEntry>,
    index: HashMap<&'static [u8], u16>,
}

impl Default for PrimitiveRegistry {
    /// This crate's table alone.
    fn default() -> Self {
        PrimitiveRegistry::with(&[PRIMITIVES])
    }
}

impl std::fmt::Debug for PrimitiveRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrimitiveRegistry")
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl PrimitiveRegistry {
    /// A registry over `tables`, in order.
    pub fn with(tables: &[&'static [PrimitiveEntry]]) -> PrimitiveRegistry {
        let mut entries = Vec::new();
        let mut index = HashMap::new();
        for table in tables {
            for entry in table.iter() {
                let id = entries.len() as u16;
                let previous = index.insert(entry.name.as_bytes(), id);
                debug_assert!(
                    previous.is_none(),
                    "primitive {} is defined by two tables",
                    entry.name
                );
                if previous.is_none() {
                    entries.push(entry);
                }
            }
        }
        PrimitiveRegistry { entries, index }
    }

    /// The registry index of the primitive named `name`.
    pub fn lookup(&self, name: &[u8]) -> Option<u16> {
        self.index.get(name).copied()
    }

    /// The entry at `id` (an index [`lookup`](Self::lookup) answered).
    pub fn entry(&self, id: u16) -> &'static PrimitiveEntry {
        self.entries[usize::from(id)]
    }

    /// Number of primitives.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `name → effect` for every entry (`mt_boot::BootOptions::primitive_effects`).
    pub fn table(&self) -> Vec<(&'static str, E)> {
        self.entries.iter().map(|e| (e.name, e.effect)).collect()
    }

    /// Whether `name` is in the registry and implemented (not the always-failing placeholder).
    pub fn is_implemented(&self, name: &str) -> bool {
        self.lookup(name.as_bytes())
            .is_some_and(|id| !std::ptr::fn_addr_eq(self.entry(id).fun, not_implemented as PrimFn))
    }

    /// Every primitive name, in registry order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.entries.iter().map(|e| e.name)
    }
}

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

/// The most objects [`authorize_graph_read`] visits before it refuses a graph.
pub(crate) const GRAPH_READ_NODES: usize = 1 << 16;

/// Authorizes a Read of every heap object reachable from `roots` within `depth` pointer steps
/// (the roots are at step 0) under the process's authority. A primitive calls it before it
/// hands an argument graph to code that reads the graph without the barrier, such as the host
/// (§4.1: unauthorized reads are rejected before contents are touched; ADR-002). Completed
/// values pass without a check but are still walked, because their fields may embed identity
/// references (§1.4, §1.6). A runtime-protected object, or one another principal owns, answers
/// its fault (`OwnershipError`). The walk is breadth-first, visits each object once at its
/// shallowest step, allocates nothing on the heap, and stops at [`GRAPH_READ_NODES`] objects:
/// a larger graph answers [`AccessFault::NoSuchSlot`], and the primitive then fails.
pub(crate) fn authorize_graph_read(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    roots: &[Oop],
    depth: usize,
) -> Result<(), AccessFault> {
    let mut readable = |oop: Oop| {
        if heap.tag(oop) == mt_core::Tag::VALUE {
            return Ok(());
        }
        mt_authority::resolve_object(
            &interp.authority,
            &mut process.authority,
            heap,
            oop,
            mt_authority::Access::Read,
        )
        .map(|_| ())
    };
    if depth == 0 {
        return roots
            .iter()
            .filter(|oop| oop.is_reference())
            .try_for_each(|&oop| readable(oop));
    }
    let mut seen = std::collections::HashSet::new();
    let mut queue: std::collections::VecDeque<(Oop, usize)> =
        roots.iter().map(|&root| (root, 0)).collect();
    while let Some((oop, step)) = queue.pop_front() {
        if !oop.is_reference() || !seen.insert(oop) {
            continue;
        }
        if seen.len() > GRAPH_READ_NODES {
            return Err(AccessFault::NoSuchSlot);
        }
        readable(oop)?;
        if step < depth && heap.format(oop).holds_oops() {
            queue.extend((0..heap.len(oop)).map(|i| (heap.slot(oop, i), step + 1)));
        }
    }
    Ok(())
}

/// [`authorize_graph_read`] for a primitive: `None` when the graph may be read, otherwise how
/// the primitive ends — the fault signalled at the send, or a failure for a graph beyond
/// [`GRAPH_READ_NODES`].
pub(crate) fn authorize_reads(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    roots: &[Oop],
    depth: usize,
) -> Option<PrimResult> {
    match authorize_graph_read(interp, heap, process, roots, depth) {
        Ok(()) => None,
        Err(AccessFault::NoSuchSlot) => Some(PrimResult::Fail),
        Err(f) => Some(fault(interp, heap, process, call, f)),
    }
}

/// The first `n` elements of `array`, a caller-supplied Array that a primitive spreads into a
/// send, an activation, an actor message or a new value, read through the barrier with
/// `process`'s authority (ADR-002, §4.2, §14.1): an Array the process may not read — say a
/// retained alias into a unit an envelope moved into an actor — faults with `OwnershipError`
/// before the primitive has any effect, where a trusted read would have copied the foreign
/// contents (the A4.7 review). Allocates nothing.
pub(crate) fn read_arguments(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    array: Oop,
    n: usize,
) -> Result<Vec<Oop>, AccessFault> {
    (0..n)
        .map(|i| {
            mt_authority::read_slot_resolving(
                &interp.authority,
                &mut process.authority,
                heap,
                array,
                i,
            )
        })
        .collect()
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
        // The kernel table of `corpus/PRIMITIVES.md` (the `bindingsSeal` and
        // `codeModificationState` of ADR-014, the `collectGarbage` of M2 slice 2 for the H2
        // hand-over tests of ADR-015, the `classTableIncludes` of M2's exit, and ADR-016's
        // `exportProjectionFor` and `valueIsReferenceFree`; M2's `transcriptTake` was retired
        // in M3, when the `Transcript` service actor took over the fan-out, ADR-017 J; and
        // `numberCompare`, the total numeric order of the Foundation's §1.8.4,
        // `allocationDomainDefaultLease` of ADR-018 A9.4 and `compilerWarnings` of slice A13),
        // the twelve `Web-*` host primitives and the twelve concurrency primitives of M2 slice 1.
        assert_eq!(PRIMITIVES.len(), 132 + 12 + 12);
        assert_eq!(primitive_table().len(), PRIMITIVES.len());
        let registry = PrimitiveRegistry::default();
        assert_eq!(registry.len(), PRIMITIVES.len());
        assert!(!registry.is_empty());
        assert_eq!(registry.lookup(b"childCreate"), lookup(b"childCreate"));
        assert_eq!(
            registry.entry(registry.lookup(b"taskCancel").unwrap()).name,
            "taskCancel"
        );
        assert!(registry.is_implemented("checkpointReach"));
        assert!(!registry.is_implemented("handlerMarker"));
        assert!(!registry.is_implemented("nope"));
        assert_eq!(registry.table().len(), PRIMITIVES.len());
        assert_eq!(registry.names().count(), PRIMITIVES.len());
        assert!(format!("{registry:?}").contains("entries"));
        static EXTRA: &[PrimitiveEntry] = &[entry("extraPrimitive", E::Pure, not_implemented)];
        let combined = PrimitiveRegistry::with(&[PRIMITIVES, EXTRA]);
        assert_eq!(combined.len(), PRIMITIVES.len() + 1);
        assert_eq!(
            combined.lookup(b"extraPrimitive"),
            Some(PRIMITIVES.len() as u16)
        );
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
