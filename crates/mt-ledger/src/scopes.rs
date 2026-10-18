//! The scope record of structured execution (ADR-018 E.2, D.5; §10, §11, §12, §27.6.4–27.6.6):
//! one task scope, parallel collection or reduction from admission to exit, with its operation's
//! aggregate inline, so `--ledger-aggregates` bounds the structured operations alive at once
//! (D.1).
//!
//! **Slice M4.0 declares the types only** (ADR-018 A.5): no slab holds a `ScopeRecord` yet and
//! nothing admits one; [`crate::Plan::scopes`] is committed against
//! [`crate::Capacities::aggregates`] by [`crate::Ledger::reserve`]. WS-F3 adds the slab, the
//! retention rule of [`Aggregate`] (§27.6.6: the earliest K entries in aggregation order),
//! `record_scope`'s arbitration (§8.9) and the walks of settlement (D.3, D.6).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use mt_core::{ActorId, ChildIdx, LeaseIdx, Oop, Pid};

use crate::{MinimalFailure, WaitList};

/// The failure entries an aggregate retains: K = 16 (ADR-003; §27.6.6).
pub const AGGREGATE_ENTRIES: usize = 16;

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
    /// `parallelFold:initial:` (§12.2).
    Fold,
    /// `parallelReduceFixed:initial:` (§12.3).
    FixedTree,
    /// `parallelReduce:initial:` (§12.4; the fixed tree in M4, F.6).
    Associative,
}

/// The state of one position of a collection or reduction (E.2, F.3): a byte per position,
/// secured at admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PositionState {
    /// Not ready yet (a reduction node whose operands are pending).
    Unstarted = 0,
    /// Ready to be claimed and materialised.
    Ready = 1,
    /// Its process is materialised.
    Running = 2,
    /// Settled with a result.
    Succeeded = 3,
    /// Settled with a failure.
    Failed = 4,
    /// Settled cancelled (perhaps without running, Companion §4.5).
    Cancelled = 5,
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
            _ => PositionState::Cancelled,
        }
    }
}

/// A scope's recorded child settlement outcome (§10.5, §8.9: failure, with or without
/// cancellation, over cancellation over success; `task_scope::RECORDED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordedOutcome {
    /// Every member succeeded.
    Successful,
    /// A member or the operation failed.
    Failed,
    /// Cancellation without a failure.
    Cancelled,
}

impl RecordedOutcome {
    /// The Symbol `task_scope::RECORDED` holds.
    pub const fn symbol(self) -> &'static str {
        match self {
            RecordedOutcome::Successful => "successful",
            RecordedOutcome::Failed => "failed",
            RecordedOutcome::Cancelled => "cancelled",
        }
    }
}

/// The cancellation information an aggregate incorporates (D.5): the owner's accepted request,
/// a member's cancellation, the body's cancellation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CancelInfo {
    /// The owner's cancellation was accepted (by a join, E.5).
    pub owner_accepted: bool,
    /// A member settled cancelled.
    pub child_cancelled: bool,
    /// The scope's body was cancelled (E.6).
    pub body_cancelled: bool,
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
    /// Whether any failure was established (the arbitration of §8.9).
    pub failure_present: bool,
    /// The incorporated cancellation.
    pub cancellation: CancelInfo,
    /// The retained child failures, sorted by position; the first `len` are in use.
    pub entries: [FailureEntry; AGGREGATE_ENTRIES],
    /// Entries in use.
    pub len: u8,
    /// Child failures not retained (saturating).
    pub omitted: u32,
    /// Whether the delivered aggregate is explicitly truncated (row 7 of §27.6.10).
    pub truncated: bool,
    /// Operation-level failures (an admission or materialisation failure, a handoff failure).
    pub operation: [FailureEntry; 2],
    /// Operation-level entries in use.
    pub operation_len: u8,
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
            },
            entries: [FailureEntry::EMPTY; AGGREGATE_ENTRIES],
            len: 0,
            omitted: 0,
            truncated: false,
            operation: [FailureEntry::EMPTY; 2],
            operation_len: 0,
            reporting: 0,
        }
    }

    /// Visits the descriptions of the entries in use (ledger roots).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let len = usize::from(self.len).min(AGGREGATE_ENTRIES);
        for entry in &mut self.entries[..len] {
            visitor(&mut entry.description);
        }
        let len = usize::from(self.operation_len).min(self.operation.len());
        for entry in &mut self.operation[..len] {
            visitor(&mut entry.description);
        }
    }
}

/// One structured operation from admission to exit (ADR-018 E.2): its lifecycle, kind and
/// owner, the cancellation word its members poll (E.4), its members — the fork chain, or a
/// collection's pid block and per-position states and leases —, the unsettled count, the
/// aggregate, the recorded outcome, the owner's waiters, and its oops. Everything settlement and
/// exit need is secured at admission (D.2).
#[derive(Debug)]
pub struct ScopeRecord {
    /// Lifecycle ([`ScopeState`]).
    pub state: AtomicU8,
    /// The operation.
    pub kind: ScopeKind,
    /// The owner's pid.
    pub owner: Pid,
    /// The actor whose turn owns the operation, if any (§14, H).
    pub owner_actor: Option<ActorId>,
    /// The cancellation word every member polls as its own, sticky (E.4): a fork's
    /// `ChildRecord.requested` is the same word.
    pub cancel: Arc<AtomicBool>,
    /// Forks: the first record of the chain through `ChildRecord.settle_next`.
    pub first_fork: Option<ChildIdx>,
    /// Forks: the positions handed out so far (the next fork's position).
    pub forks: u32,
    /// A collection's pid block: position `i` is pid `base_pid + i` (F.2).
    pub base_pid: Pid,
    /// A collection's or reduction's number of positions.
    pub count: u32,
    /// The per-position states ([`PositionState`]), secured at admission.
    pub positions: Vec<AtomicU8>,
    /// The per-position leases, secured at admission (`None` without a plan).
    pub position_leases: Vec<Option<LeaseIdx>>,
    /// Members not yet settled; the owner is woken when it reaches zero.
    pub unsettled: AtomicU32,
    /// The failure aggregate (D.5).
    pub aggregate: Aggregate,
    /// The recorded outcome, once settled.
    pub recorded: Option<RecordedOutcome>,
    /// Whether the recorded outcome has been delivered (E.5, E.6).
    pub delivered: bool,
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
}

impl ScopeRecord {
    /// The lifecycle state.
    pub fn state(&self) -> ScopeState {
        ScopeState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// Visits the record's oops.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.handle);
        visitor(&mut self.results);
        visitor(&mut self.inputs);
        visitor(&mut self.minimal_failure);
        self.aggregate.trace(visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_records_and_aggregates_are_fixed_size_data() {
        let mut aggregate = Aggregate::new();
        assert_eq!(aggregate, Aggregate::default());
        assert_eq!(aggregate.entries.len(), AGGREGATE_ENTRIES);
        aggregate.len = 2;
        aggregate.entries[0].description = Oop::small_integer(1).unwrap();
        aggregate.operation_len = 1;
        let mut record = ScopeRecord {
            state: AtomicU8::new(ScopeState::Open as u8),
            kind: ScopeKind::Forks,
            owner: Pid(3),
            owner_actor: None,
            cancel: Arc::new(AtomicBool::new(false)),
            first_fork: None,
            forks: 0,
            base_pid: Pid(0),
            count: 0,
            positions: Vec::new(),
            position_leases: Vec::new(),
            unsettled: AtomicU32::new(0),
            aggregate,
            recorded: None,
            delivered: false,
            waiters: WaitList::new(),
            handle: Oop::NULL,
            results: Oop::NULL,
            inputs: Oop::NULL,
            minimal_failure: Oop::NULL,
        };
        assert_eq!(record.state(), ScopeState::Open);
        let mut visited = 0;
        record.trace(&mut |_| visited += 1);
        assert_eq!(
            visited,
            4 + 2 + 1,
            "four oops, two entries, one operation entry"
        );
        for (v, state) in [
            ScopeState::Open,
            ScopeState::Settling,
            ScopeState::Settled,
            ScopeState::Exited,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(ScopeState::from_u8(v as u8), state);
        }
        assert_eq!(ScopeState::Settling.symbol(), "settling");
        assert_eq!(PositionState::from_u8(4), PositionState::Failed);
        assert_eq!(PositionState::from_u8(9), PositionState::Cancelled);
        assert_eq!(RecordedOutcome::Successful.symbol(), "successful");
        assert_eq!(CancelInfo::default(), aggregate.cancellation);
    }
}
