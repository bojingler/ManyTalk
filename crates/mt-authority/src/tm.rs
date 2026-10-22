//! TL2 over shared storage (ADR-019 D, B.9, A.1; §3.3–3.4, §16.3, §16.5, §16.7.1–16.7.2,
//! §4.15.6; ADR-006 "TL2-hybrid transactional memory"): an attempt's transactional reads and
//! writes of shared locations, its commit, and the vocabulary they share — the locations a mode's
//! accesses name ([`Location`]), what an attempt keeps of its shared reads and writes
//! ([`ReadSet`], [`RedoBuffer`]) and why an attempt must retry ([`Conflict`]).
//!
//! Slice M5.0 declared the types; **WS-T2.1 built the bodies over `SharedStorage` cells**
//! (D.2–D.6): [`Tx::read`] with the attempt's own redo first, the lazy clock and D.3's
//! sample-first extension, [`Tx::write`] into the redo buffer, and [`Tx::commit`] with older wins
//! (B.9) and releases at `max(wv, v + 1)`. **WS-T2.2 brings region 0 under the same calls** (D.1,
//! D.7): a `var` binding's `VALUE` under the binding's inline `OREC` ([`Location::Binding`]), a
//! region-0 object's or class-side `var` slot under its stripe, and a byte or word object's 64-bit
//! unit under its stripe ([`Tx::read_unit`], [`Tx::write_unit`]); a commit locks every distinct
//! orec once. WS-T1.2 drives them from the attempt.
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
//!   `AccessFault::Conflict`, which the interpreter's `raise_fault` turns into the retry (region-0
//!   slots, bindings and units since WS-T2.2), and the shared primitives of `mt-facilities` retry
//!   on it (their `mode_failed`'s conflict arm); the boundary frame retries on a failed commit.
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
//! # The commit clock (ADR-019 D.8; ADR-006 open question 4)
//!
//! A writing commit releases every orec it locked at `Unlocked(max(wv, v + 1))`; where its write
//! version `wv` comes from is the commit clock, a [`CommitClock`] type parameter of
//! [`Tx::commit_with`]:
//!
//! - **[`Tick`], the default**: one global [`GVC`] that a writing commit ticks after locking,
//!   `wv := GVC.fetch_add(1) + 1` (D.5 step 2; an `ldaddal`, which cannot fail). Read-only commits
//!   and ordinary writes never tick.
//! - **[`NoTick`], the alternative D.8 measures**: no tick at commit either. The commit reads the
//!   clock after its write-back and releases `Unlocked(max(GVC, v) + 1)`, as an ordinary write
//!   does — `wv := GVC + 1` —, and relies on the lazy clock D.3 needs anyway: a read that meets a
//!   version above its `rv` raises the clock and extends. It is sound by the argument above with
//!   the clock read in place of the tick: the read follows every store of the commit, so a commit
//!   that stores after a view point `P` reads the clock after `P` and releases above its sample
//!   `s`, and every store after `P` carries a version above `s`; one whose read precedes `P`
//!   stored before `P` and still holds its orecs, or has released them at new versions, so an
//!   older read-set entry fails its revalidation and a later read finds the value final.
//!
//! [`Tx::commit`] commits under [`DefaultClock`]: `Tick`, or `NoTick` in a build with the cargo
//! feature `commit-no-tick` (`cargo test -p mt-conformance --features commit-no-tick` runs the TM's
//! stress, litmus and row tests and the interpreter's transactions under it). The switch is a type,
//! not a run-time flag, so each variant is its own monomorphised commit and the default pays
//! nothing for the other: its commit is the code it was before the switch. `mt-conformance`'s
//! bench `commit_clock` measures both side by side in one binary (`Tx::commit_with::<Tick>`,
//! `::<NoTick>`), with D.8's rule for adopting `NoTick`.
//!
//! **D.8's measurement kept `Tick`** (slice WS-T2.3; `crates/mt-conformance/benches/RESULTS.md`):
//! without the tick, disjoint commits at 15 workers run about twice as fast (13 against 27 M
//! commits per second), but on the 1 024-location mix the read-version extensions more than double
//! — the commits whose orecs the lagging clock leaves above a new attempt's `rv` —, so aborts plus
//! extensions per commit rise by about half, where D.8's rule allows a fifth. `NoTick` stays for
//! the measurement; keeping it costs the default nothing.
//!
//! # Closed children (ADR-020 A.3, C, D; §16.7, §20; slice M6.0)
//!
//! Slice M6.0 declares the vocabulary M6's family TM and witnesses compile against, and changes
//! no behaviour: the layered redo of an `atomicNested:` layer ([`RedoBuffer::mark`],
//! [`RedoBuffer::truncate_to`], [`RedoBuffer::fold_above`], [`RedoBuffer::put_layered`]; B.2), the
//! frozen forms of a parent's view ([`FrozenRedo`], [`FrozenReads`]), a family's delta and
//! retained reads ([`Delta`]), the view a member's reads consult ([`ViewRef`], [`Tx::with_view`];
//! C.3), the revalidation over several read sets ([`revalidate`]; C.4), the witness log with its
//! datum and verdict entries ([`WitnessLog`], [`WitnessEntry`], [`VerdictEntry`]; D.3), the
//! decider every verdict path answers ([`Decider`], [`Decided`]; D.3, D35 question 10), the datum
//! validation ([`witness_holds`]; D.2) and [`Conflict::Doomed`] (E.3). No family exists before
//! WS-F4.1 and no layer before WS-T3.1, so nothing calls them: the bodies that need a design —
//! the shadowing redo, the view's read path, the datum validation — are WS-T4.1's and WS-T4.2's
//! (`unimplemented!` until then), and the containers' bodies are written.
//!
//! # Coverage
//!
//! Every shared location is under the TM (WS-T2.2): a `SharedStorage` cell under its inline orec,
//! a `var` binding's `VALUE` under the binding's own `OREC`, and every other shared location — a
//! slot of a region-0 object, a class-side `var` slot, the 64-bit unit of a byte or word object —
//! under its stripe of the session's table (`crate::orecs`). A read-set entry names the orec it
//! was validated against: the storage and cell, the binding, or the stripe's index. A unit is
//! written back whole, so [`Tx::write_unit`] reads it in the attempt's view first and another
//! process's bytes of it are never lost. A `Granted` cell is reached only by the holder of the
//! exclusive grant, because the authority verdict comes first, and is owner-only for it under an
//! ordinary grant (C.2): its reads are plain, with no read-set entry, and its writes go in place
//! under the undo log (`mt-facilities`' `sharedAtPut`), never through [`Tx::write`]. A stripe and a
//! binding's orec have no `Granted` state: shared regions' grants are decided per access
//! (WS-A9.4, J.6), and region 0 is never lent.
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
use crate::orecs::{StripeTable, mix};
use crate::shared::{self, CellError, GVC, Orec};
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

/// The value field of a unit's redo entry (D.1): the SmallInteger 0, never a reference, so the
/// collector passes it by; the unit's contents are the entry's own.
const UNIT_VALUE: Oop = match Oop::small_integer(0) {
    Some(zero) => zero,
    None => Oop::NULL,
};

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
    /// of byte `i` is `i / 8`). A shared one — a slot of a region-0 object, of a shared region's
    /// object, a class object's `var` slot — takes its orec from the session's stripe table, at
    /// `mix(identity hash, slot)` (`crate::orecs`; WS-T2.2).
    Slot {
        /// The object.
        object: Oop,
        /// The pointer slot or 64-bit unit.
        slot: usize,
    },
    /// The `VALUE` of a `var` binding (`mt_core::layout::global_binding`: a `var` class variable,
    /// any binding of the boot phase), whose orec is the binding's own inline `OREC` slot — D.1's
    /// fallback, which the stripe measurement WS-T2.0 took (layout version 7). The binding is
    /// told apart from a striped slot by the caller that knows it holds one — `pushGlobal`,
    /// `storeGlobal`, `Smalltalk at:` (`crate::read_binding`, `crate::write_binding`,
    /// `crate::read_binding_trusted`) —, never by inspecting the object: a binding is an `Array`
    /// of three slots like others in region 0. That is sound because no other path reaches a
    /// binding: bindings live in method literals, class-variable tables and the globals table,
    /// all runtime-protected, and no primitive answers one, so its `VALUE` has this one location
    /// and this one orec (WS-T2.2).
    Binding {
        /// The binding object.
        binding: Oop,
    },
}

impl Location {
    /// The heap object the location belongs to: the storage object of a cell, the object of a
    /// slot, the binding.
    pub const fn object(self) -> Oop {
        match self {
            Location::Cell { storage, .. } => storage,
            Location::Slot { object, .. } => object,
            Location::Binding { binding } => binding,
        }
    }

    /// The location of byte `index` of a byte object: its 64-bit unit (D.1).
    pub const fn byte_unit(object: Oop, index: usize) -> Location {
        Location::Slot {
            object,
            slot: index / 8,
        }
    }

    /// The unit within [`object`](Self::object): the cell's index, the slot, a binding's
    /// `VALUE`. With the object's identity hash it keys the redo buffer and the read set's filter
    /// (ADR-019 M).
    pub const fn unit(self) -> usize {
        match self {
            Location::Cell { index, .. } => index,
            Location::Slot { slot, .. } => slot,
            Location::Binding { .. } => global_binding::VALUE,
        }
    }

    /// Visits the oop the location holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Location::Cell { storage, .. } => visitor(storage),
            Location::Slot { object, .. } => visitor(object),
            Location::Binding { binding } => visitor(binding),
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
/// writes back — for the 64-bit unit of a byte or word object (D.1), the unit's contents in the
/// attempt's view. The location and a pointer value are roots while buffered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RedoEntry {
    /// The location written.
    pub location: Location,
    /// The value, validated for repeated sharing when it was buffered; the SmallInteger 0 for a
    /// unit's entry, whose contents are [`unit`](Self::unit).
    pub value: Oop,
    /// The 64-bit unit of a byte or word object the commit writes back whole (D.1), or `None` for
    /// a pointer-valued location.
    unit: Option<u64>,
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

    /// The buffered contents of a byte or word object's unit, or `None` for a pointer-valued
    /// location.
    pub const fn unit(&self) -> Option<u64> {
        self.unit
    }
}

/// How many entries of each kind a [`RedoBuffer`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RedoCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of slots (region-0 objects, `var` bindings, class-side `var` slots, shared
    /// regions' objects, the units of byte and word objects).
    pub slots: usize,
}

/// The shared writes of an attempt (ADR-019 D.4): no orec is touched before commit, and a later
/// read in the attempt answers the buffered value (D.3 step 1). One entry per location, keyed by
/// `(identity hash, unit)` (M): up to eight entries are searched in order, beyond that an
/// open-addressing index of entry numbers answers, each probe comparing the entry's relocated
/// location. A commit writes the entries back under their locked orecs (D.5) and a rollback drops
/// them.
///
/// Beside them the commit keeps, as scratch, the stripes it holds with the version each carried
/// when it was locked (reserved before the commit's allocation-free step, sorted inside it):
/// several entries may share a stripe (D.1), which the commit locks and releases once, and a
/// read-set entry of a stripe the commit holds is validated against the version found there (D.5
/// step 3).
#[derive(Clone, Debug, Default)]
pub struct RedoBuffer {
    entries: Vec<RedoEntry>,
    /// Entry numbers by `mix(hash, unit)`, [`EMPTY`] where none: valid while more than
    /// [`LINEAR_REDO`] entries are buffered, a power of two at least twice their number.
    index: Vec<u32>,
    /// The commit's scratch: `(stripe, version)` of every stripe it holds, each once.
    locks: Vec<(u32, u64)>,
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
                .all(|(a, b)| a.location == b.location && a.value == b.value && a.unit == b.unit)
    }
}

impl Eq for RedoBuffer {}

impl RedoBuffer {
    /// An empty buffer.
    pub const fn new() -> RedoBuffer {
        RedoBuffer {
            entries: Vec::new(),
            index: Vec::new(),
            locks: Vec::new(),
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
                Location::Slot { .. } | Location::Binding { .. } => counts.slots += 1,
            }
        }
        counts
    }

    /// Empties the buffer (a commit, a rollback) without allocating: the capacity is kept up to
    /// [`KEPT_ENTRIES`] entries, and a larger buffer, index or scratch is freed.
    pub fn clear(&mut self) {
        if self.entries.capacity() > KEPT_ENTRIES {
            self.entries = Vec::new();
        } else {
            self.entries.clear();
        }
        if self.index.len() > 2 * KEPT_ENTRIES {
            self.index = Vec::new();
        }
        if self.locks.capacity() > KEPT_ENTRIES {
            self.locks = Vec::new();
        } else {
            self.locks.clear();
        }
    }

    /// Visits every oop the entries hold. The index keys on identity hashes, so it stays valid.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// The mark of a layer's start (ADR-020 B.2): the buffer's length when an `atomicNested:`
    /// layer begins, which the layer's `LayerMarks.redo` keeps and [`truncate_to`](Self::truncate_to)
    /// and [`fold_above`](Self::fold_above) take. Slice M6.0.
    pub fn mark(&self) -> u32 {
        u32::try_from(self.entries.len()).unwrap_or(u32::MAX)
    }

    /// A layer's discard (ADR-020 B.2): drops the entries above `mark` and restores the index to
    /// the entries they shadowed, so the enclosing layer reads its own tentative values again.
    /// Allocation-free (inside the discard's `NoAllocZone`). Declared by slice M6.0, which opens no
    /// layer; **the body is WS-T4.1's** with the shadowing of [`put_layered`](Self::put_layered).
    pub fn truncate_to(&mut self, mark: u32) {
        let _ = mark;
        unimplemented!("RedoBuffer::truncate_to: the layered redo is WS-T4.1's (ADR-020 B.2)")
    }

    /// A layer's merge (ADR-020 B.2): copies each value buffered above `mark` that shadows an
    /// entry below it into that entry and drops the shadow, so the enclosing layer again holds
    /// one entry per key and the commit's write-back and lock order (buffering order) are
    /// unchanged; an entry above `mark` that shadows nothing stays. Declared by slice M6.0; **the
    /// body is WS-T4.1's**.
    pub fn fold_above(&mut self, mark: u32) {
        let _ = mark;
        unimplemented!("RedoBuffer::fold_above: the layered redo is WS-T4.1's (ADR-020 B.2)")
    }

    /// Buffers `value` — or, for the unit of a byte or word object, its contents `unit` — for
    /// `location` inside the layer that began at `mark` (ADR-020 B.2): replaces the location's
    /// newest entry when it lies at or above `mark`, and otherwise **shadows** it — appends a new
    /// entry linked to the one it shadows —, so that a later [`truncate_to`](Self::truncate_to)
    /// restores the enclosing layer's value; reads find the newest entry. With `mark` 0 it is
    /// [`Tx::write`]'s put. Declared by slice M6.0; **the body is WS-T4.1's**.
    pub fn put_layered(
        &mut self,
        heap: &SharedHeap,
        location: Location,
        value: Oop,
        unit: Option<u64>,
        mark: u32,
    ) {
        let _ = (heap, location, value, unit, mark);
        unimplemented!("RedoBuffer::put_layered: the layered redo is WS-T4.1's (ADR-020 B.2)")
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

    /// Buffers `value` — or, for the unit of a byte or word object, its contents `unit` — for
    /// `location`, replacing what was buffered for it.
    fn put(&mut self, heap: &SharedHeap, location: Location, value: Oop, unit: Option<u64>) {
        if let Some(k) = self.find(heap, location) {
            self.entries[k].value = value;
            self.entries[k].unit = unit;
            return;
        }
        self.entries.push(RedoEntry {
            location,
            value,
            unit,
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

    /// The version the commit's lock remembered for the orec of read-set `entry`, if the commit
    /// holds it (D.5 step 3): a cell's or a binding's from its redo entry, a stripe's from the
    /// commit's sorted scratch of the stripes it holds.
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
            ReadEntry::Binding { binding, .. } => self
                .find(heap, Location::Binding { binding })
                .map(|k| self.entries[k].locked),
            ReadEntry::Stripe { stripe, .. } => self
                .locks
                .binary_search_by_key(&stripe, |&(index, _)| index)
                .ok()
                .map(|i| self.locks[i].1),
        }
    }

    /// Releases what the commit locked — the inline orecs of the first `locked` entries and every
    /// stripe of its scratch — at the versions they carried (D.5: a failure in steps 1–3 wrote
    /// nothing).
    fn release_unchanged(&self, heap: &SharedHeap, stripes: &StripeTable, locked: usize) {
        for entry in &self.entries[..locked] {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(entry.locked));
            }
        }
        for &(index, version) in &self.locks {
            stripes
                .orec(index as usize)
                .store(Orec::Unlocked(version).to_word(), Ordering::SeqCst);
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
    /// The transaction is doomed (ADR-020 E.3): while one of its families lives, an established
    /// outcome lost its justification — a failed family extension, a stale read of the parent's
    /// own, a code change — or a member would wait on another transaction's grant or a regrant
    /// met an older transaction's registration; every execution of the transaction stops at its
    /// next safepoint and the outermost attempt retries, performing the root's wait at its retry
    /// point (whole-outer-attempt retry, D35 question 1). Declared by slice M6.0, which builds no
    /// family; WS-F4.1 answers it.
    Doomed,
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
            Conflict::Doomed => "an established outcome of the transaction lost its justification",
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
    /// The redo buffer was written back at write version `wv` — under [`Tick`]
    /// `GVC.fetch_add(1) + 1`, under [`NoTick`] `GVC + 1` read after the write-back (D.8) —;
    /// every orec it wrote was released at `max(wv, v + 1)`, at least `wv` and above its previous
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

/// The commit clock of a writing commit (ADR-019 D.8; ADR-006 open question 4; §16.3): where
/// [`Tx::commit_with`] takes the write version `wv` its releases start from (D.5 steps 2 and 5).
/// Two variants exist, [`Tick`] (the default) and [`NoTick`]; the module documentation says why
/// each is sound and how the default is chosen ([`DefaultClock`]). The trait is sealed: the
/// soundness argument covers these two and nothing else.
pub trait CommitClock: sealed::Sealed {
    /// Whether a writing commit ticks [`GVC`].
    const TICKS: bool;
    /// The variant's name, as `mt-conformance`'s benches print it.
    const NAME: &'static str;

    /// D.5 step 2, after every lock and before the validation: [`Tick`] ticks the clock and
    /// answers `GVC.fetch_add(1) + 1`; [`NoTick`] does nothing and answers 0.
    fn tick() -> u64;

    /// The write version, taken after the write-back (D.5 step 4) from what [`tick`](Self::tick)
    /// answered: [`Tick`] answers its tick; [`NoTick`] reads the clock now and answers `GVC + 1`,
    /// so that `max(wv, v + 1)` is an ordinary write's `max(GVC, v) + 1`.
    fn write_version(ticked: u64) -> u64;
}

mod sealed {
    /// Seals [`super::CommitClock`].
    pub trait Sealed {}
    impl Sealed for super::Tick {}
    impl Sealed for super::NoTick {}
}

/// D.8's default commit clock: one [`GVC`], which a writing commit ticks after it has locked its
/// orecs, `wv := GVC.fetch_add(1) + 1`. Read-only commits and ordinary writes never tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tick;

impl CommitClock for Tick {
    const TICKS: bool = true;
    const NAME: &'static str = "tick";

    #[inline(always)]
    fn tick() -> u64 {
        GVC.fetch_add(1, Ordering::SeqCst) + 1
    }

    #[inline(always)]
    fn write_version(ticked: u64) -> u64 {
        ticked
    }
}

/// D.8's alternative commit clock: no tick at commit either. The commit reads [`GVC`] after its
/// write-back and releases every orec at `Unlocked(max(GVC, v) + 1)`, as an ordinary write does,
/// relying on D.3's lazy clock (the module documentation has the soundness argument).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NoTick;

impl CommitClock for NoTick {
    const TICKS: bool = false;
    const NAME: &'static str = "no-tick";

    #[inline(always)]
    fn tick() -> u64 {
        0
    }

    #[inline(always)]
    fn write_version(_ticked: u64) -> u64 {
        GVC.load(Ordering::SeqCst) + 1
    }
}

/// The commit clock [`Tx::commit`] commits under (ADR-019 D.8): [`Tick`], or [`NoTick`] in a build
/// with the cargo feature `commit-no-tick`.
#[cfg(not(feature = "commit-no-tick"))]
pub type DefaultClock = Tick;

/// The commit clock [`Tx::commit`] commits under (ADR-019 D.8): [`NoTick`] in this build, which has
/// the cargo feature `commit-no-tick`; [`Tick`] otherwise.
#[cfg(feature = "commit-no-tick")]
pub type DefaultClock = NoTick;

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

    /// The TM state of a family member (ADR-020 C.3): this `Tx` whose shared reads, after the
    /// member's own redo buffer, consult `view` — the established predecessors' delta for a head,
    /// the frozen parent view and the parent's chain — before the base at the member's `rv`.
    /// Declared by slice M6.0, which builds no family; **the body is WS-T4.1's**, and the view's
    /// construction in `mt_interp::transactions`' `tx()` merges through WS-T3.
    pub fn with_view(self, view: ViewRef<'a>) -> Tx<'a> {
        let _ = view;
        unimplemented!("Tx::with_view: the family view is WS-T4.1's (ADR-020 C.3)")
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

    /// The value of the pointer-valued shared `location` in the attempt's view (D.3): a cell, a
    /// `var` binding's `VALUE`, a slot of a region-0 object or a class-side `var` slot (WS-T2.2).
    ///
    /// 1. the attempt's own redo entry for the location answers, if there is one;
    /// 2. otherwise the location's orec is loaded — a cell's inline, a binding's `OREC`, a slot's
    ///    stripe (D.1): `TxLocked` waits (D.6: spin, then yield; a single-worker heap never meets a
    ///    hold, which debug builds assert); `Granted` is the exclusive holder's owner-only cell,
    ///    read plainly and not recorded; `Unlocked(v)` loads the value and reloads the orec,
    ///    repeating on a change;
    /// 3. `v ≤ rv` records `(orec, v)` — for a stripe its index, no oop — and answers the value;
    /// 4. `v > rv` extends, in this order: samples `s := max(GVC.fetch_max(v), v)` (the lazy
    ///    clock), revalidates the whole read set, rechecks that the location still carries `v`,
    ///    and only then sets `rv := s` and records the location.
    ///
    /// A failed revalidation or recheck answers `ModeFault::Conflict(Conflict::ReadInvalidated)`:
    /// the attempt retries (B.6). A location outside its object answers `Cell(Bounds)`.
    pub fn read(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Result<Oop, ModeFault> {
        self.read_with(tables, heap, location, |_| {})
    }

    /// The 64-bit unit at `location` — `Slot { object, slot: unit }` of a shared byte or word
    /// object — in the attempt's view (D.1, D.3): the attempt's own redo entry for the unit first,
    /// otherwise the unit read whole under its stripe and recorded as [`Tx::read`] records a slot.
    pub fn read_unit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Result<u64, ModeFault> {
        if let Some(k) = self.redo.find(heap, location) {
            return self.redo.entries[k]
                .unit
                .ok_or(ModeFault::Cell(CellError::Bounds));
        }
        let (bits, version, stripe) =
            shared::load_unit(tables, heap, location).map_err(ModeFault::Cell)?;
        let entry = ReadEntry::Stripe { stripe, version };
        let key = mix(heap.ident_hash(location.object()), location.unit());
        self.accept(tables, heap, entry, key, |_| {})?;
        Ok(bits)
    }

    /// [`Tx::read`] with `window` called in each window of the extension — the test-only hook of
    /// D.3 (`extension_samples_before_revalidating`); `read` passes a closure that does nothing.
    fn read_with(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
        window: impl FnMut(Window),
    ) -> Result<Oop, ModeFault> {
        if let Some(k) = self.redo.find(heap, location) {
            let entry = self.redo.entries[k];
            // A unit's entry is read through `read_unit`, never as a pointer value.
            return match entry.unit {
                None => Ok(entry.value),
                Some(_) => Err(ModeFault::Cell(CellError::Bounds)),
            };
        }
        let read = shared::load_location(tables, heap, location).map_err(ModeFault::Cell)?;
        let Some(version) = read.version else {
            // The holder of an exclusive ordinary grant: owner-only for it (C.2), no entry.
            return Ok(read.value);
        };
        let entry = match (location, read.stripe) {
            (Location::Cell { storage, index }, _) => ReadEntry::Cell {
                storage,
                index: u32::try_from(index).map_err(|_| ModeFault::Cell(CellError::Bounds))?,
                version,
            },
            (Location::Binding { binding }, _) => ReadEntry::Binding { binding, version },
            (Location::Slot { .. }, Some(stripe)) => ReadEntry::Stripe { stripe, version },
            (Location::Slot { .. }, None) => return Err(ModeFault::Cell(CellError::Corrupt)),
        };
        let key = mix(heap.ident_hash(location.object()), location.unit());
        self.accept(tables, heap, entry, key, window)?;
        Ok(read.value)
    }

    /// Steps 3–4 of [`Tx::read`] for a read that found `entry` (D.3): within `rv` it is recorded;
    /// past it the read extends — sample, revalidate, recheck, and only then `rv := s` — and is
    /// recorded, or the attempt must retry. `window` is the test-only hook of the extension.
    fn accept(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        entry: ReadEntry,
        key: usize,
        mut window: impl FnMut(Window),
    ) -> Result<(), ModeFault> {
        let version = entry.version();
        if version <= *self.rv {
            self.reads.record(entry, key);
            return Ok(());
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
        Ok(())
    }

    /// Buffers `value` for the pointer-valued shared `location` (D.4) — a cell, a `var` binding's
    /// `VALUE`, a slot of a region-0 object or a class-side `var` slot —, replacing an earlier
    /// write of it in the attempt; no orec is touched. The caller validated `value` for repeated
    /// sharing and checked the authority first (see the module documentation). A location outside
    /// its object answers `ModeFault::Cell(CellError::Bounds)`.
    pub fn write(
        &mut self,
        heap: &SharedHeap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault> {
        let in_bounds = match location {
            Location::Cell { storage, index } => shared::cell_ok(heap, storage, index),
            Location::Binding { binding } => shared::binding_ok(heap, binding),
            Location::Slot { object, slot } => shared::pointer_slot_ok(heap, object, slot),
        };
        if !in_bounds {
            return Err(ModeFault::Cell(CellError::Bounds));
        }
        self.redo.put(heap, location, value, None);
        Ok(())
    }

    /// Buffers the bits of `bits` that `mask` selects for the 64-bit unit at `location` of a
    /// shared byte or word object (D.1, D.4). The unit is written back whole at the commit, so
    /// the write reads it first in the attempt's view ([`Tx::read_unit`]: its own redo, or a
    /// transactional read whose read-set entry the commit validates) — another process's bytes of
    /// the unit are never lost to the write-back. A location that is no unit answers `Bounds`.
    pub fn write_unit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
        mask: u64,
        bits: u64,
    ) -> Result<(), ModeFault> {
        let current = self.read_unit(tables, heap, location)?;
        let next = (current & !mask) | (bits & mask);
        self.redo.put(heap, location, UNIT_VALUE, Some(next));
        Ok(())
    }

    /// Commits the attempt's shared writes (D.5) under the [`DefaultClock`] (D.8: [`Tick`], or
    /// [`NoTick`] in a build with the feature `commit-no-tick`), leaving both logs empty whatever
    /// it answers: [`Tx::commit_with`], which says what each step does.
    #[inline]
    pub fn commit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        self.commit_with::<DefaultClock>(tables, heap)
    }

    /// Commits the attempt's shared writes (D.5; §16.3) under the commit clock `C` (D.8), leaving
    /// both logs empty whatever it answers.
    ///
    /// An empty redo buffer commits at the last `rv` sample: no lock, no tick, no validation
    /// ([`Committed::ReadOnly`]), under either clock. Otherwise, in one step that neither
    /// allocates nor reaches a safepoint (D.6):
    ///
    /// 1. **lock**: each distinct orec of the redo buffer — a cell's, a binding's `OREC`, a
    ///    stripe (D.1) — from `Unlocked(v)` to `TxLocked(age)`, remembering `v`; a stripe two
    ///    entries share is locked once, the second entry finding it held by this commit. A
    ///    storage whose `STATE` records a grant fails the commit, and so does a cell's `Granted`
    ///    orec — authority changed under the attempt (§4.15.6). An orec another holder has is
    ///    settled by age (B.9): an ordinary writer (`TxLocked(0)`) and a younger commit are waited
    ///    for, an older commit wins and this one gives way;
    /// 2. **clock**: under [`Tick`] `wv := GVC.fetch_add(1) + 1`; under [`NoTick`] nothing;
    /// 3. **validate**: every read-set entry's orec still `Unlocked` at its version, or
    ///    `TxLocked(age)` by this commit with the version its lock remembered;
    /// 4. **write back** every value, and every unit of a byte or word object whole (SeqCst);
    ///    under [`NoTick`] then `wv := GVC + 1`, the clock read after the last store;
    /// 5. **release** every orec once as `Unlocked(max(wv, v + 1))` ([`Committed::Written`]).
    ///
    /// A failure in steps 1–3 releases what it locked as `Unlocked(v)` — nothing was written —
    /// and answers `ModeFault::Conflict` (`OlderHolder`, `AuthorityChanged` or
    /// `ValidationFailed`: the attempt retries, B.6) or, for a corrupt orec or a hold beyond the
    /// wait budget, `ModeFault::Cell`. The linearization point of a writing commit is the end of
    /// step 3 under either clock: every orec it writes is held and every read is current. B.10's
    /// code-epoch comparison is the caller's, in the same step before this call.
    pub fn commit_with<C: CommitClock>(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        let outcome = if self.redo.is_empty() {
            Ok(Committed::ReadOnly { rv: *self.rv })
        } else {
            self.commit_writes::<C>(tables, heap)
        };
        self.discard();
        outcome
    }

    /// Prepares [`Tx::commit`]'s allocation-free step (D.6): reaches the session's stripe table —
    /// installed when the session was wired, or allocated now at its first use — and reserves the
    /// commit's scratch of the stripes it will lock, one per redo entry at most. Answers the
    /// table. A caller that enters an allocation-free zone of its own around the commit (the
    /// interpreter's boundary frame) calls it before; `commit` calls it again, which then
    /// allocates nothing.
    pub fn prepare_commit<'t>(&mut self, tables: &'t SharedTables) -> &'t StripeTable {
        let stripes = tables.stripes();
        self.redo.locks.clear();
        self.redo.locks.reserve(self.redo.entries.len());
        stripes
    }

    /// Steps 1–5 of [`Tx::commit_with`] over a non-empty redo buffer, under the commit clock `C`.
    fn commit_writes<C: CommitClock>(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        debug_assert!(
            self.age.is_valid(),
            "a commit locks orecs with a valid age (ADR-019 A.1), not {:?}",
            self.age
        );
        // D.6: the step allocates nothing while it holds an orec. The stripe table and the
        // scratch of the stripes it locks are therefore reached and reserved first
        // ([`Tx::prepare_commit`], which a caller inside a zone of its own has called before).
        let stripes = self.prepare_commit(tables);
        let n = self.redo.entries.len();
        #[cfg(debug_assertions)]
        let _zone = mt_core::no_alloc::NoAllocZone::enter();
        for k in 0..n {
            if let Err(fault) = self.lock(stripes, heap, k) {
                self.redo.release_unchanged(heap, stripes, k);
                return Err(fault);
            }
        }
        // Step 2 (D.8): `Tick` ticks the clock here, after every lock; `NoTick` does nothing.
        let ticked = C::tick();
        // In place, allocation-free: the validation looks a held stripe's version up by index.
        self.redo.locks.sort_unstable_by_key(|&(index, _)| index);
        if !self.validate(tables, heap) {
            self.redo.release_unchanged(heap, stripes, n);
            return Err(ModeFault::Conflict(Conflict::ValidationFailed));
        }
        for entry in &self.redo.entries {
            write_back(heap, entry);
        }
        // `Tick`'s tick, or `NoTick`'s clock read after the last store (D.8).
        let wv = C::write_version(ticked);
        for entry in &self.redo.entries {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(wv.max(entry.locked + 1)));
            }
        }
        for &(index, version) in &self.redo.locks {
            let released = Orec::Unlocked(wv.max(version + 1));
            stripes
                .orec(index as usize)
                .store(released.to_word(), Ordering::SeqCst);
        }
        Ok(Committed::Written { wv })
    }

    /// Step 1 for redo entry `k`: locks its location's orec as `TxLocked(age)` and remembers the
    /// version it replaced — a stripe in the commit's scratch as well, once —, or answers why the
    /// commit cannot.
    fn lock(
        &mut self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        k: usize,
    ) -> Result<(), ModeFault> {
        let location = self.redo.entries[k].location;
        let orec = match location {
            Location::Cell { storage, .. } => {
                // §4.15.6: a grant accepted since the write was buffered suspends it.
                if shared::state_permits_write(heap, storage).is_err() {
                    return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
                }
                shared::inline_orec(heap, location).ok_or(ModeFault::Cell(CellError::Corrupt))?
            }
            Location::Binding { .. } => {
                shared::inline_orec(heap, location).ok_or(ModeFault::Cell(CellError::Corrupt))?
            }
            Location::Slot { object, slot } => shared::stripe_of(stripes, heap, object, slot),
        };
        let me = Orec::TxLocked(self.age.0);
        let mut waits = 0;
        loop {
            match orec.load() {
                Some(Orec::Unlocked(v)) => {
                    if orec.compare_exchange(Orec::Unlocked(v), me) {
                        self.redo.entries[k].locked = v;
                        if let Some(index) = orec.stripe() {
                            self.redo.locks.push((index, v));
                        }
                        return Ok(());
                    }
                    // Another writer claimed it between the load and the CAS: contention.
                }
                // B.9: an older commit wins; this one releases what it locked and retries.
                Some(Orec::TxLocked(holder)) if holder != 0 && holder < self.age.0 => {
                    return Err(ModeFault::Conflict(Conflict::OlderHolder));
                }
                // This commit's own lock: a stripe an earlier entry shares (D.1's collision),
                // whose version that entry's lock remembered. An inline orec has one location and
                // one entry, so an inline orec that claims so is corrupt.
                Some(Orec::TxLocked(holder)) if holder == self.age.0 => {
                    let index = orec.stripe().ok_or(ModeFault::Cell(CellError::Corrupt))?;
                    let (_, v) = self
                        .redo
                        .locks
                        .iter()
                        .copied()
                        .find(|&(i, _)| i == index)
                        .ok_or(ModeFault::Cell(CellError::Corrupt))?;
                    self.redo.entries[k].locked = v;
                    return Ok(());
                }
                // An ordinary writer's hold or a younger commit's: both end within their step.
                Some(Orec::TxLocked(_)) => {}
                // A cell's exclusive grant accepted since the write was buffered. A binding's orec
                // and a stripe have no `Granted` state (D.3): a corrupt word.
                Some(Orec::Granted(_)) if matches!(location, Location::Cell { .. }) => {
                    return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
                }
                Some(Orec::Granted(_)) | None => return Err(ModeFault::Cell(CellError::Corrupt)),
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

/// D.5 step 4 for one redo entry, under its held orec: the value into a cell, a binding's
/// `VALUE` or a pointer slot, a unit whole into its byte or word object (the bytes past a byte
/// object's end left zero), each one sequentially consistent store.
fn write_back(heap: &SharedHeap, entry: &RedoEntry) {
    match (entry.location, entry.unit) {
        (Location::Cell { storage, index }, _) => {
            heap.set_slot_seqcst(storage, so::value_slot(index), entry.value)
        }
        (Location::Binding { binding }, _) => {
            heap.set_slot_seqcst(binding, global_binding::VALUE, entry.value)
        }
        (Location::Slot { object, slot }, None) => heap.set_slot_seqcst(object, slot, entry.value),
        (Location::Slot { object, slot }, Some(unit)) => {
            heap.update_unit_seqcst(object, slot, u64::MAX, unit)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Closed children (ADR-020 A.3, C, D.3; slice M6.0: the vocabulary, bodies by WS-T4 and WS-A10)
// ---------------------------------------------------------------------------------------------

/// The authority whose removal would change a verdict (ADR-020 D.3; D35, question 10): what every
/// verdict path answers beside its verdict ([`Decided`]) and what a member's witness records with
/// each verdict its evaluation depends on ([`VerdictEntry`]). Every verdict path decides the
/// independent reasons first — the evaluation's own authority, a read-only reference, an external
/// grant (§4.16.6) — and a family grant only when nothing else refuses, so each verdict has one
/// decider. At an establishment only an entry whose decider is a [`Decider::Position`] preceding
/// the member can differ under its actual entry state (D.2 item 3); every other decider holds by
/// construction, an external entry as recorded (the owner's clarification of 2026-10-21: recording
/// a verdict need not make it an establishment-time revalidation obligation).
///
/// **Slice M6.0** answers [`Own`](Decider::Own) or [`External`](Decider::External) on every path —
/// the context's own authority admitted or refused it, or a grant, registration or region state of
/// another execution decided it — and nothing reads the decider yet; WS-A10.1 tells the
/// [`None`](Decider::None), [`Parent`](Decider::Parent) and [`Position`](Decider::Position)
/// deciders apart and records the entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decider {
    /// Nothing that can change: a value, an immutable object, region 0.
    None,
    /// The evaluation's own authority: the member's home, its leases and fresh storage, its own
    /// returns.
    Own,
    /// The parent's authority: the parent's and the operation's storage and leases, which do not
    /// change while the operation runs.
    Parent,
    /// A transaction-local grant held for `position` of the operation `scope` — one of the
    /// transaction's operations —, which precedes the member when `position` does in its family
    /// or its family hangs under a position that does.
    Position {
        /// The operation whose position holds the grant.
        scope: mt_core::ScopeIdx,
        /// The position.
        position: u32,
    },
    /// Another execution's ordinary grant, a registration, a region's state: the authority then
    /// applicable (§20.13.3), not part of the entry state (§16.7.2).
    External,
}

/// A verdict with its decider (ADR-020 A.3, D.3): what every verdict path answers —
/// `AuthorityTables::verdict_at`, `AuthorityTables::shared_verdict`,
/// `AuthorityTables::validate_grants` and the boundary checks. The decider is computed on the
/// slow paths only — refills, `SharedStorage` verdicts, plan and boundary checks —, never on
/// the barrier's cache hits, which record nothing (D.3: the caches hold positive verdicts only,
/// each recorded at its refill). A caller that records no witness entry takes
/// [`verdict`](Self::verdict) alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decided<T> {
    /// The verdict, as the path answered it before M6.
    pub verdict: T,
    /// The authority that decided it.
    pub decider: Decider,
}

impl<T> Decided<T> {
    /// `verdict`, decided by `decider`.
    pub const fn new(verdict: T, decider: Decider) -> Decided<T> {
        Decided { verdict, decider }
    }
}

/// What an authority verdict was about (ADR-020 D.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictSubject {
    /// A subdivision's tag: the barrier's checks by tag.
    Tag(mt_core::Tag),
    /// A footprint: a plan's, an establishment's or a structural operation's.
    Footprint(crate::tables::FootprintId),
    /// A `SharedStorage`'s storage object (a root while recorded).
    Storage(Oop),
    /// The logical slots `first..first + len` of one object — the checks ADR-018 B.4 and
    /// ADR-019 J.6 decide per object (a root while recorded).
    Slots {
        /// The object.
        object: Oop,
        /// The first logical slot.
        first: u32,
        /// How many slots.
        len: u32,
    },
}

/// The operation a verdict was taken for (ADR-020 D.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictOp {
    /// A read.
    Read,
    /// A write.
    Write,
    /// An establishment of a grant of this kind (a nested admission's plan).
    Establish(mt_ledger::LeaseKind),
    /// A lease operation — a return, temporary footprints.
    Lease,
    /// A structural operation: a registration, an unregistration, a resize, a completion.
    Structural,
    /// A boundary check for this recipient.
    Boundary(crate::boundary::Recipient),
}

/// What a verdict was (ADR-020 D.3): admitted, or the fault the evaluation met, whether its
/// domain handles it or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictOutcome {
    /// Admitted.
    Admitted,
    /// The barrier's or a shared access's refusal: `OwnershipError`, `AccessSuspended`, or a
    /// coordination with another execution's transaction-local grant.
    Fault(crate::AccessFault),
    /// A plan's refusal: `OwnershipError`, `InvalidFootprint`, `BorrowConflict`.
    Refused(mt_core::ErrorCategory),
    /// A boundary refusal.
    Boundary(crate::boundary::Violation),
}

/// One authority verdict a member's evaluation depended on (ADR-020 D.3; D35, question 10),
/// recorded in its witness where the check was made — the barrier's slow path on a miss, at a
/// refill and for every verdict it never caches; every `SharedStorage` verdict; a nested
/// admission's plan checks and establishments; a deferred return; the boundary checks — and
/// checked once, at the member's establishment (D.2 item 3). Recorded from WS-A10.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VerdictEntry {
    /// What the verdict was about.
    pub subject: VerdictSubject,
    /// The operation.
    pub op: VerdictOp,
    /// The verdict.
    pub verdict: VerdictOutcome,
    /// The authority that decided it.
    pub decider: Decider,
}

impl VerdictEntry {
    /// Visits the oops the entry's subject holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match &mut self.subject {
            VerdictSubject::Storage(object) | VerdictSubject::Slots { object, .. } => {
                visitor(object)
            }
            VerdictSubject::Tag(_) | VerdictSubject::Footprint(_) => {}
        }
    }
}

/// One read of a candidate (M6b) answered by a view other than its own redo — the frozen parent
/// view, the parent's chain or the base (ADR-020 C.3, D.3) —: the location and the datum it held,
/// the slot's 64-bit word (an oop's bits, or a byte or word object's unit; the datum ADR-019 B.11
/// deferred to M6). At the candidate's turn the witness holds when the established predecessors'
/// delta holds no value for the location or holds exactly the datum (D.2 item 2). `reference`
/// says whether the datum is an oop's bits, which a collection relocates with the entry (M);
/// a unit's datum is no oop. Recorded from WS-T4.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WitnessEntry {
    /// The location read.
    pub location: Location,
    /// The word the read answered.
    pub datum: u64,
    /// Whether `datum` is an oop's bits (a pointer-valued location's), relocated with the entry.
    pub reference: bool,
}

/// The ways of the witness log's direct-mapped filter of verdict entries (ADR-020 D.3).
const WITNESS_FILTER_WAYS: usize = 64;

/// A member's witness beside its read set (ADR-020 D.3; `mt_process::attempt::Attempt.witness`):
/// a candidate's datums ([`WitnessEntry`], M6b) and every member's authority verdicts
/// ([`VerdictEntry`]), the latter deduplicated by a direct-mapped filter as the read set's
/// entries are — a way names an entry by its index and a hit compares the entry itself, so a
/// stale way costs a duplicate, never a lost verdict, and the filter needs nothing at a
/// collection. Entries are checked once, at the member's establishment, and never join the
/// family's retained reads. The entries and the filter live in one box allocated at the first
/// record, so an attempt that records nothing — every outer attempt, whose record is built at
/// each entry and each retry — holds one null word. **Slice M6.0 declares the log and its
/// containers**, which nothing fills: WS-A10.1 records the verdicts, WS-T4.2 the datums, and
/// WS-T4 bounds both (`WITNESS_ENTRIES`, every growth with `try_reserve`, F.6) and validates them
/// ([`witness_holds`]).
#[derive(Clone, Debug, Default)]
pub struct WitnessLog {
    /// The entries, from the first record on.
    entries: Option<Box<WitnessEntries>>,
}

/// The contents of a [`WitnessLog`] that has recorded.
#[derive(Clone, Debug)]
struct WitnessEntries {
    datums: Vec<WitnessEntry>,
    verdicts: Vec<VerdictEntry>,
    /// Per way, one more than the index of the verdict entry it remembers; 0 for none.
    filter: [u32; WITNESS_FILTER_WAYS],
}

impl PartialEq for WitnessLog {
    /// Two logs are equal when their entries are; the filter is a cache, and a log emptied by
    /// [`clear`](WitnessLog::clear) equals one that never recorded.
    fn eq(&self, other: &WitnessLog) -> bool {
        self.datums() == other.datums() && self.verdicts() == other.verdicts()
    }
}

impl Eq for WitnessLog {}

impl WitnessLog {
    /// An empty log, allocating nothing.
    pub const fn new() -> WitnessLog {
        WitnessLog { entries: None }
    }

    /// The entries, allocated at the first record.
    fn entries_mut(&mut self) -> &mut WitnessEntries {
        self.entries.get_or_insert_with(|| {
            Box::new(WitnessEntries {
                datums: Vec::new(),
                verdicts: Vec::new(),
                filter: [0; WITNESS_FILTER_WAYS],
            })
        })
    }

    /// Number of entries, datums and verdicts.
    pub fn len(&self) -> usize {
        self.datums().len() + self.verdicts().len()
    }

    /// Whether the log is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The datum entries in recording order.
    pub fn datums(&self) -> &[WitnessEntry] {
        self.entries.as_ref().map_or(&[], |e| e.datums.as_slice())
    }

    /// The verdict entries in recording order.
    pub fn verdicts(&self) -> &[VerdictEntry] {
        self.entries.as_ref().map_or(&[], |e| e.verdicts.as_slice())
    }

    /// Records a candidate's datum (D.3). May allocate.
    pub fn record_datum(&mut self, entry: WitnessEntry) {
        self.entries_mut().datums.push(entry);
    }

    /// Records an authority verdict (D.3) unless the filter shows it recorded already; answers
    /// whether it was recorded. May allocate.
    pub fn record_verdict(&mut self, entry: VerdictEntry) -> bool {
        let way = Self::way(&entry);
        let entries = self.entries_mut();
        let remembered = entries.filter[way] as usize;
        if remembered > 0 && entries.verdicts.get(remembered - 1) == Some(&entry) {
            return false;
        }
        entries.verdicts.push(entry);
        entries.filter[way] = u32::try_from(entries.verdicts.len()).unwrap_or(0);
        true
    }

    /// The filter's way of `entry`.
    fn way(entry: &VerdictEntry) -> usize {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        entry.hash(&mut hasher);
        (hasher.finish() % WITNESS_FILTER_WAYS as u64) as usize
    }

    /// Empties the log (an establishment, a discard) without allocating; the box stays for the
    /// record's next execution.
    pub fn clear(&mut self) {
        if let Some(entries) = &mut self.entries {
            entries.datums.clear();
            entries.verdicts.clear();
            entries.filter = [0; WITNESS_FILTER_WAYS];
        }
    }

    /// Visits every oop the entries hold (ADR-020 M): the datums' locations, the datums that are
    /// oops, the verdict entries' subjects.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let Some(entries) = &mut self.entries else {
            return;
        };
        for entry in &mut entries.datums {
            entry.location.trace(visitor);
            if entry.reference {
                let mut datum = Oop::from_raw(entry.datum);
                if datum.is_reference() {
                    visitor(&mut datum);
                    entry.datum = datum.raw();
                }
            }
        }
        for entry in &mut entries.verdicts {
            entry.trace(visitor);
        }
    }
}

/// Visits the reference words of `words` in place (ADR-020 M): a frozen form's oops are atomic
/// words that only the collector writes, during the world stop.
fn trace_words(words: &[std::sync::atomic::AtomicU64], visitor: &mut dyn FnMut(&mut Oop)) {
    for word in words {
        let mut oop = Oop::from_raw(word.load(Ordering::Relaxed));
        if oop.is_reference() {
            visitor(&mut oop);
            word.store(oop.raw(), Ordering::Relaxed);
        }
    }
}

/// The parent's redo buffer frozen into its family at admission (ADR-020 C.1–C.2; the P of a
/// member's entry state): read by the members without a lock while the parent waits in the
/// operation's join, given back when the operation ends (C.6). Its oops are atomic words that
/// only the collector writes, during the world stop (M), so the members read it through `&self`.
/// **Slice M6.0 declares it empty**; WS-T4.1 builds the freeze, the index the members' reads
/// consult (C.3 step 3) and the thaw, and owns the representation of everything but the oops.
#[derive(Debug, Default)]
pub struct FrozenRedo {
    /// The oops of the frozen entries — each location's object and each pointer value — as
    /// atomic words (M).
    oops: Box<[std::sync::atomic::AtomicU64]>,
}

impl FrozenRedo {
    /// An empty frozen buffer (a parent that buffered no shared write).
    pub fn new() -> FrozenRedo {
        FrozenRedo::default()
    }

    /// Whether nothing is frozen.
    pub fn is_empty(&self) -> bool {
        self.oops.is_empty()
    }

    /// Relocates the frozen oops in place (ADR-020 M; the world is stopped).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        trace_words(&self.oops, visitor);
    }
}

/// The parent's read set frozen into its family at admission (ADR-020 C.1–C.2; R_P): every
/// member's extension revalidates it, and a failure dooms the transaction (C.4, E.3); it joins
/// the parent's read set again at the fold (C.6). Its oops are atomic words that only the
/// collector writes (M). **Slice M6.0 declares it empty**; WS-T4.1 builds it.
#[derive(Debug, Default)]
pub struct FrozenReads {
    /// The oops of the frozen entries — the storages and bindings whose orecs they name — as
    /// atomic words (M); a stripe's entry holds none.
    oops: Box<[std::sync::atomic::AtomicU64]>,
}

impl FrozenReads {
    /// An empty frozen read set.
    pub fn new() -> FrozenReads {
        FrozenReads::default()
    }

    /// Whether nothing is frozen.
    pub fn is_empty(&self) -> bool {
        self.oops.is_empty()
    }

    /// Relocates the frozen oops in place (ADR-020 M; the world is stopped).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        trace_words(&self.oops, visitor);
    }
}

/// A family's delta D and retained reads R_est (ADR-020 C.1–C.2, C.6, D.4): the folded redo
/// buffers of the members established so far, newest wins in logical order, and their read sets
/// deduplicated by orec and version — written only by the operation's owner at an establishment,
/// read only by the head (C.3 step 2), under the family's delta lock (a leaf lock). Declared by
/// slice M6.0 (`mt_process::family::TxFamily` holds one); WS-T4.1 builds the fold into it and
/// the head's reads through it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// The established members' shared writes, folded in logical order.
    pub redo: RedoBuffer,
    /// The established members' shared reads (R_est), every outcome's: a failed or cancelled
    /// member's reads are its failure witness (F.1).
    pub reads: ReadSet,
}

impl Delta {
    /// An empty delta (no position established yet).
    pub const fn new() -> Delta {
        Delta {
            redo: RedoBuffer::new(),
            reads: ReadSet::new(),
        }
    }

    /// Whether nothing is established in it.
    pub fn is_empty(&self) -> bool {
        self.redo.is_empty() && self.reads.is_empty()
    }

    /// Visits every oop the delta holds (ADR-020 M; under its lock, which no stopped worker holds).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.redo.trace(visitor);
        self.reads.trace(visitor);
    }
}

/// The family view a member's shared reads consult after its own redo buffer (ADR-020 C.3), in
/// order: the established predecessors' delta D — a head's alone, read under the family's delta
/// lock, stable while the head runs —, the frozen parent view's redo P, and, when the parent is
/// itself a member, the parent's own chain behind it (H.6); the base at the member's `rv` comes
/// last. A candidate (M6b) skips D and records every read answered by the frozen view or the base
/// in its witness log. Borrowed for one access, as [`Tx`] is ([`Tx::with_view`]). Declared by
/// slice M6.0; WS-T4.1 builds the read path through it.
#[derive(Clone, Copy, Debug)]
pub struct ViewRef<'a> {
    /// D under the family's delta lock — a head's view; `None` for a candidate.
    pub delta: Option<&'a std::sync::Mutex<Delta>>,
    /// The frozen parent view's redo P, then the parent's chain when the parent is a member,
    /// innermost first.
    pub frozen: &'a [&'a FrozenRedo],
}

/// The revalidation of an extension over several read sets (ADR-020 C.4, C.5): whether every
/// entry of every set still holds its recorded version — a member's own reads, the frozen parent
/// read set and its chain, and for a head the family's retained reads. A member's own failure
/// re-executes it (E.1); a failure in R_P, the chain or R_est dooms the transaction (E.3).
/// Declared by slice M6.0 over the read sets' entries (D.3 step 4's check, one SeqCst load per
/// entry); WS-T4.1 calls it from the members' and the family's extensions.
pub fn revalidate<'r>(
    tables: &SharedTables,
    heap: &SharedHeap,
    sets: impl IntoIterator<Item = &'r [ReadEntry]>,
) -> bool {
    sets.into_iter()
        .all(|set| set.iter().all(|entry| entry.holds(tables, heap)))
}

/// D.2's item 2 (ADR-020; §16.7.6): whether a candidate's witness holds against its actual entry
/// state — for every datum entry `(L, datum)`, the family's delta holds no value for `L` or holds
/// exactly `datum`, compared by the exact word (§16.7.6's observational agreement: equal values
/// held as different oops compare unequal, a conservative invalidation). A head holds no datum.
/// Declared by slice M6.0; **the body is WS-T4.2's** (M6b's candidates).
pub fn witness_holds(heap: &SharedHeap, witness: &WitnessLog, delta: &Delta) -> bool {
    let _ = (heap, witness, delta);
    unimplemented!("tm::witness_holds: the datum validation is WS-T4.2's (ADR-020 D.2, D.3)")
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

    /// The ticks of one writing commit under the [`DefaultClock`] (D.8): 1 under [`Tick`], 0
    /// under [`NoTick`] (the feature `commit-no-tick`), for the assertions of the default path.
    fn ticks() -> u64 {
        u64::from(<DefaultClock as CommitClock>::TICKS)
    }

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
            unit: None,
            hash: 0,
            locked: 0,
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), int(9)], "the storage and the value");
        assert_eq!(entry.unit(), None, "a pointer-valued location");
        let mut binding = Location::Binding { binding: int(4) };
        assert_eq!(
            (binding.object(), binding.unit()),
            (int(4), global_binding::VALUE)
        );
        let mut traced = Vec::new();
        binding.trace(&mut |o| traced.push(*o));
        assert_eq!(traced, [int(4)], "a binding location holds the binding");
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
        // write touches no orec and later reads answer it; a slot is read under its stripe and
        // recorded, and its write buffered (WS-T2.2).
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
        assert_eq!(
            tx.read(&tables, &heap, slot),
            Ok(int(3)),
            "under its stripe"
        );
        assert_eq!(tx.reads.len(), 2, "a stripe's entry");
        assert_eq!(tx.write(&heap, slot, int(1)), Ok(()), "buffered");
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(1)), "own redo");
        assert_eq!(
            heap.slot(s, so::SIZE),
            int(3),
            "nothing published before the commit"
        );
        let outside = Location::Slot {
            object: s,
            slot: heap.len(s),
        };
        assert_eq!(
            tx.write(&heap, outside, int(1)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            tx.read(&tables, &heap, outside),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 3)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            a.reads.counts(),
            ReadCounts {
                cells: 1,
                bindings: 0,
                stripes: 1
            }
        );
        assert_eq!(a.redo.counts(), RedoCounts { cells: 1, slots: 1 });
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
    /// transaction of its own, so `a + c = 0` holds before and after, under the commit clock `C`.
    fn conflicting_commit<C: CommitClock>(tables: &SharedTables, heap: &SharedHeap, s: Oop) -> u64 {
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write(heap, cell(s, 0), int(1)).unwrap();
        tx.write(heap, cell(s, 1), int(-1)).unwrap();
        match tx.commit_with::<C>(tables, heap) {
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
        // within rv in the third window and let the attempt accept a = 1 beside c = 0. Under both
        // commit clocks (D.8): without the tick the commit reads the clock after its write-back,
        // which follows the sample, so it releases above rv all the same.
        let _clock = shared::clock_lock();
        extension_windows::<Tick>();
        extension_windows::<NoTick>();
    }

    /// The three windows of [`extension_samples_before_revalidating`], every commit under `C`.
    fn extension_windows<C: CommitClock>() {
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
                    wv = Some(conflicting_commit::<C>(&tables, &heap, s));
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
                        "{}: rv was sampled before the commit's tick or clock read: {} < {wv}",
                        C::NAME,
                        tx.rv
                    );
                    // Its view stays the state before the commit, so it cannot go on with it:
                    // the next read of a location the commit wrote retries...
                    assert_eq!(tx.read(&tables, &heap, cell(s, 0)), RETRY_READ);
                    // ...and so does a commit that would publish a + c.
                    tx.write(&heap, cell(s, 2), int(0)).unwrap();
                    assert_eq!(
                        tx.commit_with::<C>(&tables, &heap),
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
        assert_eq!(
            wv,
            clock + 1,
            "wv := GVC.fetch_add(1) + 1, or GVC + 1 without the tick"
        );
        assert_eq!(
            read_version(),
            clock + ticks(),
            "one tick under Tick, none under NoTick"
        );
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
    fn both_commit_clocks_release_above_every_old_version_and_only_tick_ticks() {
        // ADR-019 D.8: a writing commit releases every orec at max(wv, v + 1) under either clock.
        // `Tick` takes wv := GVC.fetch_add(1) + 1 after locking, so the clock moves with every
        // writing commit, a failed one included; `NoTick` reads the clock after the write-back,
        // wv := GVC + 1, and leaves it where it was, so a later attempt that reads what the commit
        // wrote meets a version above its rv and extends through the lazy clock (D.3), which
        // raises the clock to that version. `DefaultClock` is `Tick` unless the feature
        // `commit-no-tick` is on.
        assert_eq!(
            <DefaultClock as CommitClock>::TICKS,
            !cfg!(feature = "commit-no-tick")
        );
        let _clock = shared::clock_lock();
        commit_clock_case::<Tick>();
        commit_clock_case::<NoTick>();
    }

    /// [`both_commit_clocks_release_above_every_old_version_and_only_tick_ticks`] under `C`.
    fn commit_clock_case<C: CommitClock>() {
        let name = C::NAME;
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        // Cell 2 is far ahead of the clock (ordinary writes, or versions an image restored).
        let clock = read_version();
        set_orec(&heap, s, 2, Orec::Unlocked(clock + 100));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        for i in 0..3 {
            tx.write(&heap, cell(s, i), int(i as i64 + 1)).unwrap();
        }
        let wv = match tx.commit_with::<C>(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(
            wv,
            clock + 1,
            "{name}: the tick, or the clock read after the write-back"
        );
        assert_eq!(
            read_version(),
            clock + u64::from(C::TICKS),
            "{name}: only Tick ticks"
        );
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(wv), "{name}");
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(wv), "{name}");
        assert_eq!(
            orec(&heap, s, 2),
            Orec::Unlocked(clock + 101),
            "{name}: max(wv, v + 1) = v + 1 for a cell ahead of the clock"
        );
        // A later attempt reads what the commit wrote.
        let mut b = Record::new(2);
        let rv = b.rv;
        let mut tx = b.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(1)), "{name}");
        if C::TICKS {
            assert_eq!(
                *tx.rv, rv,
                "{name}: the version lies within rv, no extension"
            );
        } else {
            assert_eq!(*tx.rv, wv, "{name}: the extension raised rv to the version");
            assert_eq!(
                read_version(),
                wv,
                "{name}: and the clock with it (the lazy clock)"
            );
        }
        // A commit whose validation fails: only Tick's step 2 moved the clock.
        let mut c = Record::new(3);
        let mut tx = c.tx();
        tx.read(&tables, &heap, cell(s, 1)).unwrap();
        shared::write_cell(&heap, s, 1, int(9)).unwrap();
        tx.write(&heap, cell(s, 0), int(5)).unwrap();
        let before = read_version();
        assert_eq!(
            tx.commit_with::<C>(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed)),
            "{name}"
        );
        assert_eq!(read_version(), before + u64::from(C::TICKS), "{name}");
        assert_eq!(value(&heap, s, 0), int(1), "{name}: nothing written");
        assert!(
            matches!(orec(&heap, s, 0), Orec::Unlocked(_)),
            "{name}: released"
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
        assert_eq!(
            read_version(),
            clock + ticks(),
            "Tick's tick of step 2 happened (NoTick has none)"
        );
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
        // a binding's inline OREC, a stripe of the session's table), as WS-T2.1 built them ahead
        // of WS-T2.2, which records them.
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
    /// A `var` binding of layout version 7 — KEY, VALUE, OREC `Unlocked(0)` — holding `value`,
    /// in region 0 and rooted in `roots`.
    fn binding(heap: &mut Heap, roots: &mut RootSet, value: Oop) -> Oop {
        let req = AllocRequest::pointers(ClassIndex::new(1).unwrap(), global_binding::SLOT_COUNT)
            .with_tag(Tag(mt_core::layout::IMAGE_SHARED_TAG));
        let b = heap.alloc(WorkerId(0), roots, req).unwrap();
        heap.set_slot(b, global_binding::KEY, int(0));
        heap.set_slot(b, global_binding::VALUE, value);
        heap.set_slot(b, global_binding::OREC, Orec::Unlocked(0).to_oop());
        roots.push(b);
        b
    }

    /// A region-0 object of `len` pointer slots holding 0, or of `len` bytes or words, rooted.
    fn shared_object(heap: &mut Heap, roots: &mut RootSet, format: Format, len: usize) -> Oop {
        let req = AllocRequest::new(ClassIndex::new(1).unwrap(), format, len)
            .with_tag(Tag(mt_core::layout::IMAGE_SHARED_TAG));
        let o = heap.alloc(WorkerId(0), roots, req).unwrap();
        if format == Format::Pointers {
            for i in 0..len {
                heap.set_slot(o, i, int(0));
            }
        }
        roots.push(o);
        o
    }

    fn stripe_orec(tables: &SharedTables, heap: &SharedHeap, object: Oop, unit: usize) -> Orec {
        let stripes = tables.stripes();
        let index = stripes.index_of(heap.ident_hash(object), unit);
        Orec::from_word(stripes.orec(index).load(Ordering::SeqCst)).unwrap()
    }

    fn binding_orec(heap: &SharedHeap, binding: Oop) -> Orec {
        Orec::from_oop(heap.slot_seqcst(binding, global_binding::OREC)).unwrap()
    }

    #[test]
    fn bindings_and_slots_are_read_in_the_view_buffered_and_committed_under_their_orecs() {
        // ADR-019 D.1, D.3–D.5, D.7 (WS-T2.2): a `var` binding's VALUE under its own OREC and a
        // region-0 slot under its stripe are read with read-set entries — a binding's holding the
        // binding, a stripe's its index and no oop —, written into the redo buffer without touching
        // an orec, and published by the commit, which releases both at `max(wv, v + 1)`; the
        // ordinary protocol then reads them whole and writes without ticking the clock.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(10));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 4);
        let at = Location::Binding { binding: b };
        let slot = Location::Slot { object: o, slot: 2 };
        let stripe = tables.stripes().index_of(heap.ident_hash(o), 2) as u32;
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, at), Ok(int(10)));
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(0)));
        assert_eq!(
            tx.reads.entries(),
            [
                ReadEntry::Binding {
                    binding: b,
                    version: 0
                },
                ReadEntry::Stripe { stripe, version: 0 }
            ]
        );
        tx.write(&heap, at, int(11)).unwrap();
        tx.write(&heap, slot, int(12)).unwrap();
        assert_eq!(tx.read(&tables, &heap, at), Ok(int(11)), "own redo");
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(12)), "own redo");
        assert_eq!(tx.redo.counts(), RedoCounts { cells: 0, slots: 2 });
        assert_eq!(heap.slot(b, global_binding::VALUE), int(10), "unpublished");
        assert_eq!(heap.slot(o, 2), int(0), "unpublished");
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(0), "no orec touched");
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(0));
        let clock = read_version();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            wv,
            clock + 1,
            "one tick, or the clock read after the write-back"
        );
        assert_eq!(heap.slot(b, global_binding::VALUE), int(11));
        assert_eq!(heap.slot(o, 2), int(12));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(wv));
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(wv));
        assert!(a.reads.is_empty() && a.redo.is_empty());
        // The ordinary protocol (D.2): one linearizable event each, no tick.
        assert_eq!(shared::plain_read(&tables, &heap, at), Ok(int(11)));
        assert_eq!(shared::plain_write(&tables, &heap, slot, int(13)), Ok(()));
        assert_eq!(shared::plain_read(&tables, &heap, slot), Ok(int(13)));
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(wv + 1));
        assert_eq!(shared::plain_write(&tables, &heap, at, int(14)), Ok(()));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(wv + 1));
        assert_eq!(
            read_version(),
            clock + ticks(),
            "ordinary writes never tick the clock"
        );
        // Bounds: a binding without its OREC slot, a slot past the object's end.
        let short = shared_object(&mut heap, &mut roots, Format::Pointers, 2);
        let mut a = Record::new(2);
        let mut tx = a.tx();
        for location in [
            Location::Binding { binding: short },
            Location::Slot { object: o, slot: 4 },
        ] {
            assert_eq!(
                tx.read(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                tx.write(&heap, location, int(1)),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                shared::plain_read(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
        }
    }

    #[test]
    fn locations_that_share_a_stripe_are_locked_once_and_a_colliding_write_is_a_false_conflict() {
        // D.1, D.5 (WS-T2.2): two locations of one stripe — slots 0 and 16 of one object in a
        // table of 16 stripes — are one orec: the commit locks it once, validates the read of one
        // against the version the lock remembered and releases it once above both. A write of
        // the other location between an attempt's read and its commit fails the validation: a
        // false conflict, which §16.7.1 permits, never a lost update.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        assert!(
            tables
                .set_stripes(crate::orecs::StripeTable::new(16).unwrap())
                .is_ok()
        );
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 32);
        let hash = heap.ident_hash(o);
        assert_eq!(
            tables.stripes().index_of(hash, 0),
            tables.stripes().index_of(hash, 16),
            "one stripe"
        );
        let (x, y) = (
            Location::Slot { object: o, slot: 0 },
            Location::Slot {
                object: o,
                slot: 16,
            },
        );
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(0)));
        tx.write(&heap, y, int(5)).unwrap();
        tx.write(&heap, x, int(6)).unwrap();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!((heap.slot(o, 0), heap.slot(o, 16)), (int(6), int(5)));
        assert_eq!(stripe_orec(&tables, &heap, o, 0), Orec::Unlocked(wv));
        // The collision: the attempt reads x and writes slot 1, another stripe; an ordinary
        // write of y meanwhile changes x's stripe, so the commit's validation fails.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(6)));
        let z = Location::Slot { object: o, slot: 1 };
        tx.write(&heap, z, int(7)).unwrap();
        shared::plain_write(&tables, &heap, y, int(8)).unwrap();
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(heap.slot(o, 1), int(0), "the attempt published nothing");
        assert_eq!(heap.slot(o, 16), int(8), "the other write stands");
        assert!(matches!(
            stripe_orec(&tables, &heap, o, 1),
            Orec::Unlocked(_)
        ));
    }

    #[test]
    fn a_unit_write_reads_the_unit_and_the_commit_publishes_it_whole() {
        // D.1, D.4–D.5 (WS-T2.2): byte and word objects stripe by their 64-bit units. A byte
        // write inside an attempt reads its unit in the attempt's view and buffers the unit
        // whole; an ordinary write of another byte of the unit before the commit fails the
        // commit's validation, so the write-back loses no byte; the retry publishes both bytes,
        // a word object's word too, and a byte object's bytes past its end stay zero.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let bytes = shared_object(&mut heap, &mut roots, Format::Bytes, 11);
        let words = shared_object(&mut heap, &mut roots, Format::Words, 2);
        let nine = Location::byte_unit(bytes, 9);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.write_unit(&tables, &heap, nine, 0xFF << 8, 0xAB << 8)
            .unwrap();
        assert_eq!(tx.reads.counts().stripes, 1, "the unit read first");
        assert_eq!(tx.redo.counts().slots, 1);
        assert_eq!(
            tx.read_unit(&tables, &heap, Location::byte_unit(bytes, 8)),
            Ok(0xAB << 8),
            "own redo, the unit of bytes 8 to 10"
        );
        assert_eq!(heap.byte(bytes, 9), 0, "unpublished");
        assert_eq!(
            shared::plain_write_unit(
                &tables,
                &heap,
                Location::byte_unit(bytes, 10),
                0xFF << 16,
                0xCD << 16
            ),
            Ok(())
        );
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!((heap.byte(bytes, 9), heap.byte(bytes, 10)), (0, 0xCD));
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write_unit(&tables, &heap, nine, 0xFF << 8, 0xAB << 8)
            .unwrap();
        tx.write_unit(
            &tables,
            &heap,
            Location::Slot {
                object: words,
                slot: 1,
            },
            u64::MAX,
            0xFEED,
        )
        .unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        assert_eq!((heap.byte(bytes, 9), heap.byte(bytes, 10)), (0xAB, 0xCD));
        assert_eq!(heap.word(words, 1), 0xFEED);
        assert_eq!(
            heap.unit_seqcst(bytes, 1) >> 24,
            0,
            "the bytes past the end stay zero"
        );
        assert_eq!(
            shared::plain_read_unit(&tables, &heap, Location::byte_unit(bytes, 10)),
            Ok(0xCD_AB00)
        );
        // Bounds: unit 2 of eleven bytes, a unit of a pointer object.
        let pointers = shared_object(&mut heap, &mut roots, Format::Pointers, 1);
        let mut c = Record::new(3);
        let mut tx = c.tx();
        for location in [
            Location::Slot {
                object: bytes,
                slot: 2,
            },
            Location::Slot {
                object: pointers,
                slot: 0,
            },
        ] {
            assert_eq!(
                tx.read_unit(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                shared::plain_write_unit(&tables, &heap, location, 1, 1),
                Err(ModeFault::Cell(CellError::Bounds))
            );
        }
    }

    #[test]
    fn a_binding_read_past_rv_extends_unless_a_stripe_it_read_changed() {
        // D.3 step 4 over the new kinds of entry: an ordinary write carries a binding past the
        // attempt's rv; the read extends when every entry still holds and retries when a stripe
        // it recorded changed.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 2);
        let (at, slot) = (
            Location::Binding { binding: b },
            Location::Slot { object: o, slot: 0 },
        );
        for stale in [false, true] {
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert!(tx.read(&tables, &heap, slot).is_ok());
            shared::plain_write(&tables, &heap, at, int(2)).unwrap();
            if stale {
                shared::plain_write(&tables, &heap, slot, int(3)).unwrap();
                assert_eq!(tx.read(&tables, &heap, at), RETRY_READ);
            } else {
                assert_eq!(tx.read(&tables, &heap, at), Ok(int(2)));
                assert_eq!(
                    *tx.rv,
                    binding_orec(&heap, b).version().unwrap(),
                    "rv := the binding's version"
                );
            }
        }
    }

    #[test]
    fn a_prepared_commit_over_bindings_stripes_and_units_allocates_nothing() {
        // D.6: the interpreter's boundary frame commits inside an allocation-free zone of its own;
        // once `prepare_commit` has reached the stripe table and reserved the scratch, a commit
        // that locks a binding, stripes and a unit allocates nothing (the debug allocator panics
        // on any allocation inside the zone).
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 20);
        let bytes = shared_object(&mut heap, &mut roots, Format::Bytes, 3);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.read(&tables, &heap, Location::Binding { binding: b })
            .unwrap();
        tx.write(&heap, Location::Binding { binding: b }, int(2))
            .unwrap();
        for i in 0..20 {
            tx.write(&heap, Location::Slot { object: o, slot: i }, int(i as i64))
                .unwrap();
        }
        tx.write_unit(
            &tables,
            &heap,
            Location::byte_unit(bytes, 1),
            0xFF00,
            0x4200,
        )
        .unwrap();
        tx.prepare_commit(&tables);
        let committed = {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            tx.commit(&tables, &heap)
        };
        assert!(matches!(committed, Ok(Committed::Written { .. })));
        assert_eq!(heap.slot(b, global_binding::VALUE), int(2));
        assert_eq!(heap.slot(o, 19), int(19));
        assert_eq!(heap.byte(bytes, 1), 0x42);
    }
    #[test]
    fn a_commit_meeting_an_older_holders_stripe_or_binding_gives_way_and_releases_what_it_locked() {
        // B.9 and D.5 over the new orecs (WS-T2.2): a younger commit that meets an older
        // commit's hold of a stripe gives way and releases the binding it had locked unchanged;
        // a stripe or a binding's orec with a `Granted` state is a corrupt word (neither has
        // one), released likewise; and once nothing spoils it the same commit succeeds.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(2);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 1);
        let stripes = tables.stripes();
        let stripe = stripes.orec(stripes.index_of(heap.ident_hash(o), 0));
        let attempt = |age: u64| {
            let mut a = Record::new(age);
            let mut tx = a.tx();
            tx.write(&heap, Location::Binding { binding: b }, int(2))
                .unwrap();
            tx.write(&heap, Location::Slot { object: o, slot: 0 }, int(3))
                .unwrap();
            tx.commit(&tables, &heap)
        };
        stripe.store(Orec::TxLocked(3).to_word(), Ordering::SeqCst);
        assert_eq!(attempt(10), Err(ModeFault::Conflict(Conflict::OlderHolder)));
        assert_eq!(
            binding_orec(&heap, b),
            Orec::Unlocked(0),
            "released unchanged"
        );
        assert_eq!(
            Orec::from_word(stripe.load(Ordering::SeqCst)),
            Some(Orec::TxLocked(3)),
            "the holder's lock stays"
        );
        stripe.store(Orec::Granted(1).to_word(), Ordering::SeqCst);
        assert_eq!(attempt(11), Err(ModeFault::Cell(CellError::Corrupt)));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(0));
        stripe.store(Orec::Unlocked(0).to_word(), Ordering::SeqCst);
        heap.set_slot(b, global_binding::OREC, Orec::Granted(1).to_oop());
        assert_eq!(attempt(12), Err(ModeFault::Cell(CellError::Corrupt)));
        heap.set_slot(b, global_binding::OREC, Orec::Unlocked(0).to_oop());
        assert_eq!(
            (heap.slot(b, global_binding::VALUE), heap.slot(o, 0)),
            (int(1), int(0)),
            "nothing written"
        );
        assert!(matches!(attempt(13), Ok(Committed::Written { .. })));
        assert_eq!(
            (heap.slot(b, global_binding::VALUE), heap.slot(o, 0)),
            (int(2), int(3))
        );
    }

    #[test]
    fn the_witness_log_keeps_each_verdict_once_and_traces_its_oops() {
        // ADR-020 D.3 (slice M6.0): a verdict entry recorded again is dropped while the filter
        // remembers it — a negative verdict is an entry like a positive one —; datums are kept in
        // order; a trace visits the datums' locations, the datums that are oops (never a unit's
        // look-alike word) and the verdicts' subjects; a cleared log forgets.
        let mut log = WitnessLog::new();
        assert!(log.is_empty() && log.verdicts().is_empty() && log.datums().is_empty());
        // A log that never recorded is one null word in every attempt record.
        assert_eq!(std::mem::size_of::<WitnessLog>(), 8);
        let read = VerdictEntry {
            subject: VerdictSubject::Tag(Tag(40)),
            op: VerdictOp::Read,
            verdict: VerdictOutcome::Admitted,
            decider: Decider::Own,
        };
        let denied = VerdictEntry {
            subject: VerdictSubject::Slots {
                object: int(7),
                first: 2,
                len: 1,
            },
            op: VerdictOp::Write,
            verdict: VerdictOutcome::Fault(crate::AccessFault::Suspended),
            decider: Decider::External,
        };
        assert!(log.record_verdict(read));
        assert!(!log.record_verdict(read), "a duplicate is dropped");
        assert!(
            log.record_verdict(denied),
            "a negative verdict is an entry too"
        );
        assert!(!log.record_verdict(denied));
        assert_eq!(log.verdicts(), [read, denied]);
        let reference = Oop::from_raw(0x1000);
        log.record_datum(WitnessEntry {
            location: cell(int(3), 1),
            datum: reference.raw(),
            reference: true,
        });
        log.record_datum(WitnessEntry {
            location: Location::byte_unit(int(4), 9),
            datum: 0x1000,
            reference: false,
        });
        assert_eq!(log.len(), 4);
        let mut seen = Vec::new();
        log.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), reference, int(4), int(7)]);
        let copy = log.clone();
        assert_eq!(copy, log);
        log.clear();
        assert!(log.is_empty());
        assert_eq!(log, WitnessLog::new(), "an emptied log equals a new one");
        assert!(log.record_verdict(read), "a cleared filter forgets");
        assert_ne!(log, copy);
    }

    #[test]
    fn the_closed_child_vocabulary_starts_empty_and_revalidates_read_sets() {
        // ADR-020 A.3, C.4 (slice M6.0): the frozen forms and the delta start empty and trace
        // nothing; a doom is a conflict of its own; a decided verdict keeps its verdict; a mark is
        // the redo buffer's length (B.2); and the revalidation over several read sets — a member's
        // own and its frozen parent's — holds while every entry carries its version and fails on
        // the first that does not.
        assert!(FrozenRedo::new().is_empty() && FrozenReads::new().is_empty());
        FrozenRedo::new().trace(&mut |_| panic!("nothing frozen"));
        FrozenReads::new().trace(&mut |_| panic!("nothing frozen"));
        let mut delta = Delta::new();
        assert!(delta.is_empty());
        delta.trace(&mut |_| panic!("nothing established"));
        assert_ne!(Conflict::Doomed, Conflict::ValidationFailed);
        assert!(
            Conflict::Doomed
                .describe()
                .contains("lost its justification")
        );
        let position = Decider::Position {
            scope: mt_core::ScopeIdx::new(1, 2),
            position: 3,
        };
        assert_eq!(Decided::new(Ok::<(), ()>(()), position).verdict, Ok(()));
        let mut heap = heap_with(1);
        let tables = SharedTables::new();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut own = Record::new(1);
        let mut parent = Record::new(2);
        own.tx().read(&tables, &heap, cell(s, 0)).unwrap();
        parent.tx().read(&tables, &heap, cell(s, 1)).unwrap();
        assert!(revalidate(
            &tables,
            &heap,
            [own.reads.entries(), parent.reads.entries()]
        ));
        shared::write_cell(&heap, s, 1, int(9)).unwrap();
        assert!(!revalidate(
            &tables,
            &heap,
            [own.reads.entries(), parent.reads.entries()]
        ));
        assert!(revalidate(&tables, &heap, [own.reads.entries()]));
        assert!(revalidate(
            &tables,
            &heap,
            std::iter::empty::<&[ReadEntry]>()
        ));
        assert_eq!(own.redo.mark(), 0);
        own.tx().write(&heap, cell(s, 0), int(4)).unwrap();
        assert_eq!(own.redo.mark(), 1);
    }
}
