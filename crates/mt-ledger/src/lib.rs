//! The admission ledger: slabs of child and endpoint records with generations, reservation
//! before acceptance, write-once outcomes, the minimal failure representation, settlement
//! without allocation, and the fault hook.
//!
//! Specification: §27.6 (admission ledger, §27.6.4 minimal failure representation, §27.6.8
//! settlement without allocation), §27.6.10 (required exhaustion tests), §8.5 (exactly one
//! terminal outcome), §4.20.4 (endpoint records outlive the endpoint); ADR-003 (ledger shape),
//! ADR-011 C.1 (a record lives from acceptance to settlement), C.3 (the records), G (the fault
//! hook, the requirements from the spike).
//!
//! # Shape (M2 slice 1)
//!
//! - [`Slab`]: a vector with an intrusive free list and a generation per slot; an index
//!   ([`ChildIdx`], [`EndpointIdx`]) carries the generation, so a stale index means "terminal,
//!   read the handle". Slabs grow only in [`Ledger::reserve`] (outside acceptance); accepting
//!   and settling never allocate. A live bitmap per slab lets every walk of a slab's records —
//!   sweeps, snapshots, the slabs' part of the collector's [`Ledger::trace_roots`] — take one
//!   step per live record and read one word per 64 slots of the slab's peak (slices A15–A16,
//!   Foundation §29.1); the actor table's trace still scans its slots up to their high-water
//!   mark (ADR-011's note on §29.1).
//! - [`Ledger::reserve`] secures capacity for a [`Plan`] against the [`Capacities`] (VM flags,
//!   ADR-003 defaults) and answers a [`Reservation`] that releases what was not accepted when
//!   dropped; [`Ledger::accept_child`] / [`Ledger::accept_endpoint`] flip reserved capacity into
//!   records.
//! - [`ChildRecord`] carries the write-once [`OutcomeSlot`], the cancellation word shared with
//!   the process (`Process.cancel`), the [`WaitList`] of observers and the handle oop
//!   (`future_object`); [`Ledger::settle_child`] publishes the outcome into the handle through
//!   a caller-supplied writer, drains the waiters through a caller-supplied waker and frees the
//!   record, all inside a [`NoAllocZone`].
//! - [`MinimalFailure`] packs into 24 bits — category, reason, flags — so a handle's `OUTCOME`
//!   can carry it as a SmallInteger when nothing can be allocated (§27.6.4); its origin, a 48-bit
//!   pid since M4.0, travels unpacked in the handle's `ORIGIN` slot (ADR-018 A.1).
//! - The fault hook of ADR-011 G: [`check`] with the explicit `(point, class, operation)` at
//!   every allocation site; [`Ledger::check`] additionally logs the attempt
//!   ([`Ledger::attempts`]) so a test can assert what was *not* attempted after an injected
//!   failure (X-27.6.10-01/02). [`CountingGovernor`] fails the n-th matching attempt once. The
//!   log is kept in the `fault-injection` build, or when a test switches it on
//!   ([`Ledger::set_attempt_logging`]): a production build keeps no shared per-admission log
//!   (ADR-011 G requirement 3).
//! - Child records live in [`CHILD_SHARDS`] slabs, each behind its own lock, and admission is
//!   counted in atomics: workers creating and settling children at once do not serialise on
//!   one lock (ADR-011 A.2, the M2 exit measurements). A record's global slot is
//!   `local · CHILD_SHARDS + shard`, so a [`ChildIdx`] names its shard.
//! - The actor table (ADR-017 A.2, M3; module `actors`): one [`ActorRecord`] per actor with its
//!   lifecycle, its FIFO mailbox of [`Queued`] messages, the one active turn and the senders
//!   waiting for capacity. Every accepted message is a [`ChildRecord`] whose `actor` names the
//!   actor, so its outcome, cancellation, waiters, admission and fault injection are the
//!   machinery above. A terminated actor's record is reclaimed once nothing holds it, and its
//!   slot is reused under the next generation, so an [`mt_core::ActorId`] is a slot and a
//!   generation like a [`ChildIdx`] (ADR-017 amendment "M4 slice 0").
//! - The vocabulary of structured execution (ADR-018 A.5, slice M4.0): [`LeaseRecord`] with
//!   its [`LeaseKind`], [`GrantClass`], [`LeaseState`], [`Holder`] and [`Issuer`] (module
//!   `leases`, B.2), [`ScopeRecord`] with its inline [`Aggregate`] (module `scopes`, E.2, D.5),
//!   the capacities [`Capacities::leases`] and [`Capacities::aggregates`] (`--ledger-leases`,
//!   `--ledger-aggregates`) and the widened [`Plan`], whose lease and scope counts
//!   [`Ledger::reserve`] commits against them. WS-F3 added the scope slab (module `scopes`): [`Ledger::accept_scope`], the forks of a task scope
//!   ([`Ledger::accept_fork`], their position in [`ChildRecord::position`]), the allocation-free
//!   [`Ledger::settle_member`] and [`Ledger::cancel_scope`] with the aggregate's retention rule
//!   and §8.9's arbitration, the readiness of a reduction's positions ([`Topology`]) and
//!   [`Ledger::claim_positions`], the interface WS-A7's drivers use.
//! - The lease slab (ADR-018 B.2, B.3, B.6; WS-A6, module `leases`): a reservation takes its
//!   lease slots at once, so their indices are known before acceptance
//!   ([`Reservation::lease_idx`]); [`Ledger::accept_lease`] fills them after the authority
//!   tables installed the grants; each record is linked into its holder's chain (by pid) and the
//!   lease tree; [`Ledger::begin_lease_return`] and [`Ledger::finish_lease_return`] return one
//!   without allocating, after its sub-leases.
//! - The vocabulary of closed child transactions (ADR-020 A.4, E.4; slice M6.0): a
//!   [`ScopeRecord`] gains [`ScopeRecord::transactional`], the derived decision
//!   [`ScopeRecord::derived`] — the [`DerivedCancel`] that `ChildRecord` declared and never used
//!   moved to the operation, whose decision it is — and the oop of the members' `Process` objects
//!   ([`ScopeRecord::processes`], a ledger root), and positions gain the states
//!   [`PositionState::Complete`] and [`PositionState::Reexecuting`], which slice WS-F4.1's
//!   transaction-compatible operations use: serial readiness, the owner's establishments in
//!   logical order and the members' settlement after them (ADR-020 D, H.2–H.3, J.1). The ledger
//!   still keeps no attempt record (ADR-019 B.3).
//! - Offer channels (ADR-041 I, §19.12.8–19.12.10; module `offers`): the pending offers of
//!   supervised children, their one ending and the closing of a channel, under a lock of their own
//!   that is the last in the lock order.
//!
//! # Invariants maintained
//!
//! - Without the `fault-injection` feature [`check`] is a constant `Ok(())` and no governor can
//!   be installed: a production image carries no injection state, and the corpus primitive
//!   `faultInject` answers `#notAvailable`.
//! - `live + reserved <= capacity` for children and for endpoints (the `committed_*`
//!   counters); `accept_*` is only called with a reservation that still holds capacity (a
//!   panic otherwise: a programming error, never exhaustion).
//! - An outcome slot is written once (§8.5); a second write is ignored and reported.
//! - [`Ledger::settle_child`] and [`Ledger::abandon_endpoints_of`] allocate nothing: debug
//!   builds prove it with the [`NoAllocZone`] guard (`mt_heap::guard`).
//! - [`WaitList::drain`] allocates nothing: the vector keeps its capacity; only `push` at park
//!   may grow it.
//! - This crate depends on `mt-core` alone: scheduler and heap effects are closures the caller
//!   (the executor) supplies, which keeps the layering of `docs/maintain/development.md`.

mod actors;
mod leases;
mod offers;
mod scopes;

use std::cell::Cell;
use std::collections::HashSet;
use std::fmt;
#[cfg(feature = "fault-injection")]
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use mt_core::{
    ActorId, ChildIdx, EndpointIdx, ErrorCategory, INDEX_HALF_MAX, ObjectId, Oop, Pid, PoolId,
};
pub use mt_core::{
    AllocationClass, ChannelIdx, FaultOperation, InjectionPoint, LeaseIdx, NoAllocZone, OfferIdx,
    ScopeIdx,
};

use actors::ActorTable;
pub use actors::{
    ACTOR_VALUE_PART, Accepted, ActorEphemeron, ActorEphemerons, ActorInit, ActorRecord,
    ActorReservation, ActorState, Admission, Close, MessageKind, PendingAdmission, Queued, Refused,
    TurnEnd,
};
pub use leases::{
    GrantClass, Holder, Issuer, LeaseInfo, LeaseInit, LeaseKind, LeaseRecord, LeaseState,
    ReturnStep,
};
pub use offers::{
    Answer, Closing, EndedOffer, EndedOffers, OfferInit, OfferState, PendingOffer, Posting, Refusal,
};
pub use scopes::{
    AGGREGATE_ENTRIES, Aggregate, CancelInfo, CancelSource, DefaultAllocation, DerivedCancel,
    Established, Establishment, FailureEntry, LEAF, MemberSettled, MemberStates, NO_POSITION,
    NextSettled, OPERATION_ENTRIES, OperationView, PlanLease, PositionState, RecordedOutcome,
    ScopeInfo, ScopeInit, ScopeKind, ScopeRecord, ScopeState, Topology,
};

/// The records the termination sweep's second pass reads under one hold of the endpoint slab's
/// lock before it asks about their producers with the lock released (ADR-018 D.1; slice
/// WS-K12): a batch on the stack, so the sweep stays allocation-free.
const PRODUCER_BATCH: usize = 16;

/// The ledger's locks — the scope slab's above all — try before they block
/// (`mt_core::sync::lock`; ADR-021 E.4 d as built, slice WS-A11.2).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mt_core::sync::lock(mutex)
}

// ---------------------------------------------------------------------------------------------
// Fault hook (ADR-011 G)
// ---------------------------------------------------------------------------------------------

/// Decides whether a runtime allocation or admission step must fail (ADR-011 G).
///
/// The runtime asks before every allocation it makes on behalf of an obligation, naming the
/// §27.6.10 point, the class of the allocation and the operation it serves; `true` means the
/// step behaves exactly as if the allocator had failed, and the test checks the required result
/// of the table row. [`fired`](Self::fired) lets a test assert that the injection happened, so an
/// injection test can never pass vacuously (`faultInject` answers it).
pub trait FaultGovernor: Send + Sync {
    /// `true` when the allocation of `class` at `point` during `operation` must fail.
    fn should_fail(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> bool;

    /// Whether this governor has made a step fail.
    fn fired(&self) -> bool;
}

/// An allocator failure a governor injected.
///
/// The runtime converts it into the facility's resource failure through the minimal
/// representation of §27.6.4; the class tells the reason code apart (`ApplicationExhaustion`
/// versus `AdmissionExhaustion` or `EncodingExhaustion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InjectedFailure {
    /// Where the allocation was attempted.
    pub point: InjectionPoint,
    /// What kind of allocation failed.
    pub class: AllocationClass,
    /// The operation the allocation served (`Any` when the call site is not
    /// operation-specific).
    pub operation: FaultOperation,
}

impl InjectedFailure {
    /// The minimal failure reason the class implies (§27.6.4).
    pub const fn reason(&self) -> Reason {
        match self.class {
            AllocationClass::Application => Reason::ApplicationExhaustion,
            AllocationClass::Admission => Reason::AdmissionExhaustion,
            AllocationClass::Settlement => Reason::VmFault,
            AllocationClass::Reporting => Reason::EncodingExhaustion,
        }
    }
}

impl fmt::Display for InjectedFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "injected allocation failure: {} allocation at #{}",
            self.class, self.point
        )?;
        if self.operation != FaultOperation::Any {
            write!(f, " during #{}", self.operation)?;
        }
        Ok(())
    }
}

impl std::error::Error for InjectedFailure {}

#[cfg(feature = "fault-injection")]
static GOVERNOR: Mutex<Option<Arc<dyn FaultGovernor>>> = Mutex::new(None);

/// Installs the process-wide governor that [`check`] consults, or removes it with `None`.
///
/// Available with the `fault-injection` cargo feature only (development images); the corpus
/// primitive `faultInject` installs a [`CountingGovernor`] for the dynamic extent of a block and
/// removes it on every exit.
#[cfg(feature = "fault-injection")]
pub fn set_governor(governor: Option<Arc<dyn FaultGovernor>>) {
    *GOVERNOR.lock().unwrap_or_else(PoisonError::into_inner) = governor;
}

/// The installed governor, if any (`fault-injection` feature only).
#[cfg(feature = "fault-injection")]
pub fn governor() -> Option<Arc<dyn FaultGovernor>> {
    GOVERNOR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Removes the installed governor; a no-op without the feature (the `RuntimeCleanup` hook of
/// the `faultInject` frame calls this on every exit).
pub fn clear_governor() {
    #[cfg(feature = "fault-injection")]
    set_governor(None);
}

/// Whether a governor is installed; `false` without the feature. The `faultInject` primitive
/// asks before refusing a second installation, so that a scope whose block ended with its
/// process (the drop hook of the frame removed the governor) does not block the next one.
pub fn has_governor() -> bool {
    #[cfg(feature = "fault-injection")]
    {
        governor().is_some()
    }
    #[cfg(not(feature = "fault-injection"))]
    {
        false
    }
}

/// Whether this build can inject faults (the `fault-injection` feature is enabled).
pub const fn is_available() -> bool {
    cfg!(feature = "fault-injection")
}

/// Asks before an allocation of `class` at `point` on behalf of `operation`; `Err` means the
/// step must behave as an allocator failure. A no-op without the `fault-injection` feature.
#[inline]
pub fn check(
    point: InjectionPoint,
    class: AllocationClass,
    operation: FaultOperation,
) -> Result<(), InjectedFailure> {
    #[cfg(feature = "fault-injection")]
    {
        if let Some(governor) = governor()
            && governor.should_fail(point, class, operation)
        {
            return Err(InjectedFailure {
                point,
                class,
                operation,
            });
        }
    }
    #[cfg(not(feature = "fault-injection"))]
    let _ = (point, class, operation);
    Ok(())
}

/// The process whose transfer has rolled a scope back and has not been performed yet
/// ([`set_transferring`]).
#[cfg(feature = "fault-injection")]
static TRANSFERRING: Mutex<Option<u64>> = Mutex::new(None);

/// Records that the transfer of `pid` out of a transaction has made its first rollback, or with
/// `false` that it has arrived where it leads (§18.5; ADR-040 F.3). A no-op without the
/// `fault-injection` feature, and with it only while a governor is installed, so that one test's
/// transfer is followed and no other's.
pub fn set_transferring(pid: u64, transferring: bool) {
    #[cfg(feature = "fault-injection")]
    {
        let mut current = TRANSFERRING.lock().unwrap_or_else(PoisonError::into_inner);
        if transferring && governor().is_some() {
            *current = Some(pid);
        } else if *current == Some(pid) {
            *current = None;
        }
    }
    #[cfg(not(feature = "fault-injection"))]
    let _ = (pid, transferring);
}

/// Asks before an allocation of `pid`, whatever makes it, whether it falls between the two events
/// of [`set_transferring`] and must fail there ([`FaultOperation::TransferPerform`]).
#[cfg(feature = "fault-injection")]
pub fn check_transferring(pid: u64) -> Result<(), InjectedFailure> {
    let current = *TRANSFERRING.lock().unwrap_or_else(PoisonError::into_inner);
    if current != Some(pid) {
        return Ok(());
    }
    check(
        InjectionPoint::DuringFailureEncoding,
        AllocationClass::Application,
        FaultOperation::TransferPerform,
    )
}

/// Fails the `nth` matching step (1-based) of one class at one point, during one operation (or
/// any), exactly once; counts per `(point, class, operation)` pair, so an unrelated allocation
/// never advances the count (ADR-011 G requirement 2). [`seen`](Self::seen) and
/// [`fired`](Self::fired) let a test prove the injection point was reached.
#[derive(Debug)]
pub struct CountingGovernor {
    point: InjectionPoint,
    class: AllocationClass,
    operation: FaultOperation,
    nth: u64,
    seen: AtomicU64,
    fired: AtomicBool,
}

impl CountingGovernor {
    /// A governor failing the `nth` allocation of `class` at `point`, whatever the operation
    /// ([`FaultOperation::Any`]).
    ///
    /// # Panics
    ///
    /// When `nth == 0`: the count is 1-based and a zeroth allocation would never fire.
    pub fn new(point: InjectionPoint, class: AllocationClass, nth: u64) -> Self {
        Self::for_operation(point, class, FaultOperation::Any, nth)
    }

    /// A governor failing the `nth` allocation of `class` at `point` during `operation`
    /// (`Any` matches every operation; a specific operation is matched only by call sites
    /// naming it).
    ///
    /// # Panics
    ///
    /// When `nth == 0`.
    pub fn for_operation(
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
        nth: u64,
    ) -> Self {
        assert!(
            nth >= 1,
            "CountingGovernor: nth is 1-based, 0 would never fire"
        );
        CountingGovernor {
            point,
            class,
            operation,
            nth,
            seen: AtomicU64::new(0),
            fired: AtomicBool::new(false),
        }
    }

    /// The point this governor watches.
    pub const fn point(&self) -> InjectionPoint {
        self.point
    }

    /// The allocation class this governor watches.
    pub const fn class(&self) -> AllocationClass {
        self.class
    }

    /// The operation filter (`Any` for every operation).
    pub const fn operation(&self) -> FaultOperation {
        self.operation
    }

    /// Which matching allocation fails (1-based).
    pub const fn nth(&self) -> u64 {
        self.nth
    }

    /// Matching allocations observed so far, including the one that failed.
    pub fn seen(&self) -> u64 {
        self.seen.load(Ordering::Acquire)
    }

    /// Whether the injection has happened.
    pub fn fired(&self) -> bool {
        self.fired.load(Ordering::Acquire)
    }

    /// Forgets every observation so the governor fires again on the next `nth` match.
    pub fn reset(&self) {
        self.seen.store(0, Ordering::Release);
        self.fired.store(false, Ordering::Release);
    }

    /// Whether `(point, class, operation)` is what this governor watches.
    pub fn matches(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> bool {
        point == self.point && class == self.class && self.operation.matches(operation)
    }

    /// Counts one matching step; `true` iff it is the `nth`.
    pub fn count_match(&self) -> bool {
        let n = self.seen.fetch_add(1, Ordering::AcqRel) + 1;
        if n == self.nth {
            self.fired.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }
}

impl FaultGovernor for CountingGovernor {
    fn should_fail(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> bool {
        self.matches(point, class, operation) && self.count_match()
    }

    fn fired(&self) -> bool {
        CountingGovernor::fired(self)
    }
}

// ---------------------------------------------------------------------------------------------
// Wait lists (ADR-011 B.1)
// ---------------------------------------------------------------------------------------------

/// The processes waiting on a ledger record (ADR-011 B.1, B.3): pushed at park, drained at
/// settlement by the scheduler's `wake_all`. Draining allocates nothing (the vector keeps its
/// capacity) and wakers never remove entries: a stale pid is harmless because waking a process
/// that is not waiting is a no-op, and a process woken for another reason re-parks on whatever
/// it now waits for (B.2).
#[derive(Debug, Default)]
pub struct WaitList(Vec<Pid>);

impl WaitList {
    /// An empty list.
    pub const fn new() -> WaitList {
        WaitList(Vec::new())
    }

    /// Records `pid` as a waiter (at park; may grow the vector).
    pub fn push(&mut self, pid: Pid) {
        self.0.push(pid);
    }

    /// Removes and yields every waiter, keeping the capacity; allocates nothing.
    pub fn drain(&mut self) -> std::vec::Drain<'_, Pid> {
        self.0.drain(..)
    }

    /// Number of recorded waiters.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nobody waits.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The recorded waiters, oldest first.
    pub fn as_slice(&self) -> &[Pid] {
        &self.0
    }

    /// The recorded waiters for an in-place reordering (the seeded wake order of reference
    /// mode shuffles here without allocating).
    pub fn as_mut_slice(&mut self) -> &mut [Pid] {
        &mut self.0
    }

    /// Removes and answers the oldest waiter (a mailbox's FIFO hand-off, ADR-017 B.5).
    pub fn remove_first(&mut self) -> Option<Pid> {
        (!self.0.is_empty()).then(|| self.0.remove(0))
    }

    /// Removes every entry of `pid`; answers whether one was there.
    pub fn remove(&mut self, pid: Pid) -> bool {
        let before = self.0.len();
        self.0.retain(|p| *p != pid);
        self.0.len() != before
    }
}

// ---------------------------------------------------------------------------------------------
// Minimal failure (§27.6.4)
// ---------------------------------------------------------------------------------------------

/// The reason codes of the minimal failure representation (§27.6.4, ADR-011 C.3). §27.6.4 lists
/// its codes as a minimum, so the runtime adds its own: `VmFault`, and for TESSERA
/// `StepLimit` and `AllocationLimit` (ADR-019 B.12 and L.7 as amended for ADR-T01 H3), the failures a
/// transaction's attempt is delivered when it ends at one of its limits. Every match over `Reason` and
/// every enumeration of [`Reason::ALL`] names all nine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Reason {
    /// Application storage could not be allocated (X-27.6.10-02).
    ApplicationExhaustion = 0,
    /// Admission bookkeeping could not be allocated (X-27.6.10-01).
    AdmissionExhaustion = 1,
    /// The failure description could not be encoded (X-27.6.10-03).
    EncodingExhaustion = 2,
    /// A typed reconstruction could not be allocated.
    ReconstructionExhaustion = 3,
    /// A transfer-result collection could not be assembled (X-27.6.10-04).
    ResultAssemblyExhaustion = 4,
    /// A cleanup failed and no detail could be kept.
    CleanupFailureNoDetail = 5,
    /// A fatal interpreter error ended the process (`Step::Error`).
    VmFault = 6,
    /// A transaction's attempt reached its step limit (`Transaction stepLimit:during:`; ADR-019
    /// B.12 as amended for ADR-T01 H3, TESSERA): the attempt is aborted without its cleanups and
    /// its reserved `TransactionFailure` delivered with the reason `#stepLimit`.
    StepLimit = 7,
    /// A transaction's attempt would have allocated more than its limit (`Transaction
    /// allocationLimit:during:`; ADR-019 B.12's amendment "a limit on what a run allocates"): it ends
    /// as at a step limit, with the reason `#allocationLimit`.
    AllocationLimit = 8,
}

impl Reason {
    /// Every reason, in numeric order.
    pub const ALL: [Reason; 9] = [
        Reason::ApplicationExhaustion,
        Reason::AdmissionExhaustion,
        Reason::EncodingExhaustion,
        Reason::ReconstructionExhaustion,
        Reason::ResultAssemblyExhaustion,
        Reason::CleanupFailureNoDetail,
        Reason::VmFault,
        Reason::StepLimit,
        Reason::AllocationLimit,
    ];

    /// The reason with numeric value `v`.
    pub const fn from_u8(v: u8) -> Option<Reason> {
        if (v as usize) < Reason::ALL.len() {
            Some(Reason::ALL[v as usize])
        } else {
            None
        }
    }

    /// The Smalltalk symbol naming the reason.
    pub const fn symbol(self) -> &'static str {
        match self {
            Reason::ApplicationExhaustion => "applicationExhaustion",
            Reason::AdmissionExhaustion => "admissionExhaustion",
            Reason::EncodingExhaustion => "encodingExhaustion",
            Reason::ReconstructionExhaustion => "reconstructionExhaustion",
            Reason::ResultAssemblyExhaustion => "resultAssemblyExhaustion",
            Reason::CleanupFailureNoDetail => "cleanupFailureNoDetail",
            Reason::VmFault => "vmFault",
            Reason::StepLimit => "stepLimit",
            Reason::AllocationLimit => "allocationLimit",
        }
    }
}

/// Flag bits of a [`MinimalFailure`].
pub mod flags {
    /// A cancellation request was incorporated into the failure (§8.5 arbitration).
    pub const CANCEL_INCORPORATED: u8 = 1;
    /// Detail was dropped to stay within the minimal representation.
    pub const DETAIL_OMITTED: u8 = 2;
    /// More failures existed than the representation carries.
    pub const MORE_FAILURES: u8 = 4;
    /// The process ran out of memory outside an allocation lease (the administrator's decision
    /// of 2026-12-17, D199; slice WS-K96): a record of reason `ApplicationExhaustion` that its
    /// first observation materialises as a typed `ResourceExhausted` description, in the
    /// observer's context (`Interpreter::exhaustion_description`).
    pub const OUT_OF_MEMORY: u8 = 8;
    /// The failing process or transaction offered restarts, and the offer could not be described
    /// (§19.12.15, §27.6.4; ADR-041 H.3): the record says that it is missing.
    pub const OFFER_OMITTED: u8 = 16;
    /// Beside [`OUT_OF_MEMORY`]: what the process used up is the bound of its two stacks, and the room
    /// above it (ADR-003's amendment "the bound of a process's stacks").
    pub const STACK_USED_UP: u8 = 32;
}

/// The no-allocation failure record of §27.6.4 (ADR-011 C.3): 24 bytes, no references.
/// [`pack`](Self::pack) fits category, reason and flags into 24 bits — a non-negative
/// SmallInteger — for the `OUTCOME` slot of a handle when no description could be allocated.
/// Neither the `origin` nor the `position` is packed (ADR-018 A.1, the second review): the origin
/// is a 48-bit pid since M4.0, which with the origin at bit 24 would need 72 bits where a
/// SmallInteger holds 62, so every handle whose outcome slot can hold a packed record carries the
/// origin in an `ORIGIN` slot beside it, written by settlement with the outcome; the position is
/// a per-aggregate detail (D.5). Repacking all 62 bits would fit but leave no spare bit for
/// M5–M8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct MinimalFailure {
    /// The index of the [`ErrorCategory`] in `ErrorCategory::ALL`.
    pub category: u8,
    /// The [`Reason`] code.
    pub reason: u8,
    /// Bits of [`flags`].
    pub flags: u8,
    /// Padding.
    pub _pad: u8,
    /// Where the failure arose: the pid of the failing process (a [`Pid`]'s 48 bits), not packed.
    pub origin: u64,
    /// Position within an aggregate (ADR-018 D.5), not packed.
    pub position: u64,
}

impl MinimalFailure {
    /// Bits of the packed form: category, reason and flags (ADR-018 A.1).
    pub const PACKED_BITS: u32 = 24;

    /// A failure of `reason` arising at `origin` (a pid), in the `ResourceFailure` category.
    pub fn new(reason: Reason, origin: u64) -> MinimalFailure {
        MinimalFailure {
            category: ErrorCategory::ALL
                .iter()
                .position(|c| *c == ErrorCategory::ResourceFailure)
                .unwrap_or(0) as u8,
            reason: reason as u8,
            flags: 0,
            _pad: 0,
            origin,
            position: 0,
        }
    }

    /// The same failure with `flag` set.
    pub const fn with_flag(mut self, flag: u8) -> MinimalFailure {
        self.flags |= flag;
        self
    }

    /// The reason code, if valid.
    pub const fn reason(&self) -> Option<Reason> {
        Reason::from_u8(self.reason)
    }

    /// The error category, if valid.
    pub fn category(&self) -> Option<ErrorCategory> {
        ErrorCategory::ALL.get(self.category as usize).copied()
    }

    /// The same failure arising at `origin`.
    pub const fn with_origin(mut self, origin: u64) -> MinimalFailure {
        self.origin = origin;
        self
    }

    /// The 24-bit SmallInteger payload: `category | reason << 8 | flags << 16` (ADR-018 A.1; the
    /// origin goes into the handle's `ORIGIN` slot).
    pub const fn pack(self) -> i64 {
        (self.category as i64) | ((self.reason as i64) << 8) | ((self.flags as i64) << 16)
    }

    /// The failure a payload written by [`pack`](Self::pack) denotes, with `origin` and
    /// `position` 0 (the caller reads the origin from the handle's `ORIGIN` slot, see
    /// [`with_origin`](Self::with_origin)), or `None` for a value outside the 24 bits.
    pub const fn unpack(packed: i64) -> Option<MinimalFailure> {
        if packed < 0 || packed >= (1_i64 << Self::PACKED_BITS) {
            return None;
        }
        Some(MinimalFailure {
            category: (packed & 0xFF) as u8,
            reason: ((packed >> 8) & 0xFF) as u8,
            flags: ((packed >> 16) & 0xFF) as u8,
            _pad: 0,
            origin: 0,
            position: 0,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Records (ADR-011 C.3)
// ---------------------------------------------------------------------------------------------

/// Lifecycle of a [`ChildRecord`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ChildState {
    /// Capacity reserved, nothing established (the slot is not yet a record).
    Reserved = 0,
    /// Accepted: the obligation exists; the process may not have run yet.
    Accepted = 1,
    /// The process has been stepped at least once.
    Running = 2,
    /// Settlement in progress (masked).
    Settling = 3,
    /// Settled; the record is about to be freed.
    Terminal = 4,
}

impl ChildState {
    const fn from_u8(v: u8) -> ChildState {
        match v {
            0 => ChildState::Reserved,
            1 => ChildState::Accepted,
            2 => ChildState::Running,
            3 => ChildState::Settling,
            _ => ChildState::Terminal,
        }
    }
}

/// The variant of a terminal outcome (§8.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OutcomeKind {
    /// Not settled yet.
    Pending = 0,
    /// The body returned a result admissible for repeated sharing.
    Succeeded = 1,
    /// An unhandled exception, a boundary violation of the result, or a fault.
    Failed = 2,
    /// Cancellation was delivered.
    Cancelled = 3,
}

impl OutcomeKind {
    const fn from_u8(v: u8) -> OutcomeKind {
        match v {
            1 => OutcomeKind::Succeeded,
            2 => OutcomeKind::Failed,
            3 => OutcomeKind::Cancelled,
            _ => OutcomeKind::Pending,
        }
    }

    /// The Symbol the handle's `STATE` slot carries.
    pub const fn state_symbol(self) -> &'static str {
        match self {
            OutcomeKind::Pending => "pending",
            OutcomeKind::Succeeded => "completed",
            OutcomeKind::Failed => "failed",
            OutcomeKind::Cancelled => "cancelled",
        }
    }
}

/// A settled outcome as the executor establishes it (ADR-011 C.3 "Settlement of a child").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// The result, validated for repeated sharing.
    Succeeded(Oop),
    /// A `FailureDescription`, a stand-in, or `Oop::NULL` when only the minimal record exists.
    Failed(Oop, MinimalFailure),
    /// A `CancellationDescription` or `Oop::NULL`.
    Cancelled(Oop),
}

impl Settled {
    /// The variant.
    pub const fn kind(&self) -> OutcomeKind {
        match self {
            Settled::Succeeded(_) => OutcomeKind::Succeeded,
            Settled::Failed(..) => OutcomeKind::Failed,
            Settled::Cancelled(_) => OutcomeKind::Cancelled,
        }
    }

    /// The payload oop (`Oop::NULL` when there is none).
    pub const fn payload(&self) -> Oop {
        match self {
            Settled::Succeeded(v) | Settled::Failed(v, _) | Settled::Cancelled(v) => *v,
        }
    }
}

/// The write-once terminal outcome of a child (§8.5): the payload is written before the kind
/// (Release) and read after it (Acquire), so a reader that sees a non-pending kind sees the
/// payload. Plain atomics only: a `Mutex` would allocate its lock lazily on first use, which on
/// this path is settlement (§27.6.8).
///
/// A failure's minimal record is kept whole: the packed 24 bits, and beside them the origin and
/// the position, which the packed form does not carry since M4.0 (ADR-018 A.1; the integrator's
/// note on `OutcomeSlot`). Settlement publishes the outcome it was given and never reads the
/// slot back, so this only keeps [`read`](Self::read) faithful.
#[derive(Debug)]
pub struct OutcomeSlot {
    kind: AtomicU8,
    payload: AtomicU64,
    minimal: AtomicU64,
    origin: AtomicU64,
    position: AtomicU64,
}

impl Default for OutcomeSlot {
    fn default() -> Self {
        OutcomeSlot::new()
    }
}

impl OutcomeSlot {
    /// Pending.
    pub fn new() -> OutcomeSlot {
        OutcomeSlot {
            kind: AtomicU8::new(OutcomeKind::Pending as u8),
            payload: AtomicU64::new(Oop::NULL.raw()),
            minimal: AtomicU64::new(0),
            origin: AtomicU64::new(0),
            position: AtomicU64::new(0),
        }
    }

    /// The variant written so far.
    pub fn kind(&self) -> OutcomeKind {
        OutcomeKind::from_u8(self.kind.load(Ordering::Acquire))
    }

    /// Writes the outcome once; `false` (and nothing changes) when one is already written.
    /// The settling worker is the only writer (ADR-011 C.3), so the check-then-write needs no
    /// further synchronisation; readers see the payload once they see the kind.
    pub fn write(&self, outcome: &Settled) -> bool {
        if self.kind() != OutcomeKind::Pending {
            return false;
        }
        self.payload
            .store(outcome.payload().raw(), Ordering::Release);
        if let Settled::Failed(_, minimal) = outcome {
            self.minimal.store(minimal.pack() as u64, Ordering::Release);
            self.origin.store(minimal.origin, Ordering::Release);
            self.position.store(minimal.position, Ordering::Release);
        }
        self.kind
            .compare_exchange(
                OutcomeKind::Pending as u8,
                outcome.kind() as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    fn payload(&self) -> Oop {
        Oop::from_raw(self.payload.load(Ordering::Acquire))
    }

    fn minimal(&self) -> MinimalFailure {
        let mut minimal =
            MinimalFailure::unpack(self.minimal.load(Ordering::Acquire) as i64).unwrap_or_default();
        minimal.origin = self.origin.load(Ordering::Acquire);
        minimal.position = self.position.load(Ordering::Acquire);
        minimal
    }

    /// The outcome, if written.
    pub fn read(&self) -> Option<Settled> {
        match self.kind() {
            OutcomeKind::Pending => None,
            OutcomeKind::Succeeded => Some(Settled::Succeeded(self.payload())),
            OutcomeKind::Failed => Some(Settled::Failed(self.payload(), self.minimal())),
            OutcomeKind::Cancelled => Some(Settled::Cancelled(self.payload())),
        }
    }

    /// Visits the payload oop (a GC root while the record lives).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        let mut oop = self.payload();
        visitor(&mut oop);
        self.payload.store(oop.raw(), Ordering::Release);
    }
}

/// How a child's result is delivered (§9, §4.18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultMode {
    /// A future result: validated for repeated sharing, observable by every holder.
    Repeated,
    /// A transfer result: published into escrow for the endpoint (WS-F2).
    Transfer(EndpointIdx),
}

/// The obligation of an independent child from acceptance to settlement (ADR-011 C.3).
#[derive(Debug)]
pub struct ChildRecord {
    /// Lifecycle ([`ChildState`]).
    pub state: AtomicU8,
    /// The write-once terminal outcome.
    pub outcome: OutcomeSlot,
    /// The external cancellation word shared with `Process.cancel`; delivery consumes it.
    pub requested: Arc<AtomicBool>,
    /// Whether a cancellation was ever requested (§8.1 stage 1): sticky, unlike `requested`,
    /// which the process consumes when the request is delivered — so an observer on another
    /// worker still sees the request while the target unwinds (ADR-011 A.2).
    pub cancel_recorded: AtomicBool,
    /// Observers parked on the outcome.
    pub waiters: WaitList,
    /// The `future_object` (a ledger root); settlement writes `STATE`/`OUTCOME` there.
    pub handle: Oop,
    /// The child's pid.
    pub pid: Pid,
    /// Logical identity from acceptance (Companion §2.2): the identity hash of the `Process`.
    pub hash: u32,
    /// Logical identity from acceptance: the object id, when one was taken.
    pub id: Option<ObjectId>,
    /// The pool the child is eligible for.
    pub pool: PoolId,
    /// The base priority band.
    pub base_priority: u8,
    /// The principal that controls the child through a `Task` (the creator).
    pub control_principal: Pid,
    /// The pid whose work the child is part of (slice WS-K77): its creator's origin, its own for
    /// a host-admitted process and an actor message (`Process::origin`). A host cancels what a
    /// process began by it ([`Ledger::request_cancel_descendants`]), the creators in between
    /// settled or not.
    pub origin: Pid,
    /// How the result is delivered.
    pub result_mode: ResultMode,
    /// The creating child, if the creator is itself a child (M4 scopes).
    pub parent: Option<ChildIdx>,
    /// The task scope whose fork this record is (ADR-018 E.2; `mt_core::ScopeIdx` since M4.0).
    pub scope: Option<ScopeIdx>,
    /// The fork's position in its scope (aggregation order, §27.6.6), when `scope` is set.
    pub position: u32,
    /// Whether the fork's scope keeps its settled forks in the order of settlement
    /// ([`Ledger::keep_settled`]), which its settlement then observes.
    pub in_order: bool,
    /// The next record of a scope's fork chain (ADR-018 E.2).
    pub settle_next: Option<ChildIdx>,
    /// The channel on which the child may offer restarts to its supervising process (§19.12.8;
    /// ADR-041 I.1): its own for a supervised future or task, its scope's for a supervised fork,
    /// `None` for an unsupervised child. Set by [`Ledger::supervise_child`].
    pub channel: Option<ChannelIdx>,
    /// The actor this record is a message of (ADR-017 A.2): the init message, a one-way send
    /// or a request; `None` for an independent child.
    pub actor: Option<ActorId>,
}

impl ChildRecord {
    /// The lifecycle state.
    pub fn state(&self) -> ChildState {
        ChildState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// Visits the record's oops.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.handle);
        self.outcome.trace(visitor);
    }
}

/// What `accept_child` needs to establish a record.
#[derive(Clone, Debug)]
pub struct ChildInit {
    /// The child's pid.
    pub pid: Pid,
    /// The handle object.
    pub handle: Oop,
    /// The cancellation word the child's `Process` will share.
    pub requested: Arc<AtomicBool>,
    /// Identity hash of the child's `Process` object.
    pub hash: u32,
    /// Object id, if taken.
    pub id: Option<ObjectId>,
    /// The pool.
    pub pool: PoolId,
    /// The base band.
    pub base_priority: u8,
    /// The controlling principal.
    pub control_principal: Pid,
    /// The origin (`ChildRecord::origin`): the creator's, or `pid` for a root.
    pub origin: Pid,
    /// The result mode.
    pub result_mode: ResultMode,
    /// The parent child, if any.
    pub parent: Option<ChildIdx>,
    /// The actor whose message the record is (set by [`Ledger::accept_message`]); `None` for an
    /// independent child.
    pub actor: Option<ActorId>,
}

/// A plain copy of a record's observable fields (what [`Ledger::child`] answers; the record
/// itself stays behind the slab lock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildInfo {
    /// Lifecycle.
    pub state: ChildState,
    /// The outcome kind written so far.
    pub outcome: OutcomeKind,
    /// The pid.
    pub pid: Pid,
    /// The handle.
    pub handle: Oop,
    /// The controlling principal.
    pub control_principal: Pid,
    /// The result mode.
    pub result_mode: ResultMode,
    /// Whether cancellation has been requested.
    pub cancel_requested: bool,
    /// Number of waiters.
    pub waiters: usize,
    /// The actor whose message the record is, if any.
    pub actor: Option<ActorId>,
}

/// Endpoint states (§4.18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EndpointState {
    /// Not yet ready.
    Pending = 0,
    /// Ready to be claimed.
    Ready = 1,
    /// Claimed once.
    Claimed = 2,
    /// Abandoned by the recipient (or by its termination).
    Abandoned = 3,
    /// Failed before readiness.
    Failed = 4,
    /// Cancelled.
    Cancelled = 5,
}

impl EndpointState {
    const fn from_u8(v: u8) -> EndpointState {
        match v {
            0 => EndpointState::Pending,
            1 => EndpointState::Ready,
            2 => EndpointState::Claimed,
            3 => EndpointState::Abandoned,
            4 => EndpointState::Failed,
            _ => EndpointState::Cancelled,
        }
    }

    /// Whether the endpoint can no longer change state (§4.18–4.20): `Claimed`, `Abandoned`,
    /// `Failed` or `Cancelled`, never `Pending` or `Ready`.
    pub const fn is_terminal(self) -> bool {
        !matches!(self, EndpointState::Pending | EndpointState::Ready)
    }

    /// The Symbol `transferState` answers.
    pub const fn symbol(self) -> &'static str {
        match self {
            EndpointState::Pending => "pending",
            EndpointState::Ready => "ready",
            EndpointState::Claimed => "claimed",
            EndpointState::Abandoned => "abandoned",
            EndpointState::Failed => "failed",
            EndpointState::Cancelled => "cancelled",
        }
    }
}

/// The receiving domain of an endpoint (`mt_authority::Domain` restricted to recipients; the
/// ledger does not depend on the authority crate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Recipient {
    /// A logical process (M2).
    Process(Pid),
    /// An actor (M3).
    Actor(ActorId),
}

/// A transfer endpoint from creation until the endpoint is terminal *and* its producer has
/// settled — taken its endpoint step ([`Ledger::settle_endpoint`]) or, never having taken it,
/// left the ledger (§4.20.4; ADR-011 C.3 and its fix notes of slice WS-K11). WS-F2 builds the
/// transfer protocol on it; slice 1 provides the record, acceptance and the automatic
/// abandonment of Companion §1.5.
#[derive(Debug)]
pub struct EndpointRecord {
    /// Lifecycle ([`EndpointState`]).
    pub state: AtomicU8,
    /// The receiving domain.
    pub recipient: Recipient,
    /// The producer child bound to this endpoint (one producer per endpoint).
    pub producer: Option<ChildIdx>,
    /// Whether the bound producer has taken its endpoint step at its settlement and kept the
    /// record ([`Ledger::settle_endpoint`]): its offer, if it made one, is behind it, so the
    /// record no longer waits for it (§4.20.4) and the side that makes the endpoint terminal
    /// frees it (slice WS-K11). `producer` stays, so the endpoint stays bound (ADR-011 C.6).
    pub producer_settled: bool,
    /// The offer channel of a supervised producer (§19.12.12; ADR-041 K), which is the producer's
    /// child record's: it goes with that record, and a stale index has no effect. Here, because the
    /// abandonment of a `Pending` endpoint closes it under the endpoints' lock, before which no child
    /// record may be read.
    pub channel: Option<ChannelIdx>,
    /// The transfer unit in escrow (`mt_authority::UnitId` as a raw id).
    pub unit: Option<u64>,
    /// The unit's region (`mt_authority::RegionId` as a raw id).
    pub region: Option<u64>,
    /// The root of the unit while `Ready` (a ledger root).
    pub root: Oop,
    /// A `FailureDescription` or a SmallInteger `MinimalFailure`.
    pub failure: Oop,
    /// Recipients parked on a claim.
    pub waiters: WaitList,
    /// The `transfer_receiver` handle.
    pub handle: Oop,
    /// Disposition chain (M4).
    pub disposition_next: Option<EndpointIdx>,
}

impl EndpointRecord {
    /// The lifecycle state.
    pub fn state(&self) -> EndpointState {
        EndpointState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// Visits the record's oops.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.root);
        visitor(&mut self.failure);
        visitor(&mut self.handle);
    }

    /// Whether the record still waits for its producer (§4.20.4: the bookkeeping that disposes
    /// of "any subsequently offered transfer result"): a producer is bound, has not taken its
    /// endpoint step ([`EndpointRecord::producer_settled`]) and has not settled by
    /// `child_settled`'s word — the producer that never takes the step, a child whose
    /// materialisation failed, is waited for until its record leaves the ledger.
    pub fn awaits_producer(&self, child_settled: impl Fn(ChildIdx) -> bool) -> bool {
        !self.producer_settled && self.producer.is_some_and(|p| !child_settled(p))
    }
}

/// What `accept_endpoint` needs.
#[derive(Clone, Copy, Debug)]
pub struct EndpointInit {
    /// The receiving domain.
    pub recipient: Recipient,
    /// The handle object.
    pub handle: Oop,
}

// ---------------------------------------------------------------------------------------------
// Slab
// ---------------------------------------------------------------------------------------------

#[derive(Debug)]
struct Entry<T> {
    generation: u32,
    value: Option<T>,
    next_free: Option<u32>,
}

/// The positions of the set bits of a bitmap word, lowest first: one step per set bit
/// (`trailing_zeros`, then the lowest set bit cleared), never one per bit position (slice
/// A16).
fn set_bits(mut word: u64) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        if word == 0 {
            return None;
        }
        let bit = word.trailing_zeros();
        word &= word - 1;
        count_walk_step();
        Some(bit)
    })
}

#[cfg(test)]
thread_local! {
    /// Steps the slab walks took on this thread, one per record visited: what the tests bound
    /// (slice A16).
    static WALK_STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts one step of a slab walk (tests only).
#[inline(always)]
fn count_walk_step() {
    #[cfg(test)]
    WALK_STEPS.with(|steps| steps.set(steps.get() + 1));
}

/// The live records of a slab, mutably, in slot order ([`Slab::iter_mut`]): the set bits of
/// each bitmap word, the entries iterator advanced to each in one step — a plain `next` when
/// the slot follows the last one visited, so a dense run costs what a scan of it would.
struct LiveMut<'a, T> {
    entries: std::slice::IterMut<'a, Entry<T>>,
    /// The slot of `entries`' next entry.
    front: usize,
    words: std::slice::Iter<'a, u64>,
    /// The set bits of the current word not visited yet.
    word: u64,
    /// The slot of the bit after the current word's last (64 × the words taken).
    word_base: usize,
}

impl<'a, T> Iterator for LiveMut<'a, T> {
    type Item = &'a mut T;

    fn next(&mut self) -> Option<&'a mut T> {
        loop {
            while self.word == 0 {
                self.word = *self.words.next()?;
                self.word_base += 64;
            }
            let slot = self.word_base - 64 + self.word.trailing_zeros() as usize;
            self.word &= self.word - 1;
            count_walk_step();
            let entry = if slot == self.front {
                self.entries.next()
            } else {
                self.entries.nth(slot - self.front)
            }?;
            self.front = slot + 1;
            debug_assert!(
                entry.value.is_some(),
                "slot {slot} marked live holds no record"
            );
            if let Some(value) = entry.value.as_mut() {
                return Some(value);
            }
        }
    }
}

/// A fixed-capacity vector with an intrusive free list and a generation per slot (ADR-011
/// C.3). Growth happens only through [`Slab::ensure_capacity`], which the ledger calls at
/// reservation time; inserting and removing never allocate.
///
/// A bitmap marks the slots that hold a record (slice A15, Foundation §29.1): every walk over
/// the live records — [`live_slots`](Self::live_slots), [`iter`](Self::iter),
/// [`iter_mut`](Self::iter_mut), [`sweep`](Self::sweep), and with them the collector's root
/// trace of the ledger — reads one word per 64 slots and takes one step per live record
/// (slice A16), so a slab that grew to a burst's peak costs a walk its live records and one
/// word read per 64 slots of the peak. Only [`insert_taken`](Self::insert_taken) and
/// [`remove`](Self::remove) fill or empty a slot, and each marks the bitmap; the walks check in
/// debug builds that the bitmap counts the live records and that every marked slot holds one.
///
/// A slot takes records under the generations up to `LAST_FREE_GENERATION` and **retires** then: it is
/// empty for good and in no free list, so that no index names two records, and every index fits where
/// it is packed ([`mt_core::INDEX_HALF_MAX`]). It is no part of the capacity either. It retires as its
/// last record goes, so that the live records and the capacity fall by one together, and a
/// reservation made before still has its slots.
#[derive(Debug)]
pub struct Slab<T> {
    entries: Vec<Entry<T>>,
    /// Bit `i % 64` of word `i / 64` is set while slot `i` holds a record; sized with
    /// `entries` by [`ensure_capacity`](Self::ensure_capacity) only.
    live_bits: Vec<u64>,
    free_head: Option<u32>,
    live: u32,
    /// The slots that have retired.
    retired: u32,
}

/// The last generation under which a slot of a [`Slab`] takes a record: half of what a packed index
/// can carry. The other half is for [`Slab::bump_generation`], since one record advances the
/// generation as often as a sequential lending grants it (ADR-018 B.7).
const LAST_FREE_GENERATION: u32 = INDEX_HALF_MAX / 2;

impl<T> Default for Slab<T> {
    fn default() -> Self {
        Slab::new()
    }
}

impl<T> Slab<T> {
    /// An empty slab with no capacity.
    pub const fn new() -> Slab<T> {
        Slab {
            entries: Vec::new(),
            live_bits: Vec::new(),
            free_head: None,
            live: 0,
            retired: 0,
        }
    }

    /// Marks `slot` as holding a record or not.
    fn mark(&mut self, slot: u32, live: bool) {
        let (word, bit) = (slot as usize / 64, slot % 64);
        if live {
            self.live_bits[word] |= 1 << bit;
        } else {
            self.live_bits[word] &= !(1 << bit);
        }
    }

    /// The slots that hold a record, in slot order: one read per 64 slots plus one step per
    /// live record.
    pub fn live_slots(&self) -> impl Iterator<Item = u32> + '_ {
        self.live_bits
            .iter()
            .enumerate()
            .flat_map(|(index, &word)| {
                let base = index as u32 * 64;
                set_bits(word).map(move |bit| base + bit)
            })
    }

    /// The slots the bitmap marks live (debug checks: it must equal [`len`](Self::len)).
    fn marked(&self) -> u32 {
        self.live_bits.iter().map(|word| word.count_ones()).sum()
    }

    /// Number of live records.
    pub fn len(&self) -> usize {
        self.live as usize
    }

    /// Whether no record lives.
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Number of slots (live plus free), without those that have retired.
    pub fn capacity(&self) -> usize {
        self.entries.len() - self.retired as usize
    }

    /// Grows the slab so that at least `total` records fit (outside acceptance).
    pub fn ensure_capacity(&mut self, total: usize) {
        while self.capacity() < total {
            let index = self.entries.len() as u32;
            self.entries.push(Entry {
                generation: 0,
                value: None,
                next_free: self.free_head,
            });
            self.free_head = Some(index);
        }
        self.live_bits.resize(self.entries.len().div_ceil(64), 0);
    }

    /// Stores `value` in a free slot and answers `(slot, generation)`; `None` when the slab
    /// is full (the caller reserved capacity, so this is a programming error there).
    pub fn insert(&mut self, value: T) -> Option<(u32, u32)> {
        let (slot, generation) = self.take_free()?;
        let filled = self.insert_taken(slot, generation, value);
        debug_assert!(filled, "a free slot is empty under its generation");
        Some((slot, generation))
    }

    /// The generation and record at `slot`, if it holds a live record (a walk over the slots).
    pub fn entry_at(&self, slot: u32) -> Option<(u32, &T)> {
        let entry = self.entries.get(slot as usize)?;
        entry.value.as_ref().map(|v| (entry.generation, v))
    }

    /// The record at `slot` if its generation is `generation`.
    pub fn get(&self, slot: u32, generation: u32) -> Option<&T> {
        let entry = self.entries.get(slot as usize)?;
        (entry.generation == generation)
            .then_some(entry.value.as_ref())
            .flatten()
    }

    /// The record at `slot`, mutably, if its generation is `generation`.
    pub fn get_mut(&mut self, slot: u32, generation: u32) -> Option<&mut T> {
        let entry = self.entries.get_mut(slot as usize)?;
        if entry.generation != generation {
            return None;
        }
        entry.value.as_mut()
    }

    /// Frees the record at `slot` (generation `generation`), advancing the slot's generation so
    /// that the stale index is recognised; answers the record. The slot retires when the next
    /// generation is beyond `LAST_FREE_GENERATION`.
    pub fn remove(&mut self, slot: u32, generation: u32) -> Option<T> {
        let entry = self.entries.get_mut(slot as usize)?;
        if entry.generation != generation {
            return None;
        }
        let value = entry.value.take()?;
        entry.generation += 1;
        if entry.generation <= LAST_FREE_GENERATION {
            entry.next_free = self.free_head;
            self.free_head = Some(slot);
        } else {
            self.retired += 1;
        }
        self.live -= 1;
        self.mark(slot, false);
        Some(value)
    }

    /// Visits every live record in slot order with its `(slot, generation)` and removes those
    /// for which `f` answers `true` (the slot's generation advances as in [`Slab::remove`]).
    /// Allocates nothing.
    pub fn sweep(&mut self, mut f: impl FnMut(u32, u32, &mut T) -> bool) {
        debug_assert_eq!(
            self.marked(),
            self.live,
            "the bitmap counts the live records"
        );
        for word_index in 0..self.live_bits.len() {
            // A copy: removing a record clears its bit, never another's.
            let word = self.live_bits[word_index];
            let base = word_index as u32 * 64;
            if word == u64::MAX {
                // A full word visits its 64 slots in a straight run, as the scan before the
                // bitmap did: a dense slab's sweep pays nothing for the bitmap (slice A16).
                for slot in base..base + 64 {
                    count_walk_step();
                    self.sweep_slot(slot, &mut f);
                }
            } else {
                for bit in set_bits(word) {
                    self.sweep_slot(base + bit, &mut f);
                }
            }
        }
    }

    /// One step of [`sweep`](Self::sweep): offers the record at the marked slot `slot` to `f`
    /// and removes it when `f` answers `true`. Inlined into both of the sweep's loops: a call
    /// per slot costs a dense sweep a fifth of its time (slice A16).
    #[inline(always)]
    fn sweep_slot(&mut self, slot: u32, f: &mut impl FnMut(u32, u32, &mut T) -> bool) {
        let entry = &mut self.entries[slot as usize];
        debug_assert!(
            entry.value.is_some(),
            "slot {slot} marked live holds no record"
        );
        let generation = entry.generation;
        if let Some(value) = entry.value.as_mut()
            && f(slot, generation, value)
        {
            self.remove(slot, generation);
        }
    }

    /// Takes a free slot out of the free list without storing anything in it and answers
    /// `(slot, generation)`: the index a later [`insert_taken`](Self::insert_taken) will answer,
    /// known before the record exists (a reservation's pre-assigned lease index, ADR-018 B.3
    /// step 4). `None` when no slot is free. Allocates nothing.
    pub fn take_free(&mut self) -> Option<(u32, u32)> {
        let index = self.free_head?;
        let entry = &mut self.entries[index as usize];
        self.free_head = entry.next_free.take();
        Some((index, entry.generation))
    }

    /// Stores `value` in a slot [`take_free`](Self::take_free) took, under the generation it
    /// answered; `false` (and nothing stored) when the slot holds a record or its generation
    /// moved. Allocates nothing.
    pub fn insert_taken(&mut self, slot: u32, generation: u32, value: T) -> bool {
        let Some(entry) = self.entries.get_mut(slot as usize) else {
            return false;
        };
        if entry.generation != generation || entry.value.is_some() {
            return false;
        }
        entry.value = Some(value);
        self.live += 1;
        self.mark(slot, true);
        true
    }

    /// Hands a slot [`take_free`](Self::take_free) took and nothing filled back to the free
    /// list (a reservation released before acceptance). Allocates nothing.
    pub fn put_free(&mut self, slot: u32) {
        if let Some(entry) = self.entries.get_mut(slot as usize)
            && entry.value.is_none()
        {
            entry.next_free = self.free_head;
            self.free_head = Some(slot);
        }
    }

    /// Advances the generation of the live record at `slot` (generation `generation`), keeping
    /// the record: every index naming the old generation reads as stale from now on, while the
    /// record and its slot stay reserved (the one lease record a sequential-lending operation
    /// reuses for every grant, ADR-018 B.7). Answers the new generation, `None` for a stale
    /// index and after the last generation that an index can carry. Allocates nothing.
    pub fn bump_generation(&mut self, slot: u32, generation: u32) -> Option<u32> {
        let entry = self.entries.get_mut(slot as usize)?;
        if entry.generation != generation || entry.value.is_none() || generation >= INDEX_HALF_MAX {
            return None;
        }
        entry.generation += 1;
        Some(entry.generation)
    }

    /// Gives every free slot `generation`, as if it had been used so often (`Ledger::age_free_slots`).
    #[cfg(any(test, debug_assertions))]
    fn age_free(&mut self, generation: u32) {
        let mut next = self.free_head;
        while let Some(slot) = next {
            let entry = &mut self.entries[slot as usize];
            entry.generation = generation;
            next = entry.next_free;
        }
    }

    /// Every live record, mutably, in slot order (the collector's root trace of the ledger):
    /// one step per live record, the empty slots between them skipped unread.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        debug_assert_eq!(
            self.marked(),
            self.live,
            "the bitmap counts the live records"
        );
        LiveMut {
            entries: self.entries.iter_mut(),
            front: 0,
            words: self.live_bits.iter(),
            word: 0,
            word_base: 0,
        }
    }

    /// Hands `see` every live record with its slot and generation, in slot order. It goes through the empty slots too.
    pub fn each_mut(&mut self, mut see: impl FnMut(u32, u32, &mut T)) {
        for (slot, entry) in self.entries.iter_mut().enumerate() {
            if let Some(value) = &mut entry.value {
                see(slot as u32, entry.generation, value);
            }
        }
    }

    /// Every live record in slot order (see [`iter_mut`](Self::iter_mut)).
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        debug_assert_eq!(
            self.marked(),
            self.live,
            "the bitmap counts the live records"
        );
        self.live_slots().filter_map(|slot| {
            let value = self.entries[slot as usize].value.as_ref();
            debug_assert!(value.is_some(), "slot {slot} marked live holds no record");
            value
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Ledger
// ---------------------------------------------------------------------------------------------

/// Published capacities (ADR-003 defaults; VM flags `--ledger-children`, `--ledger-endpoints`,
/// `--ledger-actors`, `--ledger-leases`, `--ledger-aggregates`, `--mailbox-capacity`;
/// Foundation §27.6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacities {
    /// Child records.
    pub children: u32,
    /// Endpoint records.
    pub endpoints: u32,
    /// Actor records (ADR-017 A.2): the actors that exist at once, accepting, closing or
    /// terminated and not yet reclaimed (ADR-017 amendment "M4 slice 0").
    pub actors: u32,
    /// Lease records (ADR-018 A.5, D.1): the live leases, borrows and allocation leases alike.
    pub leases: u32,
    /// Scope records, each carrying its operation's aggregate inline (ADR-018 A.5, D.1): the
    /// structured operations — task scopes, parallel collections, reductions — alive at once.
    pub aggregates: u32,
    /// The default mailbox capacity (Foundation §15.10, Companion §3.1; slice A14): the bound of
    /// a mailbox spawned without a capacity declaration, which admits by rejecting. Not a slab:
    /// an accepted message is a child record, and the default keeps one flooded mailbox from
    /// taking the child records other work needs.
    pub mailbox_default: u32,
}

impl Default for Capacities {
    fn default() -> Self {
        Capacities {
            children: 65_536,
            endpoints: 16_384,
            actors: 4_096,
            leases: 16_384,
            aggregates: 4_096,
            mailbox_default: 1_024,
        }
    }
}

/// What a compound acceptance will establish (§27.6.2). Widened in M4.0 (ADR-018 A.5): M2's
/// `u16` counts cannot describe a bulk plan, so children, endpoints and leases are `u32`; a
/// structured operation takes one scope record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Child records to accept.
    pub children: u32,
    /// Endpoint records to accept.
    pub endpoints: u32,
    /// Lease records to accept (ADR-018 B.2, D.2).
    pub leases: u32,
    /// Scope records to accept, each with its aggregate (ADR-018 E.2, D.2).
    pub scopes: u16,
}

impl Plan {
    /// One child, nothing else.
    pub const ONE_CHILD: Plan = Plan {
        children: 1,
        endpoints: 0,
        leases: 0,
        scopes: 0,
    };
    /// One endpoint, nothing else.
    pub const ONE_ENDPOINT: Plan = Plan {
        children: 0,
        endpoints: 1,
        leases: 0,
        scopes: 0,
    };
}

/// A reservation could not be made (§27.6.3): reported through the facility's pre-acceptance
/// failure path (`ResourceExhausted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionExhausted {
    /// `"children"`, `"endpoints"`, `"leases"` or `"scopes"`.
    pub kind: &'static str,
    /// Records requested.
    pub requested: u32,
    /// Records still available.
    pub available: u32,
}

impl fmt::Display for AdmissionExhausted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "admission exhausted: {} {} record(s) requested, {} available",
            self.requested, self.kind, self.available
        )
    }
}

impl std::error::Error for AdmissionExhausted {}

/// Reserved capacity (Companion §4.1–4.3): accepted record by record, released on drop.
#[derive(Debug)]
pub struct Reservation<'l> {
    ledger: &'l Ledger,
    children: u32,
    endpoints: u32,
    /// Lease capacity committed against [`Capacities::leases`] (ADR-018 A.5) and not yet
    /// accepted.
    leases: u32,
    /// The lease records' indices, pre-assigned at reservation in acceptance order (ADR-018
    /// B.3): the authority tables install the grants under them before
    /// [`Ledger::accept_lease`] fills the records, which answers them in this order.
    lease_slots: Vec<LeaseIdx>,
    /// How many of [`lease_slots`](Self::lease_slots) are accepted.
    leases_accepted: usize,
    /// Scope capacity committed against [`Capacities::aggregates`] (ADR-018 A.5), accepted by
    /// [`Ledger::accept_scope`].
    scopes: u16,
    /// The child shard the reserved children are accepted into.
    shard: usize,
}

impl Reservation<'_> {
    /// Child records still reserved.
    pub fn children(&self) -> u32 {
        self.children
    }

    /// Endpoint records still reserved.
    pub fn endpoints(&self) -> u32 {
        self.endpoints
    }

    /// Lease records still reserved (ADR-018 A.5).
    pub fn leases(&self) -> u32 {
        self.leases
    }

    /// The index the `i`-th lease of this reservation will have once accepted (ADR-018 B.3
    /// step 4: the grants are installed under it before the record exists); `None` past the
    /// reserved count. Indices are answered in acceptance order: [`Ledger::accept_lease`] fills
    /// them first to last.
    pub fn lease_idx(&self, i: usize) -> Option<LeaseIdx> {
        self.lease_slots.get(i).copied()
    }

    /// Every pre-assigned lease index, in acceptance order (accepted ones included).
    pub fn lease_indices(&self) -> &[LeaseIdx] {
        &self.lease_slots
    }

    /// Scope records still reserved (ADR-018 A.5).
    pub fn scopes(&self) -> u16 {
        self.scopes
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        let ledger = self.ledger;
        if self.children > 0 {
            let mut shard = lock(&ledger.children[self.shard]);
            shard.reserved = shard.reserved.saturating_sub(self.children);
            drop(shard);
            ledger
                .committed_children
                .fetch_sub(self.children, Ordering::AcqRel);
        }
        if self.endpoints > 0 {
            let mut endpoints = lock(&ledger.endpoints);
            endpoints.reserved = endpoints.reserved.saturating_sub(self.endpoints);
            drop(endpoints);
            ledger
                .committed_endpoints
                .fetch_sub(self.endpoints, Ordering::AcqRel);
        }
        if self.leases > 0 {
            // The pre-assigned slots nothing filled go back to the free list.
            let mut table = lock(&ledger.leases);
            for idx in &self.lease_slots[self.leases_accepted..] {
                table.slab.put_free(idx.slot);
            }
            table.reserved = table.reserved.saturating_sub(self.leases);
            drop(table);
            ledger
                .committed_leases
                .fetch_sub(self.leases, Ordering::AcqRel);
        }
        if self.scopes > 0 {
            ledger.release_scope_slots(u32::from(self.scopes));
            ledger
                .committed_scopes
                .fetch_sub(u32::from(self.scopes), Ordering::AcqRel);
        }
    }
}

/// Shards of the child records ([`Ledger`]): a power of two, so a slot's shard is its low bits.
pub const CHILD_SHARDS: usize = 16;

thread_local! {
    /// This thread's next child shard: a round-robin of its own, started at a per-thread offset,
    /// so that creators spread their records over the shards without sharing a counter.
    static NEXT_SHARD: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// The process-wide start of the per-thread rounds.
static SHARD_SEED: AtomicUsize = AtomicUsize::new(0);

/// The shard the current thread reserves its next child in.
fn next_child_shard() -> usize {
    NEXT_SHARD.with(|next| {
        let mut shard = next.get();
        if shard == usize::MAX {
            shard = SHARD_SEED.fetch_add(7, Ordering::Relaxed);
        }
        next.set(shard.wrapping_add(1));
        shard % CHILD_SHARDS
    })
}

/// One shard of the child records: the slab and the children reserved in it but not yet
/// accepted (so that acceptance finds a free slot without growing the slab).
#[derive(Debug, Default)]
struct ChildShard {
    slab: Slab<ChildRecord>,
    reserved: u32,
}

/// The endpoint records and the endpoints reserved but not yet accepted.
#[derive(Debug, Default)]
struct EndpointSlab {
    slab: Slab<EndpointRecord>,
    reserved: u32,
}

impl std::ops::Deref for EndpointSlab {
    type Target = Slab<EndpointRecord>;

    fn deref(&self) -> &Slab<EndpointRecord> {
        &self.slab
    }
}

impl std::ops::DerefMut for EndpointSlab {
    fn deref_mut(&mut self) -> &mut Slab<EndpointRecord> {
        &mut self.slab
    }
}

/// The shard of a global child slot and the slot within the shard.
fn split_slot(slot: u32) -> (usize, u32) {
    (slot as usize % CHILD_SHARDS, slot / CHILD_SHARDS as u32)
}

/// The global slot of `local` in `shard`.
fn join_slot(shard: usize, local: u32) -> u32 {
    local * CHILD_SHARDS as u32 + shard as u32
}

/// The answer of [`Ledger::request_cancel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelOutcome {
    /// The child has settled (or the index is stale): nothing to do.
    NoOpTerminal,
    /// The request is recorded; the caller wakes `pid` (ADR-011 B.4).
    Requested(Pid),
}

/// One entry of the attempt log (ADR-011 G requirement 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// Where.
    pub point: InjectionPoint,
    /// What class.
    pub class: AllocationClass,
    /// For which operation.
    pub operation: FaultOperation,
    /// Whether the step was allowed.
    pub granted: bool,
}

/// Entries the attempt log keeps (a preallocated ring; logging allocates nothing).
pub const ATTEMPT_LOG_LIMIT: usize = 256;

struct AttemptLog {
    entries: Vec<Attempt>,
    next: usize,
    total: usize,
}

/// The footprint snapshot of ADR-011 G requirement 6 (`ledgerCounts`, harness requirement
/// 10): comparable before and after an operation, so X-27.6.10-01 is one equality.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LedgerCounts {
    /// Live child records.
    pub children: u32,
    /// Child capacity.
    pub children_capacity: u32,
    /// Live endpoint records.
    pub endpoints: u32,
    /// Endpoint capacity.
    pub endpoints_capacity: u32,
    /// Endpoints `Pending`.
    pub pending_endpoints: u32,
    /// Endpoints `Ready`.
    pub ready_endpoints: u32,
    /// Endpoints `Abandoned`.
    pub abandoned_endpoints: u32,
    /// Units sent to managed discard (WS-F2 increments).
    pub discarded_units: u32,
    /// Child capacity reserved but not accepted.
    pub reserved_children: u32,
    /// Endpoint capacity reserved but not accepted.
    pub reserved_endpoints: u32,
    /// Live scope records: task scopes, collections and reductions (ADR-018 E.2).
    pub scopes: u32,
    /// Live lease records (ADR-018 B.2): active borrows and allocation leases, and those whose
    /// return is under way.
    pub leases: u32,
    /// Lease capacity (`--ledger-leases`).
    pub leases_capacity: u32,
    /// Lease capacity reserved but not accepted.
    pub reserved_leases: u32,
    /// Offer channels of supervised children and operations (ADR-041 I.1).
    pub offer_channels: u32,
    /// Offers reserved, pending or ended and not yet read by their processes (ADR-041 I.1).
    pub offers: u32,
}

/// The admission ledger (ADR-011 C.3, G).
pub struct Ledger {
    /// The child records in [`CHILD_SHARDS`] slabs, each behind its own lock.
    children: Box<[Mutex<ChildShard>]>,
    endpoints: Mutex<EndpointSlab>,
    /// The recipients of the live endpoint records by bucket of pids (slice A16), counted where
    /// a record is accepted and freed: a settling process whose bucket counts none receives no
    /// endpoint, and [`abandon_endpoints_of`](Self::abandon_endpoints_of) skips the sweep —
    /// which every member of a transfer collection's settlement otherwise took over every
    /// endpoint the collection holds. An endpoint's recipient is the process that created it
    /// (§4.18), so it is counted before that process can settle.
    endpoint_recipients: leases::HolderFilter,
    /// The lease records (ADR-018 B.2, D.1) with each holder's chain head; after the child
    /// shards and before the endpoints in the lock order (D.1).
    pub(crate) leases: Mutex<leases::LeaseTable>,
    /// The lease table's holders by bucket of pids, read without the lease lock (ADR-018 G.4).
    lease_holders: Arc<leases::HolderFilter>,
    capacities: Capacities,
    /// Children live or reserved: a reservation succeeds only while this stays within the
    /// capacity (§27.6.2–27.6.3), checked without a lock.
    committed_children: AtomicU32,
    /// Endpoints live or reserved.
    committed_endpoints: AtomicU32,
    /// Leases reserved (ADR-018 A.5; live ones from WS-A6).
    committed_leases: AtomicU32,
    /// Scope records live or reserved (ADR-018 A.5, E.2).
    committed_scopes: AtomicU32,
    /// The scope records (ADR-018 E.2; module `scopes`).
    scopes: Mutex<scopes::ScopeSlab>,
    /// The offer channels and the posted offers (ADR-041 I; module `offers`): the last lock in the
    /// lock order.
    offers: Mutex<offers::OfferTable>,
    /// The supervising processes of the live channels by bucket of pids: a process that supervised
    /// nothing terminates without the offers' lock.
    offer_supervisors: leases::HolderFilter,
    attempts: Mutex<AttemptLog>,
    /// Whether [`Ledger::check`] logs attempts (the `fault-injection` build, or a test).
    attempt_logging: AtomicBool,
    discarded_units: AtomicU32,
    /// The actor table (ADR-017 A.2).
    actors: ActorTable,
}

impl fmt::Debug for Ledger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ledger")
            .field("counts", &self.counts())
            .finish()
    }
}

impl Default for Ledger {
    fn default() -> Self {
        Ledger::new(Capacities::default())
    }
}

impl Ledger {
    /// An empty ledger with the given capacities; the slabs grow as reservations need them.
    pub fn new(capacities: Capacities) -> Ledger {
        let lease_holders = Arc::new(leases::HolderFilter::default());
        let ledger = Ledger {
            children: (0..CHILD_SHARDS)
                .map(|_| Mutex::new(ChildShard::default()))
                .collect(),
            endpoints: Mutex::new(EndpointSlab::default()),
            endpoint_recipients: leases::HolderFilter::default(),
            leases: Mutex::new(leases::LeaseTable::with_holders(Arc::clone(&lease_holders))),
            lease_holders,
            capacities,
            committed_children: AtomicU32::new(0),
            committed_endpoints: AtomicU32::new(0),
            committed_leases: AtomicU32::new(0),
            committed_scopes: AtomicU32::new(0),
            scopes: Mutex::new(scopes::ScopeSlab::default()),
            offers: Mutex::new(offers::OfferTable::default()),
            offer_supervisors: leases::HolderFilter::default(),
            attempts: Mutex::new(AttemptLog {
                entries: Vec::with_capacity(ATTEMPT_LOG_LIMIT),
                next: 0,
                total: 0,
            }),
            attempt_logging: AtomicBool::new(cfg!(feature = "fault-injection")),
            discarded_units: AtomicU32::new(0),
            actors: ActorTable::new(capacities.actors),
        };
        // A std mutex initialises its lock lazily on first use (a boxed pthread mutex on
        // macOS): touch every lock here so that none is first taken inside a settlement, which
        // allocates nothing (§27.6.8; the debug guard of `mt_heap::guard` would catch it).
        for shard in ledger.children.iter() {
            drop(lock(shard));
        }
        drop(lock(&ledger.endpoints));
        drop(lock(&ledger.scopes));
        drop(lock(&ledger.leases));
        drop(lock(&ledger.offers));
        drop(lock(&ledger.attempts));
        ledger
    }

    /// Switches the attempt log of [`Ledger::check`] on or off (on by default in the
    /// `fault-injection` build only: the log is a shared structure the production path does
    /// not need, ADR-011 G requirement 3).
    pub fn set_attempt_logging(&self, on: bool) {
        self.attempt_logging.store(on, Ordering::Release);
    }

    /// The shard lock of child slot `slot` and the slot within the shard.
    fn child_shard(&self, slot: u32) -> (MutexGuard<'_, ChildShard>, u32) {
        let (shard, local) = split_slot(slot);
        (lock(&self.children[shard]), local)
    }

    /// The published capacities.
    pub fn capacities(&self) -> Capacities {
        self.capacities
    }

    /// The fault hook with the attempt log (ADR-011 G requirements 1, 4): asks [`check`] and
    /// records `(point, class, operation, granted)`.
    pub fn check(
        &self,
        point: InjectionPoint,
        class: AllocationClass,
        operation: FaultOperation,
    ) -> Result<(), InjectedFailure> {
        let result = check(point, class, operation);
        if !self.attempt_logging.load(Ordering::Acquire) {
            return result;
        }
        let mut log = lock(&self.attempts);
        let attempt = Attempt {
            point,
            class,
            operation,
            granted: result.is_ok(),
        };
        if log.entries.len() < ATTEMPT_LOG_LIMIT {
            log.entries.push(attempt);
        } else {
            let at = log.next;
            log.entries[at] = attempt;
        }
        log.next = (log.next + 1) % ATTEMPT_LOG_LIMIT;
        log.total += 1;
        result
    }

    /// The attempts logged since the last [`clear_attempts`](Self::clear_attempts), oldest
    /// first (at most [`ATTEMPT_LOG_LIMIT`]).
    pub fn attempts(&self) -> Vec<Attempt> {
        let log = lock(&self.attempts);
        if log.entries.len() < ATTEMPT_LOG_LIMIT {
            return log.entries.clone();
        }
        let mut out = Vec::with_capacity(ATTEMPT_LOG_LIMIT);
        out.extend_from_slice(&log.entries[log.next..]);
        out.extend_from_slice(&log.entries[..log.next]);
        out
    }

    /// Attempts logged since creation, the ring's overflow included.
    pub fn attempt_total(&self) -> usize {
        lock(&self.attempts).total
    }

    /// Forgets the attempt log.
    pub fn clear_attempts(&self) {
        let mut log = lock(&self.attempts);
        log.entries.clear();
        log.next = 0;
        log.total = 0;
    }

    /// Commits `n` records against `capacity` in `committed` (lock-free); `Err(available)`
    /// when they do not fit.
    fn commit(committed: &AtomicU32, n: u32, capacity: u32) -> Result<(), u32> {
        let mut current = committed.load(Ordering::Acquire);
        loop {
            let total = current.saturating_add(n);
            if total > capacity {
                return Err(capacity.saturating_sub(current));
            }
            match committed.compare_exchange_weak(
                current,
                total,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(()),
                Err(actual) => current = actual,
            }
        }
    }

    /// Secures capacity for `plan` (§27.6.2–27.6.3): the counts are committed against the
    /// capacities without a lock, then the slab the records will be accepted into grows here,
    /// outside acceptance, under its own shard's lock. Lease and scope counts are committed
    /// against [`Capacities::leases`] and [`Capacities::aggregates`] (ADR-018 A.5, D.2); their
    /// records are accepted by the streams that add their slabs. All or none: a count that does
    /// not fit releases the ones committed before it.
    pub fn reserve(&self, plan: Plan) -> Result<Reservation<'_>, AdmissionExhausted> {
        let children = plan.children;
        let endpoints = plan.endpoints;
        let scopes = u32::from(plan.scopes);
        Self::commit(&self.committed_children, children, self.capacities.children).map_err(
            |available| AdmissionExhausted {
                kind: "children",
                requested: plan.children,
                available,
            },
        )?;
        if let Err(available) = Self::commit(
            &self.committed_endpoints,
            endpoints,
            self.capacities.endpoints,
        ) {
            self.committed_children
                .fetch_sub(children, Ordering::AcqRel);
            return Err(AdmissionExhausted {
                kind: "endpoints",
                requested: plan.endpoints,
                available,
            });
        }
        if let Err(available) =
            Self::commit(&self.committed_leases, plan.leases, self.capacities.leases)
        {
            self.committed_children
                .fetch_sub(children, Ordering::AcqRel);
            self.committed_endpoints
                .fetch_sub(endpoints, Ordering::AcqRel);
            return Err(AdmissionExhausted {
                kind: "leases",
                requested: plan.leases,
                available,
            });
        }
        if let Err(available) =
            Self::commit(&self.committed_scopes, scopes, self.capacities.aggregates)
        {
            self.committed_children
                .fetch_sub(children, Ordering::AcqRel);
            self.committed_endpoints
                .fetch_sub(endpoints, Ordering::AcqRel);
            self.committed_leases
                .fetch_sub(plan.leases, Ordering::AcqRel);
            return Err(AdmissionExhausted {
                kind: "scopes",
                requested: scopes,
                available,
            });
        }
        let shard = next_child_shard();
        if children > 0 {
            let mut child_shard = lock(&self.children[shard]);
            child_shard.reserved += children;
            let total = child_shard.slab.len() + child_shard.reserved as usize;
            child_shard.slab.ensure_capacity(total);
        }
        if endpoints > 0 {
            let mut slab = lock(&self.endpoints);
            slab.reserved += endpoints;
            let total = slab.slab.len() + slab.reserved as usize;
            slab.slab.ensure_capacity(total);
        }
        if scopes > 0 {
            self.reserve_scope_slots(scopes);
        }
        // The lease records' slots are taken now, so their indices are known before acceptance
        // (ADR-018 B.3: the grants are installed under them first); the slab and the holders'
        // chain heads grow here, outside acceptance, never at accept or return.
        let lease_slots = if plan.leases > 0 {
            self.take_lease_slots(plan.leases)
        } else {
            Vec::new()
        };
        Ok(Reservation {
            ledger: self,
            children: plan.children,
            endpoints: plan.endpoints,
            leases: plan.leases,
            lease_slots,
            leases_accepted: 0,
            scopes: plan.scopes,
            shard,
        })
    }

    /// Releases a reservation before acceptance (also what dropping it does).
    pub fn release(&self, reservation: Reservation<'_>) {
        drop(reservation);
    }

    /// Flips one reserved child into an `Accepted` record.
    ///
    /// # Panics
    ///
    /// When `reservation` holds no child capacity (a programming error, never exhaustion).
    pub fn accept_child(&self, reservation: &mut Reservation<'_>, init: ChildInit) -> ChildIdx {
        assert!(
            reservation.children > 0,
            "accept_child without a reserved child record"
        );
        // Slice WS-K77: every record's origin names a process (a driver's pid-0 anchor never
        // lends its own to what an invocation begins).
        debug_assert_ne!(
            init.origin,
            Pid(0),
            "a child record of origin 0 (pid {})",
            init.pid.0
        );
        let record = ChildRecord {
            state: AtomicU8::new(ChildState::Accepted as u8),
            outcome: OutcomeSlot::new(),
            requested: init.requested,
            cancel_recorded: AtomicBool::new(false),
            waiters: WaitList::new(),
            handle: init.handle,
            pid: init.pid,
            hash: init.hash,
            id: init.id,
            pool: init.pool,
            base_priority: init.base_priority,
            control_principal: init.control_principal,
            origin: init.origin,
            result_mode: init.result_mode,
            parent: init.parent,
            scope: None,
            position: 0,
            in_order: false,
            settle_next: None,
            channel: None,
            actor: init.actor,
        };
        let shard = reservation.shard;
        let mut child_shard = lock(&self.children[shard]);
        let (local, generation) = child_shard
            .slab
            .insert(record)
            .expect("reserved capacity is present");
        child_shard.reserved = child_shard.reserved.saturating_sub(1);
        drop(child_shard);
        reservation.children -= 1;
        ChildIdx::new(join_slot(shard, local), generation)
    }

    /// Flips one reserved endpoint into a `Pending` record.
    ///
    /// # Panics
    ///
    /// When `reservation` holds no endpoint capacity.
    pub fn accept_endpoint(
        &self,
        reservation: &mut Reservation<'_>,
        init: EndpointInit,
    ) -> EndpointIdx {
        assert!(
            reservation.endpoints > 0,
            "accept_endpoint without a reserved endpoint record"
        );
        let record = EndpointRecord {
            state: AtomicU8::new(EndpointState::Pending as u8),
            recipient: init.recipient,
            producer: None,
            producer_settled: false,
            channel: None,
            unit: None,
            region: None,
            root: Oop::NULL,
            failure: Oop::NULL,
            waiters: WaitList::new(),
            handle: init.handle,
            disposition_next: None,
        };
        let mut endpoints = lock(&self.endpoints);
        let (slot, generation) = endpoints
            .slab
            .insert(record)
            .expect("reserved capacity is present");
        endpoints.reserved = endpoints.reserved.saturating_sub(1);
        if let Recipient::Process(pid) = init.recipient {
            self.endpoint_recipients.add(pid);
        }
        drop(endpoints);
        reservation.endpoints -= 1;
        // An endpoint whose recipient is an actor refers to it until the record is freed: the
        // actor's record is not reclaimed meanwhile (ADR-017 amendment "M4 slice 0"; §4.20.4).
        if let Recipient::Actor(aid) = init.recipient {
            self.hold_actor(aid);
        }
        EndpointIdx::new(slot, generation)
    }

    /// A copy of the observable fields of child `idx`, or `None` for a stale index
    /// ("terminal, read the handle").
    pub fn child(&self, idx: ChildIdx) -> Option<ChildInfo> {
        self.with_child(idx, |r| ChildInfo {
            state: r.state(),
            outcome: r.outcome.kind(),
            pid: r.pid,
            handle: r.handle,
            control_principal: r.control_principal,
            result_mode: r.result_mode,
            cancel_requested: r.requested.load(Ordering::Acquire)
                || r.cancel_recorded.load(Ordering::Acquire),
            waiters: r.waiters.len(),
            actor: r.actor,
        })
    }

    /// Runs `f` on child `idx` under its shard's lock.
    pub fn with_child<R>(&self, idx: ChildIdx, f: impl FnOnce(&ChildRecord) -> R) -> Option<R> {
        let (shard, local) = self.child_shard(idx.slot);
        shard.slab.get(local, idx.generation).map(f)
    }

    /// Runs `f` on child `idx`, mutably, under its shard's lock.
    pub fn with_child_mut<R>(
        &self,
        idx: ChildIdx,
        f: impl FnOnce(&mut ChildRecord) -> R,
    ) -> Option<R> {
        let (mut shard, local) = self.child_shard(idx.slot);
        shard.slab.get_mut(local, idx.generation).map(f)
    }

    /// Records `pid` as waiting on child `idx` (at park); `false` for a stale index, in which
    /// case the caller reads the handle instead of parking.
    pub fn push_waiter(&self, idx: ChildIdx, pid: Pid) -> bool {
        self.with_child_mut(idx, |r| r.waiters.push(pid)).is_some()
    }

    /// As [`push_waiter`](Self::push_waiter), but a `pid` already among the waiters is not
    /// recorded twice (slice WS-K89: `futureWatch`, which a process repeats while it waits for
    /// events, registers once).
    pub fn push_waiter_once(&self, idx: ChildIdx, pid: Pid) -> bool {
        self.with_child_mut(idx, |r| {
            if !r.waiters.as_slice().contains(&pid) {
                r.waiters.push(pid);
            }
        })
        .is_some()
    }

    /// Marks the child as having run (the executor, at its first pick).
    pub fn mark_running(&self, idx: ChildIdx) {
        self.with_child(idx, |r| {
            let _ = r.state.compare_exchange(
                ChildState::Accepted as u8,
                ChildState::Running as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        });
    }

    /// Connects child `idx`, accepted and not yet scheduled, to `channel`: it is supervised
    /// (§19.12.8). Without effect on a stale index.
    pub fn supervise_child(&self, idx: ChildIdx, channel: ChannelIdx) {
        self.with_child_mut(idx, |r| r.channel = Some(channel));
    }

    /// The channel of child `idx`; `None` for an unsupervised child and a stale index.
    pub fn channel_of(&self, idx: ChildIdx) -> Option<ChannelIdx> {
        self.with_child(idx, |r| r.channel).flatten()
    }

    /// Records a request for the cancellation of the child of `r`, under its shard's lock, and then
    /// ends its pending offer (ADR-041 I.3): no answer is accepted after a request. The caller
    /// wakes the process afterwards; woken before, it would find its offer pending and park again.
    fn request_of(&self, r: &ChildRecord) {
        r.cancel_recorded.store(true, Ordering::Release);
        r.requested.store(true, Ordering::Release);
        if let Some(channel) = r.channel {
            self.withdraw_offer_of(channel, r.pid);
        }
    }

    /// `Task >> cancel` / `CancellationCapability >> cancel` (B.4): sets the shared request
    /// word and ends the child's pending offer; the caller wakes the pid so the request is
    /// delivered at its park.
    pub fn request_cancel(&self, idx: ChildIdx) -> CancelOutcome {
        self.with_child(idx, |r| {
            if r.state() == ChildState::Terminal {
                return CancelOutcome::NoOpTerminal;
            }
            self.request_of(r);
            CancelOutcome::Requested(r.pid)
        })
        .unwrap_or(CancelOutcome::NoOpTerminal)
    }

    /// A host's clean-up (`manytalk test` after a test that timed out or deadlocked): records a
    /// cancellation request, as [`request_cancel`](Self::request_cancel) does, in every live
    /// record that is no actor message and whose pid is `first` or later, and answers their pids
    /// for the caller to wake. Allocates (the answer); never called from a settlement.
    pub fn request_cancel_since(&self, first: Pid) -> Vec<Pid> {
        let mut pids = Vec::new();
        for shard in self.children.iter() {
            lock(shard).slab.sweep(|_, _, r| {
                if r.pid >= first && r.actor.is_none() && r.state() != ChildState::Terminal {
                    self.request_of(r);
                    pids.push(r.pid);
                }
                false
            });
        }
        pids
    }

    /// A host's clean-up after a test (`manytalk test`, slice WS-K77): records a cancellation
    /// request, as [`request_cancel`](Self::request_cancel) does, in every live record that is no
    /// actor message and whose origin ([`ChildRecord::origin`]) is `root`, `root`'s own record
    /// left out — what `root` began, its children's children included, whether or not the
    /// creators in between settled — and answers their pids for the caller to wake. An actor
    /// message starts an origin of its own, so what a turn began is never touched (the turn is
    /// the actor's business, D40). One sweep of the live records; allocates the answer; never
    /// called from a settlement.
    pub fn request_cancel_descendants(&self, root: Pid) -> Vec<Pid> {
        let mut pids = Vec::new();
        for shard in self.children.iter() {
            lock(shard).slab.sweep(|_, _, r| {
                if r.origin == root
                    && r.pid != root
                    && r.actor.is_none()
                    && r.state() != ChildState::Terminal
                {
                    self.request_of(r);
                    pids.push(r.pid);
                }
                false
            });
        }
        pids
    }

    /// The pid of child `idx`, if the record lives (the helper hint of B.5).
    pub fn producer_of(&self, idx: ChildIdx) -> Option<Pid> {
        self.with_child(idx, |r| r.pid)
    }

    /// Settlement (ADR-011 C.3, §27.6.8): writes the outcome once, hands the handle, the
    /// outcome and the record's pid to `publish` (which writes `STATE`, `OUTCOME` and, for a
    /// packed minimal record, `ORIGIN` into the handle — the pid is the origin of a packed
    /// cancellation, ADR-018 A.1), drains the waiters through `wake`, frees the record and with it
    /// the offer channel of a supervised future or task (§19.12.10).
    /// Allocation-free: the whole call runs inside a [`NoAllocZone`]. Answers `false` for a stale
    /// index (already settled).
    ///
    /// A task scope's fork that failed or was cancelled is published only once its scope carries
    /// the scope-cancellation condition (§10.5; ADR-018 D.3 as amended;
    /// [`cancel_for_member`](Self::cancel_for_member)): asserted here, in builds with debug
    /// assertions, for every such settlement. The record shares the scope's word
    /// ([`accept_fork`](Self::accept_fork)), so the look takes no lock of the scope's, which comes
    /// before this shard's (D.1).
    pub fn settle_child(
        &self,
        idx: ChildIdx,
        outcome: Settled,
        publish: impl FnOnce(Oop, &Settled, Pid),
        wake: impl FnOnce(&mut WaitList),
    ) -> bool {
        // Before the zone and the shard's lock: a panic allocates its message.
        debug_assert!(
            matches!(outcome, Settled::Succeeded(_))
                || self.with_child(idx, |r| {
                    r.scope.is_none() || r.requested.load(Ordering::Acquire)
                }) != Some(false),
            "the outcome of a fork that did not succeed is published before its scope carries the \
             scope-cancellation condition (§10.5; ADR-018 D.3)"
        );
        let _zone = NoAllocZone::enter();
        let (mut children, local) = self.child_shard(idx.slot);
        let Some(record) = children.slab.get_mut(local, idx.generation) else {
            return false;
        };
        record
            .state
            .store(ChildState::Settling as u8, Ordering::Release);
        record.outcome.write(&outcome);
        publish(record.handle, &outcome, record.pid);
        let mut waiters = std::mem::take(&mut record.waiters);
        // A fork's channel is its scope's, and goes with it.
        let channel = record.channel.filter(|_| record.scope.is_none());
        record
            .state
            .store(ChildState::Terminal as u8, Ordering::Release);
        children.slab.remove(local, idx.generation);
        drop(children);
        self.committed_children.fetch_sub(1, Ordering::AcqRel);
        if let Some(channel) = channel {
            self.free_channel(channel);
        }
        wake(&mut waiters);
        true
    }

    /// Companion §1.5, §4.20.4: the termination of `pid` abandons every endpoint bound to its
    /// domain that is still `Pending` or `Ready`; answers how many. For each one `on_abandoned`
    /// runs under the slab lock with the record (its state already `Abandoned`) and whether it
    /// was `Ready` — the caller writes the handle's state and sends a `Ready` unit to managed
    /// discard through the authority tables (WS-F2). Every endpoint of `pid` that is terminal
    /// afterwards and whose record no longer waits for its producer is freed
    /// ([`EndpointRecord::awaits_producer`]: no producer was ever bound, the producer has taken
    /// its endpoint step, or `producer_settled` says its child record is gone); the others stay
    /// for the late offer, and the producer's endpoint step frees them (§4.20.4;
    /// [`settle_endpoint`](Self::settle_endpoint)). Allocation-free; runs inside a
    /// [`NoAllocZone`].
    ///
    /// The termination has the effects of an explicit abandonment (§4.20.4, §4.20.2; ADR-041 K): the
    /// cancellation of every producer that had not published is requested
    /// ([`request_cancel`](Self::request_cancel)) and its pid handed to `wake`, both in the second
    /// pass below, with no ledger lock held. The endpoint is `Abandoned` before its producer can
    /// notice the request, and nothing here waits for a producer.
    ///
    /// ADR-018 D.1's lock order (actor → scope → child shard → lease → endpoint; slice WS-K12,
    /// ADR-028 O.4 item 1): `producer_settled` — the executor's reads a child shard — never runs
    /// under the slab lock. The sweep decides what the records say alone and keeps those bound
    /// to a producer that has not taken its endpoint step; only if it kept one does a second
    /// pass request the cancellations and ask `producer_settled` with no ledger lock held, a batch
    /// of at most sixteen at a time, and free, under the lock again, each whose producer has
    /// settled and whose record is still the one it read. A producer that takes its step
    /// between the two passes finds the record terminal and frees it itself, and the second
    /// pass then finds a stale index: the record is freed exactly once.
    pub fn abandon_endpoints_of(
        &self,
        pid: Pid,
        producer_settled: impl Fn(ChildIdx) -> bool,
        mut on_abandoned: impl FnMut(&mut EndpointRecord, bool),
        mut wake: impl FnMut(Pid),
    ) -> usize {
        let _zone = NoAllocZone::enter();
        // No endpoint record lives or is reserved, or none names `pid` (its bucket counts none):
        // nothing to sweep, and the settlement skips the shared lock (ADR-011 A.2, slice A16).
        if self.committed_endpoints.load(Ordering::Acquire) == 0
            || !self.endpoint_recipients.may_hold(pid)
        {
            return 0;
        }
        let mut abandoned = 0;
        let mut waiting = 0usize;
        {
            let mut endpoints = lock(&self.endpoints);
            endpoints.sweep(|_, _, record| {
                if record.recipient != Recipient::Process(pid) {
                    return false;
                }
                match record.state() {
                    EndpointState::Pending | EndpointState::Ready => {
                        let was_ready = record.state() == EndpointState::Ready;
                        record
                            .state
                            .store(EndpointState::Abandoned as u8, Ordering::Release);
                        // §19.12.12: no state shows an abandoned endpoint with a pending offer. The
                        // second pass requests the cancellation, which wakes the producer.
                        if let Some(channel) = record.channel.filter(|_| !was_ready) {
                            drop(self.close_channel(channel, Closing::Withdraw));
                        }
                        abandoned += 1;
                        on_abandoned(record, was_ready);
                    }
                    _ => {}
                }
                // The record's own word only: a bound producer that has not taken its step.
                let free = !record.awaits_producer(|_| false);
                if free {
                    self.committed_endpoints.fetch_sub(1, Ordering::AcqRel);
                    self.endpoint_recipients.remove(pid);
                } else {
                    waiting += 1;
                }
                free
            });
        }
        if waiting > 0 {
            self.cancel_or_free_after_producers(pid, &producer_settled, &mut wake);
        }
        abandoned
    }

    /// The termination sweep's second pass ([`abandon_endpoints_of`](Self::abandon_endpoints_of);
    /// ADR-018 D.1, slice WS-K12): the terminal records of `pid` still bound to a producer that
    /// has not taken its endpoint step are read under the slab lock in batches of
    /// `PRODUCER_BATCH`. With the lock released, the producers of a batch whose endpoints were
    /// abandoned before a publication are asked to cancel, the word first and then `wake`
    /// (§4.20.4, §4.20.2; ADR-041 K), and `producer_settled` is asked about every one. Each record
    /// whose producer has settled is freed under the lock again if it is still the record read —
    /// same generation, same producer, still waiting. Allocation-free: the batch lives on the
    /// stack.
    ///
    /// A record that names a region was published: its producer is past its offer and is not asked
    /// (a hold right after the publication shows such a record). Nor is the producer of a claimed
    /// endpoint. One whose endpoint the process had abandoned itself is asked a second time, which
    /// changes nothing (§8.4).
    fn cancel_or_free_after_producers(
        &self,
        pid: Pid,
        producer_settled: &impl Fn(ChildIdx) -> bool,
        wake: &mut impl FnMut(Pid),
    ) {
        let mut from = 0u32;
        loop {
            let mut batch = [None::<(u32, u32, ChildIdx, bool)>; PRODUCER_BATCH];
            let mut taken = 0;
            let mut next = None;
            {
                let endpoints = lock(&self.endpoints);
                for slot in endpoints.live_slots().filter(|&slot| slot >= from) {
                    let Some((generation, record)) = endpoints.entry_at(slot) else {
                        continue;
                    };
                    if record.recipient != Recipient::Process(pid)
                        || !record.state().is_terminal()
                        || record.producer_settled
                    {
                        continue;
                    }
                    let Some(producer) = record.producer else {
                        continue;
                    };
                    if taken == PRODUCER_BATCH {
                        next = Some(slot);
                        break;
                    }
                    let unpublished =
                        record.state() == EndpointState::Abandoned && record.region.is_none();
                    batch[taken] = Some((slot, generation, producer, unpublished));
                    taken += 1;
                }
            }
            // The producers, asked and read with no ledger lock held (D.1: a child shard before
            // the endpoints). A producer that settled meanwhile is a stale index: a no-op.
            let mut settled = [false; PRODUCER_BATCH];
            for (answer, entry) in settled.iter_mut().zip(&batch) {
                if let Some((_, _, producer, unpublished)) = *entry {
                    if unpublished
                        && let CancelOutcome::Requested(producer) = self.request_cancel(producer)
                    {
                        wake(producer);
                    }
                    *answer = producer_settled(producer);
                }
            }
            if settled.contains(&true) {
                let mut endpoints = lock(&self.endpoints);
                for (entry, _) in batch.iter().zip(settled).filter(|(_, settled)| *settled) {
                    let Some((slot, generation, producer, _)) = *entry else {
                        continue;
                    };
                    let still_waiting = endpoints
                        .get(slot, generation)
                        .is_some_and(|r| !r.producer_settled && r.producer == Some(producer));
                    if still_waiting && endpoints.remove(slot, generation).is_some() {
                        self.committed_endpoints.fetch_sub(1, Ordering::AcqRel);
                        self.endpoint_recipients.remove(pid);
                    }
                }
            }
            match next {
                Some(slot) => from = slot,
                None => return,
            }
        }
    }

    /// Records `pid` as waiting on endpoint `idx` (a claim on a `Pending` endpoint, §4.19.1);
    /// `false` for a stale index or an endpoint that left `Pending` meanwhile, in which case the
    /// caller re-reads the state instead of parking.
    pub fn push_endpoint_waiter(&self, idx: EndpointIdx, pid: Pid) -> bool {
        // Only a `Pending` endpoint takes waiters: the transitions out of `Pending` drain the
        // list under this lock, so a waiter pushed afterwards would never be woken (a lost wake
        // that two workers make possible, ADR-011 A.2).
        self.with_endpoint_mut(idx, |r| {
            if r.state() != EndpointState::Pending {
                return false;
            }
            r.waiters.push(pid);
            true
        })
        .unwrap_or(false)
    }

    /// [`push_endpoint_waiter`](Self::push_endpoint_waiter) of a process that may be on the list
    /// already: a wait that a posted offer ended leaves it there.
    pub fn push_endpoint_waiter_once(&self, idx: EndpointIdx, pid: Pid) -> bool {
        self.with_endpoint_mut(idx, |r| {
            if r.state() != EndpointState::Pending {
                return false;
            }
            if !r.waiters.as_slice().contains(&pid) {
                r.waiters.push(pid);
            }
            true
        })
        .unwrap_or(false)
    }

    /// Binds producer `child` to endpoint `idx` (one producer per endpoint, ADR-011 C.6): `true`
    /// when the endpoint was `Pending` and unbound, `false` otherwise or for a stale index. `channel`
    /// is the offer channel of a supervised producer (§19.12.12).
    pub fn bind_producer(
        &self,
        idx: EndpointIdx,
        child: ChildIdx,
        channel: Option<ChannelIdx>,
    ) -> bool {
        self.with_endpoint_mut(idx, |r| {
            if r.state() != EndpointState::Pending || r.producer.is_some() {
                return false;
            }
            r.producer = Some(child);
            r.channel = channel;
            true
        })
        .unwrap_or(false)
    }

    /// Whether a child record still lives (its producer has not settled).
    pub fn child_lives(&self, idx: ChildIdx) -> bool {
        self.with_child(idx, |_| ()).is_some()
    }

    /// Waits for a settlement another worker is running and makes everything it published
    /// visible to the caller: `settle_child` writes the handle's slots under its shard's lock,
    /// so taking every shard's lock once orders the caller after any settlement that has begun
    /// (ADR-011 A.2). An observer that found a handle half published — its `CHILD` already
    /// cleared, its `STATE` not yet terminal in the caller's view — re-reads the handle after
    /// this.
    pub fn settlement_barrier(&self) {
        for shard in self.children.iter() {
            drop(lock(shard));
        }
    }

    /// Runs `f` on endpoint `idx` under the slab lock.
    pub fn with_endpoint<R>(
        &self,
        idx: EndpointIdx,
        f: impl FnOnce(&EndpointRecord) -> R,
    ) -> Option<R> {
        lock(&self.endpoints).get(idx.slot, idx.generation).map(f)
    }

    /// Runs `f` on endpoint `idx`, mutably, under the slab lock.
    pub fn with_endpoint_mut<R>(
        &self,
        idx: EndpointIdx,
        f: impl FnOnce(&mut EndpointRecord) -> R,
    ) -> Option<R> {
        lock(&self.endpoints)
            .get_mut(idx.slot, idx.generation)
            .map(f)
    }

    /// Frees an endpoint record (once terminal and its producer settled, §4.20.4); an endpoint
    /// whose recipient is an actor releases its hold on the actor's record.
    pub fn free_endpoint(&self, idx: EndpointIdx) -> bool {
        let freed = lock(&self.endpoints).remove(idx.slot, idx.generation);
        let Some(record) = freed else {
            return false;
        };
        self.forget_endpoint(record);
        true
    }

    /// The bookkeeping of an endpoint record taken out of the slab: the committed count, and
    /// the recipient's — an actor's hold on its record released, a process's bucket counted down.
    fn forget_endpoint(&self, record: EndpointRecord) {
        self.committed_endpoints.fetch_sub(1, Ordering::AcqRel);
        match record.recipient {
            Recipient::Actor(aid) => {
                self.release_actor(aid, 1);
            }
            Recipient::Process(pid) => self.endpoint_recipients.remove(pid),
        }
    }

    /// The producer's endpoint step at its settlement, the last time it touches the record
    /// (§4.20.3–4.20.4; ADR-011 C.3 and its fix notes of slice WS-K11): `step` runs on the record
    /// under the slab lock — a failed or cancelled producer's transition of a `Pending` endpoint
    /// with its handle's writes, the caller's —, and then, under the same lock, a terminal
    /// endpoint's record is freed and any other is kept with
    /// [`producer_settled`](EndpointRecord::producer_settled) set, so that whichever side makes
    /// it terminal later — the claim, an abandonment, the recipient's termination — frees it.
    /// Either way the producer's offer is behind it, and nothing late remains for the record to
    /// wait for. Deciding both under one lock leaves no window between this step and
    /// [`settle_child`](Self::settle_child) in which a terminal transition finds the producer
    /// still bound and leaves the record to a producer that has passed it: a recipient
    /// terminating there left an `Abandoned` record nobody freed (slice WS-K11). The lock's
    /// critical section runs inside a [`NoAllocZone`] (§27.6.8); the freed record's bookkeeping
    /// follows outside it, as [`free_endpoint`](Self::free_endpoint)'s does. Answers `step`'s
    /// answer and whether the record was freed, or `None` for a stale index: the record went
    /// already — a terminal endpoint whose producer had settled, or a transfer collection's
    /// endpoint its owner disposed of.
    pub fn settle_endpoint<R>(
        &self,
        idx: EndpointIdx,
        step: impl FnOnce(&mut EndpointRecord) -> R,
    ) -> Option<(R, bool)> {
        let (answer, freed) = {
            let _zone = NoAllocZone::enter();
            let mut endpoints = lock(&self.endpoints);
            let record = endpoints.get_mut(idx.slot, idx.generation)?;
            let answer = step(record);
            if !record.state().is_terminal() {
                record.producer_settled = true;
                return Some((answer, false));
            }
            (answer, endpoints.remove(idx.slot, idx.generation))
        };
        if let Some(record) = freed {
            self.forget_endpoint(record);
        }
        Some((answer, true))
    }

    /// The last step of a terminal transition the recipient side makes outside its
    /// termination's sweep — a claim, an explicit abandonment (`mt-facilities`; §4.19.2,
    /// §4.20.2, §4.20.4): frees endpoint `idx` unless its record still waits for its producer
    /// ([`EndpointRecord::awaits_producer`]), whose endpoint step frees it then. Answers whether
    /// the record is gone: freed here or before — by the producer's step, which found the
    /// endpoint terminal —, or `false` while it waits for the producer. The producer's child
    /// record is read after the slab lock is released, so that no child shard is locked inside
    /// it (ADR-018 D.1 orders the child shards before the endpoints): a producer that takes its
    /// endpoint step meanwhile finds the endpoint terminal and frees the record itself, and the
    /// removal here is then a no-op on a stale index, so the record is freed exactly once.
    pub fn free_endpoint_once_settled(&self, idx: EndpointIdx) -> bool {
        let Some((settled, producer)) = self.with_endpoint(idx, |r| {
            debug_assert!(r.state().is_terminal(), "only a terminal endpoint is freed");
            (r.producer_settled, r.producer)
        }) else {
            return true;
        };
        if !settled && producer.is_some_and(|p| self.child_lives(p)) {
            return false;
        }
        self.free_endpoint(idx);
        true
    }

    /// Counts a unit sent to managed discard (WS-F2).
    pub fn note_discarded_unit(&self) {
        self.discarded_units.fetch_add(1, Ordering::Relaxed);
    }

    /// Gives every free slot of every slab `generation`, for a test at the end of the generations, which
    /// a slot reaches after 2³⁰ uses. In debug builds only.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn age_free_slots(&self, generation: u32) {
        for shard in &*self.children {
            lock(shard).slab.age_free(generation);
        }
        lock(&self.endpoints).slab.age_free(generation);
        lock(&self.leases).slab.age_free(generation);
        lock(&self.scopes).slab.age_free(generation);
        lock(&self.offers).age_free(generation);
    }

    /// How many slots of the children, the endpoints, the leases, the scopes and the offers have
    /// retired. In debug builds only.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn retired_slots(&self) -> [u32; 5] {
        let children = self.children.iter().map(|shard| lock(shard).slab.retired);
        [
            children.sum(),
            lock(&self.endpoints).slab.retired,
            lock(&self.leases).slab.retired,
            lock(&self.scopes).slab.retired,
            lock(&self.offers).retired(),
        ]
    }

    /// The footprint snapshot (`ledgerCounts`).
    pub fn counts(&self) -> LedgerCounts {
        let (children, reserved_children) =
            self.children
                .iter()
                .fold((0u32, 0u32), |(live, reserved), shard| {
                    let shard = lock(shard);
                    (live + shard.slab.len() as u32, reserved + shard.reserved)
                });
        // The scope lock and the lease lock each before the endpoint lock (D.1's order; the lease
        // table was read under the endpoint lock before slice WS-K12).
        let scopes = self.scope_count();
        let (leases, reserved_leases) = {
            let table = lock(&self.leases);
            (table.slab.len() as u32, table.reserved)
        };
        let (offer_channels, offers) = self.offer_counts();
        let endpoints = lock(&self.endpoints);
        let count_state =
            |s: EndpointState| endpoints.iter().filter(|e| e.state() == s).count() as u32;
        LedgerCounts {
            children,
            children_capacity: self.capacities.children,
            endpoints: endpoints.len() as u32,
            endpoints_capacity: self.capacities.endpoints,
            pending_endpoints: count_state(EndpointState::Pending),
            ready_endpoints: count_state(EndpointState::Ready),
            abandoned_endpoints: count_state(EndpointState::Abandoned),
            discarded_units: self.discarded_units.load(Ordering::Relaxed),
            reserved_children,
            reserved_endpoints: endpoints.reserved,
            scopes,
            leases,
            leases_capacity: self.capacities.leases,
            reserved_leases,
            offer_channels: offer_channels as u32,
            offers: offers as u32,
        }
    }

    /// Visits every oop the records hold (the ledger is a GC root, ADR-003).
    pub fn trace_roots(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.trace_roots_with(visitor, &mut actors::Strong);
    }

    /// [`trace_roots`](Self::trace_roots) for a collection that takes ephemeron roots (ADR-023
    /// D.4; slice WS-W2.3): every record as there, but an actor record that
    /// [`ActorRecord::is_collectable`] answers for is named to `ephemerons` — its reference the
    /// key, its behaviour, name, reporter and environment the value part — instead of being
    /// visited; [`Ledger::settle_actor_ephemerons`] takes what the collection found of them.
    pub fn trace_roots_with(
        &self,
        visitor: &mut dyn FnMut(&mut Oop),
        ephemerons: &mut dyn ActorEphemerons,
    ) {
        self.trace_all_but_actors(visitor);
        self.trace_actors(visitor, ephemerons);
    }

    /// Visits what the records of children, endpoints, scopes, leases and offers hold.
    fn trace_all_but_actors(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.each_held(&HashSet::new(), visitor);
    }

    /// The same without the records of the structured operations `tentative` and of their forks.
    pub fn each_held(&self, tentative: &HashSet<ScopeIdx>, visitor: &mut dyn FnMut(&mut Oop)) {
        for shard in self.children.iter() {
            for record in lock(shard).slab.iter_mut() {
                if !(record.scope).is_some_and(|scope| tentative.contains(&scope)) {
                    record.trace(visitor);
                }
            }
        }
        for record in lock(&self.endpoints).iter_mut() {
            record.trace(visitor);
        }
        self.trace_scopes(tentative, visitor);
        for record in lock(&self.leases).slab.iter_mut() {
            record.trace(visitor);
        }
        lock(&self.offers).trace(visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init(pid: u64, handle: i64) -> ChildInit {
        ChildInit {
            pid: Pid(pid),
            handle: Oop::small_integer(handle).unwrap(),
            requested: Arc::new(AtomicBool::new(false)),
            hash: 7,
            id: None,
            pool: PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(1),
            origin: Pid(1),
            result_mode: ResultMode::Repeated,
            parent: None,
            actor: None,
        }
    }

    #[test]
    fn wait_list_drains_without_reallocating() {
        let mut waiters = WaitList::new();
        assert!(waiters.is_empty());
        waiters.push(Pid(3));
        waiters.push(Pid(1));
        waiters.push(Pid(3));
        assert_eq!(waiters.len(), 3);
        assert_eq!(waiters.as_slice(), &[Pid(3), Pid(1), Pid(3)]);
        waiters.as_mut_slice().swap(0, 1);
        assert_eq!(waiters.as_slice(), &[Pid(1), Pid(3), Pid(3)]);
        let capacity = waiters.0.capacity();
        let drained: Vec<Pid> = waiters.drain().collect();
        assert_eq!(drained, vec![Pid(1), Pid(3), Pid(3)]);
        assert!(waiters.is_empty());
        assert_eq!(waiters.0.capacity(), capacity, "drain keeps the capacity");
        for _ in 0..capacity {
            waiters.push(Pid(9));
        }
        assert_eq!(
            waiters.0.capacity(),
            capacity,
            "refilling allocates nothing"
        );
        assert_eq!(WaitList::default().len(), 0);
    }

    #[test]
    fn injected_failure_names_point_class_and_operation() {
        let failure = InjectedFailure {
            point: InjectionPoint::BeforeCompoundAcceptance,
            class: AllocationClass::Admission,
            operation: FaultOperation::Any,
        };
        assert_eq!(
            failure.to_string(),
            "injected allocation failure: admission allocation at #beforeCompoundAcceptance"
        );
        assert_eq!(failure.reason(), Reason::AdmissionExhaustion);
        let specific = InjectedFailure {
            operation: FaultOperation::EscrowPublish,
            class: AllocationClass::Application,
            ..failure
        };
        assert_eq!(
            specific.to_string(),
            "injected allocation failure: application allocation at #beforeCompoundAcceptance during #escrowPublish"
        );
        assert_eq!(specific.reason(), Reason::ApplicationExhaustion);
    }

    #[test]
    fn counting_governor_fires_on_the_nth_match_per_pair() {
        let governor = CountingGovernor::for_operation(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::EscrowPublish,
            2,
        );
        let ask = |class, op| {
            FaultGovernor::should_fail(
                &governor,
                InjectionPoint::BeforeCompoundAcceptance,
                class,
                op,
            )
        };
        assert!(!ask(
            AllocationClass::Reporting,
            FaultOperation::EscrowPublish
        ));
        assert!(!ask(
            AllocationClass::Admission,
            FaultOperation::ChildCreate
        ));
        assert_eq!(governor.seen(), 0, "other pairs never advance the count");
        assert!(!ask(
            AllocationClass::Admission,
            FaultOperation::EscrowPublish
        ));
        assert!(ask(
            AllocationClass::Admission,
            FaultOperation::EscrowPublish
        ));
        assert!(!ask(
            AllocationClass::Admission,
            FaultOperation::EscrowPublish
        ));
        assert!(FaultGovernor::fired(&governor) && governor.seen() == 3);
        governor.reset();
        assert_eq!((governor.seen(), governor.fired()), (0, false));
        assert_eq!(
            (
                governor.point(),
                governor.class(),
                governor.operation(),
                governor.nth()
            ),
            (
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::EscrowPublish,
                2
            )
        );
        let any = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            1,
        );
        assert!(any.matches(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            FaultOperation::ChildCreate
        ));
        assert!(any.count_match());
    }

    #[test]
    #[should_panic(expected = "nth is 1-based")]
    fn counting_governor_rejects_zero() {
        let _ = CountingGovernor::new(
            InjectionPoint::AfterChildAcceptance,
            AllocationClass::Application,
            0,
        );
    }

    #[test]
    fn minimal_failures_pack_into_twenty_four_bits_with_an_unpacked_origin() {
        // ADR-018 A.1: the origin is a 48-bit pid and travels in the handle's ORIGIN slot; the
        // packed SmallInteger keeps category, reason and flags.
        let origin = Pid::LIMIT - 1;
        let failure = MinimalFailure::new(Reason::EncodingExhaustion, origin)
            .with_flag(flags::DETAIL_OMITTED)
            .with_flag(flags::MORE_FAILURES);
        assert_eq!(failure.origin, origin, "the record keeps the whole pid");
        let packed = failure.pack();
        assert!((0..(1_i64 << 24)).contains(&packed));
        assert!(
            Oop::small_integer(packed).is_some(),
            "a SmallInteger payload"
        );
        let back = MinimalFailure::unpack(packed).unwrap();
        assert_eq!(back.origin, 0, "the packed form drops the origin");
        assert_eq!(
            back.with_origin(origin),
            failure,
            "the ORIGIN slot restores it"
        );
        assert_eq!(back.reason(), Some(Reason::EncodingExhaustion));
        assert_eq!(back.category(), Some(ErrorCategory::ResourceFailure));
        assert_eq!(back.flags, flags::DETAIL_OMITTED | flags::MORE_FAILURES);
        assert_eq!(MinimalFailure::unpack(-1), None);
        assert_eq!(MinimalFailure::unpack(1 << 24), None);
        assert_eq!(
            std::mem::size_of::<MinimalFailure>(),
            24,
            "16 bytes before M4.0"
        );
        assert_eq!(
            MinimalFailure::new(Reason::VmFault, 1).pack(),
            MinimalFailure::new(Reason::VmFault, 2).pack(),
            "two origins, one packed value"
        );
        for reason in Reason::ALL {
            assert_eq!(Reason::from_u8(reason as u8), Some(reason));
            assert!(!reason.symbol().is_empty());
        }
        assert_eq!(Reason::from_u8(42), None);
        // ADR-019 B.12, L.7 as amended for ADR-T01 H3 (TESSERA): codes 7 and 8, a transaction's two
        // limits, and the first code past them is none.
        assert_eq!(Reason::ALL.len(), 9);
        assert_eq!(Reason::from_u8(7), Some(Reason::StepLimit));
        assert_eq!(Reason::StepLimit.symbol(), "stepLimit");
        assert_eq!(Reason::from_u8(8), Some(Reason::AllocationLimit));
        assert_eq!(Reason::AllocationLimit.symbol(), "allocationLimit");
        assert_eq!(Reason::from_u8(9), None);
        let limited = MinimalFailure::new(Reason::StepLimit, 5);
        assert_eq!(
            MinimalFailure::unpack(limited.pack()).and_then(|m| m.reason()),
            Some(Reason::StepLimit)
        );
        assert_eq!(
            MinimalFailure::default().reason(),
            Some(Reason::ApplicationExhaustion)
        );
        // The position is not part of the packed form.
        let positioned = MinimalFailure {
            position: 9,
            ..failure
        };
        assert_eq!(positioned.pack(), packed);
    }

    #[test]
    fn slab_generations_make_stale_indices_recognisable() {
        let mut slab: Slab<&str> = Slab::new();
        assert!(slab.is_empty() && slab.capacity() == 0);
        assert_eq!(
            slab.insert("full"),
            None,
            "no capacity without a reservation"
        );
        slab.ensure_capacity(2);
        assert_eq!(slab.capacity(), 2);
        let (a, ga) = slab.insert("a").unwrap();
        let (b, gb) = slab.insert("b").unwrap();
        assert_ne!(a, b);
        assert_eq!(slab.insert("c"), None);
        assert_eq!(slab.get(a, ga), Some(&"a"));
        assert_eq!(slab.remove(a, ga), Some("a"));
        assert_eq!(slab.remove(a, ga), None, "already freed");
        assert_eq!(slab.get(a, ga), None, "stale");
        let (a2, ga2) = slab.insert("a2").unwrap();
        assert_eq!(
            (a2, ga2),
            (a, ga + 1),
            "the slot is reused under the next generation"
        );
        assert_eq!(slab.get(a, ga), None);
        assert_eq!(slab.get_mut(a2, ga2), Some(&mut "a2"));
        assert_eq!(slab.len(), 2);
        assert_eq!(slab.iter().count(), 2);
        assert_eq!(slab.remove(b, gb), Some("b"));
        assert_eq!(slab.get(99, 0), None);
        slab.ensure_capacity(1);
        assert_eq!(slab.capacity(), 2, "never shrinks, grows only when asked");
    }

    #[test]
    fn a_slot_retires_after_its_last_generation() {
        let mut slab: Slab<u32> = Slab::new();
        slab.ensure_capacity(2);
        slab.age_free(LAST_FREE_GENERATION);
        // A record lives, and another is reserved.
        let (last, generation) = slab.insert(1).unwrap();
        assert_eq!(generation, LAST_FREE_GENERATION);
        let reserved = 1;
        assert!(slab.capacity() >= slab.len() + reserved);
        assert_eq!(slab.remove(last, generation), Some(1));
        assert_eq!((slab.len(), slab.capacity()), (0, 1), "both fell");
        assert!(slab.capacity() >= slab.len() + reserved);
        // Nothing names it any more, and it is never handed out.
        for generation in [generation, generation + 1, 0] {
            assert_eq!(slab.get(last, generation), None);
            assert_eq!(slab.remove(last, generation), None);
        }
        assert!(!slab.insert_taken(last, generation, 2));
        let (other, _) = slab.take_free().unwrap();
        assert_ne!(other, last);
        assert_eq!(slab.take_free(), None);
        slab.put_free(other);
        // Growth replaces it, and the walks pass it by.
        slab.ensure_capacity(3);
        assert_eq!(slab.capacity(), 3);
        let held: Vec<(u32, u32)> = (0..3).map(|v| slab.insert(v).unwrap()).collect();
        assert_eq!(slab.insert(3), None);
        assert!(held.iter().all(|&(slot, _)| slot != last));
        assert_eq!(slab.live_slots().count(), 3);
        assert_eq!((slab.iter().count(), slab.iter_mut().count()), (3, 3));
        // A sweep retires a slot as a removal does: `other`'s had its last generation, and the two new
        // ones have nearly all of theirs.
        slab.sweep(|_, _, _| true);
        assert_eq!((slab.len(), slab.capacity()), (0, 2));
    }

    #[test]
    fn the_generation_of_a_live_record_ends_where_an_index_does() {
        // ADR-018 B.7: the one record of a sequential lending, from the last generation that a slot is
        // taken under. The end of the range is refused, never passed.
        let mut slab: Slab<u32> = Slab::new();
        slab.ensure_capacity(1);
        slab.age_free(LAST_FREE_GENERATION);
        let (slot, generation) = slab.insert(1).unwrap();
        let next = slab.bump_generation(slot, generation).unwrap();
        assert_eq!(next, LAST_FREE_GENERATION + 1);
        assert!(LeaseIdx::new(slot, next).pack().is_some());
        slab.entries[slot as usize].generation = INDEX_HALF_MAX - 1;
        let last = slab.bump_generation(slot, INDEX_HALF_MAX - 1).unwrap();
        assert!(LeaseIdx::new(slot, last).pack().is_some());
        assert_eq!(slab.bump_generation(slot, last), None);
        assert_eq!(slab.get(slot, last), Some(&1), "the record stays");
        assert_eq!(slab.remove(slot, last), Some(1));
        assert_eq!((slab.len(), slab.capacity()), (0, 0), "retired");
    }

    #[test]
    fn the_live_bitmap_follows_every_insertion_and_removal() {
        // Slice A15: the walks read the bitmap, so it must name exactly the slots that hold a
        // record, through every path that fills or empties one.
        let mut slab: Slab<u32> = Slab::new();
        slab.ensure_capacity(200);
        let held: Vec<(u32, u32)> = (0..200).map(|v| slab.insert(v).unwrap()).collect();
        for (i, &(slot, generation)) in held.iter().enumerate() {
            if i % 50 != 0 {
                assert!(slab.remove(slot, generation).is_some());
            }
        }
        let mut live: Vec<u32> = held.iter().step_by(50).map(|&(slot, _)| slot).collect();
        live.sort_unstable();
        assert_eq!(slab.live_slots().collect::<Vec<_>>(), live);
        assert_eq!(slab.len(), 4);
        let in_order: Vec<u32> = live
            .iter()
            .map(|&slot| *slab.entry_at(slot).unwrap().1)
            .collect();
        assert_eq!(slab.iter().copied().collect::<Vec<_>>(), in_order);
        assert_eq!(slab.iter_mut().count(), 4);
        // A sweep removes through the bitmap and clears the bit.
        let gone = in_order[1];
        slab.sweep(|_, _, value| *value == gone);
        assert_eq!(slab.len(), 3);
        assert!(!slab.iter().any(|v| *v == gone));
        assert_eq!(slab.live_slots().count(), 3);
        // A taken slot is not live until it is filled; one handed back stays free.
        let (taken, generation) = slab.take_free().unwrap();
        assert!(!slab.live_slots().any(|s| s == taken));
        assert!(slab.insert_taken(taken, generation, 7));
        assert!(slab.live_slots().any(|s| s == taken));
        let (returned, _) = slab.take_free().unwrap();
        slab.put_free(returned);
        assert!(!slab.live_slots().any(|s| s == returned));
        // A generation bump keeps the record live; growth keeps every bit.
        let (slot, generation) = (taken, generation);
        assert!(slab.bump_generation(slot, generation).is_some());
        let before: Vec<u32> = slab.live_slots().collect();
        slab.ensure_capacity(1000);
        assert_eq!(slab.live_slots().collect::<Vec<_>>(), before);
        assert_eq!(slab.iter().count(), slab.len());
    }

    /// The steps the slab walks take on this thread while `f` runs.
    fn walk_steps(f: impl FnOnce()) -> u64 {
        let before = WALK_STEPS.with(|steps| steps.get());
        f();
        WALK_STEPS.with(|steps| steps.get()) - before
    }

    #[test]
    fn every_walk_takes_one_step_per_live_record() {
        // Slice A16, Foundation §29.1: a walk's work follows the live records, however the
        // survivors of a burst are scattered. 65 536 slots, one survivor per 64-slot word: a
        // walk that tests every bit position, or scans every slot, takes 65 536 steps here.
        let mut slab: Slab<u32> = Slab::new();
        slab.ensure_capacity(65_536);
        let held: Vec<(u32, u32)> = (0..65_536).map(|v| slab.insert(v).unwrap()).collect();
        for &(slot, generation) in &held {
            if slot % 64 != 17 {
                slab.remove(slot, generation).unwrap();
            }
        }
        assert_eq!(slab.len(), 1024);
        assert_eq!(
            walk_steps(|| assert_eq!(slab.live_slots().count(), 1024)),
            1024
        );
        assert_eq!(walk_steps(|| assert_eq!(slab.iter().count(), 1024)), 1024);
        assert_eq!(
            walk_steps(|| assert_eq!(slab.iter_mut().count(), 1024)),
            1024
        );
        assert_eq!(walk_steps(|| slab.sweep(|_, _, _| false)), 1024);
        assert!(
            slab.live_slots().all(|slot| slot % 64 == 17),
            "the survivors"
        );
        let in_slot_order: Vec<u32> = (0..1024)
            .map(|word| *slab.entry_at(word * 64 + 17).unwrap().1)
            .collect();
        assert_eq!(slab.iter().copied().collect::<Vec<_>>(), in_slot_order);
        // A full word is swept in a straight run: one step per slot, every slot live.
        let mut dense: Slab<u32> = Slab::new();
        dense.ensure_capacity(128);
        for v in 0..128 {
            dense.insert(v).unwrap();
        }
        assert_eq!(walk_steps(|| dense.sweep(|_, _, v| *v % 2 == 0)), 128);
        assert_eq!(dense.len(), 64);
        assert_eq!(walk_steps(|| assert_eq!(dense.iter_mut().count(), 64)), 64);
        assert!(dense.iter().all(|v| v % 2 == 1));
    }

    #[test]
    fn a_settlement_without_received_endpoints_skips_the_endpoint_sweep() {
        // Slice A16: the members of a transfer collection settle while its 1 000 endpoints,
        // received by the owner, live; each member's settlement used to sweep them all.
        let (owner, member) = (Pid(2), Pid(3));
        let ledger = Ledger::default();
        for _ in 0..1000 {
            let mut r = ledger
                .reserve(Plan {
                    endpoints: 1,
                    ..Plan::default()
                })
                .unwrap();
            ledger.accept_endpoint(
                &mut r,
                EndpointInit {
                    recipient: Recipient::Process(owner),
                    handle: Oop::NULL,
                },
            );
        }
        assert!(
            !ledger.endpoint_recipients.may_hold(member),
            "another bucket"
        );
        let abandon = |pid| ledger.abandon_endpoints_of(pid, |_| true, |_, _| {}, |_| {});
        assert_eq!(walk_steps(|| assert_eq!(abandon(member), 0)), 0);
        assert_eq!(walk_steps(|| assert_eq!(abandon(owner), 1000)), 1000);
        assert_eq!(ledger.counts().endpoints, 0);
        assert!(!ledger.endpoint_recipients.may_hold(owner), "counted down");
        // A record freed on its own is counted down too.
        let mut r = ledger
            .reserve(Plan {
                endpoints: 1,
                ..Plan::default()
            })
            .unwrap();
        let idx = ledger.accept_endpoint(
            &mut r,
            EndpointInit {
                recipient: Recipient::Process(owner),
                handle: Oop::NULL,
            },
        );
        assert!(ledger.endpoint_recipients.may_hold(owner));
        assert!(ledger.free_endpoint(idx));
        assert!(!ledger.endpoint_recipients.may_hold(owner));
    }

    #[test]
    fn a_root_trace_after_a_burst_visits_only_the_live_records() {
        // Slice A15, Foundation §29.1: after 10 000 children were accepted and all but three
        // settled, the root trace visits what three live records hold, as on a ledger that
        // never grew — and takes one walk step per live record (slice A16).
        let roots = |ledger: &Ledger| {
            let mut visited = 0usize;
            ledger.trace_roots(&mut |_| visited += 1);
            visited
        };
        let small = Ledger::default();
        for i in 0..3 {
            let mut r = small.reserve(Plan::ONE_CHILD).unwrap();
            small.accept_child(&mut r, init(10 + i, i as i64));
        }
        let burst = Ledger::default();
        let accepted: Vec<ChildIdx> = (0..10_000u64)
            .map(|i| {
                let mut r = burst.reserve(Plan::ONE_CHILD).unwrap();
                burst.accept_child(&mut r, init(10 + i, i as i64))
            })
            .collect();
        let result = Oop::small_integer(1).unwrap();
        for &idx in &accepted[3..] {
            assert!(burst.settle_child(idx, Settled::Succeeded(result), |_, _, _| {}, |_| {}));
        }
        assert_eq!(burst.counts().children, 3);
        assert!(roots(&small) > 0);
        assert_eq!(roots(&burst), roots(&small));
        assert_eq!(
            walk_steps(|| _ = roots(&burst)),
            3,
            "one step per live record"
        );
    }

    #[test]
    fn reservations_respect_capacities_and_release_on_drop() {
        let ledger = Ledger::new(Capacities {
            children: 2,
            endpoints: 1,
            ..Capacities::default()
        });
        let before = ledger.counts();
        let err = ledger
            .reserve(Plan {
                children: 3,
                ..Plan::default()
            })
            .unwrap_err();
        assert_eq!(
            err,
            AdmissionExhausted {
                kind: "children",
                requested: 3,
                available: 2
            }
        );
        assert_eq!(
            err.to_string(),
            "admission exhausted: 3 children record(s) requested, 2 available"
        );
        assert_eq!(
            ledger.counts(),
            before,
            "a refused reservation changes nothing"
        );
        let r = ledger
            .reserve(Plan {
                children: 2,
                endpoints: 1,
                ..Plan::default()
            })
            .unwrap();
        assert_eq!((r.children(), r.endpoints()), (2, 1));
        assert_eq!(ledger.counts().reserved_children, 2);
        assert_eq!(
            ledger.reserve(Plan::ONE_CHILD).unwrap_err().kind,
            "children"
        );
        assert_eq!(
            ledger.reserve(Plan::ONE_ENDPOINT).unwrap_err(),
            AdmissionExhausted {
                kind: "endpoints",
                requested: 1,
                available: 0
            }
        );
        ledger.release(r);
        assert_eq!(
            ledger.counts(),
            before,
            "released capacity is available again"
        );
        let mut r = ledger.reserve(Plan::ONE_CHILD).unwrap();
        let idx = ledger.accept_child(&mut r, init(5, 50));
        assert_eq!(r.children(), 0);
        let counts = ledger.counts();
        assert_eq!((counts.children, counts.reserved_children), (1, 0));
        assert_eq!(counts.children_capacity, 2);
        drop(r);
        assert_eq!(ledger.counts().reserved_children, 0);
        let info = ledger.child(idx).unwrap();
        assert_eq!(info.state, ChildState::Accepted);
        assert_eq!(info.outcome, OutcomeKind::Pending);
        assert_eq!(info.pid, Pid(5));
        assert_eq!(info.handle, Oop::small_integer(50).unwrap());
        assert!(!info.cancel_requested);
        assert_eq!(ledger.producer_of(idx), Some(Pid(5)));
        ledger.mark_running(idx);
        assert_eq!(ledger.child(idx).unwrap().state, ChildState::Running);
        assert_eq!(ledger.capacities().endpoints, 1);
        assert!(format!("{ledger:?}").contains("children: 1"));
    }

    #[test]
    #[should_panic(expected = "without a reserved child record")]
    fn accepting_beyond_the_reservation_is_a_programming_error() {
        let ledger = Ledger::default();
        let mut r = ledger.reserve(Plan::ONE_CHILD).unwrap();
        ledger.accept_child(&mut r, init(1, 1));
        ledger.accept_child(&mut r, init(2, 2));
    }

    #[test]
    fn settlement_publishes_once_wakes_waiters_frees_the_record_and_allocates_nothing() {
        let ledger = Ledger::default();
        let mut r = ledger.reserve(Plan::ONE_CHILD).unwrap();
        let idx = ledger.accept_child(&mut r, init(3, 30));
        assert!(ledger.push_waiter(idx, Pid(8)));
        assert!(ledger.push_waiter(idx, Pid(9)));
        assert_eq!(ledger.child(idx).unwrap().waiters, 2);
        let mut published = None;
        let mut woken = Vec::new();
        let result = Oop::small_integer(42).unwrap();
        // The guard is armed inside settle_child: a Rust allocation there would panic in debug
        // builds (mt_heap::guard); the closures below allocate nothing.
        let settled = ledger.settle_child(
            idx,
            Settled::Succeeded(result),
            |handle, outcome, pid| {
                assert_eq!(
                    pid,
                    Pid(3),
                    "the record's pid, the origin of a packed outcome"
                );
                published = Some((handle, *outcome));
            },
            |waiters| {
                for pid in waiters.drain() {
                    let _ = &mut woken;
                    woken_push(&mut woken, pid);
                }
            },
        );
        assert!(settled);
        assert_eq!(
            published,
            Some((Oop::small_integer(30).unwrap(), Settled::Succeeded(result)))
        );
        assert_eq!(woken, [Pid(8), Pid(9)]);
        assert_eq!(ledger.child(idx), None, "the record is freed");
        assert!(!ledger.push_waiter(idx, Pid(1)), "a stale index");
        assert!(!ledger.settle_child(idx, Settled::Cancelled(Oop::NULL), |_, _, _| {}, |_| {}));
        assert_eq!(ledger.request_cancel(idx), CancelOutcome::NoOpTerminal);
        assert_eq!(ledger.counts().children, 0);
        // The slot is reused under a new generation by the next acceptance in its shard (a
        // thread's reservations go round the shards).
        let later: Vec<ChildIdx> = (0..CHILD_SHARDS)
            .map(|_| {
                let mut r = ledger.reserve(Plan::ONE_CHILD).unwrap();
                ledger.accept_child(&mut r, init(4, 40))
            })
            .collect();
        let idx2 = *later
            .iter()
            .find(|i| i.slot == idx.slot)
            .expect("one acceptance lands in the freed slot");
        assert_eq!(idx2.generation, idx.generation + 1);
        assert_eq!(ledger.child(idx), None);
        assert!(ledger.child(idx2).is_some());
        assert_eq!(ledger.counts().children, CHILD_SHARDS as u32);
    }

    /// A push into a vector with spare capacity (the test preallocates) to show the closure
    /// shape; settlement itself never pushes.
    fn woken_push(out: &mut Vec<Pid>, pid: Pid) {
        if out.capacity() == 0 {
            out.reserve(8);
        }
        out.push(pid);
    }

    #[test]
    fn outcome_slots_are_write_once_and_failures_carry_the_minimal_record() {
        let slot = OutcomeSlot::new();
        assert_eq!(slot.kind(), OutcomeKind::Pending);
        assert_eq!(slot.read(), None);
        // The origin is a 48-bit pid that the packed form no longer carries (ADR-018 A.1): the
        // slot keeps it beside the packed bits, so the record reads back whole.
        let minimal = MinimalFailure {
            position: 42,
            ..MinimalFailure::new(Reason::VmFault, (1 << 40) + 3)
        };
        assert!(slot.write(&Settled::Failed(Oop::NULL, minimal)));
        assert!(!slot.write(&Settled::Succeeded(Oop::small_integer(1).unwrap())));
        assert_eq!(slot.read(), Some(Settled::Failed(Oop::NULL, minimal)));
        assert_eq!(slot.kind().state_symbol(), "failed");
        assert_eq!(OutcomeKind::Succeeded.state_symbol(), "completed");
        assert_eq!(OutcomeKind::Pending.state_symbol(), "pending");
        assert_eq!(OutcomeKind::Cancelled.state_symbol(), "cancelled");
        let cancelled = Settled::Cancelled(Oop::NULL);
        assert_eq!(cancelled.kind(), OutcomeKind::Cancelled);
        assert_eq!(cancelled.payload(), Oop::NULL);
        let mut visited = 0;
        slot.trace(&mut |_| visited += 1);
        assert_eq!(visited, 1);
        assert_eq!(OutcomeSlot::default().kind(), OutcomeKind::Pending);
    }

    #[test]
    fn cancellation_requests_share_the_process_word_and_wake_the_pid() {
        let ledger = Ledger::default();
        let word = Arc::new(AtomicBool::new(false));
        let mut r = ledger.reserve(Plan::ONE_CHILD).unwrap();
        let idx = ledger.accept_child(
            &mut r,
            ChildInit {
                requested: Arc::clone(&word),
                ..init(6, 60)
            },
        );
        assert_eq!(ledger.request_cancel(idx), CancelOutcome::Requested(Pid(6)));
        assert!(word.load(Ordering::Acquire), "the shared word is set");
        assert!(ledger.child(idx).unwrap().cancel_requested);
    }

    #[test]
    fn a_host_cancels_the_independent_children_from_a_pid_on() {
        let ledger = Ledger::default();
        let mut r = ledger
            .reserve(Plan {
                children: 4,
                ..Plan::default()
            })
            .unwrap();
        let before = ledger.accept_child(&mut r, init(4, 40));
        let child = ledger.accept_child(&mut r, init(6, 60));
        let message = ledger.accept_child(
            &mut r,
            ChildInit {
                actor: Some(ActorId {
                    slot: 0,
                    generation: 0,
                }),
                ..init(7, 70)
            },
        );
        let grandchild = ledger.accept_child(&mut r, init(9, 90));
        let mut pids = ledger.request_cancel_since(Pid(5));
        pids.sort();
        assert_eq!(pids, vec![Pid(6), Pid(9)], "actor messages are left alone");
        for (idx, requested) in [
            (before, false),
            (child, true),
            (message, false),
            (grandchild, true),
        ] {
            assert_eq!(ledger.child(idx).unwrap().cancel_requested, requested);
        }
    }

    #[test]
    fn a_host_cancels_what_a_process_began_never_what_a_turn_began() {
        // Slice WS-K77 (the reviews of a7ea1b0d and 669bff7e): the test's process 5 began 6,
        // which began 9; it sent 7, an actor message, whose turn began 8; 4 was begun by another
        // process; 11 was begun by 10, a child of 5 that settled and was freed: its origin is 5
        // all the same, and it is cancelled.
        let ledger = Ledger::default();
        let mut r = ledger
            .reserve(Plan {
                children: 7,
                ..Plan::default()
            })
            .unwrap();
        let begun = |pid: u64, handle: i64, creator: u64, origin: u64| ChildInit {
            control_principal: Pid(creator),
            origin: Pid(origin),
            ..init(pid, handle)
        };
        let root = ledger.accept_child(&mut r, begun(5, 50, 5, 5));
        let other = ledger.accept_child(&mut r, begun(4, 40, 1, 1));
        let child = ledger.accept_child(&mut r, begun(6, 60, 5, 5));
        let message = ledger.accept_child(
            &mut r,
            ChildInit {
                actor: Some(ActorId {
                    slot: 0,
                    generation: 0,
                }),
                ..begun(7, 70, 5, 7)
            },
        );
        let turns_task = ledger.accept_child(&mut r, begun(8, 80, 7, 7));
        let grandchild = ledger.accept_child(&mut r, begun(9, 90, 6, 5));
        let orphan = ledger.accept_child(&mut r, begun(11, 110, 10, 5));
        let mut pids = ledger.request_cancel_descendants(Pid(5));
        pids.sort();
        assert_eq!(pids, vec![Pid(6), Pid(9), Pid(11)]);
        for (idx, requested) in [
            (root, false),
            (other, false),
            (child, true),
            (message, false),
            (turns_task, false),
            (grandchild, true),
            (orphan, true),
        ] {
            assert_eq!(ledger.child(idx).unwrap().cancel_requested, requested);
        }
    }

    #[test]
    fn a_request_for_one_child_ends_its_offer_and_no_other() {
        // ADR-041 I.3 (F-34.3-684, F-34.3-738): the request of a task or a capability and the two
        // clean-ups of a host. The offer has ended when the caller learns whom to wake.
        type Request = fn(&Ledger, ChildIdx) -> Vec<Pid>;
        let requests: [Request; 3] = [
            |ledger, child| match ledger.request_cancel(child) {
                CancelOutcome::Requested(pid) => vec![pid],
                CancelOutcome::NoOpTerminal => Vec::new(),
            },
            |ledger, _| ledger.request_cancel_since(Pid(5)),
            |ledger, _| ledger.request_cancel_descendants(Pid(2)),
        ];
        for request in requests {
            for (in_cleanup, state) in [
                (false, OfferState::Withdrawn),
                (true, OfferState::Abandoned),
            ] {
                let ledger = Ledger::default();
                let mut r = ledger
                    .reserve(Plan {
                        children: 2,
                        ..Plan::default()
                    })
                    .unwrap();
                let post = |pid: u64, child: ChildIdx| {
                    let channel = ledger.open_channel(Pid(1));
                    ledger.supervise_child(child, channel);
                    assert_eq!(ledger.channel_of(child), Some(channel));
                    let word = (ledger.with_child(child, |r| Arc::clone(&r.requested))).unwrap();
                    let offer = (ledger.reserve_offer(channel, &word, in_cleanup)).unwrap();
                    let init = OfferInit {
                        process: Pid(pid),
                        in_cleanup,
                        description: Oop::NULL,
                    };
                    let posting = ledger.post_offer(channel, offer, init, &word);
                    assert_eq!(posting, Posting::Posted { wake: None });
                    offer
                };
                let other = ledger.accept_child(&mut r, init(4, 40));
                let child = ledger.accept_child(
                    &mut r,
                    ChildInit {
                        origin: Pid(2),
                        ..init(5, 50)
                    },
                );
                let (others, offer) = (post(4, other), post(5, child));
                assert_eq!(request(&ledger, child), [Pid(5)]);
                assert_eq!(ledger.offer_state(offer), Some(state));
                assert_eq!(ledger.offer_state(others), Some(OfferState::Pending));
                // The child ends, and its channel with it.
                assert!(ledger.take_ended_offer(offer).is_some());
                let outcome = Settled::Cancelled(Oop::NULL);
                assert!(ledger.settle_child(child, outcome, |_, _, _| {}, |_| {}));
                assert_eq!(ledger.offer_counts(), (1, 1));
                assert_eq!(ledger.channel_of(child), None);
            }
        }
    }

    #[test]
    fn endpoints_are_accepted_abandoned_by_termination_and_freed() {
        let ledger = Ledger::default();
        let mut r = ledger
            .reserve(Plan {
                endpoints: 3,
                ..Plan::default()
            })
            .unwrap();
        let handle = Oop::small_integer(1).unwrap();
        let a = ledger.accept_endpoint(
            &mut r,
            EndpointInit {
                recipient: Recipient::Process(Pid(2)),
                handle,
            },
        );
        let b = ledger.accept_endpoint(
            &mut r,
            EndpointInit {
                recipient: Recipient::Process(Pid(2)),
                handle,
            },
        );
        let c = ledger.accept_endpoint(
            &mut r,
            EndpointInit {
                recipient: Recipient::Actor(ActorId::new(1, 0)),
                handle,
            },
        );
        assert_eq!(r.endpoints(), 0);
        ledger.with_endpoint_mut(b, |e| {
            e.state
                .store(EndpointState::Claimed as u8, Ordering::Release)
        });
        ledger.with_endpoint_mut(c, |e| {
            e.state.store(EndpointState::Ready as u8, Ordering::Release)
        });
        let counts = ledger.counts();
        assert_eq!(
            (
                counts.endpoints,
                counts.pending_endpoints,
                counts.ready_endpoints
            ),
            (3, 1, 1)
        );
        // Recipient termination (§4.20.4): the pending `a` is abandoned; the claimed `b` is
        // terminal already. Both have a live producer bound, so both records stay (a late
        // offer must still find `Abandoned`); the callback sees `a` once, not ready.
        let producer = ChildIdx::new(5, 1);
        assert!(ledger.bind_producer(a, producer, None));
        assert!(
            !ledger.bind_producer(a, producer, None),
            "one producer per endpoint"
        );
        assert!(!ledger.bind_producer(b, producer, None), "b is not pending");
        ledger.with_endpoint_mut(b, |e| e.producer = Some(producer));
        let mut seen = Vec::new();
        assert_eq!(
            ledger.abandon_endpoints_of(
                Pid(2),
                |_| false,
                |record, was_ready| seen.push((record.state(), was_ready)),
                |_| panic!("no child record behind the producer"),
            ),
            1,
            "pending a; claimed b stays"
        );
        assert_eq!(seen, vec![(EndpointState::Abandoned, false)]);
        assert_eq!(
            ledger.with_endpoint(a, |e| e.state()),
            Some(EndpointState::Abandoned)
        );
        assert_eq!(
            ledger.with_endpoint(b, |e| e.state()),
            Some(EndpointState::Claimed)
        );
        assert_eq!(ledger.counts().abandoned_endpoints, 1);
        assert_eq!(ledger.counts().endpoints, 3);
        // Once the producer has settled, the terminal records of the dead recipient go.
        assert_eq!(
            ledger.abandon_endpoints_of(
                Pid(2),
                |_| true,
                |_, _| panic!("nothing to abandon"),
                |_| panic!("nobody to ask"),
            ),
            0
        );
        assert!(!ledger.free_endpoint(a), "already freed");
        assert_eq!(ledger.counts().endpoints, 1, "the actor's c remains");
        assert!(ledger.with_endpoint(b, |_| ()).is_none());
        assert!(!ledger.push_endpoint_waiter(a, Pid(9)), "stale index");
        // Only a `Pending` endpoint takes a waiter: a claimer finding `c` Ready re-reads the
        // state instead of parking (no lost wake across workers, ADR-011 A.2).
        assert!(!ledger.push_endpoint_waiter(c, Pid(9)), "c is ready");
        assert!(!ledger.child_lives(producer));
        ledger.note_discarded_unit();
        assert_eq!(ledger.counts().discarded_units, 1);
        assert_eq!(EndpointState::Ready.symbol(), "ready");
        let mut visited = 0;
        ledger.trace_roots(&mut |_| visited += 1);
        assert_eq!(
            visited, 3,
            "root, failure and handle of the remaining endpoint"
        );
    }

    /// An endpoint received by `recipient` and bound to the transfer-mode child `producer`, as
    /// `childCreate` leaves them (ADR-011 C.6).
    fn bound_endpoint(ledger: &Ledger, recipient: Pid, producer: Pid) -> (EndpointIdx, ChildIdx) {
        let mut r = ledger
            .reserve(Plan {
                children: 1,
                endpoints: 1,
                ..Plan::default()
            })
            .unwrap();
        let endpoint = ledger.accept_endpoint(
            &mut r,
            EndpointInit {
                recipient: Recipient::Process(recipient),
                handle: Oop::NULL,
            },
        );
        let child = ledger.accept_child(
            &mut r,
            ChildInit {
                result_mode: ResultMode::Transfer(endpoint),
                ..init(producer.0, 1)
            },
        );
        assert!(ledger.bind_producer(endpoint, child, None));
        (endpoint, child)
    }

    /// The producer's offer as the ledger sees it (§4.18.3, §4.20.2): a `Pending` endpoint
    /// becomes `Ready`; a late offer finds the record terminal and its unit goes to managed
    /// discard.
    fn offer(ledger: &Ledger, endpoint: EndpointIdx) {
        let published = ledger
            .with_endpoint_mut(endpoint, |r| {
                let pending = r.state() == EndpointState::Pending;
                if pending {
                    r.state.store(EndpointState::Ready as u8, Ordering::Release);
                }
                pending
            })
            .expect("an offer finds the record (§4.20.4)");
        if !published {
            ledger.note_discarded_unit();
        }
    }

    /// The recipient's termination as the executor sweeps it (§4.20.4): the producer has settled
    /// once its child record is gone.
    fn terminate(ledger: &Ledger, recipient: Pid) -> usize {
        ledger.abandon_endpoints_of(recipient, |p| !ledger.child_lives(p), |_, _| {}, |_| {})
    }

    #[test]
    fn a_recipient_terminating_between_the_producers_endpoint_step_and_its_settlement_frees_it() {
        // Slice WS-K11, the release gate's finding at 63 workers: the producer published and
        // kept its `Ready` record at its endpoint step, and its recipient terminated before the
        // producer's child record settled. The sweep abandoned the record but found the child
        // still live, so it kept the record for a late offer — and the producer, past its
        // endpoint step, never came back to it: one `Abandoned` record lived for good. The step
        // now marks the record its producer's no longer under the lock it decides in.
        let (recipient, producer) = (Pid(2), Pid(3));
        let ledger = Ledger::default();
        let (endpoint, child) = bound_endpoint(&ledger, recipient, producer);
        offer(&ledger, endpoint);
        assert_eq!(
            ledger.settle_endpoint(endpoint, |r| r.state()),
            Some((EndpointState::Ready, false)),
            "a Ready endpoint keeps its record for the claim"
        );
        assert_eq!(terminate(&ledger, recipient), 1);
        assert!(ledger.settle_child(child, Settled::Succeeded(Oop::NULL), |_, _, _| {}, |_| {}));
        let counts = ledger.counts();
        assert_eq!(
            (counts.endpoints, counts.abandoned_endpoints),
            (0, 0),
            "no endpoint record outlives both its recipient and its producer"
        );
        assert_eq!(ledger.committed_endpoints.load(Ordering::Acquire), 0);
        assert!(!ledger.endpoint_recipients.may_hold(recipient));
        // A step on a record that went already answers a stale index; a recipient's free of
        // one finds it gone.
        assert_eq!(ledger.settle_endpoint(endpoint, |_| ()), None);
        assert!(ledger.free_endpoint_once_settled(endpoint));
        assert_eq!(ledger.committed_endpoints.load(Ordering::Acquire), 0);
    }

    #[test]
    fn a_receiving_process_that_ends_withdraws_the_offer_with_the_endpoint_and_then_asks() {
        // §19.12.12, ADR-041 K: the sweep's first pass ends the producer's offer in the event that
        // abandons the endpoint; its second sets the word and wakes. Nothing is posted afterwards.
        for (in_cleanup, ending) in [
            (false, OfferState::Withdrawn),
            (true, OfferState::Abandoned),
        ] {
            let (recipient, producer) = (Pid(2), Pid(3));
            let ledger = Ledger::default();
            let (endpoint, child) = bound_endpoint(&ledger, recipient, producer);
            let channel = ledger.open_channel(recipient);
            ledger.supervise_child(child, channel);
            ledger.with_endpoint_mut(endpoint, |r| r.channel = Some(channel));
            let word = ledger
                .with_child(child, |r| Arc::clone(&r.requested))
                .expect("the child lives");
            let init = OfferInit {
                process: producer,
                in_cleanup,
                description: Oop::NULL,
            };
            let offer =
                (ledger.reserve_offer(channel, &word, in_cleanup)).expect("the channel is open");
            let posting = ledger.post_offer(channel, offer, init, &word);
            assert!(matches!(posting, Posting::Posted { .. }));
            let woken = Cell::new(None);
            let abandoned = ledger.abandon_endpoints_of(
                recipient,
                |p| !ledger.child_lives(p),
                |record, _| {
                    assert_eq!(record.state(), EndpointState::Abandoned);
                    assert_eq!(ledger.offer_state(offer), Some(ending), "one event");
                    assert!(!word.load(Ordering::Acquire), "the word follows");
                    // A producer that arrives here is cancelled as one that waited is.
                    let refused = if in_cleanup {
                        Refusal::Lapsed
                    } else {
                        Refusal::Cancelled
                    };
                    let look = ledger.offer_refusal(channel, &word, in_cleanup);
                    assert_eq!(look, Some(refused));
                },
                |pid| {
                    assert!(
                        word.load(Ordering::Acquire),
                        "the word is there when it wakes"
                    );
                    woken.set(Some(pid));
                },
            );
            assert_eq!((abandoned, woken.get()), (1, Some(producer)));
            assert!(!ledger.channel_is_open(channel));
            assert!(ledger.reserve_offer(channel, &word, in_cleanup).is_err());
        }
    }

    #[test]
    fn every_interleaving_of_producer_and_recipient_frees_the_endpoint_record_exactly_once() {
        // The invariant of §4.20.4's bookkeeping (slice WS-K11): the record lives while its
        // producer may still offer, and no endpoint record outlives both its recipient and its
        // producer. Every interleaving of a producer's script — it offers, takes its endpoint
        // step and settles, or fails before offering — with a recipient's — it terminates, or
        // claims or abandons first — ends with the record freed exactly once.
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Action {
            Offer,
            EndpointStep { failed: bool },
            Settle,
            Claim,
            Abandon,
            Terminate,
        }
        fn interleavings(a: &[Action], b: &[Action]) -> Vec<Vec<Action>> {
            match (a.split_first(), b.split_first()) {
                (None, _) => vec![b.to_vec()],
                (_, None) => vec![a.to_vec()],
                (Some((&x, a_rest)), Some((&y, b_rest))) => {
                    let mut all = Vec::new();
                    for (first, rest) in
                        [(x, interleavings(a_rest, b)), (y, interleavings(a, b_rest))]
                    {
                        for tail in rest {
                            let mut schedule = vec![first];
                            schedule.extend(tail);
                            all.push(schedule);
                        }
                    }
                    all
                }
            }
        }
        let (recipient, producer) = (Pid(2), Pid(3));
        let producers: [&[Action]; 2] = [
            &[
                Action::Offer,
                Action::EndpointStep { failed: false },
                Action::Settle,
            ],
            &[Action::EndpointStep { failed: true }, Action::Settle],
        ];
        let recipients: [&[Action]; 3] = [
            &[Action::Terminate],
            &[Action::Claim, Action::Terminate],
            &[Action::Abandon, Action::Terminate],
        ];
        let mut schedules = 0;
        for script in producers {
            for other in recipients {
                for schedule in interleavings(script, other) {
                    schedules += 1;
                    let ledger = Ledger::default();
                    let (endpoint, child) = bound_endpoint(&ledger, recipient, producer);
                    let mut producer_stepped = false;
                    for &step in &schedule {
                        match step {
                            Action::Offer => offer(&ledger, endpoint),
                            Action::EndpointStep { failed } => {
                                producer_stepped = true;
                                ledger.settle_endpoint(endpoint, |r| {
                                    if failed && r.state() == EndpointState::Pending {
                                        r.state
                                            .store(EndpointState::Failed as u8, Ordering::Release);
                                    }
                                });
                            }
                            Action::Settle => {
                                let outcome = Settled::Succeeded(Oop::NULL);
                                assert!(ledger.settle_child(child, outcome, |_, _, _| {}, |_| {}));
                            }
                            // The facilities' claim and abandonment: the transition, then the
                            // free unless the record waits for its producer.
                            Action::Claim | Action::Abandon => {
                                let to = if step == Action::Claim {
                                    EndpointState::Claimed
                                } else {
                                    EndpointState::Abandoned
                                };
                                let accepted = ledger
                                    .with_endpoint_mut(endpoint, |r| {
                                        let accepts = match to {
                                            EndpointState::Claimed => {
                                                r.state() == EndpointState::Ready
                                            }
                                            _ => !r.state().is_terminal(),
                                        };
                                        if accepts {
                                            r.state.store(to as u8, Ordering::Release);
                                        }
                                        accepts
                                    })
                                    .unwrap_or(false);
                                if accepted {
                                    ledger.free_endpoint_once_settled(endpoint);
                                }
                            }
                            Action::Terminate => {
                                terminate(&ledger, recipient);
                            }
                        }
                        if !producer_stepped {
                            assert!(
                                ledger.with_endpoint(endpoint, |_| ()).is_some(),
                                "{schedule:?}: the record waits for the producer (§4.20.4)"
                            );
                        }
                    }
                    let counts = ledger.counts();
                    assert_eq!(
                        (counts.endpoints, counts.children),
                        (0, 0),
                        "{schedule:?}: no endpoint record outlives both its recipient and its \
                         producer"
                    );
                    assert_eq!(
                        ledger.committed_endpoints.load(Ordering::Acquire),
                        0,
                        "{schedule:?}: freed exactly once"
                    );
                    assert!(
                        !ledger.endpoint_recipients.may_hold(recipient),
                        "{schedule:?}"
                    );
                }
            }
        }
        assert_eq!(schedules, 4 + 10 + 10 + 3 + 6 + 6);
    }

    #[test]
    fn the_termination_sweep_reads_the_producers_outside_the_endpoint_slabs_lock() {
        // ADR-018 D.1's lock order (actor → scope → child shard → lease → endpoint), restored in
        // the termination's sweep by slice WS-K12 (ADR-028 O.4 item 1): the executor's
        // `producer_settled` closure reads a child shard (`child_lives`), so it must run with
        // the endpoint slab unlocked — before the fix it ran inside the sweep, under the lock.
        let (recipient, producer, live) = (Pid(2), Pid(3), Pid(4));
        let ledger = Ledger::default();
        // A producer that left the ledger without its endpoint step, and one still running.
        let (gone, gone_child) = bound_endpoint(&ledger, recipient, producer);
        assert!(ledger.settle_child(
            gone_child,
            Settled::Succeeded(Oop::NULL),
            |_, _, _| {},
            |_| {}
        ));
        let (waiting, waiting_child) = bound_endpoint(&ledger, recipient, live);
        let asked = Cell::new(0);
        let abandoned = ledger.abandon_endpoints_of(
            recipient,
            |p| {
                assert!(
                    ledger.endpoints.try_lock().is_ok(),
                    "the producer is read with the endpoint slab unlocked (ADR-018 D.1)"
                );
                asked.set(asked.get() + 1);
                !ledger.child_lives(p)
            },
            |_, _| {},
            |_| {},
        );
        assert_eq!(abandoned, 2, "both pending endpoints are abandoned");
        assert_eq!(
            asked.get(),
            2,
            "each record that waits by its own word is asked about"
        );
        assert!(
            ledger.with_endpoint(gone, |_| ()).is_none(),
            "a record whose producer has left the ledger is freed"
        );
        assert_eq!(
            ledger.with_endpoint(waiting, |r| r.state()),
            Some(EndpointState::Abandoned),
            "a record whose producer lives stays for its endpoint step (§4.20.4)"
        );
        // The live producer's endpoint step finds the record terminal and frees it.
        assert_eq!(
            ledger.settle_endpoint(waiting, |r| r.state()),
            Some((EndpointState::Abandoned, true))
        );
        assert!(ledger.settle_child(
            waiting_child,
            Settled::Succeeded(Oop::NULL),
            |_, _, _| {},
            |_| {}
        ));
        let counts = ledger.counts();
        assert_eq!((counts.endpoints, counts.children), (0, 0));
        assert_eq!(ledger.committed_endpoints.load(Ordering::Acquire), 0);
        assert!(!ledger.endpoint_recipients.may_hold(recipient));
    }

    #[test]
    fn the_sweeps_second_pass_reads_its_producers_batch_by_batch() {
        // More records waiting by their own word than one batch holds (`PRODUCER_BATCH`): every
        // record whose producer left the ledger without its step is freed, each live
        // producer's record kept, and each producer asked about once.
        let recipient = Pid(2);
        let ledger = Ledger::default();
        let mut live = Vec::new();
        for i in 0..(3 * PRODUCER_BATCH as u64 + 5) {
            let (endpoint, child) = bound_endpoint(&ledger, recipient, Pid(100 + i));
            if i % 7 == 3 {
                live.push((endpoint, child));
            } else {
                let outcome = Settled::Succeeded(Oop::NULL);
                assert!(ledger.settle_child(child, outcome, |_, _, _| {}, |_| {}));
            }
        }
        let asked = Cell::new(0);
        let abandoned = terminate_counting(&ledger, recipient, &asked);
        assert_eq!(abandoned, 3 * PRODUCER_BATCH + 5);
        assert_eq!(asked.get(), 3 * PRODUCER_BATCH + 5);
        assert_eq!(ledger.counts().endpoints as usize, live.len());
        for &(endpoint, child) in &live {
            assert_eq!(
                ledger.settle_endpoint(endpoint, |r| r.state()),
                Some((EndpointState::Abandoned, true))
            );
            let outcome = Settled::Succeeded(Oop::NULL);
            assert!(ledger.settle_child(child, outcome, |_, _, _| {}, |_| {}));
        }
        assert_eq!(ledger.counts().endpoints, 0);
        assert_eq!(ledger.committed_endpoints.load(Ordering::Acquire), 0);
        // A second termination finds nothing left to ask about.
        assert_eq!(terminate_counting(&ledger, recipient, &asked), 0);
        assert_eq!(asked.get(), 3 * PRODUCER_BATCH + 5);
    }

    /// [`terminate`] that counts the producers asked about and checks that the endpoint slab is
    /// unlocked while each is read (ADR-018 D.1).
    fn terminate_counting(ledger: &Ledger, recipient: Pid, asked: &Cell<usize>) -> usize {
        ledger.abandon_endpoints_of(
            recipient,
            |p| {
                assert!(ledger.endpoints.try_lock().is_ok());
                asked.set(asked.get() + 1);
                !ledger.child_lives(p)
            },
            |_, _| {},
            |_| {},
        )
    }

    #[test]
    fn a_termination_asks_every_producer_that_has_not_published_to_cancel() {
        // §4.20.4 with §4.20.2 (ADR-041 K): the recipient's termination requests what an explicit
        // abandonment requests, for more producers than one batch holds. Each is woken once, with
        // its word set and its endpoint abandoned by then and no ledger lock held. A producer that
        // is past its publication is not asked: neither the one whose unit the sweep discards nor
        // the one whose unit was claimed, both before their endpoint step.
        let recipient = Pid(2);
        let ledger = Ledger::default();
        let mut at_work = Vec::new();
        let mut published = Vec::new();
        for i in 0..(3 * PRODUCER_BATCH as u64 + 5) {
            let pid = Pid(100 + i);
            let bound = bound_endpoint(&ledger, recipient, pid);
            if i % 11 == 4 {
                offer(&ledger, bound.0);
                ledger.with_endpoint_mut(bound.0, |r| {
                    r.region = Some(9);
                    if i % 2 == 0 {
                        r.state
                            .store(EndpointState::Claimed as u8, Ordering::Release);
                    }
                });
                published.push(bound.1);
            } else {
                at_work.push((pid, bound));
            }
        }
        let asked = |child| ledger.with_child(child, |r| r.requested.load(Ordering::Acquire));
        let woken = std::cell::RefCell::new(Vec::with_capacity(at_work.len()));
        ledger.abandon_endpoints_of(
            recipient,
            |p| !ledger.child_lives(p),
            |_, _| {},
            |pid| {
                let &(_, (endpoint, child)) = at_work
                    .iter()
                    .find(|(p, _)| *p == pid)
                    .expect("a producer at work");
                assert_eq!(
                    ledger.with_endpoint(endpoint, |r| r.state()),
                    Some(EndpointState::Abandoned)
                );
                assert_eq!(asked(child), Some(true), "the word, then the wake");
                woken.borrow_mut().push(pid);
            },
        );
        let expected: Vec<Pid> = at_work.iter().map(|&(pid, _)| pid).collect();
        assert_eq!(*woken.borrow(), expected);
        assert_eq!(published.len(), 5);
        for child in published {
            assert_eq!(asked(child), Some(false));
        }
    }

    #[test]
    fn lease_and_scope_capacities_are_reserved_all_or_none() {
        // ADR-018 A.5: the widened plan commits leases and scopes against their capacities; a
        // count that does not fit releases everything committed before it.
        let ledger = Ledger::new(Capacities {
            leases: 3,
            aggregates: 1,
            ..Capacities::default()
        });
        assert_eq!(
            (
                Capacities::default().leases,
                Capacities::default().aggregates
            ),
            (16_384, 4_096),
            "ADR-003's published defaults"
        );
        let before = ledger.counts();
        let bulk = Plan {
            children: 70_000,
            ..Plan::default()
        };
        assert_eq!(
            ledger.reserve(bulk).unwrap_err().requested,
            70_000,
            "a bulk count beyond u16"
        );
        let r = ledger
            .reserve(Plan {
                children: 1,
                leases: 2,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        assert_eq!((r.children(), r.leases(), r.scopes()), (1, 2, 1));
        assert_eq!(
            ledger
                .reserve(Plan {
                    children: 1,
                    leases: 2,
                    ..Plan::default()
                })
                .unwrap_err(),
            AdmissionExhausted {
                kind: "leases",
                requested: 2,
                available: 1
            }
        );
        assert_eq!(
            ledger
                .reserve(Plan {
                    endpoints: 1,
                    leases: 1,
                    scopes: 1,
                    ..Plan::default()
                })
                .unwrap_err()
                .kind,
            "scopes"
        );
        assert_eq!(
            ledger.counts().reserved_children,
            1,
            "the refused reservations released their children"
        );
        drop(r);
        assert_eq!(ledger.counts(), before);
        let again = ledger
            .reserve(Plan {
                leases: 3,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        assert_eq!((again.leases(), again.scopes()), (3, 1), "released on drop");
    }

    #[test]
    fn the_attempt_log_records_every_check_in_order() {
        let ledger = Ledger::default();
        ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::ChildCreate,
            )
            .expect("no governor");
        assert_eq!(
            ledger.attempts().is_empty(),
            !cfg!(feature = "fault-injection"),
            "the production build keeps no log unless asked"
        );
        ledger.clear_attempts();
        ledger.set_attempt_logging(true);
        assert!(ledger.attempts().is_empty());
        for _ in 0..3 {
            assert_eq!(
                ledger.check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::ChildCreate
                ),
                Ok(())
            );
        }
        let attempts = ledger.attempts();
        assert_eq!(attempts.len(), 3);
        assert!(
            attempts
                .iter()
                .all(|a| a.granted && a.operation == FaultOperation::ChildCreate)
        );
        for _ in 0..ATTEMPT_LOG_LIMIT {
            let _ = ledger.check(
                InjectionPoint::AfterChildAcceptance,
                AllocationClass::Application,
                FaultOperation::Any,
            );
        }
        let attempts = ledger.attempts();
        assert_eq!(
            attempts.len(),
            ATTEMPT_LOG_LIMIT,
            "a ring of the newest entries"
        );
        assert!(
            attempts
                .iter()
                .all(|a| a.point == InjectionPoint::AfterChildAcceptance)
        );
        assert_eq!(ledger.attempt_total(), 3 + ATTEMPT_LOG_LIMIT);
        ledger.clear_attempts();
        assert!(ledger.attempts().is_empty());
        assert_eq!(ledger.attempt_total(), 0);
    }

    #[cfg(not(feature = "fault-injection"))]
    #[test]
    fn without_the_feature_check_never_fails() {
        assert!(!is_available());
        for point in InjectionPoint::ALL {
            for class in AllocationClass::ALL {
                for operation in FaultOperation::ALL {
                    assert_eq!(check(point, class, operation), Ok(()));
                }
            }
        }
        clear_governor();
    }

    #[cfg(feature = "fault-injection")]
    mod with_feature {
        use super::*;

        #[test]
        fn the_installed_governor_decides_and_the_ledger_logs_denials() {
            assert!(is_available());
            set_governor(None);
            let governor = Arc::new(CountingGovernor::for_operation(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::EscrowPublish,
                1,
            ));
            set_governor(Some(governor.clone()));
            assert!(self::governor().is_some());
            let ledger = Ledger::default();
            assert_eq!(
                ledger.check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::ChildCreate
                ),
                Ok(()),
                "another operation is not targeted"
            );
            assert!(!governor.fired());
            assert_eq!(
                ledger.check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Err(InjectedFailure {
                    point: InjectionPoint::BeforeCompoundAcceptance,
                    class: AllocationClass::Admission,
                    operation: FaultOperation::EscrowPublish,
                })
            );
            assert!(governor.fired());
            let attempts = ledger.attempts();
            assert_eq!(attempts.len(), 2);
            assert!(attempts[0].granted && !attempts[1].granted);
            clear_governor();
            assert!(self::governor().is_none());
            assert_eq!(
                check(
                    InjectionPoint::BeforeCompoundAcceptance,
                    AllocationClass::Admission,
                    FaultOperation::EscrowPublish
                ),
                Ok(())
            );
        }
    }
}
