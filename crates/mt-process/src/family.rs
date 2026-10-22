//! Closed-child families (ADR-020 A.2, B.3–B.4, C.1–C.2; §20.1–20.2, §16.7.2–16.7.4): the record
//! the members of one transaction-compatible collection or reduction share with their parent —
//! the attempt that admitted the operation — and the root every attempt of one transaction shares
//! once a family exists.
//!
//! A member's view is a chain of parts of which only its own redo buffer and the base change while
//! it reads (C.1): the parent's frozen view P ([`FrozenView`], moved into the family at admission
//! and given back when the operation ends), the established members' delta D with their retained
//! reads ([`Delta`], under the family's delta lock, written only by the owner at an
//! establishment), and the family's read version `rv`. The members' candidate outcomes wait in
//! their [`Slot`]s, under the family's slot lock, for the owner's acceptor to establish them in
//! logical order (D.1). Both locks are leaf locks: never held across a safepoint, an allocation or
//! another lock, so a world stop never finds one held (C.2).
//!
//! **Hand-over H9** (ADR-015 amendment, ADR-020 A.2): a member's record is handed to its family's
//! slot and back — its labels detached from its worker first (B.4) — and the frozen parent view is
//! published to the members, each through the family's lock, a release by the giving side and an
//! acquire by the receiving side, once per hand-over; the frozen view is immutable while shared,
//! its oops atomic words that only the collector writes, during the world stop (M).
//!
//! **Tracing** (ADR-020 M): a family is traced once, with its parent's record
//! (`Attempt::operation`) — its frozen view, its delta and its slots, the handed-in members'
//! records among them —, never through a member's link; the root's wait is traced with the
//! transaction's outer attempt.
//!
//! **Slice M6.0 declares the types**, which nothing creates: WS-F4.1 builds the families, the
//! acceptor and the members' lifecycle (`mt_interp::families`), WS-T4.1 the frozen view, the delta
//! and the reads through them.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

pub use mt_authority::tm::Delta;
use mt_authority::tm::{FrozenReads, FrozenRedo};
use mt_core::{AttemptId, Oop, Pid, ScopeIdx};
use mt_ledger::MinimalFailure;

use crate::attempt::{Attempt, MemberMode, RetryWait};

/// What every attempt of one transaction shares once a family exists (ADR-020 A.2, E.3): its age,
/// whether it is doomed, and the wait the doom's detector met — first writer wins —, which the
/// outermost attempt performs at its retry point.
#[derive(Debug)]
pub struct TxRoot {
    /// The transaction's age: its first attempt's id (ADR-020 A.1), kept across retries.
    pub age: AttemptId,
    /// Whether the transaction is doomed: every member polls it at its safepoints (one load,
    /// `InAttempt` only) and stops; the outermost attempt retries (E.3).
    pub doomed: AtomicBool,
    /// The wait a doom's detector met, if any (`RetryWait::Lease` for another transaction's
    /// grant, `RetryWait::Grants` for an ordinary one, `RetryWait::Pending` for a count): the
    /// first writer's. A root while set (ADR-020 M).
    pub wait: Mutex<Option<RetryWait>>,
}

impl TxRoot {
    /// The root of the transaction aged `age`: not doomed, no wait.
    pub fn new(age: AttemptId) -> TxRoot {
        TxRoot {
            age,
            doomed: AtomicBool::new(false),
            wait: Mutex::new(None),
        }
    }

    /// Whether the transaction is doomed (one load).
    pub fn is_doomed(&self) -> bool {
        self.doomed.load(Ordering::Acquire)
    }

    /// Visits the oop the wait holds, if any (the world is stopped: nobody holds the lock).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        let mut wait = self.wait.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(wait) = wait.as_mut() {
            wait.trace(visitor);
        }
    }
}

/// The parent's view frozen into the family at admission (ADR-020 C.1–C.2; P and R_P): its redo
/// buffer and its read set, read by the members without a lock while the parent waits in the
/// operation's join, and given back when the operation ends (C.6). A parent that is itself a member
/// contributes its own chain behind it (H.6), which WS-T4.1 and WS-F4.1 add.
#[derive(Debug, Default)]
pub struct FrozenView {
    /// The parent's shared writes, P.
    pub redo: FrozenRedo,
    /// The parent's shared reads, R_P: every extension revalidates them.
    pub reads: FrozenReads,
}

impl FrozenView {
    /// An empty view (a parent without shared writes or reads).
    pub fn new() -> FrozenView {
        FrozenView::default()
    }

    /// Relocates the view's oops in place (ADR-020 M; the world is stopped).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.redo.trace(visitor);
        self.reads.trace(visitor);
    }
}

/// The kind of a member's outcome (ADR-020 D.4; §16.7.8): a candidate's in its contribution, an
/// established one in its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemberOutcome {
    /// It succeeded: established, its contribution merges into the parent.
    Succeeded,
    /// It failed: established, its contribution is discarded and its failure enters the
    /// aggregate at its position.
    Failed,
    /// It accepted a cancellation: established, its contribution is discarded.
    Cancelled,
}

/// A member's candidate outcome, handed into its slot with its record (ADR-020 B.4, D.1, D.4): the
/// record — its logs, witness and labels — the owner establishes or invalidates, what it ended
/// with, the validated result or the encoded failure description, a failure's minimal record when
/// the description could not be allocated, and the report label whose chunks hold the
/// description (F.2).
#[derive(Debug)]
pub struct Contribution {
    /// The member's attempt record.
    pub record: Box<Attempt>,
    /// The candidate outcome.
    pub outcome: MemberOutcome,
    /// The validated result of a success or the `FailureDescription` of a failure (a root while
    /// handed in), or `Oop::NULL`.
    pub payload: Oop,
    /// A failure's minimal record, when its description could not be allocated (F.6).
    pub minimal: Option<MinimalFailure>,
    /// The member's report label (F.2), whose chunks hold the description and which an
    /// established failure relabels into the parent's.
    pub report: Option<AttemptId>,
}

impl Contribution {
    /// Visits the oops the contribution holds: its record's and its payload.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.record.trace(visitor);
        if !self.payload.is_null() {
            visitor(&mut self.payload);
        }
    }
}

/// The state of one position of a family (ADR-020 C.2), under the family's slot lock.
#[derive(Debug)]
pub enum Slot {
    /// Not started.
    Unstarted,
    /// Its member runs, as the head or as a candidate.
    Running {
        /// How it runs.
        mode: MemberMode,
    },
    /// Its member handed its candidate outcome in and waits for its turn (`WaitReason::Turn`).
    Complete(Box<Contribution>),
    /// Its contribution was invalid: the record handed back for the member to re-execute with
    /// (E.1).
    Reexecute(Box<Attempt>),
    /// Established, with its outcome; the record was consumed by the establishment.
    Established(MemberOutcome),
}

impl Slot {
    /// Visits the oops the slot holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Slot::Complete(contribution) => contribution.trace(visitor),
            Slot::Reexecute(record) => record.trace(visitor),
            Slot::Unstarted | Slot::Running { .. } | Slot::Established(_) => {}
        }
    }
}

/// One family (ADR-020 C.2), behind an `Arc` held by its parent's `Attempt::operation` and by each
/// member's `MemberLink`: the transaction's root, the parent's label and process, the operation's
/// scope record, the number of positions, the window of positions that may run ahead of the
/// frontier (J.2), the family's read version, the frozen parent view, the delta under the delta
/// lock, the slots under the slot lock, and one turn flag per position (J.3). Declared by slice
/// M6.0; WS-F4.1 creates families at a transactional admission.
#[derive(Debug)]
pub struct TxFamily {
    /// The transaction's root.
    pub root: Arc<TxRoot>,
    /// The parent's label: the attempt id of its innermost layer when it admitted the operation.
    pub parent_label: AttemptId,
    /// The parent's process: the operation's owner, which runs the acceptor.
    pub parent: Pid,
    /// The operation's scope record.
    pub scope: ScopeIdx,
    /// The number of positions.
    pub positions: u32,
    /// How many positions past the frontier may run (J.2; `--speculation-window`, 0 serial).
    pub window: u32,
    /// The family's read version: a member starts from it, and only an extension that
    /// revalidated the retained reads raises it (C.4–C.5).
    pub rv: AtomicU64,
    /// The parent's frozen view, P and R_P.
    pub frozen: FrozenView,
    /// D and R_est, under the delta lock (a leaf lock).
    pub delta: Mutex<Delta>,
    /// One slot per position, under the slot lock (a leaf lock).
    pub slots: Mutex<Vec<Slot>>,
    /// One turn flag per position: set by the owner when the frontier reaches a running
    /// candidate (J.3).
    pub turns: Box<[AtomicBool]>,
}

impl TxFamily {
    /// A family of `positions` unstarted positions under `root`, for the operation `scope` that
    /// the parent `parent` admitted under its label `parent_label`, with the parent's frozen view
    /// and the family's read version `rv`. Allocates the slots and the turn flags.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        root: Arc<TxRoot>,
        parent_label: AttemptId,
        parent: Pid,
        scope: ScopeIdx,
        positions: u32,
        window: u32,
        rv: u64,
        frozen: FrozenView,
    ) -> TxFamily {
        TxFamily {
            root,
            parent_label,
            parent,
            scope,
            positions,
            window,
            rv: AtomicU64::new(rv),
            frozen,
            delta: Mutex::new(Delta::new()),
            slots: Mutex::new((0..positions).map(|_| Slot::Unstarted).collect()),
            turns: (0..positions).map(|_| AtomicBool::new(false)).collect(),
        }
    }

    /// Visits every oop the family holds (ADR-020 M): the frozen view's, in place; the delta's
    /// and the slots' under their locks, which no stopped worker holds.
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.frozen.trace(visitor);
        self.delta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .trace(visitor);
        for slot in self
            .slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter_mut()
        {
            slot.trace(visitor);
        }
    }
}

/// The family's part of the TM (ADR-020 C.1–C.4, D.1; WS-T4.1): what a member's view
/// (`tm::Tx::with_view` through `tm::ViewRef`) and the owner's acceptor
/// (`tm::validate_contribution`, `tm::Delta::establish`) read of it. A nested family's link to the
/// family its parent member belongs to (H.6) is WS-F4.1's to add; until then [`outer`] answers
/// `None`, every family hanging under an outer attempt.
///
/// [`outer`]: mt_authority::tm::FamilyTm::outer
impl mt_authority::tm::FamilyTm for TxFamily {
    fn rv(&self) -> &AtomicU64 {
        &self.rv
    }

    fn frozen_redo(&self) -> &FrozenRedo {
        &self.frozen.redo
    }

    fn frozen_reads(&self) -> &FrozenReads {
        &self.frozen.reads
    }

    fn delta(&self) -> &Mutex<Delta> {
        &self.delta
    }

    fn outer(&self) -> Option<&dyn mt_authority::tm::FamilyTm> {
        None
    }
}

impl PartialEq for TxFamily {
    /// A family is equal to itself only: two families are two operations.
    fn eq(&self, other: &TxFamily) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for TxFamily {}

impl PartialEq for TxRoot {
    /// A root is equal to itself only: two roots are two transactions.
    fn eq(&self, other: &TxRoot) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for TxRoot {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attempt::{EntryCheckpoint, MemberLink};
    use crate::frame::FrameRef;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn record(id: u64) -> Box<Attempt> {
        Box::new(Attempt::new(
            AttemptId(id),
            FrameRef {
                index: 0,
                generation: 1,
            },
            id,
            0,
            0,
            EntryCheckpoint::default(),
        ))
    }

    #[test]
    fn a_family_is_traced_once_through_its_parent() {
        // ADR-020 M, C.2 (slice M6.0): the parent's record traces its family — the slots' records
        // and payloads among it — and its root's wait; a member's link traces nothing, so a family
        // is visited once however many members hold it.
        let root = Arc::new(TxRoot::new(AttemptId(5)));
        *root.wait.lock().unwrap() = Some(RetryWait::Grants {
            storage: int(90),
            op: mt_authority::Access::Write,
        });
        let family = Arc::new(TxFamily::new(
            Arc::clone(&root),
            AttemptId(6),
            Pid(1),
            ScopeIdx::new(2, 1),
            3,
            0,
            17,
            FrozenView::new(),
        ));
        assert_eq!(family.slots.lock().unwrap().len(), 3);
        assert_eq!(family.turns.len(), 3);
        assert_eq!(family.rv.load(Ordering::Relaxed), 17);
        assert!(!root.is_doomed());
        // A handed-in member and a member to re-execute.
        let mut member = record(7);
        member.after_commit.push(int(71));
        member.member = Some(MemberLink {
            family: Arc::clone(&family),
            position: 0,
            mode: MemberMode::Head,
        });
        family.slots.lock().unwrap()[0] = Slot::Complete(Box::new(Contribution {
            record: member,
            outcome: MemberOutcome::Succeeded,
            payload: int(72),
            minimal: None,
            report: None,
        }));
        let mut again = record(8);
        again.after_commit.push(int(81));
        family.slots.lock().unwrap()[1] = Slot::Reexecute(again);
        let mut parent = record(6);
        parent.operation = Some(Arc::clone(&family));
        parent.root = Some(Arc::clone(&root));
        let mut seen = Vec::new();
        parent.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(71), int(72), int(81), int(90)]);
        // A member traces neither the family it links to nor the root.
        let mut alone = record(9);
        alone.member = Some(MemberLink {
            family: Arc::clone(&family),
            position: 2,
            mode: MemberMode::Candidate,
        });
        alone.root = Some(root);
        alone.trace(&mut |_| panic!("a member traces no family and no root"));
        // Debug names the family's operation, not its contents, so it never recurses.
        assert!(format!("{alone:?}").contains("MemberLink"));
        let other = TxFamily::new(
            Arc::new(TxRoot::new(AttemptId(5))),
            AttemptId(6),
            Pid(1),
            ScopeIdx::new(2, 1),
            3,
            0,
            17,
            FrozenView::new(),
        );
        assert!(*family != other, "two families are two operations");
    }
}
