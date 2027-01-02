//! The primitive table: every name of `corpus/PRIMITIVES.md` (and the `Web-*` host primitives)
//! with its effect category (§30.1, ADR-006 hook 9) and implementation. A primitive answers
//! [`PrimResult::Return`], fails into its method body ([`PrimResult::Fail`]), transfers
//! control after pushing frames ([`PrimResult::Pushed`] / [`PrimResult::Control`]) or parks the
//! process on a wait ([`PrimResult::Park`], ADR-011 B.2); a fatal runtime error is an `Err`. No
//! primitive exposes an address or a worker identity (hook 10).
//!
//! [`PrimitiveRegistry`] is the table the interpreter resolves `<primitive: #name>` against:
//! this crate's [`PRIMITIVES`] first, then the tables other crates contribute
//! (`mt-facilities`, ADR-011 C.4; `mt-tx`, ADR-019 A.7); `manytalk` assembles it for the
//! interpreter and for the image builder's effect categories.
//!
//! Every row carries its transaction class (slice M5.0; ADR-019 H.1–H.2, [`TxClass`]): its
//! effect category's ([`TxClass::of`]) or, for the rows H.2's table lists as exceptions, the one
//! [`PrimitiveEntry::classified`] gives it; and a second function slot for the primitives whose
//! behaviour depends on the access mode ([`PrimitiveEntry::fun_in_attempt`], C.1), which the
//! attempt's send calls instead of `fun`: since slice WS-T1.1 the reflective stores
//! `instVarAt:put:`, `basicAt:put:` and `contextTempAt:put:` and the string builder's appends,
//! each the `InAttempt` instantiation of a function generic over `transactions::Mode` (C.5); since
//! WS-T1.2 the facilities' `sharedAt` and `sharedAtPut` (TL2); since WS-T1.3 the observations
//! `processName`, `processPriority` and `processIsTerminated`, which refuse another process
//! (H.1), and `mt-tx`'s `afterCommit`, which registers inside an attempt (H.4); for TESSERA
//! the bulk replace of a `ByteBuffer`'s bytes, `byteBufferReplaceFrom` (ADR-T01 F row H11),
//! a store as the builder's appends are.
//!
//! **The effect gate** (H.1; slice WS-T1.3): `Interpreter::send_in::<InAttempt>` refuses a
//! `Forbidden` or `Staged` row with `TransactionEffectError` before its function runs, whatever
//! it would have done; `send_in::<Plain>` reads no class at all, so ordinary execution pays
//! nothing for the classification.

mod arguments;
mod blocks;
mod bytes;
mod clean_blocks;
pub mod concurrency;
mod exceptions;
mod layouts;
mod numbers;
pub(crate) mod objects;
pub(crate) mod ownership;
mod processes;
mod remote;
mod sha384;
mod speculative;
mod system;
mod text;
mod trust;

#[cfg(debug_assertions)]
#[doc(hidden)]
pub use objects::{BeforeCodeStop, before_code_stops};
pub(crate) use objects::{MethodGroup, before_code_stop, declared_size, instance_size};
pub(crate) use text::CharPositions;
#[doc(hidden)]
pub use text::char_positions_stale;

use std::collections::HashMap;
use std::sync::OnceLock;

use mt_authority::{AccessFault, Plain};
use mt_bytecode::EffectCategory as E;
use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{FaultCompletion, Process, WaitReason};

use crate::transactions::{InAttempt, PlainLowLatency, Speculative};
use crate::{Interpreter, Step, VmError};

/// Each primitive's number of arguments, which a method that declares it has at least.
pub use arguments::ARGUMENTS;
/// The attempt function of `leaseTemporaryFootprints` (ADR-020 H.5, O; slice WS-A10.2): temporary
/// footprints over the transaction's own leases.
pub use ownership::lease_temporary_footprints_in_attempt;
/// The read-only record of the diagnostics primitives (tag 1, immediates and Symbols), shared
/// with restricted Level 0's `level0Stats` (`crate::level0`, ADR-022 N.1).
pub(crate) use ownership::read_only_record;
/// The acceptance and return of grants (ADR-018 B.3, B.6; WS-A6): what a compound acceptance
/// answers and how a return step ends.
pub use ownership::{
    BorrowAssignment, BorrowPlan, BorrowRefusal, FootprintCoverage, GrantSet, LeaseReturn,
    PlanVerdict, SequentialLending,
};
/// What the end of a registration's owner takes from its descriptor (`crate::retirement`).
pub(crate) use ownership::{
    Registered, covered_by_range, end_range, registered, release_all_covered, release_covered,
    release_saved,
};
/// The management of a shared storage (§4.14.1, §4.14.4), registered by `mt_facilities`.
pub use ownership::{
    StorageControl, shared_storage_register_disjoint_ranges, shared_storage_register_range,
    shared_storage_registered_footprints, shared_storage_unregister,
};
/// The lease, footprint and grant primitives of structured execution (ADR-018 J), implemented
/// beside the ownership primitives and registered by `mt_facilities::structured`; each fails
/// into its method body until its stream (WS-A6, WS-A8) fills it.
pub use ownership::{
    footprint_release, lease_return, lease_state, lease_temporary_footprints, leases_snapshot,
    region_grants, region_whole_footprint, shared_storage_footprint,
};
/// The shared-region primitives of transactions' milestone (ADR-019 J, O), implemented beside
/// the ownership primitives and registered by `mt-facilities`: declared by slice M5.0, filled by
/// WS-A9.4 (§4.14.5: creation with its manager, the manager's control).
pub use ownership::{shared_region_control, shared_region_create};
/// The host's seal of a class side (ADR-035 B.7; slice WS-AP1), `manytalk build --project`'s
/// load step's, through [`crate::Interpreter::seal_class_side_by_host`].
pub(crate) use system::{PreparedUpdate, seal_class_side_by_host};

/// The activation of a one-shot callable for a process other than the running one, which
/// structured execution shares with `childCreate` (ADR-018 E.3, F.3).
pub(crate) use blocks::activate_safe_callable_for;
/// The environment of a safe callable's template, built once for a structured operation's common
/// callable over immutable bindings only (slice WS-K91).
pub(crate) use blocks::build_environment;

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

/// The classes whose methods may send a code-modification primitive's private method outside
/// the build's load step (ADR-035 K.2; slice WS-MV1, the review's M1): the four that declare the
/// primitives, whose System extensions announce every change they make (`Behavior >>
/// primAddSelector:withMethod:` and kin), and `PackageManager`, whose compound sequences announce
/// one record each. Either side of each.
pub const CODE_MODIFYING_CLASSES: [&str; 5] = [
    "Behavior",
    "Class",
    "PackageManager",
    "SystemDictionary",
    "ValueClass",
];

/// Whether a code-modification primitive may run for `call` (ADR-035 K.2; slice WS-MV1, the
/// review's M1). A method whose selector begins with `private` — the corpus's `<primitive:>`
/// methods `privateAddSelector:withMethod:`, `privateDefine:`, `privateAt:put:` and kin, which
/// announce nothing — changes code only inside the build's load step
/// ([`Interpreter::set_load_step`], the host's alone) or when the method sending it is one of
/// [`CODE_MODIFYING_CLASSES`]' — the sender's frame, a block's home method's class, compared by
/// its class index with the kernel's own classes, read from the globals at the run's first
/// code-modification primitive (a class merely named `Behavior` does not pass). Anywhere else
/// the primitive fails before any effect and the method's body runs, which announces the change
/// as the primitive's own selector does (`primAddSelector:withMethod:`). A primitive method of
/// another name, which a program may compile, is left to the notifier's backstop, which counts
/// the epoch's advances against the records.
pub fn code_change_permitted(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> bool {
    use mt_bytecode::layout::method;
    use mt_core::layout::class_object;
    // Read the kernel's classes before anything this primitive could change rebinds a name.
    let kernel = interp.code_modifying_indices(heap);
    if interp.load_step() {
        return true;
    }
    let own = call.method(interp);
    if !own.is_reference() || !heap.format(own).holds_oops() || heap.len(own) <= method::SELECTOR {
        return true;
    }
    let selector = heap.slot(own, method::SELECTOR);
    let private = selector.is_reference()
        && crate::runtime::rt_bytes(heap, selector)
            .is_ok_and(|bytes| bytes.starts_with(b"private"));
    if !private {
        return true;
    }
    let Some(class) = caller_instance_class(interp, heap, process) else {
        return false;
    };
    crate::runtime::rt_int(heap, class, class_object::CLASS_INDEX)
        .is_ok_and(|index| kernel.contains(&index))
}

/// The class whose method sends the running primitive's method — the sender's frame, a block's
/// home method's class, its instance side for a metaclass — or `None` when the frame names none
/// (the shared reading of [`code_change_permitted`] and, since slice WS-MV6, of the spawn's
/// caller check, `actors::prim_spawn`).
pub fn caller_instance_class(interp: &Interpreter, heap: &Heap, process: &Process) -> Option<Oop> {
    use mt_bytecode::layout::{block, method};
    use mt_core::layout::class_object;
    use mt_process::FrameKind;
    let frame = process.frames.last()?;
    let code = frame.code;
    if !code.is_reference() || !heap.format(code).holds_oops() {
        return None;
    }
    let home = if frame.kind == FrameKind::Block {
        if heap.len(code) <= block::HOME_METHOD {
            return None;
        }
        heap.slot(code, block::HOME_METHOD)
    } else {
        code
    };
    if !home.is_reference() || !heap.format(home).holds_oops() || heap.len(home) <= method::CLASS {
        return None;
    }
    let mut class = heap.slot(home, method::CLASS);
    if !class.is_reference()
        || !heap.format(class).holds_oops()
        || heap.len(class) < class_object::SLOT_COUNT
    {
        return None;
    }
    // A metaclass names no class: its instance side is the class.
    let name = heap.slot(class, class_object::NAME);
    if name.is_null() || name == interp.nil {
        class = heap.slot(class, class_object::THIS_CLASS);
        if !class.is_reference()
            || !heap.format(class).holds_oops()
            || heap.len(class) < class_object::SLOT_COUNT
        {
            return None;
        }
    }
    Some(class)
}

/// A primitive implementation. `Err` is fatal to the process.
pub type PrimFn =
    fn(&mut Interpreter, &mut Heap, &mut Process, &PrimCall) -> Result<PrimResult, VmError>;

/// How a primitive is treated inside a transaction's attempt (ADR-019 H.1–H.2; §16.6, §4.11.5,
/// §28.3, §30, §31). The gate is applied before effect by the attempt's send alone (WS-T1.3): an
/// ordinary send calls the primitive with no transaction test at all (C.1), so ordinary execution
/// pays nothing for the classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TxClass {
    /// Runs inside an attempt, its accesses through the mode (C.1).
    Transactional,
    /// Refused inside an attempt before effect with `TransactionEffectError`, whatever it would
    /// have done (§16.6; §4.11.5's third classification: "including when the operation would
    /// otherwise complete immediately").
    Forbidden,
    /// A structured transaction-compatible operation that M6 provides (§4.11.5's second
    /// classification): refused at stage 5 with a message naming the staging.
    Staged,
    /// Runs and is not rolled back: implementation diagnostics and the test harness, outside the
    /// refinement guarantee (§31).
    Diagnostic,
}

impl TxClass {
    /// Every class.
    pub const ALL: [TxClass; 4] = [
        TxClass::Transactional,
        TxClass::Forbidden,
        TxClass::Staged,
        TxClass::Diagnostic,
    ];

    /// H.2's classification by effect category, before the exceptions its table names: the
    /// categories of reads, managed writes, process state and code the gate sees run
    /// (*pure*, *immutable read*, *managed read/write*, *process state*, *unclassified*), the
    /// categories without a transactional variant are refused (*authority*, *suspension*,
    /// *creation*, *external*, *reflective modification*), and diagnostics run unrolled back.
    pub const fn of(effect: E) -> TxClass {
        match effect {
            E::Pure
            | E::ImmutableRead
            | E::ManagedReadWrite
            | E::ProcessState
            | E::Unclassified => TxClass::Transactional,
            E::Authority
            | E::Suspension
            | E::IndependentCreation
            | E::External
            | E::ReflectiveModification => TxClass::Forbidden,
            E::Diagnostics => TxClass::Diagnostic,
        }
    }

    /// The class's name in `corpus/PRIMITIVES.md` and the diagnostics.
    pub const fn symbol(self) -> &'static str {
        match self {
            TxClass::Transactional => "transactional",
            TxClass::Forbidden => "forbidden",
            TxClass::Staged => "staged",
            TxClass::Diagnostic => "diagnostic",
        }
    }
}

/// How a primitive is treated inside a speculative attempt of restricted Level 0 (ADR-022 C.4,
/// B.2, N.1; §30.1–30.2; slice M8.0 declared it beside [`TxClass`]): the gate of the
/// `Speculative` mode's send (slice WS-L1.1) runs a primitive only through its
/// [`fun_speculative`](PrimitiveEntry::fun_speculative), and only when the row's class is
/// [`L0Class::Admitted`]; ordinary execution, a transaction's attempt and the `Level0`
/// continuation read no class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum L0Class {
    /// May run inside a speculative attempt through its `fun_speculative`: the categories of
    /// pure computation, immutable reads and managed reads and writes (§30.1) — the
    /// storage-free rows as they are, the storage-touching ones through the guarded barrier,
    /// which admits tag-1 objects and the attempt's own allocations alone.
    Admitted,
    /// A guard (B.2): the attempt is dropped before the primitive runs and the continuation
    /// re-executes the send inline at its position (C.7) — every other category, `objectId`
    /// (§2.5: observing an ID reserves it, which an attempt must not), and a row of the three
    /// categories without a `fun_speculative`.
    Guard,
}

impl L0Class {
    /// Every class.
    pub const ALL: [L0Class; 2] = [L0Class::Admitted, L0Class::Guard];

    /// C.4's classification by effect category: [`L0Class::Admitted`] for `Pure`,
    /// `ImmutableRead` and `ManagedReadWrite`, [`L0Class::Guard`] for the eight others.
    pub const fn of(effect: E) -> L0Class {
        match effect {
            E::Pure | E::ImmutableRead | E::ManagedReadWrite => L0Class::Admitted,
            E::ProcessState
            | E::Authority
            | E::Suspension
            | E::IndependentCreation
            | E::External
            | E::ReflectiveModification
            | E::Diagnostics
            | E::Unclassified => L0Class::Guard,
        }
    }

    /// The class of a row of the table (C.4): its category's ([`of`](Self::of)), but
    /// [`L0Class::Guard`] for `objectId` — an explicit deny, not a recategorisation (N.1) — and
    /// for a row without a `fun_speculative`, which is merely never speculated through. Slice
    /// WS-L1.1 gave the column to 70 rows of the kernel table, 73 since slice WS-K76
    /// (`corpus/PRIMITIVES.md` lists them; the module `speculative` says which function each
    /// runs), and to no row of the facilities' or the transactions' tables; TESSERA's slice
    /// tessera-hood-tx-float gave it to two more, `floatIeeeBytes` and `floatFromIeeeBytes`,
    /// slice tessera-hood-sha384 to `sha384Digest`, slice tessera-hood-bytes to
    /// `byteBufferReplaceFrom` and `byteArrayCopyFrom` and slice tessera-hood-trust to
    /// `trustVerify`.
    pub fn of_entry(entry: &PrimitiveEntry) -> L0Class {
        if entry.name == "objectId" || entry.fun_speculative.is_none() {
            L0Class::Guard
        } else if entry.effect == E::Unclassified {
            // Slice WS-L1.1 (departure from C.4's three categories): the rows whose effect is
            // "that of the block" — `blockValue`, `valueWithArguments:`, `perform:` — run the
            // block or the send in the attempt's own mode, under its guards, which B.2 admits
            // ("create blocks whose home is an attempt frame and evaluate them"); such a row is
            // admitted when it declares the column, as no other row of the category does.
            L0Class::Admitted
        } else {
            L0Class::of(entry.effect)
        }
    }

    /// The class's name in `corpus/PRIMITIVES.md` and the diagnostics.
    pub const fn symbol(self) -> &'static str {
        match self {
            L0Class::Admitted => "admitted",
            L0Class::Guard => "guard",
        }
    }
}

/// How a primitive's run stands to the process-local young space (ADR-037 B.2, ADR-030 D.2's
/// registry column `escape`; slice WS-Y1's audit; the administrator's decisions D193, D195): what
/// the build (`--low-latency`) does before the row's function runs and where its allocations may
/// go. **[`Freeze`](Self::Freeze) is the default of every row not audited**
/// ([`PrimitiveEntry::new`]): the domain freezes first and the row's allocations are global while
/// it runs. The audit gives [`Safe`](Self::Safe) or
/// [`EscapeArgs`](Self::EscapeArgs) to a row one by one ([`PrimitiveEntry::escape()`]), each with
/// its reason in `corpus/PRIMITIVES.md` ("The young space's audit"). The class covers the row's own
/// function and the helpers it calls; the interpreter's paths it ends in — a send or a block's
/// activation it pushes, a signal it raises (`raise_fault`, `signal_from_primitive`), a park — are
/// routed with the bytecodes' (ADR-037 C.4, ADR-030 D.2's rows), not by this column. Nothing reads
/// the column but the tests and the table until the build routes allocation by it (slice WS-Y3):
/// ordinary execution pays nothing for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EscapeClass {
    /// Audited: on every path the function stores a reference into a heap slot only through the
    /// store site (D101; ADR-033 B.1: `set_slot`, `set_slot_seqcst`, `compare_exchange_slot`,
    /// whatever accessor reaches them) or as a fresh object's fill; keeps no reference past the
    /// call in Rust memory but its own process's record — an oop kept as an untraced key, an
    /// address in a cache, counts as a kept reference —, and holds one across an allocation
    /// inside the call only in a root a local collection reads (its process, the interpreter's
    /// `scratch`, `pinned` — the facilities' `Pins` —, `exported` or `parked`; ADR-037 D.2 as
    /// amended), since
    /// a local collection may run at that allocation (D.1); hands none to another process or
    /// domain but through the store site or the boundary engine (both of which escape a local
    /// value, ADR-037 C.3, C.4); and re-enters Smalltalk only by frames of its own process. Its
    /// allocations may go local.
    Safe,
    /// Audited: the function hands its receiver's and arguments' closures to another domain or
    /// keeps them in Rust memory past the call, as its purpose (a message into an actor's
    /// mailbox, a value into shared storage), and nothing else of the domain's: they escape
    /// before it runs, and its own allocations are global.
    EscapeArgs,
    /// The domain freezes before the function runs (ADR-037 D.3's whole freeze) **and the row's
    /// allocations are global while it runs** (the prototype's form, ADR-037 K.1): every row the
    /// audit has not reached, and those it found handing more than their arguments over. The
    /// freeze alone would not do: a creation (`childCreate`, `actorSpawn`, `scopeFork`) would
    /// then allocate the handles and `Task` the ledger names (`ChildInit.handle`, `accept_bound`)
    /// into the fresh local chunk the freeze leaves, and the next local collection would recycle
    /// them.
    Freeze,
    /// Audited (slice WS-Y3b; ADR-037 B.2, G's "a new process's roots"): a row that hands other
    /// processes its receiver's and arguments' closures, what it allocates while it runs and —
    /// a creation, a child, an actor or a scope's fork — the creator's dynamic bindings, keys and
    /// values, and nothing else of the domain's: those closures and bindings escape before it
    /// runs, its allocations are global while it runs (the handles, records, templates,
    /// callables, descriptions and storage the ledger, the authority tables and the other
    /// processes name), and what a new process starts with escapes at its spawn. The domain's
    /// other local objects stay local: no freeze.
    Handover,
}

impl EscapeClass {
    /// Every class.
    pub const ALL: [EscapeClass; 4] = [
        EscapeClass::Safe,
        EscapeClass::EscapeArgs,
        EscapeClass::Freeze,
        EscapeClass::Handover,
    ];

    /// The class's name in `corpus/PRIMITIVES.md`.
    pub const fn symbol(self) -> &'static str {
        match self {
            EscapeClass::Safe => "safe",
            EscapeClass::EscapeArgs => "escapeArgs",
            EscapeClass::Freeze => "freeze",
            EscapeClass::Handover => "handover",
        }
    }
}

/// The rows, beside those that create something independent or change code, that a transaction refuses
/// because no rollback could take their effect back (§16.6): [`PrimitiveEntry::outlasts_a_rollback`].
pub const LASTING_EFFECTS: &[&str] = &[
    // The host's: output, files, data, keys and connections.
    "transcriptWrite",
    "transcriptFlush",
    "stdioWriteLine",
    "fileWrite",
    "fileAppend",
    "dataAppend",
    "dataDelete",
    "dataReplace",
    "dataTruncate",
    "trustKeyDestroy",
    "trustKeyGenerate",
    "trustSecretDerive",
    "trustSecretGenerate",
    "netClaim",
    "netClose",
    "netConnect",
    "netConnectBegin",
    "netHandOver",
    "netListen",
    "netRekey",
    "netSecure",
    "netShutdown",
    "netWrite",
    "journalEntry",
    "sourcesRebase",
    "sourcesWritten",
    // Another process's or an actor's.
    "actorClose",
    "cancellationCancel",
    "offerAnswer",
    "offerDecline",
    "taskCancel",
    "taskSetPriority",
    "transferAbandon",
    // The runtime's records of storage.
    "basicResize",
    "regionRegisterDisjointRanges",
    "regionRegisterRange",
    "regionRegisterSubregion",
    "regionUnregister",
    "sharedStorageRegisterDisjointRanges",
    "sharedStorageRegisterRange",
    "sharedStorageUnregister",
];

/// One row of the table.
#[derive(Clone, Copy)]
pub struct PrimitiveEntry {
    /// The symbolic name used in `<primitive: #name>` pragmas.
    pub name: &'static str,
    /// The effect category (§30.1); parenthesised effects of `PRIMITIVES.md` ("that of the
    /// block") are `Unclassified`.
    pub effect: E,
    /// How the primitive is treated inside a transaction's attempt (ADR-019 H.1): its
    /// category's class ([`TxClass::of`]) unless H.2 lists it among the exceptions.
    pub tx: TxClass,
    /// The implementation; inside an attempt, of a primitive with one mode only.
    pub fun: PrimFn,
    /// The implementation inside an attempt of a primitive whose behaviour depends on the access
    /// mode (ADR-019 C.1): the attempt's send calls it instead of [`fun`](Self::fun). `None`
    /// for every row in slice M5.0; the streams fill the rows they make mode-sensitive.
    pub fun_in_attempt: Option<PrimFn>,
    /// The implementation inside a speculative attempt of restricted Level 0 (ADR-022 C.4, the
    /// third column): the `Speculative` mode's send runs a primitive only through it, so a row
    /// without one is a guard there ([`L0Class::of_entry`]). A storage-free row of `Pure` or
    /// `ImmutableRead` declares its `fun` as it; a storage-touching row of the three categories
    /// a mode-generic instantiation whose heap accesses go through the guarded barrier, as
    /// `fun_in_attempt` does for the attempt's mode, or a function of the module `speculative`
    /// that checks its receiver first (slice WS-L1.1, which classified the rows one by one).
    pub fun_speculative: Option<PrimFn>,
    /// Whether the row is implemented: `false` for a placeholder alone
    /// ([`PrimitiveEntry::placeholder`]), whose function [`not_implemented`] always fails into
    /// the method body. A property of the row, never of its function's address (slice WS-K61):
    /// an optimizing linker may give two functions of the same machine code one address —
    /// Microsoft's linker folds identical functions in a release build, so
    /// `transactions::prim_after_commit`, which fails into its body by design, shared
    /// `not_implemented`'s — and Rust promises no distinct addresses for distinct functions.
    /// The field fits the row's padding: the row stays 48 bytes.
    pub implemented: bool,
    /// How the row's run stands to the process-local young space (ADR-037 B.2; slice WS-Y1):
    /// [`EscapeClass::Freeze`] unless the audit gave it another class
    /// ([`escape`](Self::escape())). One byte in the row's padding: the row stays 48 bytes.
    pub escape: EscapeClass,
}

impl PrimitiveEntry {
    /// Whether a transaction refuses the row because its effect could not be undone, so that it belongs
    /// after the transaction. Any other row that a transaction refuses answers something that the
    /// transaction's consistency does not cover — the clock's time, entropy, what a file holds or
    /// another process has reached — or waits for it: that changes nothing, and its answer is often
    /// wanted inside, so it belongs before the transaction as well.
    pub fn outlasts_a_rollback(&self) -> bool {
        match self.effect {
            E::IndependentCreation => true,
            // The compilers and the assembler answer something and bind nothing.
            E::ReflectiveModification => !matches!(
                self.name,
                "compilerEvaluate" | "compilerCompile" | "compiledMethodAssemble"
            ),
            _ => LASTING_EFFECTS.contains(&self.name),
        }
    }

    /// A row classified by its effect category ([`TxClass::of`]), without a second function.
    pub const fn new(name: &'static str, effect: E, fun: PrimFn) -> PrimitiveEntry {
        PrimitiveEntry::classified(name, effect, TxClass::of(effect), fun)
    }

    /// A placeholder row (ADR-021's vocabulary rows, the exception markers): classified by its
    /// effect category, its function [`not_implemented`], and not implemented
    /// ([`implemented`](Self::implemented)) — what [`PrimitiveRegistry::is_implemented`],
    /// [`implemented_count`] and `manytalk inspect` read. A row built with [`new`](Self::new)
    /// is implemented, whatever its function does (slice WS-K61).
    pub const fn placeholder(name: &'static str, effect: E) -> PrimitiveEntry {
        let mut row = PrimitiveEntry::new(name, effect, not_implemented);
        row.implemented = false;
        row
    }

    /// A row of one of H.2's exceptions: `tx` is not its category's class.
    pub const fn classified(
        name: &'static str,
        effect: E,
        tx: TxClass,
        fun: PrimFn,
    ) -> PrimitiveEntry {
        PrimitiveEntry {
            name,
            effect,
            tx,
            fun,
            fun_in_attempt: None,
            fun_speculative: None,
            implemented: true,
            escape: EscapeClass::Freeze,
        }
    }

    /// The same row with `fun` as its function inside an attempt (ADR-019 C.1): a primitive whose
    /// behaviour depends on the access mode, typically the `InAttempt` instantiation of the
    /// function whose `Plain` instantiation is the row's [`fun`](Self::fun).
    pub const fn in_attempt(mut self, fun: PrimFn) -> PrimitiveEntry {
        self.fun_in_attempt = Some(fun);
        self
    }

    /// The same row with `fun` as its function inside a speculative attempt (ADR-022 C.4; the
    /// third column, [`fun_speculative`](Self::fun_speculative)): the row's `fun` for a
    /// storage-free primitive, the `Speculative` instantiation of a mode-generic one otherwise.
    /// Used by no row in slice M8.0.
    pub const fn speculative(mut self, fun: PrimFn) -> PrimitiveEntry {
        self.fun_speculative = Some(fun);
        self
    }

    /// The same row with the young space's class `escape` (ADR-037 B.2; [`EscapeClass`]): the
    /// audit's verdict on a row it read, whose reason `corpus/PRIMITIVES.md` states ("The young
    /// space's audit"). A row without it is [`EscapeClass::Freeze`].
    pub const fn escape(mut self, escape: EscapeClass) -> PrimitiveEntry {
        self.escape = escape;
        self
    }

    /// [`escape`](Self::escape()) with [`EscapeClass::Safe`], the audited rows' usual verdict.
    pub const fn safe(self) -> PrimitiveEntry {
        self.escape(EscapeClass::Safe)
    }
}

const fn entry(name: &'static str, effect: E, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry::new(name, effect, fun)
}

/// A row of one of ADR-019 H.2's exceptions to its category's transaction class.
const fn entry_tx(name: &'static str, effect: E, tx: TxClass, fun: PrimFn) -> PrimitiveEntry {
    PrimitiveEntry::classified(name, effect, tx, fun)
}

/// A primitive this slice does not implement: it always fails into its method body. The function
/// of a placeholder row ([`PrimitiveEntry::placeholder`]), which says that the row is not
/// implemented; nothing compares a row's function with this one (slice WS-K61: the linker may
/// fold it with any function of the same machine code).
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
    entry("semanticEqual", E::Pure, objects::semantic_equal)
        .speculative(objects::semantic_equal)
        .safe(),
    entry("semanticHash", E::Pure, objects::semantic_hash)
        .speculative(objects::semantic_hash)
        .safe(),
    entry("objectClass", E::ImmutableRead, objects::object_class)
        .speculative(objects::object_class)
        .safe(),
    entry(
        "objectIsReadOnly",
        E::ImmutableRead,
        objects::object_is_read_only,
    )
    .speculative(objects::object_is_read_only)
    .safe(),
    entry(
        "performWithArguments",
        E::Unclassified,
        objects::perform_with_arguments,
    )
    .speculative(objects::perform_with_arguments)
    .safe(),
    // Reflective reads see the attempt's view (ADR-019 C.5, C.11).
    entry(
        "instVarAt",
        E::ManagedReadWrite,
        objects::inst_var_at::<Plain>,
    )
    .in_attempt(objects::inst_var_at::<InAttempt>)
    .speculative(objects::inst_var_at::<Speculative>)
    .safe(),
    entry(
        "instVarAtPut",
        E::ManagedReadWrite,
        objects::inst_var_at_put::<Plain>,
    )
    .in_attempt(objects::inst_var_at_put::<InAttempt>)
    .speculative(objects::inst_var_at_put::<Speculative>)
    .safe(),
    entry("basicAt", E::ManagedReadWrite, objects::basic_at::<Plain>)
        .in_attempt(objects::basic_at::<InAttempt>)
        .speculative(objects::basic_at::<Speculative>)
        .safe(),
    entry(
        "basicAtPut",
        E::ManagedReadWrite,
        objects::basic_at_put::<Plain>,
    )
    .in_attempt(objects::basic_at_put::<InAttempt>)
    .speculative(objects::basic_at_put::<Speculative>)
    .safe(),
    // Slice WS-SP1 (D276): `at:` and `at:put:` of the indexed collections, for those two.
    entry(
        "elementAt",
        E::ManagedReadWrite,
        objects::element_at::<Plain>,
    )
    .in_attempt(objects::element_at::<InAttempt>)
    .speculative(objects::element_at::<Speculative>)
    .safe(),
    entry(
        "elementAtPut",
        E::ManagedReadWrite,
        objects::element_at_put::<Plain>,
    )
    .in_attempt(objects::element_at_put::<InAttempt>)
    .speculative(objects::element_at_put::<Speculative>)
    .safe(),
    entry("basicSize", E::ImmutableRead, objects::basic_size)
        .speculative(objects::basic_size)
        .safe(),
    // A structural change that invalidates registrations (ADR-019 H.2, C.2).
    entry_tx(
        "basicResize",
        E::ManagedReadWrite,
        TxClass::Forbidden,
        ownership::basic_resize,
    ),
    entry(
        "shallowCopy",
        E::ManagedReadWrite,
        objects::shallow_copy::<Plain>,
    )
    .safe(),
    entry("basicNew", E::ManagedReadWrite, objects::basic_new::<Plain>)
        .speculative(speculative::basic_new)
        .safe(),
    entry(
        "basicNewSize",
        E::ManagedReadWrite,
        objects::basic_new_size::<Plain>,
    )
    .speculative(speculative::basic_new_size)
    .safe(),
    entry(
        "behaviorSuperclass",
        E::ImmutableRead,
        objects::behavior_superclass,
    )
    .speculative(speculative::behavior_superclass)
    .safe(),
    entry("behaviorName", E::ImmutableRead, objects::behavior_name)
        .speculative(speculative::behavior_name)
        .safe(),
    entry(
        "behaviorInstVarNames",
        E::ImmutableRead,
        objects::behavior_inst_var_names,
    )
    .speculative(speculative::behavior_inst_var_names)
    .safe(),
    // ADR-021 D.1, D.6 (slice WS-E8.4): the instances' shape as the runtime records it, which
    // `code.export` and the file writes of `--sources-dir` render as the header's `#type`.
    entry(
        "behaviorInstanceShape",
        E::ImmutableRead,
        objects::behavior_instance_shape,
    )
    .speculative(speculative::behavior_instance_shape)
    .safe(),
    entry(
        "behaviorSubclasses",
        E::ManagedReadWrite,
        objects::behavior_subclasses,
    )
    .speculative(speculative::behavior_subclasses)
    .safe(),
    entry(
        "behaviorMethodDictionary",
        E::ManagedReadWrite,
        objects::behavior_method_dictionary,
    )
    .safe(),
    entry(
        "behaviorMethodAt",
        E::ManagedReadWrite,
        objects::behavior_method_at,
    )
    .speculative(speculative::behavior_method_at)
    .safe(),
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
    )
    .speculative(speculative::behavior_is_abstract),
    entry(
        "behaviorCategory",
        E::ImmutableRead,
        objects::behavior_category,
    )
    .speculative(speculative::behavior_category)
    .safe(),
    entry(
        "behaviorComment",
        E::ImmutableRead,
        objects::behavior_comment,
    )
    .speculative(speculative::behavior_comment),
    entry(
        "behaviorPackage",
        E::ImmutableRead,
        objects::behavior_package,
    )
    .speculative(speculative::behavior_package)
    .safe(),
    entry(
        "classVariableNames",
        E::ImmutableRead,
        objects::class_variable_names,
    )
    .speculative(speculative::class_variable_names)
    .safe(),
    // ADR-021 F.1, B.4 (slice WS-B6.3): the class side's declarations record read back, the
    // forms the in-image compiler desugars and the browser's header renders.
    entry(
        "classSideDeclarations",
        E::ImmutableRead,
        objects::class_side_declarations,
    )
    .speculative(objects::class_side_declarations)
    .safe(),
    entry(
        "metaclassSoleInstance",
        E::ImmutableRead,
        objects::metaclass_sole_instance,
    )
    .speculative(speculative::metaclass_sole_instance)
    .safe(),
    // ADR-021's reflection row declared by slice M7.0 as an always-failing placeholder: the
    // lazy numeric object ID of §2.1 (D.3; ADR-001's side table), built by WS-A11.1.
    // ADR-021 D.3 (slice WS-A11.1): the lazy ID observed, reserved on first observation (§2.5).
    entry("objectId", E::ImmutableRead, system::object_id),
    // ADR-T01 D.1–D.3 (the decision T10; slice tessera-hood-standin): the
    // stand-in of a remote object, made by its one maker and read by the stand-ins' protocol.
    // No third column: inside a speculative attempt each is a guard (ADR-022 C.4).
    entry("standInNew", E::ManagedReadWrite, remote::stand_in_new).safe(),
    // ADR-T01 B.4: a resident with its OID's identity hash; without a third column, as `standInNew`.
    entry("residentNew", E::ManagedReadWrite, remote::resident_new).safe(),
    entry("standInOid", E::ImmutableRead, remote::stand_in_oid).safe(),
    entry(
        "standInTimeline",
        E::ImmutableRead,
        remote::stand_in_timeline,
    )
    .safe(),
    // Values
    // Inside an attempt only the attempt's own construction storage completes (ADR-019 C.11).
    entry(
        "valueComplete",
        E::ManagedReadWrite,
        objects::value_complete,
    )
    .in_attempt(objects::value_complete_in_attempt)
    .speculative(speculative::value_complete)
    .safe(),
    entry(
        "valueFromFields",
        E::ManagedReadWrite,
        objects::value_from_fields,
    ),
    entry(
        "valueDescriptor",
        E::ImmutableRead,
        objects::value_descriptor,
    )
    .speculative(speculative::value_descriptor)
    .safe(),
    entry(
        "valueIsCompleted",
        E::ImmutableRead,
        objects::value_is_completed,
    )
    .speculative(objects::value_is_completed),
    entry(
        "valueClassDeclare",
        E::ReflectiveModification,
        objects::value_class_declare,
    ),
    // Numbers
    entry("integerArithmetic", E::Pure, numbers::integer_arithmetic)
        .speculative(numbers::integer_arithmetic)
        .safe(),
    entry("integerCompare", E::Pure, numbers::integer_compare)
        .speculative(numbers::integer_compare)
        .safe(),
    entry("integerAsFloat", E::Pure, numbers::integer_as_float)
        .speculative(numbers::integer_as_float)
        .safe(),
    entry(
        "smallIntegerMaxVal",
        E::Pure,
        numbers::small_integer_max_val,
    )
    .speculative(numbers::small_integer_max_val)
    .safe(),
    entry("floatArithmetic", E::Pure, numbers::float_arithmetic)
        .speculative(numbers::float_arithmetic)
        .safe(),
    entry("floatCompare", E::Pure, numbers::float_compare)
        .speculative(numbers::float_compare)
        .safe(),
    entry("numberCompare", E::Pure, numbers::number_compare)
        .speculative(numbers::number_compare)
        .safe(),
    entry("floatFunction", E::Pure, numbers::float_function)
        .speculative(numbers::float_function)
        .safe(),
    entry("floatTruncated", E::Pure, numbers::float_truncated)
        .speculative(numbers::float_truncated)
        .safe(),
    entry("floatPrintString", E::Pure, numbers::float_print_string)
        .speculative(numbers::float_print_string)
        .safe(),
    // ADR-T01 E.2, F row H9 (TESSERA's decision T12; slice tessera-hood-tx-float): a Float's
    // eight IEEE 754 bytes and the Float of eight bytes, pure and storage-free (a completed
    // ByteArray's bytes are immutable), so admitted in a speculative attempt as they are.
    entry("floatIeeeBytes", E::Pure, numbers::float_ieee_bytes)
        .speculative(numbers::float_ieee_bytes)
        .safe(),
    entry(
        "floatFromIeeeBytes",
        E::Pure,
        numbers::float_from_ieee_bytes,
    )
    .speculative(numbers::float_from_ieee_bytes)
    .safe(),
    // Text, symbols, bytes, characters
    entry(
        "characterFromCodePoint",
        E::Pure,
        text::character_from_code_point,
    )
    .speculative(text::character_from_code_point)
    .safe(),
    entry("characterCodePoint", E::Pure, text::character_code_point)
        .speculative(text::character_code_point)
        .safe(),
    entry("characterProperty", E::Pure, text::character_property)
        .speculative(text::character_property)
        .safe(),
    entry("characterCase", E::Pure, text::character_case)
        .speculative(text::character_case)
        .safe(),
    entry("stringCase", E::Pure, text::string_case)
        .speculative(text::string_case)
        .safe(),
    entry("stringAt", E::ImmutableRead, text::string_at)
        .speculative(text::string_at)
        .safe(),
    entry("stringSize", E::ImmutableRead, text::string_size)
        .speculative(text::string_size)
        .safe(),
    entry("stringAsSymbol", E::Pure, text::string_as_symbol)
        .speculative(text::string_as_symbol)
        .safe(),
    entry("symbolAsString", E::Pure, text::symbol_as_string)
        .speculative(text::symbol_as_string)
        .safe(),
    entry("stringEncodeUtf8", E::Pure, text::string_encode_utf8)
        .speculative(text::string_encode_utf8)
        .safe(),
    entry(
        "bytesDecodeUtf8",
        E::ManagedReadWrite,
        text::bytes_decode_utf8,
    )
    .speculative(text::bytes_decode_utf8)
    .safe(),
    entry(
        "byteBufferAsByteArray",
        E::ManagedReadWrite,
        text::byte_buffer_as_byte_array,
    )
    .speculative(text::byte_buffer_as_byte_array)
    .safe(),
    // ADR-T01 F row H6 (slice tessera-hood-sha384): SHA-384 of a completed
    // ByteArray, TESSERA's digest `H`; pure and storage-free (a completed ByteArray's bytes are
    // immutable), so admitted in a speculative attempt as it is.
    entry("sha384Digest", E::Pure, sha384::sha384_digest)
        .speculative(sha384::sha384_digest)
        .safe(),
    // ADR-T01 F row H11 (slice tessera-hood-bytes): the bulk byte copies. The
    // replace stores through the mode as the reflective and builder stores do (ADR-019 C.5):
    // inside an attempt each 64-bit unit older than it is undo-logged once, before the first
    // store; inside a speculative attempt it writes the attempt's own buffers alone, through the
    // guarded barrier. The copy reads a completed ByteArray, so it is admitted as it is.
    entry(
        "byteBufferReplaceFrom",
        E::ManagedReadWrite,
        bytes::byte_buffer_replace_from::<Plain>,
    )
    .in_attempt(bytes::byte_buffer_replace_from::<InAttempt>)
    .speculative(bytes::byte_buffer_replace_from::<Speculative>)
    .safe(),
    entry("byteArrayCopyFrom", E::Pure, bytes::byte_array_copy_from)
        .speculative(bytes::byte_array_copy_from)
        .safe(),
    entry(
        "stringBuilderNextPut",
        E::ManagedReadWrite,
        text::string_builder_next_put::<Plain>,
    )
    .in_attempt(text::string_builder_next_put::<InAttempt>)
    .speculative(text::string_builder_next_put::<Speculative>)
    .safe(),
    entry(
        "stringBuilderNextPutAll",
        E::ManagedReadWrite,
        text::string_builder_next_put_all::<Plain>,
    )
    .in_attempt(text::string_builder_next_put_all::<InAttempt>)
    .speculative(text::string_builder_next_put_all::<Speculative>)
    .safe(),
    // Processes, contexts, dynamic bindings, process-local state
    entry("activeProcess", E::ProcessState, processes::active_process),
    // Preemption and yields are scheduling points an attempt allows (ADR-019 B.8, H.2).
    entry_tx(
        "processYield",
        E::Suspension,
        TxClass::Transactional,
        processes::process_yield,
    )
    .safe(),
    // Another process's name, priority or termination is refused inside an attempt (ADR-019
    // H.1): another execution's state.
    entry("processName", E::ImmutableRead, processes::process_name)
        .in_attempt(processes::process_name_in_attempt),
    entry(
        "processSetName",
        E::ProcessState,
        processes::process_set_name,
    ),
    entry(
        "processPriority",
        E::ProcessState,
        processes::process_priority,
    )
    .in_attempt(processes::process_priority_in_attempt),
    entry(
        "processIsTerminated",
        E::ProcessState,
        processes::process_is_terminated,
    )
    .in_attempt(processes::process_is_terminated_in_attempt),
    entry("contextSender", E::ProcessState, processes::context_sender).safe(),
    entry("contextMethod", E::ProcessState, processes::context_method).safe(),
    entry(
        "contextReceiver",
        E::ProcessState,
        processes::context_receiver,
    )
    .safe(),
    entry("contextPC", E::ProcessState, processes::context_pc),
    entry("contextHome", E::ProcessState, processes::context_home),
    entry(
        "contextTempAt",
        E::ManagedReadWrite,
        processes::context_temp_at,
    ),
    entry("contextIsLive", E::ProcessState, processes::context_is_live),
    entry(
        "dynamicBindingIsBound",
        E::ProcessState,
        processes::dynamic_binding_is_bound,
    )
    .safe(),
    entry(
        "dynamicBindingValue",
        E::ProcessState,
        processes::dynamic_binding_value,
    )
    .safe(),
    entry(
        "dynamicBindingBind",
        E::ProcessState,
        processes::dynamic_binding_bind,
    )
    .safe(),
    entry(
        "dynamicBindingUnbind",
        E::ProcessState,
        processes::dynamic_binding_unbind,
    )
    .safe(),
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
    entry("blockValue", E::Unclassified, blocks::block_value)
        .speculative(blocks::block_value)
        .safe(),
    entry(
        "blockValueWithArguments",
        E::Unclassified,
        blocks::block_value_with_arguments,
    )
    .speculative(blocks::block_value_with_arguments)
    .safe(),
    entry("blockNumArgs", E::ImmutableRead, blocks::block_num_args).safe(),
    entry(
        "blockCompiledBlock",
        E::ImmutableRead,
        blocks::block_compiled_block,
    ),
    entry(
        "compiledBlockNumArgs",
        E::ImmutableRead,
        blocks::compiled_block_num_args,
    )
    .speculative(speculative::compiled_block_num_args),
    entry(
        "compiledBlockMethod",
        E::ImmutableRead,
        blocks::compiled_block_method,
    )
    .speculative(speculative::compiled_block_method)
    .safe(),
    entry(
        "compiledBlockManifest",
        E::ImmutableRead,
        blocks::compiled_block_manifest,
    )
    .speculative(speculative::compiled_block_manifest),
    entry("methodSelector", E::ImmutableRead, blocks::method_selector)
        .speculative(speculative::method_selector)
        .safe(),
    entry("methodClass", E::ImmutableRead, blocks::method_class)
        .speculative(speculative::method_class)
        .safe(),
    entry("methodNumArgs", E::ImmutableRead, blocks::method_num_args)
        .speculative(speculative::method_num_args),
    entry("methodCategory", E::ImmutableRead, blocks::method_category)
        .speculative(speculative::method_category)
        .safe(),
    entry("methodSource", E::ImmutableRead, blocks::method_source)
        .speculative(speculative::method_source)
        .safe(),
    entry(
        "methodPrimitiveName",
        E::ImmutableRead,
        blocks::method_primitive_name,
    )
    .speculative(speculative::method_primitive_name)
    .safe(),
    entry("methodPragmas", E::ManagedReadWrite, blocks::method_pragmas).safe(),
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
    // ADR-T01 F row H10 (TESSERA's decision T18; slice tessera-hood-blocks):
    // a clean block described as its home method, its index and its captured values,
    // and rebuilt from them. No third column: inside a speculative attempt each is a guard
    // (ADR-022 C.4).
    entry(
        "blockCleanRefusal",
        E::ImmutableRead,
        clean_blocks::block_clean_refusal,
    )
    .safe(),
    entry(
        "blockCleanParts",
        E::ImmutableRead,
        clean_blocks::block_clean_parts,
    )
    .safe(),
    entry(
        "methodCleanBlockAtCopying",
        E::ManagedReadWrite,
        clean_blocks::method_clean_block_at_copying,
    )
    .safe(),
    // ADR-021 B.2's compiled-code rows, declared by slice M7.0 as always-failing placeholders and
    // built by slice WS-B6.2 over `mt-boot`'s lowering (`crate::compiled_code`): the assembly of
    // a `MethodModel` into a verified `CompiledMethod` through the host, the immutable reads the
    // fixpoint's comparison needs (B.4), and the registry's effect category of a primitive name,
    // which the in-image compiler records as the Rust compiler does (ADR-006 hook 9).
    entry(
        "compiledMethodAssemble",
        E::ReflectiveModification,
        objects::compiled_method_assemble,
    ),
    entry(
        "methodBytecodes",
        E::ImmutableRead,
        objects::method_bytecodes,
    )
    .speculative(speculative::method_bytecodes)
    .safe(),
    entry("methodLiterals", E::ImmutableRead, objects::method_literals)
        .speculative(speculative::method_literals)
        .safe(),
    entry("methodHeader", E::ImmutableRead, objects::method_header)
        .speculative(speculative::method_header)
        .safe(),
    entry("methodTemps", E::ImmutableRead, objects::method_temps)
        .speculative(speculative::method_temps)
        .safe(),
    entry(
        "methodDisassemble",
        E::ImmutableRead,
        objects::method_disassemble,
    ),
    entry("primitiveEffect", E::Pure, objects::primitive_effect)
        .speculative(speculative::primitive_effect),
    // Exceptions and unwinding
    PrimitiveEntry::placeholder("handlerMarker", E::Pure),
    PrimitiveEntry::placeholder("unwindMarker", E::Pure),
    // The signal context is stored through the mode (ADR-019 C.11): undo-logged inside an
    // attempt for an exception older than it.
    entry(
        "exceptionSignal",
        E::Unclassified,
        exceptions::exception_signal::<Plain>,
    )
    .in_attempt(exceptions::exception_signal::<InAttempt>)
    .safe(),
    entry(
        "exceptionReturn",
        E::ProcessState,
        exceptions::exception_return,
    )
    .safe(),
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
    )
    .safe(),
    entry(
        "exportProjectionFor",
        E::ImmutableRead,
        objects::export_projection_for,
    )
    .safe(),
    // Ownership
    // ADR-037 B.2 (slice WS-Y3b): a handover — the region's records enter the authority tables
    // and the ledger.
    entry("regionCreate", E::Authority, ownership::region_create).escape(EscapeClass::Handover),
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
        "ownedRegionContaining",
        E::ManagedReadWrite,
        ownership::owned_region_containing,
    ),
    entry("regionUnit", E::ManagedReadWrite, ownership::region_unit),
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
        "footprintTarget",
        E::ManagedReadWrite,
        ownership::footprint_target,
    ),
    entry(
        "footprintMembers",
        E::ManagedReadWrite,
        ownership::footprint_members,
    ),
    // A registration record (ADR-019 H.2).
    entry_tx(
        "footprintUnion",
        E::ManagedReadWrite,
        TxClass::Forbidden,
        ownership::footprint_union,
    ),
    entry(
        "allocationDomainCurrent",
        E::ProcessState,
        ownership::allocation_domain_current,
    )
    .safe(),
    // The selection of an existing region, lease or shared region (ADR-019 H.2, C.4, C.6).
    entry_tx(
        "allocationDomainSelect",
        E::Authority,
        TxClass::Transactional,
        ownership::allocation_domain_select,
    ),
    // The waiting-access selection (§4.14.5): execution state of the process (§4.11.5), and a barrier of
    // broader Level 0 as the selection of a region is (ADR-028 I.1).
    entry_tx(
        "sharedRegionAwaitAccess",
        E::Authority,
        TxClass::Transactional,
        ownership::shared_region_await_access,
    ),
    entry(
        "allocationDomainDefaultLease",
        E::ProcessState,
        ownership::allocation_domain_default_lease,
    ),
    // System
    // A `var` binding's `VALUE` is a shared location, read through the mode (ADR-019 C.11).
    entry("globalAt", E::ManagedReadWrite, system::global_at::<Plain>)
        .in_attempt(system::global_at::<InAttempt>)
        .speculative(system::global_at::<Speculative>)
        .safe(),
    entry(
        "globalAtPut",
        E::ReflectiveModification,
        system::global_at_put,
    ),
    entry(
        "globalIncludesKey",
        E::ManagedReadWrite,
        system::global_includes_key,
    )
    .speculative(system::global_includes_key)
    .safe(),
    entry("globalKeys", E::ManagedReadWrite, system::global_keys).speculative(system::global_keys),
    // The tools' walks of the bound classes, and the linked classes by name (slice WS-K76): a
    // binding's `VALUE` read through the mode, as `globalAt` reads it; the classes are code
    // metadata, read with trusted loads as `globalKeys` reads the table.
    entry(
        "globalBoundClasses",
        E::ManagedReadWrite,
        system::global_bound_classes::<Plain>,
    )
    .in_attempt(system::global_bound_classes::<InAttempt>)
    .speculative(system::global_bound_classes::<Speculative>),
    entry(
        "linkedClassesByName",
        E::ManagedReadWrite,
        system::linked_classes_by_name,
    )
    .speculative(system::linked_classes_by_name),
    entry(
        "linkedClassNamed",
        E::ManagedReadWrite,
        system::linked_class_named,
    )
    .speculative(system::linked_class_named),
    entry(
        "bindingsSeal",
        E::ReflectiveModification,
        system::bindings_seal,
    ),
    entry(
        "codeModificationState",
        E::Diagnostics,
        system::code_modification_state,
    )
    .safe(),
    entry("transcriptWrite", E::External, system::transcript_write),
    entry("transcriptFlush", E::External, system::transcript_flush).safe(),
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
    // ADR-021 B.1 (slice M7.0): the method twin of `compilerEvaluate`, built.
    entry(
        "compilerCompile",
        E::ReflectiveModification,
        system::compiler_compile,
    ),
    // ADR-021's system rows, declared by slice M7.0 as always-failing placeholders (the
    // Smalltalk fallback runs) and built by WS-A11.1: class definition at run time and the
    // binding primitives of C.3, the owner diagnostic of D.3, the collection counters of E.1
    // and the tag budget of E.4 (h).
    // ADR-021 C.3, C.8 (slice WS-A11.1): the class-definition primitives, each a reflective
    // modification the effect gate refuses inside a transaction; `globalBinding` an immutable
    // read. The inspectors' and the baseline's diagnostics (D.3, E.1, E.4 h) beside them.
    entry("globalBinding", E::ImmutableRead, system::global_binding).safe(),
    entry(
        "globalRemove",
        E::ReflectiveModification,
        system::global_remove,
    ),
    entry(
        "classDefine",
        E::ReflectiveModification,
        system::class_define,
    ),
    entry("classSeal", E::ReflectiveModification, system::class_seal),
    entry("classBind", E::ReflectiveModification, system::class_bind),
    entry(
        "classUpdate",
        E::ReflectiveModification,
        system::class_update,
    ),
    // §28.3, ADR-021's amendment (slice WS-LY3): a class's layout changed under its instances, and the
    // epoch of the last such change.
    entry(
        "classReshape",
        E::ReflectiveModification,
        layouts::class_reshape,
    ),
    entry("layoutEpoch", E::Diagnostics, layouts::layout_epoch),
    entry("ownerOf", E::Diagnostics, system::owner_of),
    entry("collectionStats", E::Diagnostics, system::collection_stats),
    entry("tagBudget", E::Diagnostics, system::tag_budget),
    // ADR-023 D.5 (slice WS-W2.1): the session's weak-reference counts.
    entry("weakStats", E::Diagnostics, system::weak_stats),
    // ADR-032 D.3 to D.5 (slice WS-R1P.4): the copy threads' count-up, placement and observer.
    entry("copyThreadStats", E::Diagnostics, system::copy_thread_stats),
    // ADR-034 B.4 (slice WS-RC2): the sliding compaction's readings.
    entry("compactionStats", E::Diagnostics, system::compaction_stats),
    // ADR-011's amendment "who else holds an object of a unit": the stops that transfers have taken.
    entry(
        "transferStopStats",
        E::Diagnostics,
        system::transfer_stop_stats,
    ),
    // Slice WS-E10.2 (the System reporter): the heap now and the scheduler's seed, read-only, and
    // the collector's two settings at run time (ADR-032 B, D.4; ADR-034 B.1 as amended).
    entry("heapStats", E::Diagnostics, system::heap_stats),
    entry("schedulerSeed", E::Diagnostics, system::scheduler_seed),
    entry("copyThreadsSet", E::Diagnostics, system::copy_threads_set),
    entry("compactionSet", E::Diagnostics, system::compaction_set),
    // ADR-033 stage C, H.1 (slice WS-FC1): the frozen code region's read-only record.
    entry("frozenCodeStats", E::Diagnostics, system::frozen_code_stats),
    // ADR-032 E.10 (slice WS-K92): the idle trigger's counts, read-only.
    entry(
        "idleTriggerStats",
        E::Diagnostics,
        system::idle_trigger_stats,
    ),
    // ADR-037 (slice WS-Y3; the brief's item 11): the local space's counters, read-only.
    entry("localSpaceStats", E::Diagnostics, system::local_space_stats),
    // ADR-032 E.11.4 part 1 (slice WS-LS1): the low-space levels, read-only.
    entry("lowSpaceStats", E::Diagnostics, system::low_space_stats),
    // Slice WS-E11 (the System view's group D): the session's transaction totals (ADR-019 N as
    // amended) and the JIT's reading (ADR-036 as amended), read-only.
    entry(
        "transactionStats",
        E::Diagnostics,
        system::transaction_stats,
    ),
    entry("jitStats", E::Diagnostics, system::jit_stats),
    entry(
        "methodCacheStats",
        E::Diagnostics,
        system::method_cache_stats,
    ),
    // Web-* host primitives (corpus/Web-Server/PRIMITIVES.md), served by `Host::net_operation`.
    // ADR-T01 F row H13 (slice tessera-hood-clock; T43, T46): microseconds since
    // the machine's boot on a clock that counts through sleep; an external effect, as the
    // monotonic clock's row is.
    entry("clockContinuousMicros", E::External, system::host_operation).safe(),
    entry("clockMonotonicMillis", E::External, system::host_operation).safe(),
    entry("clockSleepMillis", E::Suspension, system::clock_sleep).safe(),
    entry("clockWallMillis", E::External, system::host_operation).safe(),
    // ADR-T01 F row H5 (slice tessera-hood-data): the data directory `manytalk run
    // --data-dir` grants (a scratch one under `manytalk test`), each submitted to the blocking pool
    // as `fileRead` is; external effects, forbidden in a transaction.
    entry("dataAppend", E::External, system::host_service),
    entry("dataDelete", E::External, system::host_service),
    entry("dataList", E::External, system::host_service),
    entry("dataRead", E::External, system::host_service),
    entry("dataReplace", E::External, system::host_service),
    entry("dataSize", E::External, system::host_service),
    entry("dataTruncate", E::External, system::host_service),
    // ADR-T01 F row H8 (slice tessera-hood-trust): TESSERA's trust suite. The nine
    // on a key or a secret by name, each submitted to the blocking pool as `fileRead` is: external
    // effects, forbidden in a transaction; and the check of a signature, pure over completed
    // ByteArrays, admitted in a speculative attempt as it is, as `sha384Digest` is.
    entry("trustKeyDestroy", E::External, system::host_service),
    entry("trustKeyGenerate", E::External, system::host_service),
    entry("trustKeyNames", E::External, system::host_service),
    entry("trustKeyPublic", E::External, system::host_service),
    entry("trustMac", E::External, system::host_service),
    entry("trustMacMatches", E::External, system::host_service),
    entry("trustSecretDerive", E::External, system::host_service),
    entry("trustSecretGenerate", E::External, system::host_service),
    entry("trustSign", E::External, system::host_service),
    entry("trustVerify", E::Pure, trust::trust_verify)
        .speculative(trust::trust_verify)
        .safe(),
    entry("entropyBytes", E::External, system::host_operation).safe(),
    entry("fileRead", E::External, system::host_service),
    // ADR-021 D.6 (slice WS-E8.4): the whole-file write of `manytalk serve --sources-dir`; an
    // external effect, which the effect gate refuses inside a transaction before effect.
    entry("fileWrite", E::External, system::host_service),
    entry("netAccept", E::Suspension, system::host_service),
    entry("netClose", E::External, system::host_operation),
    // ADR-T01 F row H4 (slice tessera-hood-connect): an outgoing connection to a
    // loopback port, submitted as `netAccept` is; an external effect, forbidden in a transaction.
    entry("netConnect", E::External, system::host_service),
    // Its row's amendment (slice tessera-network): the same, begun and answered at once.
    entry("netConnectBegin", E::External, system::host_service),
    entry("netListen", E::External, system::host_operation),
    entry("netLocalPort", E::External, system::host_operation),
    // ADR-T01 F rows H7 and H8 (slice tessera-carrier): a connection's secure
    // carrier, one wait for many connections and listeners, and a listener's pending places; each
    // submitted as `netConnect` is, external effects, forbidden in a transaction.
    entry("netCarrier", E::External, system::host_service),
    entry("netExporter", E::External, system::host_service),
    entry("netOpened", E::External, system::host_service),
    entry("netPending", E::External, system::host_service),
    entry("netReady", E::External, system::host_service),
    entry("netRekey", E::External, system::host_service),
    entry("netSecure", E::External, system::host_service),
    entry("netRead", E::Suspension, system::host_service),
    entry("netShutdown", E::External, system::host_operation),
    entry("netWrite", E::External, system::host_service),
    // ADR-035 C.3 (slice WS-MC1b): the stdio channel of `manytalk mcp`, which the host grants
    // under that command alone — the next line of its input, a line to its output.
    entry("stdioReadLine", E::External, system::host_operation).safe(),
    entry("stdioWriteLine", E::External, system::host_operation).safe(),
    // ADR-035 J.3, J.4, J.7 (slice WS-RJ1): the change journal, which the host grants under
    // `manytalk mcp --project` and `serve --project --mcp` — the confined append, the sources
    // root's snapshot and comparison, the hash of a write, the start's record and an offered entry.
    entry("fileAppend", E::External, system::host_operation).safe(),
    entry("sourcesSnapshot", E::External, system::host_operation),
    entry("sourcesCompare", E::External, system::host_operation).safe(),
    entry("sourcesWritten", E::External, system::host_operation),
    entry("journalRecovery", E::External, system::host_operation),
    entry("journalEntry", E::External, system::host_operation),
    // ADR-035 K.7, K.8 (slice WS-MV5): the poll of the sources root against what the image last
    // read or wrote there, and the image's taking a file in, under every sources root.
    entry("sourcesDiverged", E::External, system::host_operation).safe(),
    entry("sourcesRebase", E::External, system::host_operation),
    // Concurrency and scheduling (ADR-011 A.1, B, C.4, G; M2 slice 1). The harness's checkpoints
    // run inside an attempt and are never rolled back (ADR-019 B.8, H.2).
    entry_tx(
        "checkpointReach",
        E::Suspension,
        TxClass::Diagnostic,
        concurrency::checkpoint_reach,
    )
    .safe(),
    entry_tx(
        "checkpointAwait",
        E::Suspension,
        TxClass::Diagnostic,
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
    )
    .safe(),
    entry(
        "scheduleInstalled",
        E::Diagnostics,
        concurrency::schedule_installed,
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
    )
    .safe(),
    // The scheduler's workers, counts only (ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2).
    entry(
        "workersSnapshot",
        E::Diagnostics,
        concurrency::workers_snapshot,
    ),
    entry("ledgerCounts", E::Diagnostics, concurrency::ledger_counts),
    entry("leasesIssued", E::Diagnostics, ownership::leases_issued),
    entry("unicodeVersion", E::Diagnostics, text::unicode_version),
    entry(
        "collectGarbage",
        E::Diagnostics,
        concurrency::collect_garbage,
    ),
    // ADR-034 B.4 (slice WS-RC2): a requested collection that compacts and gives memory back.
    entry(
        "collectGarbageCompacting",
        E::Diagnostics,
        concurrency::collect_garbage_compacting,
    ),
    // ADR-033 G.7, H.9 (slice WS-FC3): a requested collection that re-forms the frozen region.
    entry(
        "collectCodeGarbage",
        E::Diagnostics,
        concurrency::collect_code_garbage,
    ),
    // ADR-037 E.3, D (the administrator's decision D193 (3); slice WS-Y3): a local collection of
    // the sender's allocation domain; safe (it keeps nothing), so that no freeze comes first.
    entry(
        "collectLocalGarbage",
        E::Diagnostics,
        concurrency::collect_local_garbage,
    )
    .safe(),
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
    entry("valueIsAscii", E::Diagnostics, text::value_is_ascii).safe(),
    entry("faultInject", E::Diagnostics, concurrency::fault_inject),
    entry("faultClear", E::Diagnostics, concurrency::fault_clear),
    // ADR-037 B.2, G (slice WS-Y3b): a handover — its closures and the creator's bindings escape.
    entry(
        "childCreate",
        E::IndependentCreation,
        concurrency::child_create,
    )
    .escape(EscapeClass::Handover),
    entry(
        "taskObservation",
        E::ProcessState,
        concurrency::task_observation,
    )
    .safe(),
    // The cancellation of an external activity (ADR-019 H.2; §16.6).
    entry_tx(
        "taskCancel",
        E::ProcessState,
        TxClass::Forbidden,
        concurrency::task_cancel,
    ),
    // Restricted Level 0 (ADR-022 N.1; slice M8.0), implemented in `crate::level0`: the session's
    // mode and counters, diagnostics (§21.6), built; `level0WithoutDo`, M8.0's placeholder, built
    // with its corpus façade `RuntimeDiagnostics withoutLevelZeroDo:` since slice WS-L1.2.
    entry(
        "level0Mode",
        E::Diagnostics,
        crate::level0::prim_level0_mode,
    )
    .safe(),
    entry(
        "level0Stats",
        E::Diagnostics,
        crate::level0::prim_level0_stats,
    ),
    entry(
        "level0WithoutDo",
        E::Diagnostics,
        crate::level0::prim_level0_without_do,
    ),
    // Broader Level 0 (ADR-028 R.1, J.4 item 3): every worker's predictor records forgotten and
    // the shared table emptied, a diagnostic — registered by slice M9.0 as an always-failing
    // placeholder, built with its corpus façade `RuntimeDiagnostics resetLevelZeroPredictor` by
    // slice WS-L2.3.
    entry(
        "level0ResetPredictor",
        E::Diagnostics,
        crate::level0::prim_level0_reset_predictor,
    ),
    // Slice WS-MV3b (its review's M1): a socket handle passed on as a capability — its holder's
    // key (`netHandOver`) and the claim that makes the presenting process its holder (`netClaim`),
    // which the host checks with every other net primitive (`Host::caller`). Last, so that no
    // other primitive's index moves.
    entry("netHandOver", E::External, system::host_operation),
    entry("netClaim", E::External, system::host_operation),
    // Slice WS-MV3b (its second review): an object's class read without a message to it, so
    // that the change notifier tells a record of its own from one of an evaluation's subclass.
    // Last, as the two above.
    entry("objectClassOf", E::ImmutableRead, objects::object_class_of).safe(),
    // Slice WS-K43 (ADR-021 C.5, C.6): a class's defined name read without a message to it, so
    // that the tools go by the name a class was bound under whatever its class side answers to
    // `name`; and, after its review, its package, category and comment, which the class's files
    // and the kernel's refusals take. Last, as the three above.
    entry(
        "behaviorNameOf",
        E::ImmutableRead,
        objects::behavior_name_of,
    )
    .safe(),
    entry(
        "behaviorPackageOf",
        E::ImmutableRead,
        objects::behavior_package_of,
    )
    .safe(),
    entry(
        "behaviorCategoryOf",
        E::ImmutableRead,
        objects::behavior_category_of,
    )
    .safe(),
    entry(
        "behaviorCommentOf",
        E::ImmutableRead,
        objects::behavior_comment_of,
    )
    .safe(),
    // Slice WS-K43's review: the methods whose frames hold a global binding of a name, found
    // without a copy of every method dictionary and frame (code.references, code.removeClass).
    entry(
        "methodsHoldingBindingsNamed",
        E::ImmutableRead,
        objects::methods_holding_bindings_named,
    ),
    // Slice WS-K44 (ADR-021 C.6; ADR-035's notes of the slice): the rest of a class's state read,
    // and its code changed, without a message to it — two generic rows shared by Behavior's
    // class-side readers and private writers, each running the instance-side row the declaring
    // method's selector names on the class (`objects::READ_OF`, `objects::MODIFY_OF`), so that a
    // class-side override of `superclass`, `methodDictionary`, `addSelector:withMethod:` and kin
    // misleads no tool. Last, as the five above.
    // A managed read, as `behaviorSubclasses`, `behaviorMethodDictionary` and `behaviorMethodAt`,
    // three of its rows, are (the review's n3): the broadest of its rows' categories.
    entry(
        "behaviorReadOf",
        E::ManagedReadWrite,
        objects::behavior_read_of,
    )
    .safe(),
    entry(
        "behaviorModifyOf",
        E::ReflectiveModification,
        objects::behavior_modify_of,
    ),
    // Slice WS-L1a (the library audit's L1a; D174), last so that no row's index moves:
    // `objectIsInRegion`, `deepCopy`'s test of what it copies, an object of a region (slice
    // WS-K75, D180; the row was `objectIsOwned`, the caller's ownership, until then, never
    // released); `exceptionEnclosingSelectors`, the selectors of the enclosing handler frames, for the
    // `isNested` of an image that 0.11 built; `exceptionResumeEvaluating`, the resumption that evaluates
    // a block in the handler's place, ANSI's `resignalAs:`.
    entry(
        "objectIsInRegion",
        E::ImmutableRead,
        objects::object_is_in_region,
    )
    .safe(),
    entry(
        "exceptionEnclosingSelectors",
        E::ProcessState,
        exceptions::exception_enclosing_selectors,
    ),
    entry(
        "exceptionResumeEvaluating",
        E::ProcessState,
        exceptions::exception_resume_evaluating,
    ),
    // Slice WS-K72 (D178), last so that no row's index moves: `objectIsShared`, the test of
    // `copy` and `deepCopy` for a receiver another execution may write (region 0, a shared
    // region), whose copy they make inside `Transaction atomic:`.
    entry(
        "objectIsShared",
        E::ImmutableRead,
        objects::object_is_shared,
    )
    .safe(),
    // Slice WS-RG, last so that no row's index moves: whether the selected domain admits an
    // allocation now, `AllocationDomain reporting:`'s question.
    entry(
        "allocationDomainAdmits",
        E::ProcessState,
        ownership::allocation_domain_admits,
    )
    .safe(),
    // The rule of a write-once binding (§4.9.4, §4.9.5; ADR-021 F.1's amendment). Last, so that no
    // other primitive's index moves.
    entry(
        "writeOnceRuleValue",
        E::ProcessState,
        crate::rules::prim_write_once_rule_value,
    ),
    entry(
        "effectsRestricted",
        E::ProcessState,
        crate::rules::prim_effects_restricted,
    ),
    // The rule of a process-local binding (§6.4), after the last row for the same reason.
    entry(
        "processLocalRuleValue",
        E::ProcessState,
        crate::rules::prim_process_local_rule_value,
    ),
    // Restarts (§5.5; ADR-040 G), last so that no other primitive's index moves. The marker is the
    // interpreter's, as the other two.
    PrimitiveEntry::placeholder("restartMarker", E::Pure),
    entry(
        "exceptionRestarts",
        E::ProcessState,
        exceptions::exception_restarts,
    ),
    entry("restartInvoke", E::ProcessState, exceptions::restart_invoke),
    entry("exceptionPass", E::ProcessState, exceptions::exception_pass),
    entry(
        "exceptionAnswer",
        E::ProcessState,
        exceptions::exception_answer,
    ),
    // The declaration of a restart that may be offered (§19.12.2; ADR-041 D).
    entry(
        "restartDeclaration",
        E::ManagedReadWrite,
        exceptions::restart_declaration,
    ),
    // Answer plans (§19.12.6; ADR-041 M). The marker is the interpreter's, as the others.
    PrimitiveEntry::placeholder("planMarker", E::Pure),
    entry(
        "answerPlanMake",
        E::ManagedReadWrite,
        crate::answer_plans::answer_plan_make,
    ),
    // Whether an exception is a reconstruction (§18.3, §5.5.5; ADR-040 G).
    entry(
        "exceptionIsResumable",
        E::ImmutableRead,
        exceptions::exception_is_resumable,
    )
    .safe(),
    // The handling of an offer (§19.12.9; ADR-041 J.2). The marker is the interpreter's.
    PrimitiveEntry::placeholder("deliveryMarker", E::Pure),
    // The nearest Float of a Fraction or a ScaledDecimal, appended so that no row's index moves.
    entry("numberAsFloat", E::Pure, numbers::number_as_float)
        .speculative(numbers::number_as_float)
        .safe(),
    // The constraints of a value class's fields, an abstract one's too (§1.9.2; ADR-004), read
    // without a message to it.
    entry(
        "behaviorFieldConstraintsOf",
        E::ImmutableRead,
        objects::behavior_field_constraints_of,
    ),
    // `isNested` (§5.5.4), a search that asks the enclosing handlers and runs none (ADR-040 C). Last, so
    // that no row's index moves.
    entry(
        "exceptionIsNested",
        E::ProcessState,
        exceptions::exception_is_nested,
    ),
    // What a change of a class's variables has to bring anew (§28.3).
    entry(
        "methodsUsingInstanceVariables",
        E::ImmutableRead,
        layouts::methods_using_variables,
    ),
    // §28.1, §28.3 (slice WS-LY5): a variable found by its name and read or written in one step.
    entry(
        "instVarNamed",
        E::ManagedReadWrite,
        objects::inst_var_named::<Plain>,
    )
    .in_attempt(objects::inst_var_named::<InAttempt>)
    .speculative(objects::inst_var_named::<Speculative>)
    .safe(),
    entry(
        "instVarNamedPut",
        E::ManagedReadWrite,
        objects::inst_var_named_put::<Plain>,
    )
    .in_attempt(objects::inst_var_named_put::<InAttempt>)
    .speculative(objects::inst_var_named_put::<Speculative>)
    .safe(),
    // All of them in one step, for what goes over an object's variables with sends in between.
    entry(
        "namedSlots",
        E::ManagedReadWrite,
        objects::named_slots::<Plain>,
    )
    .in_attempt(objects::named_slots::<InAttempt>)
    .safe(),
    entry(
        "namedSlotsReplace",
        E::ManagedReadWrite,
        objects::replace_named_slots::<Plain>,
    )
    .in_attempt(objects::replace_named_slots::<InAttempt>)
    .safe(),
    // Whether the receiver is a protected runtime object (§28.2): `copy` and `deepCopy` ask.
    entry(
        "objectIsProtected",
        E::ImmutableRead,
        objects::object_is_protected,
    )
    .safe(),
    // Whose activation a context is, and the home of a block (§28.1, §6.8.11).
    entry(
        "contextProcess",
        E::ProcessState,
        processes::context_process,
    ),
    entry("blockHome", E::ProcessState, processes::block_home),
    // What a variable holds that a block takes along (§28.1, §6.8.11).
    entry(
        "blockVariableAt",
        E::ProcessState,
        processes::block_variable_at,
    ),
    // ADR-T01 F row H18: the process's limit on open descriptors, for how many callers a TESSERA
    // node takes; an external effect, as a clock's reading is. Last, so that no index moves.
    entry("netDescriptorLimit", E::External, system::host_operation).safe(),
];

/// The primitive registry of one interpreter (ADR-011 C.4): the tables in order, every name
/// resolving to the first table that defines it (a later table may not redefine a kernel
/// primitive; debug builds assert it).
///
/// Since slice WS-Y2 (ADR-037 F.3; ADR-030 J.4 (a)) `entries` holds two tables of one length:
/// the rows the tables gave, which every mode but `Plain`'s on twin reads ([`entry`](Self::entry)),
/// then the on twin's table ([`entry_low_latency`](Self::entry_low_latency)), each row the
/// first table's but where [`LOW_LATENCY_FUNS`] gives the row's function in the on twin's form.
/// `send_at::<M>` picks the table with `Mode::LOW_LATENCY`, a constant, so that neither twin
/// tests the switch at a call and the off twin's code is what it was; the registry's size, a
/// field of every interpreter, stays what it was.
#[derive(Clone)]
pub struct PrimitiveRegistry {
    entries: Vec<&'static PrimitiveEntry>,
    index: HashMap<&'static [u8], (u16, u8)>,
}

/// `Plain`'s on twin's functions of the rows whose stores take their mode's form (ADR-037 F.3;
/// ADR-030 J.4 (a); the administrator's decision D195 (3), main's ruling on the review RV-Y2's
/// finding 1; slice WS-Y2): the primitives that store references on hot loops —
/// `basicAt:put:` and the collections' `at:put:`, `instVarAt:put:`, the string builder's `nextPut:` and
/// `nextPutAll:` — and the mode-generic ones beside them (`signal`'s
/// `signalContext`). Their `fun` (`::<Plain>`) stores in the off form, `mt_heap::Unengaged`,
/// testing nothing; the on twin calls the function here (`::<PlainLowLatency>`), whose stores
/// test C.3's predicate with no test of the switch. **A row whose function stores in its mode's
/// form must be listed here**, or the on twin would run its off form: the test
/// `the_on_twins_table_differs_from_the_rows_at_the_listed_rows_alone` holds the table to the
/// list, and `tests/low_latency.rs` runs the stores. Every other row stores in
/// `mt_heap::ByFlag`'s form.
pub static LOW_LATENCY_FUNS: &[(&str, PrimFn)] = &[
    // Slice WS-Y4 (the reviews RV-Y3's F7, RV-Y4's N3): the hot allocating rows, in their
    // mode's allocation form — `::<Plain>` the global path with no test of the switch, this the
    // local route —, `shallowCopy`'s fill in its mode's store form too.
    ("basicNew", objects::basic_new::<PlainLowLatency>),
    ("basicNewSize", objects::basic_new_size::<PlainLowLatency>),
    ("shallowCopy", objects::shallow_copy::<PlainLowLatency>),
    ("instVarAtPut", objects::inst_var_at_put::<PlainLowLatency>),
    (
        "instVarNamedPut",
        objects::inst_var_named_put::<PlainLowLatency>,
    ),
    (
        "namedSlotsReplace",
        objects::replace_named_slots::<PlainLowLatency>,
    ),
    ("basicAtPut", objects::basic_at_put::<PlainLowLatency>),
    ("elementAtPut", objects::element_at_put::<PlainLowLatency>),
    (
        "stringBuilderNextPut",
        text::string_builder_next_put::<PlainLowLatency>,
    ),
    (
        "stringBuilderNextPutAll",
        text::string_builder_next_put_all::<PlainLowLatency>,
    ),
    (
        "exceptionSignal",
        exceptions::exception_signal::<PlainLowLatency>,
    ),
];

/// The rows of [`LOW_LATENCY_FUNS`] listed for their allocations (slice WS-Y4, the reviews
/// RV-Y3's F7 and RV-Y4's N3): no `InAttempt` form, their `::<Plain>` serving every mode but the
/// on twin — an attempt allocates global and its domain froze at its entry, so `shallowCopy`'s
/// fill stores no plain local object there; Level 0 is refused with the switch.
#[cfg(test)]
const ALLOCATING_ROWS: [&str; 3] = ["basicNew", "basicNewSize", "shallowCopy"];

/// The on twin's rows of [`LOW_LATENCY_FUNS`] by the address of the row of [`PRIMITIVES`] they
/// stand for: that row with its function in the on twin's form, made once and kept.
fn low_latency_rows() -> &'static HashMap<usize, &'static PrimitiveEntry> {
    static ROWS: OnceLock<HashMap<usize, &'static PrimitiveEntry>> = OnceLock::new();
    ROWS.get_or_init(|| {
        LOW_LATENCY_FUNS
            .iter()
            .map(|&(name, fun)| {
                let row = PRIMITIVES
                    .iter()
                    .find(|row| row.name == name)
                    .unwrap_or_else(|| panic!("{name}: no row of the kernel's table"));
                let on: &'static PrimitiveEntry =
                    Box::leak(Box::new(PrimitiveEntry { fun, ..*row }));
                (std::ptr::from_ref(row) as usize, on)
            })
            .collect()
    })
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
            .field("entries", &self.len())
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
                let arguments = arguments::arguments_of(entry.name);
                let previous = index.insert(entry.name.as_bytes(), (id, arguments));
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
        // ADR-037 F.3 (slice WS-Y2): the on twin's table after the rows, one row an id.
        let on = low_latency_rows();
        let twin: Vec<&'static PrimitiveEntry> = entries
            .iter()
            .map(|&row| {
                on.get(&(std::ptr::from_ref(row) as usize))
                    .copied()
                    .unwrap_or(row)
            })
            .collect();
        entries.extend(twin);
        PrimitiveRegistry { entries, index }
    }

    /// The registry index of the primitive named `name`.
    pub fn lookup(&self, name: &[u8]) -> Option<u16> {
        self.index.get(name).map(|&(id, _)| id)
    }

    /// The least number of arguments that the primitive named `name` takes ([`ARGUMENTS`]).
    pub fn arguments(&self, name: &[u8]) -> u8 {
        self.index.get(name).map_or(0, |&(_, arguments)| arguments)
    }

    /// The entry at `id` (an index [`lookup`](Self::lookup) answered).
    pub fn entry(&self, id: u16) -> &'static PrimitiveEntry {
        self.entries[usize::from(id)]
    }

    /// The entry at `id` for `Plain`'s on twin (ADR-037 F.3; slice WS-Y2): [`entry`](Self::entry)'s
    /// row, its function in the on twin's form where [`LOW_LATENCY_FUNS`] gives one.
    pub fn entry_low_latency(&self, id: u16) -> &'static PrimitiveEntry {
        self.entries[self.len() + usize::from(id)]
    }

    /// Number of primitives.
    pub fn len(&self) -> usize {
        self.entries.len() / 2
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The rows the tables gave, in registry order (the first of `entries`' two tables).
    fn rows(&self) -> &[&'static PrimitiveEntry] {
        &self.entries[..self.len()]
    }

    /// `name → effect` for every entry (`mt_boot::BootOptions::primitive_effects`).
    pub fn table(&self) -> Vec<(&'static str, E)> {
        self.rows().iter().map(|e| (e.name, e.effect)).collect()
    }

    /// Whether `name` is in the registry and implemented: its row is no placeholder
    /// ([`PrimitiveEntry::implemented`]; slice WS-K61 — read from the row, never from its
    /// function's address).
    pub fn is_implemented(&self, name: &str) -> bool {
        self.lookup(name.as_bytes())
            .is_some_and(|id| self.entry(id).implemented)
    }

    /// Every primitive name, in registry order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.rows().iter().map(|e| e.name)
    }
}

/// Number of entries of this crate's table that are implemented: no placeholder
/// ([`PrimitiveEntry::implemented`]; slice WS-K61).
pub fn implemented_count() -> usize {
    implemented_in(PRIMITIVES)
}

/// Number of the rows of `table` that are implemented.
fn implemented_in(table: &[PrimitiveEntry]) -> usize {
    table.iter().filter(|e| e.implemented).count()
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
///
/// `AccessFault::Coordinate` is no fault (ADR-019 F.3, A.5; §4.16.6; slice WS-A9.3): only another
/// attempt's transaction-local grant excludes the access, so the primitive parks — receiver and
/// arguments in place under the send's `Resend` frame — until the grant returns and the send is
/// re-issued from its start (`Interpreter::park_on_local_grant`; inside an attempt, the attempt
/// retries). Every primitive that reports its barrier faults here therefore waits transparently.
///
/// Inside a waiting-access selection an ordinary grant over an object of a shared region is waited for in
/// the same way (§4.14.5; `Interpreter::park_access`).
///
/// `AccessFault::Turn` is no fault either (ADR-020 J.3; slice WS-F4.2): a candidate's access met
/// a grant of a position preceding it, so the primitive parks for the candidate's turn, its
/// receiver and arguments in place, and is issued again after its promotion
/// (`Interpreter::park_for_turn`).
///
/// Nor is `AccessFault::HeldBack` (§16.8.2; [`crate::progress`]): a transaction that conflicts keep
/// discarding holds the write back, so the primitive parks for the end of its pause and is issued
/// again (`Interpreter::park_held_back`).
pub(crate) fn fault(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    fault: AccessFault,
) -> PrimResult {
    if let AccessFault::Coordinate(lease) = fault {
        if let Some(parked) = interp.park_access(heap, process, lease) {
            return parked;
        }
        process.stack.truncate(call.base - 1);
        let step = interp.no_room_to_wait(heap, process, FaultCompletion::PushValue);
        return PrimResult::Control(step);
    }
    if fault == AccessFault::Turn {
        return interp.park_for_turn(process);
    }
    if let AccessFault::HeldBack(mark) = fault {
        return interp.park_held_back(process, mark);
    }
    // ADR-028 B.5 (slice WS-L2.1): inside broader Level 0's chain a refusal meant for a
    // transaction and a read that could not be made consistent are barriers, never signalled: the
    // receiver and arguments stay in place, and the chain mode's send resolves the chain and
    // issues the send again in the `Level0` mode.
    if matches!(
        fault,
        AccessFault::TransactionEffect(_) | AccessFault::Conflict(_)
    ) && process.txn.is_none()
        && process.level0_chain_open()
    {
        return PrimResult::Control(interp.level0_chain_barrier_in_primitive(heap, process));
    }
    process.stack.truncate(call.base - 1);
    PrimResult::Control(interp.raise_fault(heap, process, fault, FaultCompletion::PushValue))
}

/// The most slots that [`authorize_graph_read`] visits before it refuses a graph: whoever reads a graph or
/// a list for the host does it without a safepoint, so every other worker that needs a stop waits.
pub(crate) const GRAPH_READ_NODES: usize = 1 << 16;

/// Authorizes a Read of every heap object reachable from `roots` within `depth` pointer steps
/// (the roots are at step 0) under the process's authority. A primitive calls it before it
/// hands an argument graph to code that reads the graph without the barrier, such as the host
/// (§4.1: unauthorized reads are rejected before contents are touched; ADR-002). Completed
/// values pass without a check but are still walked, because their fields may embed identity
/// references (§1.4, §1.6). A runtime-protected object, or one another principal owns, answers
/// its fault (`OwnershipError`). The walk is breadth-first, visits each object once at its
/// shallowest step, allocates nothing on the heap, and stops at [`GRAPH_READ_NODES`] slots, those that
/// hold no object among them, before it visits the first of an object that goes beyond:
/// a larger graph answers [`AccessFault::NoSuchSlot`], and the primitive then fails. So does a
/// graph that reaches an object of a shared region of ordinary objects (ADR-019 J.3: its slots
/// are read only through an access mode, which the code reading the graph has none of); region
/// 0's objects, which the boot process left, pass as before.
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
        match crate::local_grants::resolve_object_of(
            interp,
            heap,
            process,
            oop,
            mt_authority::Access::Read,
        )? {
            // A shared region's object (ADR-019 J.3): its slots are shared locations, read only
            // through an access mode, which the host has none of — the graph is refused like one
            // beyond the bound, before the host reads anything.
            mt_authority::Resolution::Shared => Err(AccessFault::NoSuchSlot),
            _ => Ok(()),
        }
    };
    if depth == 0 {
        return roots
            .iter()
            .filter(|oop| oop.is_reference())
            .try_for_each(|&oop| readable(oop));
    }
    let mut seen = std::collections::HashSet::new();
    let mut slots = 0;
    let mut queue: std::collections::VecDeque<(Oop, usize)> =
        roots.iter().map(|&root| (root, 0)).collect();
    while let Some((oop, step)) = queue.pop_front() {
        if !oop.is_reference() || !seen.insert(oop) {
            continue;
        }
        readable(oop)?;
        if step < depth && heap.format(oop).holds_oops() {
            slots += heap.len(oop);
            if slots > GRAPH_READ_NODES {
                return Err(AccessFault::NoSuchSlot);
            }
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
/// retained alias into a unit that a message moved into an actor — faults with `OwnershipError`
/// before the primitive has any effect, where a trusted read would have copied the foreign
/// contents (the A4.7 review). Allocates nothing.
///
/// In the process's own mode (ADR-019 C.11): the attempt's when the process runs in one — a
/// region-0 Array's elements are shared locations, read in the attempt's view, its own redo
/// first —, `Plain`'s otherwise; the callers do not know their mode statically, and the
/// dynamic access costs one load of `Process.attempt` beside an owned read's plain load. A
/// conflict answers `AccessFault::Conflict`, which the caller's `fault` turns into the retry.
pub(crate) fn read_arguments(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    array: Oop,
    n: usize,
) -> Result<Vec<Oop>, AccessFault> {
    read_elements(interp, heap, process, array, 0..n)
}

/// As [`read_arguments`], the elements `range` alone.
pub(crate) fn read_elements(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    array: Oop,
    range: std::ops::Range<usize>,
) -> Result<Vec<Oop>, AccessFault> {
    // ADR-022 C.4 (slice WS-L1.1): a speculative attempt's shell reads through the guarded
    // barrier — tag 1 and its own chunks —, never the attempt's TL2 view.
    let shell = process.kind.is_shell();
    let Process {
        attempt, authority, ..
    } = process;
    range
        .map(|i| {
            if shell {
                return mt_authority::read_slot_resolving(
                    &mut <crate::transactions::Speculative as crate::transactions::Mode>::access(
                        attempt,
                    ),
                    &interp.authority,
                    authority,
                    heap,
                    array,
                    i,
                );
            }
            mt_authority::read_slot_resolving(
                &mut <InAttempt as crate::transactions::Mode>::access(attempt),
                &interp.authority,
                authority,
                heap,
                array,
                i,
            )
        })
        .collect()
}

/// Argument `i`, a completed Symbol, as the interned one, or `None`: for a name that is kept beyond the
/// call, where a later write or the end of an attempt must not reach it
/// ([`Interpreter::interned_symbol`], a GC point). It takes the argument's place on the stack too, so
/// that whoever reads the argument again has it.
pub(crate) fn symbol_arg(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    i: usize,
) -> Result<Option<Oop>, VmError> {
    let symbol = interp.interned_symbol(heap, process, call.arg(process, i))?;
    if let Some(symbol) = symbol {
        process.stack[call.base + i] = symbol;
    }
    Ok(symbol)
}

/// A SmallInteger argument, or `None` (the primitive fails).
pub(crate) fn int_arg(call: &PrimCall, process: &Process, i: usize) -> Option<i64> {
    call.arg(process, i).small_integer_value()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-037 F.3 (slice WS-Y2): the on twin's table is the rows' but at the rows of
    /// [`LOW_LATENCY_FUNS`], each of the kernel's table, its function another (its stores test
    /// the predicate) and every other column the row's; the registry's length, lookup, names and
    /// effects are the rows'.
    #[test]
    fn the_on_twins_table_differs_from_the_rows_at_the_listed_rows_alone() {
        let registry = PrimitiveRegistry::default();
        assert_eq!(registry.len(), PRIMITIVES.len());
        assert_eq!(registry.names().count(), PRIMITIVES.len());
        let mut differ = 0;
        for id in 0..registry.len() as u16 {
            let (row, on) = (registry.entry(id), registry.entry_low_latency(id));
            let listed = LOW_LATENCY_FUNS.iter().find(|(name, _)| *name == row.name);
            assert_eq!(on.name, row.name);
            assert_eq!(on.effect, row.effect);
            assert_eq!(on.tx, row.tx);
            assert_eq!(on.implemented, row.implemented);
            assert_eq!(on.escape, row.escape, "{}: WS-Y1's column", row.name);
            assert!(
                on.fun_in_attempt.map(|f| f as usize) == row.fun_in_attempt.map(|f| f as usize)
                    && on.fun_speculative.map(|f| f as usize)
                        == row.fun_speculative.map(|f| f as usize),
                "{}",
                row.name
            );
            match listed {
                Some((_, fun)) => {
                    assert!(std::ptr::fn_addr_eq(on.fun, *fun), "{}", row.name);
                    assert!(!std::ptr::fn_addr_eq(on.fun, row.fun), "{}", row.name);
                    // A store row is mode-generic (its `InAttempt` form its own); since slice
                    // WS-Y4 an allocating row (`basicNew`, `basicNew:`) is listed too, whose
                    // `::<Plain>` serves every other mode: it stores nothing, and an attempt
                    // allocates global (B.1, the review RV-Y2's (b)), which its off form does.
                    assert!(
                        row.fun_in_attempt.is_some() || ALLOCATING_ROWS.contains(&row.name),
                        "{}: a mode-generic row",
                        row.name
                    );
                    differ += 1;
                }
                None => assert!(std::ptr::eq(on, row), "{}", row.name),
            }
        }
        assert_eq!(differ, LOW_LATENCY_FUNS.len());
    }

    /// The sources of the crate the store forms are read in (the lint below).
    const SOURCES: &[(&str, &str)] = &[
        ("exec.rs", include_str!("../exec.rs")),
        ("send.rs", include_str!("../send.rs")),
        ("unwind.rs", include_str!("../unwind.rs")),
        ("runtime.rs", include_str!("../runtime.rs")),
        ("blocks.rs", include_str!("../blocks.rs")),
        ("lib.rs", include_str!("../lib.rs")),
        ("transactions.rs", include_str!("../transactions.rs")),
        ("primitives/mod.rs", include_str!("mod.rs")),
        ("primitives/blocks.rs", include_str!("blocks.rs")),
        ("primitives/concurrency.rs", include_str!("concurrency.rs")),
        ("primitives/exceptions.rs", include_str!("exceptions.rs")),
        ("primitives/numbers.rs", include_str!("numbers.rs")),
        ("primitives/objects.rs", include_str!("objects.rs")),
        ("primitives/ownership.rs", include_str!("ownership.rs")),
        ("primitives/processes.rs", include_str!("processes.rs")),
        ("primitives/speculative.rs", include_str!("speculative.rs")),
        ("primitives/system.rs", include_str!("system.rs")),
        ("primitives/text.rs", include_str!("text.rs")),
    ];

    /// The functions generic over the mode (`fn name<M`), each with its body's text: from its
    /// `fn` to the next item at its own indentation or less (a lint's reading, not a parser's).
    fn generic_functions() -> Vec<(String, String)> {
        let mut functions = Vec::new();
        for (_, text) in SOURCES {
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let trimmed = line.trim_start();
                let indent = line.len() - trimmed.len();
                let Some(rest) = ["pub fn ", "pub(crate) fn ", "fn "]
                    .iter()
                    .find_map(|p| trimmed.strip_prefix(p))
                else {
                    continue;
                };
                let Some(name_end) = rest.find(['<', '(']) else {
                    continue;
                };
                if !rest[name_end..].starts_with("<M") {
                    continue;
                }
                let mut body = String::new();
                for next in &lines[i + 1..] {
                    let t = next.trim_start();
                    let at = next.len() - t.len();
                    if !t.is_empty() && at <= indent && !t.starts_with('}') && !t.starts_with(')') {
                        break;
                    }
                    body.push_str(next);
                    body.push('\n');
                }
                functions.push((rest[..name_end].to_string(), body));
            }
        }
        functions
    }

    /// ADR-037 F.3 (WS-Y2's review, carried by slice WS-Y3): **every row whose function stores in
    /// its mode's form is listed in [`LOW_LATENCY_FUNS`]**, and every listed row's does — a row
    /// left off would run its off form, `Unengaged`, under the on twin: a store with the switch
    /// on that tests nothing. A lint over the crate's sources: a function generic over the mode
    /// stores in its form when its body names `M::Store` or calls such a function with `::<M>`,
    /// read to a fixpoint; each row of the kernel's table whose `fun` is a generic function's
    /// `::<Plain>` is held to the list by that reading.
    #[test]
    fn every_row_storing_in_its_modes_form_is_on_the_on_twins_list() {
        let functions = generic_functions();
        let mut stores: std::collections::HashSet<String> = functions
            .iter()
            .filter(|(_, body)| body.contains("M::Store"))
            .map(|(name, _)| name.clone())
            .collect();
        loop {
            let before = stores.len();
            for (name, body) in &functions {
                if stores.contains(name) {
                    continue;
                }
                let calls = stores.iter().any(|callee| {
                    [format!("{callee}::<M>"), format!("{callee}::<M,")]
                        .iter()
                        .any(|form| body.contains(form.as_str()))
                });
                if calls {
                    stores.insert(name.clone());
                }
            }
            if stores.len() == before {
                break;
            }
        }
        assert!(stores.contains("basic_at_put") && stores.contains("begin_signal"));
        // The kernel's table: each `module::function::<Plain>` with the row's name, the string
        // literal before it.
        let table = include_str!("mod.rs");
        let table = &table[..table.find("pub static LOW_LATENCY_FUNS").expect("the list")];
        let mut rows = Vec::new();
        for (at, _) in table.match_indices("::<Plain>") {
            let head = &table[..at];
            let line = &head[head.rfind('\n').map_or(0, |n| n + 1)..];
            if line.trim_start().starts_with("//") {
                continue;
            }
            let function = head
                .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .expect("a function's name");
            let name_end = head.rfind('"').expect("the row's name");
            let name_start = head[..name_end].rfind('"').expect("the row's name") + 1;
            rows.push((head[name_start..name_end].to_string(), function.to_string()));
        }
        assert!(rows.len() >= 10, "the generic rows: {rows:?}");
        let listed: Vec<&str> = LOW_LATENCY_FUNS.iter().map(|(name, _)| *name).collect();
        for (row, function) in &rows {
            assert_eq!(
                stores.contains(function),
                listed.contains(&row.as_str()),
                "{row} ({function}): a row whose function stores in its mode's form is listed in \
                 LOW_LATENCY_FUNS, and only such a row"
            );
        }
        for name in &listed {
            assert!(
                rows.iter().any(|(row, _)| row == name),
                "{name}: listed, but no generic row"
            );
        }
    }

    #[test]
    fn a_row_is_admitted_inside_a_speculative_attempt_exactly_when_it_has_the_third_column() {
        // ADR-022 C.4, N.1 (slices M8.0, WS-L1.1): `L0Class::of_entry` admits a row with a
        // `fun_speculative` and makes every other row a guard; only rows of the three categories
        // of §30.1 and the block rows of `Unclassified` (blocks run in the attempt's own mode,
        // B.2) have the column — 79 of the table, as `corpus/PRIMITIVES.md` lists them,
        // TESSERA's `floatIeeeBytes` and `floatFromIeeeBytes` (slice tessera-hood-tx-float),
        // `sha384Digest` (slice tessera-hood-sha384), `byteBufferReplaceFrom` and
        // `byteArrayCopyFrom` (slice tessera-hood-bytes) and `trustVerify` (slice
        // tessera-hood-trust) among them —; by category the three are
        // admitted and the eight others are guards, and `objectId` is denied whatever its column
        // (§2.5).
        let blocks = [
            "blockValue",
            "blockValueWithArguments",
            "performWithArguments",
        ];
        let mut with_column = 0;
        for entry in PRIMITIVES {
            let expected = if entry.fun_speculative.is_some() {
                with_column += 1;
                assert!(
                    matches!(
                        entry.effect,
                        E::Pure | E::ImmutableRead | E::ManagedReadWrite
                    ) || blocks.contains(&entry.name),
                    "{}: {:?}",
                    entry.name,
                    entry.effect
                );
                L0Class::Admitted
            } else {
                L0Class::Guard
            };
            assert_eq!(L0Class::of_entry(entry), expected, "{}", entry.name);
        }
        // 70 since WS-L1.1; slice WS-K76's three reads of the globals and the class list; without
        // `identityEqual` and `identityHash`, which the runtime answers itself (§1.7.4);
        // `numberAsFloat`; of TESSERA's (ADR-T01 F) H9's two, H6's one, H11's two and H8's one; and
        // the two accesses to a variable by its name (§28.1); the three of letters and case (§1.11);
        // and the collections' two accesses to an element (WS-SP1).
        assert_eq!(with_column, 85, "the third column of the kernel table");
        let object_id = PRIMITIVES
            .iter()
            .find(|e| e.name == "objectId")
            .expect("objectId");
        assert!(object_id.fun_speculative.is_none(), "an explicit deny");
        // Slice WS-K75 (D180): `objectIsInRegion`, `deepCopy`'s test, is a guard, as
        // `objectIsShared` beside it: a Level 0 attempt stops at a deep copy's first step and the
        // send runs inline, in the process.
        let in_region = PRIMITIVES
            .iter()
            .find(|e| e.name == "objectIsInRegion")
            .expect("objectIsInRegion");
        assert_eq!(L0Class::of_entry(in_region), L0Class::Guard, "a guard");
        let admitted = [E::Pure, E::ImmutableRead, E::ManagedReadWrite];
        for effect in [
            E::Pure,
            E::ImmutableRead,
            E::ManagedReadWrite,
            E::ProcessState,
            E::Authority,
            E::Suspension,
            E::IndependentCreation,
            E::External,
            E::ReflectiveModification,
            E::Diagnostics,
            E::Unclassified,
        ] {
            let expected = if admitted.contains(&effect) {
                L0Class::Admitted
            } else {
                L0Class::Guard
            };
            assert_eq!(L0Class::of(effect), expected, "{effect:?}");
        }
        let with_column = PrimitiveEntry::new("semanticEqual", E::Pure, not_implemented)
            .speculative(not_implemented);
        assert_eq!(L0Class::of_entry(&with_column), L0Class::Admitted);
        let object_id = PrimitiveEntry::new("objectId", E::ImmutableRead, not_implemented)
            .speculative(not_implemented);
        assert_eq!(
            L0Class::of_entry(&object_id),
            L0Class::Guard,
            "an explicit deny"
        );
        let process_state = PrimitiveEntry::new("processYield", E::ProcessState, not_implemented)
            .speculative(not_implemented);
        assert_eq!(L0Class::of_entry(&process_state), L0Class::Guard);
        assert_eq!(L0Class::ALL.map(L0Class::symbol), ["admitted", "guard"]);
        // N.1's three rows: diagnostics, all built since slice WS-L1.2; ADR-028 R.1's fourth, a
        // diagnostic too, a placeholder of slice M9.0 that slice WS-L2.3 built.
        let registry = PrimitiveRegistry::default();
        assert!(registry.is_implemented("level0Mode") && registry.is_implemented("level0Stats"));
        assert!(
            registry.is_implemented("level0WithoutDo"),
            "built with its façade (WS-L1.2)"
        );
        assert!(
            registry.is_implemented("level0ResetPredictor"),
            "built with its façade (WS-L2.3)"
        );
        for name in [
            "level0Mode",
            "level0Stats",
            "level0WithoutDo",
            "level0ResetPredictor",
        ] {
            let row = registry.entry(registry.lookup(name.as_bytes()).expect(name));
            assert_eq!(
                (row.effect, row.tx),
                (E::Diagnostics, TxClass::Diagnostic),
                "{name}"
            );
            assert_eq!(L0Class::of_entry(row), L0Class::Guard, "{name}");
        }
    }

    #[test]
    fn a_row_is_implemented_by_its_declaration_never_by_its_functions_address() {
        // Slice WS-K61 (ADR-021 A.2, R-21.1-04): Microsoft's linker folds identical functions in
        // a release build, so `transactions::prim_after_commit` — `Ok(PrimResult::Fail)`, failing
        // into its body by design — shared `not_implemented`'s address, and the comparison of the
        // two took `afterCommit` for a placeholder. The fold at its extreme, on every platform: a
        // row over `not_implemented` itself is implemented, as are rows over functions of the
        // same body; a placeholder alone is not.
        fn fails_into_its_body(
            _: &mut Interpreter,
            _: &mut Heap,
            _: &mut Process,
            _: &PrimCall,
        ) -> Result<PrimResult, VmError> {
            Ok(PrimResult::Fail)
        }
        static TABLE: &[PrimitiveEntry] = &[
            PrimitiveEntry::new("foldedIntoThePlaceholder", E::Pure, not_implemented),
            PrimitiveEntry::new("failsIntoItsBody", E::Pure, fails_into_its_body),
            PrimitiveEntry::new(
                "afterCommit",
                E::Unclassified,
                crate::transactions::prim_after_commit,
            ),
            PrimitiveEntry::placeholder("notYet", E::Pure),
        ];
        let registry = PrimitiveRegistry::with(&[TABLE]);
        for name in [
            "foldedIntoThePlaceholder",
            "failsIntoItsBody",
            "afterCommit",
        ] {
            assert!(registry.is_implemented(name), "{name} is implemented");
        }
        assert!(!registry.is_implemented("notYet"), "a placeholder");
        assert_eq!(implemented_in(TABLE), 3);
        let placeholder = &TABLE[3];
        assert_eq!(
            (placeholder.effect, placeholder.tx, placeholder.implemented),
            (E::Pure, TxClass::Transactional, false)
        );
        assert!(placeholder.fun_in_attempt.is_none() && placeholder.fun_speculative.is_none());
        // The kernel table's placeholders are the five exception markers, which the interpreter
        // resolves itself (`send::resolve_primitive`).
        let placeholders: Vec<&str> = PRIMITIVES
            .iter()
            .filter(|e| !e.implemented)
            .map(|e| e.name)
            .collect();
        assert_eq!(
            placeholders,
            [
                "handlerMarker",
                "unwindMarker",
                "restartMarker",
                "planMarker",
                "deliveryMarker"
            ]
        );
        assert_eq!(implemented_count(), PRIMITIVES.len() - 5);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            std::mem::size_of::<PrimitiveEntry>(),
            48,
            "the flag fits the row's padding (ADR-022's 48 bytes)"
        );
    }

    #[test]
    fn a_row_the_audit_has_not_reached_freezes_its_domain() {
        // ADR-037 B.2 (slice WS-Y1): `Freeze` is the default of every row, whatever its
        // constructor, effect category or other columns; only the audit's `escape` gives another
        // class, and the column fits the row's padding beside the flag (48 bytes).
        static TABLE: &[PrimitiveEntry] = &[
            PrimitiveEntry::new("pureRow", E::Pure, not_implemented),
            PrimitiveEntry::classified("staged", E::Unclassified, TxClass::Staged, not_implemented),
            PrimitiveEntry::placeholder("notYet", E::ManagedReadWrite),
            PrimitiveEntry::new("withColumns", E::ManagedReadWrite, not_implemented)
                .in_attempt(not_implemented)
                .speculative(not_implemented),
            PrimitiveEntry::new("audited", E::ImmutableRead, not_implemented).safe(),
            PrimitiveEntry::new("handsOver", E::IndependentCreation, not_implemented)
                .escape(EscapeClass::EscapeArgs),
        ];
        let classes: Vec<EscapeClass> = TABLE.iter().map(|row| row.escape).collect();
        assert_eq!(
            classes,
            [
                EscapeClass::Freeze,
                EscapeClass::Freeze,
                EscapeClass::Freeze,
                EscapeClass::Freeze,
                EscapeClass::Safe,
                EscapeClass::EscapeArgs,
            ]
        );
        assert_eq!(
            EscapeClass::ALL.map(EscapeClass::symbol),
            ["safe", "escapeArgs", "freeze", "handover"]
        );
        // The young space's sites of ADR-030 D.1 among the primitives are audited safe.
        for name in ["basicNew", "basicNewSize"] {
            let row = PRIMITIVES.iter().find(|e| e.name == name).expect(name);
            assert_eq!(row.escape, EscapeClass::Safe, "{name}");
        }
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            std::mem::size_of::<PrimitiveEntry>(),
            48,
            "the column fits the row's padding (ADR-022's 48 bytes)"
        );
    }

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
        // `allocationDomainDefaultLease` of ADR-018 A9.4 and `compilerWarnings` of slice A13;
        // slice M7.0 added ADR-021's seventeen rows: `compilerCompile` built, and the sixteen
        // placeholders of B.2, C.3, D.3, E.1 and E.4 (h) that WS-B6 and WS-A11 build; slice
        // WS-B6.2 built B.2's six and added `primitiveEffect`, the registry's effect category of
        // a primitive name for the in-image compiler; slice WS-B6.3 added
        // `classSideDeclarations`, the class side's declarations record read back for the
        // in-image compiler's forms, ADR-021 F.1; slice WS-E8.4 added `behaviorInstanceShape`,
        // the instances' shape the export and the file writes render as `#type`, ADR-021 D.1,
        // D.6; slice WS-A11.3 added `valueIsAscii`, the diagnostic of the ASCII kind, ADR-021
        // E.4 b; slice WS-W2.1 added `weakStats`, the weak references' counts, ADR-023 D.5;
        // slice WS-R1P.4 `copyThreadStats`, the copy threads' count-up, ADR-032 D.3 to D.5;
        // slice WS-RC2 `collectGarbageCompacting` and `compactionStats`, ADR-034 B.4), the
        // thirteen `Web-*` host primitives (`fileWrite` the thirteenth, slice WS-E8.4, ADR-021
        // D.6), the twelve concurrency primitives of M2 slice 1, ADR-022 N.1's three of slice
        // M8.0 (`level0Mode` and `level0Stats` built, `level0WithoutDo` a placeholder), slice
        // WS-E9.2's `workersSnapshot` (ADR-022 J row 9), and ADR-028 R.1's
        // `level0ResetPredictor`, slice M9.0's placeholder, built by slice WS-L2.3; slice
        // WS-E10.2's four of the System reporter: `heapStats`, `schedulerSeed`, `copyThreadsSet`
        // and `compactionSet`; slice WS-MC1b's two host primitives of `manytalk mcp`'s stdio
        // channel, `stdioReadLine` and `stdioWriteLine` (ADR-035 C.3); slice WS-MC2's two of the
        // test runner's hygiene in the image, `scheduleInstalled` and `faultClear` (ADR-035 E.3);
        // slice WS-FC1's `frozenCodeStats`, the frozen code region's record (ADR-033 H.1); slice
        // WS-FC3's `collectCodeGarbage`, the region's re-form on request (ADR-033 G.7, H.9); slice
        // WS-RJ1's six of the change journal (ADR-035 J.3, J.4, J.7): `fileAppend`,
        // `sourcesSnapshot`, `sourcesCompare`, `sourcesWritten`, `journalRecovery`, `journalEntry`;
        // slice WS-MV5's two of the sources root's poll (ADR-035 K.8): `sourcesDiverged`,
        // `sourcesRebase`; slice WS-MV3b's two of the socket handles' holders, `netHandOver` and
        // `netClaim`, and its `objectClassOf`, an object's class read without a message to it;
        // slice WS-K43's `behaviorNameOf`, `behaviorPackageOf`, `behaviorCategoryOf` and
        // `behaviorCommentOf`, a class's own state read without a message to it, and
        // `methodsHoldingBindingsNamed`, the code that holds a name's bindings; slice WS-K44's
        // `behaviorReadOf` and `behaviorModifyOf`, the rest of a class's state read and its code
        // changed without a message to it; slice WS-L1a's `objectIsOwned`, `deepCopy`'s test (slice
        // WS-K75's `objectIsInRegion` in its row),
        // `exceptionEnclosingSelectors`, `isNested`'s, and `exceptionResumeEvaluating`,
        // `resignalAs:`'s; slice WS-K72's `objectIsShared`, the test of `copy` and `deepCopy` for
        // a receiver another execution may write (D178); slice WS-K76's `globalBoundClasses`,
        // `linkedClassesByName` and `linkedClassNamed`, the tools' walks of the globals and the
        // class list linear at size (the size audit's F7, F17); slice WS-K92's
        // `idleTriggerStats`, the idle trigger's counts (ADR-032 E.10); slice WS-Y3's
        // `collectLocalGarbage` and `localSpaceStats`, the process-local young space's local
        // collection on request and its counters (ADR-037 D, E.3; D193 (3)); slice WS-E11's
        // `transactionStats` and `jitStats`, the session's transaction totals and the JIT's
        // reading (ADR-019 N, ADR-036 as amended); slice WS-LS1's `lowSpaceStats`, the heap's
        // low-space levels (ADR-032 E.11); slice WS-M2's `methodCacheStats`, the method cache's
        // sets in force (ADR-039 I); slice WS-RG's `allocationDomainAdmits`, whether the selected
        // domain admits an allocation; `writeOnceRuleValue`, `effectsRestricted` and
        // `processLocalRuleValue`, the evaluation of an initialization rule and what a write-once
        // one may do (§4.9.4, §4.9.5, §6.4); the five of the restarts (§5.5, ADR-040 G) and
        // `restartDeclaration` (§19.12.2, ADR-041 D); the two of answer plans (§19.12.6, ADR-041 M) and
        // `deliveryMarker` (§19.12.9, ADR-041 J.2); `exceptionIsResumable`, which knows a reconstruction
        // (§18.3, ADR-040 G); `numberAsFloat`, the nearest Float of a Fraction or a ScaledDecimal;
        // `behaviorFieldConstraintsOf`, the constraints of a value class's fields (§1.9.2);
        // `footprintTarget` and `footprintMembers`, what a footprint's descriptor tells to whom (§4.11.2);
        // `leasesIssued`, how many leases a process has issued (§31; D243); `exceptionIsNested`, whether
        // an enclosing handler would take the exception (§5.5.4, ADR-040 C);
        // without `identityEqual` and `identityHash`, operations of the runtime (§1.7.4).
        // And TESSERA's: slice tessera-hood-tx-float's two of a Float's IEEE bytes
        // (ADR-T01 F row H9), `floatIeeeBytes` and `floatFromIeeeBytes`; slice
        // tessera-hood-standin's three of the stand-in (ADR-T01 D.1-D.3), `standInNew`,
        // `standInOid` and `standInTimeline`, and one of a resident with its OID's identity hash
        // (ADR-T01 F row H17), `residentNew`; slice tessera-hood-blocks' three of a clean block
        // (ADR-T01 F row H10), `blockCleanRefusal`, `blockCleanParts` and
        // `methodCleanBlockAtCopying`; slice tessera-hood-sha384's one of the digest (ADR-T01 F
        // row H6), `sha384Digest`; slice tessera-hood-bytes' two of the bulk byte copies (ADR-T01
        // F row H11), `byteBufferReplaceFrom` and `byteArrayCopyFrom`; slice tessera-hood-connect's
        // one of an outgoing connection (ADR-T01 F row H4), `netConnect`, among the `Web-*` host
        // primitives; slice tessera-hood-data's seven of the data directory (ADR-T01 F row H5),
        // `dataAppend`, `dataRead`, `dataSize`, `dataList`, `dataDelete`, `dataReplace` and
        // `dataTruncate`, among them too; slice tessera-hood-clock's one of the clock that counts
        // through sleep (ADR-T01 F row H13), `clockContinuousMicros`, among them too; slice
        // tessera-hood-trust's ten of the trust suite (ADR-T01 F row H8), `trustKeyGenerate`,
        // `trustKeyPublic`, `trustKeyDestroy`, `trustKeyNames`, `trustSign`, `trustMac`,
        // `trustMacMatches`, `trustSecretGenerate`, `trustSecretDerive` and `trustVerify`; slice
        // tessera-carrier's seven of secured connections, of one wait for many and of pending
        // places (ADR-T01 F rows H7 and H8), `netSecure`, `netCarrier`, `netExporter`,
        // `netRekey`, `netReady`, `netPending` and `netOpened`, among the `Web-*` host primitives;
        // slice tessera-network's one of a connection begun at once (row H4's amendment),
        // `netConnectBegin`, among them too.
        const MAIN_ROWS: usize = 137 - 2
            + 20
            + 13
            + 12
            + 3
            + 1
            + 1
            + 4
            + 2
            + 2
            + 1
            + 1
            + 6
            + 2
            + 2
            + 1
            + 5
            + 2
            + 3
            + 1
            + 3
            + 1
            + 2
            + 2
            + 1
            + 1
            + 1
            + 3
            + 5
            + 1
            + 2
            + 1
            + 1
            + 1
            + 1
            + 1
            + 1
            // The event of a changed class layout and its epoch (§28.3; WS-LY3).
            + 2
            // A variable read and written by its name, all in one step, and who uses one (§28.1,
            // §28.3; WS-LY5).
            + 5
            // Letters and case beyond A to Z: `characterProperty`, `characterCase`, `stringCase`, and
            // `unicodeVersion` (§1.11).
            + 4
            // The collections' `at:` and `at:put:` (WS-SP1).
            + 2
            // `objectIsProtected` (§28.2).
            + 1
            // `contextProcess`, `blockHome` and `blockVariableAt` (§28.1, §6.8.11).
            + 3;
        const FLOAT_BYTES_ROWS: usize = 2;
        const STAND_IN_ROWS: usize = 3;
        const RESIDENT_ROWS: usize = 1;
        const CLEAN_BLOCK_ROWS: usize = 3;
        const SHA384_ROWS: usize = 1;
        const BYTES_ROWS: usize = 2;
        const CONNECT_ROWS: usize = 2;
        const DATA_ROWS: usize = 7;
        const CLOCK_ROWS: usize = 1;
        const TRUST_ROWS: usize = 10;
        const CARRIER_ROWS: usize = 7;
        // `transferStopStats`, the stops that transfers have taken (ADR-011's amendment "who else holds an object of a
        // unit").
        // `ownedRegionContaining` and `regionUnit`, the region of an object of mine and its unit (§4.17.5).
        const TRANSFER_ROWS: usize = 3;
        // `sharedRegionAwaitAccess`, the waiting-access selection (§4.14.5).
        const WAITING_ROWS: usize = 1;
        // `netDescriptorLimit` (ADR-T01 F row H18).
        const LIMIT_ROWS: usize = 1;
        assert_eq!(
            PRIMITIVES.len(),
            MAIN_ROWS
                + FLOAT_BYTES_ROWS
                + STAND_IN_ROWS
                + RESIDENT_ROWS
                + CLEAN_BLOCK_ROWS
                + SHA384_ROWS
                + BYTES_ROWS
                + CONNECT_ROWS
                + DATA_ROWS
                + CLOCK_ROWS
                + TRUST_ROWS
                + CARRIER_ROWS
                + TRANSFER_ROWS
                + WAITING_ROWS
                + LIMIT_ROWS
                + 2
        );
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
        // ADR-021's rows, every one built: slice M7.0's `compilerCompile`, slice WS-B6.2's six of
        // B.2 and `primitiveEffect`, slice WS-A11.1's ten system rows (C.3, D.3, E.1, E.4 h).
        assert!(registry.is_implemented("compilerCompile"));
        for built in [
            "compiledMethodAssemble",
            "methodBytecodes",
            "methodLiterals",
            "methodHeader",
            "methodTemps",
            "methodDisassemble",
            "primitiveEffect",
        ] {
            assert!(
                registry.is_implemented(built),
                "{built} is built by WS-B6.2"
            );
        }
        for built in [
            "globalBinding",
            "globalRemove",
            "classDefine",
            "classSeal",
            "classBind",
            "classUpdate",
            "classReshape",
            "layoutEpoch",
            "objectId",
            "ownerOf",
            "collectionStats",
            "tagBudget",
        ] {
            assert!(
                registry.is_implemented(built),
                "{built} is built (slice A11.1)"
            );
        }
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

    #[test]
    fn every_row_carries_its_transaction_class() {
        // ADR-019 H.1-H.2 (slice M5.0): the category's class, but for the seven kernel rows H.2
        // lists as exceptions. C.1, C.5 (slice WS-T1.1): the reflective and builder stores have a
        // second function, their `InAttempt` instantiation, which the attempt's send calls; H.1
        // and L.1 (slice WS-T1.3): so do the observations of another process and `outer`; C.5,
        // C.11 (slice WS-T1.4): the reflective reads, the completion of construction storage,
        // the signal's store of its context and `Smalltalk at:`'s read of a binding; for TESSERA
        // (ADR-T01 F row H11, slice tessera-hood-bytes) the bulk replace of a
        // ByteBuffer's bytes.
        let exceptions: Vec<(&str, TxClass)> = PRIMITIVES
            .iter()
            .filter(|e| e.tx != TxClass::of(e.effect))
            .map(|e| (e.name, e.tx))
            .collect();
        assert_eq!(
            exceptions,
            [
                ("basicResize", TxClass::Forbidden),
                ("processYield", TxClass::Transactional),
                ("footprintUnion", TxClass::Forbidden),
                ("allocationDomainSelect", TxClass::Transactional),
                ("sharedRegionAwaitAccess", TxClass::Transactional),
                ("checkpointReach", TxClass::Diagnostic),
                ("checkpointAwait", TxClass::Diagnostic),
                ("taskCancel", TxClass::Forbidden),
            ]
        );
        let with_second: Vec<&str> = PRIMITIVES
            .iter()
            .filter(|e| e.fun_in_attempt.is_some())
            .map(|e| e.name)
            .collect();
        assert_eq!(
            with_second,
            [
                "instVarAt",
                "instVarAtPut",
                "basicAt",
                "basicAtPut",
                "elementAt",
                "elementAtPut",
                "valueComplete",
                "byteBufferReplaceFrom",
                "stringBuilderNextPut",
                "stringBuilderNextPutAll",
                "processName",
                "processPriority",
                "processIsTerminated",
                "exceptionSignal",
                "globalAt",
                "globalBoundClasses",
                "instVarNamed",
                "instVarNamedPut",
                "namedSlots",
                "namedSlotsReplace"
            ]
        );
        assert_eq!(TxClass::of(E::Diagnostics), TxClass::Diagnostic);
        assert_eq!(TxClass::of(E::Unclassified), TxClass::Transactional);
        assert_eq!(TxClass::of(E::IndependentCreation), TxClass::Forbidden);
        let symbols: Vec<&str> = TxClass::ALL.iter().map(|c| c.symbol()).collect();
        assert_eq!(
            symbols,
            ["transactional", "forbidden", "staged", "diagnostic"]
        );
    }

    /// A call of the host may wait in the operating system, and a transaction that has to run alone
    /// must not wait for it (§16.8.2; `Interpreter::in_operating_system`). A new primitive with an
    /// external effect fails here until somebody has decided which of the two it does.
    #[test]
    fn every_primitive_that_asks_the_host_parks_or_lets_the_worker_count_as_away() {
        // TESSERA's data directory, keys and connections park as `fileRead` does
        // (ADR-T01 F rows H4, H5, H7 and H8).
        let parks = [
            "dataAppend",
            "dataDelete",
            "dataList",
            "dataRead",
            "dataReplace",
            "dataSize",
            "dataTruncate",
            "fileRead",
            "fileWrite",
            "netCarrier",
            "netConnect",
            "netConnectBegin",
            "netExporter",
            "netOpened",
            "netPending",
            "netReady",
            "netRekey",
            "netSecure",
            "netWrite",
            "trustKeyDestroy",
            "trustKeyGenerate",
            "trustKeyNames",
            "trustKeyPublic",
            "trustMac",
            "trustMacMatches",
            "trustSecretDerive",
            "trustSecretGenerate",
            "trustSign",
        ];
        let away = [
            "clockContinuousMicros",
            "clockMonotonicMillis",
            "clockWallMillis",
            "entropyBytes",
            "fileAppend",
            "journalEntry",
            "journalRecovery",
            "netClaim",
            "netClose",
            "netDescriptorLimit",
            "netHandOver",
            "netListen",
            "netLocalPort",
            "netShutdown",
            "sourcesCompare",
            "sourcesDiverged",
            "sourcesRebase",
            "sourcesSnapshot",
            "sourcesWritten",
            "stdioReadLine",
            "stdioWriteLine",
            "transcriptFlush",
            "transcriptWrite",
            "unhandledException",
        ];
        let mut found: Vec<&str> = PRIMITIVES
            .iter()
            .filter(|entry| entry.effect == E::External)
            .map(|entry| entry.name)
            .collect();
        found.sort_unstable();
        let mut known = [&parks[..], &away[..]].concat();
        known.sort_unstable();
        assert_eq!(found, known);
    }
}
