//! Worker-local batches of reserved subdivision records (ADR-021 E.4 (f), slice WS-A11.5; ADR-018
//! A9.6, D.2, G.3; ADR-002's amendment "the tables' storage: worker-local batches").
//!
//! A structured child's first allocation under its default allocation lease creates the lease's
//! fresh subdivision (ADR-018 A9.1). Before this slice that creation took the authority tables'
//! global write lock — one acquisition per allocating child, which 15 workers queued for (the
//! `subdivisions` row of `sched_costs`: allocating callbacks at 69.5 % of compute-only callbacks'
//! speed-up). A **batch** moves the lock off that path: a worker's interpreter holds one
//! [`SubdivisionBatch`] — `n` consecutive tags reserved from the tag budget, each with a slot for
//! its record —, taken from the tables under one write lock when it runs dry
//! ([`AuthorityTables::open_batch`]); a child's first allocation takes the next slot without any
//! lock ([`SubdivisionBatch::take`]): the record is written into the slot, published by the slot's
//! state word, and the tables find it there by its tag.
//!
//! **What the tables see.** The batches are registered in the tables (ordered by their first tag),
//! so [`AuthorityTables::subdivision`] answers a slot's record as it answers one of its map; a
//! record that would change — its holder becomes an invoker (its subdivision a parent), issues
//! temporary footprints, a subdivision is registered beneath it, a range grant counts on it, or it
//! escaped and its holder is forgotten — first moves into the tables' maps under the write lock
//! (*promotion*, [`AuthorityTables::promote_default`]), so a slot's record never changes once
//! published. Its default lease's state lives in the slot's state word: `live` until its holder
//! settles (cleared under the read lock, as before), `escaped` once the boundary engine admits an
//! object of it for a target above it (under the read lock, as before).
//!
//! **Retirement.** A slot retires with its holder's retirement batch, under the read lock when the
//! record never escaped (its state word keeps the retired tag's kind bits, so no verdict changes),
//! promoted when it did; and with its region or its parent when those retire first (the batches'
//! slots are scanned then: they are few — the slots in flight, the forgotten ones awaiting their
//! batch and the unused rest of each worker's batch). A closed batch whose every slot has retired,
//! been promoted or stayed unused leaves the tables, its retired tags' kind bits moving into the
//! tables' bits ([`AuthorityTables::open_batch`]).
//!
//! **No retained alias gains authority** (ADR-002): a slot's tag is fresh — reserved above every
//! tag issued before, handed to one holder, never reused, retired or not —, so no object carries it
//! before its holder's first allocation.
//!
//! **The tag budget stays exact** (ADR-021 E.4 h): the tags issued are the records created, in the
//! maps or in slots; the tags a batch holds and has not used are counted apart
//! ([`crate::TagBudget::reserved`]) and are not available to new credits or creations, so the
//! budget's horizon is shorter by at most the workers' batches' unused tags; a child's credit is
//! spent when it takes a slot, so `credits` answers as before.

use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use mt_core::Pid;

use crate::tables::{RegionId, RetiredKind, Subdivision, SubdivisionId, SubdivisionKind};

/// How many tags a worker's batch reserves at a time (ADR-021 E.4 (f): chosen by measurement,
/// slice WS-A11.5 — `sched_costs --only subdivisions` with 16, 64 and 256; the notes of ADR-021).
pub const BATCH_TAGS: u32 = 64;

/// A slot's phase (the low two bits of its state word).
const PHASE: u16 = 0b11;
/// Not taken yet: no record, no object carries the tag.
const RESERVED: u16 = 0;
/// Taken: the record is published in the slot.
const ACTIVE: u16 = 1;
/// The record moved into the tables' maps; the slot no longer answers for it.
const PROMOTED: u16 = 2;
/// The record retired; the slot keeps the retired tag's kind bits.
const RETIRED: u16 = 3;
/// The default allocation lease lives (its holder has not settled).
const LIVE: u16 = 1 << 2;
/// The boundary engine admitted an object of the subdivision for a target above it.
const ESCAPED: u16 = 1 << 3;
/// Retired: the region was an actor's.
const ACTOR: u16 = 1 << 4;
/// Retired: the region was a managed discard.
const DISCARDED: u16 = 1 << 5;
/// Retired: the region was sealed.
const SEALED: u16 = 1 << 6;

/// One reserved subdivision record of a batch: the record, written once by the batch's worker
/// when a child takes the slot, and the state word (phase, the default lease's `live` and
/// `escaped`, a retired tag's kind bits).
#[derive(Debug, Default)]
pub(crate) struct BatchSlot {
    record: OnceLock<Subdivision>,
    state: AtomicU16,
}

/// What a promotion takes out of a slot: the record and its default lease's two flags.
#[derive(Debug)]
pub(crate) struct Promoted {
    pub(crate) record: Subdivision,
    pub(crate) live: bool,
    pub(crate) escaped: bool,
}

/// What retiring a forgotten holder's slot under the read lock found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlotRetirement {
    /// It retired.
    Retired,
    /// It escaped (or still lives): the write lock's phase decides.
    Kept,
    /// It is not active (promoted, retired, or never taken).
    Absent,
}

impl BatchSlot {
    fn phase(&self) -> u16 {
        self.state.load(Ordering::Acquire) & PHASE
    }

    /// The record while the slot answers for it (taken, neither promoted nor retired).
    pub(crate) fn record(&self) -> Option<&Subdivision> {
        if self.phase() == ACTIVE {
            self.record.get()
        } else {
            None
        }
    }

    /// The default lease's holder, while the slot answers for its record.
    pub(crate) fn holder(&self) -> Option<Pid> {
        match self.record()?.kind {
            SubdivisionKind::Default(pid) => Some(pid),
            _ => None,
        }
    }

    /// Whether the slot answers for its record and its default lease lives.
    pub(crate) fn is_live(&self) -> bool {
        self.state.load(Ordering::Acquire) & (PHASE | LIVE) == ACTIVE | LIVE
    }

    /// Whether the slot answers for its record and the record escaped.
    pub(crate) fn is_escaped(&self) -> bool {
        self.state.load(Ordering::Acquire) & (PHASE | ESCAPED) == ACTIVE | ESCAPED
    }

    /// Applies `f` to the state word while the slot is active; answers the state before, or
    /// `None` when the slot is not active (or `f` declines).
    fn update_active(&self, f: impl Fn(u16) -> Option<u16>) -> Option<u16> {
        self.state
            .try_update(Ordering::AcqRel, Ordering::Acquire, |state| {
                if state & PHASE == ACTIVE {
                    f(state)
                } else {
                    None
                }
            })
            .ok()
    }

    /// Ends the default lease (its holder settled; under the tables' read lock, allocation-free):
    /// `Some(true)` when a live one ended, `Some(false)` when it had ended, `None` when the slot no
    /// longer answers for its record (the tables' maps do).
    pub(crate) fn end(&self) -> Option<bool> {
        let state = self.state.load(Ordering::Acquire);
        if state & PHASE != ACTIVE {
            return None;
        }
        Some(
            self.update_active(|s| (s & LIVE != 0).then_some(s & !LIVE))
                .is_some(),
        )
    }

    /// Marks the record escaped (under the read lock); a no-op once the slot no longer answers
    /// for it.
    pub(crate) fn mark_escaped(&self) {
        let _ = self.update_active(|s| (s & ESCAPED == 0).then_some(s | ESCAPED));
    }

    /// Retires the record of a forgotten holder that never escaped (a retirement batch, under the
    /// read lock), its tag keeping `kind`.
    pub(crate) fn retire_unescaped(&self, kind: RetiredKind) -> SlotRetirement {
        let state = self.state.load(Ordering::Acquire);
        if state & PHASE != ACTIVE {
            return SlotRetirement::Absent;
        }
        match self.update_active(|s| (s & (LIVE | ESCAPED) == 0).then_some(retired(kind, false))) {
            Some(_) => SlotRetirement::Retired,
            None if self.phase() == ACTIVE => SlotRetirement::Kept,
            None => SlotRetirement::Absent,
        }
    }

    /// Retires the record whatever its flags (its region or its parent retired first; under the
    /// write lock): `true` when it was active.
    pub(crate) fn retire(&self, kind: RetiredKind, sealed: bool) -> bool {
        self.update_active(|_| Some(retired(kind, sealed))).is_some()
    }

    /// Moves the record out (under the write lock): the record and its flags, the slot promoted;
    /// `None` when the slot was not active.
    pub(crate) fn promote(&self) -> Option<Promoted> {
        let before = self.update_active(|_| Some(PROMOTED))?;
        let record = self.record.get()?.clone();
        Some(Promoted {
            record,
            live: before & LIVE != 0,
            escaped: before & ESCAPED != 0,
        })
    }

    /// The bits a retired slot's tag keeps: its region's kind and whether it was sealed; `None`
    /// for a slot that did not retire.
    pub(crate) fn retired_bits(&self) -> Option<(RetiredKind, bool)> {
        let state = self.state.load(Ordering::Acquire);
        if state & PHASE != RETIRED {
            return None;
        }
        let kind = if state & DISCARDED != 0 {
            RetiredKind::Discarded
        } else if state & ACTOR != 0 {
            RetiredKind::Actor
        } else {
            RetiredKind::Process
        };
        Some((kind, state & SEALED != 0))
    }

    /// Whether the slot is still active (counted among the live subdivisions).
    pub(crate) fn is_active(&self) -> bool {
        self.phase() == ACTIVE
    }

    /// Whether the slot was never taken.
    pub(crate) fn is_reserved(&self) -> bool {
        self.phase() == RESERVED
    }
}

/// The state word of a retired slot.
fn retired(kind: RetiredKind, sealed: bool) -> u16 {
    RETIRED
        | match kind {
            RetiredKind::Process => 0,
            RetiredKind::Actor => ACTOR,
            RetiredKind::Discarded => DISCARDED,
        }
        | if sealed { SEALED } else { 0 }
}

/// A worker's batch of reserved subdivision records (see the module documentation): `len`
/// consecutive tags from `first`, each with its slot. Its worker's interpreter holds it and alone
/// takes its slots ([`take`](Self::take)); the tables hold it too, so their readers find a taken
/// slot's record by its tag. The tags are the tables' (counted as reserved until taken); the two
/// counters the tables keep beside their lock — the tag credits admissions hold and the live
/// default allocation leases — are shared with the batch, which updates them without the lock.
#[derive(Debug)]
pub struct SubdivisionBatch {
    first: u32,
    len: AtomicU32,
    slots: Box<[BatchSlot]>,
    /// Slots taken so far (the worker's cursor; only the worker advances it).
    taken: AtomicU32,
    /// Slots taken and neither promoted nor retired.
    active: AtomicU32,
    /// Set when the worker replaced the batch (or the tables closed it at an image save): no slot
    /// is taken any more.
    closed: AtomicBool,
    credits: Arc<AtomicU32>,
    live_defaults: Arc<AtomicUsize>,
}

impl SubdivisionBatch {
    /// A batch of `slots` over the tags `first..first + slots.len()` (built by the tables under
    /// their write lock, [`AuthorityTables::open_batch`]).
    pub(crate) fn new(
        first: u32,
        slots: Box<[BatchSlot]>,
        credits: Arc<AtomicU32>,
        live_defaults: Arc<AtomicUsize>,
    ) -> SubdivisionBatch {
        let len = u32::try_from(slots.len()).expect("a batch holds fewer than 2^32 slots");
        SubdivisionBatch {
            first,
            len: AtomicU32::new(len),
            slots,
            taken: AtomicU32::new(0),
            active: AtomicU32::new(0),
            closed: AtomicBool::new(false),
            credits,
            live_defaults,
        }
    }

    /// `n` empty slots, allocated before the tables' write lock is taken.
    pub(crate) fn slots(n: u32) -> Box<[BatchSlot]> {
        (0..n).map(|_| BatchSlot::default()).collect()
    }

    /// The structured child `holder`'s first allocation under its default allocation lease takes
    /// the next slot (ADR-018 A9.1, G.3; ADR-021 E.4 (f)): its fresh subdivision, of kind
    /// `Default(holder)` under `parent` of `region`, is written into the slot and published, the
    /// live default leases counted, and — `credited`: the child's admission secured a tag credit
    /// (D.2) — the credit spent, all without the tables' lock. `None` when the batch is used up or
    /// closed. Only the batch's worker calls it.
    pub fn take(
        &self,
        holder: Pid,
        region: RegionId,
        parent: SubdivisionId,
        credited: bool,
    ) -> Option<SubdivisionId> {
        if self.closed.load(Ordering::Acquire) {
            return None;
        }
        let i = self.taken.load(Ordering::Relaxed);
        if i >= self.len.load(Ordering::Acquire) {
            return None;
        }
        let slot = &self.slots[i as usize];
        let record = Subdivision {
            region,
            parent: Some(parent),
            children: Vec::new(),
            kind: SubdivisionKind::Default(holder),
            range_grants: 0,
            valid: true,
            retired_children: 0,
        };
        if slot.record.set(record).is_err() {
            return None;
        }
        // Counted before the record is published: a reader that finds it live finds the count.
        self.live_defaults.fetch_add(1, Ordering::AcqRel);
        self.active.fetch_add(1, Ordering::AcqRel);
        slot.state.store(ACTIVE | LIVE, Ordering::Release);
        if credited {
            // The credit became the tag (D.2): it leaves the credits held.
            let _ = self
                .credits
                .try_update(Ordering::AcqRel, Ordering::Acquire, |c| {
                    Some(c.saturating_sub(1))
                });
        }
        self.taken.store(i + 1, Ordering::Release);
        Some(SubdivisionId(self.first + i))
    }

    /// The tags the batch has not handed out (and never will once it is closed).
    pub fn unused(&self) -> u32 {
        self.len
            .load(Ordering::Acquire)
            .saturating_sub(self.taken.load(Ordering::Acquire))
    }

    /// The first tag of the batch.
    pub fn first(&self) -> u32 {
        self.first
    }

    /// One past the batch's last tag.
    pub(crate) fn end(&self) -> u32 {
        self.first + self.len.load(Ordering::Acquire)
    }

    /// The slots taken so far.
    pub(crate) fn taken(&self) -> u32 {
        self.taken.load(Ordering::Acquire)
    }

    /// The slots that answer for a record.
    pub(crate) fn active(&self) -> u32 {
        self.active.load(Ordering::Acquire)
    }

    /// Discounts a slot that stopped answering for its record (promoted or retired).
    pub(crate) fn deactivated(&self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }

    /// Whether the worker replaced the batch.
    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Closes the batch: no slot is taken any more.
    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    /// Gives the unused tail of a closed batch back (an image save's quiescence: the tail sits at
    /// the top of the tag space): the batch ends at its last taken slot. Answers how many tags it
    /// gave back.
    pub(crate) fn shrink_to_taken(&self) -> u32 {
        debug_assert!(self.is_closed(), "only a closed batch shrinks");
        let taken = self.taken();
        let len = self.len.swap(taken, Ordering::AcqRel);
        len.saturating_sub(taken)
    }

    /// The slot of `tag`, if the batch holds it.
    pub(crate) fn slot(&self, tag: u32) -> Option<&BatchSlot> {
        let i = tag.checked_sub(self.first)?;
        if i >= self.len.load(Ordering::Acquire) {
            return None;
        }
        self.slots.get(i as usize)
    }

    /// The batch's taken slots with their tags.
    pub(crate) fn taken_slots(&self) -> impl Iterator<Item = (u32, &BatchSlot)> {
        let first = self.first;
        self.slots[..self.taken() as usize]
            .iter()
            .enumerate()
            .map(move |(i, slot)| (first + i as u32, slot))
    }
}
