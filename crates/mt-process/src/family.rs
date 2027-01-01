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
//! **Slice M6.0 declared the types**; WS-T4.1 built the frozen view, the delta and the reads
//! through them, and WS-F4.1 the families, the acceptor and the members' lifecycle
//! (`mt_interp::families`): a family is created at a transactional admission, its root at the
//! transaction's first, and doomed first writer wins ([`TxRoot::doom`]).
//!
//! **Diagnostics** (ADR-020 N.1; slice WS-E7.1): `RuntimeDiagnostics attempts` reads what the
//! family keeps — its positions, frontier and window, its slots under the slot lock
//! ([`TxFamily::census`], [`TxFamily::slot_view`], allocation-free) and two counts nothing else
//! reads, the invalidations ([`TxFamily::note_invalidation`]) and each position's re-executions
//! ([`TxFamily::note_reexecution`], allocated at the family's first re-execution) — counts and
//! pids only, never contents, locations or versions.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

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
    /// Whether the transaction is doomed: every member stops when it meets it — at its hand-in,
    /// its wake or its re-execution, the one that detects it itself (slice WS-F4.1), and every
    /// running member at its next quantum's poll (`Interpreter::poll_member`; slice WS-F4.2) —;
    /// the outermost attempt retries (E.3).
    pub doomed: AtomicBool,
    /// The wait a doom's detector met, if any (`RetryWait::Lease` for another transaction's
    /// grant, `RetryWait::Grants` for an ordinary one, `RetryWait::Pending` for a count): the
    /// first writer's. A root while set (ADR-020 M).
    pub wait: Mutex<Option<RetryWait>>,
    /// The discards by conflicts of the transaction (ADR-019 B.9; §16.8.2): those before the
    /// attempt the root belongs to, and the executions of members that a conflict discarded in it.
    pub discards: AtomicU32,
}

impl TxRoot {
    /// The root of the transaction aged `age`: not doomed, no wait, no discard.
    pub fn new(age: AttemptId) -> TxRoot {
        TxRoot {
            age,
            doomed: AtomicBool::new(false),
            wait: Mutex::new(None),
            discards: AtomicU32::new(0),
        }
    }

    /// This root of a transaction that conflicts have discarded `discards` times.
    pub fn discarded(self, discards: u32) -> TxRoot {
        self.discards.store(discards, Ordering::Relaxed);
        self
    }

    /// One more discard by a conflict; answers how many there are now.
    pub fn note_discard(&self) -> u32 {
        self.discards
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1)
    }

    /// Whether the transaction is doomed (one load).
    pub fn is_doomed(&self) -> bool {
        self.doomed.load(Ordering::Acquire)
    }

    /// Dooms the transaction (ADR-020 E.3; slice WS-F4.1): sets the flag every member meets and,
    /// when the detector met a wait — another transaction's grant, an
    /// ordinary grant through `awaitAt:`, a pending count (I.4, I.5) —, records it for the
    /// outermost attempt's retry point, **first writer wins**: a later doom's wait does not
    /// replace an earlier one's. Answers whether this call doomed it, so that one detector
    /// arrives at `#familyDoomed` (P). Takes the wait's lock, a leaf lock.
    pub fn doom(&self, wait: Option<RetryWait>) -> bool {
        let mut slot = self.wait.lock().unwrap_or_else(PoisonError::into_inner);
        let first = !self.doomed.swap(true, Ordering::AcqRel);
        if slot.is_none()
            && let Some(wait) = wait.filter(|w| *w != RetryWait::None)
        {
            *slot = Some(wait);
        }
        first
    }

    /// The wait a doom's detector met, taken for the outermost attempt's retry point (E.3):
    /// `RetryWait::None` when none was met.
    pub fn take_wait(&self) -> RetryWait {
        self.wait
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or(RetryWait::None)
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
/// contributes its own chain behind it (H.6): [`TxFamily::outer`], since WS-F4.1.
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
    /// Its read set or its witness passed its bound or could not grow (F.6; slice WS-F4.1): it
    /// discarded its contribution and handed in an exhaustion in place of an outcome, which ends
    /// the operation with an operation-level `ResourceExhausted` failure at its turn.
    Exhausted,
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
    /// established failure relabels into the parent's, while an invalid or abandoned contribution
    /// discards it with its own labels; `None` for a success, a cancellation, a minimal record and
    /// an exhaustion (set since slice WS-X2.1, from `Attempt::report` at the hand-in).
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

/// The slots of a family's positions (ADR-020 C.2), **striped** over a few leaf locks (slice
/// WS-A11.2): position `p`'s slot lies in stripe `p mod n` under that stripe's lock, so the
/// members of a window — consecutive positions — take different locks at their start, hand-in,
/// wake and settlement, where one lock over every slot was the operation's most contended one
/// once 15 workers ran its members. A step holds one slot's stripe at a time; nothing needs two:
/// a member's start decides its mode from the family's frontier (C.3, J.2) — under a window of 0 it
/// is always the head (H.5; slice WS-K23) —, not from its predecessor's slot. Each stripe's lock is
/// a leaf lock, as the single one was (C.2), and is taken once when the family is built, so that
/// its lazily boxed mutex is allocated at the admission and never inside a `NoAllocZone` (an
/// abandonment's). Each stripe has a cache line of its own (128 bytes, Apple silicon's), so that
/// neighbouring positions' locks do not share one.
#[derive(Debug)]
pub struct Slots {
    stripes: Box<[Stripe]>,
    positions: u32,
}

/// One stripe of [`Slots`], aligned to a cache line.
#[derive(Debug)]
#[repr(align(128))]
struct Stripe(Mutex<Vec<Slot>>);

/// One position's slot under its stripe's lock ([`Slots::lock`]).
pub struct SlotGuard<'a> {
    stripe: MutexGuard<'a, Vec<Slot>>,
    at: usize,
}

impl std::ops::Deref for SlotGuard<'_> {
    type Target = Slot;

    fn deref(&self) -> &Slot {
        &self.stripe[self.at]
    }
}

impl std::ops::DerefMut for SlotGuard<'_> {
    fn deref_mut(&mut self) -> &mut Slot {
        &mut self.stripe[self.at]
    }
}

impl Slots {
    /// The most stripes a family's slots are spread over.
    pub const STRIPES: usize = 32;

    /// `positions` unstarted slots over at most [`Slots::STRIPES`] stripes, every stripe's lock
    /// taken once (its mutex allocated now, at the admission).
    pub fn new(positions: u32) -> Slots {
        let n = (positions as usize).clamp(1, Self::STRIPES);
        let stripes: Box<[Stripe]> = (0..n)
            .map(|k| {
                Stripe(Mutex::new(
                    (k..positions as usize)
                        .step_by(n)
                        .map(|_| Slot::Unstarted)
                        .collect(),
                ))
            })
            .collect();
        for stripe in stripes.iter() {
            drop(stripe.0.lock().unwrap_or_else(PoisonError::into_inner));
        }
        Slots { stripes, positions }
    }

    /// The number of positions.
    pub fn len(&self) -> u32 {
        self.positions
    }

    /// Whether the family has no position.
    pub fn is_empty(&self) -> bool {
        self.positions == 0
    }

    /// Position `position`'s slot under its stripe's lock, tried before it blocks
    /// (`mt_core::sync::lock`); `None` past the last position.
    pub fn lock(&self, position: u32) -> Option<SlotGuard<'_>> {
        if position >= self.positions {
            return None;
        }
        let n = self.stripes.len();
        let p = position as usize;
        Some(SlotGuard {
            stripe: mt_core::sync::lock(&self.stripes[p % n].0),
            at: p / n,
        })
    }

    /// Visits the records that members have handed in, or got back to run again.
    pub(crate) fn for_each_record(&self, mut f: impl FnMut(&mut Attempt)) {
        self.for_each(|_, slot| match slot {
            Slot::Complete(contribution) => f(&mut contribution.record),
            Slot::Reexecute(record) => f(record),
            Slot::Unstarted | Slot::Running { .. } | Slot::Established(_) => {}
        });
    }

    /// Visits every slot with its position, stripe by stripe — each stripe's lock held while its
    /// slots are visited, so the visit is no snapshot of the whole family: the diagnostics'
    /// census, the tracing of a stopped world, a test's look.
    pub fn for_each(&self, mut f: impl FnMut(u32, &mut Slot)) {
        let n = self.stripes.len();
        for (k, stripe) in self.stripes.iter().enumerate() {
            let mut slots = stripe.0.lock().unwrap_or_else(PoisonError::into_inner);
            for (at, slot) in slots.iter_mut().enumerate() {
                f((k + at * n) as u32, slot);
            }
        }
    }
}

/// One family (ADR-020 C.2), behind an `Arc` held by its parent's `Attempt::operation` and by each
/// member's `MemberLink`: the transaction's root, the parent's label and process, the operation's
/// scope record, the number of positions, the window of positions that may run ahead of the
/// frontier (J.2), the family's read version, the frozen parent view, the delta under the delta
/// lock, the slots under the slot lock, and one turn flag per position (J.3). Declared by slice
/// M6.0; created since WS-F4.1 at a transactional admission, with its nested link, its code epoch,
/// its frontier and the owner's held arrival.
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
    /// How many positions past the frontier may run as candidates (J.2; `--speculation-window`,
    /// default 16; 0 serial, and 0 for an operation a sequential lending chains, H.5): the scope
    /// record's window, which the ledger's readiness keeps (slice WS-F4.2).
    pub window: u32,
    /// The family's read version: a member starts from it, and only an extension that
    /// revalidated the retained reads raises it (C.4–C.5).
    pub rv: AtomicU64,
    /// The parent's frozen view, P and R_P.
    pub frozen: FrozenView,
    /// D and R_est, under the delta lock (a leaf lock).
    pub delta: Mutex<Delta>,
    /// One slot per position, under its stripe's lock (leaf locks; striped since slice WS-A11.2).
    pub slots: Slots,
    /// One turn flag per position: set by the owner when the frontier reaches a running
    /// candidate — its slot `Running { Candidate }`, read under the slot lock its start publishes
    /// its mode under —, cleared by the candidate's promotion and by every start of its member
    /// (J.3; slice WS-F4.2).
    pub turns: Box<[AtomicBool]>,
    /// One flag per position: set by a member that parks to wait for its contribution's
    /// establishment, under its slot's lock while the slot is not established yet, and taken by
    /// a member that establishes it when it sets the slot established, under the same lock — the
    /// establishment wakes the member only then (slice WS-A11.2): a member that waited without
    /// parking, spinning a moment for its establishment, is not woken; the owner's
    /// establishments wake their members always (D.1).
    pub parked: Box<[AtomicBool]>,
    /// The family the parent belongs to when the parent is itself a member (H.6), with the
    /// parent's position in it — the nested link [`FamilyTm::outer`] answers, behind which the
    /// parent's view chain lies; `None` under an outer attempt (slice WS-F4.1).
    ///
    /// [`FamilyTm::outer`]: mt_authority::tm::FamilyTm::outer
    pub outer: Option<(Arc<TxFamily>, u32)>,
    /// The parent's code epoch at admission (ADR-019 B.10): every member's record starts with
    /// it, and an establishment whose member's epoch is no longer the session's dooms the
    /// transaction (D.2 item 4).
    pub code_epoch: u64,
    /// The frontier: the positions established so far (D.1), written by the owner only, after an
    /// establishment's last step.
    pub frontier: AtomicU32,
    /// The owner's arrival a checkpoint's hold interrupted — `#childEstablished`,
    /// `#childInvalidated` or `#familyDoomed`, by a code the acceptor gives them; 0 for none —,
    /// re-arrived at first by the released join step (ADR-020 D.1, P: the join frame keeps no
    /// phase, and a held arrival's pass is recorded at its re-arrival). Owner-only.
    pub arrival: AtomicU8,
    /// The invalid contributions the owner discarded so far (ADR-020 E.1; N.1's invalidations),
    /// counted by the acceptor and read by the diagnostics only (slice WS-E7.1).
    pub invalidations: AtomicU32,
    /// Each position's re-executions so far (ADR-020 E.1–E.2; N.1), after an invalidation or
    /// after its own stale read: allocated at the family's first re-execution — a family that
    /// re-executes nothing allocates nothing for it — and read by the diagnostics only (slice
    /// WS-E7.1).
    pub reexecutions: OnceLock<Box<[AtomicU32]>>,
    /// The acceptor's role (ADR-020 D.1 as amended by ADR-021, slice WS-A11.2; Q.2's first
    /// lever): held by the one process that establishes the frontier's contributions — the owner
    /// for its join step, or a member for its hand-in, which establishes itself and the complete
    /// successes after it without waking the owner — and taken by a compare-and-swap
    /// ([`try_accept`](Self::try_accept)), so establishments stay one at a time and in logical
    /// order. A holder that leaves it because the frontier's member has not completed looks at the
    /// frontier once more, so a hand-in that found the role taken is never left waiting.
    pub acceptor: AtomicBool,
    /// The operation's pid block's base (ADR-018 F.2): position `i`'s member is `base_pid + i`, so
    /// an establishment wakes a member without asking the ledger (slice WS-A11.2).
    pub base_pid: Pid,
}

/// The positions of a family by the state of their slots, read under the slot lock for the
/// diagnostics (ADR-020 N.1; slice WS-E7.1): counts only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FamilyCensus {
    /// Positions not started: unstarted, or ready and not materialised yet.
    pub unstarted: u32,
    /// Positions whose member runs, as the head or as a candidate.
    pub running: u32,
    /// Positions whose candidate outcome waits for its establishment.
    pub complete: u32,
    /// Positions handed back to their member to re-execute.
    pub reexecute: u32,
    /// Established successes.
    pub succeeded: u32,
    /// Established failures.
    pub failed: u32,
    /// Established cancellations, an exhaustion's position among them (F.6).
    pub cancelled: u32,
}

/// One position's slot as the diagnostics see it (ADR-020 N.1; slice WS-E7.1): its state, and
/// for a candidate outcome handed in its kind, its member's mode and the sizes of its record's
/// logs — counts only, read under the slot lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotView {
    /// Not started.
    Unstarted,
    /// Its member runs.
    Running {
        /// How it runs.
        mode: MemberMode,
    },
    /// Its member handed its candidate outcome in.
    Complete {
        /// How its member ran.
        mode: MemberMode,
        /// The candidate outcome's kind.
        outcome: MemberOutcome,
        /// Read-set entries of its record.
        reads: usize,
        /// Redo entries of its record.
        redo: usize,
        /// Undo entries of its record.
        undo: usize,
        /// Its record's open `atomicNested:` layers.
        layers: usize,
    },
    /// Handed back for a re-execution.
    Reexecute {
        /// How its member ran.
        mode: MemberMode,
    },
    /// Established, with its outcome.
    Established(MemberOutcome),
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
            slots: Slots::new(positions),
            turns: (0..positions).map(|_| AtomicBool::new(false)).collect(),
            parked: (0..positions).map(|_| AtomicBool::new(false)).collect(),
            outer: None,
            code_epoch: 0,
            frontier: AtomicU32::new(0),
            arrival: AtomicU8::new(0),
            invalidations: AtomicU32::new(0),
            reexecutions: OnceLock::new(),
            acceptor: AtomicBool::new(false),
            base_pid: Pid(0),
        }
    }

    /// This family over the pid block based at `base` (ADR-018 F.2; slice WS-A11.2).
    pub fn with_base_pid(self, base: Pid) -> TxFamily {
        TxFamily {
            base_pid: base,
            ..self
        }
    }

    /// The pid of the member at `position` (ADR-018 F.2): the pid block's base plus the
    /// position, whether or not it has started.
    pub fn member_pid(&self, position: u32) -> Pid {
        Pid(self.base_pid.0 + u64::from(position))
    }

    /// Takes the acceptor's role ([`TxFamily::acceptor`]) when nobody holds it: answers whether
    /// this call took it (acquire, so the holder sees what the last holder established).
    pub fn try_accept(&self) -> bool {
        self.acceptor
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
    }

    /// Leaves the acceptor's role (release, so the next holder sees the establishments made).
    pub fn leave_acceptor(&self) {
        self.acceptor.store(false, Ordering::Release);
    }

    /// Whether somebody holds the acceptor's role.
    pub fn accepting(&self) -> bool {
        self.acceptor.load(Ordering::Acquire)
    }

    /// Counts an invalid contribution the owner discarded (ADR-020 E.1; N.1): one relaxed add,
    /// off every path but the invalidation's.
    pub fn note_invalidation(&self) {
        self.invalidations.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts a re-execution of the member at `position` (ADR-020 E.1–E.2; N.1): one relaxed
    /// add, after allocating the counts at the family's first re-execution (the re-execution
    /// allocates its fresh record anyway; never under a lock).
    pub fn note_reexecution(&self, position: u32) {
        let counts = self
            .reexecutions
            .get_or_init(|| (0..self.positions).map(|_| AtomicU32::new(0)).collect());
        if let Some(count) = counts.get(position as usize) {
            count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The re-executions of the member at `position` so far (N.1).
    pub fn reexecutions_of(&self, position: u32) -> u32 {
        self.reexecutions
            .get()
            .and_then(|counts| counts.get(position as usize))
            .map_or(0, |count| count.load(Ordering::Relaxed))
    }

    /// The re-executions of every member so far (N.1).
    pub fn total_reexecutions(&self) -> u32 {
        self.reexecutions.get().map_or(0, |counts| {
            counts
                .iter()
                .map(|count| count.load(Ordering::Relaxed))
                .fold(0, u32::saturating_add)
        })
    }

    /// The positions by the state of their slots (N.1): one pass, stripe by stripe under the
    /// stripes' leaf locks ([`Slots::for_each`]), allocation-free.
    pub fn census(&self) -> FamilyCensus {
        let mut census = FamilyCensus::default();
        self.slots.for_each(|_, slot| {
            let count = match slot {
                Slot::Unstarted => &mut census.unstarted,
                Slot::Running { .. } => &mut census.running,
                Slot::Complete(_) => &mut census.complete,
                Slot::Reexecute(_) => &mut census.reexecute,
                Slot::Established(MemberOutcome::Succeeded) => &mut census.succeeded,
                Slot::Established(MemberOutcome::Failed) => &mut census.failed,
                Slot::Established(MemberOutcome::Cancelled | MemberOutcome::Exhausted) => {
                    &mut census.cancelled
                }
            };
            *count += 1;
        });
        census
    }

    /// The slot of `position` as the diagnostics see it (N.1), under its stripe's lock,
    /// allocation-free; `None` outside the family.
    pub fn slot_view(&self, position: u32) -> Option<SlotView> {
        let slot = self.slots.lock(position)?;
        Some(match &*slot {
            Slot::Unstarted => SlotView::Unstarted,
            Slot::Running { mode } => SlotView::Running { mode: *mode },
            Slot::Complete(contribution) => {
                let record = &contribution.record;
                SlotView::Complete {
                    mode: record
                        .member
                        .as_ref()
                        .map_or(MemberMode::Head, |link| link.mode),
                    outcome: contribution.outcome,
                    reads: record.reads.len(),
                    redo: record.redo.len(),
                    undo: record.undo.len(),
                    layers: record.layers.len(),
                }
            }
            Slot::Reexecute(record) => SlotView::Reexecute {
                mode: record
                    .member
                    .as_ref()
                    .map_or(MemberMode::Head, |link| link.mode),
            },
            Slot::Established(outcome) => SlotView::Established(*outcome),
        })
    }

    /// This family nested in `outer` (ADR-020 H.6): its parent is the member at `position` of
    /// `outer`, whose view chain lies behind this family's frozen view and whose extensions this
    /// family's revalidate.
    pub fn nested_in(self, outer: Arc<TxFamily>, position: u32) -> TxFamily {
        TxFamily {
            outer: Some((outer, position)),
            ..self
        }
    }

    /// This family under the parent's code epoch `code_epoch` (ADR-019 B.10; D.2 item 4).
    pub fn with_code_epoch(self, code_epoch: u64) -> TxFamily {
        TxFamily { code_epoch, ..self }
    }

    /// Whether the verdict decided by the grant held for `position` of the operation `scope`
    /// precedes the member at `member` of this family in the transaction's logical order
    /// (ADR-020 D.2 item 3, D.3): `position` precedes it in this family, or this family hangs
    /// under a position of an enclosing family that `position` precedes there (H.6). A grant of a
    /// nested family — settled inside a member before it completes — or of an unrelated
    /// operation precedes nothing.
    pub fn precedes(&self, scope: ScopeIdx, position: u32, member: u32) -> bool {
        let (mut family, mut at) = (self, member);
        loop {
            if family.scope == scope {
                return position < at;
            }
            match &family.outer {
                Some((outer, parent)) => (family, at) = (&**outer, *parent),
                None => return false,
            }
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
        self.slots.for_each(|_, slot| slot.trace(visitor));
    }
}

/// The family's part of the TM (ADR-020 C.1–C.4, D.1; WS-T4.1): what a member's view
/// (`tm::Tx::with_view` through `tm::ViewRef`) and the owner's acceptor
/// (`tm::validate_contribution`, `tm::Delta::establish`) read of it. A nested family's link to the
/// family its parent member belongs to (H.6) is [`TxFamily::outer`], which [`outer`] answers
/// (slice WS-F4.1): `None` for a family hanging under an outer attempt.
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
        self.outer
            .as_ref()
            .map(|(outer, _)| &**outer as &dyn mt_authority::tm::FamilyTm)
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
            slot: 4,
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
        assert_eq!(family.slots.len(), 3);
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
        *family.slots.lock(0).unwrap() = Slot::Complete(Box::new(Contribution {
            record: member,
            outcome: MemberOutcome::Succeeded,
            payload: int(72),
            minimal: None,
            report: None,
        }));
        let mut again = record(8);
        again.after_commit.push(int(81));
        *family.slots.lock(1).unwrap() = Slot::Reexecute(again);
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

    #[test]
    fn the_diagnostics_read_the_slots_and_the_counts_the_family_keeps() {
        // ADR-020 N.1 (slice WS-E7.1): the census counts the positions by slot, a slot's view
        // names a handed-in outcome's kind with its record's log sizes, and the invalidations and
        // re-executions are counted where they happen; the re-executions' counts are allocated at
        // the first one only.
        let family = TxFamily::new(
            Arc::new(TxRoot::new(AttemptId(5))),
            AttemptId(6),
            Pid(1),
            ScopeIdx::new(2, 1),
            5,
            0,
            17,
            FrozenView::new(),
        );
        assert_eq!(
            family.census(),
            FamilyCensus {
                unstarted: 5,
                ..FamilyCensus::default()
            }
        );
        assert!(family.reexecutions.get().is_none());
        assert_eq!(family.reexecutions_of(1), 0);
        let mut member = record(7);
        member.member = Some(MemberLink {
            family: Arc::new(TxFamily::new(
                Arc::new(TxRoot::new(AttemptId(5))),
                AttemptId(6),
                Pid(1),
                ScopeIdx::new(2, 1),
                1,
                0,
                17,
                FrozenView::new(),
            )),
            position: 1,
            mode: MemberMode::Candidate,
        });
        *family.slots.lock(0).unwrap() = Slot::Established(MemberOutcome::Succeeded);
        *family.slots.lock(1).unwrap() = Slot::Complete(Box::new(Contribution {
            record: member,
            outcome: MemberOutcome::Failed,
            payload: Oop::NULL,
            minimal: None,
            report: None,
        }));
        *family.slots.lock(2).unwrap() = Slot::Running {
            mode: MemberMode::Head,
        };
        *family.slots.lock(3).unwrap() = Slot::Reexecute(record(8));
        assert_eq!(
            family.census(),
            FamilyCensus {
                unstarted: 1,
                running: 1,
                complete: 1,
                reexecute: 1,
                succeeded: 1,
                ..FamilyCensus::default()
            }
        );
        assert_eq!(
            family.slot_view(1),
            Some(SlotView::Complete {
                mode: MemberMode::Candidate,
                outcome: MemberOutcome::Failed,
                reads: 0,
                redo: 0,
                undo: 0,
                layers: 0,
            })
        );
        assert_eq!(
            family.slot_view(3),
            Some(SlotView::Reexecute {
                mode: MemberMode::Head
            })
        );
        assert_eq!(family.slot_view(5), None);
        family.note_invalidation();
        family.note_reexecution(3);
        family.note_reexecution(3);
        family.note_reexecution(1);
        family.note_reexecution(9);
        assert_eq!(family.invalidations.load(Ordering::Relaxed), 1);
        assert_eq!(family.reexecutions_of(3), 2);
        assert_eq!(family.reexecutions_of(1), 1);
        assert_eq!(family.reexecutions_of(9), 0);
        assert_eq!(family.total_reexecutions(), 3);
    }
}
