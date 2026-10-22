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
//! **Slice M5.0 declared the types** (ADR-019 A.4); **WS-T1.1 builds** what an attempt over
//! owner-only state needs (`mt_interp::transactions` drives it): the record created at entry
//! (B.3–B.4), the undo log with its 64-entry filter ([`UndoLog::log`], C.2), the attempt's own
//! allocations recognised by the address ranges of its chunks ([`Attempt::owns`],
//! [`ChunkRanges`]), the entry checkpoint copied at entry and restored by a rollback
//! ([`EntryCheckpoint::capture`], [`EntryCheckpoint::restore_into`], C.4) and the quota charges
//! credited back at a discard ([`QuotaCharges`], C.6). **WS-T1.2 adds the retry** (B.6): the
//! record's read set and redo buffer are WS-T2.1's (`mt_authority::tm`), which `InAttempt` drives
//! through a `tm::Tx` over the record's fields for every `SharedStorage` cell access and at the
//! commit; a retry drops the record with its logs at the rollback, and the next attempt's record
//! takes a fresh id with the transaction's age and its count of retries ([`Attempt::retrying`]),
//! which the boundary frame carries across the retry point (`AtomicPhase::Retry`). WS-T1.3 fills
//! [`Attempt::after_commit`] with the `afterCommit:` registrations (H.4) — the commit moves them
//! onto the boundary frame's operand stack, to run in its `AtomicPhase::Committed`, and a retry
//! or an abort drops them with the record — and reads the record's ids, retries and log sizes
//! for `RuntimeDiagnostics attempts` (N). WS-T1.4 counted the shared reads the attempt's mode
//! made without the TM recording them, round 1's region-0 slots (C.11); since WS-T2.2 the TM
//! records every one (D.7: `var` bindings and stripes in the read set), and the count is gone.
//! M6 fills
//! [`Attempt::local_grants`], [`Attempt::parent`] and [`Attempt::marks`] (closed children, B.11).
//! The logs keep their entries private so that their owner may change the representation without
//! changing a caller.
//!
//! **Slice M6.0 declares the closed children's fields** (ADR-020 A.2; §20, §16.7): the layers of
//! `atomicNested:` ([`Attempt::layers`], each a [`Layer`] with its [`LayerMarks`] — now also the
//! lengths of `after_commit`, `local_grants` and the quota charges —, its label and chunk ranges,
//! boundary frame, entry checkpoint, reservation and spare; B.2, F.5), a member's link to its
//! family ([`Attempt::member`], [`MemberLink`]; B.3), the family a parent is parked in
//! ([`Attempt::operation`]) and the transaction's root ([`Attempt::root`]; `mt_process::family`),
//! the witness log ([`Attempt::witness`]; D.3), the spare of an outermost layer
//! ([`Attempt::nested_spare`]; F.5), the consumed cancellation request
//! ([`Attempt::accepted_request`]; E.5) and a member's deferred returns
//! ([`Attempt::deferred_returns`]; H.7), every one traced (M). Nothing sets them: no layer exists
//! before WS-T3.1, no family before WS-F4.1, and `owns` keeps its M5 meaning until WS-T3.1 splits
//! it into `owns` and `owns_innermost` (B.2). [`RetryWait::Pending`] is keyed by the pending
//! count's [`PendingKey`] (I.5), a storage's as before.
//!
//! **Allocation-free rollback** (B.7, §27.6.8): everything a rollback calls here —
//! [`UndoLog::entries`], [`EntryCheckpoint::restore_into`], [`QuotaCharges::charges`] and the
//! `clear`s — swaps, truncates or reads, and allocates nothing.

use std::sync::Arc;

use mt_authority::tm::{Location, ReadCounts, ReadSet, RedoBuffer, RedoCounts, WitnessLog};
use mt_authority::{Access, PendingKey, Selection};
use mt_core::{AttemptId, LeaseIdx, Oop};
use mt_heap::{AttemptStamp, Heap};

use crate::family::{TxFamily, TxRoot};
use crate::frame::FrameRef;

/// What the boundary frame waits for at the retry point (ADR-019 B.6 step 3), after the rollback
/// and the backoff, before the next attempt begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryWait {
    /// Nothing beyond the backoff (B.9): a failed commit, a read whose extension failed, a
    /// changed code epoch.
    None,
    /// A waiting access inside the attempt (`awaitAt:`, `awaitAt:put:`) met an ordinary grant
    /// over `storage` that suspends it (I.3; §4.14.2: "Inside a transaction, a waiting access
    /// follows the transaction's coordination and recovery rules"): the rolled-back attempt waits
    /// at its retry point until no grant suspends `op` any more, outside the storage's FIFO —
    /// registered among the storage's retry waiters in the authority tables, which a grant's
    /// return over the storage wakes (WS-A9.2b; `mt_authority::RetryWaiters`) —, and re-executes
    /// from its start when woken. The boundary frame performs the wait after the backoff, through
    /// the hook the in-attempt waiting forms install (`mt_interp::transactions::RetryWaitHook`,
    /// WS-A9); without one it waits for nothing beyond the backoff. The frame's drop hook leaves
    /// the registration (`crate::AccessExit::leave_retry`), so no exit of the frame leaves one
    /// behind.
    Grants {
        /// The storage object: a root while the frame waits.
        storage: Oop,
        /// A read (`awaitAt:`) or a write (`awaitAt:put:`): which grants suspend it — a
        /// read-only grant suspends a write and no read (ADR-018 B.5,
        /// `mt_authority::AuthorityTables::suspending_grants`).
        op: Access,
    },
    /// The attempt met another attempt's transaction-local grant `lease` (ADR-019 F.3; §4.16.6
    /// option 3, "ordinary internal conflict handling"; slice WS-A9.3) — an access of its own
    /// that only that grant excludes, the establishment of a transaction-local grant that it
    /// conflicts with, or one over a footprint an external waiter flagged (F.3's fairness): the
    /// rolled-back attempt waits at its retry point until the grant has returned, registered in
    /// the grant's lease queue (`mt_authority::AuthorityTables::register_local_wait`), and
    /// re-executes from its start. No attempt waits while it holds a grant, so the coordination
    /// forms no wait cycle. The frame's drop hook leaves the registration
    /// (`crate::AccessExit::leave_lease`).
    Lease {
        /// The transaction-local grant waited for.
        lease: LeaseIdx,
    },
    /// The attempt's transaction-local grant over `storage` was refused while an external access
    /// to the storage waited for a transaction-local grant — the storage pending external (F.3's
    /// fairness; slice WS-A9.3): the rolled-back attempt, its grants returned, waits at its retry
    /// point until the flag clears — the last such waiter has performed —, registered among the
    /// storage's pending waiters. The frame's drop hook leaves the registration
    /// (`crate::AccessExit::leave_retry`).
    ///
    /// Keyed by the pending count's [`PendingKey`] since slice M6.0 (ADR-020 I.5, A.3): a
    /// storage's key, [`PendingKey::Storage`], is WS-A9.3's wait as before; a region footprint's,
    /// [`PendingKey::Footprint`], arrives with WS-A10.1's per-footprint count and is never waited
    /// for before it.
    Pending {
        /// The pending count waited for: a storage — its object a root while the frame waits —
        /// or a region's footprint.
        key: PendingKey,
    },
}

impl RetryWait {
    /// Visits the oop the wait holds, if any.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            RetryWait::Grants { storage, .. } => visitor(storage),
            RetryWait::Pending { key } => key.trace(visitor),
            RetryWait::None | RetryWait::Lease { .. } => {}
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

/// The unit of a location within its object: the slot (or 64-bit unit) of a slot, the cell of a
/// cell, a binding's `VALUE`. A storage object's cells are never written as slots, so the two
/// never meet; a binding is shared storage, never undo-logged (D.4).
const fn unit_of(location: Location) -> usize {
    location.unit()
}

/// The way of the filter that `(identity hash, unit)` maps to: the top six bits of a
/// multiplicative mix, so consecutive slots of one object spread over the ways.
const fn filter_way(hash: u32, unit: usize) -> usize {
    let key = ((hash as u64) << 20) ^ (unit as u64);
    (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize
}

/// The undo log of owner-only storage (ADR-019 C.2; §3.4.1's second row, §17.2): eager, in place,
/// one entry per first write of a unit while the filter remembers it — a miss logs again, which a
/// backward replay makes harmless. The attempt's own allocations take no entry (a discard takes
/// them away), and neither does anything of the attempt's frames (C.3). The filter, keyed by
/// `(identity hash, unit)`, holds the locations it remembers — oops — and is cleared at every
/// collection rather than relocated ([`UndoLog::trace`]), as the interpreter's method cache is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoLog {
    entries: Vec<UndoEntry>,
    filter: [Option<Location>; UNDO_FILTER_WAYS],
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

    /// Records that `location` — of an object whose identity hash is `hash` — is about to be
    /// written and held `old` (ADR-019 C.2), unless the filter remembers that it was logged
    /// already: answers whether an entry was added. A miss logs again, which the backward replay
    /// makes harmless (the oldest value is restored last). The caller read `old` just before
    /// the store, under the authority the store was checked under.
    pub fn log(&mut self, location: Location, old: Undone, hash: u32) -> bool {
        let way = filter_way(hash, unit_of(location));
        if self.filter[way] == Some(location) {
            return false;
        }
        self.entries.push(UndoEntry { location, old });
        self.filter[way] = Some(location);
        true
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
    /// The checkpoint of `process` at an attempt's entry (ADR-019 B.4 step 2, C.4): copies of its
    /// dynamic bindings, process-local state, allocation selections and their authorities, its
    /// reserved exhaustion, mask depth and handler count; `operand_height` the value-stack height
    /// below the boundary frame's receiver, `name` the `NAME` slot of its `Process` object (read
    /// by the caller, which holds the heap). Allocates the copies (an entry is no settlement).
    pub fn capture(process: &crate::Process, operand_height: usize, name: Oop) -> EntryCheckpoint {
        EntryCheckpoint {
            operand_height,
            dyn_bindings: process.dyn_bindings.clone(),
            proc_local: process.proc_local.clone(),
            alloc_stack: process.authority.alloc_stack.clone(),
            alloc_authorities: process.alloc_authorities.clone(),
            name,
            reserved_exhaustion: process.reserved_exhaustion,
            mask_depth: process.cancel.mask_depth,
            handlers: process.handlers.len(),
        }
    }

    /// Restores `process` to this checkpoint wholesale (ADR-019 C.4; a retry, an abort, a fatal
    /// end), after its frames above the boundary are gone: the vectors are swapped in — the
    /// checkpoint keeps the tentative ones, which go with the record — and the counts assigned,
    /// so the restore allocates nothing (B.7). These are per-process vectors that only their
    /// process writes, so the restore overwrites nobody's change. The `Process` object's `NAME`
    /// slot is the caller's to restore from [`name`](Self::name). The cancellation request word
    /// is not snapshot data (§16.7.2) and is left alone.
    pub fn restore_into(&mut self, process: &mut crate::Process) {
        std::mem::swap(&mut process.dyn_bindings, &mut self.dyn_bindings);
        std::mem::swap(&mut process.proc_local, &mut self.proc_local);
        std::mem::swap(&mut process.authority.alloc_stack, &mut self.alloc_stack);
        std::mem::swap(&mut process.alloc_authorities, &mut self.alloc_authorities);
        process.reserved_exhaustion = self.reserved_exhaustion;
        process.cancel.mask_depth = self.mask_depth;
        process.handlers.truncate(self.handlers);
    }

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
/// addresses (`Oop::raw`), which a collection moves, and an attempt's allocations open chunks on
/// whichever worker runs it: the ranges carry the [`AttemptStamp`] they were read under, and
/// [`Attempt::owns`] reads them again (`Heap::attempt_chunk_ranges`) when a range check misses
/// under another stamp — after a collection, a new chunk or a migration. No oop, so nothing to
/// trace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkRanges {
    ranges: Vec<(u64, u64)>,
    stamp: Option<AttemptStamp>,
}

impl ChunkRanges {
    /// No range.
    pub const fn new() -> ChunkRanges {
        ChunkRanges {
            ranges: Vec::new(),
            stamp: None,
        }
    }

    /// Whether the ranges were read under the stamp `heap`'s worker answers now.
    pub fn is_current(&self, heap: &Heap) -> bool {
        self.stamp == Some(heap.attempt_stamp())
    }

    /// Reads the ranges of `attempt`'s chunks again from the heap's chunk table, under the
    /// current stamp.
    pub fn refresh(&mut self, heap: &Heap, attempt: AttemptId) {
        self.ranges.clear();
        heap.attempt_chunk_ranges(attempt, &mut self.ranges);
        self.stamp = Some(heap.attempt_stamp());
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
        self.stamp = None;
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

    /// Records that an allocation of the attempt charged `words` to the quota `lease` carries
    /// (ADR-019 C.6): added to the lease's entry, a new entry for a lease charged first.
    pub fn charge(&mut self, lease: LeaseIdx, words: u64) {
        match self.charges.iter_mut().find(|(l, _)| *l == lease) {
            Some((_, charged)) => *charged += words,
            None => self.charges.push((lease, words)),
        }
    }

    /// Every `(lease, words)` charged, for the credit-back of a discard (allocation-free).
    pub fn charges(&self) -> impl Iterator<Item = (LeaseIdx, u64)> + '_ {
        self.charges.iter().copied()
    }

    /// Forgets every charge (a commit keeps them, a credit-back has returned them).
    pub fn clear(&mut self) {
        self.charges.clear();
    }
}

/// A nested layer's marks in the logs (ADR-019 B.3, B.11; ADR-020 A.2, B.2): where an
/// `atomicNested:` layer's undo segment, redo layer, read-set portion, `afterCommit:`
/// registrations, transaction-local grants and quota charges begin — the lengths of the record's
/// logs at the layer's entry. A discard replays and truncates above them (the reads stay: a
/// discarded layer's reads are its failure witness), a merge folds above them. Zero for an outer
/// attempt; slice M6.0 extends the type, WS-T3.1 sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerMarks {
    /// The undo log's length at the layer's start.
    pub undo: u32,
    /// The redo buffer's length at the layer's start (`RedoBuffer::mark`).
    pub redo: u32,
    /// The read set's length at the layer's start.
    pub reads: u32,
    /// The number of `afterCommit:` blocks registered before the layer (ADR-020 L.2).
    pub after_commit: u32,
    /// The number of transaction-local grants held before the layer (`local_grants`).
    pub grants: u32,
    /// The number of quota-charge entries before the layer: charges coalesce only above the
    /// innermost layer's mark, so a discard refunds exactly the layer's (ADR-020 B.2).
    pub quota: u32,
}

/// One `atomicNested:` layer in progress (ADR-020 A.2, B.2; §20.14): a nested segment of the
/// invoking process's own attempt record — its marks in the record's logs, the fresh label its
/// chunks carry (`Process.epoch` inside it), that label's ranges for the innermost-label test, its
/// `NestedBoundary` frame, the per-process state at its entry, its own reservation, which only
/// its boundary spends, and the unspent reservation of a layer it enclosed, reused by its next
/// nested entry (F.5). Layers stack innermost last in [`Attempt::layers`]; a rollback that drops
/// open layers without running their exits drops them with the record — their reservations and
/// spares lie in chunks that the same rollback discards. Declared by slice M6.0; WS-T3.1 pushes
/// and pops them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Where the layer begins in the record's logs.
    pub marks: LayerMarks,
    /// The layer's label (a fresh `AttemptId`), its chunks' and `Process.epoch` inside it.
    pub label: AttemptId,
    /// Its label's chunk ranges (`Heap::attempt_chunk_ranges`), read again under a new stamp.
    pub chunks: ChunkRanges,
    /// Its `NativeKind::NestedBoundary` frame.
    pub boundary: FrameRef,
    /// The per-process state at its entry (ADR-019 C.4), which its discard restores and its
    /// merge drops (§20.14 merges execution-state changes).
    pub checkpoint: EntryCheckpoint,
    /// Its own receiving-domain `TransactionFailure`, spent only by its boundary (F.5), or
    /// `Oop::NULL`.
    pub reserved: Oop,
    /// An unspent reservation of a layer it enclosed, reused by its next nested entry, or
    /// `Oop::NULL` (F.5).
    pub spare: Oop,
}

impl Layer {
    /// Visits the oops the layer holds (ADR-020 M): its checkpoint's copies, its reservation and
    /// its spare.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.checkpoint.trace(visitor);
        for oop in [&mut self.reserved, &mut self.spare] {
            if !oop.is_null() {
                visitor(oop);
            }
        }
    }
}

/// How a family member runs (ADR-020 C.3; §16.7.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemberMode {
    /// Every logical predecessor was established when it started: it reads the family's delta.
    Head,
    /// It started ahead of its predecessors' establishment (M6b, WS-F4.2): it reads no delta, under
    /// the implicit summary "success, empty delta", and records its witness's datums.
    Candidate,
}

/// The link of a family member's record to its family (ADR-020 A.2, B.3): the family, the
/// member's position in the operation's logical order and the mode it runs in. Declared by slice
/// M6.0; WS-F4.1 creates members.
#[derive(Clone)]
pub struct MemberLink {
    /// The family (shared by the operation's members and held by the parent's
    /// `Attempt::operation`, which traces it — the link never does).
    pub family: Arc<TxFamily>,
    /// The member's position.
    pub position: u32,
    /// Head or candidate.
    pub mode: MemberMode,
}

impl std::fmt::Debug for MemberLink {
    /// The family by its operation, not its contents: the family holds this very record once it
    /// is handed in.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemberLink")
            .field("scope", &self.family.scope)
            .field("position", &self.position)
            .field("mode", &self.mode)
            .finish()
    }
}

impl PartialEq for MemberLink {
    /// Two links are equal when they name the same position of the same family.
    fn eq(&self, other: &MemberLink) -> bool {
        Arc::ptr_eq(&self.family, &other.family)
            && self.position == other.position
            && self.mode == other.mode
    }
}

impl Eq for MemberLink {}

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
    /// A family member's parent label — the attempt id of the parent's innermost layer when it
    /// admitted the operation (ADR-020 B.3) —; `None` for an outer attempt.
    pub parent: Option<AttemptId>,
    /// The innermost open layer's marks (ADR-020 A.2: [`layers`](Self::layers)' last), zero
    /// without a layer.
    pub marks: LayerMarks,
    /// The open `atomicNested:` layers, innermost last (ADR-020 A.2, B.2); empty until WS-T3.1.
    pub layers: Vec<Layer>,
    /// A family member's link to its family (ADR-020 B.3); `None` for an outer attempt, and
    /// until WS-F4.1.
    pub member: Option<MemberLink>,
    /// The transaction-compatible operation the attempt is parked in, as the parent of its family
    /// (ADR-020 C.2): the family is traced through it (M). `None` until WS-F4.1.
    pub operation: Option<Arc<TxFamily>>,
    /// The transaction's root, shared by its attempts once a family exists (ADR-020 A.2, E.3):
    /// its age, its doom and the wait a doom met. `None` until WS-F4.1.
    pub root: Option<Arc<TxRoot>>,
    /// The witness log beside the read set (ADR-020 D.3): a candidate's datums and every
    /// member's authority verdicts; empty until WS-A10.1 and WS-T4.2 record them.
    pub witness: WitnessLog,
    /// An unspent reservation of an outermost layer, reused by the next nested entry (ADR-020
    /// F.5), or `Oop::NULL`.
    pub nested_spare: Oop,
    /// Whether a join of the attempt consumed its owner's cancellation request (ADR-020 E.5):
    /// tentative state, which every rollback but the cancellation's own re-arms. `false` until
    /// WS-F4.1.
    pub accepted_request: bool,
    /// A member's explicit returns of its transaction-local leases, due at its establishment
    /// (ADR-020 H.7). Empty until WS-A10.2.
    pub deferred_returns: Vec<LeaseIdx>,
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
            layers: Vec::new(),
            member: None,
            operation: None,
            root: None,
            witness: WitnessLog::new(),
            nested_spare: Oop::NULL,
            accepted_request: false,
            deferred_returns: Vec::new(),
        }
    }

    /// This record as the next attempt of the transaction aged `age` (B.6 step 3): its fresh id
    /// and empty logs as [`new`](Self::new) made them, the age kept across the retry — older wins
    /// (B.9) — and `retries` the attempts that came before it.
    pub fn retrying(mut self, age: AttemptId, retries: u32) -> Attempt {
        self.age = age;
        self.retries = retries;
        self
    }

    /// The counts of C.10 and N ([`Census`]).
    pub fn census(&self) -> Census {
        let (undo_cells, undo_slots) =
            self.undo
                .entries()
                .iter()
                .fold((0, 0), |(cells, slots), entry| match entry.location {
                    Location::Cell { .. } => (cells + 1, slots),
                    Location::Slot { .. } | Location::Binding { .. } => (cells, slots + 1),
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

    /// Whether this attempt allocated `oop` (ADR-019 C.2, J.7): a range check against its chunks
    /// — such an object is written in place and read plainly, with no undo, read-set or redo
    /// entry, since a discard takes it away. Ranges read under another stamp are read again
    /// first ([`ChunkRanges`]): a new chunk would be missing from them, and after a collection
    /// they may even cover an older object, the semispaces taking turns, so neither a hit nor a
    /// miss is trusted then. The answer is exact; an object allocated
    /// `AllocRequest::outside_attempt` — an interned Symbol, an older frame's `Context` — is
    /// older storage.
    pub fn owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        if !self.chunks.is_current(heap) {
            self.chunks.refresh(heap, self.id);
        }
        self.chunks.contains(oop)
    }

    /// Visits every oop the record holds (ADR-019 M; ADR-020 M): the undo entries' targets and
    /// old values, the redo entries' targets and values, the read-set entries of cells and
    /// bindings, the `afterCommit:` blocks and the checkpoint's copies; since slice M6.0 the open
    /// layers' checkpoints, reservations and spares, the witness log, the outermost layer's
    /// spare, the family the attempt is the parent of — its frozen view, delta and slots, the
    /// handed-in members' records among them — and, for an outer attempt, its transaction
    /// root's wait. A member's link to its family is not traced: the family is its parent's
    /// to trace, once. Stripe entries and the chunks' ranges hold none; the undo filter is
    /// cleared.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.undo.trace(visitor);
        self.reads.trace(visitor);
        self.redo.trace(visitor);
        self.checkpoint.trace(visitor);
        self.after_commit.iter_mut().for_each(&mut *visitor);
        for layer in &mut self.layers {
            layer.trace(visitor);
        }
        self.witness.trace(visitor);
        if !self.nested_spare.is_null() {
            visitor(&mut self.nested_spare);
        }
        if let Some(family) = &self.operation {
            family.trace(visitor);
        }
        if self.member.is_none()
            && let Some(root) = &self.root
        {
            root.trace(visitor);
        }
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
        // B.6 step 3: a retried attempt keeps the transaction's age under its fresh id.
        let next = Attempt::new(
            AttemptId(12),
            boundary(),
            12,
            13,
            2,
            EntryCheckpoint::default(),
        )
        .retrying(attempt.age, 2);
        assert_eq!(
            (next.id, next.age, next.retries, next.census().retries),
            (AttemptId(12), AttemptId(9), 2, 2)
        );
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
    fn the_closed_childrens_fields_start_empty_and_are_traced() {
        // ADR-020 A.2, M (slice M6.0): a fresh record has no layer, member, family, root, witness
        // entry, spare, accepted request or deferred return; a layer's checkpoint copies,
        // reservation and spare are roots, a null one not visited; the extended marks start at
        // zero; a storage's pending wait traces its storage, a footprint's none.
        let mut attempt = Attempt::new(
            AttemptId(9),
            boundary(),
            3,
            11,
            2,
            EntryCheckpoint::default(),
        );
        assert!(attempt.layers.is_empty() && attempt.member.is_none());
        assert!(attempt.operation.is_none() && attempt.root.is_none());
        assert!(attempt.witness.is_empty() && attempt.nested_spare.is_null());
        assert!(!attempt.accepted_request && attempt.deferred_returns.is_empty());
        assert_eq!(
            LayerMarks::default(),
            LayerMarks {
                undo: 0,
                redo: 0,
                reads: 0,
                after_commit: 0,
                grants: 0,
                quota: 0
            }
        );
        attempt.layers.push(Layer {
            marks: LayerMarks {
                undo: 1,
                redo: 2,
                reads: 3,
                after_commit: 4,
                grants: 5,
                quota: 6,
            },
            label: AttemptId(10),
            chunks: ChunkRanges::new(),
            boundary: boundary(),
            checkpoint: EntryCheckpoint {
                name: int(20),
                ..Default::default()
            },
            reserved: int(21),
            spare: Oop::NULL,
        });
        attempt.nested_spare = int(22);
        let mut seen = Vec::new();
        attempt.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(20), int(21), int(22)]);
        let mut wait = RetryWait::Pending {
            key: PendingKey::Storage(int(23)),
        };
        seen.clear();
        wait.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(23)]);
        RetryWait::Pending {
            key: PendingKey::Footprint(mt_authority::FootprintId(1)),
        }
        .trace(&mut |_| panic!("a footprint's key holds no oop"));
    }

    #[test]
    fn the_logs_trace_their_oops_and_the_filter_is_cleared() {
        let mut log = UndoLog::new();
        assert!(log.is_empty() && log.entries().is_empty());
        log.filter[3] = Some(Location::Slot {
            object: int(1),
            slot: 0,
        });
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
        let mut wait = RetryWait::Grants {
            storage: int(5),
            op: Access::Write,
        };
        seen.clear();
        wait.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(5)]);
        RetryWait::None.trace(&mut |_| panic!("no oop"));
        let ranges = ChunkRanges::new();
        assert!(!ranges.contains(int(1)) && ranges.is_empty());
        assert_eq!(QuotaCharges::new().charged(LeaseIdx::new(0, 0)), 0);
    }

    #[test]
    fn the_filter_skips_a_unit_logged_already_and_a_miss_logs_again() {
        // ADR-019 C.2: the first write of a unit logs its old contents; a second write of the
        // same unit finds it in the filter; a unit that another location evicted logs again,
        // which the backward replay makes harmless (the oldest value comes back last).
        let mut log = UndoLog::new();
        let a = Location::Slot {
            object: int(10),
            slot: 2,
        };
        assert!(log.log(a, Undone::Oop(int(1)), 77));
        assert!(
            !log.log(a, Undone::Oop(int(2)), 77),
            "the filter remembers it"
        );
        let b = Location::Slot {
            object: int(10),
            slot: 3,
        };
        assert!(
            log.log(b, Undone::Oop(int(5)), 77),
            "another unit of the object"
        );
        // A location that maps to `a`'s way evicts it: `a` then logs again.
        let way = filter_way(77, 2);
        let evictor = (0..10_000usize)
            .map(|slot| Location::Slot {
                object: int(11),
                slot,
            })
            .find(|l| filter_way(99, unit_of(*l)) == way)
            .expect("some slot maps to the way");
        assert!(log.log(evictor, Undone::Oop(int(0)), 99));
        assert!(log.log(a, Undone::Oop(int(3)), 77), "a miss logs again");
        let olds: Vec<Undone> = log.entries().iter().map(|e| e.old).collect();
        assert_eq!(
            olds,
            [
                Undone::Oop(int(1)),
                Undone::Oop(int(5)),
                Undone::Oop(int(0)),
                Undone::Oop(int(3))
            ]
        );
        // Replayed backwards, the first entry of `a` is restored last: its oldest contents (1).
        let restored_last = log
            .entries()
            .iter()
            .find(|e| e.location == a)
            .map(|e| e.old);
        assert_eq!(restored_last, Some(Undone::Oop(int(1))));
        let cell = Location::Cell {
            storage: int(12),
            index: 0,
        };
        assert!(log.log(cell, Undone::Oop(int(4)), 5));
        assert!(!log.log(cell, Undone::Oop(int(6)), 5));
        log.clear();
        assert!(log.is_empty());
        assert!(
            log.log(a, Undone::Oop(int(9)), 77),
            "a cleared filter forgets"
        );
    }

    #[test]
    fn quota_charges_accumulate_per_lease() {
        // ADR-019 C.6: what the attempt's allocations charged, per lease, for the credit-back.
        let (one, two) = (LeaseIdx::new(1, 0), LeaseIdx::new(2, 0));
        let mut quota = QuotaCharges::new();
        quota.charge(one, 10);
        quota.charge(two, 3);
        quota.charge(one, 5);
        assert_eq!(
            (quota.len(), quota.charged(one), quota.charged(two)),
            (2, 15, 3)
        );
        assert_eq!(quota.charges().collect::<Vec<_>>(), [(one, 15), (two, 3)]);
        quota.clear();
        assert!(quota.is_empty());
    }

    #[test]
    fn the_checkpoint_is_copied_at_entry_and_restored_wholesale() {
        // ADR-019 C.4 (F-34.3-014's mechanism): the per-process state at entry is copied; what
        // the attempt then binds, stores, selects or masks is replaced by the copies at a
        // rollback, without allocating; a commit would simply keep the current values.
        use mt_authority::{AuthorityContext, RegionId, SubdivisionId};
        let mut process = crate::Process::new(
            1,
            int(1),
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.bind(int(20), int(21));
        process.set_local(int(30), int(31));
        let home = process.authority.home;
        process.authority.push_selection(home);
        process.alloc_authorities.push(int(40));
        process.reserved_exhaustion = int(50);
        process.cancel.mask_depth = 0;
        let mut checkpoint = EntryCheckpoint::capture(&process, 7, int(60));
        assert_eq!(checkpoint.operand_height, 7);
        assert_eq!(checkpoint.name, int(60));
        assert_eq!(checkpoint.dyn_bindings, [(int(20), int(21))]);
        // The attempt changes everything the checkpoint covers.
        process.bind(int(20), int(22));
        process.bind(int(23), int(24));
        process.set_local(int(30), int(32));
        process.authority.restore_selection_depth(0);
        process.alloc_authorities.clear();
        process.reserved_exhaustion = Oop::NULL;
        process.cancel.mask_depth = 2;
        process.handlers.push(crate::HandlerActivation {
            exception: int(70),
            handler: FrameRef {
                index: 0,
                generation: 1,
            },
            run: FrameRef {
                index: 1,
                generation: 2,
            },
        });
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            checkpoint.restore_into(&mut process);
        }
        assert_eq!(process.binding(int(20)), Some(int(21)));
        assert_eq!(process.binding(int(23)), None);
        assert_eq!(process.local(int(30)), Some(int(31)));
        assert_eq!(process.authority.alloc_stack.len(), 1);
        assert_eq!(process.alloc_authorities, [int(40)]);
        assert_eq!(process.reserved_exhaustion, int(50));
        assert_eq!(process.cancel.mask_depth, 0);
        assert!(process.handlers.is_empty());
        // The checkpoint now holds the tentative vectors, which go with the record.
        assert_eq!(checkpoint.dyn_bindings.len(), 2);
    }

    #[test]
    fn an_attempts_own_objects_are_told_by_the_ranges_of_its_chunks() {
        // ADR-019 C.2, B.8: objects allocated while the attempt is attached lie in its chunks,
        // older ones and those allocated outside the attempt do not; the ranges are read again
        // after a new chunk and after a collection moved everything.
        use mt_core::{ClassIndex, WorkerId};
        use mt_heap::{AllocRequest, HeapConfig, RootSet};
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 20,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, outside: bool| {
            let mut request = AllocRequest::pointers(class, 4);
            if outside {
                request = request.outside_attempt();
            }
            let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
            roots.push(oop);
            roots.len() - 1
        };
        let older = alloc(&mut heap, &mut roots, false);
        let id = AttemptId(5);
        heap.begin_attempt(WorkerId(0), id);
        let mut attempt = Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 1,
            },
            id.0,
            0,
            0,
            EntryCheckpoint::default(),
        );
        let fresh = alloc(&mut heap, &mut roots, false);
        let outside = alloc(&mut heap, &mut roots, true);
        assert!(attempt.owns(&heap, roots[fresh]));
        assert!(!attempt.owns(&heap, roots[older]));
        assert!(!attempt.owns(&heap, roots[outside]));
        assert!(!attempt.owns(&heap, int(3)), "an immediate is nobody's");
        // Enough allocations to open further chunks: each fresh object is told as the
        // attempt's own, whichever chunk it landed in.
        let many: Vec<usize> = (0..2_000)
            .map(|_| alloc(&mut heap, &mut roots, false))
            .collect();
        assert!(many.iter().all(|&h| attempt.owns(&heap, roots[h])));
        // A collection moves every object and every chunk: the ranges are read again. Two
        // collections bring the objects back into the semispace they started in, where the
        // ranges read before the first one could cover an older object: never trusted.
        for _ in 0..2 {
            heap.collect(&mut [&mut roots]);
            assert!(attempt.owns(&heap, roots[fresh]));
            assert!(many.iter().all(|&h| attempt.owns(&heap, roots[h])));
            assert!(!attempt.owns(&heap, roots[older]));
            assert!(!attempt.owns(&heap, roots[outside]));
        }
        let before = attempt.chunks.clone();
        heap.collect(&mut [&mut roots]);
        heap.collect(&mut [&mut roots]);
        assert!(
            !attempt.owns(&heap, roots[older]),
            "read again, not {before:?}"
        );
        heap.end_attempt(WorkerId(0), id).unwrap();
        heap.discard_attempt(id).unwrap();
    }
}
