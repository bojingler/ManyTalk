//! The bytecode interpreter: a flat loop over the logical stack of a `Process`, method lookup
//! through class objects with a code-modification-epoch method cache, closures and contexts,
//! unwinding and exceptions, and the primitive table with effect classification.
//!
//! Specification: §5.1–5.4 (sequential semantics, logical processes, `CannotReturn`),
//! §6.8.1 and §6.8.8 (ordinary closures, home activation), §6.9.4–6.9.6 (safe-callable
//! invocation), §8.3 (unwinding runs `ensure:` cleanups), §28.1–28.3 (logical reflection,
//! protected runtime objects, code-modification epoch), §30.1 (effect categories). ADR-005
//! fixes the instruction set and the compiled-code layout, ADR-003 the frame model and the rule
//! that no native frame lives across a logical suspension point, ADR-002 the access barrier,
//! ADR-006 hooks 3, 4, 8, 9 and 10 (epoch-stamped frames, store hooks as no-ops, the epoch in
//! method caches, an effect category per primitive, no primitive exposes addresses).
//! `corpus/PRIMITIVES.md` is the contract of every primitive.
//!
//! # Invariants maintained
//!
//! - **Flat loop.** [`Interpreter::step`] executes one bytecode or one transition of the native
//!   continuation frame on top and returns. Primitives that re-enter Smalltalk (`blockValue`,
//!   `exceptionSignal`, the handler machinery, `behaviorMethodDictionary`) push frames and
//!   answer [`PrimResult::Pushed`]; their remaining work lives in a `NativeKind` frame, never
//!   in a Rust local. A process can therefore be parked after any step.
//! - **Allocation sites are GC points.** Every allocation goes through
//!   [`Interpreter::alloc`], whose roots are the process and the interpreter itself
//!   ([`Roots`]: cached special objects, known selectors, the scratch holder; the method cache
//!   is emptied on every collection because its keys are oops). No oop is held in a Rust local
//!   across an allocation or a send; code re-reads from frames, the stack or `scratch`.
//! - **One barrier.** Instance-variable, indexed and global accesses initiated by bytecodes or
//!   reflection primitives go through `mt_authority::read_slot` / `write_slot` with the
//!   process's `AuthorityContext`; a miss re-executes the bytecode (`Denied::Retry`), a fault
//!   signals `OwnershipError` / `ImmutableError` in Smalltalk. Runtime structures (classes,
//!   method dictionaries, compiled code, contexts, closures, bindings as literals' containers)
//!   are read through the trusted variants.
//! - **Contexts are lazy.** A frame becomes a heap `Context` when a block is created in it,
//!   when `thisContext` is pushed or when it is recorded as a `signalContext`; from then on its
//!   temporaries live in the context's indexed part (see [`blocks`]). Closures copy nothing.
//! - **Method cache.** Keyed by `(ClassIndex, selector oop)`, each entry records the
//!   code-modification epoch it was filled under; `behaviorInstallMethod` and
//!   `behaviorRemoveSelector` bump the epoch, which invalidates every entry (§28.3). Since 0.7.0
//!   sets of two ways, least recently used, the set chosen by the selector's identity hash, not
//!   its address (ADR-026 B.5 as amended, the administrator's decision D153), and since slice
//!   WS-M2 as many as the image's methods ask for (ADR-039 C.2; [`MethodCache`]).
//! - **Primitive failure falls through** to the method body; a marker primitive
//!   (`unwindMarker`, `handlerMarker`, `restartMarker`, `planMarker`, `deliveryMarker`) always fails
//!   and stamps the activation with its marker, `restartMarker` once it has checked its arguments.
//! - **The allocation path follows the selection for the program only** (ADR-018 C.2–C.3;
//!   [`allocation`]). What the program allocates takes [`Interpreter::alloc_tag`] — under a
//!   selected allocation lease its fresh storage —, what the runtime creates for the execution
//!   (closures, the exceptions it signals, reflective messages, templates, capability objects,
//!   values it completes at once) takes [`Interpreter::runtime_tag`], the home region's. A
//!   primitive filling storage it allocated under a lease validates each stored reference
//!   ([`Interpreter::fill_slot`]); a refusal is signalled at the send as `BoundaryViolation`.
//!
//! - **Waits are re-executed sends** (ADR-011 B.2). A primitive whose condition is unsatisfied
//!   registers the waiter and answers [`PrimResult::Park`]; `send` pushes a
//!   `NativeKind::Resend` frame over receiver and arguments and the step answers
//!   [`Step::Parked`]. Stepping the `Resend` frame runs the safepoint (cancellation requested
//!   while waiting is delivered here, B.4), pops the frame without truncating the stack and
//!   reissues the send, so the primitive re-validates its condition.
//! - **Scheduling is the scheduler's.** The interpreter holds the shared
//!   [`mt_sched::Scheduler`] and [`mt_ledger::Ledger`] (`Arc`s, one per worker in slice 2);
//!   [`executor::Executor`] is the loop of ADR-011 A.1 over [`Interpreter::run_for`]; every
//!   process the scheduler holds and every ledger record is traced through the interpreter's
//!   [`Roots`].
//! - **One interpreter per worker, one world** (ADR-011 A.2). The method cache, the cached
//!   special oops, the scratch holder and the pinned roots are the worker's own; the authority
//!   tables ([`SharedTables`]), the code-modification epoch, the settled outcomes, the parked
//!   settlements, the reconstructed exceptions and the logical sizes live in the shared
//!   [`World`] every interpreter of a session holds (`Arc`), so a process that migrates between
//!   workers meets the same state. [`Interpreter::sibling`] creates the interpreter of another
//!   worker over the same world. The attention poll of `exec.rs` at sends and backward jumps
//!   reads the worker's attention word (`Heap::attention`); when it is set the instruction is not
//!   executed and the step answers `Step::Yield` with the `pc` back at the instruction, which the
//!   executor turns into the park at the handshake (`Heap::safepoint`) before stepping the same
//!   process on.
//! - **The access mode is chosen per dispatch** (ADR-019 C.1; §16, §3.4.1; slice M5.0, WS-T1.1).
//!   [`Interpreter::run_for`] reads `Process.txn` once and runs the steps of the process's mode —
//!   `mt_authority::Plain`, or [`transactions::InAttempt`] inside a transaction's attempt —, the
//!   bytecode loop, the sends and the native frames' steps being generic over
//!   [`transactions::Mode`] and instantiated once per mode; it re-dispatches when a step answers
//!   [`Step::ModeSwitch`] — the steps that begin or end an attempt —, so the next instruction
//!   already runs in the new mode; [`Interpreter::run`] and the public [`Interpreter::step`]
//!   absorb the switch, which no caller sees. Ordinary execution passes `Plain` to every barrier
//!   call and calls every primitive's `fun` with no transaction test. Every primitive carries its
//!   transaction class ([`TxClass`], ADR-019 H.2) and, where its behaviour depends on the mode, a
//!   second function the attempt's send calls. The [`transactions`] module holds `atomicRun`
//!   with its boundary frame, the attempt's undo-logging mode, commit and rollback (WS-T1.1),
//!   TL2 over `SharedStorage` cells inside the attempt with its commit and the internal retry
//!   ([`Interpreter::retry_attempt`], WS-T1.2), the hooks the abort boundary calls
//!   ([`TxHooks`], set by `mt_tx::install`), and since WS-T1.3 the boundary's rule for
//!   `Warning` and `Notification` (L.1), `afterCommit:` (H.4), the code-epoch comparisons that
//!   retry an attempt after a code change (B.10) and `RuntimeDiagnostics attempts` (N); the
//!   attempt's send applies the effect gate (H.1).
//! - **A transaction-local exclusion is waited for, never signalled** (ADR-019 F.3, A.5; §4.16.6;
//!   slice WS-A9.3; [`local_grants`]). When only another attempt's transaction-local grant
//!   excludes an otherwise authorized access, the barrier answers a bytecode `Denied::Wait`: the
//!   instruction's `pc` stays at it and the process parks under a `NativeKind::ReExecute` frame,
//!   which executes it again once the grant has returned; a primitive parks through its `Resend`
//!   frame, an establishment before acceptance; inside an attempt the attempt retries and waits at
//!   its retry point. The grant API (`Interpreter::establish_local_grant`) gives such grants to a
//!   live attempt, whose every end returns them.
//! - **Closed children are declared** (ADR-020 A.6; §20; slice M6.0): the module [`families`]
//!   (the acceptor and the members' lifecycle, stubs for WS-F4.1; the declared attempt functions
//!   of `collectionRun` and `reductionRun`, still refusing), `atomicNestedRun` in [`transactions`]
//!   failing into its method body until WS-T3.1, `TxHooks`' two new signatures (the reservation
//!   answered, [`ReservationSite`]; the reservation the reconstruction spends) and the session's
//!   speculation window ([`World::speculation_window`], `--speculation-window`, 0 until WS-F4.2).
//!   Nothing behaves differently: every structured operation still refuses inside an attempt.
//! - **`atomicNested:` layers** (ADR-020 B.2, G, F.5; §20.14; slice WS-T3.1): `atomicNestedRun`
//!   opens a layer of the running attempt above a `NestedBoundary` frame, which the unwinder and
//!   the handler search stop at as at the attempt's boundary, and which merges the layer or
//!   discards it, its failure reconstructed in the enclosing attempt ([`transactions`]); the
//!   executor attaches the attempt's label and every open layer's in order.
//! - **Families of closed children** (ADR-020 B.3–B.5, C.6, D, E, F.1, F.3, H, K.3–K.5; §20;
//!   slice WS-F4.1, M6a): inside an attempt `collectionRun` and `reductionRun` admit a family
//!   ([`families`]): members with records of their own under `ChildBoundary` frames, run one at a
//!   time, hand their outcomes in and wait on `#turn`; the owner's join is the acceptor, which
//!   establishes them in logical order, re-executes an invalid one, abandons a doomed
//!   transaction's operation and retries the outer attempt, and folds the family into the parent.
//!   The world keeps the live families for the drivers ([`World`]).
//! - **Failure across child boundaries** (ADR-020 F.2, F.5, F.6; slice WS-X2.1): a layer's
//!   reservation, export and reconstruction lie in the chunks of the label enclosing it, a
//!   member's failure is encoded under a report label of its own that its establishment relabels
//!   into the parent's, and a reservation is armed only when it is delivered ([`Arming`]).
//! - **Restricted Level 0 is declared** (ADR-022 L.3, C.4, N.1–N.3; §21–26; slice M8.0, nothing
//!   of which speculates): the session's switch ([`World::level0`], `--level0`), `run_for`'s
//!   dispatch in C.4's order (`Shell → Speculative`, `txn → InAttempt`, `World.level0 →
//!   Level0`, else `Plain`) over the skeleton modes [`transactions::Level0`] and
//!   [`transactions::Speculative`], whose access is `Plain`'s; the third column of the primitive
//!   table ([`PrimitiveEntry::fun_speculative`]) with [`L0Class`] beside [`TxClass`]; and the
//!   module [`level0`] — the counters, the checkpoint names of N.2 and the primitives
//!   `level0Mode` and `level0Stats` (built) beside the placeholder `level0WithoutDo`.
//! - **Restricted Level 0 speculates** (ADR-022 B–E, H.1–H.2, I, N.2; slice WS-L1.1): under
//!   `--level0` the `Level0` mode makes a candidate send an attempt — the issue, a shell on a
//!   helper worker, a deferred reference on the continuation's stack —, resolves it at the first
//!   observation or barrier (accepted, its result substituted; or dropped and the frame rewound to
//!   the send, which executes inline), and the `Speculative` mode runs the shell under its guards
//!   (tag-1 reads and the attempt's own chunks, a primitive only through its row's third column;
//!   [`level0`], `primitives::speculative`). Without the flag nothing of it runs.
//! - **Broader Level 0 is declared** (ADR-028 O.3, A.2, B, R; §23–26; slice M9.0, nothing of which
//!   opens a chain): the session's form ([`Level0Form`]; `--level0=broad` beside `--level0`),
//!   [`World::level0_form`] beside [`World::level0`], which answers either form as on, so that
//!   `run_for` dispatches both to the [`transactions::Level0`] mode and every send under `broad`
//!   behaves as under `restricted`; `levelZeroMode`'s `#broad`; the chain's record kind
//!   (`mt_process::AttemptKind::Level0Chain`), an issue's segment layer and the table's frontier;
//!   [`transactions::Mode::CHAIN`], false on every mode; the three checkpoints of the chain, its
//!   counters (zero) and stream defaults, and the placeholder `level0ResetPredictor` ([`level0`]).
//!   The `Level0Chain` mode and the release's step in the TM are slice WS-L2.1's.
//! - **Broader Level 0's predictor** (ADR-028 J.4, R.1; slice WS-L2.3): per-site records beside
//!   the methods' with the recovery lessons, lessons kept until their method changes and shared
//!   by the workers through [`World::level0_lessons`], and the reset
//!   [`World::reset_level0_predictor`] (`level0ResetPredictor`), which each worker's next quantum
//!   under Level 0 applies ([`level0_predictor`]).
//!
//! # Hosts
//!
//! The objects a process allocates belong to its own region (§4.3): another process meets
//! `OwnershipError` reading them, and so does a host that evaluates a result's `printString`
//! in a second process. A host inspects a process's objects only from inside that process —
//! re-arming it with [`Interpreter::start_send`] (ordinary dispatch of a selector) or
//! [`Interpreter::continue_with`] (activation of a compiled doit) — or through a shared region.
//! The `#globals` instances of the image are initialised in a
//! [`Interpreter::new_shared_process`], whose allocations carry `IMAGE_SHARED_TAG`. A host
//! drives processes through [`executor::Executor`]; a process a host steps itself outside the
//! scheduler is rooted with [`Interpreter::park`]; host handles live in [`Interpreter::pinned`].

pub mod actor_diagnostics;
pub mod actor_persistence;
pub mod actors;
pub mod allocation;
mod answer_plans;
pub mod blocks;
pub mod capture;
pub mod channels;
pub mod class_order;
mod compiled_code;
pub mod declarations;
pub mod defaults;
pub mod exec;
pub mod executor;
pub mod families;
mod fetch;
mod handed_off;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub mod held;
#[cfg(feature = "interp-stats")]
pub mod interp_stats;
mod invocations;
pub mod jit;
mod kernel_classes;
pub mod level0;
#[cfg(feature = "level0-bound")]
pub mod level0_bound;
pub mod level0_chain;
pub mod level0_predictor;
#[cfg(feature = "level0-stats")]
pub mod level0_stats;
#[cfg(feature = "level0-trace")]
pub mod level0_trace;
pub use actors::TransferArgumentParts;
pub use level0::Level0Form;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use reshaping::by_hand as layouts_by_hand;
pub mod local_grants;
// ADR-037 (slice WS-Y3): the process-local young space's route, freezes, escapes and checks.
mod local_route;
pub mod non_resumable;
pub mod offers;
pub mod placeholders;
mod plans;
pub mod primitives;
mod progress;
pub mod protected;
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use progress::in_appends;
mod renumbering;
#[cfg(feature = "reshape-stress")]
mod reshape_stress;
mod reshaping;
pub mod retirement;
pub mod rules;
pub mod runtime;
pub mod send;
mod stack_bound;
mod storage_descriptors;
pub mod structured;
pub mod subclasses;
pub mod traits;
pub mod transactions;
mod unit_members;
mod unit_region;
pub mod unwind;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use mt_authority::SharedTables;
use mt_core::layout::special_objects;
use mt_core::{ClassIndex, Oop, WorkerId};
use mt_heap::{AllocError, Heap, Held, Reached, Roots, Visit};
use mt_ledger::{Capacities, CountingGovernor, Ledger};
use mt_process::{Process, ProcessKind, Termination, WaitReason};
use mt_sched::{Mode, Scheduler};
use mt_values::{KnownClasses, Values};

use handed_off::HandedOff;
use non_resumable::IdentitySet;
use storage_descriptors::StorageDescriptors;

pub use allocation::{LeaseHandle, PlanRefusal};
pub use executor::{Executor, Run};
pub use non_resumable::NonResumable;
pub use primitives::{
    BorrowAssignment, BorrowPlan, BorrowRefusal, FootprintCoverage, GrantSet, L0Class, LeaseReturn,
    PrimCall, PrimResult, PrimitiveEntry, PrimitiveRegistry, SequentialLending, TxClass,
    primitive_table,
};
pub use runtime::{AllocFault, KnownSelectors, publish_receiver_slot};
pub use send::{
    METHOD_CACHE_SETS_MAX, METHOD_CACHE_SETS_MIN, MethodCache, method_cache_sets_allowed,
    method_cache_sets_for,
};
pub use traits::{
    AllocContext, BigIntegerOps, BindingForm, ClassDefinitionSpec, ClassSideBinding, CompareOp,
    CompileRequest, CompletionFailure, DeclaredBindingsUpdate, DefinedKind, DefinedShape,
    EscapeSchemaSpec, ExportProjectionSpec, Host, HostCaller, HostError, IntegerOp, NullHost,
    SchemaDefault, StubBigIntegers, StubValues, ValueSemantics,
};
pub use transactions::{Abandoned, Arming, Export, ReservationSite, TxHooks};

/// The default speculation window (ADR-020 J.2; D35, stream default 11; slice WS-F4.2): 16
/// positions past a family's frontier may run ahead as candidates — the drivers' claim chunk,
/// [`executor::DRIVER_CHUNK`] —, unless `--speculation-window N` says otherwise; 0 is M6a's
/// serial readiness, a policy and a debugging aid (§27.5: "limit speculative depth").
pub const DEFAULT_SPECULATION_WINDOW: u32 = 16;

/// The session's JIT setting off (ADR-036; [`World::jit_setting`]): a world's own default, and the
/// session's under the reference executor or `--jit off`.
pub const JIT_OFF: u8 = 0;
/// The JIT on (`--jit on`, `MANYTALK_JIT=on`, or the parallel executor's default since slice
/// WS-J5a).
pub const JIT_ON: u8 = 1;
/// The JIT on with B.1's exit stress (`MANYTALK_JIT_STRESS=exit`): every entry point of compiled
/// code exits once before it runs, and `run_jit` enters again at the same `pc`.
pub const JIT_STRESS: u8 = 2;
/// The JIT's code budgets (ADR-036 A.4; slice WS-J1b; `MANYTALK_JIT_CODE_BUDGET`): the default
/// ([`mt_jit::REGION_BYTES`]) and the bounds a region takes ([`mt_jit::MIN_BUDGET`],
/// [`mt_jit::MAX_BUDGET`]), for the session that reads the variable; since slice WS-K80 the
/// limit a region grows up to (`--jit-code-limit`): its default ([`mt_jit::DEFAULT_LIMIT`]) and
/// its largest ([`mt_jit::MAX_LIMIT`]).
pub use mt_jit::{
    DEFAULT_LIMIT as JIT_DEFAULT_LIMIT, MAX_BUDGET as JIT_MAX_BUDGET, MAX_LIMIT as JIT_MAX_LIMIT,
    MIN_BUDGET as JIT_MIN_BUDGET, REGION_BYTES as JIT_DEFAULT_BUDGET,
};

/// The outcome of one interpreter step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// More to do.
    Continue,
    /// The process asked to yield (`processYield`), or the budget of `run_for` is spent; step
    /// it again later.
    Yield,
    /// A primitive parked the process on this wait (ADR-011 B.2); the scheduler records the
    /// edge and a wake makes the process runnable again.
    Parked(WaitReason),
    /// The process's entry activation returned this value.
    Done(Oop),
    /// The process was unwound to the bottom by cancellation or an unhandled exception.
    Terminated(Termination),
    /// A fatal runtime error; the process cannot continue.
    Error(VmError),
    /// The step entered or left a transaction's attempt (ADR-019 C.1; slice M5.0): the next
    /// instruction must run in the other access mode, so the caller re-dispatches on
    /// `Process.txn` before it — not one instruction late, as a switch riding on the yield check
    /// would be, which a send's step skips. **Internal to the interpreter**: `run_for` and `run`
    /// absorb it and go on, and the public [`Interpreter::step`] answers [`Step::Continue`] for
    /// it, so no caller of those ever sees it. Answered only by the steps that begin or end an
    /// attempt (`atomicRun`, the boundary's commit, its rollback; since WS-T1.2 the retry, whose
    /// rollback leaves the attempt, and the retry point's beginning of the next attempt).
    ModeSwitch,
}

/// Fatal interpreter errors: broken code or layouts, exhaustion, missing boot objects. Never
/// an application-level condition (those are Smalltalk exceptions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VmError {
    /// A byte sequence that is not an instruction.
    Decode(mt_bytecode::DecodeError),
    /// The heap refused an allocation.
    Allocation(AllocError),
    /// The run may not allocate that much (`Transaction allocationLimit:during:`; `mt_heap`'s
    /// `AllocError::RunLimit`). No want of room, which some callers answer themselves: whoever gets this
    /// one passes it on, and the dispatch ends the attempt (`run_within_allocation`).
    AllocationLimit,
    /// A runtime structure did not have the expected layout (which slot or object).
    Layout(&'static str),
    /// A selector the runtime needs is not in the symbol table.
    MissingSelector(&'static str),
    /// A well-known class is not in the special-objects array.
    MissingClass(&'static str),
    /// `doesNotUnderstand:` itself is not understood.
    DoesNotUnderstandRecursion,
    /// A send or activation with the wrong number of arguments.
    WrongArity {
        /// Arguments the code expects.
        expected: u32,
        /// Arguments supplied: any that the stack holds.
        actual: u32,
    },
    /// `createBlock` with a non-zero `copied` operand (reserved).
    CopiedValuesUnsupported,
    /// The process has no frame to run and no result (never started).
    NotRunnable,
    /// A value was expected on the operand stack and was missing.
    StackUnderflow,
    /// The process's stacks have passed their bound once more while a `ResourceExhausted` for it was being
    /// handled, or could not be signalled at all (ADR-003's amendment "the bound of a process's stacks"). It
    /// ends the process as a full heap does.
    StackExhausted {
        /// The frames on the stack.
        frames: usize,
        /// The bytes that the two stacks use.
        bytes: usize,
    },
    /// The admission ledger refused the record of a host-created process (§27.6.3), or the pid
    /// space (ADR-018 A.1) or the tag budget (G.3) is spent.
    AdmissionExhausted,
    /// The allocation path refused a tag (ADR-018 A.7): fatal until WS-A8 signals
    /// `ResourceExhausted` in the allocating process instead (C.6).
    AllocFault(AllocFault),
    /// A primitive's fill of storage it allocated under a selected allocation lease refused a
    /// reference the destination's graph may not hold (ADR-018 C.3): nothing was stored, and the
    /// send signals `BoundaryViolation` in the allocating process.
    FillRefused(mt_authority::Violation),
    /// A String or a Symbol was to be made of bytes that are no UTF-8 (§1.9.1): no such value is
    /// completed, and the send signals `ValueConstructionError`, as `complete` does.
    NotText,
    /// The activation of a block another process created, whose environment holds a mutable
    /// lexical cell (§6.8.1, §6.8.11; ADR-018 A9.1): refused before its body begins, and the send
    /// signals `OwnershipError` in the evaluating process.
    ForeignEnvironment,
    /// The activation of a block another process created, which contains a lexical non-local
    /// return, in it or in a block nested in it (§6.8.11; ADR-018 A9.1): refused before its body
    /// begins, whether the return would be reached or not, and the send signals `CannotReturn` in
    /// the evaluating process.
    ForeignReturn,
    /// The activation of a block another process created, which lies in the fresh storage of an
    /// allocation lease that the evaluating process has returned (§4.21.9; ADR-018 B.6): refused
    /// before its body begins, and the send signals `OwnershipError`.
    ReturnedStorage,
    /// The activation of a closure over a block or an outer context the runtime did not make
    /// (slice WS-K34; §28.2, §28.3): a `BlockClosure basicNew:`, refused before anything is read
    /// through it; the block primitives fail into their method bodies. Since slice WS-K40 also a
    /// closure without the runtime's three slots, and no program gives a closure or its copy
    /// other slots any more ([`Interpreter::is_closure`]).
    ForgedClosure,
}

impl VmError {
    /// The out-of-memory a comparison of two values ends in when its native working storage cannot
    /// be reserved (§1.1; slice WS-EQ): the one the heap answers, so that it ends the process as a
    /// refused allocation does, a child's creator catching `ResourceExhausted`.
    #[cold]
    pub(crate) fn comparison(heap: &Heap, exhausted: mt_values::ComparisonExhausted) -> VmError {
        VmError::Allocation(AllocError::OutOfMemory {
            requested_words: exhausted.requested_words(),
            capacity_words: heap.capacity_words(),
        })
    }
}

impl From<AllocError> for VmError {
    fn from(e: AllocError) -> VmError {
        match e {
            AllocError::RunLimit => VmError::AllocationLimit,
            e => VmError::Allocation(e),
        }
    }
}

impl From<AllocFault> for VmError {
    fn from(e: AllocFault) -> VmError {
        VmError::AllocFault(e)
    }
}

impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VmError::Decode(e) => write!(f, "bytecode decoding failed: {e}"),
            VmError::Allocation(e) => write!(f, "allocation failed: {e}"),
            VmError::AllocationLimit => write!(f, "allocation failed: {}", AllocError::RunLimit),
            VmError::Layout(what) => write!(f, "unexpected object layout: {what}"),
            VmError::MissingSelector(s) => write!(f, "selector #{s} is not in the symbol table"),
            VmError::MissingClass(c) => write!(f, "well-known class {c} is missing"),
            VmError::DoesNotUnderstandRecursion => {
                f.write_str("doesNotUnderstand: is not understood")
            }
            VmError::WrongArity { expected, actual } => {
                write!(f, "wrong arity: expected {expected}, got {actual}")
            }
            VmError::CopiedValuesUnsupported => {
                f.write_str("createBlock with copied values is reserved")
            }
            VmError::NotRunnable => f.write_str("the process has nothing to run"),
            VmError::StackUnderflow => f.write_str("operand stack underflow"),
            VmError::StackExhausted { frames, bytes } => write!(
                f,
                "the stack of the process is full: {frames} nested calls are open, {} MB",
                bytes >> 20
            ),
            VmError::AdmissionExhausted => f.write_str("the admission ledger is exhausted"),
            VmError::AllocFault(e) => write!(f, "allocation refused: {e}"),
            VmError::FillRefused(v) => {
                write!(f, "a fill of fresh storage refused: {}", v.describe())
            }
            VmError::NotText => f.write_str(NOT_TEXT),
            VmError::ForeignEnvironment => f.write_str(
                "a block created by another process whose environment holds a mutable cell",
            ),
            VmError::ForeignReturn => {
                f.write_str("a block created by another process that contains a non-local return")
            }
            VmError::ReturnedStorage => f.write_str(
                "a block of another process in the storage of a returned allocation lease",
            ),
            VmError::ForgedClosure => {
                f.write_str("a closure over a block or a context the runtime did not make")
            }
        }
    }
}

impl std::error::Error for VmError {}

/// What [`VmError::NotText`] says.
pub(crate) const NOT_TEXT: &str =
    "completion rejected: a String or a Symbol holds UTF-8, and these bytes are none";

/// The Symbols settlement writes into a handle (`future_object::STATE`, `KIND`), resolved
/// once so that settlement allocates nothing (§27.6.8); `Oop::NULL` when the image lacks one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutcomeSymbols {
    /// `#pending`
    pub pending: Oop,
    /// `#completed`
    pub completed: Oop,
    /// `#failed`
    pub failed: Oop,
    /// `#cancelled`
    pub cancelled: Oop,
    /// `#future`
    pub future: Oop,
    /// `#task`
    pub task: Oop,
    /// `#succeeded` (the `VARIANT` of a succeeded `Outcome`, §9.8.2)
    pub succeeded: Oop,
    /// `#ready` (a `transfer_receiver` `STATE`, §4.18.4)
    pub ready: Oop,
    /// `#claimed`
    pub claimed: Oop,
    /// `#abandoned`
    pub abandoned: Oop,
}

impl OutcomeSymbols {
    const NAMES: [&'static str; 10] = [
        "pending",
        "completed",
        "failed",
        "cancelled",
        "future",
        "task",
        "succeeded",
        "ready",
        "claimed",
        "abandoned",
    ];

    fn slots(&mut self) -> [&mut Oop; 10] {
        [
            &mut self.pending,
            &mut self.completed,
            &mut self.failed,
            &mut self.cancelled,
            &mut self.future,
            &mut self.task,
            &mut self.succeeded,
            &mut self.ready,
            &mut self.claimed,
            &mut self.abandoned,
        ]
    }

    /// Whether every symbol is resolved.
    pub fn is_complete(&self) -> bool {
        [
            self.pending,
            self.completed,
            self.failed,
            self.cancelled,
            self.future,
            self.task,
            self.succeeded,
            self.ready,
            self.claimed,
            self.abandoned,
        ]
        .iter()
        .all(|s| !s.is_null())
    }

    /// The `STATE` symbol of a `transfer_receiver` for an endpoint state (ADR-011 C.2).
    pub fn endpoint_state(&self, state: mt_ledger::EndpointState) -> Oop {
        match state {
            mt_ledger::EndpointState::Pending => self.pending,
            mt_ledger::EndpointState::Ready => self.ready,
            mt_ledger::EndpointState::Claimed => self.claimed,
            mt_ledger::EndpointState::Abandoned => self.abandoned,
            mt_ledger::EndpointState::Failed => self.failed,
            mt_ledger::EndpointState::Cancelled => self.cancelled,
        }
    }

    /// The `STATE` symbol of an outcome kind.
    pub fn state(&self, kind: mt_ledger::OutcomeKind) -> Oop {
        match kind {
            mt_ledger::OutcomeKind::Pending => self.pending,
            mt_ledger::OutcomeKind::Succeeded => self.completed,
            mt_ledger::OutcomeKind::Failed => self.failed,
            mt_ledger::OutcomeKind::Cancelled => self.cancelled,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The most steps that a run with a limit on what it allocates takes before its stacks are looked at: as many as
/// the executors' longest quantum has (`mt_sched::DEFAULT_QUANTUM`). A step begins one activation at most, so this is how
/// many a recursion can be past its limit when it ends.
pub const LIMITED_STEPS: u64 = mt_sched::DEFAULT_QUANTUM as u64;

/// The bytes that the two stacks of a process may use, unless the heap's ceiling is lower: 1 GiB
/// ([`World::stack_bound`]).
pub const DEFAULT_STACK_BOUND: usize = 1 << 30;

/// The state every interpreter of a session shares (ADR-011 A.2): what a process must find
/// unchanged after migrating to another worker. Every field is behind a lock or an atomic; the
/// locks are taken on slow paths only (settlement, reflection) and never held across an
/// allocation.
pub struct World {
    /// The code-modification epoch (§28.3); bumped by method installation and removal, read at
    /// every method-cache probe.
    code_epoch: AtomicU64,
    /// The code epoch that the last change of a class's layout made (§28.3; slice WS-LY3), 0 before
    /// the first: an attempt that began under an older one runs no further instruction.
    layout_epoch: AtomicU64,
    /// The stops that transfers have taken to find out who holds something of their unit.
    pub(crate) transfer_stops: unit_members::TransferStops,
    /// The layout stress (a test build).
    #[cfg(feature = "reshape-stress")]
    stress: Arc<reshape_stress::Stress>,
    /// The image's methods, which size every worker's method cache (ADR-039 C.2; slice WS-M2):
    /// counted at the session's start, then by each installation of a new selector and each
    /// removal, inside their world stops. The methods of a class nothing reaches any more stay
    /// counted.
    methods: AtomicUsize,
    /// Whether an application build's load step runs (ADR-035 B.7, K.2; slice WS-MV1, the
    /// review's M1): the one extent in which the code-modification primitives change code for
    /// any caller without the change record their announcing methods make
    /// ([`Interpreter::set_load_step`], [`primitives::code_change_permitted`]).
    load_step: AtomicBool,
    /// The class indices of the kernel's code-modifying classes
    /// ([`primitives::CODE_MODIFYING_CLASSES`]), read from the globals at the first
    /// code-modification primitive of the run, before any program could rebind one of their names
    /// (the re-check of slice WS-MV1's review: the exemption goes by identity, not by name).
    code_modifying_indices: OnceLock<Vec<i64>>,
    /// The raw outcome of every settled host process by pid (`Run`). A host process
    /// (`Executor::admit`/`readmit`, `Process::hosted`) stays in its slot with its raw outcome
    /// for the host to read and re-arm; every other process — a child, whose handle carries its
    /// outcome — is forgotten at settlement, so a long run does not keep every finished process
    /// alive (ADR-011 A.2).
    outcomes: Mutex<HashMap<u64, Step>>,
    /// Settlements parked at a runtime-internal checkpoint (ADR-011 A.1, C.3), by pid; the
    /// executor that picks the process resumes them.
    pending_settlements: Mutex<HashMap<u64, executor::PendingSettlement>>,
    /// How many settlements are parked: the executor's every pick asks without the lock.
    pending_count: AtomicUsize,
    /// The appends to builders that several processes reach, each by the builder's hash
    /// ([`Interpreter::append_to`]).
    appends: [Mutex<()>; 16],
    /// The points at which a test holds the processes ([`held`]).
    #[cfg(debug_assertions)]
    held: held::Held,
    /// Exceptions reconstructed from failure descriptions (ADR-011 F.3): fresh identities
    /// without resumption authority, so `exceptionResume` on one signals
    /// `ProtectedSemanticsError` (F-34.3-185). Held weakly (WS-F3.6): a collection clears the
    /// entry of a reconstructed exception nothing else references, so a long run keeps only
    /// the ones still reachable. An oop-keyed set traced as a root kept every reconstruction
    /// of the session alive — with its signal context, the frames and receivers that reached,
    /// and their processes —, the M4 soak's growth with the structured operations' failures.
    non_resumable: IdentitySet,
    /// Exceptions reconstructed typed at a transaction's abort boundary (ADR-019 L.4–L.5): the
    /// kind [`NonResumable::Boundary`], whose `exceptionResume` signals `TransactionBoundaryError`
    /// (§18.3). Held weakly, as [`non_resumable`](Self::non_resumable) is. A `TransactionFailure`
    /// takes no entry: its class is of the boundary kind (`exceptionResume`), so the reservation
    /// every attempt's entry keeps is delivered without allocating.
    boundary_non_resumable: IdentitySet,
    /// The descriptors of the footprints of shared storages, whole or a range, held weakly and by the
    /// storage's manager: what the end of a manager has to find, since no list of its registrations is
    /// sure to be left (`retirement`).
    storage_descriptors: StorageDescriptors,
    /// The regions of the units that each result of `parallelCollectTransfer:` was handed over with (§11.9.3).
    handed_off: HandedOff,
    /// The shared storages, held weakly, for whose whole the tables keep a footprint
    /// (`AuthorityTables::keep_whole_storage`): of those with one manager and one identity hash one alone.
    whole_storages: IdentitySet,
    /// The governor `faultInject` installed for the running block.
    fault_scope: Mutex<Option<Arc<CountingGovernor>>>,
    /// The retirement batches of the session (ADR-018 G.3; [`retirement`]).
    pub(crate) retirement: retirement::RetirementState,
    /// The sequential lendings of the live collections and reductions (ADR-018 B.7; WS-F3.6), by
    /// operation: the validated request — whose coverage holds oops, traced here — the issuer's
    /// authority as admitted, and the one lease record every grant reuses.
    sequential: Mutex<HashMap<mt_core::ScopeIdx, primitives::SequentialLending>>,
    /// How many sequential lendings live: the check of every invocation's start asks without the
    /// lock.
    sequential_count: AtomicUsize,
    /// The session's attempt counter (ADR-019 A.1): every attempt of a transaction, a retry
    /// included, draws a fresh id from it, starting at `AttemptId::FIRST` (`TxLocked(0)` is the
    /// ordinary writer's pseudo-attempt). Drawn by WS-T1.1's entry and WS-T1.2's retry.
    next_attempt: Arc<mt_core::AttemptIds>,
    /// The speculation window (ADR-020 J.2; `--speculation-window N`): how many positions past a
    /// family's frontier may run ahead as candidates — position `q` is ready once `q ≤ frontier +
    /// window` —, [`DEFAULT_SPECULATION_WINDOW`] unless the session sets it before anything runs;
    /// 0 restores M6a's serial readiness. Read at every transactional admission since WS-F4.2.
    speculation_window: AtomicU32,
    /// The families of the live transaction-compatible operations (ADR-020 C.2; slice WS-F4.1),
    /// by operation: what a driver materialising a member reaches its family by, the family being
    /// its parent's (`Attempt::operation`). Not traced while the parent's record holds the family
    /// — a family is traced once, through its parent (M) —; a family whose parent's record went
    /// before its members settled (the owner's fatal end, D.6) is **orphaned** here and traced
    /// by the world until the operation's record is freed.
    families: Mutex<HashMap<mt_core::ScopeIdx, (Arc<mt_process::family::TxFamily>, bool)>>,
    /// How many families live: the lookups of a non-transactional operation's paths ask without
    /// the lock.
    family_count: AtomicUsize,
    /// The session's Level 0 switch (ADR-022 A.1, C.4; `--level0`, off by default): set by the
    /// session before anything runs (`manytalk`'s `Session::over_with`), never by the boot phase,
    /// and read once per quantum by `Interpreter::run_for`'s dispatch, which runs a logical process
    /// outside a transaction in the [`transactions::Level0`] mode while it is set.
    /// `RuntimeDiagnostics levelZeroMode` answers it (N.1). Slice M8.0: the mode is a skeleton, so
    /// under the switch every send runs inline as without it. Since slice M9.0 (ADR-028 A.2) the
    /// session's form as its byte ([`Level0Form`]: `Off`, `Restricted`, `Broad`), which
    /// [`World::level0_form`] reads and [`World::level0`] answers as "not `Off`".
    level0: AtomicU8,
    /// The bound of each process's two stacks in bytes ([`World::stack_bound`]).
    stack_bound: AtomicUsize,
    /// The session's counters of restricted Level 0 (ADR-022 N.1, N.3; [`level0::SessionCounters`]:
    /// one record per worker on its own cache line since slice WS-L1.1), what `RuntimeDiagnostics
    /// levelZero` answers summed.
    level0_counters: level0::SessionCounters,
    /// The session's JIT setting (ADR-036 B.1, B.9; slice WS-J1a; `--jit on|off`, `MANYTALK_JIT`,
    /// off until the session enables it — the parallel executor's default since slice WS-J5a):
    /// [`JIT_OFF`], [`JIT_ON`] or [`JIT_STRESS`] (on, with B.1's exit stress,
    /// `MANYTALK_JIT_STRESS=exit`). Set by the session before anything runs
    /// ([`World::enable_jit`]) and read once per quantum by `Interpreter::run_for`'s dispatch, one
    /// relaxed load beside [`World::level0`]'s.
    jit: AtomicU8,
    /// The session's code region (ADR-036 C.1) with its code table (A.3's P2; slice WS-J1b), made
    /// by [`World::enable_jit`]: every worker's [`mt_jit::Jit`] compiles into it and mirrors it.
    jit_region: OnceLock<Arc<mt_jit::Region>>,
    /// The code table's other half (ADR-036 B.2; slice WS-J1b): a runtime-protected object of
    /// format `Weak`, the method and the bytecodes of entry `k` at slots `2k` and `2k + 1`, `nil`
    /// where none, grown by doubling outside every attempt's chunks; `Oop::NULL` until the first
    /// entry. The world traces the object, not its slots, so the table holds its methods weakly,
    /// as the symbol table holds Symbols (ADR-023 D.3): an entry whose method died is cleared by
    /// the collection's weak pass and its space comes back at the region's next flush (A.4).
    /// Compiled code reads the pairs at its inline caches' hits (`Heap::jit_body`). The oop's raw
    /// word, read with one load at every entry into compiled code and after every helper call; an
    /// entry is recorded and the array replaced under the code table's lock alone
    /// (`mt_jit::Jit::find_or_add`, `mt_jit::Jit::with_table`), and a collection rewrites it in its
    /// stop.
    pub(crate) jit_methods: AtomicU64,
    /// The variables that code of this session goes to by name, since a changed class layout left no
    /// number for them (§28.3; [`renumbering`]).
    pub(crate) variable_lists: renumbering::VariableLists,
    /// The lessons of Level 0's predictor the workers share (ADR-028 J.4 item 3; slice WS-L2.3):
    /// consulted when a worker classifies a method and at each lesson, forgotten by the reset
    /// (R.1), which moves the generation every worker's predictor compares once per quantum under
    /// the flag (since slice WS-K82 the words are emptied only once every
    /// [`level0_predictor::LESSON_CLEAR_PERIOD`] resets).
    level0_lessons: level0_predictor::SharedLessons,
    /// The sizes of Level 0's predictor tables (slice WS-K82; the size audit's F3 to F5): from
    /// the image's methods at the session's start (`Interpreter::new`), the floor otherwise.
    level0_sizes: level0_predictor::Level0Sizes,
    /// The linked classes sorted by name, kept per code-modification epoch for
    /// `SystemDictionary >> allClasses` and `classNamed:` (slice WS-K76; [`class_order`]): class
    /// indices, no oop, under a lock never held across a safepoint.
    pub(crate) class_order: class_order::ClassOrderCache,
    /// The session's transaction totals (slice WS-E11; ADR-019 N as amended;
    /// [`transactions::TxSessionCounters`]: one record per worker on its own cache line), what
    /// `RuntimeDiagnostics transactions` answers summed. Last, and of a type without a niche, so
    /// that the layout places it after every word-aligned field the step and the send read: their
    /// offsets are as before it (the hot paths' listings identical, slice WS-E11's gate).
    tx_counters: transactions::TxSessionCounters,
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

/// Where [`Interpreter::install_in_round`] stands when its test-only observer is called (ADR-019
/// J.6): the order that makes a registration or a grant over a shared region visible to every
/// process at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundPhase {
    /// Before the round: the caller's caches flushed, nothing installed, the world running.
    Before,
    /// Inside the round, the world stopped: installed, every process the scheduler holds
    /// flushed.
    Inside,
    /// After the round's release, before the caller flushes its own caches again.
    After,
}

impl World {
    /// A fresh world over an image without a method: Level 0's predictor tables at their floor
    /// ([`level0_predictor::Level0Sizes::FLOOR`]).
    pub fn new() -> World {
        World::for_methods(0, Arc::default())
    }

    /// A fresh world over an image of `methods` methods, which `Interpreter::new` counts: Level
    /// 0's predictor tables have their sizes ([`level0_predictor::Level0Sizes::for_methods`];
    /// slice WS-K82), and the count goes on ([`image_methods`](Self::image_methods)).
    /// `attempts` is the counter that the session's authority tables read
    /// ([`SharedTables::attempts`]).
    pub(crate) fn for_methods(methods: usize, attempts: Arc<mt_core::AttemptIds>) -> World {
        let sizes = level0_predictor::Level0Sizes::for_methods(methods);
        let world = World {
            code_epoch: AtomicU64::new(0),
            layout_epoch: AtomicU64::new(0),
            transfer_stops: unit_members::TransferStops::default(),
            #[cfg(feature = "reshape-stress")]
            stress: Arc::new(reshape_stress::Stress::new()),
            methods: AtomicUsize::new(methods),
            load_step: AtomicBool::new(false),
            code_modifying_indices: OnceLock::new(),
            outcomes: Mutex::new(HashMap::new()),
            pending_settlements: Mutex::new(HashMap::new()),
            pending_count: AtomicUsize::new(0),
            appends: [const { Mutex::new(()) }; 16],
            #[cfg(debug_assertions)]
            held: held::Held::default(),
            non_resumable: IdentitySet::new(),
            boundary_non_resumable: IdentitySet::new(),
            storage_descriptors: StorageDescriptors::new(),
            handed_off: HandedOff::new(),
            whole_storages: IdentitySet::new(),
            fault_scope: Mutex::new(None),
            retirement: retirement::RetirementState::default(),
            sequential: Mutex::new(HashMap::new()),
            sequential_count: AtomicUsize::new(0),
            next_attempt: attempts,
            speculation_window: AtomicU32::new(DEFAULT_SPECULATION_WINDOW),
            families: Mutex::new(HashMap::new()),
            family_count: AtomicUsize::new(0),
            level0: AtomicU8::new(Level0Form::Off as u8),
            stack_bound: AtomicUsize::new(DEFAULT_STACK_BOUND),
            jit: AtomicU8::new(JIT_OFF),
            jit_region: OnceLock::new(),
            jit_methods: AtomicU64::new(Oop::NULL.raw()),
            level0_counters: level0::SessionCounters::default(),
            tx_counters: transactions::TxSessionCounters::default(),
            level0_lessons: level0_predictor::SharedLessons::with_entries(sizes.lessons),
            level0_sizes: sizes,
            class_order: class_order::ClassOrderCache::default(),
            variable_lists: renumbering::VariableLists::new(),
        };
        // Lazily initialised std locks are touched once here, never first inside a settlement.
        drop(lock(&world.outcomes));
        drop(lock(&world.pending_settlements));
        drop(lock(&world.fault_scope));
        drop(lock(&world.sequential));
        drop(lock(&world.families));
        world.class_order.touch();
        world
    }

    /// A fresh attempt id (ADR-019 A.1): one atomic increment of the session's counter, which
    /// starts at `AttemptId::FIRST`. `None` once `AttemptId::LIMIT`, the orec payload, is reached
    /// — after 2⁶⁰ attempts, which no session reaches; an entry then fails as an exhaustion.
    pub fn next_attempt_id(&self) -> Option<mt_core::AttemptId> {
        self.next_attempt.draw()
    }

    /// The session's speculation window (ADR-020 J.2): how many positions past a family's
    /// frontier may run ahead as candidates, [`DEFAULT_SPECULATION_WINDOW`] by default; 0 runs
    /// every member as the head, M6a's serial readiness. Read at every transactional admission
    /// (slice WS-F4.2).
    pub fn speculation_window(&self) -> u32 {
        self.speculation_window.load(Ordering::Relaxed)
    }

    /// Sets the speculation window (`--speculation-window N`, ADR-020 J.2), before anything runs.
    pub fn set_speculation_window(&self, window: u32) {
        self.speculation_window.store(window, Ordering::Relaxed);
    }

    /// Whether the session runs Level 0 in either form (ADR-022 A.1, C.4; `--level0`; since slice
    /// M9.0 also `--level0=broad`, ADR-028 A.2): one relaxed load, which `Interpreter::run_for`'s
    /// dispatch makes once per quantum for a logical process outside a transaction. The family
    /// window's speculation (`speculation_window`, §16.7) is another thing (A.5: the two
    /// vocabularies). The byte compared with `Off`'s, as the switch's bool was tested before
    /// slice M9.0: only a form's byte is ever stored ([`World::set_level0_form`]), so this is
    /// `level0_form().is_on()`.
    #[inline]
    pub fn level0(&self) -> bool {
        self.level0.load(Ordering::Relaxed) != Level0Form::Off as u8
    }

    /// The session's Level 0 form (ADR-028 A.2; slice M9.0): `Off` without the flag, `Restricted`
    /// under `--level0` (`--level0=restricted`), `Broad` under `--level0=broad`. One relaxed load;
    /// `RuntimeDiagnostics levelZeroMode` answers it.
    #[inline]
    pub fn level0_form(&self) -> Level0Form {
        Level0Form::from_u8(self.level0.load(Ordering::Relaxed))
    }

    /// Sets the restricted Level 0 switch (`--level0`, ADR-022 A.1), before anything runs: on is
    /// [`Level0Form::Restricted`], off [`Level0Form::Off`] — M8's setter, which its tests call;
    /// the session sets the form with [`World::set_level0_form`]; `manytalk build` sets neither.
    pub fn set_level0(&self, on: bool) {
        self.set_level0_form(if on {
            Level0Form::Restricted
        } else {
            Level0Form::Off
        });
    }

    /// The bytes that the two stacks of a process may use before a `ResourceExhausted` is signalled in it
    /// (ADR-003's amendment "the bound of a process's stacks").
    pub fn stack_bound(&self) -> usize {
        self.stack_bound.load(Ordering::Relaxed)
    }

    /// Sets [`stack_bound`](Self::stack_bound), before anything runs: the session's, the smaller of
    /// [`DEFAULT_STACK_BOUND`] and the heap's ceiling; a test's, a small one.
    pub fn set_stack_bound(&self, bytes: usize) {
        self.stack_bound.store(bytes, Ordering::Relaxed);
    }

    /// Sets the session's Level 0 form (`--level0`, `--level0=broad`; ADR-028 A.2, slice M9.0),
    /// before anything runs: the session's (`Session::over_with`).
    pub fn set_level0_form(&self, form: Level0Form) {
        self.level0.store(form as u8, Ordering::Relaxed);
    }

    /// Turns the JIT on for the session (ADR-036 B.1; `--jit on`, `MANYTALK_JIT=on`, the parallel
    /// executor's default since slice WS-J5a), with B.1's exit stress when `stress`, its code under
    /// `size` bytes at first (A.4; [`mt_jit::REGION_BYTES`] by default, `MANYTALK_JIT_CODE_BUDGET`'s
    /// fixed size), growing up to `limit` (slice WS-K80, D185: `--jit-code-limit`,
    /// [`mt_jit::DEFAULT_LIMIT`] by default; `size` where it does not grow), before anything runs: makes the session's code region, or answers why the system refused it (C.1:
    /// the session then runs interpreted, and the caller decides whether to give the one notice).
    /// The reference executor never compiles (B.8): its sessions do not call this, and a worker of
    /// one runs interpreted even so; nor, since slice WS-J5a's review, does a session under either
    /// Level 0 form (D.4 (b)).
    pub fn enable_jit(
        &self,
        stress: bool,
        size: usize,
        limit: usize,
    ) -> Result<(), mt_jit::Refused> {
        if self.jit_region.get().is_none() {
            let region = mt_jit::Region::growing(size, limit, stress)?;
            let _ = self.jit_region.set(region);
        }
        self.jit
            .store(if stress { JIT_STRESS } else { JIT_ON }, Ordering::Relaxed);
        Ok(())
    }

    /// Whether the JIT is on for the session (one relaxed load, B.9's one test per quantum).
    #[inline(always)]
    pub fn jit(&self) -> bool {
        self.jit.load(Ordering::Relaxed) != JIT_OFF
    }

    /// The session's JIT setting: [`JIT_OFF`], [`JIT_ON`] or [`JIT_STRESS`].
    pub fn jit_setting(&self) -> u8 {
        self.jit.load(Ordering::Relaxed)
    }

    /// The session's code region, once [`World::enable_jit`] made it.
    pub fn jit_region(&self) -> Option<&Arc<mt_jit::Region>> {
        self.jit_region.get()
    }

    /// The session's counters of restricted Level 0 (ADR-022 N.1, N.3; `RuntimeDiagnostics
    /// levelZero`): per worker, summed by [`level0::SessionCounters::snapshot`].
    pub fn level0_counters(&self) -> &level0::SessionCounters {
        &self.level0_counters
    }

    /// The image's methods now, as the class definitions, installations and removals count them
    /// (ADR-039 C.2; slice WS-M2): what [`level0_predictor::image_methods`] reads of the class
    /// table, which keeps the classes redefined or removed since.
    pub fn image_methods(&self) -> usize {
        self.methods.load(Ordering::Relaxed)
    }

    /// `added` methods were installed under selectors their class did not have, or came with a
    /// class's definition, the world stopped.
    pub(crate) fn methods_added(&self, added: usize) {
        self.methods.fetch_add(added, Ordering::Relaxed);
    }

    /// A method was removed, the world stopped.
    pub(crate) fn method_removed(&self) {
        let left = self.image_methods().saturating_sub(1);
        self.methods.store(left, Ordering::Relaxed);
    }

    /// The session's transaction totals (slice WS-E11; `RuntimeDiagnostics transactions`): per
    /// worker, summed by [`transactions::TxSessionCounters::snapshot`].
    pub fn tx_counters(&self) -> &transactions::TxSessionCounters {
        &self.tx_counters
    }

    /// The lessons of Level 0's predictor that the workers share, and the generation its reset
    /// moves (ADR-028 J.4 item 3, R.1; slice WS-L2.3; [`level0_predictor::SharedLessons`]).
    pub fn level0_lessons(&self) -> &level0_predictor::SharedLessons {
        &self.level0_lessons
    }

    /// The sizes of Level 0's predictor tables (slice WS-K82): each worker's records and site
    /// records, and the shared table's words.
    pub fn level0_sizes(&self) -> level0_predictor::Level0Sizes {
        self.level0_sizes
    }

    /// Starts Level 0's predictor afresh on every worker (ADR-028 R.1; slice WS-L2.3): the shared
    /// table's generation moved, which its words of earlier ones no longer answer to (since slice
    /// WS-K82 they are emptied once every [`level0_predictor::LESSON_CLEAR_PERIOD`] resets, so
    /// that the reset costs the same at every size), so that each worker forgets its records and
    /// its method cache's summary bytes at its next quantum under Level 0 — what
    /// `RuntimeDiagnostics resetLevelZeroPredictor` does, and what `manytalk test` does before
    /// each test's seed under either form of the flag. A diagnostic: candidacy is no part of the
    /// reference language (R.3). Answers the new generation.
    pub fn reset_level0_predictor(&self) -> u64 {
        self.level0_lessons.forget()
    }

    /// Records the sequential lending of operation `scope` (ADR-018 B.7), admitted with it.
    pub(crate) fn lend_sequentially(
        &self,
        scope: mt_core::ScopeIdx,
        lending: primitives::SequentialLending,
    ) {
        if lock(&self.sequential).insert(scope, lending).is_none() {
            self.sequential_count.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Whether operation `scope` lends sequentially: one atomic load while nothing does.
    pub(crate) fn lends_sequentially(&self, scope: mt_core::ScopeIdx) -> bool {
        self.sequential_count.load(Ordering::Acquire) > 0
            && lock(&self.sequential).contains_key(&scope)
    }

    /// Runs `f` on the sequential lending of operation `scope`, if any, under its lock (no
    /// allocation of heap objects inside: a collection traces the lendings under it).
    pub(crate) fn with_sequential<R>(
        &self,
        scope: mt_core::ScopeIdx,
        f: impl FnOnce(&mut primitives::SequentialLending) -> R,
    ) -> Option<R> {
        if self.sequential_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        lock(&self.sequential).get_mut(&scope).map(f)
    }

    /// Takes the sequential lending of operation `scope` at its end (B.7: the active grant
    /// returns, the record is freed by the caller).
    pub(crate) fn take_sequential(
        &self,
        scope: mt_core::ScopeIdx,
    ) -> Option<primitives::SequentialLending> {
        if self.sequential_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        let taken = lock(&self.sequential).remove(&scope);
        if taken.is_some() {
            self.sequential_count.fetch_sub(1, Ordering::AcqRel);
        }
        taken
    }

    /// Records the family of the transaction-compatible operation `scope` at its admission
    /// (ADR-020 H.2; slice WS-F4.1).
    pub(crate) fn insert_family(
        &self,
        scope: mt_core::ScopeIdx,
        family: Arc<mt_process::family::TxFamily>,
    ) {
        if lock(&self.families)
            .insert(scope, (family, false))
            .is_none()
        {
            self.family_count.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// The family of operation `scope`, if it is a live transaction-compatible one: one atomic
    /// load while no family lives.
    pub(crate) fn family(
        &self,
        scope: mt_core::ScopeIdx,
    ) -> Option<Arc<mt_process::family::TxFamily>> {
        if self.family_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        lock(&self.families)
            .get(&scope)
            .map(|(family, _)| Arc::clone(family))
    }

    /// Forgets the family of operation `scope` at its fold or its abandonment (ADR-020 C.6, E.3).
    pub(crate) fn remove_family(
        &self,
        scope: mt_core::ScopeIdx,
    ) -> Option<Arc<mt_process::family::TxFamily>> {
        if self.family_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        let taken = lock(&self.families)
            .remove(&scope)
            .map(|(family, _)| family);
        if taken.is_some() {
            self.family_count.fetch_sub(1, Ordering::AcqRel);
        }
        taken
    }

    /// Orphans the family of operation `scope` (ADR-020 M; slice WS-F4.1): its parent's record
    /// goes before its members have settled — the owner's fatal end, D.6 —, so the world traces
    /// it from now on, until [`remove_family`](Self::remove_family).
    pub(crate) fn orphan_family(&self, scope: mt_core::ScopeIdx) {
        if let Some((_, orphaned)) = lock(&self.families).get_mut(&scope) {
            *orphaned = true;
        }
    }

    /// Stashes the settlement of `pid` held at a checkpoint (ADR-011 C.3).
    pub(crate) fn stash_settlement(&self, pid: u64, pending: executor::PendingSettlement) {
        if lock(&self.pending_settlements)
            .insert(pid, pending)
            .is_none()
        {
            self.pending_count.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Takes the stashed settlement of `pid`, if any: one atomic load while none is parked.
    pub(crate) fn take_settlement(&self, pid: u64) -> Option<executor::PendingSettlement> {
        if self.pending_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        let taken = lock(&self.pending_settlements).remove(&pid);
        if taken.is_some() {
            self.pending_count.fetch_sub(1, Ordering::AcqRel);
        }
        taken
    }

    /// Hands `see` what the world keeps for somebody (§4.12.4, "Runtime records"): the outcomes of evaluations,
    /// settlements under way, and the operands of collections that lend one element after the other. The
    /// families are tentative, and the tables are the runtime's own. The world is stopped.
    pub(crate) fn held(&self, see: &mut dyn FnMut(Held)) {
        let mut any = |oop: &mut Oop| see(Held::Any(*oop));
        for step in lock(&self.outcomes).values_mut() {
            executor::trace_raw(step, &mut any);
        }
        for pending in lock(&self.pending_settlements).values_mut() {
            pending.trace(&mut any);
        }
        for lending in lock(&self.sequential).values_mut() {
            lending.request.trace(&mut any);
        }
    }

    /// Visits every oop the world holds (run while the world is stopped), the same locations in
    /// the same order in every visit: nothing the world holds is keyed by oops since slice WS-PF6
    /// took the table of resized objects away (D205; a resized object carries its logical length),
    /// so no visit rebuilds anything (ADR-034 A.5).
    pub fn trace(&self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for step in lock(&self.outcomes).values_mut() {
            executor::trace_raw(step, visitor);
        }
        for pending in lock(&self.pending_settlements).values_mut() {
            pending.trace(visitor);
        }
        for lending in lock(&self.sequential).values_mut() {
            lending.request.trace(visitor);
        }
        // ADR-020 M: an orphaned family only — every other is traced through its parent's record.
        for (family, orphaned) in lock(&self.families).values() {
            if *orphaned {
                family.trace(visitor);
            }
        }
        // The weak tables themselves, not their entries (`WeakTable`), the code table's methods
        // among them (ADR-036 B.2; slice WS-J1b).
        self.non_resumable.trace(visitor);
        self.boundary_non_resumable.trace(visitor);
        self.storage_descriptors.trace(visitor);
        self.handed_off.trace(visitor);
        self.whole_storages.trace(visitor);
        let mut methods = Oop::from_raw(self.jit_methods.load(Ordering::Acquire));
        if !methods.is_null() {
            visitor(&mut methods);
            self.jit_methods.store(methods.raw(), Ordering::Release);
        }
    }
}

/// The interpreter of one worker: the authority tables, the pluggable semantics
/// ([`ValueSemantics`], [`BigIntegerOps`], [`Host`]), the cached special objects, the method
/// cache, and the shared [`Scheduler`] and [`Ledger`] handles. One interpreter steps any
/// number of processes, one at a time.
pub struct Interpreter {
    /// The ownership tables (ADR-002), shared by every worker of the session.
    pub authority: Arc<SharedTables>,
    /// The scheduler (ADR-011 A.1); shared with the executor and the other workers.
    pub sched: Arc<Scheduler>,
    /// The admission ledger (ADR-011 C.3).
    pub ledger: Arc<Ledger>,
    /// The state shared by every interpreter of the session (ADR-011 A.2).
    pub world: Arc<World>,
    /// The object memory, for the steps that write runtime-protected words without a worker's
    /// handle: a lease's return restores a shared storage's marks inside a settlement (ADR-018
    /// B.5, B.6), which receives no heap. Never used to allocate.
    pub(crate) shared_heap: Arc<mt_heap::SharedHeap>,
    /// The Symbols settlement writes.
    pub(crate) outcome_symbols: OutcomeSymbols,
    /// The Symbols and selectors of the actor machinery (ADR-017; `actors`).
    pub(crate) actor_symbols: actors::ActorSymbols,
    /// The trusted failure encoder settlement runs at result assembly (ADR-011 F.2), installed
    /// by `mt_facilities::install`; without one a failed child's `OUTCOME` carries the
    /// exception's class object (the slice-1 stand-in).
    pub(crate) failure_encoder: Option<executor::FailureEncoder>,
    /// The transaction hooks (ADR-019 A.6, L): the reporting reservation, the export at the
    /// abort boundary and the reconstruction after the rollback, installed by `mt_tx::install`
    /// as the encoder is by `mt_facilities::install` (the bodies live above this crate). The
    /// entry calls the reservation, the abort boundary the export and the reconstruction; without
    /// hooks `atomicRun` fails into its method body.
    pub(crate) tx_hooks: Option<transactions::TxHooks>,
    /// The wait of a retry that a waiting access inside an attempt asked for (ADR-019 I.3,
    /// `RetryWait::Grants`; [`transactions::RetryWaitHook`]): WS-A9's in-attempt form installs
    /// it with [`set_retry_wait`](Self::set_retry_wait) (`mt_facilities::install`, slice
    /// WS-A9.2b); without one such a retry waits for nothing beyond its backoff (B.9). Siblings
    /// created afterwards share it.
    pub(crate) retry_wait: Option<transactions::RetryWaitHook>,
    /// Set while a settlement runs: `alloc` asserts against it in debug builds.
    pub(crate) settling: bool,
    pub(crate) registry: PrimitiveRegistry,
    pub(crate) values: Box<dyn ValueSemantics + Send>,
    pub(crate) bigints: Box<dyn BigIntegerOps + Send>,
    pub(crate) host: Box<dyn Host + Send>,
    pub(crate) worker: WorkerId,
    pub(crate) nil: Oop,
    pub(crate) true_object: Oop,
    pub(crate) false_object: Oop,
    pub(crate) special: Oop,
    pub(crate) selectors: KnownSelectors,
    /// Classes that have no `basicAt:` or `basicAt:put:` of their own (slice WS-SP1).
    pub(crate) plain_elements: primitives::objects::PlainElements,
    pub(crate) well_known: Vec<Option<ClassIndex>>,
    /// Temporaries holder: oops a runtime operation must keep alive across an allocation.
    pub(crate) scratch: Vec<Oop>,
    /// Oops an embedder keeps alive across runs (its handles), traced with the interpreter.
    pinned: Vec<Oop>,
    /// The values of the failure export under way ([`Interpreter::exported`]), traced likewise.
    exported: ExportedValues,
    /// The decisions about the units of the transfer that is being accepted ([`unit_members`]), traced likewise.
    unit_walks: Vec<unit_members::UnitWalk>,
    /// Where the objects of the region lie that was asked for last ([`Interpreter::note_allocation`]), if that is
    /// known, and the region's number.
    pub(crate) stretches: std::cell::RefCell<Option<Arc<mt_heap::Stretches>>>,
    pub(crate) stretches_of: std::cell::Cell<u64>,
    /// How many units went because everything in their region could ([`unit_region`]).
    unit_looks: u64,
    /// How many walks through the heap have found the objects of regions again (`unit_members::everybody`).
    unit_finds: u64,
    /// Whether the last unit was judged by what everybody holds.
    #[cfg(feature = "heap-verify")]
    everybody_decided: bool,
    /// Processes a host holds outside the scheduler (tests stepping a process themselves);
    /// traced as roots so their stacks survive collections triggered by the running process.
    parked: Vec<Process>,
    /// The class indices of the privileged value classes (`mt_values::KnownClasses`), for the
    /// numeric primitives; `None` when the image lacks one of them.
    pub(crate) known: Option<KnownClasses>,
    pub(crate) cache: send::Cache,
    /// The places of the bytecodes objects this worker ran last (slice WS-T0; `fetch`): the
    /// step's fetch, located once per activation. No root: its oops are keys, and a round of the
    /// handshake invalidates every place.
    pub(crate) code_places: fetch::CodePlaces,
    /// This worker's JIT (ADR-036; slices WS-J1a, WS-J1b): its mirror of the session's code
    /// table, its inline caches and continuations, made at its first `Plain` quantum with the
    /// session's JIT on; taken out while compiled code runs. It holds no oop: the table's methods
    /// are the world's (`World::jit_methods`).
    pub(crate) jit: Option<Box<mt_jit::Jit>>,
    /// Whether this worker made its JIT, or runs no compiled code although the session's JIT is on
    /// (a worker of the reference executor, ADR-036 B.8): no JIT is made (again) — not for a run
    /// nested in a helper call either, while the JIT is taken out.
    pub(crate) jit_made: bool,
    /// A seeded failure of the tests (slice WS-J3b1; debug builds alone): the turn of
    /// `run_jit::<InAttempt>` looks the top frame's code up in the `Plain` mode, which the entry's
    /// assertion of the code's mode must catch ([`Interpreter::jit_seed_plain_in_attempt`]).
    #[cfg(debug_assertions)]
    pub(crate) jit_seed_plain_in_attempt: bool,
    /// The operation cache, entry selectors and spare native processes of the per-invocation
    /// path (ADR-018 G.4; WS-A7, `invocations`): emptied at every collection, like `cache`.
    pub(crate) operations: invocations::OperationCache,
    /// The last positions `String >> at:` read in the characters of completed Strings that are
    /// not of the ASCII kind (slice WS-K54; `primitives::text`): emptied at every collection,
    /// like `cache`.
    pub(crate) char_positions: primitives::CharPositions,
    pub(crate) yield_requested: bool,
    /// Whether the last quantum ended because its budget was spent, set there: `Step::Yield` alone does not
    /// tell that from a yield that the process or the runtime asked for (`Interpreter::poll_stacks`).
    pub(crate) budget_spent: bool,
    /// Set by `exec`'s `chain_barrier` when the chain closed before the instruction (ADR-028 B.5):
    /// `step`'s `Exec::Control` arm then restores `pc` and the step count (`M::CHAIN` only).
    pub(crate) level0_chain_switch: bool,
    /// Whether the operation this interpreter is re-executing for a process registered in a
    /// pending count has to be issued again (ADR-020 I.5 and its amendment on the end of a
    /// registration; slice WS-A10.1): cleared before the re-executed bytecode or primitive runs,
    /// set when it registers anew for a transaction-local grant and when a primitive finds that
    /// the grant it met has returned meanwhile (`local_grants`). Left clear, the operation had its
    /// verdict, and the registration goes.
    pub(crate) pending_renewed: bool,
    /// The sends of primitives that run within one another on this worker's stack now
    /// ([`send`](Self::send)).
    pub(crate) nested_sends: u32,
    /// Whether the primitive the `Level0Chain` mode runs now met a barrier of broader Level 0's
    /// chain inside its function (ADR-028 B.5, I.1; slice WS-L2.1): a refusal meant for a
    /// transaction (`AccessFault::TransactionEffect`), a read that could no longer be made
    /// consistent (`Conflict`), a transaction-local grant or a retry, which outside a transaction
    /// must not reach the program. Set by `primitives::fault` and the retry entries instead of
    /// raising or retrying, with the receiver and arguments left in place; the chain mode's send
    /// takes it after the function returns and resolves the chain, the send then issued again in
    /// the `Level0` mode. Never set outside a chain primitive's call (`level0_chain_call`).
    pub(crate) level0_chain_fault: bool,
    /// Whether a primitive's function runs for the `Level0Chain` mode's send right now (slice
    /// WS-L2.1): what lets [`level0_chain_fault`](Self::level0_chain_fault) be set; saved and
    /// restored around a nested send's primitive.
    pub(crate) level0_chain_call: bool,
    /// This worker's predictor of restricted Level 0 (ADR-022 H.2, B.1; slice WS-L1.1): the
    /// static summaries and the histories of the methods its continuations considered, allocated
    /// at the first consideration; `None` while the worker ran no `Level0` send. No oop.
    pub(crate) level0: Option<Box<level0::Predictor>>,
    /// This worker's per-method counts of restricted Level 0 in the measuring build
    /// (`level0-stats`; slice WS-L1.5, [`level0_stats`]), registered for the report at its first
    /// event. No oop.
    #[cfg(feature = "level0-stats")]
    pub(crate) level0_stats: level0_stats::Local,
    /// Whether this interpreter's trace covers the shared state — the authority tables, the
    /// scheduler's processes, the ledger's records and the [`World`] — besides its own roots:
    /// true for the interpreter a host creates, false for the siblings of the other workers, so
    /// that a collection visits every shared location exactly once (the first interpreter is a
    /// root of every collection: its worker is the host's, which parks or idles with it lent).
    traces_shared: bool,
    /// The kernel's classes that the runtime knows by name, as the session found them.
    kernel_classes: kernel_classes::KernelClasses,
}

impl Interpreter {
    /// An interpreter over the image rooted at `heap.image_root()` (the special-objects array,
    /// `mt_core::layout::special_objects`), with the stub semantics and a [`NullHost`]. Its world
    /// sizes Level 0's predictor tables from the image's methods (slice WS-K82), and its method
    /// cache likewise (slice WS-M2).
    pub fn new(heap: &Heap) -> Interpreter {
        Interpreter::with_services(
            heap,
            Box::new(StubValues),
            Box::new(StubBigIntegers),
            Box::new(NullHost::default()),
        )
    }

    /// An interpreter with explicit value semantics, big-integer arithmetic and host. Its world
    /// sizes Level 0's predictor tables from the image's methods at this point — the session's
    /// start — (slice WS-K82; the size audit's F3 to F5), and so is its method cache, until
    /// [`set_method_cache_sets`](Self::set_method_cache_sets) (ADR-039 C.2, I): the same image, the
    /// same sizes.
    pub fn with_services(
        heap: &Heap,
        values: Box<dyn ValueSemantics + Send>,
        bigints: Box<dyn BigIntegerOps + Send>,
        host: Box<dyn Host + Send>,
    ) -> Interpreter {
        let methods = level0_predictor::image_methods(heap);
        let authority = Arc::new(SharedTables::new());
        let attempts = authority.attempts();
        let mut interp = Interpreter::over(
            heap,
            authority,
            Arc::new(Scheduler::new(Mode::Reference { seed: 1 })),
            Arc::new(Ledger::new(Capacities::default())),
            Arc::new(World::for_methods(methods, attempts)),
            PrimitiveRegistry::default(),
            None,
            None,
            send::Cache::for_methods(methods),
            values,
            bigints,
            host,
        );
        interp.kernel_classes = kernel_classes::KernelClasses::resolve(&interp, heap);
        interp.protect_kernel_classes(heap);
        // The class table of the boundary engine (ADR-011 D.2, C.5): the well-known classes plus
        // the owner-bound `RegionControl`, the plan class `CapturePlan` and `FootprintDescriptor`,
        // which are not well known (a refused store of a plan under a lease says what to do
        // instead; WS-C5).
        let mut kinds = mt_authority::BoundaryKinds::from_well_known(&|position| {
            interp.well_known_class(position)
        });
        if let Some(control) = interp.global_class(heap, "RegionControl") {
            kinds.add_owner_bound(control);
        }
        if let Some(plan) = interp.global_class(heap, "CapturePlan") {
            kinds.add_plan_element(plan);
        }
        if let Some(descriptor) = interp.global_class(heap, "FootprintDescriptor") {
            kinds.set_descriptor(descriptor);
        }
        if let Some(argument) =
            interp.global_class(heap, placeholders::global_names::TRANSFER_ARGUMENT)
        {
            kinds.set_transfer_argument(argument);
        }
        interp.authority.set_boundary_kinds(kinds);
        interp.traces_shared = true;
        interp
    }

    /// The interpreter of another worker over the same world as `self` (ADR-011 A.2): the same
    /// authority tables, scheduler, ledger, shared state, primitive registry and failure
    /// encoder; its own method cache of `self`'s size, scratch holder, pinned roots and cached
    /// special oops, re-read from `heap` (the other worker's handle over the same shared heap). `values`,
    /// `bigints` and `host` are the other worker's own instances over the session's shared
    /// services.
    pub fn sibling(
        &self,
        heap: &Heap,
        values: Box<dyn ValueSemantics + Send>,
        bigints: Box<dyn BigIntegerOps + Send>,
        host: Box<dyn Host + Send>,
    ) -> Interpreter {
        let mut sibling = Interpreter::over(
            heap,
            Arc::clone(&self.authority),
            Arc::clone(&self.sched),
            Arc::clone(&self.ledger),
            Arc::clone(&self.world),
            self.registry.clone(),
            self.failure_encoder,
            self.tx_hooks,
            self.cache.sibling(),
            values,
            bigints,
            host,
        );
        sibling.retry_wait = self.retry_wait;
        sibling.kernel_classes = self.kernel_classes;
        sibling
    }

    #[allow(clippy::too_many_arguments)]
    fn over(
        heap: &Heap,
        authority: Arc<SharedTables>,
        sched: Arc<Scheduler>,
        ledger: Arc<Ledger>,
        world: Arc<World>,
        registry: PrimitiveRegistry,
        failure_encoder: Option<executor::FailureEncoder>,
        tx_hooks: Option<transactions::TxHooks>,
        cache: send::Cache,
        values: Box<dyn ValueSemantics + Send>,
        bigints: Box<dyn BigIntegerOps + Send>,
        host: Box<dyn Host + Send>,
    ) -> Interpreter {
        let special = heap.image_root();
        let t = mt_authority::Trusted::primitive();
        let slot =
            |i: usize| mt_authority::read_slot_trusted(heap, special, i, t).unwrap_or(Oop::NULL);
        let mut interp = Interpreter {
            authority,
            sched,
            ledger,
            world,
            shared_heap: Arc::clone(heap.shared()),
            outcome_symbols: OutcomeSymbols::default(),
            actor_symbols: actors::ActorSymbols::default(),
            failure_encoder,
            tx_hooks,
            retry_wait: None,
            settling: false,
            registry,
            values,
            bigints,
            host,
            worker: heap.worker(),
            nil: heap.nil(),
            true_object: slot(special_objects::TRUE),
            false_object: slot(special_objects::FALSE),
            special,
            selectors: KnownSelectors::default(),
            plain_elements: Default::default(),
            well_known: Vec::new(),
            scratch: Vec::new(),
            pinned: Vec::new(),
            exported: ExportedValues::default(),
            unit_walks: Vec::new(),
            stretches: std::cell::RefCell::new(None),
            stretches_of: std::cell::Cell::new(u64::MAX),
            unit_looks: 0,
            unit_finds: 0,
            #[cfg(feature = "heap-verify")]
            everybody_decided: false,
            parked: Vec::new(),
            known: None,
            cache,
            code_places: fetch::CodePlaces::new(),
            jit: None,
            jit_made: false,
            #[cfg(debug_assertions)]
            jit_seed_plain_in_attempt: false,
            operations: invocations::OperationCache::default(),
            char_positions: primitives::CharPositions::default(),
            yield_requested: false,
            budget_spent: false,
            level0_chain_switch: false,
            pending_renewed: false,
            nested_sends: 0,
            level0_chain_fault: false,
            level0_chain_call: false,
            level0: None,
            #[cfg(feature = "level0-stats")]
            level0_stats: level0_stats::Local::default(),
            traces_shared: false,
            kernel_classes: kernel_classes::KernelClasses::NONE,
        };
        interp.selectors = KnownSelectors::resolve(heap, &interp);
        interp.well_known = runtime::resolve_well_known(heap, &interp);
        interp.known = runtime::known_classes(heap, &interp);
        interp.resolve_outcome_symbols(heap);
        let mut actor_symbols = interp.actor_symbols;
        actor_symbols.resolve(heap, &interp);
        interp.actor_symbols = actor_symbols;
        // ADR-031 I.2 (measuring build `gc-census`): the census classifies a subdivision tag by
        // these tables, without waiting for their lock, and, since slice WS-P8.0c, an object's
        // class by the image's well-known `Context` and `BlockClosure` (H row 4).
        #[cfg(feature = "gc-census")]
        {
            let tables = Arc::clone(&interp.authority);
            mt_heap::gc_census::set_classifier(move |tag| {
                tables.census_tag_domain(mt_core::Tag(tag))
            });
            use mt_core::layout::well_known_classes as wk;
            mt_heap::gc_census::set_classes(
                interp
                    .well_known_class(wk::VARIABLE_ENVIRONMENT)
                    .map(mt_core::ClassIndex::get),
                interp
                    .well_known_class(wk::BLOCK_CLOSURE)
                    .map(mt_core::ClassIndex::get),
            );
        }
        interp
    }

    /// Looks the outcome symbols up in the symbol table (missing ones stay null until
    /// [`ensure_outcome_symbols`](Self::ensure_outcome_symbols) interns them).
    fn resolve_outcome_symbols(&mut self, heap: &Heap) {
        let mut symbols = self.outcome_symbols;
        for (slot, name) in symbols.slots().into_iter().zip(OutcomeSymbols::NAMES) {
            if slot.is_null() {
                *slot = runtime::find_symbol(heap, self, name).unwrap_or(Oop::NULL);
            }
        }
        self.outcome_symbols = symbols;
    }

    /// Interns the outcome symbols the image lacks (allocates in `process`'s context; called
    /// before an acceptance so that settlement finds them without allocating).
    pub fn ensure_outcome_symbols(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<(), VmError> {
        if self.outcome_symbols.is_complete()
            || self
                .well_known_class(mt_core::layout::well_known_classes::SYMBOL)
                .is_none()
        {
            return Ok(());
        }
        for (i, name) in OutcomeSymbols::NAMES.iter().enumerate() {
            if self.outcome_symbols.slots()[i].is_null() {
                let symbol = self.intern(heap, process, name.as_bytes())?;
                *self.outcome_symbols.slots()[i] = symbol;
            }
        }
        Ok(())
    }

    /// The outcome symbols.
    pub fn outcome_symbols(&self) -> OutcomeSymbols {
        self.outcome_symbols
    }

    /// Installs the failure encoder settlement runs at result assembly (ADR-011 F.2); see
    /// [`executor::FailureEncoder`].
    pub fn set_failure_encoder(&mut self, encoder: executor::FailureEncoder) {
        self.failure_encoder = Some(encoder);
    }

    /// Installs the transaction hooks (ADR-019 A.6, L; `mt_tx::install`); see
    /// [`transactions::TxHooks`]. Siblings created afterwards share them.
    pub fn set_tx_hooks(&mut self, hooks: transactions::TxHooks) {
        self.tx_hooks = Some(hooks);
    }

    /// The installed transaction hooks, if any.
    pub fn tx_hooks(&self) -> Option<transactions::TxHooks> {
        self.tx_hooks
    }

    /// Installs the wait of a retry at its retry point for `RetryWait::Grants` (ADR-019 I.3, B.6
    /// step 3; [`transactions::RetryWaitHook`]), as WS-A9's in-attempt form of the waiting forms
    /// needs it. Siblings created afterwards share it.
    pub fn set_retry_wait(&mut self, hook: transactions::RetryWaitHook) {
        self.retry_wait = Some(hook);
    }

    /// Shares another scheduler (the CLI's, configured from its flags).
    pub fn set_scheduler(&mut self, sched: Arc<Scheduler>) {
        self.sched = sched;
    }

    /// Shares another ledger (capacities from the CLI's flags).
    pub fn set_ledger(&mut self, ledger: Arc<Ledger>) {
        self.ledger = ledger;
    }

    /// Installs the primitive registry the methods resolve against (`manytalk` assembles it
    /// from this crate's table and the facilities'); the method cache is emptied.
    pub fn set_registry(&mut self, registry: PrimitiveRegistry) {
        self.registry = registry;
        self.cache.clear();
    }

    /// The primitive registry.
    pub fn registry(&self) -> &PrimitiveRegistry {
        &self.registry
    }

    /// The raw outcome of the settled process `pid`, if it settled under an executor.
    pub fn outcome_of(&self, pid: u64) -> Option<Step> {
        lock(&self.world.outcomes).get(&pid).copied()
    }

    /// The host (transcript sink and services).
    pub fn host(&self) -> &dyn Host {
        self.host.as_ref()
    }

    /// The host, mutably (tests read what was written to the transcript).
    pub fn host_mut(&mut self) -> &mut dyn Host {
        self.host.as_mut()
    }

    /// Replaces the host.
    pub fn set_host(&mut self, host: Box<dyn Host + Send>) {
        self.host = host;
    }

    /// Replaces the value semantics (integration with `mt-values`).
    pub fn set_value_semantics(&mut self, values: Box<dyn ValueSemantics + Send>) {
        self.values = values;
    }

    /// Replaces the big-integer arithmetic (integration with `mt-values`).
    pub fn set_big_integers(&mut self, bigints: Box<dyn BigIntegerOps + Send>) {
        self.bigints = bigints;
    }

    /// `nil`.
    pub fn nil(&self) -> Oop {
        self.nil
    }

    /// `true`.
    pub fn true_object(&self) -> Oop {
        self.true_object
    }

    /// `false`.
    pub fn false_object(&self) -> Oop {
        self.false_object
    }

    /// The Smalltalk boolean for `b`.
    pub fn boolean(&self, b: bool) -> Oop {
        if b {
            self.true_object
        } else {
            self.false_object
        }
    }

    /// Creates a process with a fresh process-owned region (§4.3) and its runtime-protected
    /// `Process` object (ADR-018 G.2), without any activation. [`Interpreter::spawn`] adds the
    /// entry activation. A host's process: the 48-bit pid space spent (ADR-018 A.1) or the tag
    /// budget spent (G.3) is `VmError::AdmissionExhausted`.
    pub fn new_process(&mut self, heap: &mut Heap) -> Result<Process, VmError> {
        self.new_process_rooted(heap, None)
    }

    /// [`new_process`](Self::new_process) with `creator` kept alive across the allocation of
    /// the child's `Process` object (`childCreate` runs in the creator, whose stack holds the
    /// template and the handles).
    pub fn new_process_rooted(
        &mut self,
        heap: &mut Heap,
        creator: Option<&mut Process>,
    ) -> Result<Process, VmError> {
        let pid = self.sched.next_pid().ok_or(VmError::AdmissionExhausted)?;
        // A host's process has its region from the start (only children create theirs lazily,
        // ADR-018 G.3); a spent tag budget refuses it before any effect.
        let (region, _) = self
            .authority
            .try_create_region(mt_authority::Domain::Process(pid))
            .map_err(|_| VmError::AdmissionExhausted)?;
        self.new_process_in(heap, region, pid, creator)
    }

    /// **Privileged boot machinery for hosts.** A process whose home and default allocation
    /// domain is the image-shared region: everything it allocates carries
    /// `IMAGE_SHARED_TAG` and is reachable from every process (ADR-002 dispatch step 3). The
    /// host uses it once, at start-up, to send `initialize` to the `#globals` instances
    /// (`Transcript`, `Processor`, `Smalltalk`), whose state must not belong to the booting
    /// process. Application code never runs in such a process; the ownership primitives refuse
    /// it (the shared region has no owning process).
    pub fn new_shared_process(&mut self, heap: &mut Heap) -> Result<Process, VmError> {
        let region = self.authority.shared_region();
        let pid = self.sched.next_pid().ok_or(VmError::AdmissionExhausted)?;
        self.new_process_in(heap, region, pid, None)
    }

    fn new_process_in(
        &mut self,
        heap: &mut Heap,
        region: mt_authority::RegionId,
        pid: u64,
        creator: Option<&mut Process>,
    ) -> Result<Process, VmError> {
        let tag = self.authority.root_tag(region);
        let ctx =
            mt_authority::AuthorityContext::new(pid, region, mt_authority::SubdivisionId(tag.0));
        let mut process = Process::new(pid, Oop::NULL, ctx);
        // A created process's work is its creator's (slice WS-K77; `Process::origin`).
        if let Some(creator) = creator.as_deref() {
            process.origin = creator.origin;
        }
        if let Some(class) = self.well_known_class(mt_core::layout::well_known_classes::PROCESS) {
            // Runtime-protected, as every `Process` object (ADR-018 G.2, Companion §2.1).
            let request =
                mt_heap::AllocRequest::pointers(class, mt_core::layout::process_object::SLOT_COUNT)
                    .with_tag(mt_core::Tag::RUNTIME);
            let object = match creator {
                Some(creator) => {
                    let mut roots: [&mut dyn Roots; 2] = [creator, &mut process];
                    self.alloc_rooted(heap, &mut roots, request)?
                }
                None => self.alloc(heap, &mut process, request)?,
            };
            runtime::rt_set_slot(
                heap,
                object,
                mt_core::layout::process_object::PID,
                Oop::small_integer(mt_core::Pid(pid).as_small()).expect("pid fits"),
            )?;
            process.object = object;
        }
        Ok(process)
    }

    /// Re-arms an idle process (finished, terminated or never started) with the activation of
    /// `method` (a `CompiledMethod` taking `args.len()` arguments, typically a compiled doit)
    /// on `receiver`; the method's primitive, if any, is not run. The process keeps its
    /// identity, region, authority, dynamic bindings and process-local state, so a host can
    /// evaluate several expressions in one process and inspect their results there.
    pub fn continue_with(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        receiver: Oop,
        method: Oop,
        args: &[Oop],
    ) -> Result<(), VmError> {
        process.drop_all_frames();
        process.state = mt_process::ProcessState::Runnable;
        process.stack.push(receiver);
        process.stack.extend_from_slice(args);
        send::activate_method(
            self,
            heap,
            process,
            method,
            args.len(),
            mt_process::Marker::None,
        )
    }

    /// Creates a process whose entry activation runs `method` (a `CompiledMethod` taking
    /// `args.len()` arguments) on `receiver`; the process result is the method's return value.
    pub fn spawn(
        &mut self,
        heap: &mut Heap,
        receiver: Oop,
        method: Oop,
        args: &[Oop],
    ) -> Result<Process, VmError> {
        self.scratch.clear();
        self.scratch.push(receiver);
        self.scratch.push(method);
        self.scratch.extend_from_slice(args);
        let mut process = self.new_process(heap)?;
        let receiver = self.scratch[0];
        let method = self.scratch[1];
        process.stack.push(receiver);
        process.stack.extend_from_slice(&self.scratch[2..]);
        self.scratch.clear();
        send::activate_method(
            self,
            heap,
            &mut process,
            method,
            args.len(),
            mt_process::Marker::None,
        )?;
        Ok(process)
    }

    /// Creates a process that sends `selector` (a Symbol) with `args` to `receiver` through
    /// ordinary dispatch (primitives, `doesNotUnderstand:` and all): the entry point of
    /// `manytalk run --eval` style drivers. A primitive that answers immediately finishes the
    /// process at once.
    pub fn spawn_send(
        &mut self,
        heap: &mut Heap,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<Process, VmError> {
        self.scratch.clear();
        self.scratch.push(receiver);
        self.scratch.push(selector);
        self.scratch.extend_from_slice(args);
        let mut process = self.new_process(heap)?;
        let receiver = self.scratch[0];
        let selector = self.scratch[1];
        let args: Vec<Oop> = self.scratch[2..].to_vec();
        self.scratch.clear();
        self.start_send(heap, &mut process, receiver, selector, &args)?;
        Ok(process)
    }

    /// Re-arms an idle process (finished, terminated or never started) with a new entry send:
    /// its stack is emptied, receiver and arguments are pushed and `selector` is sent through
    /// ordinary dispatch. The process keeps its identity, region, authority, dynamic bindings
    /// and process-local state, so a driver can evaluate several expressions in one process; its
    /// cancellation starts unmasked, the mask of its last settlement given up (slice WS-L1.1).
    pub fn start_send(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        receiver: Oop,
        selector: Oop,
        args: &[Oop],
    ) -> Result<(), VmError> {
        process.drop_all_frames();
        process.state = mt_process::ProcessState::Runnable;
        process.stack.push(receiver);
        process.stack.extend_from_slice(args);
        process.last_wait = None;
        // A settled process's settlement masked its cancellation (§8.4's mandatory settlement,
        // `Executor::settle`); the mask belonged to the run that ended, and the new entry send
        // starts unmasked, as a fresh process does. Slice WS-L1.1 found the leak: `manytalk
        // test` re-arms the process that ran `selector:` for `runCase`, which therefore ran
        // masked — never a Level 0 candidate (ADR-022 C.1 item 3), and deaf to a cancellation.
        // So did a cancellation's transfer that ended it (§8.1).
        process.cancel.mask_depth = 0;
        process.cancel.forget_acceptance();
        match self.send(heap, process, selector, args.len(), None) {
            // An entry send that enters an attempt goes on in its mode at the next step
            // (ADR-019 C.1: `run_for` and `step` dispatch on `Process.txn`).
            Step::Continue | Step::Yield | Step::Parked(_) | Step::ModeSwitch => {}
            Step::Done(v) => process.state = mt_process::ProcessState::Finished(v),
            Step::Terminated(t) => process.state = mt_process::ProcessState::Terminated(t),
            Step::Error(e) => return Err(e),
        }
        if process.frames.is_empty()
            && process.state == mt_process::ProcessState::Runnable
            && let Some(&value) = process.stack.last()
        {
            process.state = mt_process::ProcessState::Finished(value);
        }
        Ok(())
    }

    /// Runs `process` until it yields, parks, finishes, terminates or fails. A mode switch
    /// (ADR-019 C.1) is absorbed: [`step`](Self::step) re-dispatches on every call.
    pub fn run(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        loop {
            match self.step(heap, process) {
                Step::Continue => {}
                other => return other,
            }
        }
    }

    /// Runs `process` for at most `budget` steps (`run_dispatched`), with what belongs to a quantum and not
    /// to a step: the bound of the process's two stacks (`stack_bound.rs`; ADR-003's amendment "the bound of
    /// a process's stacks") before it, once a stack is large, and after a signal for it the storage given back
    /// that the unwinding has left unused.
    pub fn run_for(&mut self, heap: &mut Heap, process: &mut Process, budget: u32) -> Step {
        let mut budget = budget.max(1);
        let ended = if process.has_large_stacks() {
            self.poll_stacks(heap, process, &mut budget)
        } else {
            None
        };
        let step = ended.unwrap_or_else(|| {
            heap.with_growth_alarm(|heap| self.run_dispatched(heap, process, budget))
        });
        if process.gives_storage_back {
            process.trim_stacks();
        }
        step
    }

    /// Runs `process` for at most `budget` steps (ADR-011 A.1): answers `Step::Yield` when the
    /// budget is spent or `processYield` ran, else the step that ended the run. A stale yield
    /// request from another process is discarded first.
    ///
    /// The mode is chosen per dispatch (ADR-019 C.1): the loop reads `Process.txn` once and runs
    /// the steps of that mode — `mt_authority::Plain`, or [`transactions::InAttempt`] inside a
    /// transaction's attempt — and, when one answers [`Step::ModeSwitch`] (an attempt began or
    /// ended), dispatches again within the same budget, so the next instruction already runs in
    /// the new mode.
    ///
    /// Since slice M8.0 the dispatch is ADR-022 C.4's, in this order: a speculative attempt's
    /// shell (`Process.kind`, `ProcessKind::Shell`) runs in [`transactions::Speculative`], a
    /// process inside a transaction in [`transactions::InAttempt`], a process of a session
    /// running restricted Level 0 ([`World::level0`], `--level0`) in [`transactions::Level0`],
    /// every other in `Plain` — one test each per dispatch, never per instruction. The two new
    /// modes are skeletons whose access and steps are `Plain`'s, run out of line so that the
    /// loop's `Plain` and `InAttempt` arms stay as they were; with the flag off no process runs in
    /// them, and no process is a shell. Since slice WS-L1.1 the two modes are restricted Level
    /// 0's (the candidacy, the guards; [`level0`]). Since slice M9.0 (ADR-028 A.2, B.5) the
    /// switch is the session's form, either form on: a process of a `--level0=broad` session runs
    /// in [`transactions::Level0`] too, as under `--level0`, and since slice WS-L2.1 in
    /// [`transactions::Level0Chain`] while it has an open chain — the dispatch inside
    /// `run_level0`; the flag-off branch is unchanged.
    ///
    /// For TESSERA (slice tessera-hood-steplimit; ADR-019 B.12 as amended for ADR-T01
    /// H3) the `InAttempt` arm first reads the step limit in force (`Process::step_limit`: one
    /// load and one compare without a meter) and, under one, runs the attempt's steps clamped to
    /// it (`run_metered`), the abort coming at the limit and the rest of the quantum after it.
    /// Since slice tessera-hood-stepcharge (B.12 as amended again, T47) the limit is the least of
    /// the live meters that count — a pause stops the meters carrying its key, a charge lowers
    /// them —, still one load and one compare (the innermost live meter's `floor`), and every
    /// change that can lower it answers `Step::ModeSwitch`, so that this loop reads it again.
    fn run_dispatched(&mut self, heap: &mut Heap, process: &mut Process, budget: u32) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A): a quantum.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::Quanta);
        if let Some(step) = self.begin_quantum(heap, process) {
            return step;
        }
        self.run_modes(heap, process, &mut budget.max(1))
    }

    /// The steps of an attempt under a live step limit (ADR-019 B.12 as amended for ADR-T01 H3,
    /// TESSERA; `Transaction stepLimit:during:`), `limit` the absolute `Process.steps` value the
    /// innermost live meter names: at the limit the attempt ends by
    /// [`Interpreter::abort_step_limit`] and the dispatch goes on with the whole of `left` — the
    /// rest of the quantum —; below it [`Interpreter::run_in_attempt`]'s steps run, at most the
    /// steps left under the limit, and the dispatch comes back with what remains of `left`, so a
    /// limit not reached never moves a quantum boundary (main's answer 4 to the H3 draft). Exact
    /// under the interpreter: the abort comes before the step past the limit (a step an attention
    /// yield gives back is not counted, as the quantum does not count it). With the JIT on,
    /// compiled `InAttempt` code may pass the steps it was given by one straight-line run, to its
    /// first poll (ADR-036 B.3), and the abort comes at the next dispatch. A yield that the limit's
    /// last step itself requested gives way to the abort, which comes first.
    #[inline(never)]
    fn run_metered(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
        limit: u64,
    ) -> Step {
        let remaining = limit.saturating_sub(process.steps);
        if remaining == 0 {
            return self.abort_step_limit(heap, process);
        }
        let words = process
            .attempt
            .as_deref()
            .map_or(mt_process::StepMeter::NONE, |attempt| attempt.words_floor());
        if words == mt_process::StepMeter::NONE {
            return self.run_clamped(heap, process, left, limit);
        }
        self.run_within_allocation(heap, process, left, limit, words)
    }

    /// The steps of an attempt that may allocate no more than `words` words on its clock
    /// (`mt_process::Attempt::words`; ADR-019 B.12's amendment "a limit on what a run allocates"). The
    /// heap counts what these steps allocate and refuses what would pass the limit
    /// (`Heap::limit_allocation`). An attempt beyond its limit ends here, before its next step, as at a
    /// step limit. A refusal comes back as the step's error: what the step had begun goes with the
    /// attempt, and nothing of it is signalled. So does one that somebody took for an
    /// answer, at the end of these steps.
    #[inline(never)]
    fn run_within_allocation(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
        limit: u64,
        words: u64,
    ) -> Step {
        let taken = process
            .attempt
            .as_deref()
            .map_or(0, |attempt| attempt.words);
        let Some(rest) = words.checked_sub(taken) else {
            return self.abort_allocation_limit(heap, process);
        };
        let mark = self.scratch.len();
        heap.limit_allocation(rest);
        // The stacks are looked at after these steps alone, so there are not many of them, whatever the quantum.
        let limit = limit.min(process.steps.saturating_add(LIMITED_STEPS));
        let step = self.run_clamped(heap, process, left, limit);
        self.after_limited_allocation(heap, process, mark, step)
    }

    /// Takes the heap's limit away after steps that ended in `step`, and counts for the attempt what they
    /// have allocated and what the process's stacks have grown. `mark` is the scratch's length before them, which a refused step leaves behind it.
    fn after_limited_allocation(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        mark: usize,
        step: Step,
    ) -> Step {
        let (words, refused) = heap.end_allocation_limit();
        let stacks = process.stack_bytes();
        let limited = process.attempt.as_deref_mut().is_some_and(|attempt| {
            attempt.count_words(words);
            attempt.charge_stacks(stacks);
            if refused {
                attempt.refused_words();
            }
            attempt.words_floor() != mt_process::StepMeter::NONE
        });
        // Only an attempt that is still there to end takes the refusal for its end. Without one the error stays
        // one and ends the process: whatever the broken-off step has left on the stack is no answer.
        debug_assert!(limited || step != Step::Error(VmError::AllocationLimit));
        if !limited || step != Step::Error(VmError::AllocationLimit) {
            return step;
        }
        self.scratch.truncate(mark);
        Step::ModeSwitch
    }

    /// [`run_metered`](Self::run_metered)'s steps, at most up to `limit`, which is not reached yet.
    #[inline(always)]
    fn run_clamped(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
        limit: u64,
    ) -> Step {
        let remaining = limit - process.steps;
        let Ok(part) = u32::try_from(remaining) else {
            return self.run_in_attempt(heap, process, left);
        };
        if part >= *left {
            return self.run_in_attempt(heap, process, left);
        }
        let rest = *left - part;
        let mut part = part;
        let step = self.run_in_attempt(heap, process, &mut part);
        *left = rest + part;
        match step {
            // The part spent up to the limit: the dispatch comes back, reads the limit again —
            // the meter may have ended meanwhile — and aborts or goes on with the rest.
            Step::Yield if part == 0 && process.steps >= limit => Step::ModeSwitch,
            other => other,
        }
    }

    /// What a quantum does before its first step. Some: it ends there.
    #[inline(always)]
    fn begin_quantum(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        heap.another_runs();
        #[cfg(feature = "reshape-stress")]
        self.stress_layouts(heap, process);
        self.yield_requested = false;
        // ADR-020 E.3, J.3 (slice WS-F4.2): a family member's poll of its transaction's doom and,
        // as a candidate, of its turn, once per quantum — the safepoint it reaches anyway —, so
        // the sends and backward jumps of every loop pay nothing for it. And §28.3's, slice WS-LY3:
        // a change of a class's layout comes between two quanta, and discards the attempt before its
        // next instruction.
        if process.txn.is_some()
            && let Some(step) = self
                .poll_member(heap, process)
                .or_else(|| self.poll_layout(heap, process))
        {
            return match step {
                Step::Continue | Step::ModeSwitch => None,
                other => Some(other),
            };
        }
        None
    }

    /// The dispatch of `run_dispatched`: at most `left` steps, each in the process's mode and with all that
    /// the mode does around its steps.
    #[inline(always)]
    fn run_modes(&mut self, heap: &mut Heap, process: &mut Process, left: &mut u32) -> Step {
        loop {
            let step = if process.kind != ProcessKind::Logical {
                self.run_unusual(heap, process, left)
            } else if process.txn.is_some() {
                self.run_attempt(heap, process, left)
            } else if self.world.level0() {
                self.run_level0(heap, process, left)
            } else if heap.low_latency() {
                // ADR-037 F.3 (the administrator's decision D195 (3); slice WS-Y2): with
                // `--low-latency` the quantum runs `Plain`'s on twin, interpreted or compiled —
                // one test of the heap's switch per dispatch, never one per store; out of line,
                // so that the off twins' arms below keep their code.
                self.run_low_latency::<transactions::PlainLowLatency>(heap, process, left)
            } else if self.world.jit() {
                // ADR-036 B.1, D.1 (slice WS-J1a): with the session's JIT on, the `Plain` quantum
                // runs in `run_jit`, compiled code where it can; one test of the session's flag.
                // After Level 0's test, so that a Level 0 session runs no compiled code (D.4 (b),
                // slice WS-J4; `tests/jit.rs`' `a_level0_session_runs_no_compiled_code`).
                self.run_jit::<mt_authority::Plain>(heap, process, left)
            } else {
                self.run_mode::<mt_authority::Plain>(heap, process, left)
            };
            match step {
                Step::ModeSwitch => {}
                other => return other,
            }
        }
    }

    /// The steps of a process inside a transaction's attempt, under its limits (ADR-019 B.12 as amended for
    /// ADR-T01 H3, TESSERA): a live step limit clamps the steps that
    /// [`run_in_attempt`](Self::run_in_attempt) is given — one load and one compare without one. A write-once
    /// rule's evaluation inside the attempt is under them too.
    #[inline(always)]
    fn run_attempt(&mut self, heap: &mut Heap, process: &mut Process, left: &mut u32) -> Step {
        match process.step_limit() {
            None => self.run_in_attempt(heap, process, left),
            Some(limit) => self.run_metered(heap, process, left, limit),
        }
    }

    /// The steps of a process inside a transaction's attempt ([`transactions::InAttempt`]; ADR-019
    /// C.1), at most `left` of them, giving back in `left` what they left unspent — `run_mode`'s
    /// shape, so that a caller that clamps the attempt's budget (TESSERA's
    /// `Transaction stepLimit:during:`, ADR-036 D.3) calls it where it called `run_mode` —:
    /// with the session's JIT on and outside Level 0 (D.4 (b)), through `run_jit::<InAttempt>`,
    /// compiled `InAttempt` code where it can (ADR-036 D.3; slices WS-J3b1 on arm64, WS-J3b2 on
    /// x86-64), else interpreted. Compiled code overshoots `left` by at most one straight-line
    /// run, to the first poll past it, and leaves 0 then (B.3). Out of line, as `run_speculative`
    /// is, so that `run_for`'s loop keeps its layout (the review's note 9). A step whose
    /// `Process.txn` a test set without a record runs interpreted.
    ///
    /// For TESSERA (slice tessera-hood-readset; ADR-019 C.12 as amended for ADR-T01
    /// H14) an attempt that records its owned reads (`Transaction recordReads`) runs interpreted
    /// too, on both backends: compiled `InAttempt` code loads owned slots inline, past the mode's
    /// hook, so no compiled code is entered while the record is on — `recordReads` answers
    /// `Step::ModeSwitch`, which leaves compiled code that sent it, and this test sends every
    /// later dispatch of the attempt to the interpreter. One load of the record's flag per
    /// dispatch, with the JIT on only.
    ///
    /// Since slice WS-Y3 (ADR-037 D.3; RV-Y2's condition (a)), under `--low-latency` the process's
    /// domain freezes first unless nothing was allocated locally since its last freeze, so that
    /// no plain local object of the running domain exists while `InAttempt` runs — whichever way
    /// `Process.txn` was set: `atomic:`'s boundary, a nested label, a retry, a family member's
    /// activation, and a caller that clamps the attempt's budget.
    #[inline(never)]
    pub(crate) fn run_in_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        if heap.low_latency() {
            self.local_attempt_entry(heap, process);
        }
        if self.world.jit()
            && !self.world.level0()
            && process
                .attempt
                .as_deref()
                .is_some_and(|attempt| !attempt.owned_reads.recording())
        {
            return self.run_jit::<transactions::InAttempt>(heap, process, left);
        }
        self.run_mode::<transactions::InAttempt>(heap, process, left)
    }

    /// The steps of `Plain`'s on twin ([`transactions::PlainLowLatency`]; ADR-037 F.3, the
    /// administrator's decision D195 (3); slice WS-Y2), for a session whose heap engaged the local
    /// space (`--low-latency`): through compiled code where the session's JIT is on — its code
    /// emitted with C.3's predicate in every reference store (`mt_jit::Region::low_latency`) —,
    /// else interpreted. Out of line, as `run_speculative` is, so that `run_for`'s `Plain` arms
    /// keep their code. Under the reference executor too (D195 (2)): `run_jit` runs interpreted
    /// there (B.8).
    ///
    /// Since slice WS-Y3 (ADR-037 H, C.3) the quantum attaches the process's allocation domain to
    /// the worker — its record, its bump frame, the running domain — and detaches it at its end;
    /// where the quantum ends with the process inside an attempt (an `atomic:` begun in it,
    /// interpreted or compiled), the domain freezes first (D.3; RV-Y2's condition (a)).
    #[inline(never)]
    fn run_low_latency<M: transactions::Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        LOW_LATENCY_QUANTA.fetch_add(1, Ordering::Relaxed);
        let outer = heap.local_attached();
        if outer != Some(process.pid) {
            heap.local_attach(process.pid);
        }
        let step = if self.world.jit() {
            self.run_jit::<M>(heap, process, left)
        } else {
            self.run_mode::<M>(heap, process, left)
        };
        if process.txn.is_some() && !heap.local_quiet() {
            self.local_collect(heap, process, Some(mt_heap::FreezeCause::Attempt));
        }
        if outer != Some(process.pid) {
            heap.local_detach();
            if let Some(pid) = outer {
                heap.local_attach(pid);
            }
        }
        step
    }

    /// The steps of a process that is not simply a logical one, out of line: a speculative
    /// attempt's shell, or a write-once rule's evaluation (§4.9.5), in the attempt's mode inside a
    /// transaction and in [`rules::InRule`] outside one, under Level 0 too, where it issues no
    /// attempt: the primitive that began it is a barrier (ADR-022 E.1).
    #[inline(never)]
    fn run_unusual(&mut self, heap: &mut Heap, process: &mut Process, left: &mut u32) -> Step {
        use rules::InRule;
        if process.kind.is_shell() {
            self.run_speculative(heap, process, left)
        } else if process.txn.is_some() {
            self.run_attempt(heap, process, left)
        } else if heap.low_latency() {
            self.run_low_latency::<InRule<transactions::PlainLowLatency>>(heap, process, left)
        } else if self.world.jit() && !self.world.level0() {
            self.run_jit::<InRule<mt_authority::Plain>>(heap, process, left)
        } else {
            self.run_mode::<InRule<mt_authority::Plain>>(heap, process, left)
        }
    }

    /// The steps of a speculative attempt's shell (ADR-022 C.4; [`transactions::Speculative`]),
    /// out of line: `run_for`'s `Plain` arm keeps its code. Reached by shells alone (WS-L1.1).
    #[inline(never)]
    fn run_speculative(&mut self, heap: &mut Heap, process: &mut Process, left: &mut u32) -> Step {
        // §28.3: as in `begin_quantum`. An attempt that has its outcome already meets the epoch where
        // the outcome is asked for.
        if process.frames.len() > 1 && self.layout_moved(process) {
            return self.level0_drop(heap, process, mt_process::DropCause::Epoch);
        }
        self.run_mode::<transactions::Speculative>(heap, process, left)
    }

    /// The steps of a process of a session running restricted Level 0 (ADR-022 C.1, C.4;
    /// [`transactions::Level0`]), out of line: `run_for`'s `Plain` arm keeps its code.
    ///
    /// Since slice WS-L2.1 (ADR-028 B.5, B.7) the dispatch of broader Level 0 is here: under
    /// `--level0=broad` a process with an open chain runs in [`transactions::Level0Chain`], its
    /// quantum's step count noted in the chain record (where the first buffered write's bound
    /// starts), and where its quantum ends the chain's bound is asked (one compare per quantum:
    /// `Interpreter::level0_chain_bound`); every other process in [`transactions::Level0`].
    ///
    /// Since slice WS-L2.3 (ADR-028 R.1) a quantum here first compares the worker's predictor's
    /// generation with the shared table's, and forgets the predictor's records and the method
    /// cache's summary bytes after a reset (`Interpreter::level0_forget`): one relaxed load per
    /// quantum, with the flag on only.
    ///
    /// Since slice WS-Y2 (ADR-037 F.3) a session whose heap engaged the local space
    /// (`--low-latency`) never runs here: Level 0's modes have no on twin, so the pair is refused
    /// wherever it is wired — the command line refuses it as a usage error, and this asserts it
    /// for any other wiring (a `World` given a Level 0 form over such a heap), one load per Level
    /// 0 quantum.
    ///
    /// An error the continuation meets while attempts live rewinds to the earliest live send, which
    /// runs inline, in either form ([`level0_past_error`](Self::level0_past_error)): the error is
    /// the process's only where the sends before it have their outcomes (§21.4, §25.4). And where a
    /// quantum of the `Level0` mode ends with an attempt live, the bound of its life is asked
    /// ([`level0_bound`](Self::level0_bound); §26.3), as the chain's is. A process that is about to
    /// wait resolves its attempts first ([`level0_before_wait`](Self::level0_before_wait)).
    #[inline(never)]
    fn run_level0(&mut self, heap: &mut Heap, process: &mut Process, left: &mut u32) -> Step {
        assert!(
            !heap.low_latency(),
            "Level 0 with the process-local young space engaged: its modes have no on twin \
             (ADR-037 F.3, J.6); `--low-latency` and `--level0` exclude each other"
        );
        if let Some(predictor) = self.level0.as_deref() {
            let generation = self.world.level0_lessons().generation();
            if predictor.generation != generation {
                self.level0_forget(generation);
            }
        }
        if self.world.level0_form() == Level0Form::Broad
            && let Some(chain) = process.attempt.as_deref_mut()
            && chain.kind == mt_process::AttemptKind::Level0Chain
        {
            chain.chain.quantum = process.steps;
            // §28.3: as in `begin_quantum`.
            if self.layout_moved(process) {
                return self.level0_chain_resolved_between(heap, process);
            }
            let step = self.run_mode::<transactions::Level0Chain>(heap, process, left);
            if step == Step::Yield
                && let Some(bound) = self.level0_chain_bound(heap, process, false)
            {
                return bound;
            }
            let step = self.level0_before_wait(heap, process, step);
            return self.level0_past_error(heap, process, step);
        }
        let step = self.run_mode::<transactions::Level0>(heap, process, left);
        if step == Step::Yield
            && process
                .level0
                .as_ref()
                .is_some_and(|table| table.live() != 0)
            && let Some(bound) = self.level0_bound(heap, process)
        {
            return bound;
        }
        let step = self.level0_before_wait(heap, process, step);
        self.level0_past_error(heap, process, step)
    }

    /// The steps of mode `M` (ADR-019 C.1), at most `left` of them: answers `Step::Yield` when
    /// they are spent, `Step::ModeSwitch` for the dispatch to re-run, else the step that ended
    /// the run.
    #[inline]
    fn run_mode<M: transactions::Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        left: &mut u32,
    ) -> Step {
        while *left > 0 {
            *left -= 1;
            match exec::step::<M>(self, heap, process) {
                Step::Continue => debug_assert!(
                    Self::keeps_no_registration(process),
                    "process {} goes on registered as a waiter (ADR-020 I.5)",
                    process.pid
                ),
                other => return other,
            }
        }
        self.budget_spent = true;
        Step::Yield
    }

    /// One bytecode, or one transition of the native continuation frame on top. The public
    /// one-step API (the kernel-image tests, the boot loop): it dispatches on `Process.txn` per
    /// call and answers [`Step::Continue`] for a mode switch (ADR-019 C.1), which its callers
    /// never see.
    pub fn step(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        // ADR-022 C.4 (slice WS-L1.1): `run_for`'s order, so that a host stepping a process meets
        // the modes the executor runs it in.
        let step = if process.kind.is_shell() {
            exec::step::<transactions::Speculative>(self, heap, process)
        } else if process.txn.is_some() {
            // ADR-019 B.12 as amended for ADR-T01 H3 (TESSERA): `run_for`'s test, per call.
            if process
                .step_limit()
                .is_some_and(|limit| process.steps >= limit)
            {
                self.abort_step_limit(heap, process)
            } else {
                self.step_in_attempt(heap, process)
            }
        } else if process.kind == ProcessKind::Rule {
            if heap.low_latency() {
                exec::step::<rules::InRule<transactions::PlainLowLatency>>(self, heap, process)
            } else {
                exec::step::<rules::InRule<mt_authority::Plain>>(self, heap, process)
            }
        } else if self.world.level0() {
            // ADR-037 F.3 (WS-Y2's review, carried by slice WS-Y3): Level 0's modes have no on
            // twin, as `run_level0` asserts.
            assert!(
                !heap.low_latency(),
                "Level 0 with the process-local young space engaged (ADR-037 F.3, J.6)"
            );
            // ADR-028 B.5 (slice WS-L2.1): a process with an open chain steps in its mode.
            let step = if process.level0_chain_open() {
                exec::step::<transactions::Level0Chain>(self, heap, process)
            } else {
                exec::step::<transactions::Level0>(self, heap, process)
            };
            let step = self.level0_before_wait(heap, process, step);
            self.level0_past_error(heap, process, step)
        } else if heap.low_latency() {
            // ADR-037 F.3 (slice WS-Y2): `Plain`'s on twin under `--low-latency`.
            exec::step::<transactions::PlainLowLatency>(self, heap, process)
        } else {
            exec::step::<mt_authority::Plain>(self, heap, process)
        };
        match step {
            Step::ModeSwitch => Step::Continue,
            other => other,
        }
    }

    /// One step of an attempt below its step limit, as [`run_within_allocation`](Self::run_within_allocation)
    /// runs many.
    fn step_in_attempt(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        let limits = process
            .attempt
            .as_deref()
            .map(|attempt| (attempt.words_floor(), attempt.words))
            .filter(|&(floor, _)| floor != mt_process::StepMeter::NONE);
        if let Some((floor, taken)) = limits {
            let Some(rest) = floor.checked_sub(taken) else {
                return self.abort_allocation_limit(heap, process);
            };
            heap.limit_allocation(rest);
        }
        let mark = self.scratch.len();
        // ADR-037 D.3 (slice WS-Y3): the freeze at an attempt's entry, as `run_in_attempt`'s.
        if heap.low_latency() {
            self.local_attempt_entry(heap, process);
        }
        let step = exec::step::<transactions::InAttempt>(self, heap, process);
        if limits.is_none() {
            return step;
        }
        self.after_limited_allocation(heap, process, mark, step)
    }

    /// Allocates with the process and the interpreter as roots (a GC point). An allocation the
    /// program makes under a selected allocation lease — its request carries the lease's fresh
    /// tag — or under a default allocation lease beneath a quoted one is charged to the lease
    /// tree's quota and a refusal of it is [`AllocFault`], an exception of the allocating process
    /// (ADR-018 C.6, A9.3; `allocation::alloc_under_lease`); an object the runtime creates for the
    /// execution ([`mt_heap::AllocRequest::for_runtime`]) is never charged, and every other
    /// allocation costs one more comparison.
    ///
    /// Under `--low-latency` (ADR-037 B.1; slice WS-Y3) one test of the heap's switch sends the
    /// request to the local route out of line (`local_route`), which places it in the attached
    /// domain's local space where every condition of the route holds, and here otherwise.
    pub fn alloc(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        if heap.low_latency() {
            return self.alloc_low_latency(heap, process, request);
        }
        self.alloc_unengaged(heap, process, request)
    }

    /// [`alloc`](Self::alloc) in the store form `F` of the caller's mode (`Mode::Store`; ADR-037
    /// F.3; slice WS-Y3), for the interpreter's own allocations on its mode's paths — a closure, a
    /// materialised context, a builder's grown buffer: `Unengaged`, the off twins' and the
    /// attempts' form, the global path with no test, whose instructions are those before the
    /// switch; `Engaged`, the on twin's, the local route with no test of the switch; `ByFlag`,
    /// [`alloc`](Self::alloc) itself.
    #[inline(always)]
    pub(crate) fn alloc_as<F: mt_heap::StoreForm>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        match F::LOCAL {
            mt_heap::LocalForm::Off => self.alloc_unengaged(heap, process, request),
            mt_heap::LocalForm::On => self.alloc_low_latency(heap, process, request),
            mt_heap::LocalForm::Flag => self.alloc(heap, process, request),
        }
    }

    /// [`alloc`](Self::alloc)'s global path: the heap's chunks, a lease's quota where the request
    /// is the program's under one. The off twins' allocation (`alloc_as::<Unengaged>`), the
    /// function `alloc` was before the switch, under the name of its form as WS-Y2's
    /// `materialise_unengaged` (ADR-037 F.3: the off twins' listings are main's).
    #[doc(hidden)]
    pub fn alloc_unengaged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        debug_assert!(!self.settling, "settlement must never allocate (§27.6.8)");
        #[cfg(debug_assertions)]
        self.held_at(heap, process, held::Point::Allocation(request.len));
        // ADR-028 C.2 (slice WS-L2.1): as built no chain of broader Level 0 allocates in a shared
        // tag — candidacy refuses an allocation domain or a default lease, and selecting a domain
        // is a barrier —, so J.7's shortcut, which the chain gives its innermost segment only,
        // never meets an older segment's shared-tag object.
        debug_assert!(
            !(process.level0_chain_open() && self.authority.is_shared_tag(request.tag)),
            "a chain of broader Level 0 allocates in a shared tag (ADR-028 C.2)"
        );
        #[cfg(feature = "fault-injection")]
        self.injected_shortage(process, &request)?;
        let mut in_region = None;
        if !request.runtime {
            match process.authority.alloc_stack.last().copied() {
                // A selected lease, or the default lease selected again with its quota (A9.4).
                Some(selection)
                    if (selection.lease.is_some() || selection.quota.is_some())
                        && request.tag == selection.tag() =>
                {
                    return self.alloc_under_lease(heap, process, request, selection);
                }
                // A default allocation lease beneath a quoted lease charges its tree's counter
                // for the program's allocations (ADR-018 A9.3, C.6).
                None => {
                    if let Some(mt_authority::DefaultLease {
                        region,
                        sub: Some(sub),
                        quota: Some(quota),
                        ..
                    }) = process.authority.default
                        && request.tag == sub.tag()
                    {
                        let selection = mt_authority::Selection {
                            region,
                            subdivision: sub,
                            lease: None,
                            quota: Some(quota),
                        };
                        return self.alloc_under_lease(heap, process, request, selection);
                    }
                }
                Some(selection) if request.tag == selection.tag() => {
                    in_region = Some(selection.region);
                }
                Some(_) => {}
            }
        }
        let worker = self.worker;
        let allocated = {
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            heap.allocator(worker, &mut roots).alloc(request)?
        };
        if let Some(region) = in_region {
            self.note_allocation(heap, process, region, &request, allocated);
        }
        Ok(allocated)
    }

    /// The shortages that the fault hook injects into an allocation of `process` (the fault-injection
    /// build only). An allocation through [`alloc`](Self::alloc) and its forms asks once, whichever way
    /// it takes: the global one before it allocates, the local one of `--low-latency` when it has. Two
    /// kinds never ask: a Float or a large Integer, which `mt-values` allocates, and what
    /// [`alloc_rooted`](Self::alloc_rooted) makes (messages, `Process` objects, futures, leases).
    ///
    /// - ADR-028 F.2's application class (slice WS-L2.4): the continuation's next application
    ///   allocation after a release consults the governor at `afterLevel0EffectPublished`, and a
    ///   failure is the allocator's, signalled by the allocating primitive's send as
    ///   `ResourceExhausted`.
    /// - ADR-040 F.3: an allocation between the first rollback of a transfer out of a transaction and
    ///   its arrival; the transfer makes none (F-34.3-689).
    #[cfg(feature = "fault-injection")]
    pub(crate) fn injected_shortage(
        &self,
        process: &mut Process,
        request: &mt_heap::AllocRequest,
    ) -> Result<(), VmError> {
        let armed = !request.runtime
            && process
                .level0
                .as_deref()
                .is_some_and(mt_process::level0::Level0Table::application_check_armed);
        if (armed && self.level0_application_check(process))
            || mt_ledger::check_transferring(process.pid).is_err()
        {
            return Err(crate::runtime::AllocFault::HeapExhausted.into());
        }
        Ok(())
    }

    /// Allocates with `roots` and the interpreter as roots (two processes at once, e.g. a
    /// creator and its child).
    pub fn alloc_rooted(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        debug_assert!(!self.settling, "settlement must never allocate (§27.6.8)");
        let worker = self.worker;
        struct Both<'a, 'b>(&'a mut [&'b mut dyn Roots], &'a mut Interpreter);
        impl Roots for Both<'_, '_> {
            fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
                for r in self.0.iter_mut() {
                    r.trace(visit, visitor);
                }
                self.1.trace(visit, visitor);
            }

            fn held(&mut self, see: &mut dyn FnMut(Held)) {
                self.0.iter_mut().for_each(|r| r.held(see));
                self.1.held(see);
            }

            fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
                self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
                self.1.recall(nil, reaches);
            }
        }
        let mut both = Both(roots, self);
        let mut all: [&mut dyn Roots; 1] = [&mut both];
        Ok(heap.allocator(worker, &mut all).alloc(request)?)
    }

    /// Runs `call`, a host call of `process` that may wait in the operating system — output nobody
    /// reads —, as a managed wait: the process and the interpreter are lent and the worker is idle
    /// ([`Heap::idle`]), so that another worker's stop neither waits for the call nor spins until
    /// it returns. A collection may therefore run meanwhile: the caller keeps no oop in a Rust
    /// local across it. The process's authority caches are flushed first, as at the executor's
    /// safepoint (ADR-002's quiescence, step 2). Its object and steps are not published
    /// (`Scheduler::publish_parked`): a wait outlasts rounds, and a collection moves the object
    /// before a later round would read it, so the diagnostics list the process without a name.
    /// The processes queued behind this one on the worker run on the pool's other workers meanwhile
    /// ([`in_operating_system`](Self::in_operating_system), §27.2).
    pub(crate) fn in_host<T>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: impl FnOnce(&mut dyn crate::traits::Host) -> T,
    ) -> T {
        process.authority.flush();
        let answer = self.in_host_rooted(heap, &mut [process], call);
        // §28.3: an attempt that waited through a change of a class's layout ends its quantum here,
        // and is discarded at the start of the next one (`poll_layout`).
        self.yield_requested |= self.layout_moved(process);
        answer
    }

    /// [`in_host`](Self::in_host) with `roots` lent beside the interpreter. `call` gets the host
    /// alone: it has no heap to touch, and inside it the interpreter has no host.
    /// A transaction that wants to run alone does not wait for the call either
    /// ([`in_operating_system`](Self::in_operating_system)).
    pub(crate) fn in_host_rooted<T>(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        call: impl FnOnce(&mut dyn crate::traits::Host) -> T,
    ) -> T {
        struct Both<'a, 'b>(&'a mut [&'b mut dyn Roots], &'a mut Interpreter);
        impl Roots for Both<'_, '_> {
            fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
                for r in self.0.iter_mut() {
                    r.trace(visit, visitor);
                }
                self.1.trace(visit, visitor);
            }

            fn held(&mut self, see: &mut dyn FnMut(Held)) {
                self.0.iter_mut().for_each(|r| r.held(see));
                self.1.held(see);
            }

            fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
                self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
                self.1.recall(nil, reaches);
            }
        }
        self.in_operating_system(|interp| {
            let mut host = std::mem::replace(
                &mut interp.host,
                Box::new(crate::traits::NullHost::default()),
            );
            let answer = {
                let mut both = Both(roots, interp);
                heap.idle(&mut [&mut both], || call(host.as_mut()))
            };
            interp.host = host;
            answer
        })
    }

    /// The quiescence handshake of ADR-002 (ADR-011 A.2): the caller's process flushes its
    /// authority caches, every other worker reaches a safepoint and flushes the caches of the
    /// process it runs (`Heap::quiesce`, with this worker's roots lent should it have to park
    /// through a collection another worker leads first), and the scheduler flushes the parked
    /// ones. A quiescence site is therefore a GC point like an allocation site: no oop lives in
    /// a Rust local across it.
    pub fn quiesce(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        affected: &[mt_authority::Domain],
    ) {
        process.authority.flush();
        {
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            heap.quiesce(&mut roots, |_, _| ());
        }
        mt_authority::Quiescer::quiesce(&*self.sched, affected);
    }

    /// The quiescence round of ADR-019 J.6 with its **install step**, for a registration (a retag)
    /// or a grant's acceptance over a shared region of ordinary objects (§4.14.5 "Management";
    /// ADR-002's quiescence steps as amended): any process may be accessing the region's objects
    /// under a `Verdict::Shared` cached in its `cache_sh`, and a stripe has no `Granted` state to
    /// stop a write (D.3), so the change and the flush of every authority cache happen in one
    /// round. `process`'s caches are flushed; the world stops — every other worker parked at its
    /// safepoint, the executor having flushed the caches of the process it runs —; `install`
    /// runs with the world stopped (it takes the tables' write lock itself, rewrites headers
    /// through the stopped heap, allocates nothing from the heap); the shared epoch advances and
    /// the scheduler flushes the caches of every process it holds, parked and queued
    /// (`flush_every_cache_in_round`), **before** the round releases the world — the epoch
    /// reaching also a process whose worker parked inside an allocation, which flushed nothing —;
    /// and the caller flushes its own again afterwards.
    /// No process runs inside the round, so the first access to the region after it takes the
    /// slow path and finds the change: installed before the round, a grant would meet a process
    /// writing under its cached verdict; installed after it, a verdict cached again since the
    /// flush, or a parked process dispatched between the release and a late flush (J.6).
    /// `Interpreter::quiesce`, which flushes the parked processes after the release, keeps that
    /// order for owned regions and escrow, where the issuer is the one affected principal
    /// (ADR-018 B.3). Waiting to lead is a GC point: `install` re-reads every oop it needs.
    pub fn install_in_round<R>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        install: impl FnOnce(&mut Self, &mut Heap, &mut Process) -> R,
    ) -> R {
        self.install_in_round_observed(heap, process, install, |_, _, _| {})
    }

    /// [`install_in_round`](Self::install_in_round) with `observe` called before the round, inside
    /// it once the install and the flush are done, and after its release, before the caller's own
    /// flush: the test-only hook of J.6's order (`install_in_round` passes a closure that does
    /// nothing).
    pub(crate) fn install_in_round_observed<R>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        install: impl FnOnce(&mut Self, &mut Heap, &mut Process) -> R,
        mut observe: impl FnMut(RoundPhase, &Self, &Heap),
    ) -> R {
        process.authority.flush();
        observe(RoundPhase::Before, self, heap);
        let mut stop = self.stop_world(heap, process);
        let installed = install(self, &mut stop, process);
        self.flush_every_cache_in_round();
        observe(RoundPhase::Inside, self, &stop);
        drop(stop);
        observe(RoundPhase::After, self, heap);
        process.authority.flush();
        installed
    }

    /// The flush of J.6's install round over a shared region, called with the world stopped after
    /// the install (ADR-019 J.6): the shared epoch advanced (`SharedTables::advance_shared_epoch`),
    /// which stales every cached shared verdict — also of a process no flush reaches, one whose
    /// worker parked through the round inside an allocation's collection request (`Heap::lead`
    /// flushes no authority cache, unlike the executor's safepoint) —, and the caches of every
    /// process the scheduler holds flushed (`Scheduler::flush_parked_caches`).
    pub(crate) fn flush_every_cache_in_round(&self) {
        self.authority.advance_shared_epoch();
        self.sched.flush_parked_caches();
    }

    /// The code-modification boundary of §28.3 (ADR-015 H7): stops the world — every other
    /// worker parked at a safepoint or held idle, so no lookup runs while a method dictionary
    /// or the globals table changes — and answers the stop. The caller re-reads what it is about
    /// to change through the stop (nothing moves while it lives), rewrites it without allocating
    /// from the heap, calls [`bump_code_epoch`](Self::bump_code_epoch), and drops the stop; every
    /// worker acquires the round's release before its next step, so none runs the old code
    /// afterwards. Waiting to lead lends `process` and this interpreter (another worker may
    /// collect first): a GC point, after which oops are read afresh.
    pub fn stop_world<'h>(
        &mut self,
        heap: &'h mut Heap,
        process: &mut Process,
    ) -> mt_heap::WorldStop<'h> {
        #[cfg(debug_assertions)]
        self.held_at(heap, process, held::Point::Stop);
        let mut roots: [&mut dyn Roots; 2] = [process, self];
        heap.stop_world(&mut roots)
    }

    /// Makes an append to the builder with the identity hash `hash` one step for the other appends to it
    /// (`primitives::text`). Nobody allocates or stops while they hold this.
    pub(crate) fn append_to(&self, hash: u32) -> MutexGuard<'_, ()> {
        let appends = &self.world.appends;
        lock(&appends[hash as usize % appends.len()])
    }

    /// The settled outcomes of the world (by pid), locked.
    pub(crate) fn world_outcomes(&self) -> MutexGuard<'_, HashMap<u64, Step>> {
        lock(&self.world.outcomes)
    }

    /// The code-modification epoch (§28.3), shared by every worker.
    pub fn code_epoch(&self) -> u64 {
        self.world.code_epoch.load(Ordering::Acquire)
    }

    /// The code epoch that the last change of a class's layout made (§28.3), 0 before the first.
    pub fn layout_epoch(&self) -> u64 {
        self.world.layout_epoch.load(Ordering::Acquire)
    }

    /// The code epoch as a program is told it: without those that the layout stress of a test build
    /// makes.
    pub(crate) fn told_code_epoch(&self) -> u64 {
        #[cfg(feature = "reshape-stress")]
        return self.code_epoch() - self.world.stress.own_epochs();
        #[cfg(not(feature = "reshape-stress"))]
        self.code_epoch()
    }

    /// [`layout_epoch`](Self::layout_epoch) as who asks for a change compares it: the layout stress of
    /// a test build makes epochs that no caller knows of.
    pub(crate) fn asked_layout_epoch(&self) -> u64 {
        #[cfg(feature = "reshape-stress")]
        return self.world.stress.real_epoch();
        #[cfg(not(feature = "reshape-stress"))]
        self.layout_epoch()
    }

    /// Whether a class's layout has changed since the attempt of `process` began: what it has
    /// logged, buffered and recorded by slot numbers means nothing to its next instruction. Or whether a transfer
    /// has left out an object that the attempt has (`Attempt::RUN_AGAIN`).
    #[inline]
    pub(crate) fn layout_moved(&self, process: &Process) -> bool {
        process.attempt.as_deref().is_some_and(|attempt| {
            attempt.code_epoch < self.layout_epoch()
                || attempt.code_epoch == mt_process::Attempt::RUN_AGAIN
        })
    }

    /// The class index of well-known class `position` (`mt_core::layout::well_known_classes`),
    /// if the image defines it.
    pub fn well_known_class(&self, position: usize) -> Option<ClassIndex> {
        self.well_known.get(position).copied().flatten()
    }

    /// Whether `index` is `UndefinedObject`'s, `True`'s or `False`'s: a class with exactly one
    /// instance — nil, true, false — which no primitive multiplies (the administrator's decision
    /// D190 (2), about 09:42: "Yes this would even be mandatory as there are only one instance of
    /// each class by definition."): `basicNew`, `basicNew:` and `fromFields:` refuse it,
    /// `shallowCopy` answers the receiver itself, and the image loader refuses an image that
    /// carries a second instance (`mt_heap`'s `validate`). The `== nil` fast paths rely on it.
    pub fn is_singleton_class(&self, index: ClassIndex) -> bool {
        use mt_core::layout::well_known_classes as wk;
        [wk::UNDEFINED_OBJECT, wk::TRUE_CLASS, wk::FALSE_CLASS]
            .into_iter()
            .any(|position| self.well_known_class(position) == Some(index))
    }

    /// Seals the class side of the class object `class` from the host, outside every process —
    /// `bindingsSeal`'s effect on a class, which only the boot process may ask for (ADR-014 §1) —
    /// for `manytalk build --project`'s load step (ADR-035 B.7, the administrator's decision D119
    /// question 5 (a); slice WS-AP1): an application's class sides are sealed once their
    /// class-side `initialize` ran in ordinary processes, so that no application code runs in the
    /// privileged boot process and none is sent a message by one. The caller runs no process
    /// meanwhile and has no other worker. A GC point (a metaclass without a declarations record
    /// gets one).
    pub fn seal_class_side_by_host(&mut self, heap: &mut Heap, class: Oop) -> Result<(), VmError> {
        primitives::seal_class_side_by_host(self, heap, class)
    }

    /// Oops the embedder keeps alive across runs (the CLI's or a test's handles); they are
    /// traced with the interpreter and updated in place by every collection.
    pub fn pinned(&mut self) -> &mut Vec<Oop> {
        &mut self.pinned
    }

    /// The pinned oops, read-only.
    pub fn pinned_roots(&self) -> &[Oop] {
        &self.pinned
    }

    /// The values of the failure export under way (`mt_facilities::failure`), empty outside one: no
    /// export runs within another, since it sends no message.
    pub fn exported(&self) -> &ExportedValues {
        &self.exported
    }

    /// [`exported`](Self::exported), for the export to change.
    pub fn exported_mut(&mut self) -> &mut ExportedValues {
        &mut self.exported
    }

    /// The image's privileged value classes (`runtime::known_classes`), `None` when one is
    /// missing; `scaled_decimal` is the `ScaledDecimal` the class table declares (D175).
    pub fn known_classes(&self) -> Option<&KnownClasses> {
        self.known.as_ref()
    }

    /// A `mt_values::Values` view over the image's privileged value classes, for conversions
    /// and allocation of Floats and LargeIntegers (none of which touches the domain generator,
    /// so a fresh view is equivalent to the embedder's instance). `None` when the image lacks a
    /// privileged class.
    pub fn numeric_values(&self, heap: &Heap) -> Option<Values> {
        self.known.map(|known| Values::new(heap, known))
    }

    /// The element count of `oop` as Smalltalk sees it: the heap's length, or the smaller size
    /// `basicResize:` gave it (the dropped slots stay physically present, `nil` or zero, but
    /// unreachable): [`mt_heap::SharedHeap::logical_len`], H0's RESIZED and the length the
    /// dropped tail holds (the administrator's decision D205; slice WS-PF6).
    #[inline]
    pub fn logical_len(&self, heap: &Heap, oop: Oop) -> usize {
        heap.logical_len(oop)
    }

    /// Makes `len` the logical element count of `oop` (`basicResize:`; at most its physical
    /// count): [`mt_heap::SharedHeap::set_logical_len`]. The object carries the length, so it
    /// stays local where it was (ADR-037 G as slice WS-PF6 amends it: no world table names it).
    pub fn set_logical_len(&mut self, oop: Oop, len: usize) {
        // No shared object is resized: `basicResize:` refuses region 0 and the shared regions, so
        // a shared read reads every byte (`mt_authority::read_bytes`; the review RV-PF6).
        debug_assert!(
            !self.authority.is_shared_tag(self.shared_heap.tag(oop)),
            "{oop:?}: a shared object resized"
        );
        self.shared_heap.set_logical_len(oop, len, self.nil);
    }

    /// Fixes the size of this worker's method cache, emptied, at `sets` sets for the whole session
    /// (`--method-cache-sets`, ADR-039 I; slice WS-M2): one [`method_cache_sets_allowed`] allows.
    /// Siblings created afterwards have the same.
    pub fn set_method_cache_sets(&mut self, sets: usize) {
        self.cache = send::Cache::fixed(sets);
    }

    /// This worker's method cache: its sets in force and its hits and misses.
    pub fn method_cache(&self) -> &MethodCache {
        &self.cache
    }

    /// This worker's method cache, for a test that brings its count of clears near the end
    /// ([`MethodCache::clear_until_full`]).
    #[doc(hidden)]
    pub fn method_cache_mut(&mut self) -> &mut MethodCache {
        &mut self.cache
    }

    /// Makes this worker's method cache, and those of the siblings created afterwards, one of the
    /// default size for an image of `methods` methods: a test's way to a resize at the session's
    /// next collection, whose image has more.
    #[doc(hidden)]
    pub fn size_method_cache_for(&mut self, methods: usize) {
        self.cache = send::Cache::for_methods(methods);
    }

    /// The method a send of `selector` to an instance of `class` runs, through the method cache as
    /// a send asks it: a test compares it with [`lookup_method`](Self::lookup_method).
    #[doc(hidden)]
    pub fn lookup_through_cache(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<Oop>, VmError> {
        let found = self.lookup_cached(heap, class, selector)?;
        // `identityHash` and a value's `hash` have no method (`Resolved::ProtectedHash`).
        Ok(found
            .map(|(method, _)| method)
            .filter(|method| !method.is_null()))
    }

    /// `(hits, misses)` of the method cache since creation.
    pub fn cache_stats(&self) -> (u64, u64) {
        (self.cache.hits, self.cache.misses)
    }

    /// Removes a fault governor a test left installed — its block ended with the process
    /// (an unhandled exception, a cancellation), so the frame's drop hook already cleared the
    /// ledger's governor and only this record remains — so that the next `faultInject` is not
    /// refused. `manytalk test` calls it between tests, as it uninstalls a leftover script.
    pub fn clear_fault_scope(&mut self) {
        *lock(&self.world.fault_scope) = None;
        mt_ledger::clear_governor();
    }

    /// The governor `faultInject` installed for the running block, if any.
    pub(crate) fn fault_scope(&self) -> Option<Arc<CountingGovernor>> {
        lock(&self.world.fault_scope).clone()
    }

    /// Records (or clears) the governor `faultInject` installed.
    pub(crate) fn set_fault_scope(&self, governor: Option<Arc<CountingGovernor>>) {
        *lock(&self.world.fault_scope) = governor;
    }

    /// Takes the installed governor, if any (the `FaultScope` frame's completion).
    pub(crate) fn take_fault_scope(&self) -> Option<Arc<CountingGovernor>> {
        lock(&self.world.fault_scope).take()
    }

    /// Roots a process a host steps itself, outside the scheduler: its roots are traced until it
    /// is unparked. (Scheduled processes live in the scheduler's slots, ADR-011 A.1.)
    pub fn park(&mut self, process: Process) {
        self.parked.push(process);
    }

    /// Returns every lease `holder` still holds (ADR-018 B.6, D.3; §4.16.2): the mandatory
    /// return of a structured child's or an invocation's leases at its settlement — its
    /// `holder_next` chain, each lease with the leases delegated beneath it, descendant-first,
    /// allocation-free, with no world stop —, which settlement calls before the outcome becomes
    /// visible (authority returns first, §4.22.7, §10.3), so no exit of a holder escapes it.
    /// Answers how many leases it returned. One atomic load while no lease lives anywhere, so
    /// the settlement of every child of a plan without requests takes no lock (B.3). The
    /// implementation is `primitives`' ownership module's (WS-A6, slice A6.1).
    pub fn return_all(&self, holder: mt_ledger::Holder) -> usize {
        self.return_all_leases(holder)
    }

    /// [`return_all`](Self::return_all) for a holder whose pid the caller knows — a settling
    /// child or invocation, the process itself (ADR-018 G.4).
    pub fn return_all_of(&self, pid: mt_core::Pid) -> usize {
        self.return_all_leases_of(pid)
    }

    /// Removes and answers the parked process with `pid`.
    pub fn unpark(&mut self, pid: u64) -> Option<Process> {
        let i = self.parked.iter().position(|p| p.pid == pid)?;
        Some(self.parked.remove(i))
    }

    /// The parked processes.
    pub fn parked(&self) -> &[Process] {
        &self.parked
    }

    /// Marks the extent of an application build's load step (ADR-035 B.7; slice WS-MV1): only
    /// the host sets it, around the step that installs the application's methods before anything
    /// subscribes, so that the code-modification primitives' private methods change code there
    /// for the host's own sends ([`primitives::code_change_permitted`]).
    pub fn set_load_step(&self, on: bool) {
        self.world.load_step.store(on, Ordering::Release);
    }

    /// Whether the load step's extent is marked ([`set_load_step`](Self::set_load_step)).
    pub fn load_step(&self) -> bool {
        self.world.load_step.load(Ordering::Acquire)
    }

    /// The class indices of the kernel's code-modifying classes
    /// ([`primitives::code_change_permitted`]), put together at the run's first code-modification
    /// primitive.
    pub(crate) fn code_modifying_indices(&self, heap: &Heap) -> &[i64] {
        self.world.code_modifying_indices.get_or_init(|| {
            primitives::CODE_MODIFYING_CLASSES
                .iter()
                .filter_map(|name| Some(i64::from(self.global_class(heap, name)?.get())))
                .collect()
        })
    }

    /// Bumps the code-modification epoch (§28.3), invalidating every method-cache entry.
    pub fn bump_code_epoch(&mut self) {
        self.world.code_epoch.fetch_add(1, Ordering::AcqRel);
        self.cache.clear();
    }
}

/// The distinct values one description of a failure export works on, each once (§1.4). They hold
/// their values like the interpreter's pinned oops, as roots of every collection.
#[derive(Debug, Default)]
pub struct ExportedValues {
    /// What the description carries, counted under its limits, with a copy in the place of a value
    /// that the rollback discards.
    pub carried: mt_values::Representations,
    /// The values it describes field by field, since they do not cross as themselves.
    pub described: mt_values::Representations,
    /// The descriptions that a further occurrence of the same value gets as well, and before one that was
    /// made again without fields the other that it was made from. Equal ones may stand for two values, and
    /// the next boundary counts each: which one it is only the reference tells.
    pub made: Vec<Oop>,
}

impl Roots for Interpreter {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.nil);
        visitor(&mut self.true_object);
        visitor(&mut self.false_object);
        visitor(&mut self.special);
        self.selectors.trace(visitor);
        self.scratch.iter_mut().for_each(&mut *visitor);
        self.pinned.iter_mut().for_each(&mut *visitor);
        self.exported.carried.trace(visitor);
        self.exported.described.trace(visitor);
        self.exported.made.iter_mut().for_each(&mut *visitor);
        self.unit_walks
            .iter_mut()
            .for_each(|w| w.trace(visit, visitor));
        self.parked.iter_mut().for_each(|p| p.trace(visit, visitor));
        let mut symbols = self.outcome_symbols;
        for slot in symbols.slots() {
            visitor(slot);
        }
        self.outcome_symbols = symbols;
        self.actor_symbols.trace(visitor);
        // The shared state, the scheduler's processes and the ledger's records: once per
        // collection, by the host's interpreter (see `traces_shared`). An idle, unheld actor's
        // record is named to the collection as an ephemeron root (ADR-023 D.4; slice WS-W2.3).
        if self.traces_shared {
            self.authority.trace_roots(visit, visitor);
            self.world.trace(visit, visitor);
            self.sched.trace_roots(visit, visitor);
            actors::trace_ledger(&self.ledger, visitor);
        }
        // Entries are keyed by selector oops and hold method oops: cheaper to drop than to
        // relocate; the next sends refill them. The operation views and entry selectors of the
        // per-invocation path likewise (ADR-018 G.4), and the positions in Strings, keyed by
        // oops a collection may move or drop (slice WS-K54). The leader of the stop runs this for
        // every worker, so the method cache's clear is an increment whatever its size, and a new
        // size only asked for (ADR-039 C.2; slice WS-M2).
        self.cache.clear_at_collection(self.world.image_methods());
        self.operations.clear();
        self.char_positions.clear();
    }

    /// What this worker alone has: the embedder's handles, the processes that it steps itself, and what an
    /// operation under way on another worker keeps. What all workers share is asked for once
    /// (`unit_members`).
    fn held(&mut self, see: &mut dyn FnMut(Held)) {
        self.held_by_host(see);
        self.scratch.iter().for_each(|&oop| see(Held::Any(oop)));
        let mut any = |oop: &mut Oop| see(Held::Any(*oop));
        self.exported.carried.trace(&mut any);
        self.exported.described.trace(&mut any);
        self.exported.made.iter_mut().for_each(&mut any);
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
        self.parked.iter_mut().for_each(|p| p.recall(nil, reaches));
    }
}

impl Interpreter {
    /// Hands `see` what the embedder holds: its handles, and the processes that it steps itself.
    pub(crate) fn held_by_host(&mut self, see: &mut dyn FnMut(Held)) {
        self.pinned.iter().for_each(|&oop| see(Held::Object(oop)));
        self.parked.iter_mut().for_each(|p| p.held(see));
    }
}

/// The quanta `Plain`'s on twin ran in this process (ADR-037 F.3; slice WS-Y2), counted in
/// `run_low_latency` alone, which the switch's sessions reach: `MANYTALK_JIT_STATS` reports it as
/// `low_latency_quanta`, so that a gate leg that claims `--low-latency` shows it took effect,
/// under every executor.
static LOW_LATENCY_QUANTA: AtomicU64 = AtomicU64::new(0);

/// The quanta `Plain`'s on twin ran in this process so far (`MANYTALK_JIT_STATS`'
/// `low_latency_quanta`).
pub fn low_latency_quanta() -> u64 {
    LOW_LATENCY_QUANTA.load(Ordering::Relaxed)
}
