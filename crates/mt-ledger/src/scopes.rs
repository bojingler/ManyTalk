//! The scope record of structured execution (ADR-018 E.2, D.5; §10, §11, §12, §27.6.4–27.6.6):
//! one task scope, parallel collection or reduction from admission to exit, with its operation's
//! aggregate inline, so `--ledger-aggregates` bounds the structured operations alive at once
//! (D.1).
//!
//! M4.0 declared the types; WS-F3 adds the slab and the operations on it:
//!
//! - **Admission.** [`crate::Ledger::reserve`] commits a plan's scopes against
//!   [`crate::Capacities::aggregates`] and grows the slab outside acceptance;
//!   [`crate::Ledger::accept_scope`] flips one reserved slot into a record — a task scope's, whose
//!   forks join it one by one ([`crate::Ledger::accept_fork`], Companion §4.2), or a collection's
//!   or reduction's, whose every position is an obligation from admission on (Companion §4.4)
//!   with the [`Topology`] that says what each invocation combines and when it becomes ready
//!   (F.6: a fixed tree's node after its two operands).
//! - **Settlement** ([`crate::Ledger::settle_member`], inside the executor's `NoAllocZone`,
//!   D.3): the member's position state, a failure inserted into the [`Aggregate`] by position
//!   (§27.6.6: the earliest K = 16 entries in aggregation order are retained however the failures
//!   arrive, the rest counted), a failure or cancellation setting the cancellation word every
//!   member polls (E.4) — which wakes the members and settles the positions that never started
//!   cancelled without running them (Companion §4.5) —, a consumer made ready by its last operand,
//!   and the unsettled count, whose reaching zero in a closed scope records the outcome by §10.5's
//!   table ([`Aggregate::arbitrate`]: failure, with or without cancellation, over the owner's
//!   cancellation of the scope over cancellation over success) and wakes the owner.
//! - **The scope-cancellation condition** (§10.5) is the word [`ScopeRecord::cancel`], set once,
//!   under the slab's lock, by `ScopeRecord::cancel_members`, whatever established it: a child's
//!   failure or cancellation, or one of the sources of [`CancelSource`], the owner's own
//!   cancellation of the scope among them. It is no [`ScopeState`]: an open scope that carries it
//!   stays open and accepts forks (§10.2). Who established it is in [`Aggregate::cancellation`].
//!   Setting it ends the members' pending offers ([`crate::offers`]) before a member is woken.
//! - **Claims** ([`crate::Ledger::claim_positions`]): the ready positions, in readiness order
//!   (ascending position for a collection), handed to the operation's drivers, which
//!   materialise them (G.1, WS-A7's `Executor::run_driver`). Claiming allocates nothing: the
//!   ready positions form an intrusive stack.
//! - **Exit** ([`crate::Ledger::free_scope`]): the owner frees the record once it has copied
//!   what it keeps; D.6 frees the records of an owner that ended fatally after their members
//!   settled ([`crate::Ledger::scopes_owned_by`]).
//!
//! Every mutation runs under the slab's one lock; the lock order is the ledger's (actor → scope →
//! child shard → lease → endpoint, D.1), so a fork's acceptance takes a child shard inside the
//! scope lock and nothing takes the scope lock inside another ledger lock. Wakes are issued under
//! the scope lock through the caller's closures (the scheduler never calls into the ledger).
//!
//! **Closed children** (ADR-020 A.4, E.4, H.2–H.3; slice M6.0 declares, WS-F4.1 builds): a
//! transaction-compatible operation's record is [`ScopeRecord::transactional`] and carries the
//! family's ledger state — the derived decision ([`ScopeRecord::derived`], a [`DerivedCancel`]
//! taken only after an established failure or cancellation, which moved here from `ChildRecord`),
//! the members' `Process` objects allocated in the parent attempt at admission
//! ([`ScopeRecord::processes`]) and two more position states, [`PositionState::Complete`] (an
//! outcome handed in, not yet established) and [`PositionState::Reexecuting`]; its members never
//! settle through [`crate::Ledger::settle_succeeded`]'s lock-free path. Slice M6.0 left every
//! record ordinary; since WS-F4.1 a transactional admission sets the fields
//! ([`crate::Ledger::make_transactional`]), the owner's acceptor moves the positions through the
//! states ([`crate::Ledger::complete_position`], [`crate::Ledger::establish_position`],
//! [`crate::Ledger::invalidate_position`], [`crate::Ledger::restart_position`]) and the members
//! settle after their establishment ([`crate::Ledger::settle_established`]). Its readiness is the
//! **window's** since WS-F4.2 (ADR-020 J.2, K.4; [`ScopeRecord::window`]): a position is ready
//! once it lies at most `window` positions past the frontier and its operands are established
//! results, so up to `window` members run ahead of the frontier as candidates; a window of 0 —
//! and every operation a sequential lending chains — keeps M6a's serial readiness (J.1).

use std::collections::{HashSet, TryReserveError, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use mt_core::{
    ActorId, ChannelIdx, ChildIdx, EndpointIdx, LeaseIdx, NoAllocZone, Oop, Pid, PoolId, ScopeIdx,
};

use crate::{
    ChildInit, Closing, EndedOffers, LeaseKind, Ledger, MinimalFailure, Reservation, Settled, Slab,
    WaitList, lock,
};

/// The failure entries an aggregate retains: K = 16 (ADR-003; §27.6.6).
pub const AGGREGATE_ENTRIES: usize = 16;

/// The operation-level failures an aggregate retains (Companion §4.5, §4.7): more are counted in
/// [`Aggregate::omitted_operation`].
pub const OPERATION_ENTRIES: usize = 2;

/// No position: the consumer of a reduction's root, the end of the ready stack, an unused
/// operand.
pub const NO_POSITION: u32 = u32::MAX;

/// The bit that marks an operand as a leaf: `LEAF | k` names element `k` of the operation's
/// input Array (for a reduction, `initial` is element 0); an operand without it names the
/// result of another position.
pub const LEAF: u32 = 1 << 31;

/// Lifecycle of a scope (E.2; `task_scope::STATE` carries its Symbol).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ScopeState {
    /// Accepting forks.
    Open = 0,
    /// Closed by the first join or by exit; waiting for its members (§10.7).
    Settling = 1,
    /// Every member settled; the outcome is recorded.
    Settled = 2,
    /// The scope's body has exited (§10.8); the record is freed.
    Exited = 3,
}

impl ScopeState {
    /// The state with numeric value `v` (anything unknown reads as exited).
    pub const fn from_u8(v: u8) -> ScopeState {
        match v {
            0 => ScopeState::Open,
            1 => ScopeState::Settling,
            2 => ScopeState::Settled,
            _ => ScopeState::Exited,
        }
    }

    /// The Symbol `TaskScope >> state` answers.
    pub const fn symbol(self) -> &'static str {
        match self {
            ScopeState::Open => "open",
            ScopeState::Settling => "settling",
            ScopeState::Settled => "settled",
            ScopeState::Exited => "exited",
        }
    }
}

/// The structured operation a scope record serves (E.2, F.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScopeKind {
    /// A task scope's forks (§10).
    Forks,
    /// `parallelCollect:` (§11.4).
    Collect,
    /// `parallelDo:` (§11.6).
    Do,
    /// `parallelCollectTransfer:` (§11.9).
    CollectTransfer,
    /// `parallelReduceFixed:initial:` (§12.3).
    FixedTree,
    /// `parallelReduce:initial:` (§12.4; the fixed tree in M4, F.6).
    Associative,
}

impl ScopeKind {
    /// The Symbol a `StructuredFailure`'s `kind` answers (`#scope`, `#collect`, …).
    pub const fn symbol(self) -> &'static str {
        match self {
            ScopeKind::Forks => "scope",
            ScopeKind::Collect => "collect",
            ScopeKind::Do => "do",
            ScopeKind::CollectTransfer => "collectTransfer",
            ScopeKind::FixedTree => "fixedTree",
            ScopeKind::Associative => "associative",
        }
    }

    /// Whether the operation is a reduction (§12), whose positions combine operands.
    pub const fn is_reduction(self) -> bool {
        matches!(self, ScopeKind::FixedTree | ScopeKind::Associative)
    }
}

/// Attempt-local derived cancellation (ADR-020 E.4; §16.7.12, §20.7): the decision an established
/// failure or cancellation of position `cause` takes — never a candidate's — in the attempt `epoch`
/// of the operation's parent, which also sets the operation's cancellation word. It lives in the
/// operation's scope record ([`ScopeRecord::derived`]), part of the parent attempt's
/// structured-invocation state (Companion §2.3): a retry of the parent discards the operation,
/// its record and the decision with it, and the retried operation starts with a fresh record and
/// a clean word (F-34.3-065). Moved by slice M6.0 from `ChildRecord.derived_cancel`, which no fork
/// ever set: forks stay forbidden in transactions, and a derived decision is the operation's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DerivedCancel {
    /// The parent's attempt id when the decision was taken.
    pub epoch: u64,
    /// The position whose established failure or cancellation derived it.
    pub cause: u32,
}

/// The state of one position (E.2, F.3): a byte per position, secured at admission. A fork's
/// position is `Running` from its acceptance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PositionState {
    /// Not ready yet (a reduction node whose operands are pending).
    Unstarted = 0,
    /// Ready to be claimed and materialised.
    Ready = 1,
    /// Claimed: its process is (being) materialised, or it runs.
    Running = 2,
    /// Settled with a result.
    Succeeded = 3,
    /// Settled with a failure.
    Failed = 4,
    /// Settled cancelled (perhaps without running, Companion §4.5).
    Cancelled = 5,
    /// A transactional operation's member has handed its candidate outcome in and waits for its
    /// establishment (ADR-020 A.4, D.1): not settled — the owner establishes it, or invalidates it
    /// for a re-execution, under the ledger's lock. Declared by slice M6.0; WS-F4.1 enters it.
    Complete = 6,
    /// A transactional operation's member re-executes after its invalid contribution was
    /// discarded (ADR-020 A.4, E.1): not settled. Declared by slice M6.0; WS-F4.1 enters it.
    Reexecuting = 7,
}

impl PositionState {
    /// The state with numeric value `v` (anything unknown reads as cancelled).
    pub const fn from_u8(v: u8) -> PositionState {
        match v {
            0 => PositionState::Unstarted,
            1 => PositionState::Ready,
            2 => PositionState::Running,
            3 => PositionState::Succeeded,
            4 => PositionState::Failed,
            6 => PositionState::Complete,
            7 => PositionState::Reexecuting,
            _ => PositionState::Cancelled,
        }
    }

    /// Whether the position has settled.
    pub const fn is_settled(self) -> bool {
        matches!(
            self,
            PositionState::Succeeded | PositionState::Failed | PositionState::Cancelled
        )
    }
}

/// A scope's recorded child settlement outcome (§10.5, §8.9: failure, with or without
/// cancellation, over the owner's cancellation of the scope over cancellation over success;
/// `task_scope::RECORDED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordedOutcome {
    /// Every member succeeded.
    Successful,
    /// A member or the operation failed.
    Failed,
    /// Cancellation without a failure.
    Cancelled,
    /// The owner of a task scope cancelled it before it settled, and nothing failed (§10.5): the
    /// cancellation is contained in the scope, whatever its children established.
    CancelledByOwner,
}

impl RecordedOutcome {
    /// The Symbol `task_scope::RECORDED` holds.
    pub const fn symbol(self) -> &'static str {
        match self {
            RecordedOutcome::Successful => "successful",
            RecordedOutcome::Failed => "failed",
            RecordedOutcome::Cancelled => "cancelled",
            RecordedOutcome::CancelledByOwner => "cancelledByOwner",
        }
    }
}

/// The cancellation information an aggregate incorporates (D.5): the owner's accepted request,
/// a member's cancellation, the body's cancellation, and the owner's cancellation of the scope
/// itself, which is the O of §8.9 and no cancellation of the owner. A failure of the body cancels
/// the scope in the same way (§10.8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CancelInfo {
    /// The owner's cancellation was accepted (by a join or a scope's exit, E.5).
    pub owner_accepted: bool,
    /// A member settled cancelled.
    pub child_cancelled: bool,
    /// The scope's body was cancelled (E.6).
    pub body_cancelled: bool,
    /// The owner cancelled the task scope before it settled (§10.5; [`CancelSource::Scope`]).
    pub scope_cancelled: bool,
    /// The scope's body failed, which cancels the unfinished members and not the owner (§10.8). A
    /// source of the outcome, and no cancellation that a failure retains: that is a member's.
    pub body_failed: bool,
}

impl CancelInfo {
    /// Whether any cancellation was incorporated, of whatever source: what a failure retains
    /// (§8.9, §10.5).
    pub const fn any(self) -> bool {
        self.owner_accepted || self.child_cancelled || self.body_cancelled || self.scope_cancelled
    }

    /// Whether what cancelled the scope ends at the scope (§10.5, §10.8): its owner cancelled it, or
    /// its body failed while no cancellation of the owner was under way.
    const fn contained(self) -> bool {
        self.scope_cancelled || self.body_failed && !self.owner_accepted && !self.body_cancelled
    }
}

/// One retained failure (D.5): its minimal record, whose `position` is its aggregation order,
/// and the trusted encoder's `FailureDescription`, or `Oop::NULL` when the minimal record is the
/// whole safe record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureEntry {
    /// The minimal safe record (§27.6.4).
    pub minimal: MinimalFailure,
    /// The `FailureDescription`, or `Oop::NULL`.
    pub description: Oop,
}

impl FailureEntry {
    /// An empty entry.
    pub const EMPTY: FailureEntry = FailureEntry {
        minimal: MinimalFailure {
            category: 0,
            reason: 0,
            flags: 0,
            _pad: 0,
            origin: 0,
            position: 0,
        },
        description: Oop::NULL,
    };
}

/// A structured operation's failure aggregate (D.5; §27.6.4–27.6.6): at most
/// [`AGGREGATE_ENTRIES`] child failures kept sorted by position, the count of those omitted, the
/// operation-level and reporting failures kept apart from them (Companion §4.5, §4.7), and the
/// cancellation information. Inline in the scope record and fixed in size, so recording a
/// failure never allocates (§27.6.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aggregate {
    /// Whether any failure was established (the F of §8.9).
    pub failure_present: bool,
    /// The incorporated cancellation (the C and the O of §8.9).
    pub cancellation: CancelInfo,
    /// The retained child failures, sorted by position; the first `len` are in use.
    pub entries: [FailureEntry; AGGREGATE_ENTRIES],
    /// Entries in use.
    pub len: u8,
    /// Child failures not retained (saturating).
    pub omitted: u32,
    /// Whether the delivered aggregate is explicitly truncated: the delivered failure could not
    /// be allocated and the operation's preallocated minimal failure stands in (row 7 of
    /// §27.6.10). Child failures beyond K are reported by `omitted`.
    pub truncated: bool,
    /// Operation-level failures (an admission or materialisation failure, a handoff failure).
    pub operation: [FailureEntry; OPERATION_ENTRIES],
    /// Operation-level entries in use.
    pub operation_len: u8,
    /// Operation-level failures not retained (saturating).
    pub omitted_operation: u32,
    /// Reporting failures counted (descriptions that could not be allocated).
    pub reporting: u32,
}

impl Default for Aggregate {
    fn default() -> Self {
        Aggregate::new()
    }
}

impl Aggregate {
    /// An empty aggregate.
    pub const fn new() -> Aggregate {
        Aggregate {
            failure_present: false,
            cancellation: CancelInfo {
                owner_accepted: false,
                child_cancelled: false,
                body_cancelled: false,
                scope_cancelled: false,
                body_failed: false,
            },
            entries: [FailureEntry::EMPTY; AGGREGATE_ENTRIES],
            len: 0,
            omitted: 0,
            truncated: false,
            operation: [FailureEntry::EMPTY; OPERATION_ENTRIES],
            operation_len: 0,
            omitted_operation: 0,
            reporting: 0,
        }
    }

    /// Records a child failure (§27.6.6, D.5): failures arrive in completion order and are kept
    /// sorted by `entry.minimal.position`; a full aggregate keeps the K earliest positions,
    /// evicting its largest into `omitted` when an earlier one arrives, so the retained entries
    /// are the same whatever the arrival order. Allocation-free.
    pub fn record_failure(&mut self, entry: FailureEntry) {
        self.failure_present = true;
        let mut len = usize::from(self.len).min(AGGREGATE_ENTRIES);
        let position = entry.minimal.position;
        if len == AGGREGATE_ENTRIES {
            if position >= self.entries[len - 1].minimal.position {
                self.omitted = self.omitted.saturating_add(1);
                return;
            }
            self.omitted = self.omitted.saturating_add(1);
            len -= 1;
        }
        let at = self.entries[..len].partition_point(|e| e.minimal.position < position);
        self.entries.copy_within(at..len, at + 1);
        self.entries[at] = entry;
        self.len = (len + 1) as u8;
    }

    /// Records an operation-level failure (Companion §4.5): kept apart from the child failures,
    /// never one of them. Allocation-free.
    pub fn record_operation_failure(&mut self, entry: FailureEntry) {
        self.failure_present = true;
        let len = usize::from(self.operation_len);
        if len < OPERATION_ENTRIES {
            self.operation[len] = entry;
            self.operation_len += 1;
        } else {
            self.omitted_operation = self.omitted_operation.saturating_add(1);
        }
    }

    /// The retained child failures, ordered by position.
    pub fn failures(&self) -> &[FailureEntry] {
        &self.entries[..usize::from(self.len).min(AGGREGATE_ENTRIES)]
    }

    /// The retained operation-level failures.
    pub fn operation_failures(&self) -> &[FailureEntry] {
        &self.operation[..usize::from(self.operation_len).min(OPERATION_ENTRIES)]
    }

    /// The outcome §10.5 records: failure (with or without cancellation) over the owner's
    /// cancellation of the scope over cancellation over success. A body that has failed has cancelled
    /// its scope as the owner does (§10.8). A cancellation of the owner itself does not change what a
    /// scope it has cancelled records; the join and the exit deliver it all the same (§8.9, §10.7).
    pub const fn arbitrate(&self) -> RecordedOutcome {
        if self.failure_present {
            RecordedOutcome::Failed
        } else if self.cancellation.contained() {
            RecordedOutcome::CancelledByOwner
        } else if self.cancellation.any() {
            RecordedOutcome::Cancelled
        } else {
            RecordedOutcome::Successful
        }
    }

    /// Visits the descriptions of the entries in use (ledger roots).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let len = usize::from(self.len).min(AGGREGATE_ENTRIES);
        for entry in &mut self.entries[..len] {
            visitor(&mut entry.description);
        }
        let len = usize::from(self.operation_len).min(OPERATION_ENTRIES);
        for entry in &mut self.operation[..len] {
            visitor(&mut entry.description);
        }
    }
}

/// What the positions of a collection or reduction combine and when they become ready (ADR-018
/// F.2, F.6), fixed at admission: per position its operands — `LEAF | k` for element `k` of the
/// input Array, `j` for the result of position `j`, [`NO_POSITION`] for none — and the position
/// that consumes its result. A position is ready once every operand that is a result is there.
/// Positions are the aggregation order: input positions for a collection, left-to-right
/// postorder for a tree (§12.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Topology {
    /// Per position, its two operands.
    pub operands: Vec<[u32; 2]>,
    /// Per position, the position consuming its result, or [`NO_POSITION`].
    pub consumer: Vec<u32>,
    /// Whether position `i + 1` also waits for position `i` to succeed, whatever it combines:
    /// a plan's sequential lending (ADR-018 B.7, §4.16.4) runs the invocations one at a time in
    /// position order, each grant after its predecessor settled and returned.
    pub chained: bool,
}

/// One lease a structured child holds by its operation's plan (ADR-018 B.7, C.1; WS-F3.6), as
/// its `ChildAuthority` lists it: a borrow of the plan's borrowing request `request` — its
/// footprint, or for an `exclusiveEach:` (`each`) the footprint of the child's position — or an
/// allocation lease of the plan's allocating request `request`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanLease {
    /// A borrow (`exclusive:`, `readOnly:`, `exclusiveEach:`).
    Borrow {
        /// The request's index in the plan's borrowing facet.
        request: u32,
        /// Whether the request lends footprint `i` to child or position `i`.
        each: bool,
        /// Exclusive or read-only.
        kind: LeaseKind,
    },
    /// An allocation lease (`AllocationRequest`).
    Allocation {
        /// The request's index in the plan's allocating facet.
        request: u32,
    },
}

impl Topology {
    /// A collection of `count` invocations, position `i` taking input element `i` (§11.4).
    pub fn collection(count: u32) -> Topology {
        Topology {
            operands: (0..count).map(|i| [LEAF | i, NO_POSITION]).collect(),
            consumer: vec![NO_POSITION; count as usize],
            chained: false,
        }
    }

    /// The same positions run one at a time in position order (a plan's sequential lending,
    /// ADR-018 B.7): position `i + 1` is ready once position `i` succeeded and its other
    /// operands are there.
    pub fn chained(self) -> Topology {
        Topology {
            chained: true,
            ..self
        }
    }

    /// The fixed tree over `count` inputs (§12.3): the leaves are `initial` and the elements (the
    /// input Array's `count + 1` elements, in order); at each level adjacent leaves or results are
    /// paired left to right, each pair one combining node, an unpaired last element promoted
    /// unchanged; the tree depends on `count` alone. The `count` nodes are numbered in
    /// left-to-right postorder, the root last.
    pub fn fixed_tree(count: u32) -> Topology {
        if count == 0 {
            return Topology::default();
        }
        // Build level by level with provisional node ids, then renumber in postorder.
        let mut built: Vec<[u32; 2]> = Vec::with_capacity(count as usize);
        let mut level: Vec<u32> = (0..=count).map(|k| LEAF | k).collect();
        while level.len() > 1 {
            let mut next = Vec::with_capacity(level.len().div_ceil(2));
            for pair in level.chunks(2) {
                if let [left, right] = *pair {
                    next.push(built.len() as u32);
                    built.push([left, right]);
                } else {
                    next.push(pair[0]);
                }
            }
            level = next;
        }
        let root = level[0];
        let mut position = vec![NO_POSITION; built.len()];
        let mut next_position = 0u32;
        // Iterative postorder: (node, children visited?).
        let mut stack = vec![(root, false)];
        while let Some((node, expanded)) = stack.pop() {
            if node & LEAF != 0 {
                continue;
            }
            if expanded {
                position[node as usize] = next_position;
                next_position += 1;
                continue;
            }
            let [left, right] = built[node as usize];
            stack.push((node, true));
            stack.push((right, false));
            stack.push((left, false));
        }
        let renumber = |operand: u32| {
            if operand & LEAF != 0 {
                operand
            } else {
                position[operand as usize]
            }
        };
        let mut operands = vec![[NO_POSITION; 2]; built.len()];
        let mut consumer = vec![NO_POSITION; built.len()];
        for (node, &[left, right]) in built.iter().enumerate() {
            let p = position[node] as usize;
            operands[p] = [renumber(left), renumber(right)];
            for operand in [left, right] {
                if operand & LEAF == 0 {
                    consumer[position[operand as usize] as usize] = p as u32;
                }
            }
        }
        Topology {
            operands,
            consumer,
            chained: false,
        }
    }

    /// The number of positions.
    pub fn len(&self) -> usize {
        self.operands.len()
    }

    /// Whether there is no position.
    pub fn is_empty(&self) -> bool {
        self.operands.is_empty()
    }

    /// How many operands of `position` are results of other positions — and, in a chained
    /// topology, its predecessor, unless that is one of them.
    fn pending_of(&self, position: usize) -> u8 {
        let results = self.operands[position]
            .iter()
            .filter(|&&o| o != NO_POSITION && o & LEAF == 0)
            .count() as u8;
        let after = self.chained
            && position > 0
            && !self.operands[position].contains(&(position as u32 - 1));
        results + u8::from(after)
    }
}

/// What [`crate::Ledger::accept_scope`] needs (ADR-018 E.2, F.2): everything settlement and exit
/// need, prepared before acceptance (the vectors grow here, never later).
#[derive(Debug)]
pub struct ScopeInit {
    /// The operation.
    pub kind: ScopeKind,
    /// The owner's pid.
    pub owner: Pid,
    /// The owner's origin (`ChildRecord::origin`; slice WS-K77), which every invocation the
    /// operation's drivers materialise takes: a driver runs it with a pid-0 anchor as creator.
    pub origin: Pid,
    /// The actor whose turn owns the operation, if any (§14, H).
    pub owner_actor: Option<ActorId>,
    /// The owner's band, which every member inherits (§6.2, E.9).
    pub band: u8,
    /// The owner's pool, which every member inherits (§6.2, E.9).
    pub pool: PoolId,
    /// The cancellation word every member polls (E.4).
    pub cancel: Arc<AtomicBool>,
    /// A collection's or reduction's pid block: position `i` is pid `base_pid + i` (F.2); a
    /// task scope's is `Pid(0)`.
    pub base_pid: Pid,
    /// A collection's or reduction's positions; empty for a task scope.
    pub topology: Topology,
    /// Tag credits secured for positions not materialised yet (D.2; G.3).
    pub credits: u32,
    /// A transfer collection's endpoint per position (F.5); empty otherwise.
    pub endpoints: Vec<EndpointIdx>,
    /// The `task_scope` handle, or `Oop::NULL`.
    pub handle: Oop,
    /// The result Array (a collection's results, a reduction's node results), or `Oop::NULL`.
    pub results: Oop,
    /// The input snapshot Array, or `Oop::NULL`.
    pub inputs: Oop,
    /// The preallocated minimal `StructuredFailure` (D.5, row 7), or `Oop::NULL`.
    pub minimal_failure: Oop,
    /// The `CancellationDescription` preallocated with it (row 7 retains an incorporated
    /// cancellation, §8.9), or `Oop::NULL`.
    pub minimal_cancellation: Oop,
    /// The callbacks' `SafeCallable` (the common capture template, F.2), or `Oop::NULL`.
    pub callable: Oop,
    /// The dynamic-binding snapshot (`key, value` pairs in an Array, E.9), or `Oop::NULL`.
    pub bindings: Oop,
    /// The receiver of a collection operation (`parallelDo:` answers it), or `Oop::NULL`.
    pub receiver: Oop,
}

/// What settling a member changes besides the aggregate (ADR-018 E.2; G.4, WS-A7, slice A7.3):
/// a collection's or reduction's per-position states ([`PositionState`]), fixed in number at
/// admission, and the unsettled count of every scope. They are shared between the record and the
/// workers' [`OperationView`]s, so that a collection's invocation that succeeded settles without
/// the slab's lock ([`crate::Ledger::settle_succeeded`]): its position goes from `Running` to
/// `Succeeded` by one compare-and-swap — no other step changes a running position —, and only
/// the settlement that takes the count to zero locks the slab, to record the outcome. A task
/// scope's states grow with each fork and stay in its record.
#[derive(Debug)]
pub struct MemberStates {
    positions: Box<[AtomicU8]>,
    unsettled: AtomicU32,
}

impl MemberStates {
    fn new(positions: usize, unsettled: u32) -> MemberStates {
        MemberStates {
            positions: (0..positions)
                .map(|_| AtomicU8::new(PositionState::Unstarted as u8))
                .collect(),
            unsettled: AtomicU32::new(unsettled),
        }
    }

    /// Members not yet settled.
    pub fn unsettled(&self) -> u32 {
        self.unsettled.load(Ordering::Acquire)
    }

    /// The state of `position`, read without the slab's lock.
    pub fn state(&self, position: u32) -> Option<PositionState> {
        self.positions
            .get(position as usize)
            .map(|s| PositionState::from_u8(s.load(Ordering::Acquire)))
    }

    /// A transactional operation's member has handed its candidate outcome in and takes the
    /// acceptor's role itself (ADR-020 D.1 as amended, slice WS-A11.2): its position goes from
    /// `Running` — or `Reexecuting` — to `Complete` by a compare-and-swap, without the slab's lock
    /// and without waking the owner, which [`Ledger::complete_position`] does for a hand-in to it.
    /// A position established meanwhile keeps its state. Answers whether it changed.
    /// Allocation-free.
    pub fn mark_complete(&self, position: u32) -> bool {
        let Some(state) = self.positions.get(position as usize) else {
            return false;
        };
        [PositionState::Running, PositionState::Reexecuting]
            .into_iter()
            .any(|from| {
                state
                    .compare_exchange(
                        from as u8,
                        PositionState::Complete as u8,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    )
                    .is_ok()
            })
    }
}

/// One structured operation from admission to exit (ADR-018 E.2): its lifecycle, kind and
/// owner, the cancellation word its members poll (E.4), its members — a task scope's forks by
/// position, or a collection's pid block, per-position states, operands and leases —, the
/// unsettled count, the aggregate, the recorded outcome, the owner's waiters, and its oops.
/// Everything settlement and exit need is secured at admission (D.2).
#[derive(Debug)]
pub struct ScopeRecord {
    /// Lifecycle ([`ScopeState`]).
    pub state: AtomicU8,
    /// The operation.
    pub kind: ScopeKind,
    /// The owner's pid.
    pub owner: Pid,
    /// The owner's origin ([`ScopeInit::origin`]; slice WS-K77).
    pub origin: Pid,
    /// The actor whose turn owns the operation, if any (§14, H).
    pub owner_actor: Option<ActorId>,
    /// The owner's band, which every member inherits (§6.2, E.9).
    pub band: u8,
    /// The owner's pool, which every member inherits (§6.2, E.9).
    pub pool: PoolId,
    /// The cancellation word every member polls as its own, sticky (E.4): a fork's
    /// `ChildRecord.requested` is the same word.
    pub cancel: Arc<AtomicBool>,
    /// Forks: each fork's pid by position (the members a cancellation wakes).
    pub members: Vec<Pid>,
    /// A collection's pid block: position `i` is pid `base_pid + i` (F.2).
    pub base_pid: Pid,
    /// A collection's or reduction's number of positions (a task scope's forks so far).
    pub count: u32,
    /// A task scope's per-position states ([`PositionState`]), grown by each fork; a
    /// collection's or reduction's, secured at admission, are in `states`.
    fork_positions: Vec<AtomicU8>,
    /// A collection's or reduction's per-position states and every scope's unsettled count
    /// ([`MemberStates`]), shared with the workers' [`OperationView`]s.
    pub states: Arc<MemberStates>,
    /// A collection's or reduction's per-position leases (ADR-018 B.7, C.1; WS-F3.6): position
    /// `i`'s are `position_leases[i * lease_stride .. (i + 1) * lease_stride]`, what
    /// `stride_kinds` says each is; empty without a plan with requests. Shared with the workers'
    /// [`OperationView`]s, like the other vectors fixed at admission.
    pub position_leases: Arc<[LeaseIdx]>,
    /// How many leases each position holds by the plan.
    pub lease_stride: u32,
    /// What each of a position's leases is, in its `ChildAuthority`'s order.
    pub stride_kinds: Arc<[PlanLease]>,
    /// The leases the operation itself holds (B.7: a read-only footprint lent to every
    /// invocation is one grant held by the operation's pid block), returned when it ends.
    pub operation_leases: Arc<[LeaseIdx]>,
    /// The plan the operation was admitted under (a ledger root), from which a position's lease
    /// handles take their footprint, name and destination; `Oop::NULL` without one.
    pub plan: Oop,
    /// Whether positions run one at a time in position order (sequential lending, B.7).
    pub chained: bool,
    /// Per position, its operands ([`Topology::operands`]).
    pub operands: Arc<[[u32; 2]]>,
    /// Per position, the position consuming its result ([`Topology::consumer`]).
    pub consumer: Arc<[u32]>,
    /// Per position, the operands that are results not available yet.
    pending: Vec<u8>,
    /// The ready stack: per position, the next ready position ([`NO_POSITION`] ends it).
    ready_next: Vec<u32>,
    /// The top of the ready stack.
    ready_head: u32,
    /// How many positions the ready stack holds (slice WS-A11.2: an establishment requests a
    /// driver for each, up to the pool's workers, [`Established::ready_total`]).
    ready_count: u32,
    /// The failure aggregate (D.5).
    pub aggregate: Aggregate,
    /// The recorded outcome, once settled.
    pub recorded: Option<RecordedOutcome>,
    /// Whether the recorded outcome has been delivered (E.5, E.6).
    pub delivered: bool,
    /// Whether the owner has arrived at `#collectionAdmitted` (a collection's or reduction's
    /// join arrives there once, on its first step; ADR-018 I).
    pub arrived: bool,
    /// Whether a transfer collection's handoff has been accepted (F.5, §11.9.3): its result
    /// collection is in `results` and its units are the invoker's.
    pub handed_off: bool,
    /// Whether row 7's fallback is in effect: every delivery signals the preallocated minimal
    /// failure (D.5).
    pub fallback: bool,
    /// Tag credits held for positions not materialised yet (D.2): returned by the owner when it
    /// frees the record.
    pub credits: u32,
    /// A transfer collection's endpoint per position (F.5).
    pub endpoints: Arc<[EndpointIdx]>,
    /// The one channel on which the supervised members offer restarts to the owner (§19.12.8;
    /// ADR-041 I.1), or `None` while nothing here is supervised.
    pub channel: Option<ChannelIdx>,
    /// The owner, waiting in a join or at exit (`WaitReason::Scope`).
    pub waiters: WaitList,
    /// The `task_scope` handle, or `Oop::NULL` for a collection (a ledger root).
    pub handle: Oop,
    /// A collection's or reduction's result Array (a ledger root), or `Oop::NULL`.
    pub results: Oop,
    /// The input snapshot Array (a ledger root), or `Oop::NULL`.
    pub inputs: Oop,
    /// The minimal `StructuredFailure` preallocated at admission (D.5, row 7), or `Oop::NULL`.
    pub minimal_failure: Oop,
    /// The `CancellationDescription` preallocated with it (a ledger root), or `Oop::NULL`: row
    /// 7's stand-in carries it when the delivery incorporates a cancellation (§8.9).
    pub minimal_cancellation: Oop,
    /// The callbacks' `SafeCallable` (a ledger root), or `Oop::NULL`.
    pub callable: Oop,
    /// The dynamic-binding snapshot (a ledger root), or `Oop::NULL`.
    pub bindings: Oop,
    /// The receiver of a collection operation (a ledger root), or `Oop::NULL`.
    pub receiver: Oop,
    /// The `ScopedResult`s of a task scope's forks that have settled and that
    /// [`next_settled`](Ledger::next_settled) has not answered, in the order of settlement (§10.3;
    /// ledger roots: nobody else need hold them). `None` without the owner's declaration, and then nothing
    /// is kept. The room is secured with each fork.
    settled: Option<VecDeque<Oop>>,
    /// Whether the owner waits for the next fork to settle: whichever does wakes it.
    awaited: bool,
    /// The `ScopeFailure` a join delivered last (a ledger root), or `Oop::NULL`: a failure
    /// escaping the body that is this very exception is not wrapped again at exit (§10.8).
    pub delivered_failure: Oop,
    /// A collection's or reduction's positions' default allocation lease (ADR-018 A9.1), `None`
    /// for private allocation and for a task scope, whose forks carry their own; taken when the
    /// operation's plan ends (`Interpreter::end_operation_plan`).
    pub default_allocation: Option<DefaultAllocation>,
    /// The shared region in which the positions of a collection or a reduction allocate directly (§4.21.2), by
    /// its `RegionId` and the `SubdivisionId` of its root; no lease then.
    pub shared_allocation: Option<(u64, u32)>,
    /// Whether the operation was accepted inside a waiting-access selection, with which its positions
    /// begin (§4.14.5 "Children"). A task scope's forks take it from their owner as they are accepted.
    pub awaits_access: bool,
    /// Whether the operation is transaction-compatible (ADR-020 A.4, H.2): admitted inside an
    /// attempt, its members are closed children of a family whose owner establishes their
    /// outcomes in logical order; its positions pass through [`PositionState::Complete`] and
    /// [`PositionState::Reexecuting`], and its members never settle through
    /// [`crate::Ledger::settle_succeeded`]'s lock-free path, which assumes that no other step
    /// changes a running position (H.3). Declared by slice M6.0; set since WS-F4.1 by
    /// [`crate::Ledger::make_transactional`].
    pub transactional: bool,
    /// The derived decision of a transactional operation (ADR-020 E.4): `Some` once an
    /// established failure or cancellation of a position took it. Declared by slice M6.0; taken
    /// since WS-F4.1 by [`crate::Ledger::establish_position`].
    pub derived: Option<DerivedCancel>,
    /// A transactional operation's members' `Process` objects, one per position in an Array the
    /// owner allocates in the parent attempt's chunks at admission (a ledger root; ADR-020 B.5,
    /// H.2), taken by each materialisation instead of allocated there, so that a member's identity
    /// survives its re-executions and a parent's retry discards it; `Oop::NULL` otherwise.
    /// Declared by slice M6.0; filled since WS-F4.1 at a transactional admission.
    pub processes: Oop,
    /// A transactional operation's window (ADR-020 J.2; slice WS-F4.2): how many positions past
    /// its frontier are ready — position `q` is ready once `q ≤ frontier + window` and its
    /// operands are established results —, the session's `--speculation-window`, or 0 for an
    /// operation whose positions are chained by a sequential lending, whose members always run
    /// as the head (H.5). 0 for an ordinary operation, which never reads it.
    pub window: u32,
}

/// The default allocation lease a structured operation's children receive (§4.3, §4.21.2;
/// ADR-018 A9.1), in raw ids like every record of this crate: the destination region, the
/// subdivision their fresh subdivisions hang under, the explicit allocation lease they descend
/// from and the lease carrying the quota their allocations charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultAllocation {
    /// The destination's `RegionId`.
    pub region: u64,
    /// The parent `SubdivisionId`: the region's root, an explicit lease's fresh subdivision or
    /// the invoker's own default subdivision.
    pub parent: u32,
    /// The explicit allocation lease the default leases descend from, if any.
    pub lease: Option<LeaseIdx>,
    /// The lease carrying the quota, if any.
    pub quota: Option<LeaseIdx>,
}

impl ScopeRecord {
    /// The lifecycle state.
    pub fn state(&self) -> ScopeState {
        ScopeState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// The per-position states: a task scope's own, a collection's or reduction's shared ones.
    fn positions(&self) -> &[AtomicU8] {
        if self.kind == ScopeKind::Forks {
            &self.fork_positions
        } else {
            &self.states.positions
        }
    }

    /// Members not yet settled; the owner is woken when it reaches zero in a closed scope.
    pub fn unsettled(&self) -> u32 {
        self.states.unsettled.load(Ordering::Acquire)
    }

    /// The state of `position`.
    pub fn position_state(&self, position: u32) -> Option<PositionState> {
        self.positions()
            .get(position as usize)
            .map(|s| PositionState::from_u8(s.load(Ordering::Acquire)))
    }

    /// The pid of the member at `position`: a fork's, or `base_pid + position`.
    pub fn member_pid(&self, position: u32) -> Pid {
        match self.kind {
            ScopeKind::Forks => self
                .members
                .get(position as usize)
                .copied()
                .unwrap_or(Pid(0)),
            _ => Pid(self.base_pid.0 + u64::from(position)),
        }
    }

    /// The pid of the first member that has not settled (the known edge of a `#scope` wait,
    /// ADR-018 J), if any.
    pub fn first_unsettled(&self) -> Option<Pid> {
        (0..self.positions().len() as u32)
            .find(|&p| self.position_state(p).is_some_and(|s| !s.is_settled()))
            .map(|p| self.member_pid(p))
    }

    /// The pid of the first position before `position` whose outcome a transactional operation
    /// has not established yet (ADR-020 K.5: the known edge of a member's `#turn` wait, followed
    /// to the unestablished positions before it — a candidate's predecessors, running or waiting
    /// themselves, since WS-F4.2), or `None` when every earlier position is established: the
    /// member then waits for its owner's establishment, whose edge the caller names.
    pub fn first_unestablished_before(&self, position: u32) -> Option<Pid> {
        (0..position.min(self.positions().len() as u32))
            .find(|&p| self.position_state(p).is_some_and(|s| !s.is_settled()))
            .map(|p| self.member_pid(p))
    }

    /// The pid of the member that the owner waits for (the known edge of a `#scope` wait, ADR-018 J):
    /// in a join or at the exit the first one that has not settled, since it waits for all. An owner
    /// that waits for the next settled fork waits for any: only a fork that is the last unfinished one
    /// is an edge, and of several a cycle through one is no deadlock.
    pub fn awaited_member(&self) -> Option<Pid> {
        if self.awaited && self.unsettled() > 1 {
            return None;
        }
        self.first_unsettled()
    }

    /// Room for `n` more forks: their pids and states, and for every fork that is unfinished then its
    /// place among the settled ones, so that a settlement allocates nothing (§27.6.8).
    fn secure_forks(&mut self, n: usize) -> Result<(), TryReserveError> {
        self.members.try_reserve(n)?;
        self.fork_positions.try_reserve(n)?;
        let unfinished = self.unsettled() as usize;
        match &mut self.settled {
            Some(settled) => settled.try_reserve(unfinished + n),
            None => Ok(()),
        }
    }

    /// Whether the cancellation word is set: the scope carries the scope-cancellation condition
    /// (§10.5).
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    /// Whether the owner's own cancellation was accepted by the observation that now delivers the
    /// outcome, the first one: a join or an exit incorporates it while the scope settles
    /// ([`CancelSource::OwnerAccepted`]). `false` once an outcome was delivered, whose repeated
    /// observations know of a cancellation they accept themselves (§10.7).
    pub fn observed_acceptance(&self) -> bool {
        !self.delivered && self.aggregate.cancellation.owner_accepted
    }

    fn set_position(&self, position: u32, state: PositionState) {
        if let Some(s) = self.positions().get(position as usize) {
            s.store(state as u8, Ordering::Release);
        }
    }

    fn push_ready(&mut self, position: u32) {
        self.set_position(position, PositionState::Ready);
        self.ready_next[position as usize] = self.ready_head;
        self.ready_head = position;
        self.ready_count += 1;
    }

    /// Puts `position` on the ready stack in ascending order (ADR-020 K.1, K.4; slice WS-F4.2): a
    /// transactional operation's ready positions are claimed lowest first, so the frontier's is
    /// claimed before any later one and the drivers start the window's positions in logical
    /// order. A walk of the stack, which holds at most the window's positions. Allocation-free.
    fn insert_ready(&mut self, position: u32) {
        self.set_position(position, PositionState::Ready);
        self.ready_count += 1;
        if self.ready_head == NO_POSITION || position < self.ready_head {
            self.ready_next[position as usize] = self.ready_head;
            self.ready_head = position;
            return;
        }
        let mut at = self.ready_head;
        while self.ready_next[at as usize] != NO_POSITION && self.ready_next[at as usize] < position
        {
            at = self.ready_next[at as usize];
        }
        self.ready_next[position as usize] = self.ready_next[at as usize];
        self.ready_next[at as usize] = position;
    }

    /// The positions of a transactional operation that the window makes ready once `frontier`
    /// positions are established (ADR-020 J.2, K.4; slice WS-F4.2): every position `q` with
    /// `frontier ≤ q ≤ frontier + window` that has not started and whose operands are all
    /// established results — a reduction keeps its readiness by operands, so no member predicts a
    /// result —, put on the ready stack in ascending order. Answers how many it put there. With a
    /// window of 0, M6a's serial readiness: the frontier's position alone. Allocation-free.
    fn open_window(&mut self, frontier: u32) -> u32 {
        if self.is_cancelled() {
            return 0;
        }
        let last = frontier
            .saturating_add(self.window)
            .min(self.count.saturating_sub(1));
        let mut made = 0;
        for position in frontier..=last {
            if position >= self.count {
                break;
            }
            if self.pending.get(position as usize) == Some(&0)
                && self.position_state(position) == Some(PositionState::Unstarted)
            {
                self.insert_ready(position);
                made += 1;
            }
        }
        made
    }

    /// Records the outcome if the scope is closed and nothing is unsettled; answers whether it
    /// did (the caller wakes the owner).
    fn try_record(&mut self) -> bool {
        if self.state() != ScopeState::Settling || self.unsettled() != 0 {
            return false;
        }
        self.recorded = Some(self.aggregate.arbitrate());
        self.state
            .store(ScopeState::Settled as u8, Ordering::Release);
        true
    }

    /// Sets the cancellation word (E.4) if it is not set yet: ends the pending offers of the
    /// members, wakes every running member and settles every position that has not started
    /// cancelled, without running it (Companion §4.5). Answers whether this call set the word.
    /// Allocation-free.
    ///
    /// The order is that of ADR-041 I.3. The offers end after the word is set, so that none is
    /// posted behind them, and before a member is woken: one that waits inside a cleanup block and
    /// found its offer still pending would park again, and nobody would wake it.
    fn cancel_members(&mut self, ledger: &Ledger, wake: &mut dyn FnMut(Pid)) -> bool {
        if self.cancel.swap(true, Ordering::AcqRel) {
            return false;
        }
        if let Some(channel) = self.channel {
            ledger.withdraw_offers(channel);
        }
        let mut never_started = 0u32;
        for position in 0..self.positions().len() as u32 {
            match self.position_state(position) {
                Some(PositionState::Running) => wake(self.member_pid(position)),
                Some(PositionState::Unstarted | PositionState::Ready) => {
                    self.set_position(position, PositionState::Cancelled);
                    never_started += 1;
                }
                _ => {}
            }
        }
        self.ready_head = NO_POSITION;
        self.ready_count = 0;
        if never_started > 0 {
            self.aggregate.cancellation.child_cancelled = true;
            self.states
                .unsettled
                .fetch_sub(never_started, Ordering::AcqRel);
        }
        true
    }

    /// Cancels the members for the one at `position`, which failed or was cancelled
    /// (`cancel_members`): the others are woken.
    fn cancel_others(&mut self, ledger: &Ledger, position: u32, wake: &mut dyn FnMut(Pid)) {
        let own = self.member_pid(position);
        self.cancel_members(ledger, &mut |pid| {
            if pid != own {
                wake(pid);
            }
        });
    }

    /// The part of a member's settlement that is its record's (ADR-018 D.3): the position's state; a
    /// failure in the aggregate at its position, a cancellation as C; either sets the cancellation word
    /// (`cancel_members`); a reduction's consumer made ready; the unsettled count. Nothing for a
    /// position that has settled. The caller records the scope's outcome.
    fn settle_position(
        &mut self,
        ledger: &Ledger,
        position: u32,
        outcome: &Settled,
        wake: &mut dyn FnMut(Pid),
    ) -> MemberSettled {
        let mut done = MemberSettled::default();
        let already = self.position_state(position).is_none_or(|s| s.is_settled());
        if already {
            return done;
        }
        match *outcome {
            Settled::Succeeded(_) => {
                self.set_position(position, PositionState::Succeeded);
                let consumer = self
                    .consumer
                    .get(position as usize)
                    .copied()
                    .unwrap_or(NO_POSITION);
                // A chained topology's successor waits for this position too (B.7), unless
                // it consumes its result anyway.
                let next = if self.chained && position + 1 < self.count && consumer != position + 1
                {
                    position + 1
                } else {
                    NO_POSITION
                };
                for waiting in [consumer, next] {
                    if waiting == NO_POSITION {
                        continue;
                    }
                    let Some(pending) = self.pending.get_mut(waiting as usize) else {
                        continue;
                    };
                    *pending = pending.saturating_sub(1);
                    if *pending == 0
                        && !self.is_cancelled()
                        && self.position_state(waiting) == Some(PositionState::Unstarted)
                    {
                        self.push_ready(waiting);
                        done.ready = Some(waiting);
                    }
                }
            }
            Settled::Failed(description, minimal) => {
                self.set_position(position, PositionState::Failed);
                let minimal = MinimalFailure {
                    position: u64::from(position),
                    ..minimal
                };
                self.aggregate.record_failure(FailureEntry {
                    minimal,
                    description,
                });
                done.cancelled = self.cancel_members(ledger, wake);
            }
            Settled::Cancelled(_) => {
                self.set_position(position, PositionState::Cancelled);
                self.aggregate.cancellation.child_cancelled = true;
                done.cancelled = self.cancel_members(ledger, wake);
            }
        }
        self.states.unsettled.fetch_sub(1, Ordering::AcqRel);
        done
    }

    /// What an invocation of this operation reads of the record, none of which changes while
    /// its positions run ([`OperationView`]).
    pub fn view(&self) -> OperationView {
        OperationView {
            kind: self.kind,
            owner: self.owner,
            origin: self.origin,
            owner_actor: self.owner_actor,
            band: self.band,
            pool: self.pool,
            cancel: Arc::clone(&self.cancel),
            states: Arc::clone(&self.states),
            chained: self.chained,
            base_pid: self.base_pid,
            operands: Arc::clone(&self.operands),
            consumer: Arc::clone(&self.consumer),
            endpoints: Arc::clone(&self.endpoints),
            position_leases: Arc::clone(&self.position_leases),
            lease_stride: self.lease_stride,
            stride_kinds: Arc::clone(&self.stride_kinds),
            operation_leases: Arc::clone(&self.operation_leases),
            plan: self.plan,
            results: self.results,
            inputs: self.inputs,
            callable: self.callable,
            bindings: self.bindings,
            default_allocation: self.default_allocation,
            shared_allocation: self.shared_allocation,
            awaits_access: self.awaits_access,
            transactional: self.transactional,
            processes: self.processes,
        }
    }

    /// Visits the record's oops.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.handle);
        visitor(&mut self.results);
        visitor(&mut self.inputs);
        visitor(&mut self.minimal_failure);
        visitor(&mut self.minimal_cancellation);
        visitor(&mut self.plan);
        visitor(&mut self.callable);
        visitor(&mut self.bindings);
        visitor(&mut self.receiver);
        visitor(&mut self.delivered_failure);
        visitor(&mut self.processes);
        for handle in self.settled.iter_mut().flatten() {
            visitor(handle);
        }
        self.aggregate.trace(visitor);
    }
}

/// What every invocation of a collection or reduction reads of its record — and a fork of a
/// task scope of its scope's —, none of which changes while its positions run (ADR-018 G.4,
/// G.5; WS-A7, slice A7.3): the kind, owner, band and pool, the cancellation word, the pid block,
/// the per-position operands, consumers, endpoints and plan leases fixed at admission, and the
/// operation's oops. A worker reads it once under the slab's lock
/// ([`crate::Ledger::operation_view`]) and keeps it in its interpreter's operation cache, so
/// materialising and settling an invocation lock the slab only for what does change: the claim
/// and the settlement proper. The vectors are shared with the record, never copied; the oops are
/// the record's at the moment of reading (the cache is emptied at every collection, which moves
/// them).
#[derive(Clone, Debug)]
pub struct OperationView {
    /// The operation.
    pub kind: ScopeKind,
    /// The owner's pid.
    pub owner: Pid,
    /// The owner's origin, every invocation's (slice WS-K77).
    pub origin: Pid,
    /// The actor whose turn owns the operation, if any.
    pub owner_actor: Option<ActorId>,
    /// The owner's band.
    pub band: u8,
    /// The owner's pool.
    pub pool: PoolId,
    /// The cancellation word.
    pub cancel: Arc<AtomicBool>,
    /// The per-position states and the unsettled count.
    pub states: Arc<MemberStates>,
    /// Whether positions run one at a time in position order (sequential lending, B.7).
    pub chained: bool,
    /// The pid block's base.
    pub base_pid: Pid,
    /// Per position, its operands.
    pub operands: Arc<[[u32; 2]]>,
    /// Per position, the position consuming its result.
    pub consumer: Arc<[u32]>,
    /// A transfer collection's endpoint per position; empty otherwise.
    pub endpoints: Arc<[EndpointIdx]>,
    /// The per-position plan leases (`lease_stride` per position).
    pub position_leases: Arc<[LeaseIdx]>,
    /// How many leases each position holds by the plan.
    pub lease_stride: u32,
    /// What each of a position's leases is.
    pub stride_kinds: Arc<[PlanLease]>,
    /// The leases the operation itself holds.
    pub operation_leases: Arc<[LeaseIdx]>,
    /// The plan, or `Oop::NULL`.
    pub plan: Oop,
    /// The result Array, or `Oop::NULL`.
    pub results: Oop,
    /// The input snapshot Array, or `Oop::NULL`.
    pub inputs: Oop,
    /// The callbacks' `SafeCallable`, or `Oop::NULL`.
    pub callable: Oop,
    /// The dynamic-binding snapshot, or `Oop::NULL`.
    pub bindings: Oop,
    /// The positions' default allocation lease (ADR-018 A9.1), `None` for private allocation.
    pub default_allocation: Option<DefaultAllocation>,
    /// The shared region in which its positions allocate directly (§4.21.2).
    pub shared_allocation: Option<(u64, u32)>,
    /// Whether its positions begin with a waiting-access selection (§4.14.5 "Children").
    pub awaits_access: bool,
    /// Whether the operation is transaction-compatible (ADR-020 A.4, H.2; slice WS-F4.1): its
    /// invocations are members of a family, materialised with their preallocated `Process`
    /// objects and settled after their establishment.
    pub transactional: bool,
    /// A transactional operation's members' `Process` objects ([`ScopeRecord::processes`]), or
    /// `Oop::NULL`.
    pub processes: Oop,
}

/// What the owner of a transactional operation established for one position (ADR-020 D.4, E.4;
/// slice WS-F4.1; [`crate::Ledger::establish_position`]): its member's outcome as the aggregate
/// and the derived decision see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Establishment {
    /// A success: the position's result is the parent's now.
    Succeeded,
    /// A failure, with its entry for the aggregate (its minimal record's position is replaced by
    /// the position's).
    Failed(FailureEntry),
    /// An accepted cancellation.
    Cancelled,
}

/// What [`crate::Ledger::establish_position`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Established {
    /// How many positions the establishment made ready (ADR-020 J.2, K.4; slice WS-F4.2): those
    /// the window now holds whose operands are established — the next one alone under a window
    /// of 0, M6a's serial readiness (J.1), usually one past the window's old end under a wider
    /// one —, on the ready stack for the drivers to claim.
    pub ready: u32,
    /// How many positions the ready stack holds after the establishment, the ones it made ready
    /// among them (slice WS-A11.2): the drivers an establishment requests, up to the pool's
    /// workers — under a window, positions become ready one at a time while drivers that found
    /// none ready retire, so a request for the new ones alone would leave the rest to the few
    /// drivers still busy running members.
    pub ready_total: u32,
    /// The derived decision was taken: the word set, the positions that never started settled
    /// cancelled (E.4).
    pub derived: bool,
}

/// Why a scope's cancellation is requested by the runtime ([`crate::Ledger::cancel_scope`], E.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelSource {
    /// The owner's cancellation was accepted by a join or a scope's exit (E.5): C.
    OwnerAccepted,
    /// The owner cancelled the task scope itself (`TaskScope >> cancel`, §10.5): O, contained in
    /// the scope.
    Scope,
    /// The scope's body failed or its cancellation was accepted (E.6): `cancelled` records the
    /// body's accepted cancellation as C, and a failure as contained in the scope (§10.8).
    Body {
        /// Whether the body accepted a cancellation (C): it goes on, or an exception escaped its
        /// cleanup (F with C, §8.9; slice WS-CX).
        cancelled: bool,
    },
    /// An operation-level failure (Companion §4.5): recorded apart from child failures.
    Operation(FailureEntry),
    /// The owner ended fatally (D.6): the outcome will never be observed.
    Fatal,
}

/// What [`crate::Ledger::settle_member`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberSettled {
    /// This settlement set the cancellation word (a failure or cancellation was established).
    pub cancelled: bool,
    /// The scope reached `Settled`; its owner has been woken.
    pub settled: bool,
    /// A reduction position this settlement made ready (it is on the ready stack, to be
    /// claimed and materialised).
    pub ready: Option<u32>,
}

/// What the owner of a task scope that asks for its next settled fork finds
/// ([`Ledger::next_settled`]; §10.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextSettled {
    /// The scope keeps no settled forks ([`Ledger::keep_settled`]).
    Undeclared,
    /// The `ScopedResult` of a fork that has settled, not answered before and answered now.
    Answered(Oop),
    /// Every fork so far has been answered.
    AllAnswered,
    /// The rest have not settled. The owner is noted as waiting, unless the scope has an offer
    /// channel: there it waits for the offers as well (§19.12.12).
    Unfinished {
        /// Whether the scope has an offer channel.
        offers: bool,
    },
}

/// The slab of scope records and the scopes reserved but not yet accepted.
#[derive(Debug, Default)]
pub(crate) struct ScopeSlab {
    pub(crate) slab: Slab<ScopeRecord>,
    pub(crate) reserved: u32,
}

impl Ledger {
    /// Grows the scope slab for `n` reserved records (outside acceptance; [`Ledger::reserve`]).
    pub(crate) fn reserve_scope_slots(&self, n: u32) {
        let mut scopes = lock(&self.scopes);
        scopes.reserved += n;
        let total = scopes.slab.len() + scopes.reserved as usize;
        scopes.slab.ensure_capacity(total);
    }

    /// Releases `n` reserved but unaccepted scope slots (a dropped [`Reservation`]).
    pub(crate) fn release_scope_slots(&self, n: u32) {
        let mut scopes = lock(&self.scopes);
        scopes.reserved = scopes.reserved.saturating_sub(n);
    }

    /// Flips one reserved scope into a record (ADR-018 E.2, F.2): an `Open` task scope with no
    /// member yet, or a collection or reduction whose every position is an obligation from here
    /// on — `Settling` from the start, since nothing joins it later —, the positions whose
    /// operands are all there ready (pushed so that they are claimed in ascending order).
    ///
    /// # Panics
    ///
    /// When `reservation` holds no scope capacity (a programming error, never exhaustion).
    pub fn accept_scope(&self, reservation: &mut Reservation<'_>, init: ScopeInit) -> ScopeIdx {
        assert!(
            reservation.scopes > 0,
            "accept_scope without a reserved scope record"
        );
        let count = init.topology.len();
        let pending: Vec<u8> = (0..count).map(|p| init.topology.pending_of(p)).collect();
        let mut record = ScopeRecord {
            state: AtomicU8::new(ScopeState::Open as u8),
            kind: init.kind,
            owner: init.owner,
            origin: init.origin,
            owner_actor: init.owner_actor,
            band: init.band,
            pool: init.pool,
            cancel: init.cancel,
            members: Vec::new(),
            base_pid: init.base_pid,
            count: count as u32,
            fork_positions: if init.kind == ScopeKind::Forks {
                (0..count)
                    .map(|_| AtomicU8::new(PositionState::Unstarted as u8))
                    .collect()
            } else {
                Vec::new()
            },
            states: Arc::new(MemberStates::new(
                if init.kind == ScopeKind::Forks {
                    0
                } else {
                    count
                },
                count as u32,
            )),
            position_leases: Arc::default(),
            lease_stride: 0,
            stride_kinds: Arc::default(),
            operation_leases: Arc::default(),
            plan: Oop::NULL,
            chained: init.topology.chained,
            operands: init.topology.operands.into(),
            consumer: init.topology.consumer.into(),
            pending,
            ready_next: vec![NO_POSITION; count],
            ready_head: NO_POSITION,
            ready_count: 0,
            aggregate: Aggregate::new(),
            recorded: None,
            delivered: false,
            arrived: false,
            handed_off: false,
            fallback: false,
            credits: init.credits,
            endpoints: init.endpoints.into(),
            channel: None,
            waiters: WaitList::new(),
            handle: init.handle,
            results: init.results,
            inputs: init.inputs,
            minimal_failure: init.minimal_failure,
            minimal_cancellation: init.minimal_cancellation,
            callable: init.callable,
            bindings: init.bindings,
            receiver: init.receiver,
            settled: None,
            awaited: false,
            delivered_failure: Oop::NULL,
            default_allocation: None,
            shared_allocation: None,
            awaits_access: false,
            transactional: false,
            derived: None,
            processes: Oop::NULL,
            window: 0,
        };
        // A collection's or reduction's members are all established at admission: it is closed
        // from the start, and its last settlement records the outcome. A task scope is open until
        // its first join or its exit (§10.2).
        if init.kind != ScopeKind::Forks {
            record
                .state
                .store(ScopeState::Settling as u8, Ordering::Release);
        }
        for position in (0..count).rev() {
            if record.pending[position] == 0 {
                record.push_ready(position as u32);
            }
        }
        let mut scopes = lock(&self.scopes);
        let (slot, generation) = scopes
            .slab
            .insert(record)
            .expect("reserved capacity is present");
        scopes.reserved = scopes.reserved.saturating_sub(1);
        drop(scopes);
        reservation.scopes -= 1;
        ScopeIdx::new(slot, generation)
    }

    /// Accepts one fork of the open task scope `scope` (ADR-018 E.3, Companion §4.2): the child
    /// record from `reservation`, linked to the scope with its position (the next one), its
    /// state `Running` and the scope's unsettled count raised. `None` when the scope is gone or
    /// no longer open — nothing is accepted then.
    pub fn accept_fork(
        &self,
        reservation: &mut Reservation<'_>,
        scope: ScopeIdx,
        init: ChildInit,
    ) -> Option<(ChildIdx, u32)> {
        let mut scopes = lock(&self.scopes);
        let record = scopes.slab.get_mut(scope.slot, scope.generation)?;
        if record.state() != ScopeState::Open {
            return None;
        }
        debug_assert!(
            Arc::ptr_eq(&init.requested, &record.cancel),
            "a fork's record shares its scope's cancellation word (ADR-018 E.4)"
        );
        // Nothing is allocated here where `secure_forks` was called before the acceptance.
        record.secure_forks(1).ok()?;
        let position = record.members.len() as u32;
        let pid = init.pid;
        let idx = self.accept_child(reservation, init);
        let in_order = record.settled.is_some();
        self.with_child_mut(idx, |r| {
            r.scope = Some(scope);
            r.position = position;
            r.in_order = in_order;
        });
        record.members.push(pid);
        record
            .fork_positions
            .push(AtomicU8::new(PositionState::Running as u8));
        record.count = position + 1;
        record.states.unsettled.fetch_add(1, Ordering::AcqRel);
        Some((idx, position))
    }

    /// Secures what `n` more forks of the task scope `idx` need in its record (ADR-018 D.2), before
    /// their acceptance: an error where memory is denied, and nothing for a stale index.
    pub fn secure_forks(&self, idx: ScopeIdx, n: u32) -> Result<(), TryReserveError> {
        self.with_scope_mut(idx, |r| r.secure_forks(n as usize))
            .unwrap_or(Ok(()))
    }

    /// Declares that the task scope `idx` keeps the handles of its settled forks for
    /// [`next_settled`](Self::next_settled) (§10.3). `false`, and no effect, once it has accepted a fork,
    /// and for a stale index: a fork accepted before could be missing from the answers.
    pub fn keep_settled(&self, idx: ScopeIdx) -> bool {
        self.with_scope_mut(idx, |r| {
            let first = r.members.is_empty();
            if first {
                r.settled.get_or_insert_default();
            }
            first
        })
        .unwrap_or(false)
    }

    /// The next settled fork of the task scope `idx`, for its owner (§10.3; ADR-018's amendment "the
    /// owner waits for the next settled child"). An answered fork is not answered again, so the caller
    /// hands the handle on and does nothing that can fail. `None` for a stale index. Allocates nothing.
    pub fn next_settled(&self, idx: ScopeIdx) -> Option<NextSettled> {
        let _zone = NoAllocZone::enter();
        self.with_scope_mut(idx, |r| {
            r.awaited = false;
            let Some(settled) = &mut r.settled else {
                return NextSettled::Undeclared;
            };
            if let Some(handle) = settled.pop_front() {
                return NextSettled::Answered(handle);
            }
            if r.unsettled() == 0 {
                return NextSettled::AllAnswered;
            }
            let offers = r.channel.is_some();
            r.awaited = !offers;
            NextSettled::Unfinished { offers }
        })
    }

    /// Whether a member of the operation `idx` has not settled, and the results that the scope keeps for its
    /// owner ([`keep_settled`](Self::keep_settled)), handed to `visitor`. `false` for a stale index.
    pub fn unfinished_and_kept(&self, idx: ScopeIdx, mut visitor: impl FnMut(Oop)) -> bool {
        self.with_scope(idx, |r| {
            r.settled
                .iter()
                .flatten()
                .for_each(|&handle| visitor(handle));
            r.unsettled() > 0
        })
        .unwrap_or(false)
    }

    /// Whether [`next_settled`](Self::next_settled) would wait: no fork has settled that it has not
    /// answered, and one is unfinished. With `note` the owner waits from here on, and the next
    /// settlement wakes it. `false` for a stale index.
    pub fn awaits_settled(&self, idx: ScopeIdx, note: bool) -> bool {
        self.with_scope_mut(idx, |r| {
            let waits = r.settled.as_ref().is_some_and(VecDeque::is_empty) && r.unsettled() > 0;
            r.awaited = waits && note;
            waits
        })
        .unwrap_or(false)
    }

    /// The scope and position of fork `idx`, if its record lives and is a fork.
    pub fn fork_of(&self, idx: ChildIdx) -> Option<(ScopeIdx, u32)> {
        self.with_child(idx, |r| r.scope.map(|s| (s, r.position)))
            .flatten()
    }

    /// Runs `f` on scope `idx` under the slab's lock; `None` for a stale index.
    pub fn with_scope<R>(&self, idx: ScopeIdx, f: impl FnOnce(&ScopeRecord) -> R) -> Option<R> {
        lock(&self.scopes).slab.get(idx.slot, idx.generation).map(f)
    }

    /// Runs `f` on scope `idx`, mutably, under the slab's lock; `None` for a stale index.
    pub fn with_scope_mut<R>(
        &self,
        idx: ScopeIdx,
        f: impl FnOnce(&mut ScopeRecord) -> R,
    ) -> Option<R> {
        lock(&self.scopes)
            .slab
            .get_mut(idx.slot, idx.generation)
            .map(f)
    }

    /// The [`OperationView`] of scope `idx`, read under the slab's lock; `None` for a stale index.
    pub fn operation_view(&self, idx: ScopeIdx) -> Option<OperationView> {
        self.with_scope(idx, ScopeRecord::view)
    }

    /// The pid of position `position` of the collection or reduction `idx` — its operation's
    /// pid block, `base + position` (F.2) —, whether or not it has been materialised; `None`
    /// for a stale index, a task scope (its forks are children) or a position beyond the count.
    /// Allocates nothing (a lease holder's pid at a mandatory return, B.6).
    pub fn invocation_pid(&self, idx: ScopeIdx, position: u32) -> Option<Pid> {
        self.with_scope(idx, |r| {
            (r.kind != ScopeKind::Forks && position < r.count)
                .then(|| Pid(r.base_pid.0 + u64::from(position)))
        })
        .flatten()
    }

    /// The state of scope `idx`, or `None` once its record is freed.
    pub fn scope_state(&self, idx: ScopeIdx) -> Option<ScopeState> {
        self.with_scope(idx, ScopeRecord::state)
    }

    /// The cancellation word of scope `idx` (E.4).
    pub fn scope_word(&self, idx: ScopeIdx) -> Option<Arc<AtomicBool>> {
        self.with_scope(idx, |r| Arc::clone(&r.cancel))
    }

    /// Connects the members of scope `idx` to `channel`, which the scope keeps until its record is
    /// freed: a collection's before its first invocation runs, a task scope's with its first
    /// supervised fork. Without effect on a stale index.
    pub fn supervise_scope(&self, idx: ScopeIdx, channel: ChannelIdx) {
        self.with_scope_mut(idx, |r| {
            debug_assert!(r.channel.is_none(), "a scope has one channel (ADR-041 I.1)");
            r.channel = Some(channel);
        });
    }

    /// The channel of scope `idx`; `None` where nothing is supervised and for a stale index.
    pub fn channel_of_scope(&self, idx: ScopeIdx) -> Option<ChannelIdx> {
        self.with_scope(idx, |r| r.channel).flatten()
    }

    /// Closes the offer channel of the task scope `idx`, whose body has ended (§19.12.10), and the
    /// caller wakes the processes answered: with [`Closing::Withdraw`] where the cancellation of the
    /// children has been requested ([`cancel_scope`](Self::cancel_scope)), by a body that failed or
    /// was cancelled, by the owner (§10.5) or for a member; else with [`Closing::Abandon`]. Allocates
    /// nothing.
    pub fn close_scope_channel(&self, idx: ScopeIdx) -> EndedOffers {
        let found = self.with_scope(idx, |r| {
            Some((r.channel?, r.cancel.load(Ordering::Acquire)))
        });
        let Some((channel, cancelled)) = found.flatten() else {
            return EndedOffers::default();
        };
        let closing = if cancelled {
            Closing::Withdraw
        } else {
            Closing::Abandon
        };
        self.close_channel(channel, closing)
    }

    /// Closes scope `idx` (the first join or the exit, §10.2): `Open` becomes `Settling`, and
    /// `Settled` at once when nothing is unsettled, the outcome recorded. Answers the state.
    pub fn close_scope(&self, idx: ScopeIdx) -> Option<ScopeState> {
        self.with_scope_mut(idx, |r| {
            if r.state() == ScopeState::Open {
                r.state.store(ScopeState::Settling as u8, Ordering::Release);
            }
            r.try_record();
            r.state()
        })
    }

    /// Records `pid` as waiting for scope `idx` to settle (`WaitReason::Scope`): `false` when the
    /// scope has settled meanwhile or is gone, in which case the caller reads it instead of
    /// parking. Checked and pushed under the lock settlement takes, so no wake is lost. A `pid`
    /// already recorded is not recorded twice: a restart offer may wake the owner many times
    /// before the scope settles (§19.12.9).
    pub fn push_scope_waiter(&self, idx: ScopeIdx, pid: Pid) -> bool {
        self.with_scope_mut(idx, |r| {
            if r.state() != ScopeState::Settling {
                return false;
            }
            r.awaited = false;
            if !r.waiters.as_slice().contains(&pid) {
                r.waiters.push(pid);
            }
            true
        })
        .unwrap_or(false)
    }

    /// Requests the cancellation of scope `idx`'s unfinished members on the runtime's behalf, or
    /// on the scope's owner's (E.4, E.6, D.6, §10.5, Companion §4.5): records the source — C for
    /// the owner's accepted cancellation or the body's, O for the owner's cancellation of the
    /// scope, an operation-level failure apart from child failures — sets
    /// the word, wakes every running member through `wake` and settles every position that has
    /// not started cancelled. When that settles a closed scope, the outcome is recorded and the
    /// owner's waiters are handed to `wake_owner`. Answers whether the source was incorporated:
    /// `false` once the outcome is recorded — a recorded outcome never changes (§10.7), so a
    /// cancellation accepted by a repeated join is that observation's alone —, `None` for a stale
    /// index. Allocation-free.
    pub fn cancel_scope(
        &self,
        idx: ScopeIdx,
        source: CancelSource,
        mut wake: impl FnMut(Pid),
        wake_owner: impl FnOnce(&mut WaitList),
    ) -> Option<bool> {
        let _zone = NoAllocZone::enter();
        let mut owner_waiters = None;
        let incorporated = self.with_scope_mut(idx, |r| {
            if r.recorded.is_some() {
                return false;
            }
            match source {
                CancelSource::OwnerAccepted => r.aggregate.cancellation.owner_accepted = true,
                CancelSource::Scope => r.aggregate.cancellation.scope_cancelled = true,
                CancelSource::Body { cancelled } => {
                    if cancelled {
                        r.aggregate.cancellation.body_cancelled = true;
                    } else {
                        r.aggregate.cancellation.body_failed = true;
                    }
                }
                CancelSource::Operation(entry) => r.aggregate.record_operation_failure(entry),
                CancelSource::Fatal => {}
            }
            r.cancel_members(self, &mut wake);
            if r.try_record() {
                owner_waiters = Some(std::mem::take(&mut r.waiters));
            }
            true
        });
        if let Some(mut waiters) = owner_waiters {
            wake_owner(&mut waiters);
        }
        incorporated
    }

    /// Records an operation-level failure established after every member settled but before the
    /// outcome was delivered — a transfer collection whose handoff cannot be prepared (row 4 of
    /// §27.6.10, §11.9.5): the failure joins the aggregate apart from the child failures and the
    /// recorded outcome becomes `Failed` (§8.9; nobody observed it yet). Allocation-free.
    pub fn fail_operation(&self, idx: ScopeIdx, entry: FailureEntry) -> bool {
        let _zone = NoAllocZone::enter();
        self.with_scope_mut(idx, |r| {
            if r.delivered {
                return false;
            }
            r.aggregate.record_operation_failure(entry);
            if r.recorded.is_some() {
                r.recorded = Some(r.aggregate.arbitrate());
            }
            true
        })
        .unwrap_or(false)
    }

    /// Establishes the scope-cancellation condition of the task scope `idx` for its fork at
    /// `position`, which failed or was cancelled, **before** that fork's outcome is published
    /// (§10.5; ADR-018 D.3 as amended): an owner that has observed the outcome finds the scope
    /// carrying the condition, so what it forks from then on does not begin. The other running
    /// members are woken through `wake`. The failure or the cancellation itself is recorded by
    /// [`settle_member`](Self::settle_member), after the publication; the scope cannot settle in
    /// between, this fork being unsettled. Allocation-free (a [`NoAllocZone`]).
    pub fn cancel_for_member(&self, idx: ScopeIdx, position: u32, mut wake: impl FnMut(Pid)) {
        let _zone = NoAllocZone::enter();
        self.with_scope_mut(idx, |r| r.cancel_others(self, position, &mut wake));
    }

    /// The settlement of the fork `child` of a task scope with `outcome` (ADR-018 D.3 as amended),
    /// after its leases have returned: the scope-cancellation condition where it did not succeed
    /// ([`cancel_for_member`](Self::cancel_for_member)), its outcome published through `publish` and its
    /// record freed ([`settle_child`](Self::settle_child)), and its membership
    /// ([`settle_member`](Self::settle_member)).
    ///
    /// Where the scope keeps its settled forks ([`keep_settled`](Self::keep_settled)) all of it is one
    /// step under the slab's lock, with the fork's place among them. The order in which they are answered
    /// is therefore the one in which their outcomes became visible (§10.3). In separate steps an owner
    /// could have seen one fork settled and another not, and been answered the other first. The child's
    /// shard is locked inside, as at the acceptance.
    ///
    /// A failure or a cancellation wakes the other running members through `wake`, under the lock as
    /// wherever a scope is cancelled: they cannot be gathered, for nothing is allocated here. Everybody
    /// else is woken after it: who waited for this fork and for the scope through `wake_all`, and the
    /// owner that waited for the next fork through `wake`. `None` for a stale index and for a child that
    /// is no fork.
    pub fn settle_fork(
        &self,
        child: ChildIdx,
        outcome: &Settled,
        publish: impl FnOnce(Oop, &Settled, Pid),
        mut wake: impl FnMut(Pid),
        mut wake_all: impl FnMut(&mut WaitList),
    ) -> Option<MemberSettled> {
        let (scope, position, in_order) = self
            .with_child(child, |r| r.scope.map(|s| (s, r.position, r.in_order)))
            .flatten()?;
        let succeeded = matches!(outcome, Settled::Succeeded(_));
        if !in_order {
            if !succeeded {
                self.cancel_for_member(scope, position, &mut wake);
            }
            self.settle_child(child, *outcome, publish, &mut wake_all);
            let member = self.settle_member(scope, position, outcome, wake, wake_all);
            // `None` would say that nothing has been settled, and the fork is.
            debug_assert!(member.is_some(), "a scope outlives its unsettled forks");
            return member;
        }
        let _zone = NoAllocZone::enter();
        let mut of_the_fork = WaitList::new();
        let mut of_the_scope = None;
        let mut awaiting = None;
        let done = self.with_scope_mut(scope, |r| {
            if !succeeded {
                r.cancel_others(self, position, &mut wake);
            }
            let settled = &mut r.settled;
            self.settle_child(
                child,
                *outcome,
                |handle, outcome, origin| {
                    publish(handle, outcome, origin);
                    if let Some(settled) = settled {
                        debug_assert!(settled.len() < settled.capacity(), "secured with the fork");
                        settled.push_back(handle);
                    }
                },
                |waiters| of_the_fork = std::mem::take(waiters),
            );
            awaiting = std::mem::take(&mut r.awaited).then_some(r.owner);
            let mut done = r.settle_position(self, position, outcome, &mut wake);
            if r.try_record() {
                of_the_scope = Some(std::mem::take(&mut r.waiters));
                done.settled = true;
            }
            done
        })?;
        wake_all(&mut of_the_fork);
        if let Some(mut waiters) = of_the_scope {
            wake_all(&mut waiters);
        }
        if let Some(owner) = awaiting {
            wake(owner);
        }
        Some(done)
    }

    /// The settlement of member `position` of scope `idx` with `outcome` (ADR-018 D.3, after the
    /// member's leases returned and its outcome was published): its position state; a failure
    /// recorded in the aggregate at its position (`outcome`'s minimal record's position is
    /// replaced by it), a cancellation as C; either sets the cancellation word, waking the running
    /// members through `wake` and settling the positions that never started cancelled; a
    /// reduction's consumer made ready once its operands are there (answered, for the caller to
    /// claim and materialise); the unsettled count lowered and, in a closed scope at zero, the
    /// outcome recorded and the owner's waiters handed to `wake_owner`. Allocation-free (a
    /// [`NoAllocZone`]); `None` for a stale index.
    pub fn settle_member(
        &self,
        idx: ScopeIdx,
        position: u32,
        outcome: &Settled,
        mut wake: impl FnMut(Pid),
        wake_owner: impl FnOnce(&mut WaitList),
    ) -> Option<MemberSettled> {
        let _zone = NoAllocZone::enter();
        let mut owner_waiters = None;
        let done = self.with_scope_mut(idx, |r| {
            let mut done = r.settle_position(self, position, outcome, &mut wake);
            if r.try_record() {
                owner_waiters = Some(std::mem::take(&mut r.waiters));
                done.settled = true;
            }
            done
        })?;
        if let Some(mut waiters) = owner_waiters {
            wake_owner(&mut waiters);
        }
        Some(done)
    }

    /// The settlement of position `position` of the collection `idx` with a success, when
    /// nothing but its state and the unsettled count changes — a `parallelCollect:`'s or
    /// `parallelDo:`'s position, not chained, consuming nothing (ADR-018 G.4; WS-A7, slice
    /// A7.3) —, through the operation's shared `states` (the caller's view of it): `Running`
    /// becomes `Succeeded` and the count drops without the slab's lock; the settlement that takes
    /// the count to zero locks it to record the outcome and hands the owner's waiters to
    /// `wake_owner`, as [`settle_member`](Self::settle_member) does. A concurrent
    /// cancellation — which only settles the positions that never started — or failure
    /// arbitrates under the lock as before: whichever step finds the count at zero there records
    /// the outcome, once. Answers `false`, settling nothing, when the position is not running
    /// (it has settled). Allocation-free.
    ///
    /// Never for a member of a transactional operation (ADR-020 H.3; [`ScopeRecord::transactional`]):
    /// its owner moves its positions through `Complete` and `Reexecuting` to their established
    /// states under the ledger's lock, which the compare-and-swap from `Running` here would race
    /// with; such a member settles through [`settle_member`](Self::settle_member) (WS-F4.1).
    pub fn settle_succeeded(
        &self,
        idx: ScopeIdx,
        states: &MemberStates,
        position: u32,
        wake_owner: impl FnOnce(&mut WaitList),
    ) -> bool {
        let _zone = NoAllocZone::enter();
        let Some(state) = states.positions.get(position as usize) else {
            return false;
        };
        if state
            .compare_exchange(
                PositionState::Running as u8,
                PositionState::Succeeded as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return false;
        }
        if states.unsettled.fetch_sub(1, Ordering::AcqRel) != 1 {
            return true;
        }
        let mut owner_waiters = None;
        self.with_scope_mut(idx, |r| {
            if r.try_record() {
                owner_waiters = Some(std::mem::take(&mut r.waiters));
            }
        });
        if let Some(mut waiters) = owner_waiters {
            wake_owner(&mut waiters);
        }
        true
    }

    /// Claims up to `out.len()` ready positions of scope `idx` for materialisation (ADR-018 F.3,
    /// G.1): each becomes `Running` and is written to `out`, in readiness order (ascending for a
    /// collection admitted at once). Answers how many; none once the word is set (the positions
    /// that never started were settled cancelled with it) or for a stale index. Allocation-free.
    pub fn claim_positions(&self, idx: ScopeIdx, out: &mut [u32]) -> usize {
        self.with_scope_mut(idx, |r| {
            let mut n = 0;
            while n < out.len() && r.ready_head != NO_POSITION && !r.is_cancelled() {
                let position = r.ready_head;
                r.ready_head = r.ready_next[position as usize];
                r.ready_next[position as usize] = NO_POSITION;
                r.ready_count = r.ready_count.saturating_sub(1);
                r.set_position(position, PositionState::Running);
                out[n] = position;
                n += 1;
            }
            n
        })
        .unwrap_or(0)
    }

    /// Makes the collection or reduction `idx`, just accepted and not yet seen by any driver,
    /// transaction-compatible (ADR-020 A.4, H.2, J.1–J.2, K.4; slices WS-F4.1, WS-F4.2): its
    /// record [`ScopeRecord::transactional`], `processes` the Array of its members' preallocated
    /// `Process` objects, and its readiness the window's ([`ScopeRecord::window`]): `window`, or
    /// 0 for positions a sequential lending chains (H.5: a sequentially lent member always runs
    /// as the head). Every position goes back to `Unstarted`, and those of `0 ..= window` whose
    /// operands are leaves are made ready, lowest first; a later one becomes ready once an
    /// establishment brings it into the window with its operands established
    /// ([`establish_position`](Self::establish_position)) — with a window of 0, M6a's serial
    /// readiness, the fixed tree's postorder putting every operand before its consumer. Answers
    /// the record's window, `None` for a stale index. Allocation-free.
    pub fn make_transactional(&self, idx: ScopeIdx, processes: Oop, window: u32) -> Option<u32> {
        self.with_scope_mut(idx, |r| {
            r.transactional = true;
            r.processes = processes;
            r.window = if r.chained { 0 } else { window };
            r.ready_next.fill(NO_POSITION);
            for position in 0..r.count {
                if r.position_state(position) == Some(PositionState::Ready) {
                    r.set_position(position, PositionState::Unstarted);
                }
            }
            r.ready_head = NO_POSITION;
            r.ready_count = 0;
            r.open_window(0);
            r.window
        })
    }

    /// A member of the transactional operation `idx` has handed its candidate outcome in
    /// (ADR-020 D.1, B.4): its position goes from `Running` — or `Reexecuting`, for the failure a
    /// fatal end hands in on a member's behalf (H.3) — to `Complete` — not settled, so the
    /// operation's `#scope` wait still has an edge to it —, and the owner's waiters are handed to
    /// `wake_owner`, whatever position this is (the owner re-reads its slots). Allocation-free.
    pub fn complete_position(
        &self,
        idx: ScopeIdx,
        position: u32,
        wake_owner: impl FnOnce(&mut WaitList),
    ) {
        let _zone = NoAllocZone::enter();
        let waiters = self.with_scope_mut(idx, |r| {
            if matches!(
                r.position_state(position),
                Some(PositionState::Running | PositionState::Reexecuting)
            ) {
                r.set_position(position, PositionState::Complete);
            }
            std::mem::take(&mut r.waiters)
        });
        if let Some(mut waiters) = waiters {
            wake_owner(&mut waiters);
        }
    }

    /// The owner of the transactional operation `idx` establishes position `position` (ADR-020
    /// D.4, E.4, J.1–J.2, K.4; slices WS-F4.1, WS-F4.2), after the merge or the discard of its
    /// contribution: the position's state — `Succeeded`, `Failed` with its entry recorded in the
    /// aggregate at the position, or `Cancelled`, the C of §8.9 —; for a failure or a
    /// cancellation the derived decision ([`ScopeRecord::derived`], taken in the parent's attempt
    /// `epoch`), which sets the word every member polls and settles the positions that never
    /// started cancelled without running them, waking the running ones through `wake`; for a
    /// success its result counted as established for its consumer (and, chained, for its
    /// successor) and the positions the window now holds made ready
    /// ([`Established::ready`]) unless the word is set. Members of an operation never settle
    /// here: the member settles after its establishment ([`settle_established`](
    /// Self::settle_established)) — one that ended fatally waits for the establishment of the
    /// failure handed in on its behalf. Allocation-free; `None` for a stale index.
    pub fn establish_position(
        &self,
        idx: ScopeIdx,
        position: u32,
        established: Establishment,
        epoch: u64,
        mut wake: impl FnMut(Pid),
    ) -> Option<Established> {
        let _zone = NoAllocZone::enter();
        self.with_scope_mut(idx, |r| {
            let mut done = Established::default();
            match established {
                Establishment::Succeeded => {
                    r.set_position(position, PositionState::Succeeded);
                    // K.4: a reduction's consumer waits for its operands' established results, a
                    // chained successor for its predecessor's (as `settle_member` counts them).
                    let consumer = r
                        .consumer
                        .get(position as usize)
                        .copied()
                        .unwrap_or(NO_POSITION);
                    let next = if r.chained && position + 1 < r.count && consumer != position + 1 {
                        position + 1
                    } else {
                        NO_POSITION
                    };
                    for waiting in [consumer, next] {
                        if let Some(pending) = r.pending.get_mut(waiting as usize) {
                            *pending = pending.saturating_sub(1);
                        }
                    }
                    done.ready = r.open_window(position + 1);
                }
                Establishment::Failed(entry) => {
                    r.set_position(position, PositionState::Failed);
                    let minimal = MinimalFailure {
                        position: u64::from(position),
                        ..entry.minimal
                    };
                    r.aggregate.record_failure(FailureEntry {
                        minimal,
                        description: entry.description,
                    });
                }
                Establishment::Cancelled => {
                    r.set_position(position, PositionState::Cancelled);
                    r.aggregate.cancellation.child_cancelled = true;
                }
            }
            if !matches!(established, Establishment::Succeeded) {
                // E.4: an established failure or cancellation — never a candidate's — derives the
                // operation's cancellation, after the establishment's last step.
                if r.derived.is_none() {
                    r.derived = Some(DerivedCancel {
                        epoch,
                        cause: position,
                    });
                }
                done.derived = r.cancel_members(self, &mut wake);
            }
            done.ready_total = r.ready_count;
            done
        })
    }

    /// The owner of the transactional operation `idx` found position `position`'s contribution
    /// invalid (ADR-020 D.2, E.1): `Complete` becomes `Reexecuting` until its member re-executes
    /// ([`restart_position`](Self::restart_position)). Allocation-free.
    pub fn invalidate_position(&self, idx: ScopeIdx, position: u32) {
        self.with_scope(idx, |r| {
            if r.position_state(position) == Some(PositionState::Complete) {
                r.set_position(position, PositionState::Reexecuting);
            }
        });
    }

    /// The member at `position` of the transactional operation `idx` re-executes (ADR-020 E.1–E.2):
    /// its position runs again. Allocation-free.
    pub fn restart_position(&self, idx: ScopeIdx, position: u32) {
        self.with_scope(idx, |r| {
            if matches!(
                r.position_state(position),
                Some(PositionState::Reexecuting | PositionState::Complete | PositionState::Running)
            ) {
                r.set_position(position, PositionState::Running);
            }
        });
    }

    /// The settlement of member `position` of the transactional operation `idx` (ADR-020 H.3, E.3;
    /// slice WS-F4.1): ADR-018 D.3's minus what its establishment did — its outcome recorded and
    /// its leases returned by the owner —, so only the unsettled count drops, recording the
    /// outcome at zero. A member settles after its establishment — one that ended fatally waits
    /// for the establishment of the failure handed in on its behalf —, or abandoned: a member
    /// that settles without its establishment — at a doom (E.3), or at its owner's fatal end
    /// (D.6) — leaves its position `Cancelled`, the C an abandoned operation never delivers. The
    /// owner's waiters are handed to `wake_owner` when the count reached zero, and always for an
    /// abandonment, which the owner of a doomed family waits for. Allocation-free; answers whether
    /// the operation settled.
    pub fn settle_established(
        &self,
        idx: ScopeIdx,
        position: u32,
        wake_owner: impl FnOnce(&mut WaitList),
    ) -> bool {
        let _zone = NoAllocZone::enter();
        let mut owner_waiters = None;
        let settled = self
            .with_scope_mut(idx, |r| {
                let established = r.position_state(position).is_some_and(|s| s.is_settled());
                if !established {
                    r.set_position(position, PositionState::Cancelled);
                    r.aggregate.cancellation.child_cancelled = true;
                }
                r.states.unsettled.fetch_sub(1, Ordering::AcqRel);
                let settled = r.try_record();
                if settled || !established {
                    owner_waiters = Some(std::mem::take(&mut r.waiters));
                }
                settled
            })
            .unwrap_or(false);
        if let Some(mut waiters) = owner_waiters {
            wake_owner(&mut waiters);
        }
        settled
    }

    /// [`settle_established`](Self::settle_established) for a member whose position is
    /// established (ADR-020 H.3; slice WS-A11.2, as [`settle_succeeded`](Self::settle_succeeded)
    /// for M4's members): only the unsettled count drops, through the operation's shared `states`
    /// without the slab's lock; the settlement that takes it to zero locks the slab to record the
    /// outcome and hands the owner's waiters to `wake_owner`. A position that is not established
    /// — an abandonment, which leaves it `Cancelled` and always wakes the owner — takes
    /// `settle_established`'s locked path. Allocation-free; answers whether the operation settled.
    pub fn settle_established_member(
        &self,
        idx: ScopeIdx,
        states: &MemberStates,
        position: u32,
        wake_owner: impl FnOnce(&mut WaitList),
    ) -> bool {
        let established = states.state(position).is_some_and(|s| s.is_settled());
        if !established {
            return self.settle_established(idx, position, wake_owner);
        }
        let _zone = NoAllocZone::enter();
        if states.unsettled.fetch_sub(1, Ordering::AcqRel) != 1 {
            return false;
        }
        let mut owner_waiters = None;
        let settled = self
            .with_scope_mut(idx, |r| {
                let settled = r.try_record();
                if settled {
                    owner_waiters = Some(std::mem::take(&mut r.waiters));
                }
                settled
            })
            .unwrap_or(false);
        if let Some(mut waiters) = owner_waiters {
            wake_owner(&mut waiters);
        }
        settled
    }

    /// Hands the owner's waiters of scope `idx` to `wake` (ADR-020 D.1 as amended, slice
    /// WS-A11.2): a member that holds a transactional operation's acceptor's role leaves a
    /// contribution to the owner — a failure, an invalid one, one it may not establish —, or the
    /// operation is doomed or established, and wakes the owner parked in its join. Allocation-free.
    pub fn wake_scope_waiters(&self, idx: ScopeIdx, wake: impl FnOnce(&mut WaitList)) {
        let waiters = self.with_scope_mut(idx, |r| std::mem::take(&mut r.waiters));
        if let Some(mut waiters) = waiters {
            wake(&mut waiters);
        }
    }

    /// Spends one of scope `idx`'s tag credits for a materialised position (D.2): answers whether
    /// one was held.
    pub fn spend_scope_credit(&self, idx: ScopeIdx) -> bool {
        self.with_scope_mut(idx, |r| {
            if r.credits == 0 {
                return false;
            }
            r.credits -= 1;
            true
        })
        .unwrap_or(false)
    }

    /// Frees scope `idx`'s record (the exit of E.6, a collection's delivery, D.6): answers the tag
    /// credits it still held, which the caller hands back to the authority tables (D.2), or
    /// `None` for a stale index.
    pub fn free_scope(&self, idx: ScopeIdx) -> Option<u32> {
        let record = lock(&self.scopes).slab.remove(idx.slot, idx.generation)?;
        self.committed_scopes.fetch_sub(1, Ordering::AcqRel);
        if let Some(channel) = record.channel {
            self.free_channel(channel);
        }
        let credits = record.credits;
        drop(record);
        Some(credits)
    }

    /// The scopes, collections and reductions `owner` owns that are still live (D.6: a process
    /// that ends fatally settles them first).
    pub fn scopes_owned_by(&self, owner: Pid) -> Vec<ScopeIdx> {
        let scopes = lock(&self.scopes);
        let mut owned = Vec::new();
        // The live records only, never the slab's peak (slice A16, Foundation §29.1).
        for slot in scopes.slab.live_slots() {
            if let Some((generation, record)) = scopes.slab.entry_at(slot)
                && record.owner == owner
            {
                owned.push(ScopeIdx::new(slot, generation));
            }
        }
        owned
    }

    /// The structured parent of the execution `pid` (Foundation §4.14.2's "structured
    /// ancestors"; ADR-019 I.2, F-34.3-217): the owner of the live task scope one of whose forks
    /// it is, or of the live collection or reduction whose pid block holds it. `None` for an
    /// execution without one — a root process, an independent child, an actor's turn — and once
    /// its scope record is freed, which happens only after the member has settled. Walks the
    /// live scope records under the slab's lock; allocates nothing.
    pub fn structured_parent(&self, pid: Pid) -> Option<Pid> {
        let scopes = lock(&self.scopes);
        for slot in scopes.slab.live_slots() {
            let Some((_, record)) = scopes.slab.entry_at(slot) else {
                continue;
            };
            let member = match record.kind {
                ScopeKind::Forks => record.members.contains(&pid),
                _ => pid.0.wrapping_sub(record.base_pid.0) < u64::from(record.count),
            };
            if member {
                return Some(record.owner);
            }
        }
        None
    }

    /// `pid` and its structured ancestors, nearest first (ADR-019 I.2): what a waiting access's
    /// at-once rule compares the holders of its suspending grants with — "held by the waiting
    /// execution or by one of its structured ancestors" (§4.14.2), whose grants cannot return
    /// before it settles. A fork's parent is its scope's owner, an invocation's its operation's
    /// owner, recursively ([`structured_parent`](Self::structured_parent)); the chain never
    /// repeats a pid. Allocates the answer (a waiting access computes it before it queues, never
    /// in settlement).
    pub fn structured_ancestry(&self, pid: Pid) -> Vec<Pid> {
        let mut chain = vec![pid];
        let mut at = pid;
        while let Some(parent) = self.structured_parent(at) {
            if chain.contains(&parent) {
                break;
            }
            chain.push(parent);
            at = parent;
        }
        chain
    }

    /// Live scope records (`ledgerCounts`' `scopes`, `RuntimeDiagnostics scopes`).
    pub fn scope_count(&self) -> u32 {
        lock(&self.scopes).slab.len() as u32
    }

    /// A row per live structured operation for `RuntimeDiagnostics scopes` (ADR-018 K): kind,
    /// state, owner, positions and unsettled members — counts and pids, never contents.
    pub fn scopes_snapshot(&self) -> Vec<ScopeInfo> {
        lock(&self.scopes)
            .slab
            .iter()
            .map(|r| ScopeInfo {
                kind: r.kind,
                state: r.state(),
                owner: r.owner,
                positions: r.positions().len() as u32,
                unsettled: r.unsettled(),
                cancelled: r.is_cancelled(),
            })
            .collect()
    }

    /// Visits every oop the scope records hold.
    pub(crate) fn trace_scopes(&self, but: &HashSet<ScopeIdx>, visitor: &mut dyn FnMut(&mut Oop)) {
        let scopes = &mut lock(&self.scopes).slab;
        if but.is_empty() {
            scopes.iter_mut().for_each(|record| record.trace(visitor));
            return;
        }
        scopes.each_mut(|slot, generation, record| {
            if !but.contains(&ScopeIdx::new(slot, generation)) {
                record.trace(visitor);
            }
        });
    }
}

/// One row of [`crate::Ledger::scopes_snapshot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeInfo {
    /// The operation.
    pub kind: ScopeKind,
    /// Its lifecycle.
    pub state: ScopeState,
    /// The owner's pid.
    pub owner: Pid,
    /// Its positions (a task scope's forks so far).
    pub positions: u32,
    /// Members not settled yet.
    pub unsettled: u32,
    /// Whether the cancellation word is set.
    pub cancelled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Capacities, OfferIdx, OfferInit, OfferState, Plan, Posting, Reason, Refusal, flags,
    };

    fn entry(position: u64) -> FailureEntry {
        FailureEntry {
            minimal: MinimalFailure {
                position,
                ..MinimalFailure::new(Reason::ApplicationExhaustion, position + 100)
            },
            description: Oop::small_integer(position as i64).unwrap(),
        }
    }

    #[test]
    fn the_aggregate_keeps_the_earliest_k_by_position_whatever_the_arrival_order() {
        // §27.6.6, D.5: forty failures arriving in a scrambled order leave positions 0–15,
        // sorted, and 24 omitted; any other order leaves the same.
        let orders: [Vec<u64>; 3] = [
            (0..40).collect(),
            (0..40).rev().collect(),
            (0..40).map(|i| (i * 17) % 40).collect(),
        ];
        for order in orders {
            let mut aggregate = Aggregate::new();
            for &p in &order {
                aggregate.record_failure(entry(p));
            }
            let kept: Vec<u64> = aggregate
                .failures()
                .iter()
                .map(|e| e.minimal.position)
                .collect();
            assert_eq!(kept, (0..16).collect::<Vec<_>>(), "order {order:?}");
            assert_eq!(aggregate.omitted, 24);
            assert!(aggregate.failure_present);
            assert_eq!(aggregate.arbitrate(), RecordedOutcome::Failed);
        }
    }

    #[test]
    fn arbitration_is_failure_over_the_owners_over_any_cancellation_over_success() {
        let mut aggregate = Aggregate::new();
        assert_eq!(aggregate.arbitrate(), RecordedOutcome::Successful);
        aggregate.cancellation.owner_accepted = true;
        assert_eq!(aggregate.arbitrate(), RecordedOutcome::Cancelled);
        // §10.5: the owner's cancellation of the scope is recorded whatever else was cancelled.
        aggregate.cancellation.child_cancelled = true;
        aggregate.cancellation.scope_cancelled = true;
        assert_eq!(aggregate.arbitrate(), RecordedOutcome::CancelledByOwner);
        // §10.8: so is a failure of the body, unless the owner itself is cancelled (§8.9). It is no
        // cancellation that the scope's failure retains.
        let failing = CancelInfo {
            body_failed: true,
            ..CancelInfo::default()
        };
        assert!(!failing.any());
        for (cancelled, recorded) in [
            (failing, RecordedOutcome::CancelledByOwner),
            (
                CancelInfo {
                    child_cancelled: true,
                    ..failing
                },
                RecordedOutcome::CancelledByOwner,
            ),
            (
                CancelInfo {
                    body_cancelled: true,
                    ..failing
                },
                RecordedOutcome::Cancelled,
            ),
            (
                CancelInfo {
                    owner_accepted: true,
                    ..failing
                },
                RecordedOutcome::Cancelled,
            ),
        ] {
            let mut aggregate = Aggregate::new();
            aggregate.cancellation = cancelled;
            assert_eq!(aggregate.arbitrate(), recorded, "{cancelled:?}");
        }
        aggregate.record_operation_failure(entry(0));
        assert_eq!(aggregate.arbitrate(), RecordedOutcome::Failed);
        assert_eq!(aggregate.failures().len(), 0, "kept apart");
        assert_eq!(aggregate.operation_failures().len(), 1);
        for _ in 0..3 {
            aggregate.record_operation_failure(entry(1));
        }
        assert_eq!(aggregate.operation_failures().len(), OPERATION_ENTRIES);
        assert_eq!(aggregate.omitted_operation, 2);
        let mut visited = 0;
        aggregate.trace(&mut |_| visited += 1);
        assert_eq!(visited, OPERATION_ENTRIES);
        assert!(!CancelInfo::default().any());
    }

    #[test]
    fn topologies_follow_the_contracts_of_section_12() {
        let collect = Topology::collection(3);
        assert_eq!(collect.len(), 3);
        assert!((0..3).all(|p| collect.pending_of(p) == 0));
        // The fixed tree over initial, a, b, c, d (§12.3): ((i a)(b c)) d → nodes in postorder:
        // 0 = (i a), 1 = (b c), 2 = (0 1), 3 = (2 d).
        let tree = Topology::fixed_tree(4);
        assert_eq!(
            tree.operands,
            vec![
                [LEAF, LEAF | 1],
                [LEAF | 2, LEAF | 3],
                [0, 1],
                [2, LEAF | 4]
            ]
        );
        assert_eq!(tree.consumer, vec![2, 2, 3, NO_POSITION]);
        assert_eq!(
            (0..4).map(|p| tree.pending_of(p)).collect::<Vec<_>>(),
            vec![0, 0, 2, 1]
        );
        // Every node consumes exactly two operands; the leaves appear once, in order.
        for n in 1..40u32 {
            let tree = Topology::fixed_tree(n);
            assert_eq!(tree.len(), n as usize, "n inputs, n nodes");
            let mut leaves: Vec<u32> = tree
                .operands
                .iter()
                .flatten()
                .filter(|&&o| o & LEAF != 0)
                .map(|&o| o & !LEAF)
                .collect();
            leaves.sort_unstable();
            assert_eq!(leaves, (0..=n).collect::<Vec<_>>());
            assert_eq!(
                tree.consumer.iter().filter(|&&c| c == NO_POSITION).count(),
                1,
                "one root"
            );
            assert_eq!(
                tree.consumer[n as usize - 1],
                NO_POSITION,
                "the root is last"
            );
            for (p, &[left, right]) in tree.operands.iter().enumerate() {
                for operand in [left, right] {
                    if operand & LEAF == 0 {
                        assert!(operand < p as u32, "postorder: operands first");
                    }
                }
            }
        }
        assert!(Topology::fixed_tree(0).is_empty());
    }

    fn init(kind: ScopeKind, topology: Topology) -> ScopeInit {
        ScopeInit {
            kind,
            owner: Pid(7),
            origin: Pid(7),
            owner_actor: None,
            band: 1,
            pool: PoolId::DEFAULT,
            cancel: Arc::new(AtomicBool::new(false)),
            base_pid: Pid(100),
            topology,
            credits: 0,
            endpoints: Vec::new(),
            handle: Oop::NULL,
            results: Oop::NULL,
            inputs: Oop::NULL,
            minimal_failure: Oop::NULL,
            minimal_cancellation: Oop::NULL,
            callable: Oop::NULL,
            bindings: Oop::NULL,
            receiver: Oop::NULL,
        }
    }

    const ONE_SCOPE: Plan = Plan {
        children: 0,
        endpoints: 0,
        leases: 0,
        scopes: 1,
    };

    #[test]
    fn the_structured_ancestry_climbs_scopes_and_operations_to_their_owners() {
        // ADR-019 I.2 (F-34.3-217; §4.14.2): root 7 forks 20 and 21 in a task scope; fork 20 runs
        // a collection of three invocations (pids 100–102), and invocation 101 forks 30 in a
        // scope of its own. 30's ancestry is 30, 101, 20, 7; a sibling is not an ancestor; an
        // execution without a structured parent — the root, an independent child — is its own
        // whole ancestry. A freed record ends the chain where it was.
        let ledger = Ledger::new(Capacities::default());
        let child = |pid: u64, owner: u64, scope: ScopeIdx| crate::ChildInit {
            pid: Pid(pid),
            handle: Oop::NULL,
            requested: ledger.scope_word(scope).unwrap(),
            hash: 0,
            id: None,
            pool: mt_core::PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(owner),
            origin: Pid(owner),
            result_mode: crate::ResultMode::Repeated,
            parent: None,
            actor: None,
        };
        let forks = |owner: u64| ScopeInit {
            owner: Pid(owner),
            base_pid: Pid(0),
            ..init(ScopeKind::Forks, Topology::default())
        };
        let mut reservation = ledger
            .reserve(Plan {
                children: 3,
                scopes: 3,
                ..Plan::default()
            })
            .unwrap();
        let root_scope = ledger.accept_scope(&mut reservation, forks(7));
        for pid in [20, 21] {
            ledger
                .accept_fork(&mut reservation, root_scope, child(pid, 7, root_scope))
                .unwrap();
        }
        ledger.accept_scope(
            &mut reservation,
            ScopeInit {
                owner: Pid(20),
                ..init(ScopeKind::Collect, Topology::collection(3))
            },
        );
        let inner = ledger.accept_scope(&mut reservation, forks(101));
        ledger
            .accept_fork(&mut reservation, inner, child(30, 101, inner))
            .unwrap();
        drop(reservation);
        assert_eq!(
            ledger.structured_ancestry(Pid(30)),
            vec![Pid(30), Pid(101), Pid(20), Pid(7)]
        );
        assert_eq!(ledger.structured_parent(Pid(102)), Some(Pid(20)));
        assert_eq!(
            ledger.structured_parent(Pid(103)),
            None,
            "beyond the pid block"
        );
        assert_eq!(
            ledger.structured_ancestry(Pid(21)),
            vec![Pid(21), Pid(7)],
            "a sibling's ancestry is not the other's"
        );
        assert_eq!(ledger.structured_ancestry(Pid(7)), vec![Pid(7)], "the root");
        assert_eq!(
            ledger.structured_ancestry(Pid(55)),
            vec![Pid(55)],
            "an independent child"
        );
        ledger.free_scope(inner);
        assert_eq!(ledger.structured_ancestry(Pid(30)), vec![Pid(30)]);
    }

    /// A task scope of process 7 with three supervised forks, 20 to 22, of which 20 waits for an
    /// answer outside every cleanup block and 21 inside one.
    fn scope_with_two_offers(ledger: &Ledger) -> (ScopeIdx, [ChildIdx; 3], [OfferIdx; 2]) {
        let mut reservation = ledger
            .reserve(Plan {
                children: 3,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        let forks = ScopeInit {
            base_pid: Pid(0),
            ..init(ScopeKind::Forks, Topology::default())
        };
        let scope = ledger.accept_scope(&mut reservation, forks);
        assert_eq!(ledger.channel_of_scope(scope), None);
        let channel = ledger.open_channel(Pid(7));
        ledger.supervise_scope(scope, channel);
        assert_eq!(ledger.channel_of_scope(scope), Some(channel));
        let word = ledger.scope_word(scope).unwrap();
        let children = [20, 21, 22].map(|pid| {
            let child = crate::ChildInit {
                pid: Pid(pid),
                handle: Oop::NULL,
                requested: Arc::clone(&word),
                hash: 0,
                id: None,
                pool: mt_core::PoolId::DEFAULT,
                base_priority: 1,
                control_principal: Pid(7),
                origin: Pid(7),
                result_mode: crate::ResultMode::Repeated,
                parent: None,
                actor: None,
            };
            let (idx, _) = ledger.accept_fork(&mut reservation, scope, child).unwrap();
            ledger.supervise_child(idx, channel);
            idx
        });
        let offers = [(20, false), (21, true)].map(|(pid, in_cleanup)| {
            let offer = ledger.reserve_offer(channel, &word, in_cleanup).unwrap();
            let init = OfferInit {
                process: Pid(pid),
                in_cleanup,
                description: Oop::NULL,
            };
            let posting = ledger.post_offer(channel, offer, init, &word);
            assert_eq!(posting, Posting::Posted { wake: None });
            offer
        });
        (scope, children, offers)
    }

    #[test]
    fn whatever_cancels_a_scope_ends_the_offers_before_it_wakes_a_member() {
        // ADR-041 I.3 (F-34.3-684, F-34.3-739; §19.12.10): a member that was woken first and waits
        // inside a cleanup block would find its offer pending and park again for good.
        let operation = CancelSource::Operation(FailureEntry::EMPTY);
        let body = |cancelled| CancelSource::Body { cancelled };
        let sources = [
            CancelSource::OwnerAccepted,
            CancelSource::Scope,
            body(false),
            body(true),
            operation,
            CancelSource::Fatal,
        ];
        let failed = Settled::Failed(Oop::NULL, FailureEntry::EMPTY.minimal);
        type Cancel<'a> = Box<dyn Fn(&Ledger, ScopeIdx, &mut dyn FnMut(Pid)) + 'a>;
        let mut cancels: Vec<Cancel<'_>> = Vec::new();
        for source in sources {
            cancels.push(Box::new(move |ledger, scope, wake| {
                assert_eq!(ledger.cancel_scope(scope, source, wake, |_| {}), Some(true));
            }));
        }
        for outcome in [failed, Settled::Cancelled(Oop::NULL)] {
            cancels.push(Box::new(move |ledger, scope, wake| {
                ledger.settle_member(scope, 2, &outcome, wake, |_| {});
            }));
        }
        cancels.push(Box::new(|ledger, scope, wake| {
            ledger.cancel_for_member(scope, 2, wake);
        }));
        for (at, cancel) in cancels.iter().enumerate() {
            let ledger = Ledger::default();
            let (scope, _, offers) = scope_with_two_offers(&ledger);
            let mut woken = Vec::new();
            cancel(&ledger, scope, &mut |pid| {
                assert_eq!(
                    offers.map(|offer| ledger.offer_state(offer)),
                    [Some(OfferState::Withdrawn), Some(OfferState::Abandoned)],
                    "cancellation {at}"
                );
                woken.push(pid);
            });
            assert!(woken.starts_with(&[Pid(20), Pid(21)]), "cancellation {at}");
        }
    }

    #[test]
    fn a_scopes_channel_closes_with_its_body_and_goes_with_its_record() {
        // §19.12.10; F-34.3-737's ledger half.
        let ledger = Ledger::default();
        let (scope, children, offers) = scope_with_two_offers(&ledger);
        let channel = ledger.channel_of_scope(scope).unwrap();
        // An explicit join closes the scope to forks and leaves the channel open.
        ledger.close_scope(scope);
        assert!(ledger.channel_is_open(channel));
        let ended = ledger.close_scope_channel(scope);
        assert_eq!(ended.processes().collect::<Vec<_>>(), [Pid(20), Pid(21)]);
        assert!(!ledger.channel_is_open(channel));
        for offer in offers {
            let ended = ledger.take_ended_offer(offer).unwrap();
            assert_eq!(ended.state, OfferState::Abandoned);
        }
        assert!(ledger.close_scope_channel(scope).is_empty());
        // The forks end; the channel is the scope's.
        for (position, child) in children.into_iter().enumerate() {
            let outcome = Settled::Succeeded(Oop::NULL);
            assert!(ledger.settle_child(child, outcome, |_, _, _| {}, |_| {}));
            ledger.settle_member(scope, position as u32, &outcome, |_| {}, |_| {});
        }
        assert_eq!(ledger.offer_counts(), (1, 0));
        ledger.free_scope(scope);
        assert_eq!(ledger.offer_counts(), (0, 0));
        assert!(
            ledger.close_scope_channel(scope).is_empty(),
            "a stale index"
        );
        // ADR-041 I.4: for a child that arrives later the channel says whether the scope was
        // cancelled before its body ended, whatever its own word says.
        let word = AtomicBool::new(false);
        for (cancel, refusal) in [(false, Refusal::Lapsed), (true, Refusal::Cancelled)] {
            let ledger = Ledger::default();
            let (scope, ..) = scope_with_two_offers(&ledger);
            let channel = ledger.channel_of_scope(scope).unwrap();
            if cancel {
                ledger.cancel_scope(scope, CancelSource::Scope, |_| {}, |_| {});
            }
            assert_eq!(ledger.close_scope_channel(scope).is_empty(), cancel);
            assert_eq!(ledger.offer_refusal(channel, &word, false), Some(refusal));
        }
    }

    #[test]
    fn a_collections_successes_settle_without_the_lock_and_the_last_records() {
        // ADR-018 G.4 (WS-A7, slice A7.3): the view shares the record's vectors and member
        // states; a success settles through them — the position `Succeeded`, the count lower —
        // and only the last one records the outcome and hands the owner's waiters over. A
        // position that has settled (or never ran) is left alone, and a failure meanwhile still
        // arbitrates under the lock.
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(3)),
        );
        drop(reservation);
        let view = ledger.operation_view(idx).unwrap();
        assert_eq!(
            (view.kind, view.base_pid, view.owner),
            (ScopeKind::Collect, Pid(100), Pid(7))
        );
        assert_eq!(view.operands.len(), 3);
        assert!(!view.chained);
        let mut out = [0u32; 8];
        assert_eq!(ledger.claim_positions(idx, &mut out), 3);
        assert!(ledger.push_scope_waiter(idx, Pid(7)));
        let mut woken = Vec::new();
        assert!(ledger.settle_succeeded(idx, &view.states, 2, |w| woken.extend(w.drain())));
        assert!(
            !ledger.settle_succeeded(idx, &view.states, 2, |_| panic!("settled once")),
            "a settled position is left alone"
        );
        assert_eq!(view.states.unsettled(), 2);
        assert_eq!(ledger.scope_state(idx), Some(ScopeState::Settling));
        assert!(ledger.settle_succeeded(idx, &view.states, 0, |w| woken.extend(w.drain())));
        assert!(woken.is_empty(), "the owner waits for the last");
        assert!(ledger.settle_succeeded(idx, &view.states, 1, |w| woken.extend(w.drain())));
        assert_eq!(woken, vec![Pid(7)]);
        assert_eq!(ledger.scope_state(idx), Some(ScopeState::Settled));
        assert_eq!(
            ledger.with_scope(idx, |r| (r.recorded, r.first_unsettled())),
            Some((Some(RecordedOutcome::Successful), None))
        );
        // A failure among lock-free successes: arbitrated under the lock, the count shared.
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(3)),
        );
        drop(reservation);
        let view = ledger.operation_view(idx).unwrap();
        assert_eq!(ledger.claim_positions(idx, &mut out), 3);
        assert!(ledger.settle_succeeded(idx, &view.states, 0, |_| {}));
        let failed = Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, 101));
        ledger.settle_member(idx, 1, &failed, |_| {}, |_| {});
        assert!(
            view.cancel.load(Ordering::Acquire),
            "the failure set the word"
        );
        assert!(ledger.settle_succeeded(idx, &view.states, 2, |_| {}));
        assert_eq!(
            ledger.with_scope(idx, |r| r.recorded),
            Some(Some(RecordedOutcome::Failed))
        );
    }

    #[test]
    fn a_collection_claims_in_order_and_settles_to_its_owner() {
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(3)),
        );
        drop(reservation);
        assert_eq!(ledger.scope_count(), 1);
        let mut out = [0u32; 8];
        assert_eq!(ledger.claim_positions(idx, &mut out), 3);
        assert_eq!(&out[..3], &[0, 1, 2], "ascending");
        assert_eq!(ledger.claim_positions(idx, &mut out), 0);
        assert_eq!(
            ledger.scope_state(idx),
            Some(ScopeState::Settling),
            "a collection is closed from its admission"
        );
        assert_eq!(ledger.close_scope(idx), Some(ScopeState::Settling));
        assert!(ledger.push_scope_waiter(idx, Pid(7)));
        let mut woken = Vec::new();
        for p in 0..3 {
            let done = ledger
                .settle_member(
                    idx,
                    p,
                    &Settled::Succeeded(Oop::NULL),
                    |_| panic!("no member is woken"),
                    |w| woken.extend(w.drain()),
                )
                .unwrap();
            assert_eq!(done.settled, p == 2);
        }
        assert_eq!(woken, vec![Pid(7)]);
        assert_eq!(ledger.scope_state(idx), Some(ScopeState::Settled));
        assert_eq!(
            ledger.with_scope(idx, |r| r.recorded).flatten(),
            Some(RecordedOutcome::Successful)
        );
        assert_eq!(ledger.free_scope(idx), Some(0));
        assert_eq!(ledger.scope_count(), 0);
        assert_eq!(ledger.scope_state(idx), None);
        assert!(ledger.reserve(ONE_SCOPE).is_ok(), "capacity returned");
    }

    #[test]
    fn a_chained_collection_runs_its_positions_one_at_a_time() {
        // ADR-018 B.7 (WS-F3.6): a sequential lending chains a collection's positions — each is
        // ready once its predecessor succeeded.
        let chained = Topology::collection(3).chained();
        assert_eq!(
            (0..3).map(|p| chained.pending_of(p)).collect::<Vec<_>>(),
            vec![0, 1, 1]
        );
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(&mut reservation, init(ScopeKind::Do, chained));
        drop(reservation);
        let mut out = [0u32; 8];
        for p in 0..3u32 {
            assert_eq!(
                ledger.claim_positions(idx, &mut out),
                1,
                "position {p} alone"
            );
            assert_eq!(out[0], p);
            assert_eq!(
                ledger.claim_positions(idx, &mut out),
                0,
                "its successor waits"
            );
            let done = ledger
                .settle_member(idx, p, &Settled::Succeeded(Oop::NULL), |_| {}, |_| {})
                .unwrap();
            assert_eq!(done.ready, (p < 2).then_some(p + 1));
            assert_eq!(done.settled, p == 2);
        }
        assert_eq!(ledger.free_scope(idx), Some(0));
    }

    #[test]
    fn an_invocations_pid_is_its_place_in_the_pid_block() {
        // B.6's mandatory return reads a lease-holding invocation's pid here (WS-A6).
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let collection = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(3)),
        );
        drop(reservation);
        assert_eq!(ledger.invocation_pid(collection, 0), Some(Pid(100)));
        assert_eq!(ledger.invocation_pid(collection, 2), Some(Pid(102)));
        assert_eq!(
            ledger.invocation_pid(collection, 3),
            None,
            "beyond the count"
        );
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let scope = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Forks, Topology::default()),
        );
        drop(reservation);
        assert_eq!(
            ledger.invocation_pid(scope, 0),
            None,
            "a task scope's forks are children, not invocations"
        );
    }

    #[test]
    fn a_failure_cancels_the_unstarted_and_wakes_the_running() {
        // Companion §4.5, E.4: position 0 of a chained collection fails; position 1 and 2 never
        // start and settle cancelled; the failure is recorded at its position.
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Do, Topology::collection(3).chained()),
        );
        drop(reservation);
        let mut out = [0u32; 4];
        assert_eq!(ledger.claim_positions(idx, &mut out), 1, "only the first");
        assert_eq!(out[0], 0);
        ledger.close_scope(idx);
        let failed = Settled::Failed(
            Oop::NULL,
            MinimalFailure::new(Reason::ApplicationExhaustion, 100)
                .with_flag(flags::DETAIL_OMITTED),
        );
        let mut woken = Vec::new();
        let done = ledger
            .settle_member(idx, 0, &failed, |p| woken.push(p), |_| {})
            .unwrap();
        assert!(done.cancelled && done.settled && done.ready.is_none());
        assert!(woken.is_empty(), "nobody else runs");
        ledger.with_scope(idx, |r| {
            assert!(r.is_cancelled());
            assert_eq!(r.position_state(1), Some(PositionState::Cancelled));
            assert_eq!(r.position_state(2), Some(PositionState::Cancelled));
            assert_eq!(r.recorded, Some(RecordedOutcome::Failed));
            assert_eq!(r.aggregate.failures()[0].minimal.position, 0);
            assert!(r.aggregate.cancellation.child_cancelled);
        });
        assert_eq!(ledger.claim_positions(idx, &mut out), 0);
    }

    #[test]
    fn readiness_follows_the_operands_and_forks_join_one_by_one() {
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let tree = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::FixedTree, Topology::fixed_tree(4)),
        );
        drop(reservation);
        let mut out = [0u32; 4];
        assert_eq!(ledger.claim_positions(tree, &mut out), 2);
        let ok = Settled::Succeeded(Oop::NULL);
        let first = ledger.settle_member(tree, 0, &ok, |_| {}, |_| {}).unwrap();
        assert_eq!(first.ready, None, "node 2 still waits for node 1");
        let second = ledger.settle_member(tree, 1, &ok, |_| {}, |_| {}).unwrap();
        assert_eq!(second.ready, Some(2));
        assert_eq!(ledger.claim_positions(tree, &mut out), 1);
        assert_eq!(out[0], 2);
        // A task scope: forks join while it is open, never after it closed.
        let mut reservation = ledger
            .reserve(Plan {
                children: 2,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        let scope = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Forks, Topology::default()),
        );
        let child = |pid: u64| crate::ChildInit {
            pid: Pid(pid),
            handle: Oop::NULL,
            requested: ledger.scope_word(scope).unwrap(),
            hash: 0,
            id: None,
            pool: mt_core::PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(7),
            origin: Pid(7),
            result_mode: crate::ResultMode::Repeated,
            parent: None,
            actor: None,
        };
        let (a, position) = ledger
            .accept_fork(&mut reservation, scope, child(20))
            .unwrap();
        assert_eq!(position, 0);
        assert_eq!(ledger.fork_of(a), Some((scope, 0)));
        assert_eq!(ledger.close_scope(scope), Some(ScopeState::Settling));
        assert!(
            ledger
                .accept_fork(&mut reservation, scope, child(21))
                .is_none(),
            "closed: nothing accepted"
        );
        assert_eq!(reservation.children(), 1, "the refused fork took nothing");
        drop(reservation);
        let mut woken = Vec::new();
        let cancelled = ledger.cancel_scope(
            scope,
            CancelSource::OwnerAccepted,
            |p| woken.push(p),
            |_| {},
        );
        assert_eq!(cancelled, Some(true));
        assert_eq!(woken, vec![Pid(20)], "the running fork is woken");
        assert_eq!(
            ledger.cancel_scope(
                scope,
                CancelSource::Fatal,
                |_| panic!("set already"),
                |_| {}
            ),
            Some(true)
        );
        let done = ledger
            .settle_member(scope, 0, &Settled::Cancelled(Oop::NULL), |_| {}, |_| {})
            .unwrap();
        assert!(done.settled && !done.cancelled);
        assert_eq!(
            ledger.with_scope(scope, |r| r.recorded).flatten(),
            Some(RecordedOutcome::Cancelled)
        );
        assert_eq!(
            ledger.cancel_scope(scope, CancelSource::OwnerAccepted, |_| {}, |_| {}),
            Some(false),
            "a recorded outcome never changes"
        );
        assert_eq!(ledger.scopes_owned_by(Pid(7)).len(), 2);
        assert_eq!(ledger.scopes_snapshot().len(), 2);
    }

    /// An open task scope of process 7 with the forks 20 and 21, both running.
    fn scope_of_two_forks(ledger: &Ledger) -> (ScopeIdx, [(ChildIdx, u32); 2]) {
        let mut reservation = ledger
            .reserve(Plan {
                children: 2,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        let scope = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Forks, Topology::default()),
        );
        let forks = [20, 21].map(|pid| {
            let child = crate::ChildInit {
                pid: Pid(pid),
                handle: Oop::NULL,
                requested: ledger.scope_word(scope).unwrap(),
                hash: 0,
                id: None,
                pool: mt_core::PoolId::DEFAULT,
                base_priority: 1,
                control_principal: Pid(7),
                origin: Pid(7),
                result_mode: crate::ResultMode::Repeated,
                parent: None,
                actor: None,
            };
            ledger.accept_fork(&mut reservation, scope, child).unwrap()
        });
        (scope, forks)
    }

    #[test]
    fn a_forks_success_is_published_in_a_scope_without_the_condition() {
        let ledger = Ledger::new(Capacities::default());
        let (scope, [(child, _), _]) = scope_of_two_forks(&ledger);
        let done = Settled::Succeeded(Oop::NULL);
        assert!(ledger.settle_child(child, done, |_, _, _| {}, |_| {}));
        assert_eq!(
            ledger.with_scope(scope, ScopeRecord::is_cancelled),
            Some(false)
        );
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "before its scope carries the scope-cancellation condition")]
    fn a_forks_failure_is_not_published_before_the_condition() {
        // §10.5, D.3 as amended: the order an owner on another worker relies on.
        let ledger = Ledger::new(Capacities::default());
        let (_, [(child, _), _]) = scope_of_two_forks(&ledger);
        let failed = Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, 20));
        ledger.settle_child(child, failed, |_, _, _| {}, |_| {});
    }

    #[test]
    fn a_forks_failure_cancels_its_scope_before_the_outcome_is_published() {
        // §10.5, D.3 as amended: between the condition and the fork's settlement the scope is
        // open, carries the condition and accepts forks; it records nothing, though closed.
        let ledger = Ledger::new(Capacities::default());
        let (scope, [(child, failing), (_, sibling)]) = scope_of_two_forks(&ledger);
        let mut woken = Vec::new();
        ledger.cancel_for_member(scope, failing, |p| woken.push(p));
        assert_eq!(woken, vec![Pid(21)], "the sibling, not the failing fork");
        ledger.with_scope(scope, |r| {
            assert!(r.is_cancelled());
            assert_eq!(r.state(), ScopeState::Open);
        });
        assert_eq!(ledger.close_scope(scope), Some(ScopeState::Settling));
        let failed = Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, 20));
        assert!(ledger.settle_child(child, failed, |_, _, _| {}, |_| {}));
        ledger.settle_member(
            scope,
            sibling,
            &Settled::Cancelled(Oop::NULL),
            |_| {},
            |_| {},
        );
        assert_eq!(ledger.with_scope(scope, |r| r.recorded).flatten(), None);
        let done = ledger
            .settle_member(scope, failing, &failed, |_| panic!("woken already"), |_| {})
            .unwrap();
        assert!(done.settled);
        ledger.with_scope(scope, |r| {
            assert_eq!(r.recorded, Some(RecordedOutcome::Failed));
            assert_eq!(r.aggregate.failures().len(), 1);
        });
    }

    /// An open task scope of process 7 with one fork per pid, whose handle is the pid as a
    /// SmallInteger; with the declaration ([`Ledger::keep_settled`]) if `keeps`.
    fn scope_of_forks(ledger: &Ledger, keeps: bool, pids: &[u64]) -> (ScopeIdx, Vec<ChildIdx>) {
        let mut reservation = ledger
            .reserve(Plan {
                children: pids.len() as u32,
                scopes: 1,
                ..Plan::default()
            })
            .unwrap();
        let scope = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Forks, Topology::default()),
        );
        assert!(!keeps || ledger.keep_settled(scope));
        ledger.secure_forks(scope, pids.len() as u32).unwrap();
        let forks = pids.iter().map(|&pid| {
            let child = crate::ChildInit {
                pid: Pid(pid),
                handle: handle(pid),
                requested: ledger.scope_word(scope).unwrap(),
                hash: 0,
                id: None,
                pool: PoolId::DEFAULT,
                base_priority: 1,
                control_principal: Pid(7),
                origin: Pid(7),
                result_mode: crate::ResultMode::Repeated,
                parent: None,
                actor: None,
            };
            let (child, _) = ledger.accept_fork(&mut reservation, scope, child).unwrap();
            child
        });
        let forks = forks.collect();
        (scope, forks)
    }

    /// Runs `body` in a thread of its own and fails once `limit` has passed. For a test whose failure
    /// would otherwise be a wait without an end: the thread is left behind.
    fn within(limit: std::time::Duration, body: impl FnOnce() + Send + 'static) {
        let (ended, end) = std::sync::mpsc::channel();
        let body = std::thread::spawn(move || {
            body();
            let _ = ended.send(());
        });
        if end.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            panic!("no end after {limit:?}");
        }
        if let Err(panic) = body.join() {
            std::panic::resume_unwind(panic);
        }
    }

    /// The handle of the fork `pid` in [`scope_of_forks`].
    fn handle(pid: u64) -> Oop {
        Oop::small_integer(pid as i64).unwrap()
    }

    #[test]
    fn forks_are_answered_in_the_order_of_their_settlement() {
        // §10.3 (D246): each once, whatever the outcome; the queue is a ledger root.
        let ledger = Ledger::new(Capacities::default());
        let (scope, forks) = scope_of_forks(&ledger, true, &[20, 21, 22]);
        let settle = |at: usize, outcome: Settled| {
            let mut woken = Vec::new();
            let done = ledger.settle_fork(
                forks[at],
                &outcome,
                |_, _, _| {},
                |pid| woken.push(pid),
                |_| {},
            );
            assert!(done.is_some());
            woken
        };
        let next = || ledger.next_settled(scope).unwrap();
        let waits = NextSettled::Unfinished { offers: false };
        // Nobody waits for the first two.
        let ok = Settled::Succeeded(Oop::NULL);
        assert!(settle(2, ok).is_empty());
        assert!(settle(0, ok).is_empty());
        let mut roots = Vec::new();
        ledger.with_scope_mut(scope, |r| r.trace(&mut |o| roots.push(*o)));
        assert!(roots.ends_with(&[handle(22), handle(20)]), "{roots:?}");
        assert_eq!(next(), NextSettled::Answered(handle(22)));
        assert_eq!(next(), NextSettled::Answered(handle(20)));
        // The owner waits, and is woken by the next one; twice asked, once noted.
        assert_eq!((next(), next()), (waits, waits));
        assert_eq!(
            ledger.with_scope(scope, ScopeRecord::awaited_member),
            Some(Some(Pid(21))),
            "the last unfinished one is what the owner waits for"
        );
        let failed = Settled::Failed(Oop::NULL, MinimalFailure::new(Reason::VmFault, 21));
        assert_eq!(settle(1, failed), [Pid(7)]);
        assert_eq!(next(), NextSettled::Answered(handle(21)));
        assert_eq!(next(), NextSettled::AllAnswered);
        // A join releases none, and there is nothing left to release.
        assert_eq!(ledger.close_scope(scope), Some(ScopeState::Settled));
        assert_eq!(next(), NextSettled::AllAnswered);
        assert_eq!(
            ledger.with_scope(scope, |r| r.recorded).flatten(),
            Some(RecordedOutcome::Failed)
        );
        ledger.free_scope(scope);
        assert_eq!(ledger.next_settled(scope), None);
    }

    #[test]
    fn a_scope_keeps_its_settled_forks_only_by_a_declaration_before_the_first() {
        let ledger = Ledger::new(Capacities::default());
        let ok = Settled::Succeeded(Oop::NULL);
        let (scope, forks) = scope_of_forks(&ledger, false, &[20, 21]);
        assert_eq!(ledger.next_settled(scope), Some(NextSettled::Undeclared));
        assert!(!ledger.keep_settled(scope));
        ledger.settle_fork(
            forks[0],
            &ok,
            |_, _, _| {},
            |_| panic!("nobody waits"),
            |_| {},
        );
        assert!(!ledger.keep_settled(scope));
        assert_eq!(ledger.next_settled(scope), Some(NextSettled::Undeclared));
        let mut roots = Vec::new();
        ledger.with_scope_mut(scope, |r| r.trace(&mut |o| roots.push(*o)));
        assert!(!roots.contains(&handle(20)), "{roots:?}");
        // Without a fork: twice is as once, also in a scope that a join has closed.
        let (scope, _) = scope_of_forks(&ledger, true, &[]);
        assert!(ledger.keep_settled(scope));
        ledger.close_scope(scope);
        assert!(ledger.keep_settled(scope));
        assert_eq!(ledger.next_settled(scope), Some(NextSettled::AllAnswered));
        // With one it is too late, declared before or not.
        let (scope, _) = scope_of_forks(&ledger, true, &[30]);
        assert!(!ledger.keep_settled(scope));
        assert!(ledger.awaits_settled(scope, false));
    }

    #[test]
    fn an_owner_that_waits_for_any_fork_has_no_edge_to_one_of_several() {
        // ADR-018 J: a chain through one of them is no cycle while another may settle.
        let ledger = Ledger::new(Capacities::default());
        let (scope, _) = scope_of_forks(&ledger, true, &[20, 21]);
        let edge = || {
            ledger
                .with_scope(scope, ScopeRecord::awaited_member)
                .flatten()
        };
        assert_eq!(edge(), Some(Pid(20)), "a join waits for all");
        ledger.next_settled(scope);
        assert_eq!(edge(), None);
        // A wait that ended otherwise leaves the note, which the join's own wait takes away.
        ledger.close_scope(scope);
        assert!(ledger.push_scope_waiter(scope, Pid(7)));
        assert_eq!(edge(), Some(Pid(20)));
    }

    #[test]
    fn a_settling_fork_wakes_its_waiters_and_the_owner_after_the_lock() {
        // The lock is no reentrant one: a wake under it would not come back from these looks.
        within(std::time::Duration::from_secs(60), || {
            for keeps in [true, false] {
                let ledger = Ledger::new(Capacities::default());
                let (scope, forks) = scope_of_forks(&ledger, keeps, &[20]);
                assert!(ledger.push_waiter(forks[0], Pid(7)));
                ledger.next_settled(scope);
                ledger.close_scope(scope);
                let mut lists = 0;
                ledger.settle_fork(
                    forks[0],
                    &Settled::Succeeded(Oop::NULL),
                    |_, _, _| {},
                    |owner| {
                        assert_eq!((keeps, owner), (true, Pid(7)));
                        assert_eq!(ledger.scope_state(scope), Some(ScopeState::Settled));
                    },
                    |_| {
                        assert!(ledger.scope_state(scope).is_some());
                        lists += 1;
                    },
                );
                assert_eq!(lists, 2, "of the fork and of the scope");
            }
        });
    }

    #[test]
    fn who_saw_one_fork_settled_and_another_not_is_answered_the_first() {
        // §10.3: the order is that in which the outcomes became visible. Two workers settle a fork each
        // at once; the owner looks at what they publish and asks.
        within(std::time::Duration::from_secs(60), || {
            const ROUNDS: usize = 20_000;
            let ledger = Ledger::new(Capacities::default());
            let published = [const { AtomicU32::new(0) }; 2];
            let start = std::sync::Barrier::new(3);
            let work = std::sync::Mutex::new((ScopeIdx::new(0, 0), Vec::new()));
            let mut seen = 0;
            // Judged after the threads have ended: a panic between them would leave the two at the barrier.
            let mut wrong = Vec::new();
            std::thread::scope(|threads| {
                for (at, published) in published.iter().enumerate() {
                    let (ledger, start, work) = (&ledger, &start, &work);
                    threads.spawn(move || {
                        for round in 1..=ROUNDS as u32 {
                            start.wait();
                            let child = work.lock().unwrap().1[at];
                            ledger.settle_fork(
                                child,
                                &Settled::Succeeded(Oop::NULL),
                                |_, _, _| published.store(round, Ordering::SeqCst),
                                |_| {},
                                |_| {},
                            );
                            start.wait();
                        }
                    });
                }
                for round in 1..=ROUNDS as u32 {
                    let (scope, forks) = scope_of_forks(&ledger, true, &[20, 21]);
                    *work.lock().unwrap() = (scope, forks);
                    start.wait();
                    let settled = |at: usize| published[at].load(Ordering::SeqCst) == round;
                    // The one that is seen first, if the other is not there in a look after it.
                    let first = loop {
                        if settled(0) {
                            break (!settled(1)).then_some(20);
                        }
                        if settled(1) {
                            break (!settled(0)).then_some(21);
                        }
                    };
                    if let Some(first) = first {
                        seen += 1;
                        let answer = loop {
                            match ledger.next_settled(scope) {
                                Some(NextSettled::Unfinished { .. }) => std::hint::spin_loop(),
                                answer => break answer,
                            }
                        };
                        if answer != Some(NextSettled::Answered(handle(first))) {
                            wrong.push((round, first, answer));
                        }
                    }
                    start.wait();
                    ledger.free_scope(scope);
                }
            });
            println!("one seen before the other in {seen} of {ROUNDS} rounds");
            assert!(
                wrong.is_empty(),
                "{} of {seen}, the first {:?}",
                wrong.len(),
                wrong.first()
            );
            assert!(seen > 0);
        });
    }

    #[test]
    fn an_owner_cancels_its_scope_before_it_settles_and_not_after() {
        // §10.5's table by the scope's state when the owner cancels: open, with the condition
        // established already or not, settling, settled.
        let ledger = Ledger::new(Capacities::default());
        let open = || {
            let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
            ledger.accept_scope(
                &mut reservation,
                init(ScopeKind::Forks, Topology::default()),
            )
        };
        let recorded = |scope| ledger.with_scope(scope, |r| r.recorded).flatten();
        let cancel = |scope, source| ledger.cancel_scope(scope, source, |_| {}, |_| {});
        // Open: the condition, no change of state; the owner's own later acceptance changes
        // nothing of what is recorded, and the first observation delivers it.
        let scope = open();
        assert_eq!(cancel(scope, CancelSource::Scope), Some(true));
        ledger.with_scope(scope, |r| {
            assert!(r.is_cancelled());
            assert_eq!((r.state(), r.recorded), (ScopeState::Open, None));
            assert!(!r.observed_acceptance());
        });
        assert_eq!(cancel(scope, CancelSource::OwnerAccepted), Some(true));
        assert_eq!(ledger.close_scope(scope), Some(ScopeState::Settled));
        assert_eq!(recorded(scope), Some(RecordedOutcome::CancelledByOwner));
        assert_eq!(
            ledger.with_scope(scope, ScopeRecord::observed_acceptance),
            Some(true)
        );
        ledger.with_scope_mut(scope, |r| r.delivered = true);
        assert_eq!(
            ledger.with_scope(scope, ScopeRecord::observed_acceptance),
            Some(false),
            "a repeated observation knows only what it accepts itself"
        );
        // The condition is established already: the owner's cancellation is recorded all the
        // same, whichever event cancelled a child first; a failure still outranks it.
        let scope = open();
        ledger.with_scope_mut(scope, |r| r.aggregate.cancellation.child_cancelled = true);
        assert_eq!(cancel(scope, CancelSource::Scope), Some(true));
        ledger.close_scope(scope);
        assert_eq!(recorded(scope), Some(RecordedOutcome::CancelledByOwner));
        let scope = open();
        cancel(scope, CancelSource::Scope);
        ledger.with_scope_mut(scope, |r| r.aggregate.record_operation_failure(entry(0)));
        ledger.close_scope(scope);
        assert_eq!(recorded(scope), Some(RecordedOutcome::Failed));
        // Settled: nothing changes, the condition included.
        let scope = open();
        ledger.close_scope(scope);
        assert_eq!(cancel(scope, CancelSource::Scope), Some(false));
        assert_eq!(recorded(scope), Some(RecordedOutcome::Successful));
        assert_eq!(
            ledger.with_scope(scope, ScopeRecord::is_cancelled),
            Some(false)
        );
    }

    #[test]
    fn a_handoff_failure_turns_an_undelivered_success_into_a_failure() {
        // F.5, row 4 of §27.6.10: a transfer collection whose handoff cannot be prepared records
        // an operation-level failure after its members settled, before anyone observed it.
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::CollectTransfer, Topology::collection(1)),
        );
        drop(reservation);
        let mut out = [0u32; 1];
        assert_eq!(ledger.claim_positions(idx, &mut out), 1);
        ledger.settle_member(idx, 0, &Settled::Succeeded(Oop::NULL), |_| {}, |_| {});
        let recorded = |ledger: &Ledger| ledger.with_scope(idx, |r| r.recorded).flatten();
        assert_eq!(recorded(&ledger), Some(RecordedOutcome::Successful));
        assert!(ledger.fail_operation(idx, entry(0)));
        assert_eq!(recorded(&ledger), Some(RecordedOutcome::Failed));
        ledger.with_scope(idx, |r| {
            assert!(r.aggregate.failures().is_empty(), "not a child failure");
            assert_eq!(r.aggregate.operation_failures().len(), 1);
        });
        ledger.with_scope_mut(idx, |r| r.delivered = true);
        assert!(
            !ledger.fail_operation(idx, entry(1)),
            "a delivered outcome never changes"
        );
        assert_eq!(
            ledger.with_scope(idx, |r| r.aggregate.operation_failures().len()),
            Some(1)
        );
    }

    #[test]
    fn settlement_and_cancellation_allocate_nothing() {
        // §27.6.8: the guard of mt-heap panics on an allocation inside the zone in debug builds;
        // here the zone is entered by the calls themselves and the test drives every branch.
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(40)),
        );
        drop(reservation);
        let mut out = [0u32; 40];
        assert_eq!(ledger.claim_positions(idx, &mut out), 40);
        ledger.close_scope(idx);
        for p in 0..40u32 {
            let outcome = if p % 2 == 0 {
                Settled::Failed(
                    Oop::NULL,
                    MinimalFailure::new(Reason::ApplicationExhaustion, u64::from(p)),
                )
            } else {
                Settled::Succeeded(Oop::NULL)
            };
            ledger.settle_member(idx, p, &outcome, |_| {}, |_| {});
        }
        ledger.with_scope(idx, |r| {
            assert_eq!(r.aggregate.failures().len(), AGGREGATE_ENTRIES);
            assert_eq!(r.aggregate.omitted, 4);
            assert_eq!(r.state(), ScopeState::Settled);
        });
    }

    #[test]
    fn a_record_is_ordinary_until_ws_f4_1_and_the_new_states_are_unsettled() {
        // ADR-020 A.4, E.4 (slice M6.0): every accepted record is ordinary — not transactional, no
        // derived decision, no members' `Process` objects, whose slot is traced as a ledger
        // root —; the two new position states round-trip their bytes and are not settled, and
        // an unknown byte still reads as cancelled.
        let ledger = Ledger::new(Capacities::default());
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(
            &mut reservation,
            init(ScopeKind::Collect, Topology::collection(3)),
        );
        drop(reservation);
        ledger.with_scope(idx, |r| {
            assert!(!r.transactional);
            assert_eq!(r.derived, None);
            assert!(r.processes.is_null());
        });
        let marker = Oop::small_integer(41).unwrap();
        ledger.with_scope_mut(idx, |r| r.processes = marker);
        let mut seen = Vec::new();
        ledger.with_scope_mut(idx, |r| r.trace(&mut |o| seen.push(*o)));
        assert!(seen.contains(&marker), "the members' processes are a root");
        for state in [PositionState::Complete, PositionState::Reexecuting] {
            assert_eq!(PositionState::from_u8(state as u8), state);
            assert!(!state.is_settled());
        }
        assert_eq!(PositionState::from_u8(9), PositionState::Cancelled);
        assert_eq!(
            DerivedCancel::default(),
            DerivedCancel { epoch: 0, cause: 0 }
        );
    }

    /// Accepts a transactional operation of `kind` over `topology` under `window`, answering its
    /// index and the record's window.
    fn transactional(
        ledger: &Ledger,
        kind: ScopeKind,
        topology: Topology,
        window: u32,
    ) -> (ScopeIdx, u32) {
        let mut reservation = ledger.reserve(ONE_SCOPE).unwrap();
        let idx = ledger.accept_scope(&mut reservation, init(kind, topology));
        drop(reservation);
        let window = ledger.make_transactional(idx, Oop::NULL, window).unwrap();
        (idx, window)
    }

    #[test]
    fn a_transactional_collection_is_ready_through_its_window() {
        // ADR-020 J.2, K.4 (slice WS-F4.2): position q is ready once q <= frontier + window, and
        // the ready positions are claimed lowest first — at admission 0 ..= window, and after each
        // establishment the position the window then reaches. A window of 0 is M6a's serial
        // readiness (J.1), and a chained operation keeps it whatever the window (H.5).
        let ledger = Ledger::new(Capacities::default());
        let (idx, window) = transactional(&ledger, ScopeKind::Collect, Topology::collection(6), 2);
        assert_eq!(window, 2);
        let mut out = [0u32; 8];
        assert_eq!(ledger.claim_positions(idx, &mut out[..1]), 1);
        assert_eq!(out[0], 0, "the frontier's first");
        assert_eq!(ledger.claim_positions(idx, &mut out), 2);
        assert_eq!(&out[..2], &[1, 2]);
        assert_eq!(
            ledger.claim_positions(idx, &mut out),
            0,
            "3 lies past the window"
        );
        // Position 1 completes ahead; the frontier stays at 0 until 0 is established.
        ledger.complete_position(idx, 1, |_| {});
        assert_eq!(ledger.claim_positions(idx, &mut out), 0);
        for (position, ready) in [(0u32, 1u32), (1, 1), (2, 1), (3, 0)] {
            let done = ledger
                .establish_position(idx, position, Establishment::Succeeded, 1, |_| {})
                .unwrap();
            assert_eq!(done.ready, ready, "after position {position}");
            if ready == 1 {
                assert_eq!(ledger.claim_positions(idx, &mut out), 1);
                assert_eq!(out[0], position + 3);
            }
        }
        // Serial: a window of 0, and a chained operation under any window.
        for (topology, window) in [
            (Topology::collection(3), 0),
            (Topology::collection(3).chained(), 16),
        ] {
            let (idx, effective) = transactional(&ledger, ScopeKind::Do, topology, window);
            assert_eq!(effective, 0);
            for position in 0..3u32 {
                assert_eq!(ledger.claim_positions(idx, &mut out), 1, "{position} alone");
                assert_eq!(out[0], position);
                assert_eq!(ledger.claim_positions(idx, &mut out), 0);
                let done = ledger
                    .establish_position(idx, position, Establishment::Succeeded, 1, |_| {})
                    .unwrap();
                assert_eq!(done.ready, u32::from(position < 2));
            }
        }
    }

    #[test]
    fn a_transactional_reduction_keeps_its_readiness_by_operands_within_the_window() {
        // ADR-020 K.4 (slice WS-F4.2): over 0 and 1 2 3 4 the fixed tree's nodes in postorder are
        // (0+1), (2+3), (1+5), (6+4): under a window of 3 the two leaf nodes are ready at once,
        // the third once both its operands are established, the root once the third is — never
        // a node that would predict a result. An established failure readies nothing.
        let ledger = Ledger::new(Capacities::default());
        let (idx, _) = transactional(&ledger, ScopeKind::FixedTree, Topology::fixed_tree(4), 3);
        let mut out = [0u32; 8];
        assert_eq!(ledger.claim_positions(idx, &mut out), 2);
        assert_eq!(&out[..2], &[0, 1]);
        let done = ledger
            .establish_position(idx, 0, Establishment::Succeeded, 1, |_| {})
            .unwrap();
        assert_eq!(done.ready, 0, "node 2 waits for node 1's result");
        let done = ledger
            .establish_position(idx, 1, Establishment::Succeeded, 1, |_| {})
            .unwrap();
        assert_eq!(done.ready, 1);
        assert_eq!(ledger.claim_positions(idx, &mut out), 1);
        assert_eq!(out[0], 2);
        let failed = Establishment::Failed(FailureEntry {
            minimal: MinimalFailure::new(Reason::ApplicationExhaustion, 102),
            description: Oop::NULL,
        });
        let done = ledger
            .establish_position(idx, 2, failed, 1, |_| {})
            .unwrap();
        assert_eq!(done.ready, 0);
        assert!(done.derived);
        ledger.with_scope(idx, |r| {
            assert_eq!(r.position_state(3), Some(PositionState::Cancelled));
        });
    }
}
