//! Worker-local batches of reserved subdivision records (ADR-021 E.4 (f), slice WS-A11.5; ADR-018
//! A9.6, D.2, G.3; ADR-002's amendment "the tables' storage: worker-local batches").
//!
//! A structured child's first allocation under its default allocation lease creates the lease's
//! fresh subdivision (ADR-018 A9.1). Before this slice that creation took the authority tables'
//! global write lock — one acquisition per allocating child, which 15 workers queued for (the
//! `subdivisions` row of `sched_costs`: allocating callbacks at 69.5 % of compute-only callbacks'
//! speed-up). A **batch** moves the lock off that path: a worker's thread holds one
//! [`SubdivisionBatch`] — `n` consecutive tags reserved from the tag budget, each with a slot for
//! its record —, taken from the tables under one write lock when it runs dry
//! (`AuthorityTables::open_batch`); a child's first allocation takes the next slot without any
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
//! tables' bits (`AuthorityTables::open_batch`).
//!
//! **No retained alias gains authority** (ADR-002): a slot's tag is one no object carries — reserved
//! above every tag issued before, or a retired tag a full collection's census proved absent and the
//! tables freed (ADR-022 J row 5) —, handed to one holder, so no object carries it before its
//! holder's first allocation. A batch's tags are consecutive and no other batch's: the tables free
//! no tag inside the range of a batch they still hold, so a retired slot's tag returns to the budget
//! once its batch has left the tables.
//!
//! **The tag budget stays exact** (ADR-021 E.4 h): the tags issued are the records created, in the
//! maps or in slots; the tags a batch holds and has not used are counted apart
//! ([`crate::TagBudget::reserved`]) and are not available to new credits or creations, so the
//! budget's horizon is shorter by at most the workers' batches' unused tags; a child's credit is
//! spent when it takes a slot, so `credits` answers as before.
//!
//! [`AuthorityTables::subdivision`]: crate::tables::AuthorityTables::subdivision
//! [`AuthorityTables::promote_default`]: crate::tables::AuthorityTables::promote_default

use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use mt_core::Pid;

use crate::tables::{
    RegionId, RetiredKind, ReturnPositions, Subdivision, SubdivisionId, SubdivisionKind,
};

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
    /// longer answers for its record (the tables' maps do). The position at which the storage
    /// comes back (§3.4.1; ADR-019 C.2) is stored before the state says so. `event` gets the change
    /// of the state as a function, which it calls once within the event of the grants over the
    /// storage ([`crate::grant_versions::change_with`]), and answers what that answers.
    pub(crate) fn end(&self, event: impl FnOnce(&dyn Fn() -> bool) -> bool) -> Option<bool> {
        let state = self.state.load(Ordering::Acquire);
        if state & PHASE != ACTIVE {
            return None;
        }
        if state & LIVE == 0 {
            return Some(false);
        }
        if let Some(record) = self.record.get() {
            record.returned.record(false);
        }
        Some(event(&|| {
            self.update_active(|s| (s & LIVE != 0).then_some(s & !LIVE))
                .is_some()
        }))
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
        self.update_active(|_| Some(retired(kind, sealed)))
            .is_some()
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
/// consecutive tags from `first`, each with its slot. Its worker's thread holds it and alone takes
/// its slots ([`take`](Self::take)); the tables hold it too, so their readers find a taken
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
            memberless: false,
            returned: ReturnPositions::default(),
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

    /// Whether the batch counts its live default leases in `live_defaults` — that is, whether
    /// the tables that own that counter opened it (`SharedTables::holds_batch`).
    pub(crate) fn shares_counters_with(&self, live_defaults: &Arc<AtomicUsize>) -> bool {
        Arc::ptr_eq(&self.live_defaults, live_defaults)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barrier::AccessFault;
    use crate::context::{Access, AuthorityContext, DefaultLease};
    use crate::fresh::FreshHolder;
    use crate::grants::Verdict;
    use crate::tables::{AuthorityTables, Domain, TAG_LIMIT, TagBudget};
    use mt_core::{ActorId, Oop};

    /// A destination region of process 1 and its root, as the owner sees it.
    fn world() -> (AuthorityTables, RegionId, SubdivisionId, AuthorityContext) {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(region).0);
        let owner = AuthorityContext::new(1, region, root);
        (t, region, root, owner)
    }

    /// The context of the structured child `pid` whose default allocation lease's fresh
    /// subdivision is `sub` (its home elsewhere: the interpreter's default children have none).
    fn child(
        pid: u64,
        region: RegionId,
        parent: SubdivisionId,
        sub: SubdivisionId,
    ) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, RegionId(77), SubdivisionId(77));
        ctx.default = Some(DefaultLease {
            sub: Some(sub),
            ..DefaultLease::under(region, parent, None, None)
        });
        ctx
    }

    fn open(t: &mut AuthorityTables, n: u32) -> Arc<SubdivisionBatch> {
        t.open_batch(None, SubdivisionBatch::slots(n))
            .expect("the budget spares a batch")
    }

    #[test]
    fn a_slots_record_answers_as_a_record_of_the_map_and_its_lease_ends_in_the_slot() {
        // ADR-021 E.4 (f), ADR-018 A9.1: a child's first allocation takes its record from its
        // worker's batch; the tables answer it by its tag — kind, parent, region —, its holder
        // alone is admitted while it lives, the owner suspended and a sibling refused, as for a
        // record of the map; its end (under the read lock, in the slot) consolidates it.
        let (mut t, region, root, owner) = world();
        let before = t.tag_budget();
        let subdivisions = t.subdivision_count();
        t.reserve_tag_credits(2).unwrap();
        let batch = open(&mut t, 4);
        assert_eq!(
            t.tag_budget(),
            TagBudget {
                credits: 2,
                reserved: 4,
                held: before.held + 4,
                ..before
            },
            "a batch's tags are reserved, not issued"
        );
        let a = batch.take(Pid(7), region, root, true).unwrap();
        let b = batch.take(Pid(8), region, root, true).unwrap();
        assert_eq!(b.0, a.0 + 1);
        assert_eq!(
            t.tag_budget(),
            TagBudget {
                issued: before.issued + 2,
                credits: 0,
                reserved: 2,
                held: before.held + 4,
                ..before
            },
            "a taken slot's tag is issued, its credit spent"
        );
        assert_eq!(t.subdivision_count(), subdivisions + 2);
        let record = t.subdivision(a.tag()).expect("the slot's record");
        assert_eq!(record.kind, SubdivisionKind::Default(Pid(7)));
        assert_eq!((record.region, record.parent), (region, Some(root)));
        assert!(t.is_batched(a) && t.retired_tag_kind(a.tag()).is_none());
        assert_eq!(t.region_of_tag(a.tag()), Some(region));
        assert_eq!(t.live_default_lease_count(), 2);
        let (c7, c8) = (child(7, region, root, a), child(8, region, root, b));
        for op in [Access::Read, Access::Write] {
            assert_eq!(t.verdict(&c7, a.tag(), op), Ok(Verdict::Owner));
            assert_eq!(t.verdict(&owner, a.tag(), op), Err(AccessFault::Suspended));
            assert_eq!(t.verdict(&c8, a.tag(), op), Err(AccessFault::Ownership));
        }
        assert_eq!(t.live_fresh_holder(a), Some(FreshHolder::Default(Pid(7))));
        let object = Oop::from_raw(0x4000);
        assert!(t.completes_in_own_fresh_storage(&c7, a.tag(), object, 0x11));
        assert!(!t.completes_in_own_fresh_storage(&c8, a.tag(), object, 0x11));
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(t.end_default_shared(Pid(7), Some(a)), Some(true));
            assert_eq!(
                t.end_default_shared(Pid(7), Some(a)),
                Some(false),
                "ends once"
            );
        }
        assert_eq!(t.live_default_lease_count(), 1);
        for op in [Access::Read, Access::Write] {
            assert_eq!(t.verdict(&owner, a.tag(), op), Ok(Verdict::Owner));
            assert_eq!(t.verdict(&c7, a.tag(), op), Err(AccessFault::Ownership));
        }
        assert_eq!(
            t.persistable_region(region),
            Err("registered subregions or ranges"),
            "a slot's record is a child of the root"
        );
    }

    #[test]
    fn a_slot_keeps_the_clock_position_of_its_leases_end_through_its_promotion() {
        // §3.4.1, ADR-019 C.2: a default lease that ends in its worker's slot records the clock
        // plus one there, a second end does not move it, and the record's promotion into the map
        // takes it along.
        use crate::shared::{GVC, clock_lock};
        let _clock = clock_lock();
        let (mut t, region, root, _) = world();
        let batch = open(&mut t, 2);
        let sub = batch.take(Pid(7), region, root, false).unwrap();
        assert_eq!(t.returned_since(sub.tag(), Access::Read), 0);
        GVC.fetch_add(1, Ordering::SeqCst);
        let position = GVC.load(Ordering::SeqCst) + 1;
        assert_eq!(t.end_default_shared(Pid(7), Some(sub)), Some(true));
        assert_eq!(t.returned_since(sub.tag(), Access::Read), position);
        GVC.fetch_add(1, Ordering::SeqCst);
        assert_eq!(t.end_default_shared(Pid(7), Some(sub)), Some(false));
        assert!(t.is_batched(sub) && t.promote(sub, true) && !t.is_batched(sub));
        for op in [Access::Read, Access::Write] {
            assert_eq!(t.returned_since(sub.tag(), op), position);
        }
    }

    #[test]
    fn a_forgotten_holders_slot_retires_under_the_read_lock_and_an_escaped_one_is_promoted() {
        // ADR-021 E.4 (f), ADR-018 A9.1, G.3: at its holder's retirement batch a record that
        // never escaped retires in its slot — under the read lock, its tag keeping its region's
        // kind —, and one that escaped moves into the map, a child of its destination there,
        // its lease record left behind.
        let (mut t, region, root, owner) = world();
        let batch = open(&mut t, 4);
        let quiet = batch.take(Pid(7), region, root, false).unwrap();
        let escaped = batch.take(Pid(8), region, root, false).unwrap();
        t.note_escape(escaped.tag(), None);
        let live = batch.take(Pid(9), region, root, false).unwrap();
        for (pid, sub) in [(7, quiet), (8, escaped)] {
            assert_eq!(t.end_default_shared(Pid(pid), Some(sub)), Some(true));
        }
        let subdivisions = t.subdivision_count();
        assert!(
            t.retire_batched_defaults(&[7, 8, 9]),
            "the escaped one, and the live one, need the write lock"
        );
        assert_eq!(
            t.retired_tag_kind(quiet.tag()),
            Some(crate::RetiredKind::Process)
        );
        assert!(t.subdivision(quiet.tag()).is_none());
        assert_eq!(t.subdivision_count(), subdivisions - 1);
        assert!(t.is_batched(escaped));
        t.retire_defaults(&[7, 8, 9]);
        assert!(!t.is_batched(escaped) && t.subdivision(escaped.tag()).is_some());
        assert!(
            t.subdivision(root.tag())
                .unwrap()
                .children
                .contains(&escaped)
        );
        assert!(
            t.default_lease(Pid(8)).is_none(),
            "its lease record left behind"
        );
        assert_eq!(
            t.verdict(&owner, escaped.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert!(
            t.is_batched(live) && t.subdivision(live.tag()).is_some(),
            "a live record is kept"
        );
        assert_eq!(t.subdivision_count(), subdivisions - 1);
    }

    #[test]
    fn a_record_is_promoted_before_anything_hangs_beneath_it_and_its_orphans_retire_with_it() {
        // ADR-021 E.4 (f): an invoker's record moves into the map before its children's default
        // leases hang beneath it (`Interpreter::children_default` promotes it), with its lease
        // record; a grandchild's record taken beneath it stays in its batch, out of the parent's
        // list of children, and retires with its parent when the parent retires first — the
        // orphan's tag keeping the parent's kind, as the subtree's walk would retire it.
        let (mut t, region, root, owner) = world();
        let batch = open(&mut t, 4);
        let c = batch.take(Pid(7), region, root, false).unwrap();
        assert!(t.promote_default(c));
        assert!(!t.promote_default(c), "promoted once");
        assert_eq!(t.default_sub_of(Pid(7)), Some(c));
        assert!(t.subdivision(root.tag()).unwrap().children.contains(&c));
        let g = batch.take(Pid(8), region, c, false).unwrap();
        let (child7, grandchild) = (child(7, region, root, c), child(8, region, c, g));
        assert_eq!(
            t.verdict(&grandchild, g.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            t.verdict(&child7, g.tag(), Access::Read),
            Err(AccessFault::Suspended)
        );
        assert!(
            t.default_covers(Pid(7), g),
            "beneath the invoker's own storage"
        );
        assert_eq!(t.end_default_shared(Pid(8), Some(g)), Some(true));
        assert_eq!(
            t.end_default_shared(Pid(7), Some(c)),
            Some(true),
            "in the map"
        );
        assert_eq!(t.verdict(&owner, g.tag(), Access::Read), Ok(Verdict::Owner));
        // The invoker is forgotten before its child's retirement batch runs.
        assert!(t.retire_batched_defaults(&[7]));
        assert_eq!(t.retire_defaults(&[7]), 2, "the parent and its orphan");
        assert!(t.subdivision(c.tag()).is_none() && t.subdivision(g.tag()).is_none());
        assert_eq!(
            t.retired_tag_kind(g.tag()),
            Some(crate::RetiredKind::Process)
        );
        assert!(
            !t.retire_batched_defaults(&[8]),
            "nothing left for its own batch"
        );
        // A subdivision registered beneath a slot's record promotes it first.
        let d = batch.take(Pid(9), region, root, false).unwrap();
        assert_eq!(t.end_default_shared(Pid(9), Some(d)), Some(true));
        let (sub, _) = t
            .register_subregion(1, d)
            .expect("the owner registers beneath it");
        assert!(!t.is_batched(d));
        assert_eq!(t.subdivision(d.tag()).unwrap().children, vec![sub]);
    }

    #[test]
    fn a_slots_record_retires_with_its_region_keeping_its_kind() {
        // ADR-021 E.4 (f), ADR-018 G.3: a record a batch still holds when its region retires —
        // its holder forgotten after the region's owner — retires with it, its tag answering as
        // the region's retired tags do (an actor's here).
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Actor(ActorId::new(3, 0)));
        let root = SubdivisionId(t.root_tag(region).0);
        let batch = open(&mut t, 2);
        let sub = batch.take(Pid(7), region, root, false).unwrap();
        assert_eq!(t.end_default_shared(Pid(7), Some(sub)), Some(true));
        assert_eq!(t.retire(&[region], &mut Vec::new()), 1);
        assert_eq!(
            t.retired_tag_kind(sub.tag()),
            Some(crate::RetiredKind::Actor)
        );
        assert_eq!(
            t.retired_tag_kind(root.tag()),
            Some(crate::RetiredKind::Actor)
        );
        assert!(!t.retire_batched_defaults(&[7]));
        // The worker's next batch closes this one, which, spent, leaves the tables at once, its
        // retired tag keeping its bits in theirs.
        let next = t
            .open_batch(Some(batch), SubdivisionBatch::slots(2))
            .unwrap();
        assert_eq!(t.batches().len(), 1, "the spent batch left");
        assert_eq!(t.batches()[0].first(), next.first());
        assert_eq!(
            t.retired_tag_kind(sub.tag()),
            Some(crate::RetiredKind::Actor)
        );
        assert!(!t.is_sealed(sub.tag()));
    }

    #[test]
    fn a_batch_takes_what_the_budget_spares_and_an_image_save_gives_its_unused_tail_back() {
        // ADR-021 E.4 (f, h), ADR-018 D.2, G.3: a batch reserves only tags the budget can spare
        // beside the credits held, so admission still refuses before effect; the unused tags are
        // reserved, neither issued nor available; an image save gives the unused tail at the
        // top back, so the saved mark counts only tags issued.
        let (mut t, region, root, _) = world();
        let before = t.tag_budget();
        let batch = open(&mut t, 8);
        let a = batch.take(Pid(7), region, root, false).unwrap();
        assert_eq!(t.tag_budget().reserved, 7);
        assert_eq!(t.tag_budget().available(), before.available() - 8);
        let mark = t.next_tag();
        assert_eq!(t.close_batches(), 7);
        assert_eq!(t.next_tag(), mark - 7);
        assert_eq!(t.tag_budget().reserved, 0);
        assert_eq!(t.tag_budget().issued, before.issued + 1);
        assert!(batch.take(Pid(8), region, root, false).is_none(), "closed");
        assert!(t.subdivision(a.tag()).is_some(), "a taken slot stays");
        // Near the end of the tag space a batch takes what is left, then none.
        t.retire_tags(TAG_LIMIT - 4);
        t.reserve_tag_credits(1).unwrap();
        let spare = t.tag_budget().available();
        let small = t
            .open_batch(None, SubdivisionBatch::slots(64))
            .expect("a smaller batch");
        assert_eq!(small.unused(), spare);
        assert_eq!(t.tag_budget().available(), 0);
        assert!(t.open_batch(None, SubdivisionBatch::slots(64)).is_none());
        assert_eq!(
            t.reserve_tag_credits(1),
            Err(crate::TagSpaceExhausted {
                requested: 1,
                available: 0
            }),
            "admission refuses before effect"
        );
        // The credit held still creates its record, in the map.
        let sub = t.create_default_from_credit(Pid(9), region, root);
        assert!(!t.is_batched(sub) && t.subdivision(sub.tag()).is_some());
    }

    #[test]
    fn temporary_footprints_promote_the_issuing_lease_first() {
        // ADR-021 E.4 (f), ADR-018 A9.4, C.7: a default lease whose record a batch holds moves
        // into the map before it issues temporary footprints, which its record then keeps, so its
        // end needs the write lock and invalidates them.
        let (mut t, region, root, _) = world();
        let batch = open(&mut t, 2);
        let sub = batch.take(Pid(7), region, root, false).unwrap();
        let ctx = child(7, region, root, sub);
        let ids = t
            .establish_temporaries(
                &ctx,
                FreshHolder::Default(Pid(7)),
                Oop::from_raw(0x4000),
                sub.tag(),
                0x51,
                &[(0, 2)],
            )
            .unwrap();
        assert!(!t.is_batched(sub));
        assert_eq!(t.default_lease(Pid(7)).unwrap().temporaries, ids);
        assert_eq!(t.end_default_shared(Pid(7), Some(sub)), None);
        assert!(t.end_default(Pid(7)));
        assert!(!t.footprint_is_valid(ids[0]));
        assert_eq!(t.live_default_lease_count(), 0);
    }
}
