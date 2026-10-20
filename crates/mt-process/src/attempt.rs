//! The attempt record of a transaction (ADR-019 B.3; §16.1, §16.5, §17.1–17.3): what one attempt
//! of `Transaction atomic:` keeps while it runs — its ids and read version, the logs of its
//! rollback coverage and its shared accesses, the per-process state copied at entry, its chunks
//! and quota charges, its deferred effects — boxed in [`crate::Process::attempt`].
//!
//! The record lives in its process, so it moves with it between workers through hand-over H1
//! (ADR-015) and is traced with the process's roots (ADR-019 M, [`Attempt::trace`]). The ledger
//! keeps no record of an attempt: rollback and the end of its process allocate nothing (B.7), and
//! its one reporting reservation is the process's (`Process.reserved_failure`, L.7).
//!
//! **Slice M5.0 declares the types** (ADR-019 A.4): nothing creates a record yet. WS-T1.1 builds
//! entry, the undo log, the entry checkpoint, the chunks and the quota credits, commit and abort;
//! WS-T1.2 the retry (B.6) with WS-T2.1's read set and redo buffer (`mt_authority::tm`); WS-T1.3
//! the `afterCommit:` registrations (H.4) and [`Attempt::census`]'s use in `RuntimeDiagnostics
//! attempts` (N). M6 fills [`Attempt::local_grants`], [`Attempt::parent`] and
//! [`Attempt::marks`] (closed children, B.11). The logs keep their entries private so that their
//! owner may change the representation without changing a caller.

use mt_authority::Selection;
use mt_authority::tm::{Location, ReadCounts, ReadSet, RedoBuffer, RedoCounts};
use mt_core::{AttemptId, LeaseIdx, Oop};

use crate::frame::FrameRef;

/// What the boundary frame waits for at the retry point (ADR-019 B.6 step 3), after the rollback
/// and the backoff, before the next attempt begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryWait {
    /// Nothing beyond the backoff (B.9): a failed commit, a read whose extension failed, a
    /// changed code epoch.
    None,
    /// A waiting access inside the attempt (`awaitAt:`, `awaitAt:put:`) met an ordinary grant
    /// over this storage object that suspends it (I.3): the rolled-back attempt waits on the
    /// suspending leases themselves — their `waiters`, which a grant's return wakes —, outside
    /// the storage's FIFO, and re-executes from its start when woken. A root while the frame
    /// waits.
    Grants(Oop),
}

impl RetryWait {
    /// Visits the oop the wait holds, if any.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        if let RetryWait::Grants(storage) = self {
            visitor(storage);
        }
    }
}

/// The old contents of an undo entry (ADR-019 C.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// The reference a pointer slot, a context's temporary or a `Granted` cell held (a root).
    Oop(Oop),
    /// The 64-bit unit of a byte or word object that a byte or word write changes.
    Word(u64),
}

/// One undo entry (ADR-019 C.2): `(target, unit, old)` — the location written, read just before
/// the store under the authority the store was checked under, and its old contents. A rollback
/// replays the log backwards with trusted stores, so the oldest value is restored last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndoEntry {
    /// What was written: a slot or unit of an owner-only object, a temporary of an older
    /// `Context` (C.3), or a `Granted` cell of a storage the process borrows exclusively.
    pub location: Location,
    /// Its contents before the attempt's first write of it.
    pub old: Undone,
}

impl UndoEntry {
    /// Visits the oops the entry holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.location.trace(visitor);
        if let Undone::Oop(old) = &mut self.old {
            visitor(old);
        }
    }
}

/// The number of entries of the undo log's direct-mapped filter (ADR-019 C.2, open question 13).
pub const UNDO_FILTER_WAYS: usize = 64;

/// The undo log of owner-only storage (ADR-019 C.2; §3.4.1's second row, §17.2): eager, in place,
/// one entry per first write of a unit while the filter remembers it — a miss logs again, which a
/// backward replay makes harmless. The attempt's own allocations take no entry (a discard takes
/// them away), and neither does anything of the attempt's frames (C.3). The filter, keyed by
/// `(identity hash, unit)`, holds oops and is cleared at every collection rather than relocated
/// ([`UndoLog::trace`]), as the interpreter's method cache is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoLog {
    entries: Vec<UndoEntry>,
    filter: [Option<(Oop, usize)>; UNDO_FILTER_WAYS],
}

impl Default for UndoLog {
    fn default() -> UndoLog {
        UndoLog::new()
    }
}

impl UndoLog {
    /// An empty log.
    pub const fn new() -> UndoLog {
        UndoLog {
            entries: Vec::new(),
            filter: [None; UNDO_FILTER_WAYS],
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the log is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in logging order (a rollback replays them backwards).
    pub fn entries(&self) -> &[UndoEntry] {
        &self.entries
    }

    /// Empties the log and its filter, keeping the capacity (a commit, a rollback;
    /// allocation-free).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.filter = [None; UNDO_FILTER_WAYS];
    }

    /// Visits every oop the entries hold, and clears the filter, whose oops a collection does
    /// not relocate (ADR-019 C.2).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
        self.filter = [None; UNDO_FILTER_WAYS];
    }
}

/// The per-process state copied at an attempt's entry (ADR-019 C.4, B.4; §17.1, §17.3;
/// F-34.3-014): vectors only their process writes, so a retry and an abort restore them wholesale
/// after dropping frames and overwrite nobody's change; a commit keeps the current values. With
/// the boundary frame, the read version and the log marks it is §17.1's checkpoint — ADR-003's
/// "never a stack copy". The cancellation request word is not snapshot data (§16.7.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryCheckpoint {
    /// The value-stack height at entry, below the boundary frame's receiver and argument.
    pub operand_height: usize,
    /// `Process.dyn_bindings` (§6.3).
    pub dyn_bindings: Vec<(Oop, Oop)>,
    /// `Process.proc_local` (§6.4).
    pub proc_local: Vec<(Oop, Oop)>,
    /// `Process.authority.alloc_stack`: the selected allocation domains (§4.12.2).
    pub alloc_stack: Vec<Selection>,
    /// `Process.alloc_authorities`, parallel to [`alloc_stack`](Self::alloc_stack).
    pub alloc_authorities: Vec<Oop>,
    /// The `NAME` slot of the `Process` object (`mt_core::layout::process_object::NAME`).
    pub name: Oop,
    /// `Process.reserved_exhaustion` (ADR-018 C.6).
    pub reserved_exhaustion: Oop,
    /// `Process.cancel.mask_depth` (§8.4).
    pub mask_depth: u32,
    /// The length of `Process.handlers`.
    pub handlers: usize,
}

impl EntryCheckpoint {
    /// Visits every oop the copies hold (ADR-019 M).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for (k, v) in self
            .dyn_bindings
            .iter_mut()
            .chain(self.proc_local.iter_mut())
        {
            visitor(k);
            visitor(v);
        }
        self.alloc_authorities.iter_mut().for_each(&mut *visitor);
        for oop in [&mut self.name, &mut self.reserved_exhaustion] {
            if !oop.is_null() {
                visitor(oop);
            }
        }
    }
}

/// The address ranges of an attempt's chunks (ADR-019 C.2, J.7): an `InAttempt` access tells the
/// attempt's own allocations — written in place and read plainly, wherever they live, a shared
/// region included — from older storage by a range check. Addresses are the heap's virtual
/// addresses (`Oop::raw`), which a collection moves: the record keeps them current after every
/// collection (WS-T1.1). No oop, so nothing to trace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkRanges {
    ranges: Vec<(u64, u64)>,
}

impl ChunkRanges {
    /// No range.
    pub const fn new() -> ChunkRanges {
        ChunkRanges { ranges: Vec::new() }
    }

    /// Number of ranges.
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    /// Whether there is none (the attempt allocated nothing).
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// Whether `oop` lies in one of the ranges: an object the attempt allocated.
    pub fn contains(&self, oop: Oop) -> bool {
        oop.is_reference()
            && self
                .ranges
                .iter()
                .any(|&(start, end)| (start..end).contains(&oop.raw()))
    }

    /// Forgets every range (a commit, a rollback).
    pub fn clear(&mut self) {
        self.ranges.clear();
    }
}

/// What an attempt's allocations charged to allocation-lease quotas (ADR-019 C.6): words per
/// lease, credited back without allocating at a retry and an abort, so internal retries never
/// wear a lease down (§16.1, §16.5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuotaCharges {
    charges: Vec<(LeaseIdx, u64)>,
}

impl QuotaCharges {
    /// No charge.
    pub const fn new() -> QuotaCharges {
        QuotaCharges {
            charges: Vec::new(),
        }
    }

    /// Number of leases charged.
    pub fn len(&self) -> usize {
        self.charges.len()
    }

    /// Whether nothing was charged.
    pub fn is_empty(&self) -> bool {
        self.charges.is_empty()
    }

    /// The words charged to `lease`.
    pub fn charged(&self, lease: LeaseIdx) -> u64 {
        self.charges
            .iter()
            .filter(|(l, _)| *l == lease)
            .map(|(_, words)| words)
            .sum()
    }

    /// Forgets every charge (a commit keeps them, a credit-back has returned them).
    pub fn clear(&mut self) {
        self.charges.clear();
    }
}

/// A nested layer's marks in the logs (ADR-019 B.3, B.11): where a closed child's undo segment,
/// redo layer and read set begin. Zero for an outer attempt, and so always in M5; M6 fills them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerMarks {
    /// The undo log's length at the layer's start.
    pub undo: u32,
    /// The redo buffer's length at the layer's start.
    pub redo: u32,
    /// The read set's length at the layer's start.
    pub reads: u32,
}

/// Counts per log and per storage class of an attempt (ADR-019 C.10, N): available in every
/// build, never contents, locations or versions. C.10's harness checks that an owner-only slot
/// written twice is logged once, that a `Granted` cell takes an undo entry, that the attempt's own
/// object takes none, and that only shared reads and writes take read-set and redo entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Undo entries of slots and units: owner-only objects and older contexts.
    pub undo_slots: usize,
    /// Undo entries of `Granted` cells (an exclusive ordinary borrow of a `SharedStorage`).
    pub undo_cells: usize,
    /// Read-set entries per kind.
    pub reads: ReadCounts,
    /// Redo entries per kind.
    pub redo: RedoCounts,
    /// The `afterCommit:` blocks registered.
    pub after_commit: usize,
    /// The transaction-local grants held (M6).
    pub local_grants: usize,
    /// The attempts that came before this one.
    pub retries: u32,
}

/// One attempt of a transaction (ADR-019 B.3); see the module documentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// This attempt's id, fresh per attempt, retries included (A.1).
    pub id: AttemptId,
    /// The transaction's age: its first attempt's id, kept across retries — older wins (B.9).
    pub age: AttemptId,
    /// The attempts that came before this one.
    pub retries: u32,
    /// `Process.epoch` while the attempt runs: frames above the boundary carry it (ADR-006 hook
    /// 3), so a store into an older frame's context is told by a smaller epoch (C.3).
    pub epoch: u64,
    /// The `AtomicBoundary` frame (B.4 step 3).
    pub boundary: FrameRef,
    /// The read version (D.3): every read-set entry was valid at it.
    pub rv: u64,
    /// The code-modification epoch at entry (B.10): a change dooms the attempt.
    pub code_epoch: u64,
    /// Owner-only storage and older contexts (C.2, C.3).
    pub undo: UndoLog,
    /// Shared reads (D.3).
    pub reads: ReadSet,
    /// Shared writes (D.4).
    pub redo: RedoBuffer,
    /// The per-process state at entry (C.4).
    pub checkpoint: EntryCheckpoint,
    /// Its chunks' address ranges, kept current by the collector (C.2).
    pub chunks: ChunkRanges,
    /// What its allocations charged to lease quotas (C.6).
    pub quota: QuotaCharges,
    /// The deferred `afterCommit:` blocks, in registration order (H.4): tentative state of the
    /// attempt, dropped by a retry or an abort.
    pub after_commit: Vec<Oop>,
    /// The transaction-local grants it holds (F.3; M6 fills it).
    pub local_grants: Vec<LeaseIdx>,
    /// M6: a closed child's enclosing attempt; `None` in M5.
    pub parent: Option<AttemptId>,
    /// M6: a nested layer's marks; zero in M5.
    pub marks: LayerMarks,
}

impl Attempt {
    /// The record of the first attempt of a transaction (B.4 step 2): `id` is also its age, no
    /// retry yet, every log empty.
    pub fn new(
        id: AttemptId,
        boundary: FrameRef,
        epoch: u64,
        rv: u64,
        code_epoch: u64,
        checkpoint: EntryCheckpoint,
    ) -> Attempt {
        Attempt {
            id,
            age: id,
            retries: 0,
            epoch,
            boundary,
            rv,
            code_epoch,
            undo: UndoLog::new(),
            reads: ReadSet::new(),
            redo: RedoBuffer::new(),
            checkpoint,
            chunks: ChunkRanges::new(),
            quota: QuotaCharges::new(),
            after_commit: Vec::new(),
            local_grants: Vec::new(),
            parent: None,
            marks: LayerMarks::default(),
        }
    }

    /// The counts of C.10 and N ([`Census`]).
    pub fn census(&self) -> Census {
        let (undo_cells, undo_slots) =
            self.undo
                .entries()
                .iter()
                .fold((0, 0), |(cells, slots), entry| match entry.location {
                    Location::Cell { .. } => (cells + 1, slots),
                    Location::Slot { .. } => (cells, slots + 1),
                });
        Census {
            undo_slots,
            undo_cells,
            reads: self.reads.counts(),
            redo: self.redo.counts(),
            after_commit: self.after_commit.len(),
            local_grants: self.local_grants.len(),
            retries: self.retries,
        }
    }

    /// Visits every oop the record holds (ADR-019 M): the undo entries' targets and old values,
    /// the redo entries' targets and values, the read-set entries of cells and bindings, the
    /// `afterCommit:` blocks and the checkpoint's copies. Stripe entries and the chunks' ranges
    /// hold none; the undo filter is cleared.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.undo.trace(visitor);
        self.reads.trace(visitor);
        self.redo.trace(visitor);
        self.checkpoint.trace(visitor);
        self.after_commit.iter_mut().for_each(&mut *visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn boundary() -> FrameRef {
        FrameRef {
            index: 2,
            generation: 7,
        }
    }

    #[test]
    fn a_fresh_record_is_its_own_age_with_empty_logs() {
        let checkpoint = EntryCheckpoint {
            operand_height: 4,
            dyn_bindings: vec![(int(1), int(2))],
            proc_local: vec![(int(3), int(4))],
            alloc_stack: Vec::new(),
            alloc_authorities: vec![int(5)],
            name: int(6),
            reserved_exhaustion: Oop::NULL,
            mask_depth: 0,
            handlers: 1,
        };
        let mut attempt = Attempt::new(AttemptId(9), boundary(), 3, 11, 2, checkpoint);
        assert_eq!(
            (attempt.id, attempt.age, attempt.retries),
            (AttemptId(9), AttemptId(9), 0)
        );
        assert_eq!((attempt.epoch, attempt.rv, attempt.code_epoch), (3, 11, 2));
        assert_eq!(attempt.boundary, boundary());
        assert!(attempt.undo.is_empty() && attempt.reads.is_empty() && attempt.redo.is_empty());
        assert!(attempt.chunks.is_empty() && attempt.quota.is_empty());
        assert_eq!(
            (attempt.parent, attempt.marks),
            (None, LayerMarks::default())
        );
        assert_eq!(attempt.census(), Census::default());
        // The checkpoint's copies are roots (ADR-019 M): two binding pairs, an authority and the
        // name; the null reservation is not visited.
        attempt.after_commit.push(int(8));
        let mut seen = Vec::new();
        attempt.trace(&mut |o| seen.push(*o));
        assert_eq!(
            seen,
            [int(1), int(2), int(3), int(4), int(5), int(6), int(8)]
        );
        assert_eq!(attempt.census().after_commit, 1);
    }

    #[test]
    fn the_logs_trace_their_oops_and_the_filter_is_cleared() {
        let mut log = UndoLog::new();
        assert!(log.is_empty() && log.entries().is_empty());
        log.filter[3] = Some((int(1), 0));
        let mut entry = UndoEntry {
            location: Location::Slot {
                object: int(2),
                slot: 1,
            },
            old: Undone::Oop(int(3)),
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(2), int(3)], "the target and its old value");
        let mut unit = UndoEntry {
            location: Location::byte_unit(int(4), 9),
            old: Undone::Word(0xFF),
        };
        seen.clear();
        unit.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(4)], "a unit's old contents are no oop");
        log.trace(&mut |_| {});
        assert!(log.filter.iter().all(Option::is_none), "cleared by a trace");
        log.clear();
        assert_eq!(log.len(), 0);
        let mut wait = RetryWait::Grants(int(5));
        seen.clear();
        wait.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(5)]);
        RetryWait::None.trace(&mut |_| panic!("no oop"));
        let ranges = ChunkRanges::new();
        assert!(!ranges.contains(int(1)) && ranges.is_empty());
        assert_eq!(QuotaCharges::new().charged(LeaseIdx::new(0, 0)), 0);
    }
}
