//! TL2 over shared storage (ADR-019 D, B.9, A.1; §3.3–3.4, §16.3, §16.5, §16.7.1–16.7.2,
//! §4.15.6; ADR-006 "TL2-hybrid transactional memory"): an attempt's transactional reads and
//! writes of shared locations, its commit, and the vocabulary they share — the locations a mode's
//! accesses name ([`Location`]), what an attempt keeps of its shared reads and writes
//! ([`ReadSet`], [`RedoBuffer`]) and why an attempt must retry ([`Conflict`]).
//!
//! Slice M5.0 declared the types; **WS-T2.1 builds the bodies over `SharedStorage` cells**
//! (D.2–D.6): [`Tx::read`] with the attempt's own redo first, the lazy clock and D.3's
//! sample-first extension, [`Tx::write`] into the redo buffer, and [`Tx::commit`] with older wins
//! (B.9) and releases at `max(wv, v + 1)`. WS-T2.2 brings the striped orecs of region 0 and the
//! inline orecs of `var` bindings under the same calls (D.1, D.7); WS-T1.2 drives them from the
//! attempt.
//!
//! # The caller
//!
//! The attempt record is `mt_process::attempt::Attempt` (B.3), which this crate cannot name: a
//! [`Tx`] borrows the four fields the TM reads and writes — the transaction's `age`, the read
//! version `rv`, the read set `reads` and the redo buffer `redo` — for the duration of one
//! access or one commit. `InAttempt`'s shared accessors (WS-T1.2) build one per call, the fields
//! being disjoint borrows of the record:
//!
//! ```text
//! let a = &mut *self.attempt;
//! let mut tx = tm::Tx::new(a.age, &mut a.rv, &mut a.reads, &mut a.redo);
//! tx.read(tables, heap, location)             // AccessMode::read_shared
//! tx.write(heap, location, value)             // AccessMode::write_shared, after the caller's checks
//! tx.commit(tables, heap)                     // the boundary frame, B.5 step 3
//! ```
//!
//! An attempt's entry samples its read version with [`read_version`] (B.4 step 2: `rv := GVC`,
//! SeqCst); a retry (B.6) begins the next attempt with [`Tx::begin`] — the logs dropped, `rv`
//! sampled afresh, the same age (A.1).
//!
//! # The contract
//!
//! - **[`Tx::read`]** answers the value of a shared location in the attempt's view, one event of
//!   the view's serialization (D.3). It never touches an orec but to load it, holds nothing, and
//!   allocates only to grow the read set.
//! - **[`Tx::write`]** buffers a value for a shared location (D.4): no orec is touched before the
//!   commit, and later reads in the attempt answer the buffered value. **The caller validates the
//!   value** for repeated sharing (`BoundaryViolation` inside the attempt) **and checks the
//!   authority** (`OwnershipError`, `AccessSuspended`) first — the mode's caller, as for
//!   `Plain`: the shared primitives of `mt-facilities` (`sharedAtPut`), the barrier for slots.
//! - **[`Tx::commit`]** publishes the redo buffer atomically (D.5) or answers why it cannot. An
//!   empty buffer commits at the last `rv` sample with no lock, no tick and no validation (the
//!   reads describe one state, D.3). Otherwise the commit is **one step that neither allocates
//!   nor reaches a safepoint** (D.6; debug builds enter a `NoAllocZone` around it), so the caller
//!   runs it inside one interpreter step, and **B.10's code-epoch comparison is the caller's**,
//!   made in the same step just before: a code change runs behind a world stop, which cannot fall
//!   inside the step, so the epoch cannot change between the caller's comparison and the commit's
//!   validation. After `commit` answers — success or not — both logs are empty.
//! - **[`Tx::discard`]** drops the read set and the redo buffer without allocating: the rollback
//!   of B.6 step 2 and B.7 (§27.6.8; the record keeps a log's capacity up to [`KEPT_ENTRIES`]
//!   entries and frees a larger one, ADR-019 M).
//!
//! **What an error means.** Every function answers a `ModeFault`, the vocabulary the access
//! modes speak:
//!
//! - `ModeFault::Conflict(c)` — the attempt **must retry** (B.6): `Interpreter::retry_attempt`
//!   with `RetryWait::None`, which drops every frame above the boundary without running cleanups,
//!   rolls back (this module's part: [`Tx::discard`]), backs off (B.9) and begins a new attempt
//!   under the same age. It is internal conflict recovery, never an application exception, a
//!   cancellation or a callback (§16.5, §4.16.6; F-34.3-090), and **never the authority refill
//!   that `Denied::Retry` means**: re-executing the instruction would re-read the same
//!   inconsistent view. Since WS-T1.2 the barrier answers a conflict as
//!   `AccessFault::Conflict`, which the interpreter's `raise_fault` turns into the retry (no slot
//!   access conflicts before WS-T2.2), and the shared primitives of `mt-facilities` retry on it
//!   (their `mode_failed`'s conflict arm); the boundary frame retries on a failed commit.
//!   [`Conflict`] says which kind it was.
//! - `ModeFault::Cell(e)` — the cell protocol refused, as in ordinary execution: `Bounds` (no such
//!   cell, or a location this slice's TM does not cover yet), `Corrupt` (an orec that is not a
//!   state word) or `Locked` (a hold that outlasted the wait budget: only a corrupt image). The
//!   shared primitive fails into its method body, as `Plain`'s does; nothing was published.
//!
//! # Memory ordering (D.2–D.3), and where it rests on the spike
//!
//! Every access the protocol makes to an orec, to a cell's value and to [`GVC`] is sequentially
//! consistent (`SharedHeap::slot_seqcst`, `set_slot_seqcst`, `compare_exchange_slot`, the
//! clock's `fetch_add` and `fetch_max`), so all of them lie in the single total order `S` of
//! SeqCst operations, consistent with every thread's program order. Every claim below is about
//! positions in `S`. The orderings are the measured spike's (`spikes/versioned-cell`,
//! `RESULTS.md` "What was built" and (6), "Memory ordering"): on arm64 with `rcpc` an acquire load
//! compiles to `ldapr` (RCpc), which an earlier `stlr` may pass, so the first orec load must be
//! SeqCst (`ldar`, RCsc) or store buffering fails; the spike's strong-isolation test, its negative
//! control and the SB litmus ((5), (6f)) pass with these orderings, and `mt-conformance`'s
//! `tx_stress` and `shared_cells` repeat them over this module.
//!
//! - **An ordinary access is one linearizable event (§3.3; D.2).** A read loads the orec, waits
//!   while it is `TxLocked`, loads the value and reloads the orec, retrying on any change; a
//!   writer locks the orec by CAS before it stores and releases a strictly larger version after
//!   (`Unlocked(max(GVC, v) + 1)`, `Unlocked(max(wv, v + 1))`, `Unlocked(max(GVC, saved) + 1)`), so
//!   a read whose two orec loads agree saw no store between them. The one release that reuses a
//!   version — a failed commit's `Unlocked(v)` — follows no store of the value, so it hides
//!   nothing. A reader therefore never observes a commit in part (§3.4): the commit holds every
//!   orec it writes before it stores any value (D.5 step 1) and releases them after.
//! - **A transactional read is consistent at the attempt's view point (§16.3; D.3).** Let `P` be
//!   the last sample of the attempt's read version: its entry's load of [`GVC`], or an
//!   extension's `s := max(GVC.fetch_max(v), v)`. A store into a shared location after `P` is (1)
//!   an ordinary write, which loads the clock after its store and so releases above `s`; (2) a
//!   commit whose tick follows `P`, which releases `max(wv, v + 1) > s`; (3) a commit whose tick
//!   precedes `P`, which locked every orec it writes before that tick and holds them until it
//!   releases, so a revalidation after `P` fails on any read it writes and a later read of a
//!   location it writes waits for the release and finds the value final; or (4) the holder of an
//!   exclusive grant, in place on `Granted` orecs, whose return releases
//!   `Unlocked(max(GVC, saved) + 1)` after reading the clock behind its last store
//!   (`crate::shared::return_exclusive`, amending ADR-018 B.5). So a location read at a version
//!   `≤ rv` held that value at `P`, the read set describes one state — the state at `P` (§16.7.2's
//!   "one consistent serialization view") — and a live attempt never runs on a view no
//!   serialization explains (opacity, B.9).
//! - **The extension's order is load-bearing** (review finding 1): *sample* first, then
//!   *revalidate* the whole read set, then *recheck* the location, and only then `rv := s`.
//!   Sampling after the revalidation would let a commit lock, tick and write back between the two:
//!   the attempt would then accept that commit's values at versions `≤ rv` beside older values it
//!   read before. The unit test `extension_samples_before_revalidating` runs a two-location commit
//!   in each of the three windows and sees the attempt retry each time.
//! - **No `wv == rv + 1` shortcut** (ADR-006's adjustment (ii)): ordinary writes do not tick the
//!   clock, so the shortcut would miss them; every writing commit validates its read set.
//!
//! # Round 1's coverage
//!
//! Only `SharedStorage` cells are under the TM: a [`Location::Slot`] read inside an attempt is a
//! single sequentially consistent load, untracked — region 0's documented gap until WS-T2.2 (ADR-019
//! R, "Region 0 until T2.2") —, and a slot write is refused before effect by `InAttempt` (T1.1), so
//! [`Tx::write`] answers `Bounds` for one and buffers nothing. A `Granted` cell is reached only by
//! the holder of the exclusive grant, because the authority verdict comes first, and is owner-only
//! for it under an ordinary grant (C.2): its reads are plain, with no read-set entry, and its
//! writes go in place under the undo log (`mt-facilities`' `sharedAtPut`), never through
//! [`Tx::write`]. The read set's entries of `var` bindings and stripes revalidate against their
//! orecs already; WS-T2.2 records them and locks their orecs at commit.
//!
//! Every type here is plain data the collector reaches through its holder: an entry that names a
//! heap object holds its oop, traced with the attempt (ADR-019 M), and an entry of a stripe holds
//! the stripe's index, no oop (D.1). The redo buffer's index and the read set's dedup filter key
//! on `(identity hash, unit)`, never on an address, and every hit compares the entry's relocated
//! location, so a collection rehashes nothing (M).

use std::sync::atomic::Ordering;

use mt_core::layout::{global_binding, shared_storage_object as so};
use mt_core::{AttemptId, Oop};
use mt_heap::SharedHeap;

use crate::mode::ModeFault;
use crate::orecs::mix;
use crate::shared::{self, CellError, CellRead, GVC, Orec};
use crate::shared_tables::SharedTables;

/// How many entries a log keeps the capacity of across [`ReadSet::clear`] and
/// [`RedoBuffer::clear`] (ADR-019 M, §29.1: "a process keeps a log's capacity up to 4 096
/// entries and frees the rest"). A larger buffer is freed whole — a deallocation, which a
/// rollback may perform where it may not allocate (§27.6.8) — and the next attempt grows a fresh
/// one.
pub const KEPT_ENTRIES: usize = 4096;

/// Up to this many entries the redo buffer is searched linearly; beyond it the index answers.
const LINEAR_REDO: usize = 8;

/// The smallest index of the redo buffer, in slots (a power of two).
const INDEX_MIN: usize = 32;

/// An empty slot of the redo buffer's index.
const EMPTY: u32 = u32::MAX;

/// The ways of the read set's direct-mapped dedup filter.
const READ_FILTER_WAYS: usize = 64;

/// A shared location (ADR-019 A.5, D.1): what `mode::AccessMode::read_shared` and
/// `write_shared` access, and what `write_owned` is told is about to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    /// Cell `index` (0-based) of a `SharedStorage`'s storage object
    /// (`mt_core::layout::shared_storage_object`), whose orec is inline beside its value.
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based (the corpus index less one).
        index: usize,
    },
    /// Unit `slot` of `object`: a pointer slot, or the 64-bit unit of a byte or word object that
    /// a byte or word access touches (D.1: byte and word objects stripe by their units; the unit
    /// of byte `i` is `i / 8`). A slot of a region-0 object, of a shared region's object or of a
    /// class object's `var` slot takes its orec from the stripe table; the `VALUE` of a `var`
    /// binding from the binding's own `OREC` (`mt_core::layout::global_binding`, D.1's
    /// fallback), which the slices that bring region 0 under its orecs tell apart (WS-T2.2).
    Slot {
        /// The object.
        object: Oop,
        /// The pointer slot or 64-bit unit.
        slot: usize,
    },
}

impl Location {
    /// The heap object the location belongs to: the storage object of a cell, the object of a
    /// slot.
    pub const fn object(self) -> Oop {
        match self {
            Location::Cell { storage, .. } => storage,
            Location::Slot { object, .. } => object,
        }
    }

    /// The location of byte `index` of a byte object: its 64-bit unit (D.1).
    pub const fn byte_unit(object: Oop, index: usize) -> Location {
        Location::Slot {
            object,
            slot: index / 8,
        }
    }

    /// The unit within [`object`](Self::object): the cell's index or the slot. With the object's
    /// identity hash it keys the redo buffer and the read set's filter (ADR-019 M).
    pub const fn unit(self) -> usize {
        match self {
            Location::Cell { index, .. } => index,
            Location::Slot { slot, .. } => slot,
        }
    }

    /// Visits the oop the location holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Location::Cell { storage, .. } => visitor(storage),
            Location::Slot { object, .. } => visitor(object),
        }
    }
}

/// One shared read of an attempt (ADR-019 D.3 step 3): the orec it was validated against and the
/// version that orec carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadEntry {
    /// A `SharedStorage` cell: its inline orec (a root while recorded, ADR-019 M).
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based.
        index: u32,
        /// The version read (`Unlocked(version)`).
        version: u64,
    },
    /// A `var` binding's `VALUE`: the binding's inline `OREC` (D.1's fallback; a root while
    /// recorded).
    Binding {
        /// The binding object.
        binding: Oop,
        /// The version read.
        version: u64,
    },
    /// A striped location (D.1): the stripe's index in the session's `orecs::StripeTable` — no
    /// oop, so a stripe entry survives collections and is never traced.
    Stripe {
        /// The stripe index.
        stripe: u32,
        /// The version read.
        version: u64,
    },
}

impl ReadEntry {
    /// The version the entry recorded.
    pub const fn version(self) -> u64 {
        match self {
            ReadEntry::Cell { version, .. }
            | ReadEntry::Binding { version, .. }
            | ReadEntry::Stripe { version, .. } => version,
        }
    }

    /// Visits the oop the entry holds, if any (a stripe holds none).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            ReadEntry::Cell { storage, .. } => visitor(storage),
            ReadEntry::Binding { binding, .. } => visitor(binding),
            ReadEntry::Stripe { .. } => {}
        }
    }

    /// The orec the entry was validated against, as it is now (one SeqCst load), or `None` for a
    /// word that is no state word. A stripe's orec is the session's table's, which a session
    /// installs before anything runs (`SharedTables::set_stripes`), so the load allocates
    /// nothing inside a commit.
    fn current(self, tables: &SharedTables, heap: &SharedHeap) -> Option<Orec> {
        match self {
            ReadEntry::Cell { storage, index, .. } => {
                Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(index as usize)))
            }
            ReadEntry::Binding { binding, .. } => {
                Orec::from_oop(heap.slot_seqcst(binding, global_binding::OREC))
            }
            ReadEntry::Stripe { stripe, .. } => Orec::from_word(
                tables
                    .stripes()
                    .orec(stripe as usize)
                    .load(Ordering::SeqCst),
            ),
        }
    }

    /// Whether the entry still holds (D.3 step 4, D.5 step 3): its orec `Unlocked` at the
    /// recorded version. A held, `Granted` or newer orec fails it.
    fn holds(self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        self.current(tables, heap) == Some(Orec::Unlocked(self.version()))
    }
}

/// How many entries of each kind a [`ReadSet`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of `var` bindings.
    pub bindings: usize,
    /// Entries of stripes.
    pub stripes: usize,
}

/// The shared reads of an attempt (ADR-019 D.3): every entry was valid at the attempt's read
/// version `rv`, so the set describes one state, the state at the last sample (§16.3,
/// §16.7.2). Owner-only reads take no entry (§3.4.1). [`Tx::read`] records entries and
/// revalidates them at an extension; [`Tx::commit`] validates them; a commit and a rollback empty
/// the set (M: "proportional to live obligations").
///
/// A location read again at the version it was recorded at takes no second entry while the
/// direct-mapped dedup filter (64 ways, keyed by `(identity hash, unit)`) remembers it, so a
/// polling loop inside an attempt does not grow the set (H.3: a polling `SharedQueue >> next`
/// re-reads). A successful re-read always finds the recorded version: a newer one is above `rv`
/// and its extension's revalidation fails on the older entry. A way names an entry by its index
/// and every hit is compared with the entry itself, so a stale way costs a duplicate, never a lost
/// read, and the filter needs nothing at a collection.
#[derive(Clone, Debug)]
pub struct ReadSet {
    entries: Vec<ReadEntry>,
    filter: [u32; READ_FILTER_WAYS],
}

impl Default for ReadSet {
    fn default() -> ReadSet {
        ReadSet::new()
    }
}

impl PartialEq for ReadSet {
    /// Two read sets are equal when their entries are; the filter is a cache.
    fn eq(&self, other: &ReadSet) -> bool {
        self.entries == other.entries
    }
}

impl Eq for ReadSet {}

impl ReadSet {
    /// An empty read set.
    pub const fn new() -> ReadSet {
        ReadSet {
            entries: Vec::new(),
            filter: [0; READ_FILTER_WAYS],
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the set is empty (a read-only attempt with no shared read).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in recording order.
    pub fn entries(&self) -> &[ReadEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> ReadCounts {
        let mut counts = ReadCounts::default();
        for entry in &self.entries {
            match entry {
                ReadEntry::Cell { .. } => counts.cells += 1,
                ReadEntry::Binding { .. } => counts.bindings += 1,
                ReadEntry::Stripe { .. } => counts.stripes += 1,
            }
        }
        counts
    }

    /// Empties the set (a commit, a rollback) without allocating: the capacity is kept up to
    /// [`KEPT_ENTRIES`] entries, and a larger buffer is freed.
    pub fn clear(&mut self) {
        if self.entries.capacity() > KEPT_ENTRIES {
            self.entries = Vec::new();
        } else {
            self.entries.clear();
        }
    }

    /// Visits every oop the entries hold.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// Records `entry`, whose location keys the filter by `key` (`mix(identity hash, unit)`),
    /// unless the filter shows it recorded already at the same version.
    fn record(&mut self, entry: ReadEntry, key: usize) {
        let way = key % READ_FILTER_WAYS;
        if self.entries.get(self.filter[way] as usize) == Some(&entry) {
            return;
        }
        self.filter[way] = u32::try_from(self.entries.len()).unwrap_or(EMPTY);
        self.entries.push(entry);
    }

    /// Whether every entry still holds (D.3 step 4's revalidation).
    fn revalidate(&self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        self.entries.iter().all(|entry| entry.holds(tables, heap))
    }
}

/// One buffered shared write of an attempt (ADR-019 D.4): the location and the value its commit
/// writes back. Both are roots while buffered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RedoEntry {
    /// The location written.
    pub location: Location,
    /// The value, validated for repeated sharing when it was buffered.
    pub value: Oop,
    /// The identity hash of the location's object, which keys the index (ADR-019 M); fixed at
    /// allocation (ADR-001), so a collection leaves it valid.
    hash: u32,
    /// The version the location's orec carried when the commit locked it (D.5 step 1): what a
    /// failed commit restores and what a read-set entry on the locked orec must match.
    locked: u64,
}

impl RedoEntry {
    /// Visits the oops the entry holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.location.trace(visitor);
        visitor(&mut self.value);
    }
}

/// How many entries of each kind a [`RedoBuffer`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RedoCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of slots (region-0 objects, `var` bindings, shared regions' objects).
    pub slots: usize,
}

/// The shared writes of an attempt (ADR-019 D.4): no orec is touched before commit, and a later
/// read in the attempt answers the buffered value (D.3 step 1). One entry per location, keyed by
/// `(identity hash, unit)` (M): up to eight entries are searched in order, beyond that an
/// open-addressing index of entry numbers answers, each probe comparing the entry's relocated
/// location. A commit writes the entries back under their locked orecs (D.5) and a rollback drops
/// them.
#[derive(Clone, Debug, Default)]
pub struct RedoBuffer {
    entries: Vec<RedoEntry>,
    /// Entry numbers by `mix(hash, unit)`, [`EMPTY`] where none: valid while more than
    /// [`LINEAR_REDO`] entries are buffered, a power of two at least twice their number.
    index: Vec<u32>,
}

impl PartialEq for RedoBuffer {
    /// Two buffers are equal when they buffer the same values for the same locations in the
    /// same order; the index and a commit's scratch are not compared.
    fn eq(&self, other: &RedoBuffer) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(a, b)| a.location == b.location && a.value == b.value)
    }
}

impl Eq for RedoBuffer {}

impl RedoBuffer {
    /// An empty buffer.
    pub const fn new() -> RedoBuffer {
        RedoBuffer {
            entries: Vec::new(),
            index: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the buffer is empty: the attempt commits at its last `rv` sample, without a lock
    /// or a clock tick (D.5).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in buffering order.
    pub fn entries(&self) -> &[RedoEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> RedoCounts {
        let mut counts = RedoCounts::default();
        for entry in &self.entries {
            match entry.location {
                Location::Cell { .. } => counts.cells += 1,
                Location::Slot { .. } => counts.slots += 1,
            }
        }
        counts
    }

    /// Empties the buffer (a commit, a rollback) without allocating: the capacity is kept up to
    /// [`KEPT_ENTRIES`] entries, and a larger buffer or index is freed.
    pub fn clear(&mut self) {
        if self.entries.capacity() > KEPT_ENTRIES {
            self.entries = Vec::new();
        } else {
            self.entries.clear();
        }
        if self.index.len() > 2 * KEPT_ENTRIES {
            self.index = Vec::new();
        }
    }

    /// Visits every oop the entries hold. The index keys on identity hashes, so it stays valid.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// The number of the entry buffered for `location`, if any.
    fn find(&self, heap: &SharedHeap, location: Location) -> Option<usize> {
        if self.entries.len() <= LINEAR_REDO {
            return self.entries.iter().position(|e| e.location == location);
        }
        let mask = self.index.len() - 1;
        let mut slot = mix(heap.ident_hash(location.object()), location.unit()) & mask;
        loop {
            let k = self.index[slot];
            if k == EMPTY {
                return None;
            }
            if self.entries[k as usize].location == location {
                return Some(k as usize);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Buffers `value` for `location`, replacing what was buffered for it.
    fn put(&mut self, heap: &SharedHeap, location: Location, value: Oop) {
        if let Some(k) = self.find(heap, location) {
            self.entries[k].value = value;
            return;
        }
        self.entries.push(RedoEntry {
            location,
            value,
            hash: heap.ident_hash(location.object()),
            locked: 0,
        });
        let n = self.entries.len();
        if n <= LINEAR_REDO {
            return;
        }
        if n == LINEAR_REDO + 1 || 2 * n > self.index.len() {
            // The index starts here, or grows: rebuild it from the entries' kept hashes.
            let size = (2 * n).next_power_of_two().max(INDEX_MIN);
            if self.index.len() < size {
                self.index = vec![EMPTY; size];
            } else {
                self.index.fill(EMPTY);
            }
            (0..n).for_each(|k| self.index_entry(k));
        } else {
            self.index_entry(n - 1);
        }
    }

    /// Enters entry `k` into the index (linear probing).
    fn index_entry(&mut self, k: usize) {
        let mask = self.index.len() - 1;
        let entry = self.entries[k];
        let mut slot = mix(entry.hash, entry.location.unit()) & mask;
        while self.index[slot] != EMPTY {
            slot = (slot + 1) & mask;
        }
        self.index[slot] = k as u32;
    }

    /// The version the commit's lock remembered for the location of read-set `entry`, if the
    /// commit locked it (D.5 step 3). Cells only before WS-T2.2.
    fn locked_version(&self, heap: &SharedHeap, entry: ReadEntry) -> Option<u64> {
        match entry {
            ReadEntry::Cell { storage, index, .. } => self
                .find(
                    heap,
                    Location::Cell {
                        storage,
                        index: index as usize,
                    },
                )
                .map(|k| self.entries[k].locked),
            ReadEntry::Binding { .. } | ReadEntry::Stripe { .. } => None,
        }
    }

    /// Releases the orecs of the first `locked` entries at the versions they carried (D.5: a
    /// failure in steps 1–3 wrote nothing).
    fn release_unchanged(&self, heap: &SharedHeap, locked: usize) {
        for entry in &self.entries[..locked] {
            if let Location::Cell { storage, index } = entry.location {
                heap.set_slot_seqcst(
                    storage,
                    so::orec_slot(index),
                    Orec::Unlocked(entry.locked).to_oop(),
                );
            }
        }
    }
}

/// Why a transactional access or a commit cannot go on and the attempt must retry (ADR-019 B.6):
/// internal conflict recovery, never an application exception, cancellation or callback (§16.5,
/// §4.16.6; F-34.3-090). Plain data; the retry transition is `Interpreter::retry_attempt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Conflict {
    /// A read could not be made consistent (D.3 step 4): the read set failed its revalidation,
    /// or the location changed between the sample and the recheck.
    ReadInvalidated,
    /// The commit met an orec an older transaction's commit holds, released what it locked and
    /// gives way (B.9: no commit waits for a younger one, so no cycle forms).
    OlderHolder,
    /// The commit's validation failed (D.5 step 3): a read-set entry no longer carries its
    /// version.
    ValidationFailed,
    /// Authority changed under the attempt (D.5 step 1; §4.15.6): a `Granted` orec, or a live
    /// grant that now suspends a write.
    AuthorityChanged,
    /// The code-modification epoch changed (B.10): the attempt reruns under the new code.
    CodeChanged,
}

impl Conflict {
    /// A short description for diagnostics (`RuntimeDiagnostics attempts`, N).
    pub const fn describe(self) -> &'static str {
        match self {
            Conflict::ReadInvalidated => "a shared read could not be made consistent",
            Conflict::OlderHolder => "an older transaction's commit holds a location",
            Conflict::ValidationFailed => "the commit's validation failed",
            Conflict::AuthorityChanged => "authority changed under the attempt",
            Conflict::CodeChanged => "code was modified while the attempt ran",
        }
    }
}

/// What a successful [`Tx::commit`] did (ADR-019 D.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Committed {
    /// The redo buffer was empty: the attempt committed at its last read-version sample `rv`,
    /// with no lock, no clock tick and no validation.
    ReadOnly {
        /// The read version the attempt's reads are consistent at.
        rv: u64,
    },
    /// The redo buffer was written back at write version `wv` (`GVC.fetch_add(1) + 1`); every
    /// orec it wrote was released at `max(wv, v + 1)`, at least `wv` and above its previous
    /// version `v`.
    Written {
        /// The commit's write version.
        wv: u64,
    },
}

/// The read version a new attempt starts at (ADR-019 B.4 step 2): the global clock, sampled
/// sequentially consistent — the attempt's first view point (D.3).
pub fn read_version() -> u64 {
    GVC.load(Ordering::SeqCst)
}

/// The TM state of one attempt, borrowed from its record for one access or one commit (ADR-019
/// D.3–D.5; see the module documentation for the contract). The fields are the record's
/// (`mt_process::attempt::Attempt`'s `age`, `rv`, `reads` and `redo`).
#[derive(Debug)]
pub struct Tx<'a> {
    /// The transaction's age (A.1): its first attempt's id, kept across retries, unique among
    /// live transactions; a commit locks orecs as `TxLocked(age)` and older wins (B.9).
    pub age: AttemptId,
    /// The read version (D.3): every read-set entry was valid at it.
    pub rv: &'a mut u64,
    /// The shared reads.
    pub reads: &'a mut ReadSet,
    /// The shared writes.
    pub redo: &'a mut RedoBuffer,
}

/// The windows of D.3's extension in which `Tx::read_with`'s hook runs: after the sample, after
/// the revalidation, before `rv := s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    AfterSample,
    AfterRevalidation,
    BeforeRvUpdate,
}

impl<'a> Tx<'a> {
    /// The TM state of an attempt of the transaction aged `age` (the record's fields).
    pub fn new(
        age: AttemptId,
        rv: &'a mut u64,
        reads: &'a mut ReadSet,
        redo: &'a mut RedoBuffer,
    ) -> Tx<'a> {
        Tx {
            age,
            rv,
            reads,
            redo,
        }
    }

    /// Begins an attempt (B.4 step 2, B.6 step 3): drops both logs and samples the read version
    /// afresh ([`read_version`]); the age stays.
    pub fn begin(&mut self) {
        self.discard();
        *self.rv = read_version();
    }

    /// Drops the read set and the redo buffer without allocating (B.6 step 2, B.7; §27.6.8):
    /// nothing the attempt buffered was published, so a rollback writes no shared location.
    pub fn discard(&mut self) {
        self.reads.clear();
        self.redo.clear();
    }

    /// The value of the shared `location` in the attempt's view (D.3):
    ///
    /// 1. the attempt's own redo entry for the location answers, if there is one;
    /// 2. otherwise the cell's orec is loaded: `TxLocked` waits (D.6: spin, then yield; a
    ///    single-worker heap never meets a hold, which debug builds assert); `Granted` is the
    ///    exclusive holder's owner-only cell, read plainly and not recorded; `Unlocked(v)` loads
    ///    the value and reloads the orec, repeating on a change;
    /// 3. `v ≤ rv` records `(location, v)` and answers the value;
    /// 4. `v > rv` extends, in this order: samples `s := max(GVC.fetch_max(v), v)` (the lazy
    ///    clock), revalidates the whole read set, rechecks that the location still carries `v`,
    ///    and only then sets `rv := s` and records the location.
    ///
    /// A failed revalidation or recheck answers `ModeFault::Conflict(Conflict::ReadInvalidated)`:
    /// the attempt retries (B.6). A slot answers its sequentially consistent load, untracked
    /// (round 1).
    pub fn read(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Result<Oop, ModeFault> {
        self.read_with(tables, heap, location, |_| {})
    }

    /// [`Tx::read`] with `window` called in each window of the extension — the test-only hook of
    /// D.3 (`extension_samples_before_revalidating`); `read` passes a closure that does nothing.
    fn read_with(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
        mut window: impl FnMut(Window),
    ) -> Result<Oop, ModeFault> {
        if let Some(k) = self.redo.find(heap, location) {
            return Ok(self.redo.entries[k].value);
        }
        let (storage, index) = match location {
            Location::Cell { storage, index } => (storage, index),
            // Round 1 (ADR-019 R): a region-0 slot read inside an attempt stays one sequentially
            // consistent load, untracked, until WS-T2.2 brings it under its orec.
            Location::Slot { object, slot } => return Ok(heap.slot_seqcst(object, slot)),
        };
        let (value, version) = match shared::load_cell(heap, storage, index) {
            Ok(CellRead::Versioned { value, version }) => (value, version),
            // The holder of an exclusive ordinary grant: owner-only for it (C.2), no entry.
            Ok(CellRead::Granted { value }) => return Ok(value),
            Err(e) => return Err(ModeFault::Cell(e)),
        };
        let entry = ReadEntry::Cell {
            storage,
            index: u32::try_from(index).map_err(|_| ModeFault::Cell(CellError::Bounds))?,
            version,
        };
        let key = mix(heap.ident_hash(storage), index);
        if version <= *self.rv {
            self.reads.record(entry, key);
            return Ok(value);
        }
        // The extension (D.3 step 4): sample, revalidate, recheck, and only then `rv := s`.
        let sample = GVC.fetch_max(version, Ordering::SeqCst).max(version);
        window(Window::AfterSample);
        if !self.reads.revalidate(tables, heap) {
            return Err(ModeFault::Conflict(Conflict::ReadInvalidated));
        }
        window(Window::AfterRevalidation);
        if !entry.holds(tables, heap) {
            return Err(ModeFault::Conflict(Conflict::ReadInvalidated));
        }
        window(Window::BeforeRvUpdate);
        *self.rv = sample;
        self.reads.record(entry, key);
        Ok(value)
    }

    /// Buffers `value` for the shared `location` (D.4), replacing an earlier write of it in the
    /// attempt; no orec is touched. The caller validated `value` for repeated sharing and checked
    /// the authority first (see the module documentation). A cell outside its storage answers
    /// `ModeFault::Cell(CellError::Bounds)`; so does a slot, which round 1 never buffers (ADR-019
    /// R: `InAttempt` refuses a region-0 write before effect; WS-T2.2).
    pub fn write(
        &mut self,
        heap: &SharedHeap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault> {
        match location {
            Location::Cell { storage, index } if shared::cell_ok(heap, storage, index) => {
                self.redo.put(heap, location, value);
                Ok(())
            }
            Location::Cell { .. } | Location::Slot { .. } => {
                Err(ModeFault::Cell(CellError::Bounds))
            }
        }
    }

    /// Commits the attempt's shared writes (D.5), leaving both logs empty whatever it answers.
    ///
    /// An empty redo buffer commits at the last `rv` sample: no lock, no tick, no validation
    /// ([`Committed::ReadOnly`]). Otherwise, in one step that neither allocates nor reaches a
    /// safepoint (D.6):
    ///
    /// 1. **lock**: each cell's orec from `Unlocked(v)` to `TxLocked(age)`, remembering `v`. A
    ///    storage whose `STATE` records a grant fails the commit, and so does a `Granted` orec —
    ///    authority changed under the attempt (§4.15.6). An orec another holder has is settled by
    ///    age (B.9): an ordinary writer (`TxLocked(0)`) and a younger commit are waited for, an
    ///    older commit wins and this one gives way;
    /// 2. **clock**: `wv := GVC.fetch_add(1) + 1`;
    /// 3. **validate**: every read-set entry's orec still `Unlocked` at its version, or
    ///    `TxLocked(age)` by this commit with the version its lock remembered;
    /// 4. **write back** every value (SeqCst stores);
    /// 5. **release** every orec as `Unlocked(max(wv, v + 1))` ([`Committed::Written`]).
    ///
    /// A failure in steps 1–3 releases what it locked as `Unlocked(v)` — nothing was written —
    /// and answers `ModeFault::Conflict` (`OlderHolder`, `AuthorityChanged` or
    /// `ValidationFailed`: the attempt retries, B.6) or, for a corrupt orec or a hold beyond the
    /// wait budget, `ModeFault::Cell`. The linearization point of a writing commit is the end of
    /// step 3: every orec it writes is held and every read is current. B.10's code-epoch
    /// comparison is the caller's, in the same step before this call.
    pub fn commit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        let outcome = if self.redo.is_empty() {
            Ok(Committed::ReadOnly { rv: *self.rv })
        } else {
            self.commit_writes(tables, heap)
        };
        self.discard();
        outcome
    }

    /// Steps 1–5 of [`Tx::commit`] over a non-empty redo buffer.
    fn commit_writes(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        debug_assert!(
            self.age.is_valid(),
            "a commit locks orecs with a valid age (ADR-019 A.1), not {:?}",
            self.age
        );
        // D.6: no orec is held across a step; the commit allocates nothing while it holds one.
        #[cfg(debug_assertions)]
        let _zone = mt_core::no_alloc::NoAllocZone::enter();
        let n = self.redo.entries.len();
        for k in 0..n {
            if let Err(fault) = self.lock(heap, k) {
                self.redo.release_unchanged(heap, k);
                return Err(fault);
            }
        }
        let wv = GVC.fetch_add(1, Ordering::SeqCst) + 1;
        if !self.validate(tables, heap) {
            self.redo.release_unchanged(heap, n);
            return Err(ModeFault::Conflict(Conflict::ValidationFailed));
        }
        for entry in &self.redo.entries {
            if let Location::Cell { storage, index } = entry.location {
                heap.set_slot_seqcst(storage, so::value_slot(index), entry.value);
            }
        }
        for entry in &self.redo.entries {
            if let Location::Cell { storage, index } = entry.location {
                let released = Orec::Unlocked(wv.max(entry.locked + 1));
                heap.set_slot_seqcst(storage, so::orec_slot(index), released.to_oop());
            }
        }
        Ok(Committed::Written { wv })
    }

    /// Step 1 for redo entry `k`: locks its cell's orec as `TxLocked(age)` and remembers the
    /// version it replaced, or answers why the commit cannot.
    fn lock(&mut self, heap: &SharedHeap, k: usize) -> Result<(), ModeFault> {
        let Location::Cell { storage, index } = self.redo.entries[k].location else {
            return Err(ModeFault::Cell(CellError::Bounds));
        };
        // §4.15.6: a grant accepted since the write was buffered suspends it.
        if shared::state_permits_write(heap, storage).is_err() {
            return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
        }
        let me = Orec::TxLocked(self.age.0).to_oop();
        let slot = so::orec_slot(index);
        let mut waits = 0;
        loop {
            let current = heap.slot_seqcst(storage, slot);
            match Orec::from_oop(current) {
                Some(Orec::Unlocked(v)) => {
                    if heap
                        .compare_exchange_slot(storage, slot, current, me)
                        .is_ok()
                    {
                        self.redo.entries[k].locked = v;
                        return Ok(());
                    }
                    // Another writer claimed it between the load and the CAS: contention.
                }
                // B.9: an older commit wins; this one releases what it locked and retries.
                Some(Orec::TxLocked(holder)) if holder != 0 && holder < self.age.0 => {
                    return Err(ModeFault::Conflict(Conflict::OlderHolder));
                }
                // One orec per cell and one entry per location: this commit never meets its own
                // lock, and an orec that claims so is corrupt.
                Some(Orec::TxLocked(holder)) if holder == self.age.0 => {
                    return Err(ModeFault::Cell(CellError::Corrupt));
                }
                // An ordinary writer's hold or a younger commit's: both end within their step.
                Some(Orec::TxLocked(_)) => {}
                Some(Orec::Granted(_)) => {
                    return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
                }
                None => return Err(ModeFault::Cell(CellError::Corrupt)),
            }
            shared::wait_for_hold(heap, &mut waits).map_err(ModeFault::Cell)?;
        }
    }

    /// Step 3: every read-set entry still `Unlocked` at its version, or locked by this commit
    /// at the version its lock remembered.
    fn validate(&self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        let me = Orec::TxLocked(self.age.0);
        self.reads
            .entries
            .iter()
            .all(|&entry| match entry.current(tables, heap) {
                Some(Orec::Unlocked(v)) => v == entry.version(),
                Some(orec) if orec == me => {
                    self.redo.locked_version(heap, entry) == Some(entry.version())
                }
                _ => false,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{ClassIndex, Format, Tag, WorkerId};
    use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet, Roots};
    use std::sync::Arc;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn heap_with(workers: u32) -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 18,
            workers,
            ..HeapConfig::default()
        })
    }

    /// A storage object of `size` cells holding 0 at `Unlocked(0)`, rooted in `roots`.
    fn storage(heap: &mut Heap, roots: &mut RootSet, size: usize) -> Oop {
        let req = AllocRequest::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            so::slot_count(size),
        )
        .with_tag(Tag::RUNTIME);
        let oop = heap.alloc(WorkerId(0), roots, req).unwrap();
        shared::initialise(heap, oop, size, int(0), Oop::NULL);
        roots.push(oop);
        oop
    }

    fn cell(storage: Oop, index: usize) -> Location {
        Location::Cell { storage, index }
    }

    fn orec(heap: &SharedHeap, storage: Oop, index: usize) -> Orec {
        shared::load_orec(heap, storage, index).unwrap()
    }

    fn set_orec(heap: &SharedHeap, storage: Oop, index: usize, orec: Orec) {
        heap.set_slot_seqcst(storage, so::orec_slot(index), orec.to_oop());
    }

    fn value(heap: &SharedHeap, storage: Oop, index: usize) -> Oop {
        heap.slot_seqcst(storage, so::value_slot(index))
    }

    /// One attempt's record fields, as `mt_process::attempt::Attempt` holds them.
    struct Record {
        age: AttemptId,
        rv: u64,
        reads: ReadSet,
        redo: RedoBuffer,
    }

    impl Record {
        fn new(age: u64) -> Record {
            Record {
                age: AttemptId(age),
                rv: read_version(),
                reads: ReadSet::new(),
                redo: RedoBuffer::new(),
            }
        }

        fn tx(&mut self) -> Tx<'_> {
            Tx::new(self.age, &mut self.rv, &mut self.reads, &mut self.redo)
        }
    }

    const RETRY_READ: Result<Oop, ModeFault> = Err(ModeFault::Conflict(Conflict::ReadInvalidated));

    #[test]
    fn locations_name_their_object_and_unit_and_trace_it() {
        let mut c = Location::Cell {
            storage: int(1),
            index: 3,
        };
        let mut s = Location::Slot {
            object: int(2),
            slot: 0,
        };
        assert_eq!((c.object(), s.object()), (int(1), int(2)));
        assert_eq!((c.unit(), s.unit()), (3, 0));
        assert_eq!(
            Location::byte_unit(int(5), 17),
            Location::Slot {
                object: int(5),
                slot: 2
            },
            "byte 17 lies in unit 2"
        );
        let mut seen = Vec::new();
        c.trace(&mut |o| seen.push(*o));
        s.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(1), int(2)]);
    }

    #[test]
    fn the_logs_start_empty_and_stripe_entries_hold_no_oop() {
        // ADR-019 M: read-set entries of cells and bindings are roots, a stripe's is not.
        let mut reads = ReadSet::new();
        assert!(reads.is_empty() && reads.entries().is_empty());
        assert_eq!(reads.counts(), ReadCounts::default());
        assert_eq!(reads, ReadSet::default());
        let mut visited = 0;
        reads.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entries = [
            ReadEntry::Cell {
                storage: int(1),
                index: 0,
                version: 4,
            },
            ReadEntry::Binding {
                binding: int(2),
                version: 5,
            },
            ReadEntry::Stripe {
                stripe: 7,
                version: 6,
            },
        ];
        assert_eq!(entries.map(ReadEntry::version), [4, 5, 6]);
        let mut oops = 0;
        for entry in &mut entries {
            entry.trace(&mut |_| oops += 1);
        }
        assert_eq!(oops, 2, "the stripe holds none");
        let mut redo = RedoBuffer::new();
        assert!(redo.is_empty() && redo.entries().is_empty());
        assert_eq!(redo.counts(), RedoCounts::default());
        assert_eq!(redo, RedoBuffer::default());
        redo.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entry = RedoEntry {
            location: Location::Cell {
                storage: int(3),
                index: 1,
            },
            value: int(9),
            hash: 0,
            locked: 0,
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), int(9)], "the storage and the value");
        reads.clear();
        redo.clear();
        assert_eq!((reads.len(), redo.len()), (0, 0));
    }

    #[test]
    fn conflicts_are_distinct_and_described() {
        let all = [
            Conflict::ReadInvalidated,
            Conflict::OlderHolder,
            Conflict::ValidationFailed,
            Conflict::AuthorityChanged,
            Conflict::CodeChanged,
        ];
        for (i, c) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|d| d != c));
            assert!(!c.describe().is_empty());
        }
    }

    #[test]
    fn reads_record_their_versions_and_answer_the_attempts_own_writes_first() {
        // D.3 steps 1–3, D.4: a read at a version within rv is recorded once per version; a
        // write touches no orec and later reads answer it; a slot is a plain load (round 1).
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        shared::write_cell(&heap, s, 0, int(5)).unwrap();
        let before = orec(&heap, s, 0);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(5)));
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(5)));
        assert_eq!(
            tx.reads.len(),
            1,
            "a re-read at the same version adds nothing"
        );
        assert_eq!(tx.write(&heap, cell(s, 1), int(7)), Ok(()));
        assert_eq!(tx.write(&heap, cell(s, 1), int(8)), Ok(()));
        assert_eq!(tx.redo.len(), 1, "one entry per location");
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(8)), "own redo");
        assert_eq!(
            tx.reads.len(),
            1,
            "a read answered by the redo takes no entry"
        );
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(0), "no orec touched");
        assert_eq!(value(&heap, s, 1), int(0), "nothing published");
        assert_eq!(orec(&heap, s, 0), before);
        assert_eq!(
            tx.write(&heap, cell(s, 3), int(1)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        let slot = Location::Slot {
            object: s,
            slot: so::SIZE,
        };
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(3)), "a plain load");
        assert_eq!(
            tx.write(&heap, slot, int(1)),
            Err(ModeFault::Cell(CellError::Bounds)),
            "round 1 buffers no slot"
        );
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 3)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(a.reads.counts().cells, 1);
        assert_eq!(a.redo.counts().cells, 1);
    }

    #[test]
    fn a_newer_version_extends_through_the_lazy_clock() {
        // D.3 step 4 and ADR-006's adjustment (i): ordinary writes leave the clock behind; the
        // read that meets their version raises the clock to it before it extends rv.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut a = Record::new(1);
        let start = a.rv;
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        for v in 1..=5 {
            shared::write_cell(&heap, s, 1, int(v)).unwrap();
        }
        let ahead = orec(&heap, s, 1).version().unwrap();
        assert!(ahead > start, "the cell is ahead of the attempt");
        assert_eq!(
            read_version(),
            start,
            "ordinary writes never tick the clock"
        );
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(5)));
        assert_eq!(*tx.rv, ahead, "rv := s = max(GVC.fetch_max(v), v)");
        assert_eq!(
            read_version(),
            ahead,
            "the clock caught up with the version"
        );
        assert_eq!(tx.reads.len(), 2);
        // A read at a version within the new rv records without extending.
        shared::write_cell(&heap, s, 0, int(9)).unwrap();
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 0)),
            RETRY_READ,
            "cell 0 changed after its read: the next extension's revalidation fails"
        );
    }

    /// The commit the extension's hook runs (D.3's unit test): `a := 1` and `c := −1` in one
    /// transaction of its own, so `a + c = 0` holds before and after.
    fn conflicting_commit(tables: &SharedTables, heap: &SharedHeap, s: Oop) -> u64 {
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write(heap, cell(s, 0), int(1)).unwrap();
        tx.write(heap, cell(s, 1), int(-1)).unwrap();
        match tx.commit(tables, heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("the hook's commit: {other:?}"),
        }
    }

    #[test]
    fn extension_samples_before_revalidating() {
        // ADR-019 D.3 (review finding 1): the extension samples s := max(GVC.fetch_max(v), v)
        // first, then revalidates the read set, then rechecks the location, and only then sets
        // rv := s. A two-location commit runs in each window — after the sample, after the
        // revalidation, before rv := s — and the attempt retries in each: the first two at the
        // read itself (the revalidation, then the recheck, fails), the third at its next read
        // of a location the commit wrote, and at its commit, because rv was sampled before the
        // commit's tick. Sampling last, as the first draft did, would put the commit's versions
        // within rv in the third window and let the attempt accept a = 1 beside c = 0.
        let _clock = shared::clock_lock();
        for target in [
            Window::AfterSample,
            Window::AfterRevalidation,
            Window::BeforeRvUpdate,
        ] {
            let mut heap = heap_with(1);
            let mut roots = RootSet::new();
            let tables = SharedTables::new();
            // Cells a (0) and c (1), a + c = 0; d (2) is the attempt's own write.
            let s = storage(&mut heap, &mut roots, 3);
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
            // An ordinary write carries c past the attempt's rv without ticking the clock.
            shared::write_cell(&heap, s, 1, int(0)).unwrap();
            let mut reached = Vec::new();
            let mut wv = None;
            let read = tx.read_with(&tables, &heap, cell(s, 1), |w| {
                reached.push(w);
                if w == target {
                    wv = Some(conflicting_commit(&tables, &heap, s));
                }
            });
            let wv = wv.expect("the hook ran its commit");
            match target {
                Window::AfterSample => {
                    assert_eq!(read, RETRY_READ, "the revalidation finds a changed");
                    assert_eq!(reached, [Window::AfterSample]);
                }
                Window::AfterRevalidation => {
                    assert_eq!(read, RETRY_READ, "the recheck finds c changed");
                    assert_eq!(reached, [Window::AfterSample, Window::AfterRevalidation]);
                }
                Window::BeforeRvUpdate => {
                    assert_eq!(read, Ok(int(0)), "c's value before the commit, as a's");
                    assert_eq!(
                        reached,
                        [
                            Window::AfterSample,
                            Window::AfterRevalidation,
                            Window::BeforeRvUpdate
                        ]
                    );
                    assert!(
                        *tx.rv < wv,
                        "rv was sampled before the commit's tick: {} < {wv}",
                        tx.rv
                    );
                    // Its view stays the state before the commit, so it cannot go on with it:
                    // the next read of a location the commit wrote retries...
                    assert_eq!(tx.read(&tables, &heap, cell(s, 0)), RETRY_READ);
                    // ...and so does a commit that would publish a + c.
                    tx.write(&heap, cell(s, 2), int(0)).unwrap();
                    assert_eq!(
                        tx.commit(&tables, &heap),
                        Err(ModeFault::Conflict(Conflict::ValidationFailed))
                    );
                }
            }
            assert_eq!((value(&heap, s, 0), value(&heap, s, 1)), (int(1), int(-1)));
            assert_eq!(value(&heap, s, 2), int(0), "the attempt published nothing");
        }
    }

    #[test]
    fn a_read_only_commit_takes_no_lock_and_no_tick() {
        // D.5: an empty redo buffer commits at the last rv sample.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.read(&tables, &heap, cell(s, 1)).unwrap();
        let (clock, rv) = (read_version(), *tx.rv);
        // A change after the reads does not matter: the attempt is serialized at rv.
        shared::write_cell(&heap, s, 0, int(3)).unwrap();
        let after = orec(&heap, s, 0);
        assert_eq!(tx.commit(&tables, &heap), Ok(Committed::ReadOnly { rv }));
        assert_eq!(read_version(), clock, "no tick");
        assert_eq!(orec(&heap, s, 0), after, "no lock");
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
    }

    #[test]
    fn a_writing_commit_locks_ticks_validates_writes_back_and_releases_above_both_versions() {
        // D.5 steps 1–5: the release is Unlocked(max(wv, v + 1)), above the clock's tick and
        // above a version that ordinary writes carried past the clock.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        // Cell 2 is far ahead of the clock (ordinary writes, or versions an image restored).
        let clock = read_version();
        set_orec(&heap, s, 2, Orec::Unlocked(clock + 100));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        tx.write(&heap, cell(s, 0), int(10)).unwrap();
        tx.write(&heap, cell(s, 1), int(11)).unwrap();
        tx.write(&heap, cell(s, 2), int(12)).unwrap();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!(wv, clock + 1, "wv := GVC.fetch_add(1) + 1");
        assert_eq!(read_version(), wv, "one tick");
        for (i, v) in [(0, 10), (1, 11), (2, 12)] {
            assert_eq!(value(&heap, s, i), int(v), "written back");
            assert_eq!(shared::read_cell(&heap, s, i), Ok(int(v)));
        }
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(wv), "max(wv, 0 + 1) = wv");
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(wv));
        assert_eq!(
            orec(&heap, s, 2),
            Orec::Unlocked(clock + 101),
            "max(wv, v + 1) = v + 1 for a cell ahead of the clock"
        );
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
    }

    #[test]
    fn a_read_of_a_location_the_commit_locked_validates_against_the_remembered_version() {
        // D.5 step 3: a read-set entry on an orec this commit locked passes when the lock
        // replaced the version it read, and fails when the location changed in between.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        let x = tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.write(&heap, cell(s, 0), int(x.small_integer_value().unwrap() + 1))
            .unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        assert_eq!(value(&heap, s, 0), int(1));
        // The same increment with an ordinary write between its read and its commit.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        let x = tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.write(&heap, cell(s, 0), int(x.small_integer_value().unwrap() + 1))
            .unwrap();
        shared::write_cell(&heap, s, 0, int(50)).unwrap();
        let changed = orec(&heap, s, 0);
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(value(&heap, s, 0), int(50), "the other write stands");
        assert_eq!(orec(&heap, s, 0), changed, "released unchanged");
    }

    #[test]
    fn every_failure_before_the_write_back_releases_what_it_locked_unchanged() {
        // D.5: a failure in steps 1–3 releases its locks as Unlocked(v) and writes nothing —
        // a stale read (validation), a Granted orec or a grant in the storage's STATE
        // (authority changed, §4.15.6), an older commit's hold (B.9), a corrupt orec.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(2);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        let other = storage(&mut heap, &mut roots, 1);
        let untouched = |heap: &SharedHeap| {
            for i in 0..2 {
                assert_eq!(value(heap, s, i), int(0), "cell {i} unwritten");
                assert_eq!(
                    orec(heap, s, i),
                    Orec::Unlocked(0),
                    "cell {i} released as it was"
                );
            }
        };
        let attempt = |age: u64, heap: &SharedHeap| {
            // Writes cells 0 and 1 and then cell 2, which each case below spoils.
            let mut a = Record::new(age);
            let mut tx = a.tx();
            tx.write(heap, cell(s, 0), int(1)).unwrap();
            tx.write(heap, cell(s, 1), int(1)).unwrap();
            tx.write(heap, cell(s, 2), int(1)).unwrap();
            tx.commit(&tables, heap)
        };
        // A Granted orec (an exclusive grant accepted since the write was buffered).
        set_orec(&heap, s, 2, Orec::Granted(4));
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::AuthorityChanged))
        );
        untouched(&heap);
        // An older commit's hold: the younger gives way at once.
        set_orec(&heap, s, 2, Orec::TxLocked(3));
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::OlderHolder))
        );
        untouched(&heap);
        assert_eq!(
            orec(&heap, s, 2),
            Orec::TxLocked(3),
            "the holder's lock stays"
        );
        // A corrupt orec.
        heap.set_slot_seqcst(s, so::orec_slot(2), int(-1));
        assert_eq!(attempt(10, &heap), Err(ModeFault::Cell(CellError::Corrupt)));
        untouched(&heap);
        set_orec(&heap, s, 2, Orec::Unlocked(0));
        // A read-only grant recorded in the storage's STATE.
        shared::grant_read_only(&heap, s);
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::AuthorityChanged))
        );
        untouched(&heap);
        shared::return_read_only(&heap, s);
        // A stale read: the validation fails after every lock and the tick.
        let mut a = Record::new(11);
        let mut tx = a.tx();
        tx.read(&tables, &heap, cell(other, 0)).unwrap();
        shared::write_cell(&heap, other, 0, int(5)).unwrap();
        tx.write(&heap, cell(s, 0), int(1)).unwrap();
        tx.write(&heap, cell(s, 1), int(1)).unwrap();
        let clock = read_version();
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(read_version(), clock + 1, "the tick of step 2 happened");
        untouched(&heap);
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
        // And the same commit succeeds once nothing spoils it.
        assert!(matches!(attempt(12, &heap), Ok(Committed::Written { .. })));
    }

    /// A heap of `1 + others` workers: the caller's handle and one attached handle for each of
    /// the threads of the waiting tests (a handle is one worker's, never shared).
    fn workers(others: u32) -> (Heap, Vec<Heap>) {
        let heap = heap_with(1 + others);
        let handles = (1..=others)
            .map(|w| Arc::clone(heap.shared()).attach(WorkerId(w)))
            .collect();
        (heap, handles)
    }

    #[test]
    fn an_older_commit_waits_for_a_younger_holder_and_proceeds_after_its_release() {
        // B.9: the older spins (the younger is one allocation-free step from releasing); it
        // never writes through the hold.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(1);
        let worker = handles.pop().unwrap();
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 1);
        // A younger transaction (age 90) holds the cell, as its commit would between its lock and
        // its release.
        set_orec(&heap, s, 0, Orec::TxLocked(90));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let older = {
            let (done, tables) = (Arc::clone(&done), Arc::clone(&tables));
            std::thread::spawn(move || {
                let mut a = Record::new(5);
                let mut tx = a.tx();
                tx.write(&worker, cell(s, 0), int(7)).unwrap();
                let outcome = tx.commit(&tables, &worker);
                done.store(true, Ordering::SeqCst);
                outcome
            })
        };
        for _ in 0..1_000 {
            std::thread::yield_now();
            assert!(
                !done.load(Ordering::SeqCst),
                "the older commit went through a hold"
            );
            assert_eq!(value(&heap, s, 0), int(0));
        }
        // The younger commit failed elsewhere and releases its lock unchanged.
        set_orec(&heap, s, 0, Orec::Unlocked(0));
        let outcome = heap.idle(&mut [&mut roots], || older.join().unwrap());
        assert!(
            matches!(outcome, Ok(Committed::Written { .. })),
            "{outcome:?}"
        );
        assert_eq!(value(&heap, s, 0), int(7));
        // The younger meeting the older's hold gives way at once (no wait, no lock left).
        set_orec(&heap, s, 0, Orec::TxLocked(5));
        let mut young = Record::new(90);
        let mut tx = young.tx();
        tx.write(&heap, cell(s, 0), int(8)).unwrap();
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::OlderHolder))
        );
        assert_eq!(orec(&heap, s, 0), Orec::TxLocked(5));
    }

    #[test]
    fn ordinary_and_transactional_accesses_wait_for_a_commits_hold() {
        // D.6 under the parallel executor: a reader and a writer meeting a commit's TxLocked
        // spin and then yield instead of answering CellError::Locked, and see the commit whole.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(2);
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 2);
        // A commit of age 9 holds both cells: locked, ticked, not yet written back.
        set_orec(&heap, s, 0, Orec::TxLocked(9));
        set_orec(&heap, s, 1, Orec::TxLocked(9));
        let done = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut spawn = |f: fn(&Heap, &SharedTables, Oop) -> (Oop, Oop)| {
            let worker = handles.pop().unwrap();
            let (tables, done) = (Arc::clone(&tables), Arc::clone(&done));
            std::thread::spawn(move || {
                let seen = f(&worker, &tables, s);
                done.fetch_add(1, Ordering::SeqCst);
                seen
            })
        };
        let ordinary = spawn(|heap, _, s| {
            let x = shared::read_cell(heap, s, 0).unwrap();
            let y = shared::read_cell(heap, s, 1).unwrap();
            shared::write_cell(heap, s, 0, int(100)).unwrap();
            (x, y)
        });
        let transactional = spawn(|heap, tables, s| {
            let mut a = Record::new(20);
            let mut tx = a.tx();
            let x = tx.read(tables, heap, cell(s, 1)).unwrap();
            let y = tx.read(tables, heap, cell(s, 0)).unwrap();
            (x, y)
        });
        for _ in 0..1_000 {
            std::thread::yield_now();
            assert_eq!(
                done.load(Ordering::SeqCst),
                0,
                "an access went through a hold"
            );
        }
        // The commit writes back and releases: x = 1, y = -1.
        heap.set_slot_seqcst(s, so::value_slot(0), int(1));
        heap.set_slot_seqcst(s, so::value_slot(1), int(-1));
        set_orec(&heap, s, 0, Orec::Unlocked(3));
        set_orec(&heap, s, 1, Orec::Unlocked(3));
        let (ordinary, transactional) = heap.idle(&mut [&mut roots], || {
            (ordinary.join().unwrap(), transactional.join().unwrap())
        });
        assert_eq!(
            ordinary,
            (int(1), int(-1)),
            "the reader saw the commit whole"
        );
        assert_eq!(transactional.0, int(-1));
        assert!(
            transactional.1 == int(1) || transactional.1 == int(100),
            "{transactional:?}"
        );
        assert_eq!(
            value(&heap, s, 0),
            int(100),
            "the writer wrote after the release"
        );
        assert!(orec(&heap, s, 0).version().unwrap() > 3);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a single worker met a held orec")]
    fn a_single_worker_never_meets_a_hold() {
        // D.6: under the reference executor no orec is held across a step, so its one worker
        // meeting a hold is a runtime bug, which debug builds report instead of spinning.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 1);
        set_orec(&heap, s, 0, Orec::TxLocked(9));
        let _ = shared::read_cell(&heap, s, 0);
    }

    #[test]
    fn a_grants_return_above_the_clock_dooms_a_reader_from_before_the_borrow() {
        // D.3, amending ADR-018 B.5: an exclusive grant's return releases Unlocked(max(GVC,
        // saved) + 1). A read-only attempt that read x before the borrow and reads y after its
        // return must retry; with the old Unlocked(saved + 1) — at or below an rv sampled
        // during the borrow — it would accept y's new value beside x's old one.
        let _clock = shared::clock_lock();
        for amended in [true, false] {
            let mut heap = heap_with(1);
            let mut roots = RootSet::new();
            let tables = SharedTables::new();
            let s = storage(&mut heap, &mut roots, 2);
            // Other commits have carried the clock far past the cells' versions.
            GVC.fetch_add(1_000, Ordering::SeqCst);
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
            // The borrow: granted inside a world stop, both cells written in place, returned.
            let saved = shared::grant_exclusive(&heap, s, 3);
            shared::write_granted_cell(&heap, s, 0, int(1)).unwrap();
            shared::write_granted_cell(&heap, s, 1, int(1)).unwrap();
            if amended {
                shared::return_exclusive(&heap, s, saved);
                let clock = read_version();
                assert_eq!(
                    orec(&heap, s, 0),
                    Orec::Unlocked(clock + 1),
                    "above the clock"
                );
                assert_eq!(tx.read(&tables, &heap, cell(s, 1)), RETRY_READ);
            } else {
                // ADR-018 B.5 as M4 built it.
                for i in 0..2 {
                    set_orec(&heap, s, i, Orec::Unlocked(saved + 1));
                }
                heap.set_slot(s, so::STATE, int(0));
                assert_eq!(
                    tx.read(&tables, &heap, cell(s, 1)),
                    Ok(int(1)),
                    "without the amendment the attempt sees y = 1 beside x = 0"
                );
            }
        }
        // A return when the clock lags the replaced versions releases saved + 1.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 1);
        let high = read_version() + 500;
        set_orec(&heap, s, 0, Orec::Unlocked(high));
        let saved = shared::grant_exclusive(&heap, s, 3);
        assert_eq!(saved, high);
        shared::return_exclusive(&heap, s, saved);
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(high + 1));
    }

    #[test]
    fn a_granted_cell_is_the_holders_own_inside_its_attempt() {
        // D.3 step 2 and C.2: only the exclusive holder reaches a Granted cell, which is
        // owner-only for it: read plainly, with no read-set entry.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let saved = shared::grant_exclusive(&heap, s, 3);
        shared::write_granted_cell(&heap, s, 0, int(4)).unwrap();
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(4)));
        assert!(tx.reads.is_empty(), "owner-only: no read-set entry");
        shared::return_exclusive(&heap, s, saved);
    }

    /// The read set and the redo buffer as collector roots.
    struct Logs<'a>(&'a mut ReadSet, &'a mut RedoBuffer);

    impl Roots for Logs<'_> {
        fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
            self.0.trace(visitor);
            self.1.trace(visitor);
        }
    }

    #[test]
    fn the_logs_key_on_identity_hashes_so_a_collection_rehashes_nothing() {
        // ADR-019 M: the redo buffer's index and the read set's filter key on (identity hash,
        // unit); a collection moves every storage object, and every lookup still finds its
        // entry by comparing the relocated location. The filter is direct-mapped, so keys that
        // share a way cost duplicates — as many after the collection as before it, where keys
        // on addresses would miss everything.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let storages: Vec<Oop> = (0..20).map(|_| storage(&mut heap, &mut roots, 2)).collect();
        let mut a = Record::new(1);
        let reread = |tx: &mut Tx<'_>, heap: &Heap, storages: &[Oop]| {
            let before = tx.reads.len();
            for &s in storages {
                assert_eq!(tx.read(&tables, heap, cell(s, 0)), Ok(int(0)));
            }
            tx.reads.len() - before
        };
        let duplicates = {
            let mut tx = a.tx();
            for (k, &s) in storages.iter().enumerate() {
                tx.write(&heap, cell(s, 1), int(k as i64)).unwrap();
                tx.read(&tables, &heap, cell(s, 0)).unwrap();
            }
            assert!(tx.redo.len() > LINEAR_REDO, "the index is in use");
            reread(&mut tx, &heap, &storages)
        };
        assert!(duplicates < storages.len(), "the filter merges re-reads");
        let before: Vec<u64> = roots.oops.iter().map(|o| o.raw()).collect();
        heap.collect(&mut [&mut roots, &mut Logs(&mut a.reads, &mut a.redo)]);
        assert!(
            roots.oops.iter().zip(&before).all(|(o, b)| o.raw() != *b),
            "the collection moved every storage"
        );
        let mut tx = a.tx();
        assert_eq!(
            reread(&mut tx, &heap, &roots.oops),
            duplicates,
            "the filter finds after the collection what it found before"
        );
        for (k, &s) in roots.oops.iter().enumerate() {
            assert_eq!(
                tx.read(&tables, &heap, cell(s, 1)),
                Ok(int(k as i64)),
                "redo {k}"
            );
            tx.write(&heap, cell(s, 1), int(100 + k as i64)).unwrap();
        }
        assert_eq!(
            tx.redo.len(),
            20,
            "rewrites found their entries: no duplicate"
        );
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        for (k, &s) in roots.oops.iter().enumerate() {
            assert_eq!(shared::read_cell(&heap, s, 1), Ok(int(100 + k as i64)));
        }
    }

    #[test]
    fn rollback_drops_the_logs_without_allocating() {
        // B.6 step 2, B.7 (§27.6.8): the logs are emptied inside a NoAllocZone — the debug
        // allocator panics on any allocation there — keeping a capacity up to KEPT_ENTRIES and
        // freeing a larger buffer.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, KEPT_ENTRIES + 10);
        let mut a = Record::new(1);
        for (n, kept) in [(100, true), (KEPT_ENTRIES + 10, false)] {
            let mut tx = a.tx();
            for i in 0..n {
                tx.write(&heap, cell(s, i), int(1)).unwrap();
            }
            let t = s;
            for i in 0..n {
                // Distinct versions keep the filter from merging the entries.
                set_orec(&heap, t, i, Orec::Unlocked(0));
                tx.reads.record(
                    ReadEntry::Cell {
                        storage: t,
                        index: i as u32,
                        version: 0,
                    },
                    i,
                );
            }
            assert_eq!((tx.reads.len(), tx.redo.len()), (n, n));
            {
                let _zone = mt_core::no_alloc::NoAllocZone::enter();
                tx.discard();
            }
            assert!(tx.reads.is_empty() && tx.redo.is_empty());
            assert_eq!(
                tx.redo.entries.capacity() >= n,
                kept,
                "{n} entries kept: {kept}"
            );
            assert_eq!(tx.reads.entries.capacity() >= n, kept);
            // The next attempt works on what was kept or grows again.
            tx.write(&heap, cell(s, 0), int(2)).unwrap();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(2)));
            tx.discard();
        }
    }

    #[test]
    fn revalidation_covers_every_kind_of_entry() {
        // The read set's entries of bindings and stripes revalidate against their orecs (D.1:
        // a binding's inline OREC, a stripe of the session's table), ahead of WS-T2.2, which
        // records them.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let _ = tables.set_stripes(crate::orecs::StripeTable::new(16).unwrap());
        let binding = heap
            .alloc(
                WorkerId(0),
                &mut roots,
                AllocRequest::pointers(ClassIndex::new(1).unwrap(), global_binding::SLOT_COUNT),
            )
            .unwrap();
        roots.push(binding);
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(4).to_oop());
        tables
            .stripes()
            .orec(7)
            .store(Orec::Unlocked(6).to_word(), Ordering::SeqCst);
        let mut reads = ReadSet::new();
        reads.record(
            ReadEntry::Binding {
                binding,
                version: 4,
            },
            0,
        );
        reads.record(
            ReadEntry::Stripe {
                stripe: 7,
                version: 6,
            },
            1,
        );
        assert!(reads.revalidate(&tables, &heap));
        assert_eq!(
            reads.counts(),
            ReadCounts {
                cells: 0,
                bindings: 1,
                stripes: 1
            }
        );
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(5).to_oop());
        assert!(
            !reads.revalidate(&tables, &heap),
            "a newer binding version fails it"
        );
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(4).to_oop());
        tables
            .stripes()
            .orec(7)
            .store(Orec::TxLocked(2).to_word(), Ordering::SeqCst);
        assert!(!reads.revalidate(&tables, &heap), "a held stripe fails it");
    }
}
