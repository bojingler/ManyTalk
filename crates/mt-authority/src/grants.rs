//! The grant table (ADR-018 B.2–B.4, B.6; ADR-002's "grant tree"): what the access barrier
//! consults about borrows — the authority of an accepted lease, under the `LeaseIdx` its ledger
//! record shares (`mt_ledger::LeaseRecord`, the bookkeeping half).
//!
//! **Acceptance** (B.3): [`AuthorityTables::validate_grants`] checks a plan's requests without
//! effect under the read lock — the issuer's authority over each footprint's region first, then
//! the footprint's validity, the requests' pairwise compatibility and their compatibility with
//! the live grants —; [`AuthorityTables::reserve_grants`] secures the table's capacity outside
//! acceptance; [`AuthorityTables::install_grants`] validates once more under the write lock and
//! installs every grant or none, in the room secured: the acceptance point. **Return** (B.6):
//! [`AuthorityTables::remove_grant`] removes one, without allocating; it only restores authority,
//! so it needs no quiescence.
//!
//! **Verdicts** (B.4): [`AuthorityTables::verdict`] is the barrier's slow path. The owner of a
//! region, or the active turn of its actor, is admitted unless a live grant covering the
//! subdivision suspends it — an exclusive grant to another holder, or any read-only grant for a
//! write (§4.15.4–4.15.6); a non-owner is admitted when a lease in its context covers the
//! subdivision with the operation's mode, unless a sub-lease delegated from that lease covers it
//! too and suspends the holder (§4.15.2: lending a part suspends the lender's own access to it).
//! An owner's verdict is cached as before; a lease's read verdict too, but a write under a lease
//! is never cached: the barrier validates the stored value against the domain that owns the
//! target ([`Verdict::Lease`], B.4 step 5).
//!
//! **Overlap** (§4.13.4): two coverages overlap when they share a logical location — an ancestor
//! subtree overlaps its descendants, a subtree every range of an object in it, two ranges of one
//! object (identity-confirmed) when their intervals meet; a zero-length range overlaps nothing.
//! A delegated request must lie inside the lease it is delegated from (§4.15.2: delegation cannot
//! enlarge a footprint).
//!
//! **The range index** (ADR-022 J row 4, slice WS-A12.2; ADR-002's grant tree as amended): range
//! grants are kept apart from a region's subtree grants. A region's list — ADR-002's "grant tree",
//! a short list per region — holds the grants with a part that is not a range (a subtree, fresh
//! storage, a whole region); every range part of every live grant is in the range index (the
//! module `range_index`), one tree per identity hash of its target ordered by first slot, each
//! part confirmed against the target its grant holds, and so are the cells of every grant over a
//! shared storage, whole or a range of it (§4.14.1). The barrier's slow path for an object with
//! lent ranges and the classification of its refusals ([`AuthorityTables::verdict_at`]: `decide`,
//! `local_exclusion`), a structural operation's lenders ([`AuthorityTables::storage_lent_by`]) and
//! an establishment's compatibility with the live grants find the grants over their own slots in
//! O(log n) instead of walking every grant of the object; an admission's pairwise check sorts its
//! ranges by object and slot instead of comparing every pair of its requests
//! ([`AuthorityTables::validate_grants`]). The verdicts are what the walks gave: every query
//! answers the grants the walk's rule (`range_overlaps`, [`AuthorityTables::coverages_overlap`])
//! admitted. While M4's walks were as long as the family — one grant a member over one Array —,
//! `family_costs`' `parks` rows cost 80–101 µs a member at 10 000 members against 15–18 at 2 000
//! (ADR-021's notes of slices P1.1 and P1.2).
//!
//! **Suspended or missing authority** (ADR-019 I.1, slice WS-A9.1; §4.11.4, §4.15.6): a refusal
//! is [`Suspended`](crate::AccessFault::Suspended) — the interpreter signals `AccessSuspended`,
//! the refinement of `OwnershipError` that every handler of `OwnershipError` receives
//! (F-34.3-215) — exactly when the access would be admitted were the live ordinary grants that
//! exclude the context removed: the owner's alias into a footprint lent exclusively to another
//! holder, or into another holder's fresh storage (a live allocation lease or default allocation
//! lease); a holder's alias into a part it lent on; anybody's write under a read-only grant over
//! storage it may otherwise write; every refused access to a `SharedStorage`, whose authority is
//! the `SharedReference` the primitive checked before ([`AuthorityTables::shared_access`]).
//! Everything else stays [`Ownership`](crate::AccessFault::Ownership): no ownership and no lease
//! of the context that covers the access in its mode — a stranger, a sibling or a descendant, a
//! write under one's own read-only lease, a retired tag, an escrowed or discarded unit. The
//! leases through which the context itself holds its authority are kept when the rule removes the
//! others: removing the builder's own allocation lease too would make its alias into a range it
//! lent (F-34.3-136) missing authority, which I.1 counts as suspended. The slow path decides as
//! before and classifies a refusal only then ([`AuthorityTables::verdict_at`]), so an admitted
//! access pays nothing for it.
//!
//! **Transaction-local grants** (ADR-019 F.3, A.5; §4.11.6, §4.16.5–4.16.7; slice WS-A9.3): a
//! grant of class `GrantClass::TransactionLocal(age)` belongs to one transaction, named by its
//! age (ADR-020 A.1, I.1; slice WS-A10.1). It establishes real exclusion, and how it stands to an
//! execution is its [`Locality`] for the execution's context ([`Grant::locality`]): the context's
//! *family* — every execution of the transaction, `AuthorityContext::family` — or an *external*
//! execution, outside the transaction (§4.11.6). An external execution that the grant alone
//! refuses is *otherwise authorized* and coordinates instead of failing (§4.16.6): the slow path
//! answers [`Coordinate(lease)`](crate::AccessFault::Coordinate) for such an access
//! ([`AuthorityTables::verdict_at`]), a storage access gets [`SharedVerdict::Coordinate`]
//! ([`AuthorityTables::shared_verdict`]), an establishment a refusal with
//! [`GrantRefusal::local`] set ([`AuthorityTables::validate_grants`]), and a structural operation
//! [`Lent::Local`] ([`AuthorityTables::storage_lent_by`], [`AuthorityTables::footprint_lent_by`]).
//! Within the family the accepted plan rules (ADR-020 I.1; §20.13, §4.15.6): the holder and its
//! delegates hold the lease in their context and are admitted as any borrower is, and every other
//! execution of the transaction meets the verdict its own authority gives under the grant's
//! exclusion — `OwnershipError` ([`SharedVerdict::Family`], [`Lent::Family`], a refusal of
//! category `OwnershipError`), never `AccessSuspended`, which ADR-019 I.1 gives to authority an
//! *ordinary* grant suspends.
//!
//! **The order of the reasons** (ADR-020 D.3): every verdict path decides the independent reasons
//! first — the context's own authority, an ordinary grant's suspension or conflict —, then an
//! external transaction-local grant, and a family grant only when nothing else refuses, so each
//! verdict has one **decider** ([`Decider`], answered with the verdict in a [`Decided`]): `None`
//! (region 0, a class rule), `Own` (the context's home, its own leases and fresh storage), `Parent`
//! (an operation's lease held by its pid block, or a transaction-local grant held for no
//! position — the parent's), `Position { scope, position }` (a family grant held for that
//! position, [`Grant::held_for`]) or `External` (another execution's ordinary grant, another
//! transaction's grant, a registration, a region's state). A closed child's witness records the
//! verdicts with their deciders (the interpreter's `local_grants`), and its establishment needs
//! only those whose decider is a preceding position (ADR-020 D.2 item 3).
//!
//! **Fairness** (ADR-020 I.5; D35, question 5; slice WS-A10.1, which retires WS-A9.3's flags):
//! every wait for a transaction-local grant registers in the **pending count** of the grant's
//! footprint ([`PendingKey`]; [`AuthorityTables::register_local_wait`], `access_queues`'
//! documentation), and a transaction-local request over a footprint a count holds back — an
//! ordinary waiter's, or an older transaction's — is an internal conflict of the establishing
//! attempt ([`LocalConflict::Pending`]), which retries and waits for the count; the waits register
//! under the tables' lock, so a return or a release never misses one.
//!
//! Slice A6.1 accepts subtree coverages (a registered subregion, a whole region) and unions of
//! them; A6.2 adds ranges, A6.3 shared storage, WS-A8 fresh storage.

mod access_queues;
mod cell_marks;
#[cfg(test)]
mod lent_cells;
#[cfg(test)]
mod lent_unions;
pub(crate) mod range_index;
#[cfg(test)]
mod region_waits;
#[cfg(test)]
mod waiting_order;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::BuildHasherDefault;
use std::ops::ControlFlow;

use mt_core::{AccessWaitIdx, AttemptId, ErrorCategory, LeaseIdx, Oop, Pid, ScopeIdx};
use mt_heap::{SharedHeap, open_plan};
use mt_ledger::{GrantClass, LeaseKind};

#[cfg(debug_assertions)]
#[doc(hidden)]
pub use access_queues::deny_access_room;
pub use access_queues::{
    AccessQueues, AccessTicket, AwaitGrant, AwaitedGrant, Left, PendingKey, PendingRegistration,
    PendingRegrant, PendingWaiter, Released, RetryWaiter, RetryWaiters, Turns,
    mark_pending_external,
};
use range_index::{RangeIndex, RangeNode};

use crate::context::{Access, AuthorityContext};
use crate::fresh::NAMED_SLOTS;
use crate::shared::CellRange;
use crate::tables::{
    AuthorityTables, Domain, FootprintId, FootprintKind, IdHasher, Principal, RegionId,
    ReturnPositions, SubdivisionId,
};
use crate::tm::{Decided, Decider};

#[cfg(test)]
thread_local! {
    /// How often a queued access was judged by the grants over its storage: what a return, a
    /// leaving ticket and a look at the turn cost.
    static JUDGED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };

    /// How many parts of coverages were looked at, compared or looked up: what the check of a plan's
    /// footprints with each other costs.
    static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One of the looks that [`LOOKED`] counts.
#[cfg(test)]
fn looked() {
    LOOKED.set(LOOKED.get() + 1);
}

/// How a live grant stands to an execution (ADR-020 I.1; ADR-019 F.3; §4.11.6): what
/// [`Grant::locality`] answers for an execution's pid and family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locality {
    /// An ordinary grant: its exclusion suspends (`AccessSuspended`) or conflicts
    /// (`BorrowConflict`), an independent reason.
    Ordinary,
    /// A transaction-local grant of the execution's own transaction — its family's —, or one the
    /// execution's pid holds: within the family the accepted plan rules, and an execution the
    /// grant excludes meets `OwnershipError` (ADR-020 I.1).
    Family,
    /// A transaction-local grant of another transaction: the execution is external to it and
    /// coordinates (§4.16.6) — an ordinary one waits, a transaction retries and waits (I.4).
    External,
}

/// What a borrow's holder may lend on (§4.15.2; ADR-018 B.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delegation {
    /// Nothing (the default).
    None,
    /// Read-only sub-borrows of registered footprints inside its own.
    ReadOnly,
    /// Disjoint exclusive sub-borrows (of an exclusive lease) or read-only ones, the holder's own
    /// access to each part suspended while it is lent.
    Partition,
}

/// What a grant covers (ADR-018 B.2). Built before acceptance, never inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// A registered subregion, or a whole region (its root subdivision), with every subdivision
    /// beneath it.
    Subtree(SubdivisionId),
    /// Logical slots `first..first + len` (0-based, indexed slots) of one object, confirmed by
    /// identity: `hash` finds the grant, `target` decides (an identity hash is not unique).
    Range {
        /// The target object (a root of the tables while the grant lives).
        target: Oop,
        /// Its identity hash.
        hash: u32,
        /// First logical slot.
        first: u32,
        /// Number of slots (a zero-length range covers nothing).
        len: u32,
        /// The layout version the registration recorded.
        layout: u32,
        /// The subdivision the target belongs to.
        sub: SubdivisionId,
    },
    /// A union of pairwise disjoint coverages.
    Union(Vec<Coverage>),
    /// An allocation lease's fresh storage (ADR-018 C.2; WS-A8).
    Fresh(SubdivisionId),
    /// Cells of a `SharedStorage`: every one (ADR-018 B.5), or those of a registered range
    /// (§4.14.1). Confirmed by identity as a range is.
    SharedCells {
        /// The storage object (a root of the tables while the grant lives).
        storage: Oop,
        /// Its identity hash.
        hash: u32,
        /// Which cells.
        cells: CellRange,
    },
}

/// One cell of a `SharedStorage`, as the tables are asked about it: the grants over it are found by
/// the storage's identity hash and the slot, and confirmed by the storage itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedCell {
    /// The storage object.
    pub storage: Oop,
    /// Its identity hash.
    pub hash: u32,
    /// The cell, counted from 0.
    pub slot: u32,
}

impl SharedCell {
    /// Cell `i` of `storage`. The cells from 2³² - 2 on share the last slot, which only a grant over
    /// the whole storage covers; an access to one of them may wait for another's turn, and none is lost.
    pub fn of(heap: &SharedHeap, storage: Oop, i: usize) -> SharedCell {
        SharedCell {
            storage,
            hash: heap.ident_hash(storage),
            slot: u32::try_from(i).unwrap_or(u32::MAX).min(u32::MAX - 1),
        }
    }

    /// Cell `slot` of a `storage` that only a test knows, which has no heap to ask for a hash.
    #[cfg(test)]
    pub(crate) fn in_test(storage: Oop, slot: u32) -> SharedCell {
        SharedCell {
            storage,
            hash: storage.raw() as u32,
            slot,
        }
    }

    /// What the range index is asked for.
    fn probe(self) -> SlotProbe {
        SlotProbe {
            target: self.storage,
            hash: self.hash,
            first: self.slot,
            len: 1,
            named: false,
        }
    }
}

impl Coverage {
    /// What a registration covers that has ended: nothing. It overlaps nothing, and it lies in nothing
    /// ([`AuthorityTables::coverage_contains`]), so that nobody reaches it by a loan of something else. An
    /// empty range is not this: it has its place in an object.
    pub const ENDED: Coverage = Coverage::Union(Vec::new());

    /// The same coverage with no union within a union: what a live grant has, so that the number of a
    /// part, which the range index keeps, is its place ([`Coverage::flat_parts`]).
    fn flattened(&self) -> Coverage {
        if !matches!(self, Coverage::Union(_)) {
            return self.clone();
        }
        let mut count = 0;
        for_each_part(self, &mut |_| count += 1);
        let mut parts = Vec::with_capacity(count);
        for_each_part(self, &mut |part| parts.push(part.clone()));
        Coverage::Union(parts)
    }

    /// The subdivision of a part: a subtree's root, or that of a range's object.
    fn subdivision(&self) -> Option<SubdivisionId> {
        match self {
            Coverage::Subtree(sub) | Coverage::Fresh(sub) | Coverage::Range { sub, .. } => {
                Some(*sub)
            }
            Coverage::SharedCells { .. } | Coverage::Union(_) => None,
        }
    }

    /// The parts of a live grant's coverage, each at its number.
    fn flat_parts(&self) -> &[Coverage] {
        match self {
            Coverage::Union(parts) => parts,
            part => std::slice::from_ref(part),
        }
    }

    /// Visits the oops the coverage holds. In the one visit of a change of a class's layout (§28.3)
    /// a part over a named variable takes the number that the variable has after it; indexed slots
    /// are counted from the first of them and keep theirs.
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Coverage::Range {
                target, first, len, ..
            } => {
                if open_plan::is_open() && *first >= NAMED_SLOTS {
                    (*first, *len) = translated(*target, *first, *len);
                }
                visitor(target);
            }
            Coverage::SharedCells { storage, .. } => visitor(storage),
            Coverage::Union(parts) => parts.iter_mut().for_each(|p| p.trace(visitor)),
            Coverage::Subtree(_) | Coverage::Fresh(_) => {}
        }
    }

    /// Whether the coverage, or a part of it, is a range.
    pub fn has_ranges(&self) -> bool {
        match self {
            Coverage::Range { .. } => true,
            Coverage::Union(parts) => parts.iter().any(Coverage::has_ranges),
            _ => false,
        }
    }

    /// The whole of a `storage` that only a test knows ([`SharedCell::in_test`]).
    #[cfg(test)]
    pub(crate) fn storage_in_test(storage: Oop) -> Coverage {
        Coverage::cells_in_test(storage, CellRange::EVERY)
    }

    /// The same of the cells `cells`.
    #[cfg(test)]
    pub(crate) fn cells_in_test(storage: Oop, cells: CellRange) -> Coverage {
        Coverage::SharedCells {
            storage,
            hash: SharedCell::in_test(storage, 0).hash,
            cells,
        }
    }

    /// The storage whose cells this covers, alone or in a union, whose parts then all are its cells.
    pub fn storage(&self) -> Option<Oop> {
        match self {
            Coverage::SharedCells { storage, .. } => Some(*storage),
            Coverage::Union(parts) => parts.iter().find_map(Coverage::storage),
            _ => None,
        }
    }

    /// Whether every part of the coverage is a range — a range, or a non-empty union of ranges
    /// only (ADR-022 J row 4): a grant of such a coverage is in no region's list and is found
    /// through the range index alone; any other part (a subtree, fresh storage, a storage's cells)
    /// keeps the grant in its region's list, its range parts indexed besides.
    pub(crate) fn only_ranges(&self) -> bool {
        match self {
            Coverage::Range { .. } => true,
            Coverage::Union(parts) => !parts.is_empty() && parts.iter().all(Coverage::only_ranges),
            _ => false,
        }
    }
}

/// The named slot that a part of a coverage covers, `first` in a range's numbering, as it is under
/// the open plan ([`open_plan`]). A variable that is removed leaves a part without a slot: it covers
/// nothing and keeps its place among the parts, by which the range index names it, and its grant
/// stays what it was.
fn translated(target: Oop, first: u32, len: u32) -> (u32, u32) {
    debug_assert!(len <= 1, "a part over named slots covers one (ADR-018 C.7)");
    match open_plan::slot(target, (first - NAMED_SLOTS) as usize) {
        open_plan::Now::Same => (first, len),
        // No layout has as many variables as would not fit.
        open_plan::Now::At(now) => (NAMED_SLOTS + now as u32, len),
        open_plan::Now::Gone => (first, 0),
    }
}

/// The slot `slot` of `object`, numbered as [`SlotProbe::first`] is, under the open plan: for whoever keeps the
/// number of a slot at which an access waits. A removed variable gets the number of none, so that whoever waits
/// for another one has nothing to do with it: the access is made again, and refused (§28.3).
pub(crate) fn translated_slot(object: Oop, slot: u32) -> u32 {
    if slot < NAMED_SLOTS || slot == u32::MAX {
        return slot;
    }
    match translated(object, slot, 1) {
        (slot, 1) => slot,
        _ => u32::MAX,
    }
}

/// One installed grant: what the barrier consults (ADR-018 B.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The lease (its ledger record has the same index).
    pub lease: LeaseIdx,
    /// Exclusive or read-only (allocation leases: WS-A8).
    pub kind: LeaseKind,
    /// Ordinary, or transaction-local (M5).
    pub class: GrantClass,
    /// The holder's pid — for a grant held by an operation's pid block, the block's first pid.
    pub holder: Pid,
    /// How many consecutive pids from `holder` hold the grant: 1 for one holder; the width of a
    /// parallel collection or reduction for a read-only footprint lent to every one of its
    /// invocations, which the operation holds as one grant (ADR-018 B.7; WS-F3.6), so that a
    /// collection of any width takes one lease record.
    pub span: u32,
    /// What the holder may lend on.
    pub delegation: Delegation,
    /// What it covers: one part, or a union of parts that are no unions.
    pub coverage: Coverage,
    /// The lease it is delegated from, if any.
    pub parent: Option<LeaseIdx>,
    /// The region its footprint belongs to; `None` for shared storage.
    pub region: Option<RegionId>,
    /// The borrowed footprint.
    pub footprint: FootprintId,
    /// Its place in the list it is in, the one of its region or the one of the shared storages, so that a
    /// return does not look for it there; none for a grant of ranges only, which is in no list.
    pub(crate) place: u32,
    /// The highest version an exclusive shared-storage grant replaced in its cells' orecs, which
    /// its return resumes from (B.5); 0 otherwise — a transaction-local exclusive grant over a
    /// storage leaves its orecs alone (ADR-020 I.3).
    pub saved_version: u64,
    /// For an exclusive grant over a shared storage: where on the version clock the ordinary
    /// grants its holder lent on over the same cells last returned (§3.4.1; ADR-018's amendment on
    /// sub-leases of a storage). The holder's cells are `Granted`, a state without a version, so an
    /// attempt of the holder, or of a closed child it lent them to, learns of such a return here
    /// ([`AuthorityTables::cell_returned_since`]). A subdivision keeps its own positions.
    pub returned: ReturnPositions,
    /// The position of a transaction-compatible operation a transaction-local grant is held for
    /// (ADR-020 D.3: "position j", decided from the grant's holder): the decider of a verdict the
    /// grant gives another execution of its transaction ([`Grant::family_decider`]). `None` for an
    /// ordinary grant, for an operation's own grant held by its pid block and for the grant API's
    /// grant held by an attempt itself — the parent's, which do not change while the operation
    /// runs. Set by [`AuthorityTables::set_grant_position`] under the write lock of the
    /// acceptance that installs the grant (WS-A10.2's plans inside attempts).
    pub held_for: Option<(ScopeIdx, u32)>,
}

impl Grant {
    /// How this grant stands to an execution of process `pid` in the transaction `family`
    /// (`AuthorityContext::family`; ADR-020 I.1; ADR-019 F.3; §4.11.6: "An external execution,
    /// relative to a transaction-local grant, is an execution outside the outer transaction
    /// attempt containing that grant"): [`Locality::Ordinary`] for an ordinary grant;
    /// [`Locality::Family`] for a transaction-local grant of the execution's own transaction, or
    /// one `pid` holds — the holder is in its grant's family whatever its context says —;
    /// [`Locality::External`] for another transaction's.
    pub fn locality(&self, pid: u64, family: Option<AttemptId>) -> Locality {
        match self.class {
            GrantClass::Ordinary => Locality::Ordinary,
            GrantClass::TransactionLocal(age) if Some(age) == family || self.holds(pid) => {
                Locality::Family
            }
            GrantClass::TransactionLocal(_) => Locality::External,
        }
    }

    /// Whether this is a transaction-local grant of another transaction than `family` that `pid`
    /// does not hold ([`Grant::locality`] answers [`Locality::External`]): an exclusion that the
    /// execution coordinates with instead of failing (ADR-019 F.3; §4.16.6).
    pub fn is_external_local(&self, pid: u64, family: Option<AttemptId>) -> bool {
        self.locality(pid, family) == Locality::External
    }

    /// The decider of a verdict this transaction-local grant gives another execution of its
    /// transaction (ADR-020 D.3): the position it is held for ([`held_for`](Self::held_for)) —
    /// which precedes the member when the position does in its family, or its family hangs under
    /// one that does —, else the parent's (an operation's own grant, the grant API's grant of an
    /// attempt).
    pub fn family_decider(&self) -> Decider {
        match self.held_for {
            Some((scope, position)) => Decider::Position { scope, position },
            None => Decider::Parent,
        }
    }

    /// The pending count a wait for this grant registers in (ADR-020 I.5): its storage's for a
    /// grant over a whole `SharedStorage`, its footprint's otherwise, a range's of a storage too.
    pub fn pending_key(&self) -> PendingKey {
        match self.coverage {
            Coverage::SharedCells { storage, cells, .. } if cells.whole => {
                PendingKey::Storage(storage)
            }
            _ => PendingKey::Footprint(self.footprint),
        }
    }

    /// Whether the process `pid` holds this grant: its holder, or a pid of the block a grant held
    /// by an operation spans (ADR-018 B.7).
    pub fn holds(&self, pid: u64) -> bool {
        pid.wrapping_sub(self.holder.0) < u64::from(self.span.max(1))
    }
}

/// One request of a plan, resolved for acceptance (ADR-018 B.3 step 1): the borrow request's
/// mode and delegation, the footprint with its region and coverage, the designated holder.
///
/// A coverage holds oops (a range's target, a shared storage), which a collection moves: a
/// caller resolves its requests after the operation's last allocation before acceptance — the
/// descriptors they come from are rooted in the plan — or traces them ([`GrantRequest::trace`])
/// across its allocations. Once installed, a grant's oops are roots of the tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantRequest {
    /// Exclusive or read-only.
    pub kind: LeaseKind,
    /// Ordinary (transaction-local grants are M5's).
    pub class: GrantClass,
    /// What the holder may lend on.
    pub delegation: Delegation,
    /// The footprint the request names.
    pub footprint: FootprintId,
    /// The region the footprint's descriptor names (`REGION`); `None` for shared storage.
    pub region: Option<RegionId>,
    /// What the footprint covers.
    pub coverage: Coverage,
    /// The designated holder's pid.
    pub holder: Pid,
    /// The lease of the issuer's this request is delegated from: filled by validation (`None`
    /// when the issuer is the owner or the manager).
    pub parent: Option<LeaseIdx>,
    /// Whether the issuer is the manager of the shared storage the request covers (checked by
    /// the caller, which reads the storage object).
    pub manager: bool,
}

impl GrantRequest {
    /// Visits the oops the request's coverage holds (for a caller that keeps requests across an
    /// allocation).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.coverage.trace(visitor);
    }
}

/// Why a plan's requests were refused (B.3: before any effect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantRefusal {
    /// `OwnershipError`, `InvalidFootprint` or `BorrowConflict` (§4.11.4).
    pub category: ErrorCategory,
    /// The position of the refused request in the plan.
    pub request: usize,
    /// Why, for the message text.
    pub reason: &'static str,
    /// Set when no independent reason refuses the plan and only transaction-local grants of other
    /// transactions — or, for a transaction-local request, a pending count (ADR-020 I.5) — stand
    /// in its way (ADR-019 F.3; §4.16.6; slice WS-A9.3): the establishment coordinates instead of
    /// failing — an external one parks before acceptance and validates again from step 1 when
    /// woken, an attempt retries — and `category` (`BorrowConflict`) is only what a caller that
    /// cannot wait would report. `None` for every other refusal, a family grant's
    /// `OwnershipError` included (ADR-020 I.1).
    pub local: Option<LocalConflict>,
}

impl GrantRefusal {
    pub(crate) const fn new(
        category: ErrorCategory,
        request: usize,
        reason: &'static str,
    ) -> GrantRefusal {
        GrantRefusal {
            category,
            request,
            reason,
            local: None,
        }
    }

    /// The refusal of request `request` by transaction-local grants or a pending count alone
    /// (`local`).
    const fn coordinating(request: usize, local: LocalConflict) -> GrantRefusal {
        GrantRefusal {
            category: ErrorCategory::BorrowConflict,
            request,
            reason: match local {
                LocalConflict::Grant(_) => {
                    "a transaction-local grant of another transaction is live over the footprint (§4.16.6)"
                }
                LocalConflict::Pending(..) => {
                    "an external execution or an older transaction waits for a transaction-local grant over the footprint: no younger transaction-local grant over it until it has its verdict (§4.16.6, Progress)"
                }
            },
            local: Some(local),
        }
    }

    /// The refusal of request `request` by a transaction-local grant of the issuer's own
    /// transaction alone (ADR-020 I.1; §20.13, §4.15.6): `OwnershipError`, the verdict the
    /// issuer's own authority gives under the family grant's exclusion — never a coordination.
    const fn family(request: usize) -> GrantRefusal {
        GrantRefusal::new(
            ErrorCategory::OwnershipError,
            request,
            "a transaction-local grant of the same transaction excludes the footprint: within a transaction the accepted plan rules (§20.13, §4.15.6)",
        )
    }
}

/// What an establishment met when only transaction-local grants of other transactions, or a
/// pending count, refuse it (ADR-019 F.3; ADR-020 I.5; §4.16.6), and so what it waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalConflict {
    /// A live transaction-local grant of another transaction that the request overlaps
    /// incompatibly: an external establishment waits for its return (the lease's wait,
    /// `WaitReason::Access`); an establishing attempt retries and waits for it at its retry
    /// point (§4.16.6 option 3, "ordinary internal conflict handling").
    Grant(LeaseIdx),
    /// Fairness (ADR-020 I.5; D35, question 5), a transaction-local request only: it overlaps the
    /// pending count of this key, which an ordinary waiter or an older transaction holds; the
    /// establishing attempt retries, returning its grants, and its retry waits for the count
    /// (`RetryWait::Pending`), as long as somebody in it waits for the request's footprint, named
    /// beside the key. A storage's key is used at once, before any allocation moves it.
    Pending(PendingKey, FootprintId),
}

/// The transaction-local conflicts a plan's requests met beside the independent reasons, each the
/// first of its kind with its request (ADR-020 D.3's order: another transaction's grant, then a
/// family grant, then a pending count).
#[derive(Debug, Default)]
struct Met {
    /// Another transaction's grant (§4.16.6): the establishment coordinates.
    external: Option<(usize, LeaseIdx)>,
    /// A grant of the establishing transaction itself, with its decider (ADR-020 I.1).
    family: Option<(usize, Decider)>,
    /// A pending count holding a transaction-local request back (ADR-020 I.5).
    pending: Option<(usize, PendingKey)>,
}

/// Which rule an acceptance meets the pending counts by (ADR-020 I.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Acceptance {
    /// A plan's: a count it does not outrank refuses it ([`AuthorityTables::pending_conflict`]).
    Plan,
    /// The grant of a sequential lending to its next member
    /// ([`AuthorityTables::pending_regrant`]).
    Regrant,
}

/// Plans of at most this many requests that name at most this many parts together are checked pair by
/// pair, as every plan was before ADR-022 J row 4; above it the sweep of
/// [`AuthorityTables::validate_grants`] sorts their parts.
const PAIRWISE_DIRECT: usize = 16;

/// Whether `requests` are few enough for [`PAIRWISE_DIRECT`]. One request may name a union of any
/// size, so it is the parts that say how long a comparison of each with each takes.
fn few_parts(requests: &[GrantRequest]) -> bool {
    let mut named = 0;
    requests.len() <= PAIRWISE_DIRECT
        && requests.iter().all(|request| {
            for_each_part(&request.coverage, &mut |_| named += 1);
            named <= PAIRWISE_DIRECT
        })
}

/// Whether two requests of a plan clash where they overlap (§4.16.3): one of them lends
/// exclusively.
fn clash(a: &GrantRequest, b: &GrantRequest) -> bool {
    a.kind != LeaseKind::ReadOnly || b.kind != LeaseKind::ReadOnly
}

/// One range of positive length of a plan's request, as the pairwise check sweeps it.
#[derive(Clone, Copy, Debug)]
struct PlanRange {
    /// The object.
    target: Oop,
    /// The first slot.
    first: u32,
    /// One past the last slot.
    end: u64,
    /// The request's position in the plan.
    request: u32,
    /// Whether the request lends exclusively.
    exclusive: bool,
}

/// One subtree that a plan's request names. Sorted, those of one subdivision lie together, the ones lent
/// exclusively first, each in the order of the requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlanSubtree {
    /// The subdivision at its root.
    sub: SubdivisionId,
    /// Whether the request only reads.
    read_only: bool,
    /// The request's position in the plan.
    request: u32,
}

/// The room of a large plan's pairwise check (ADR-022 J row 4): its ranges, and per object swept
/// the ranges entered that may still meet a later one, every one and the exclusive ones, each a
/// min-heap of `(request, end)` by request; and the plan's holders, sorted to count each one's
/// grants ([`GrantTable::reserve_holders`]). [`AuthorityTables::reserve_grants`] secures it in
/// the table for [`AuthorityTables::install_grants`], whose check then allocates nothing (B.3
/// step 4); [`AuthorityTables::validate_grants`] fills a fresh one under the read lock.
#[derive(Debug, Default)]
pub(crate) struct PlanScratch {
    ranges: Vec<PlanRange>,
    entered: BinaryHeap<Reverse<(u32, u64)>>,
    exclusive: BinaryHeap<Reverse<(u32, u64)>>,
    /// A request's own entered ranges, set aside while the earliest other one is found.
    held: Vec<Reverse<(u32, u64)>>,
    /// The empty registrations the plan names, each with the request that names it and whether
    /// it lends exclusively: the duplicates among them have no location to meet at (§4.13.4).
    empty: Vec<(FootprintId, u32, bool)>,
    /// The subtrees the plan names, but for those without a member, which have no location either.
    subtrees: Vec<PlanSubtree>,
    /// What the issuer's loans cover, for a plan that lends many parts on.
    held_parts: SortedParts,
    /// What the request at hand covers, if that is many parts, for its comparison with the live grants.
    asked: SortedParts,
    /// The pids of the grants a plan installs, one per grant, sorted to count them.
    holders: Vec<u64>,
}

/// Parts of coverages, sorted, so that a part is looked up among them and not compared with each: those
/// of the loans that a plan's issuer holds, for what it lends on ([`AuthorityTables::may_lend_on`]), or
/// those of one request, for the live grants it may overlap. Every entry begins with the place of its
/// loan among the issuer's, 0 for a request.
#[derive(Debug, Default)]
struct SortedParts {
    /// Whether it has been filled for the plan.
    filled: bool,
    /// The subtrees.
    subtrees: Vec<(u32, SubdivisionId)>,
    /// The slots: the object, the first slot, and one past the last slot that this loan covers of the
    /// object with the parts that begin there or before.
    slots: Vec<(u32, Oop, u32, u64)>,
    /// Of a request: the subdivisions its parts lie in, and those around them.
    around: Vec<SubdivisionId>,
}

impl SortedParts {
    /// Forgets the last plan.
    fn clear(&mut self) {
        self.filled = false;
        self.subtrees.clear();
        self.slots.clear();
        self.around.clear();
    }

    /// Makes room for `parts` parts, with `around` subdivisions around them.
    fn reserve(&mut self, parts: usize, around: usize) {
        self.clear();
        self.subtrees.reserve(parts);
        self.slots.reserve(parts);
        self.around.reserve(around);
    }

    /// What `loans` cover, each with its place among the issuer's. Allocates nothing in the room that
    /// [`reserve`](Self::reserve) made for them.
    fn fill<'c>(&mut self, loans: impl Iterator<Item = (u32, &'c Coverage)>) {
        self.clear();
        for (loan, coverage) in loans {
            for_each_part(coverage, &mut |part| self.add(loan, part));
        }
        self.sort();
    }

    /// What `coverage`, a request's, has a location in: its parts but for the empty ones, which overlap
    /// nothing (§4.13.4). Allocates nothing in the room that [`reserve`](Self::reserve) made.
    fn fill_asked(&mut self, tables: &AuthorityTables, coverage: &Coverage) {
        self.clear();
        for_each_part(coverage, &mut |part| {
            let lies_in = tables.location_of(part);
            if lies_in.is_some() || Slots::of(part).is_some_and(|slots| slots.len > 0) {
                self.add(0, part);
            }
            let around = tables.subdivisions_around(lies_in);
            self.around.extend(around);
        });
        self.around.sort_unstable();
        self.around.dedup();
        self.sort();
    }

    fn add(&mut self, loan: u32, part: &Coverage) {
        match (Slots::of(part), part) {
            (Some(slots), _) => {
                let end = u64::from(slots.first) + u64::from(slots.len);
                self.slots.push((loan, slots.object, slots.first, end));
            }
            (None, Coverage::Subtree(sub) | Coverage::Fresh(sub)) => {
                self.subtrees.push((loan, *sub));
            }
            (None, _) => {}
        }
    }

    fn sort(&mut self) {
        self.filled = true;
        self.subtrees.sort_unstable();
        self.slots.sort_unstable();
        let mut furthest: Option<(u32, Oop, u64)> = None;
        for (loan, object, _, end) in &mut self.slots {
            if let Some((_, _, before)) = furthest.filter(|f| (f.0, f.1) == (*loan, *object)) {
                *end = before.max(*end);
            }
            furthest = Some((*loan, *object, *end));
        }
    }

    /// Whether `part`, which is no union, lies inside one part of the loan at `loan`, as
    /// [`AuthorityTables::coverage_contains`] says of the two.
    fn contains(&self, tables: &AuthorityTables, loan: u32, part: &Coverage) -> bool {
        if let Some(slots) = Slots::of(part) {
            #[cfg(test)]
            looked();
            let after = (self.slots)
                .partition_point(|s| (s.0, s.1, s.2) <= (loan, slots.object, slots.first));
            let end = u64::from(slots.first) + u64::from(slots.len);
            if (self.slots[..after].last())
                .is_some_and(|s| (s.0, s.1) == (loan, slots.object) && end <= s.3)
            {
                return true;
            }
        }
        self.has_around(tables, loan, part.subdivision())
    }

    /// Whether the subtrees at `loan` have `sub` or a subdivision around it.
    fn has_around(&self, tables: &AuthorityTables, loan: u32, sub: Option<SubdivisionId>) -> bool {
        (tables.subdivisions_around(sub))
            .any(|sub| self.subtrees.binary_search(&(loan, sub)).is_ok())
    }

    /// Whether the request overlaps `part`, a live grant's, as [`AuthorityTables::coverages_overlap`]
    /// says of the two: in a slot, or because one lies in the subtree of the other.
    fn overlaps(&self, tables: &AuthorityTables, part: &Coverage) -> bool {
        #[cfg(test)]
        looked();
        let meets = match Slots::of(part) {
            Some(slots) => {
                let end = u64::from(slots.first) + u64::from(slots.len);
                let before =
                    (self.slots).partition_point(|s| (s.1, u64::from(s.2)) < (slots.object, end));
                slots.len > 0
                    && (self.slots[..before].last())
                        .is_some_and(|s| s.1 == slots.object && u64::from(slots.first) < s.3)
            }
            None => {
                (tables.subtree_of(part)).is_some_and(|sub| self.around.binary_search(&sub).is_ok())
            }
        };
        meets || self.has_around(tables, 0, tables.location_of(part))
    }
}

impl PlanScratch {
    /// Room for a plan of `ranges` range parts, at most `widest` of them in one request, and
    /// `subtrees` other parts, that names `empty` empty registrations.
    fn reserve(&mut self, ranges: usize, widest: usize, subtrees: usize, empty: usize) {
        self.subtrees.clear();
        self.subtrees.reserve(subtrees);
        self.empty.clear();
        self.empty.reserve(empty);
        self.ranges.clear();
        self.entered.clear();
        self.exclusive.clear();
        self.held.clear();
        self.ranges.reserve(ranges);
        self.entered.reserve(ranges);
        self.exclusive.reserve(ranges);
        self.held.reserve(widest);
    }
}

/// The earliest request, other than `request`, of the ranges in `heap` that end past slot
/// `first` — those that meet a range starting there, every range in `heap` having started at or
/// before it. The tops that end at or before `first` leave for good: an object's sweep only moves
/// to later slots. A request's own ranges are set aside in `held` and pushed back, within the room
/// they took: allocation-free.
fn earliest_entered(
    heap: &mut BinaryHeap<Reverse<(u32, u64)>>,
    first: u32,
    request: u32,
    held: &mut Vec<Reverse<(u32, u64)>>,
) -> Option<u32> {
    let mut earliest = None;
    while let Some(&Reverse((other, end))) = heap.peek() {
        if end <= u64::from(first) {
            heap.pop();
        } else if other == request {
            held.extend(heap.pop());
        } else {
            earliest = Some(other);
            break;
        }
    }
    for own in held.drain(..) {
        heap.push(own);
    }
    earliest
}

/// The earliest request, other than `request`, that names the subtree at `sub` in the sorted `subtrees`
/// and clashes with it where they overlap ([`clash`]).
fn earliest_subtree(
    subtrees: &[PlanSubtree],
    sub: SubdivisionId,
    request: u32,
    read_only: bool,
) -> Option<u32> {
    #[cfg(test)]
    looked();
    let first = |others_read: bool| {
        let run = (sub, others_read);
        let start = subtrees.partition_point(|s| (s.sub, s.read_only) < run);
        (subtrees[start..].iter())
            .take_while(|s| (s.sub, s.read_only) == run)
            .map(|s| s.request)
            .find(|&other| other != request)
    };
    match (first(false), (!read_only).then(|| first(true)).flatten()) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The slow path's admission (ADR-018 B.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Ownership (the owner or the active turn of the owning actor), or the shared domain: the
    /// barrier caches it for the operation as before.
    Owner,
    /// A lease of the context admits the access to storage of `domain`: a read verdict is
    /// cached; a write is never cached, and its stored value must pass
    /// `boundary::validate(.., Recipient::Owner(domain), ..)` before the store (B.4 step 5).
    Lease(Domain),
    /// The subdivision has live range grants (B.4 step 4): this one access is admitted, decided
    /// for its object and slots, and nothing is cached. `Some(domain)` when a lease of the
    /// context admitted it — a write then validates its stored value as under [`Verdict::Lease`].
    RangeChecked(Option<Domain>),
    /// An object of a shared region of ordinary objects (§4.14.5; ADR-019 J.3, J.6): every slot
    /// is a shared location, so the barrier performs the access through the mode's shared
    /// accessors (`AccessMode::read_shared`, `write_shared`) and validates a stored reference for
    /// repeated sharing first (`Recipient::Shared`, J.4). `cached`: no live grant covers the
    /// subdivision, so the barrier keeps the verdict in its third set
    /// (`AuthorityContext::cache_sh`), never in the other two; otherwise a grant covers it and
    /// this one access is admitted, decided per access and never cached (J.6) — the holder of a
    /// covering lease, or any execution the covering grants do not suspend.
    Shared {
        /// Whether the barrier may cache the verdict in `cache_sh`.
        cached: bool,
    },
}

impl Verdict {
    /// The domain a write under this verdict stores into when a lease admitted it (B.4 step 5),
    /// `None` under ownership and for a shared region's object, whose stores are validated for
    /// repeated sharing instead (ADR-019 J.4).
    pub fn lease_domain(self) -> Option<Domain> {
        match self {
            Verdict::Owner | Verdict::Shared { .. } => None,
            Verdict::Lease(domain) => Some(domain),
            Verdict::RangeChecked(domain) => domain,
        }
    }
}

/// Who lends storage that a structural operation — a registration, an unregistration, a resize,
/// a completion — would change ([`AuthorityTables::storage_lent_by`],
/// [`AuthorityTables::footprint_lent_by`]; ADR-018 C.8, ADR-019 F.3; §4.16.6, "registration,
/// unregistration, or structural modification").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lent {
    /// Nothing lends it.
    No,
    /// An ordinary grant: the operation refuses with `BorrowConflict`, an independent reason.
    Ordinary,
    /// Only transaction-local grants of other transactions, this one among them: the operation is
    /// otherwise authorized and waits for its return (§4.16.6).
    Local(LeaseIdx),
    /// Only transaction-local grants of the operating execution's own transaction, this one
    /// among them — its family's (ADR-020 I.1): `OwnershipError`, decided after every other
    /// reason (D.3).
    Family(LeaseIdx),
}

impl Lent {
    /// The classification of `grants` for the context `ctx` (every grant ordinary for `None`), in
    /// ADR-020 D.3's order: an ordinary grant first, then another transaction's, then the
    /// family's.
    fn of<'a>(grants: impl Iterator<Item = &'a Grant>, ctx: Option<&AuthorityContext>) -> Lent {
        let mut lent = LentBy::default();
        for g in grants {
            if lent.add(g, ctx).is_break() {
                return Lent::Ordinary;
            }
        }
        lent.lent()
    }
}

/// [`Lent`]'s classification accumulated grant by grant, so that a region's list and the range
/// index (ADR-022 J row 4) feed one verdict without collecting the grants.
#[derive(Default)]
struct LentBy {
    /// The first transaction-local grant of another transaction met.
    external: Option<LeaseIdx>,
    /// The first transaction-local grant of the context's own transaction met.
    family: Option<LeaseIdx>,
}

impl LentBy {
    /// Adds a grant that lends the storage: breaks at an ordinary one — or any one for a check
    /// without a context —, which decides [`Lent::Ordinary`] whatever else lends it.
    fn add(&mut self, g: &Grant, ctx: Option<&AuthorityContext>) -> ControlFlow<()> {
        match ctx.map(|ctx| g.locality(ctx.pid, ctx.family)) {
            Some(Locality::External) => {
                self.external.get_or_insert(g.lease);
            }
            Some(Locality::Family) => {
                self.family.get_or_insert(g.lease);
            }
            Some(Locality::Ordinary) | None => return ControlFlow::Break(()),
        }
        ControlFlow::Continue(())
    }

    /// The verdict once every lender was added and none was ordinary: another transaction's
    /// first, then the family's.
    fn lent(self) -> Lent {
        match (self.external, self.family) {
            (Some(lease), _) => Lent::Local(lease),
            (None, Some(lease)) => Lent::Family(lease),
            (None, None) => Lent::No,
        }
    }
}

/// How the live grants over a `SharedStorage` treat one access to its cells
/// ([`AuthorityTables::shared_verdict`]; ADR-018 B.5, ADR-019 I.1, F.3; ADR-020 I.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedVerdict {
    /// No grant suspends it.
    Admitted,
    /// A live ordinary grant suspends it: `AccessSuspended`, or the waiting forms' queued wait
    /// (I.1–I.2).
    Suspended,
    /// Only the transaction-local grants of other transactions exclude it, `lease` among them
    /// (§4.16.6; F.3, WS-A9.3): an external access waits in the storage's queue, an attempt
    /// retries and waits at its retry point.
    Coordinate(LeaseIdx),
    /// Only transaction-local grants of the accessor's own transaction exclude it, `lease` among
    /// them (ADR-020 I.1; §20.13, §4.15.6): `OwnershipError`, the verdict the accessor's own
    /// authority gives under the family grant's exclusion — never `AccessSuspended`, which is an
    /// ordinary grant's (ADR-019 I.1). An M6b candidate meeting a preceding position's grant waits
    /// for its turn instead (J.3, WS-F4.2).
    Family(LeaseIdx),
}

/// What a queued waiting access depends on (ADR-019 I.4; Foundation §31), as
/// [`AuthorityTables::access_dependency`] answers it for the wait-chain diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDependency {
    /// The holders of the ordinary grants that suspend the access (for a grant held by an
    /// operation's pid block, its first pid), in grant order: a known edge to each.
    Holders(Vec<Pid>),
    /// No grant suspends the access itself; it waits for its turn behind this process, whose
    /// earlier access to the same slot none suspends either (§4.14.2): a known edge to it.
    Behind(Pid),
    /// Nothing known: the access is about to proceed, or no longer queued.
    Unknown,
}

/// The slots of one object an access touches (ADR-018 B.4 step 4), asked for only when its
/// subdivision has live range grants: the object, confirmed by identity, the logical indexed
/// slots `first..first + len` (0-based) and whether named slots are touched too — ranges cover
/// indexed slots only, so a named slot is governed by the subdivision's verdict alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotProbe {
    /// The object.
    pub target: Oop,
    /// Its identity hash.
    pub hash: u32,
    /// The first logical indexed slot.
    pub first: u32,
    /// How many indexed slots (0: none).
    pub len: u32,
    /// Whether named slots are touched.
    pub named: bool,
}

impl SlotProbe {
    /// The probe of the one slot `slot` of `target`, numbered as [`first`](Self::first) is.
    pub const fn of_slot(target: Oop, hash: u32, slot: u32) -> SlotProbe {
        SlotProbe {
            target,
            hash,
            first: slot,
            len: 1,
            named: false,
        }
    }
}

/// What an access to an object of a shared region waits for inside a waiting-access selection
/// ([`AuthorityTables::awaited`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awaited {
    /// The return of a grant.
    Grant {
        /// Its lease.
        lease: LeaseIdx,
        /// The slot at which the access waits, numbered as [`SlotProbe::first`] is.
        slot: u32,
    },
    /// Nothing: the accessing execution or a structured ancestor holds a grant that suspends the access,
    /// which cannot return before the access has ended; or its object is in no shared region. The access
    /// signals `AccessSuspended` at once.
    AtOnce,
    /// Nothing: no ordinary grant suspends the access any more.
    Nothing,
}

/// The [`SlotProbe`] of one access, computed at most once: the decision and, for a refusal, its
/// classification (ADR-019 I.1) both ask for it, and the barrier's probe reads the class table.
struct LazyProbe<F> {
    make: Option<F>,
    value: Option<Option<SlotProbe>>,
}

impl<F: FnOnce() -> Option<SlotProbe>> LazyProbe<F> {
    fn new(make: F) -> LazyProbe<F> {
        LazyProbe {
            make: Some(make),
            value: None,
        }
    }

    /// The probe, computed at the first call.
    fn get(&mut self) -> Option<SlotProbe> {
        if let Some(value) = self.value {
            return value;
        }
        let value = self.make.take().and_then(|make| make());
        self.value = Some(value);
        value
    }
}

type GrantMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;

/// The grants of the authority tables (ADR-018 B.2; ADR-002's "grant tree", as ADR-022 J row 4
/// amends it): by lease; per region the live grants with a part that is not a range — a short
/// list per region —; the range part of every live grant in the range index, one tree per target
/// identity hash ordered by first slot (each part confirmed by the target its grant holds: a
/// hash alone is not unique); the grants per holder. Grant entries hold oops (range targets,
/// shared storages): roots of the tables; the index holds none.
#[derive(Debug, Default)]
pub(crate) struct GrantTable {
    by_lease: GrantMap<LeaseIdx, Grant>,
    /// The live grants over each region's storage with a part that is not a range — a subtree,
    /// fresh storage, a whole region, a union with such a part — by region id: what the slow
    /// path walks for a subdivision (B.4 steps 2–3). A grant of ranges only is in no list
    /// ([`Coverage::only_ranges`]; ADR-022 J row 4): a family of range grants over one object
    /// leaves the list as short as the region's subtree grants.
    by_region: GrantMap<u64, Vec<LeaseIdx>>,
    /// Every range part of every live grant, a listed grant's included, by its target's identity
    /// hash and ordered by first slot (B.2, B.4 step 4; ADR-022 J row 4), and among them the cells of
    /// the grants over shared storages, by the storage's.
    ranges: RangeIndex,
    /// How many live grants of ranges only each region has (in no list of `by_region`): whether
    /// [`AuthorityTables::region_has_grants`] holds, and whether the rare paths that need every
    /// grant of the region — a subtree request beside lent ranges, the diagnostics, an
    /// unregistration — walk the grants by lease for them.
    ranged: GrantMap<u64, u32>,
    /// The live grants of each holder, by pid (`validate_result`'s borrow coverage, B.4).
    by_holder: GrantMap<u64, Vec<LeaseIdx>>,
    /// The live grants over shared storages (B.5): they have no region. For the rare walks; those
    /// over a cell the range index finds.
    shared: Vec<LeaseIdx>,
    /// The live grants held by an operation's pid block (`span > 1`, B.7): found for any pid of
    /// the block by [`AuthorityTables::grants_held_by`].
    blocks: Vec<LeaseIdx>,
    /// How many live grants are transaction-local (ADR-019 F.3; slice WS-A9.3): a refusal looks
    /// for a transaction-local exclusion, and an establishment for a transaction-local
    /// conflict, only while one lives, so ordinary execution pays one load per refusal.
    local: usize,
    /// The room of a large plan's pairwise check at its acceptance
    /// ([`AuthorityTables::install_grants`]), which [`AuthorityTables::reserve_grants`] secures so
    /// that the check allocates nothing (B.3 step 4; ADR-022 J row 4).
    scratch: PlanScratch,
}

impl GrantTable {
    /// Whether a transaction-local grant lives (ADR-019 F.3).
    pub(crate) fn has_local(&self) -> bool {
        self.local > 0
    }

    /// The grant of `lease`, if it is installed.
    pub(crate) fn get(&self, lease: LeaseIdx) -> Option<&Grant> {
        self.by_lease.get(&lease)
    }

    /// The grant of `lease`, mutably, if it is installed.
    pub(crate) fn get_mut(&mut self, lease: LeaseIdx) -> Option<&mut Grant> {
        self.by_lease.get_mut(&lease)
    }

    /// The live grants over `region`'s storage with a part that is not a range (ADR-022 J row 4):
    /// every grant that covers a subdivision — a whole region's included —, a union's with ranges
    /// too; a grant of ranges only is found through [`visit_ranges_over`](Self::visit_ranges_over).
    pub(crate) fn subtrees_of(&self, region: RegionId) -> &[LeaseIdx] {
        self.by_region.get(&region.0).map_or(&[], Vec::as_slice)
    }

    /// How many live grants of ranges only `region` has (ADR-022 J row 4).
    pub(crate) fn ranged_in(&self, region: RegionId) -> u32 {
        self.ranged.get(&region.0).copied().unwrap_or(0)
    }

    /// The live grants of ranges only over `region`'s storage, in no order: a walk over every
    /// grant, for the rare paths that need them all (ADR-022 J row 4).
    fn ranged_of(&self, region: RegionId) -> impl Iterator<Item = &Grant> {
        self.by_lease
            .values()
            .filter(move |g| g.region == Some(region) && g.coverage.only_ranges())
    }

    /// Visits the live grants with a range part over `probe`'s object that shares a slot with
    /// the access — `range_overlaps`' rule: a part of positive length meeting the slots
    /// `first..first + len`, or for an access that touches the named slots any part over them
    /// (from `NAMED_SLOTS` on, ADR-018 C.7) —, once per such part, until `f` breaks (ADR-022 J
    /// row 4; B.4 step 4). The range index finds the parts of the object's identity hash over
    /// those slots in O(log n + m); each is confirmed against the target its grant holds, since
    /// two live objects may share a hash.
    pub(crate) fn visit_ranges_over<'a, B>(
        &'a self,
        probe: &SlotProbe,
        f: &mut impl FnMut(&'a Grant) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        self.visit_parts_over(probe, &mut |g, _| f(g))
    }

    /// [`visit_ranges_over`](Self::visit_ranges_over) with the part that lies over the slots.
    fn visit_parts_over<'a, B>(
        &'a self,
        probe: &SlotProbe,
        f: &mut impl FnMut(&'a Grant, &'a Coverage) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let by_lease: &'a GrantMap<LeaseIdx, Grant> = &self.by_lease;
        let mut each = |node: &RangeNode| {
            let grant = by_lease.get(&node.lease);
            match grant.and_then(|g| Some((g, part_over(&g.coverage, node.part, probe.target)?))) {
                Some((g, part)) => f(g, part),
                None => ControlFlow::Continue(()),
            }
        };
        if probe.len > 0 {
            let first = u64::from(probe.first);
            self.ranges.visit_overlapping(
                probe.hash,
                first,
                first + u64::from(probe.len),
                &mut each,
            )?;
        }
        if probe.named {
            self.ranges
                .visit_from(probe.hash, crate::fresh::NAMED_SLOTS, &mut each)?;
        }
        ControlFlow::Continue(())
    }

    /// Whether a live grant with a range part over `probe`'s slots ([`visit_ranges_over`]'s)
    /// satisfies `pred`.
    ///
    /// [`visit_ranges_over`]: Self::visit_ranges_over
    pub(crate) fn any_range_over(
        &self,
        probe: &SlotProbe,
        mut pred: impl FnMut(&Grant) -> bool,
    ) -> bool {
        self.visit_ranges_over(probe, &mut |g| {
            if pred(g) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    /// The first live grant, in the range index's order, with a range part over `probe`'s slots
    /// ([`visit_ranges_over`]'s) that satisfies `pred`.
    ///
    /// [`visit_ranges_over`]: Self::visit_ranges_over
    pub(crate) fn find_range_over<'a>(
        &'a self,
        probe: &SlotProbe,
        mut pred: impl FnMut(&Grant) -> bool,
    ) -> Option<&'a Grant> {
        match self.visit_ranges_over(probe, &mut |g: &'a Grant| {
            if pred(g) {
                ControlFlow::Break(g)
            } else {
                ControlFlow::Continue(())
            }
        }) {
            ControlFlow::Break(g) => Some(g),
            ControlFlow::Continue(()) => None,
        }
    }

    /// Whether a live grant has a range part of positive length over `target` (identity hash
    /// `hash`), wherever its slots lie: fresh storage's completion check (ADR-018 C.8; §4.23.7).
    pub(crate) fn names_object(&self, hash: u32, target: Oop) -> bool {
        self.ranges
            .visit_overlapping(
                hash,
                0,
                u64::MAX,
                &mut |node| match self.by_lease.get(&node.lease) {
                    Some(g) if part_over(&g.coverage, node.part, target).is_some() => {
                        ControlFlow::Break(())
                    }
                    _ => ControlFlow::Continue(()),
                },
            )
            .is_break()
    }

    /// The live grants over shared storages.
    pub(crate) fn of_shared(&self) -> &[LeaseIdx] {
        &self.shared
    }

    /// The live grants held by `pid`.
    pub(crate) fn held_by(&self, pid: u64) -> &[LeaseIdx] {
        self.by_holder.get(&pid).map_or(&[], Vec::as_slice)
    }

    /// Forgets the lists of `region`, which retires: no grant names it any more, and none will.
    pub(crate) fn forget_region(&mut self, region: RegionId) {
        let listed = self.by_region.remove(&region.0);
        let ranged = self.ranged.remove(&region.0);
        debug_assert!(
            listed.is_none_or(|l| l.is_empty()) && ranged.is_none_or(|n| n == 0),
            "a region with a live grant never retires"
        );
    }

    /// Whether no grant lives.
    pub(crate) fn is_empty(&self) -> bool {
        let empty = self.by_lease.is_empty();
        debug_assert!(
            !empty || self.ranges.len() == 0,
            "every range part the index holds belongs to a live grant"
        );
        empty
    }

    /// Secures room for `n` more grants over `region` (allocation leases' grants, ADR-018 C.1;
    /// WS-A8), so that [`insert`](Self::insert) allocates nothing; their holders' lists are
    /// [`reserve_holders`](Self::reserve_holders)'.
    pub(crate) fn reserve_entries(&mut self, n: usize, region: Option<RegionId>) {
        self.by_lease.reserve(n);
        if let Some(region) = region {
            self.by_region.entry(region.0).or_default().reserve(n);
        }
    }

    /// Secures each holder's list room for the grants about to be installed, `holders` naming
    /// one pid per grant (a holder as often as it holds): each list by its own count (ADR-022 J
    /// row 4) — M4 reserved the plan's length in every holder's list, the square of a family's
    /// size when each member holds one grant. Counts by sorting the pids in the scratch's room,
    /// so that a second call for the same grants — the acceptance's top-up — allocates nothing.
    pub(crate) fn reserve_holders(&mut self, holders: impl Iterator<Item = u64>) {
        let mut pids = std::mem::take(&mut self.scratch.holders);
        pids.clear();
        pids.extend(holders);
        pids.sort_unstable();
        for run in pids.chunk_by(|a, b| a == b) {
            self.by_holder.entry(run[0]).or_default().reserve(run.len());
        }
        self.scratch.holders = pids;
    }

    /// Installs a grant that covers no range (an allocation lease's fresh storage, ADR-018 C.1;
    /// WS-A8) under its lease, region and holder. Allocates nothing after
    /// [`reserve_entries`](Self::reserve_entries).
    pub(crate) fn insert(&mut self, mut grant: Grant) {
        debug_assert!(!grant.coverage.has_ranges(), "ranges are install_grants'");
        if matches!(grant.class, GrantClass::TransactionLocal(_)) {
            self.local += 1;
        }
        if grant.region.is_some() {
            self.list(&mut grant);
        }
        self.by_holder
            .entry(grant.holder.0)
            .or_default()
            .push(grant.lease);
        self.by_lease.insert(grant.lease, grant);
    }

    /// Enters `grant` in the list of its region or of the shared storages.
    fn list(&mut self, grant: &mut Grant) {
        let list = match grant.region {
            Some(region) => self.by_region.entry(region.0).or_default(),
            None => &mut self.shared,
        };
        grant.place = list.len() as u32;
        list.push(grant.lease);
    }

    /// Takes `grant` out of that list, where the last one takes its place. Allocates nothing.
    fn unlist(&mut self, grant: &Grant) {
        let list = match grant.region {
            Some(region) => self.by_region.get_mut(&region.0),
            None => Some(&mut self.shared),
        };
        let Some(list) = list else {
            return;
        };
        let at = grant.place as usize;
        debug_assert_eq!(list.get(at), Some(&grant.lease), "a grant knows its place");
        list.swap_remove(at);
        if let Some(moved) = list.get(at)
            && let Some(moved) = self.by_lease.get_mut(moved)
        {
            moved.place = grant.place;
        }
    }

    /// Visits every oop the grants hold.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        if open_plan::is_open() {
            return self.trace_translating(visitor);
        }
        for grant in self.by_lease.values_mut() {
            grant.coverage.trace(visitor);
        }
    }

    /// [`trace`](Self::trace) in the one visit of a change of a class's layout (§28.3): the range
    /// index, which keys a part by its first slot, follows the parts that get another number.
    fn trace_translating(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let GrantTable {
            by_lease, ranges, ..
        } = self;
        let place = |part: &Coverage| match part {
            Coverage::Range {
                hash, first, len, ..
            } => Some((*hash, *first, *len)),
            _ => None,
        };
        for grant in by_lease.values_mut() {
            let before: Vec<_> = grant.coverage.flat_parts().iter().map(place).collect();
            grant.coverage.trace(visitor);
            let after = grant.coverage.flat_parts().iter().map(place);
            for (k, (was, is)) in before.into_iter().zip(after).enumerate() {
                let (Some((hash, old, _)), Some((_, first, len))) = (was, is) else {
                    continue;
                };
                if was != is {
                    let removed = ranges.remove(hash, old, grant.lease, k as u32);
                    debug_assert!(removed, "the index holds every range part of a live grant");
                    ranges.insert(hash, first, len, grant.lease, k as u32);
                }
            }
        }
    }
}

/// Calls `f` for every range part of `coverage`.
fn for_each_range(coverage: &Coverage, f: &mut dyn FnMut(&Coverage)) {
    for_each_part(coverage, &mut |part| {
        if matches!(part, Coverage::Range { .. }) {
            f(part);
        }
    });
}

/// A part of a coverage that names slots of one object: a range, or cells of a shared storage. What the
/// range index has of a grant.
#[derive(Clone, Copy, Debug)]
struct Slots {
    /// The object, or the storage.
    object: Oop,
    /// Its identity hash.
    hash: u32,
    first: u32,
    len: u32,
    /// The subdivision of a range's object; a storage has none.
    sub: Option<SubdivisionId>,
}

impl Slots {
    /// The slots of `part`, which is no union; `None` for one that names no slots.
    fn of(part: &Coverage) -> Option<Slots> {
        match *part {
            Coverage::Range {
                target,
                hash,
                first,
                len,
                sub,
                ..
            } => Some(Slots {
                object: target,
                hash,
                first,
                len,
                sub: Some(sub),
            }),
            Coverage::SharedCells {
                storage,
                hash,
                cells,
            } => Some(Slots {
                object: storage,
                hash,
                first: cells.first,
                len: cells.len,
                sub: None,
            }),
            _ => None,
        }
    }

    /// What finds the grants over these slots in the range index.
    fn probe(&self) -> SlotProbe {
        SlotProbe {
            target: self.object,
            hash: self.hash,
            first: self.first,
            len: self.len,
            named: false,
        }
    }
}

/// Calls `f` for every part of `coverage` that names slots.
fn for_each_slots(coverage: &Coverage, f: &mut dyn FnMut(Slots)) {
    for_each_part(coverage, &mut |part| {
        if let Some(slots) = Slots::of(part) {
            f(slots);
        }
    });
}

/// Calls `f` for every part of `coverage` that is not a union.
pub(crate) fn for_each_part(coverage: &Coverage, f: &mut dyn FnMut(&Coverage)) {
    match coverage {
        Coverage::Union(parts) => parts.iter().for_each(|p| for_each_part(p, f)),
        _ => {
            #[cfg(test)]
            looked();
            f(coverage)
        }
    }
}

/// Calls `f` for every part of a live grant's `coverage` that names slots, with its number in the range
/// index.
fn for_each_numbered(coverage: &Coverage, f: &mut dyn FnMut(u32, Slots)) {
    for (n, part) in coverage.flat_parts().iter().enumerate() {
        #[cfg(test)]
        looked();
        if let Some(slots) = Slots::of(part) {
            f(n as u32, slots);
        }
    }
}

/// The part `n` of a live grant's `coverage`, which a node of the range index names (ADR-022 J row 4),
/// if it is over `target`: the node was found by its target's identity hash, which another object may
/// share (B.2).
fn part_over(coverage: &Coverage, n: u32, target: Oop) -> Option<&Coverage> {
    #[cfg(test)]
    looked();
    let part = coverage.flat_parts().get(n as usize)?;
    (Slots::of(part)?.object == target).then_some(part)
}

/// Whether a range part of `coverage` contains every slot `probe` touches (none of them named).
fn range_contains(coverage: &Coverage, probe: &SlotProbe) -> bool {
    let mut found = false;
    for_each_range(coverage, &mut |part| {
        if let Coverage::Range {
            target, first, len, ..
        } = part
            && *target == probe.target
            && *first <= probe.first
            && u64::from(probe.first) + u64::from(probe.len) <= u64::from(*first) + u64::from(*len)
        {
            found = true;
        }
    });
    found && probe.len > 0 && !probe.named
}

/// Whether a range part of `coverage` shares a slot with `probe` (identity-confirmed).
fn range_overlaps(coverage: &Coverage, probe: &SlotProbe) -> bool {
    let mut found = false;
    for_each_range(coverage, &mut |part| {
        if let Coverage::Range {
            target, first, len, ..
        } = part
            && *target == probe.target
            && *len > 0
            && ((probe.len > 0
                && u64::from(*first) < u64::from(probe.first) + u64::from(probe.len)
                && u64::from(probe.first) < u64::from(*first) + u64::from(*len))
                // An access to the whole object touches every named slot, which a temporary
                // footprint over named slots covers from `NAMED_SLOTS` on (C.7; WS-A8).
                || (probe.named && *first >= crate::fresh::NAMED_SLOTS))
        {
            found = true;
        }
    });
    found
}

/// Whether `kind` permits `op` to its holder.
fn mode_permits(kind: LeaseKind, op: Access) -> bool {
    match kind {
        LeaseKind::Exclusive | LeaseKind::Allocation => true,
        LeaseKind::ReadOnly => op == Access::Read,
    }
}

/// Whether grant `g` suspends `op` by `pid` over the storage it covers (§4.15.4–4.15.5): an
/// exclusive grant to another holder suspends everything, a read-only grant every write.
fn suspends(g: &Grant, pid: u64, op: Access) -> bool {
    match g.kind {
        LeaseKind::Exclusive | LeaseKind::Allocation => !g.holds(pid),
        LeaseKind::ReadOnly => op == Access::Write,
    }
}

/// Whether `ctx` holds grant `g`: as its holder or a pid of its block, with the lease in its
/// context.
fn holds_in(g: &Grant, ctx: &AuthorityContext) -> bool {
    g.holds(ctx.pid) && ctx.leases.contains(&g.lease)
}

/// Which live grants a decision of the slow path consults (ADR-019 F.3, slice WS-A9.3; ADR-020
/// I.1, D.3, slice WS-A10.1): the classification of a refusal asks the decision again over fewer
/// grants, in D.3's order of the reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Consulted {
    /// Every live grant: the verdict itself.
    All,
    /// The ordinary grants only: whether the access is *otherwise authorized* (§4.16.6, "with the
    /// transaction-local exclusions removed") — refused here, an independent reason decides.
    Ordinary,
    /// Every live grant but the context's family's ([`Locality::Family`]): refused here and
    /// admitted over the ordinary grants, another transaction's grant excludes the access;
    /// admitted here, a family grant does (ADR-020 I.1).
    WithoutFamily,
}

impl Consulted {
    /// Whether this decision consults `g` for an execution of `ctx`.
    fn consults(self, g: &Grant, ctx: &AuthorityContext) -> bool {
        self.consults_locality(g.locality(ctx.pid, ctx.family))
    }

    /// Whether this decision consults an exclusion of `locality` — a grant's, or a live
    /// fresh-storage holder's (`AuthorityTables::fresh_locality`; ADR-020 H.2, slice WS-A10.2).
    pub(crate) fn consults_locality(self, locality: Locality) -> bool {
        match self {
            Consulted::All => true,
            Consulted::Ordinary => locality == Locality::Ordinary,
            Consulted::WithoutFamily => locality != Locality::Family,
        }
    }

    /// Whether `g`, if consulted, suspends `op` by `ctx` ([`suspends`]).
    fn suspends(self, g: &Grant, ctx: &AuthorityContext, op: Access) -> bool {
        self.consults(g, ctx) && suspends(g, ctx.pid, op)
    }
}

impl AuthorityTables {
    /// Whether `sub` is `ancestor` or lies beneath it in its region's subdivision tree.
    pub fn sub_within(&self, sub: SubdivisionId, ancestor: SubdivisionId) -> bool {
        let mut at = Some(sub);
        while let Some(s) = at {
            if s == ancestor {
                return true;
            }
            at = self.subdivision(s.tag()).and_then(|r| r.parent);
        }
        false
    }

    /// Whether some of `object`'s storage (tagged `tag`, identity hash `hash`) lies in what
    /// grant `g` covers: a subtree containing its subdivision, or a range of it (the borrow
    /// coverage of `validate_result`, ADR-018 B.4).
    pub(crate) fn grant_covers_object(
        &self,
        g: &Grant,
        tag: mt_core::Tag,
        object: Oop,
        hash: u32,
    ) -> bool {
        let probe = SlotProbe {
            target: object,
            hash,
            first: 0,
            len: u32::MAX,
            named: false,
        };
        self.covers_sub(&g.coverage, SubdivisionId(tag.0)) || range_overlaps(&g.coverage, &probe)
    }

    /// Whether `coverage` covers every object of subdivision `sub` (a subtree containing it).
    fn covers_sub(&self, coverage: &Coverage, sub: SubdivisionId) -> bool {
        #[cfg(test)]
        looked();
        match coverage {
            Coverage::Subtree(s) | Coverage::Fresh(s) => self.sub_within(sub, *s),
            Coverage::Union(parts) => parts.iter().any(|p| self.covers_sub(p, sub)),
            Coverage::Range { .. } | Coverage::SharedCells { .. } => false,
        }
    }

    /// Whether two coverages share a logical location (§4.13.4). A zero-length range and a
    /// subregion without a member have none, so nothing overlaps them ("Empty footprints").
    pub fn coverages_overlap(&self, a: &Coverage, b: &Coverage) -> bool {
        #[cfg(test)]
        looked();
        match (a, b) {
            (Coverage::Union(parts), other) | (other, Coverage::Union(parts)) => {
                parts.iter().any(|p| self.coverages_overlap(p, other))
            }
            (
                Coverage::Subtree(x) | Coverage::Fresh(x),
                Coverage::Subtree(y) | Coverage::Fresh(y),
            ) => {
                !(self.is_memberless(*x) || self.is_memberless(*y))
                    && (self.sub_within(*x, *y) || self.sub_within(*y, *x))
            }
            (Coverage::Subtree(x) | Coverage::Fresh(x), Coverage::Range { sub, len, .. })
            | (Coverage::Range { sub, len, .. }, Coverage::Subtree(x) | Coverage::Fresh(x)) => {
                *len > 0 && self.sub_within(*sub, *x)
            }
            (
                Coverage::Range {
                    target: t1,
                    first: f1,
                    len: l1,
                    ..
                },
                Coverage::Range {
                    target: t2,
                    first: f2,
                    len: l2,
                    ..
                },
            ) => {
                t1 == t2
                    && *l1 > 0
                    && *l2 > 0
                    && u64::from(*f1) < u64::from(*f2) + u64::from(*l2)
                    && u64::from(*f2) < u64::from(*f1) + u64::from(*l1)
            }
            (
                Coverage::SharedCells {
                    storage: s1,
                    cells: c1,
                    ..
                },
                Coverage::SharedCells {
                    storage: s2,
                    cells: c2,
                    ..
                },
            ) => s1 == s2 && c1.overlaps(*c2),
            (Coverage::SharedCells { .. }, _) | (_, Coverage::SharedCells { .. }) => false,
        }
    }

    /// Whether the execution of `ctx` may reach the footprint that covers `coverage`, for what a
    /// descriptor tells about it (§4.11.2): the owner of `region` or its manager, whoever it is lent
    /// to, and the holder of a live loan, of whatever mode, that covers it. The manager of a shared
    /// storage, which lies in no region, is the caller's to ask for. Allocates nothing.
    pub fn reaches_footprint(
        &self,
        ctx: &AuthorityContext,
        region: Option<RegionId>,
        coverage: &Coverage,
    ) -> bool {
        region.is_some_and(|region| self.manages(Principal::of(ctx), region))
            || ctx.leases.iter().any(|&lease| {
                self.grants.get(lease).is_some_and(|g| {
                    g.holds(ctx.pid)
                        && g.region == region
                        && self.coverage_contains(&g.coverage, coverage)
                })
            })
    }

    /// Whether `inner` lies inside `outer` (§4.15.2: delegation cannot enlarge a footprint). A
    /// part of `inner` must lie inside one part of `outer` (conservative for a range that spans
    /// two parts of a union). What has ended ([`Coverage::ENDED`]) lies inside nothing, and neither
    /// does a union with such a part.
    pub fn coverage_contains(&self, outer: &Coverage, inner: &Coverage) -> bool {
        match (outer, inner) {
            (_, Coverage::Union(parts)) => {
                !parts.is_empty() && parts.iter().all(|p| self.coverage_contains(outer, p))
            }
            (Coverage::Union(parts), _) => parts.iter().any(|p| self.coverage_contains(p, inner)),
            (
                Coverage::Subtree(o) | Coverage::Fresh(o),
                Coverage::Subtree(i) | Coverage::Fresh(i),
            ) => self.sub_within(*i, *o),
            (Coverage::Subtree(o) | Coverage::Fresh(o), Coverage::Range { sub, .. }) => {
                self.sub_within(*sub, *o)
            }
            (
                Coverage::Range {
                    target: t1,
                    first: f1,
                    len: l1,
                    ..
                },
                Coverage::Range {
                    target: t2,
                    first: f2,
                    len: l2,
                    ..
                },
            ) => {
                t1 == t2
                    && f1 <= f2
                    && u64::from(*f2) + u64::from(*l2) <= u64::from(*f1) + u64::from(*l1)
            }
            (
                Coverage::SharedCells {
                    storage: s1,
                    cells: c1,
                    ..
                },
                Coverage::SharedCells {
                    storage: s2,
                    cells: c2,
                    ..
                },
            ) => s1 == s2 && c1.contains(*c2),
            _ => false,
        }
    }

    /// The live grant of `lease`, if installed.
    pub fn grant(&self, lease: LeaseIdx) -> Option<&Grant> {
        self.grants.get(lease)
    }

    /// Whether a transaction-local exclusion lives (ADR-019 F.3; ADR-020 H.2): a
    /// transaction-local grant — a borrow's or an explicit allocation lease's — or a member's
    /// transaction-local default allocation lease. A refusal looks for one only then, so
    /// ordinary execution pays two loads per refusal.
    pub fn has_local_exclusions(&self) -> bool {
        self.grants.has_local() || self.has_local_defaults()
    }

    /// The live grants over `region`'s storage: those of its list — a subtree, fresh storage, a
    /// union with such a part — in installation order up to removals, then the grants of ranges
    /// only, which the range index holds (ADR-022 J row 4), by lease. Diagnostics
    /// (`regionGrants`): with grants of ranges only it walks every grant.
    pub fn grants_of_region(&self, region: RegionId) -> Vec<Grant> {
        let mut grants: Vec<Grant> = self
            .grants
            .subtrees_of(region)
            .iter()
            .filter_map(|&l| self.grants.get(l).cloned())
            .collect();
        if self.grants.ranged_in(region) > 0 {
            let listed = grants.len();
            grants.extend(self.grants.ranged_of(region).cloned());
            grants[listed..].sort_unstable_by_key(|g| g.lease);
        }
        grants
    }

    /// Whether a live grant names `region` — one of its list or one of ranges only (ADR-022 J
    /// row 4) —, or a structured child's default allocation lease lives with it as its
    /// destination (ADR-018 G.3, A9.1: such a region never retires, nor becomes a transfer unit).
    pub fn region_has_grants(&self, region: RegionId) -> bool {
        self.region_has_loans(region) || self.default_lease_count(region) > 0
    }

    /// [`region_has_grants`](Self::region_has_grants) without the default allocation leases, whose holders
    /// write into storage of their own.
    pub(crate) fn region_has_loans(&self, region: RegionId) -> bool {
        !self.grants.subtrees_of(region).is_empty() || self.grants.ranged_in(region) > 0
    }

    /// Whether a live grant's footprint is `footprint` or a union containing it, however deep in unions
    /// of unions (§4.13.5: unregistration of a registration a live lease depends on is
    /// `BorrowConflict`).
    pub fn footprint_is_lent(&self, footprint: FootprintId) -> bool {
        let Some(record) = self.footprint(footprint) else {
            return false;
        };
        self.lenders_of(footprint, record.region).next().is_some()
    }

    /// The live grants of `region` whose footprint is `footprint` or a union containing it at any depth
    /// ([`registrations`](Self::registrations)): the region's list; for the footprints of shared storages,
    /// which name the shared region, the grants over these; and while the region has grants of ranges only
    /// a walk over every grant for them (ADR-022 J row 4; an unregistration and a release are structural
    /// operations, not the access path).
    fn lenders_of(&self, footprint: FootprintId, region: RegionId) -> impl Iterator<Item = &Grant> {
        let names = move |g: &&Grant| {
            g.footprint == footprint || self.registrations(&g.footprint).contains(&footprint)
        };
        let storages = match region == self.shared_region() {
            true => self.grants.of_shared(),
            false => &[],
        };
        let listed = (self.grants.subtrees_of(region).iter())
            .chain(storages)
            .filter_map(|&l| self.grants.get(l));
        let ranged = (self.grants.ranged_in(region) > 0)
            .then(|| self.grants.ranged_of(region))
            .into_iter()
            .flatten();
        listed.chain(ranged).filter(names)
    }

    /// Whether `lease` is `start` or one of its ancestors in the lease tree.
    fn is_lease_ancestor(&self, lease: LeaseIdx, start: Option<LeaseIdx>) -> bool {
        let mut at = start;
        while let Some(l) = at {
            if l == lease {
                return true;
            }
            at = self.grants.get(l).and_then(|g| g.parent);
        }
        false
    }

    /// Step 1 of B.3 for `requests`, without effect (§4.15.3 step 1–2, §4.16.3): for each
    /// request in order, first whether a temporary descriptor it names still lives
    /// (`InvalidFootprint` once its allocation lease returned or it was released, whoever asks;
    /// WS-A8, slice A8.5), then the issuer's authority over the footprint's region — its owner, the
    /// active turn of its actor, the holder of a live lease whose delegation permits the request
    /// and which contains it (that lease becomes the request's `parent`), or the manager of the
    /// shared storage — else `OwnershipError`; then the footprint's validity in that region
    /// (`InvalidFootprint`); then its compatibility with the requests before it (overlapping
    /// footprints of which one is exclusive: `InvalidFootprint`) and with the live grants (an
    /// overlapping live grant is compatible only when both are read-only or it is the lease the
    /// request is delegated from or one of that lease's ancestors: `BorrowConflict` otherwise; an
    /// ordinary grant is never waited for, §4.11.3).
    ///
    /// **Transaction-local grants** (ADR-019 F.3; ADR-020 I.1, I.5, D.3; §4.16.6): a live
    /// transaction-local grant that a request overlaps incompatibly is no independent reason, so
    /// it answers no `BorrowConflict` of its own: every request is checked to the end first, and
    /// only when no independent reason refuses any of them does the first such conflict answer —
    /// another transaction's grant a refusal with [`GrantRefusal::local`] set, on which the
    /// establishment coordinates (§4.16.6: "It does not require an operation to wait when an
    /// independent reason already requires rejection"); else a grant of the issuer's own
    /// transaction, its family's, `OwnershipError` (§20.13; ADR-020 I.1); else, for a
    /// transaction-local request, a pending count the establishing transaction does not outrank
    /// ([`AuthorityTables::pending_conflict`]; I.5), a refusal with [`LocalConflict::Pending`],
    /// on which the establishing attempt retries and waits for the count. The family is the
    /// request's transaction for a transaction-local request, the issuer's otherwise
    /// (`AuthorityContext::family`), and a grant the designated holder holds is its own.
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): the verdict comes with the authority
    /// that decided it, which a member's witness records for a nested admission's plan: `Own`
    /// for an admission — the issuer's authority — and for a refusal by the issuer's missing
    /// authority or the plan's own form, `External` for a registration's validity, a live
    /// ordinary grant or another transaction's, a pending count and a default lease's growth,
    /// and a family grant's ([`Grant::family_decider`]: its position, or the parent's).
    ///
    /// **The index** (ADR-022 J row 4; slice WS-A12.2): the pairwise check is decided for the
    /// whole plan at once — the first request that overlaps an earlier one, one of them exclusive
    /// —, a plan of more than a few parts by sorting these, its ranges by object and first slot,
    /// instead of comparing every pair; the live grants a request may meet are its
    /// region's list and those the range index holds over its ranges. The answers are the
    /// pairwise loop's and the walk's, refusal for refusal.
    pub fn validate_grants(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> Decided<Result<(), GrantRefusal>> {
        match self.validate_plan(
            issuer,
            requests,
            Acceptance::Plan,
            &mut PlanScratch::default(),
        ) {
            Ok(()) => Decided::new(Ok(()), Decider::Own),
            Err((refusal, decider)) => Decided::new(Err(refusal), decider),
        }
    }

    /// The verdict of [`validate_grants`](Self::validate_grants) with the decider of a refusal;
    /// `acceptance` says which rule meets the pending counts, and `scratch` is the room of a large
    /// plan's pairwise check (a fresh one, or the table's that
    /// [`reserve_grants`](Self::reserve_grants) secured for the acceptance).
    fn validate_plan(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
        acceptance: Acceptance,
        scratch: &mut PlanScratch,
    ) -> Result<(), (GrantRefusal, Decider)> {
        let principal = Principal::of(issuer);
        let mut met = Met::default();
        // §4.16.3's pairwise restrictions for the whole plan: the first request that overlaps an
        // earlier one, one of the two exclusive — where the loop below would meet it.
        let overlapping = self.first_plan_overlap(requests, scratch);
        // Many parts lent on from loans are looked up in these.
        let PlanScratch {
            held_parts, asked, ..
        } = scratch;
        let mut held = (!few_parts(requests)).then_some(held_parts);
        if let Some(held) = &mut held {
            held.clear();
        }
        for (i, request) in requests.iter_mut().enumerate() {
            // A dead temporary descriptor is `InvalidFootprint` before the issuer's authority
            // (§4.23.6–4.23.7; WS-A8, slice A8.5): its death is fixed at its lease's return.
            self.temporary_alive_for(request, i)
                .map_err(|refusal| (refusal, Decider::External))?;
            let parent = self
                .issuer_authority(issuer, principal, request, i, held.as_deref_mut())
                .map_err(|refusal| {
                    let decider = match refusal.category {
                        ErrorCategory::BorrowConflict => Decider::External,
                        _ => Decider::Own,
                    };
                    (refusal, decider)
                })?;
            request.parent = parent;
            let request = &*request;
            self.footprint_valid_for(request, i)
                .map_err(|refusal| (refusal, Decider::External))?;
            if overlapping == Some(i) {
                return Err((
                    GrantRefusal::new(
                        ErrorCategory::InvalidFootprint,
                        i,
                        "the plan's footprints overlap, or one is named twice, and one of them is lent exclusively",
                    ),
                    Decider::Own,
                ));
            }
            self.compatible_with_live(issuer, request, i, acceptance, (&mut met, &mut *asked))?;
        }
        // ADR-020 D.3's order: another transaction's grant, then a family grant, then a count.
        if let Some((i, lease)) = met.external {
            return Err((
                GrantRefusal::coordinating(i, LocalConflict::Grant(lease)),
                Decider::External,
            ));
        }
        if let Some((i, decider)) = met.family {
            return Err((GrantRefusal::family(i), decider));
        }
        if let Some((i, key)) = met.pending {
            return Err((
                GrantRefusal::coordinating(i, LocalConflict::Pending(key, requests[i].footprint)),
                Decider::External,
            ));
        }
        Ok(())
    }

    /// Calls `f` with every empty registration `request` names (§4.13.4 "Empty footprints"): its
    /// footprint, or a part of a union, that is a zero-length range or a subregion without a
    /// member. The footprint is looked up only where the coverage has such a part.
    fn for_each_empty(&self, request: &GrantRequest, f: &mut dyn FnMut(FootprintId)) {
        let mut any = false;
        for_each_part(&request.coverage, &mut |part| {
            any = any
                || match part {
                    Coverage::Range { len, .. } => *len == 0,
                    Coverage::SharedCells { cells, .. } => cells.len == 0,
                    Coverage::Subtree(sub) => self.is_memberless(*sub),
                    _ => false,
                };
        });
        if any {
            self.empty_registrations(request.footprint, f);
        }
    }

    /// [`for_each_empty`](Self::for_each_empty) of the footprint `id`.
    fn empty_registrations(&self, id: FootprintId, f: &mut dyn FnMut(FootprintId)) {
        for &id in self.registrations(&id) {
            #[cfg(test)]
            looked();
            match self.footprint(id).map(|record| &record.kind) {
                // A whole storage does not say here whether it is empty; one that is not, named
                // twice, overlaps itself.
                Some(
                    FootprintKind::Range { len: 0, .. }
                    | FootprintKind::StorageRange { len: 0, .. }
                    | FootprintKind::SharedStorage { .. },
                ) => f(id),
                Some(FootprintKind::Subregion(sub)) if self.is_memberless(*sub) => f(id),
                _ => {}
            }
        }
    }

    /// Whether two requests name one empty registration: a duplicate (§4.16.3), though they share
    /// no location. Of any other registration named twice the coverages overlap.
    fn share_empty(&self, a: &GrantRequest, b: &GrantRequest) -> bool {
        let mut shared = false;
        self.for_each_empty(a, &mut |mine| {
            self.for_each_empty(b, &mut |theirs| shared |= mine == theirs);
        });
        shared
    }

    /// The first request of `requests` whose coverage overlaps an earlier request's, or that names
    /// an empty registration an earlier request names, one of the two lent exclusively (§4.16.3,
    /// §4.13.4: `InvalidFootprint` there): the request at which M4's loop over every earlier
    /// request refuses. A plan of few parts ([`PAIRWISE_DIRECT`]) is checked so, pair by pair; a
    /// larger one by [`first_overlap_swept`] (ADR-022 J row 4), which answers the same request.
    ///
    /// [`first_overlap_swept`]: Self::first_overlap_swept
    fn first_plan_overlap(
        &self,
        requests: &[GrantRequest],
        scratch: &mut PlanScratch,
    ) -> Option<usize> {
        match requests {
            [] | [_] => None,
            _ if few_parts(requests) => self.first_overlap_pairwise(requests),
            _ => self.first_overlap_swept(requests, scratch),
        }
    }

    /// [`first_plan_overlap`](Self::first_plan_overlap), pair by pair.
    fn first_overlap_pairwise(&self, requests: &[GrantRequest]) -> Option<usize> {
        (0..requests.len()).find(|&i| {
            requests[..i].iter().any(|earlier| {
                clash(earlier, &requests[i])
                    && (self.coverages_overlap(&earlier.coverage, &requests[i].coverage)
                        || self.share_empty(earlier, &requests[i]))
            })
        })
    }

    /// [`first_plan_overlap`](Self::first_plan_overlap) for a plan of any size (ADR-022 J row 4):
    /// the least `i` over every pair of requests `j < i` that overlap and clash. Two ranges overlap
    /// only over one object, so the plan's ranges of positive length are sorted by object and first
    /// slot and swept per object: a range meets exactly the ranges entered before it that end past
    /// its first slot, and the earliest of them by request — of every one entered for an exclusive
    /// range, of the exclusive ones for a read-only range — gives its pair's later request; the
    /// entered ranges are kept in min-heaps by request whose passed tops leave for good, the first
    /// slot growing along an object's sweep. The cells of a shared storage are swept as the ranges of
    /// an object are. A subtree — a subregion, the whole region, fresh storage — meets the subtrees and
    /// the ranges' objects beneath it, so every part looks its subdivision and those around it up among
    /// the plan's subtrees, which are sorted ([`earliest_subtree`]). The empty registrations, which no
    /// sweep over slots can bring together, are sorted by footprint, and one named by two clashing
    /// requests gives its later request. O(p log p) for p parts, whether many requests name them or two;
    /// allocation-free in `scratch` once [`reserve_grants`](Self::reserve_grants) secured it for the plan.
    fn first_overlap_swept(
        &self,
        requests: &[GrantRequest],
        scratch: &mut PlanScratch,
    ) -> Option<usize> {
        let mut first: Option<usize> = None;
        let PlanScratch {
            ranges,
            entered,
            exclusive,
            held,
            empty,
            subtrees,
            ..
        } = scratch;
        ranges.clear();
        empty.clear();
        subtrees.clear();
        for (i, request) in requests.iter().enumerate() {
            let lent_exclusively = request.kind != LeaseKind::ReadOnly;
            for_each_part(&request.coverage, &mut |part| match Slots::of(part) {
                Some(slots) if slots.len > 0 => ranges.push(PlanRange {
                    target: slots.object,
                    first: slots.first,
                    end: u64::from(slots.first) + u64::from(slots.len),
                    request: i as u32,
                    exclusive: lent_exclusively,
                }),
                Some(_) => {}
                None => subtrees.extend(self.subtree_of(part).map(|sub| PlanSubtree {
                    sub,
                    read_only: !lent_exclusively,
                    request: i as u32,
                })),
            });
            self.for_each_empty(request, &mut |id| {
                empty.push((id, i as u32, lent_exclusively));
            });
        }
        empty.sort_unstable();
        for named in empty.chunk_by(|a, b| a.0 == b.0) {
            // In request order: the first that clashes with an earlier request of the group.
            let earliest = named[0].1;
            let mut earliest_exclusive = None;
            for &(_, i, exclusively) in named {
                if (exclusively && earliest < i) || earliest_exclusive.is_some_and(|e| e < i) {
                    first = Some(first.map_or(i as usize, |f| f.min(i as usize)));
                    break;
                }
                if exclusively && earliest_exclusive.is_none() {
                    earliest_exclusive = Some(i);
                }
            }
        }
        ranges.sort_unstable_by_key(|r| (r.target, r.first));
        let mut start = 0;
        while start < ranges.len() {
            let object = ranges[start].target;
            let end = start
                + ranges[start..]
                    .iter()
                    .take_while(|r| r.target == object)
                    .count();
            entered.clear();
            exclusive.clear();
            for r in &ranges[start..end] {
                let clashing = if r.exclusive {
                    &mut *entered
                } else {
                    &mut *exclusive
                };
                if let Some(earliest) = earliest_entered(clashing, r.first, r.request, held) {
                    let later = r.request.max(earliest) as usize;
                    if first.is_none_or(|f| later < f) {
                        first = Some(later);
                    }
                }
                entered.push(Reverse((r.request, r.end)));
                if r.exclusive {
                    exclusive.push(Reverse((r.request, r.end)));
                }
            }
            start = end;
        }
        // A subtree and what lies beneath it meet where the lower one looks up the subdivisions around
        // it. A request from the one found on can't answer an earlier one.
        subtrees.sort_unstable();
        for (i, request) in requests.iter().enumerate() {
            if subtrees.is_empty() || first.is_some_and(|f| i >= f) {
                break;
            }
            let read_only = request.kind == LeaseKind::ReadOnly;
            for_each_part(&request.coverage, &mut |part| {
                for sub in self.subdivisions_around(self.location_of(part)) {
                    if let Some(other) = earliest_subtree(subtrees, sub, i as u32, read_only) {
                        let later = i.max(other as usize);
                        first = Some(first.map_or(later, |f| f.min(later)));
                    }
                }
            });
        }
        first
    }

    /// The subdivision at the root of `part`, a subtree with a member; `None` for any other part.
    fn subtree_of(&self, part: &Coverage) -> Option<SubdivisionId> {
        match part {
            Coverage::Subtree(sub) | Coverage::Fresh(sub) => {
                (!self.is_memberless(*sub)).then_some(*sub)
            }
            _ => None,
        }
    }

    /// The subdivision in which `part` has a location: the subtree's root, or that of a range's object.
    /// `None` for an empty part, and for a storage's cells, which lie in no region.
    fn location_of(&self, part: &Coverage) -> Option<SubdivisionId> {
        match part {
            Coverage::Range { sub, len, .. } => (*len > 0).then_some(*sub),
            _ => self.subtree_of(part),
        }
    }

    /// `sub` and the subdivisions around it, outwards.
    pub(crate) fn subdivisions_around(
        &self,
        sub: Option<SubdivisionId>,
    ) -> impl Iterator<Item = SubdivisionId> {
        std::iter::successors(sub, |sub| {
            #[cfg(test)]
            looked();
            self.subdivision(sub.tag()).and_then(|r| r.parent)
        })
    }

    /// The issuer's authority over request `i` (B.3 step 1): `Ok(None)` for the owner, the
    /// active turn of the owning actor or the manager, `Ok(Some(lease))` for the holder of a
    /// lease that may delegate it.
    fn issuer_authority(
        &self,
        issuer: &AuthorityContext,
        principal: Principal,
        request: &GrantRequest,
        i: usize,
        mut held: Option<&mut SortedParts>,
    ) -> Result<Option<LeaseIdx>, GrantRefusal> {
        let refused = GrantRefusal::new(
            ErrorCategory::OwnershipError,
            i,
            "only the owner of the footprint's region, the manager of the shared storage or shared region or the holder of a lease that may delegate it can lend it",
        );
        if !matches!(request.kind, LeaseKind::Exclusive | LeaseKind::ReadOnly) {
            // Allocation requests are validated by C.1 (WS-A8), never as a borrow.
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "a borrow is exclusive or read-only",
            ));
        }
        // A temporary footprint a default allocation lease issued (ADR-018 A9.4, C.7): its holder
        // lends it, as the holder of an explicit lease lends its own (below) — owner-issued in the
        // lease tree, since the default lease has no record —; the destination's owner may not
        // while the lease lives (its storage is excluded from the owner, §4.21.5), anyone else
        // has no authority.
        if let Some(crate::fresh::FreshHolder::Default(holder)) =
            self.temporary_issuer_of(request.footprint)
        {
            return if holder.0 == issuer.pid {
                Ok(None)
            } else if request
                .region
                .and_then(|r| self.region(r))
                .is_some_and(|r| principal.holds(r.domain))
            {
                Err(GrantRefusal::new(
                    ErrorCategory::BorrowConflict,
                    i,
                    "the footprint lies in a live default allocation lease's fresh storage (§4.21.5)",
                ))
            } else {
                Err(refused)
            };
        }
        match request.region {
            Some(region) => {
                if self.region(region).is_none() {
                    return Err(refused);
                }
                // The owner — or a shared region's manager, who lends it through its management
                // capability (§4.14.5 "Management"; ADR-019 J.6).
                if self.manages(principal, region) {
                    return Ok(None);
                }
            }
            None => {
                if request.manager {
                    return Ok(None);
                }
            }
        }
        for (loan, &lease) in issuer.leases.iter().enumerate() {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if !g.holds(issuer.pid) || g.region != request.region {
                continue;
            }
            let permitted = match (g.delegation, g.kind, request.kind) {
                // The holder of an allocation lease lends the temporary footprints it issued
                // (C.7, §4.23.2; WS-A8), exclusively or read-only.
                (_, LeaseKind::Allocation, _) => {
                    self.temporary_lease_of(request.footprint) == Some(lease)
                }
                (Delegation::None, _, _) => false,
                (_, _, LeaseKind::ReadOnly) => true,
                (Delegation::Partition, LeaseKind::Exclusive, LeaseKind::Exclusive) => true,
                _ => false,
            };
            let mut contained = || match held.as_deref_mut() {
                Some(held) => self.may_lend_on_looked_up(issuer, loan as u32, request, held),
                None => self.may_lend_on(&g.coverage, &request.coverage),
            };
            if permitted && contained() {
                return Ok(Some(lease));
            }
        }
        Err(refused)
    }

    /// Whether the holder of a loan over `outer` may lend `inner` on, as far as `inner` is still
    /// registered: a part that has ended is no question of authority. The check that follows,
    /// [`footprint_valid_for`](Self::footprint_valid_for), refuses the whole request for it
    /// (`InvalidFootprint`), under the same lock.
    fn may_lend_on(&self, outer: &Coverage, inner: &Coverage) -> bool {
        match inner {
            Coverage::Union(parts) => parts.iter().all(|p| self.may_lend_on(outer, p)),
            _ => self.coverage_contains(outer, inner),
        }
    }

    /// [`may_lend_on`](Self::may_lend_on) of the loan at `loan` among the issuer's for a plan of many
    /// parts: `held` has what all of its loans cover, from the first question on.
    fn may_lend_on_looked_up(
        &self,
        issuer: &AuthorityContext,
        loan: u32,
        request: &GrantRequest,
        held: &mut SortedParts,
    ) -> bool {
        if !held.filled {
            let grants = issuer.leases.iter().enumerate();
            held.fill(
                grants.filter_map(|(loan, &l)| Some((loan as u32, &self.grants.get(l)?.coverage))),
            );
        }
        let mut contained = true;
        for_each_part(&request.coverage, &mut |part| {
            contained = contained && held.contains(self, loan, part);
        });
        contained
    }

    /// The footprint of request `i` is a valid registration of its region (B.3 step 1).
    fn footprint_valid_for(&self, request: &GrantRequest, i: usize) -> Result<(), GrantRefusal> {
        let in_region = self
            .footprint(request.footprint)
            .is_some_and(|f| Some(f.region) == request.region || request.region.is_none());
        if !in_region || !self.footprint_is_valid(request.footprint) {
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "the footprint is not a valid registration of its region",
            ));
        }
        // A range's target must still be the registered object of that region (identity
        // confirmed: the caller resolved it from the descriptor, whose hash the record keeps).
        let mut ranges_ok = true;
        for_each_range(&request.coverage, &mut |part| {
            if let Coverage::Range { sub, .. } = part {
                ranges_ok &= self.subdivision(sub.tag()).map(|s| s.region) == request.region;
            }
        });
        if !ranges_ok {
            return Err(GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "a range's object is not a member of the footprint's region",
            ));
        }
        Ok(())
    }

    /// Request `i` against the live grants and the pending counts (B.3 step 1, §4.11.3): `Err`
    /// for an independent refusal with its decider; otherwise the first transaction-local
    /// conflict of each kind is noted in `met` — another transaction's grant, a family grant with
    /// its decider (ADR-020 I.1, D.3), and for a transaction-local request a pending count that
    /// holds it back by the rule of `acceptance` (I.5) — for
    /// [`validate_plan`](Self::validate_plan) to answer once every request passed every independent
    /// check.
    fn compatible_with_live(
        &self,
        issuer: &AuthorityContext,
        request: &GrantRequest,
        i: usize,
        acceptance: Acceptance,
        (met, asked): (&mut Met, &mut SortedParts),
    ) -> Result<(), (GrantRefusal, Decider)> {
        // A whole-region borrow would cover the fresh storage of the default allocation leases
        // that live with the region as their destination (§4.21.6; ADR-018 A9.1), which have no
        // grant entry: they are counted with the region instead.
        if let Some(region) = request.region
            && self.default_lease_count(region) > 0
            && self.covers_whole_region(&request.coverage, region)
        {
            return Err((
                GrantRefusal::new(
                    ErrorCategory::BorrowConflict,
                    i,
                    "a structured child's default allocation lease grows the region (§4.21.6)",
                ),
                Decider::External,
            ));
        }
        // The establishing transaction (ADR-020 I.1): the request's for a transaction-local
        // request, the issuer's otherwise.
        let family = request.class.age().or(issuer.family);
        // Every live grant that overlaps the request, at least once (ADR-022 J row 4: a grant met
        // twice changes nothing, the first conflict of each kind kept).
        let may_exclude = |g: &Grant| {
            !(self.is_lease_ancestor(g.lease, request.parent)
                || (g.kind == LeaseKind::ReadOnly && request.kind == LeaseKind::ReadOnly))
        };
        // Many parts are looked up in, once there is a grant of the region to compare them with.
        let many = !few_parts(std::slice::from_ref(request))
            && request.region.is_some_and(|region| {
                !self.grants.subtrees_of(region).is_empty() || self.grants.ranged_in(region) > 0
            });
        if many {
            asked.fill_asked(self, &request.coverage);
        }
        let covered = (request.region, &request.coverage, many.then_some(&*asked));
        let met_live = self.visit_overlapping_live(covered, &may_exclude, &mut |g| {
            match g.locality(request.holder.0, family) {
                // §4.16.6: another transaction's exclusion is coordinated with, never a conflict.
                Locality::External => {
                    met.external.get_or_insert((i, g.lease));
                }
                // ADR-020 I.1: within the transaction the accepted plan rules.
                Locality::Family => {
                    met.family.get_or_insert((i, g.family_decider()));
                }
                Locality::Ordinary => {
                    return ControlFlow::Break((
                        GrantRefusal::new(
                            ErrorCategory::BorrowConflict,
                            i,
                            "an incompatible grant is live over the footprint",
                        ),
                        Decider::External,
                    ));
                }
            }
            ControlFlow::Continue(())
        });
        if let ControlFlow::Break(refusal) = met_live {
            return Err(refusal);
        }
        // Fairness (ADR-020 I.5): a count outlives the grant its waiters waited for, so a
        // transaction-local request meets it whether or not a grant still covers the footprint.
        if met.pending.is_none()
            && let Some(age) = request.class.age()
            && let Some(key) = match acceptance {
                Acceptance::Plan => self.pending_conflict(&request.coverage, age),
                Acceptance::Regrant => match self.pending_regrant(&request.coverage, age) {
                    PendingRegrant::Proceed => None,
                    PendingRegrant::Doom(key) | PendingRegrant::Wait(key) => Some(key),
                },
            }
        {
            met.pending = Some((i, key));
        }
        Ok(())
    }

    /// Visits every live grant that `concerns` picks and whose coverage overlaps `coverage`
    /// (§4.13.4) — `region`'s, or the shared storages' for `None` —, at least once each, until `f`
    /// breaks (ADR-022 J row 4): the region's list by the overlap rule; the grants over the
    /// coverage's slots through the range index, the parts of positive length meeting them, which is
    /// all for a shared storage; and for a coverage with a part that is not a range, while the region
    /// has grants of ranges only, those by the rule too — a walk over every grant, for a subtree lent
    /// beside lent ranges, which the access path never takes. `concerns` is asked first: a loan of
    /// many parts that is lent on would else be compared with itself. `asked` has the parts of
    /// `coverage` when they are many, and each part of a grant is looked up in it.
    fn visit_overlapping_live<'a, B>(
        &'a self,
        (region, coverage, asked): (Option<RegionId>, &Coverage, Option<&SortedParts>),
        concerns: &impl Fn(&Grant) -> bool,
        f: &mut impl FnMut(&'a Grant) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let overlap = |g: &Grant| match asked {
            Some(asked) => (g.coverage.flat_parts().iter()).any(|part| asked.overlaps(self, part)),
            None => self.coverages_overlap(&g.coverage, coverage),
        };
        for &lease in region.map_or(&[][..], |region| self.grants.subtrees_of(region)) {
            if let Some(g) = self.grants.get(lease)
                && concerns(g)
                && overlap(g)
            {
                f(g)?;
            }
        }
        let mut met = ControlFlow::Continue(());
        for_each_slots(coverage, &mut |slots| {
            if met.is_continue() {
                met = (self.grants).visit_ranges_over(&slots.probe(), &mut |g| match concerns(g) {
                    true => f(g),
                    false => ControlFlow::Continue(()),
                });
            }
        });
        met?;
        let Some(region) = region else {
            return ControlFlow::Continue(());
        };
        if !coverage.only_ranges() && self.grants.ranged_in(region) > 0 {
            for g in self.grants.ranged_of(region) {
                if concerns(g) && overlap(g) {
                    f(g)?;
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// Records the position `position` of the operation `scope` as what the transaction-local
    /// grant of `lease` is held for (ADR-020 D.3: "position j", decided from the grant's holder;
    /// [`Grant::held_for`]), so that a verdict the grant gives another execution of its
    /// transaction answers `Decider::Position`. Called under the write lock of the acceptance
    /// that installed the grant, before any other execution can meet it (WS-A10.2's plans inside
    /// attempts; a test). `false` for an unknown lease or an ordinary grant. Allocates nothing.
    pub fn set_grant_position(&mut self, lease: LeaseIdx, scope: ScopeIdx, position: u32) -> bool {
        match self.grants.get_mut(lease) {
            Some(grant) if grant.class != GrantClass::Ordinary => {
                grant.held_for = Some((scope, position));
                true
            }
            _ => false,
        }
    }

    /// Step 2 of B.3 for the table: secures the capacity `requests` will take, so that
    /// [`install_grants`](Self::install_grants) allocates nothing — the region's list or count,
    /// each holder's list by the grants it takes, a tree of the range index per target hash and a
    /// node per part that names slots (ADR-022 J row 4), and the room of the plan's pairwise check.
    pub fn reserve_grants(&mut self, requests: &[GrantRequest]) {
        self.grants.ranges.forget_emptied();
        self.secure_grants(requests);
    }

    /// [`reserve_grants`](Self::reserve_grants) with the entries that are there left alone.
    fn secure_grants(&mut self, requests: &[GrantRequest]) {
        let n = requests.len();
        self.grants.by_lease.reserve(n);
        self.grants.shared.reserve(n);
        let (mut parts, mut widest, mut subtrees, mut empty) = (0, 0, 0, 0);
        let (mut most, mut most_around) = (0, 0);
        // The per-region lists, the per-region counts and the range index's trees are created
        // here, so acceptance only pushes onto lists whose capacity this secured.
        for request in requests {
            if let Some(region) = request.region {
                if request.coverage.only_ranges() {
                    self.grants.ranged.entry(region.0).or_insert(0);
                } else {
                    self.grants
                        .by_region
                        .entry(region.0)
                        .or_default()
                        .reserve(n);
                }
            }
            let mut own = 0;
            for_each_part(&request.coverage, &mut |part| match Slots::of(part) {
                Some(slots) => {
                    self.grants.ranges.reserve_tree(slots.hash);
                    own += 1;
                }
                None => subtrees += 1,
            });
            parts += own;
            widest = widest.max(own);
            if request.region.is_some() && !few_parts(std::slice::from_ref(request)) {
                let (mut all, mut around) = (0, 0);
                for_each_part(&request.coverage, &mut |part| {
                    all += 1;
                    around += self.subdivisions_around(part.subdivision()).count();
                });
                most = most.max(all);
                most_around = most_around.max(around);
            }
            self.for_each_empty(request, &mut |_| empty += 1);
        }
        self.grants
            .reserve_holders(requests.iter().map(|r| r.holder.0));
        self.grants.ranges.reserve(parts);
        self.grants.scratch.reserve(parts, widest, subtrees, empty);
        self.grants.scratch.asked.reserve(most, most_around);
    }

    /// [`reserve_grants`](Self::reserve_grants) for requests of `issuer`, which may lend on what it has
    /// borrowed: the room for its loans' parts too, so that the acceptance can look the requests up in
    /// them.
    pub fn reserve_grants_of(&mut self, issuer: &AuthorityContext, requests: &[GrantRequest]) {
        self.reserve_grants(requests);
        if !issuer.leases.is_empty() && !few_parts(requests) {
            self.reserve_held_parts(issuer);
        }
    }

    /// Room for the parts of the loans that `issuer` holds.
    fn reserve_held_parts(&mut self, issuer: &AuthorityContext) {
        let mut parts = 0;
        for g in issuer.leases.iter().filter_map(|&l| self.grants.get(l)) {
            for_each_part(&g.coverage, &mut |_| parts += 1);
        }
        self.grants.scratch.held_parts.reserve(parts, 0);
    }

    /// Step 4 of B.3, the acceptance point: validates `requests` once more — another holder may
    /// have installed a grant since step 1 — and installs one grant per request under `leases`
    /// (the indices the ledger reservation pre-assigned, in request order), all or none. After
    /// [`reserve_grants`](Self::reserve_grants) for the same requests it allocates nothing for the
    /// table's room, unless another step 2 or acceptance came between, one of the same plan too:
    /// what these took or dropped is secured again, after the validation and before the first
    /// effect, and that may allocate. The caller flushes the issuer's caches afterwards; under
    /// ownership no other principal can hold a verdict the new grants suspend (B.3).
    pub fn install_grants(
        &mut self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
        leases: &[LeaseIdx],
    ) -> Result<(), GrantRefusal> {
        self.install_accepted(issuer, requests, leases, Acceptance::Plan)
    }

    /// [`install_grants`](Self::install_grants) for the grant that a sequential lending passes to
    /// its next member (§4.16.4: "the grant to each invocation has its own acceptance point"): the
    /// pending counts are met by the rule of a regrant
    /// ([`pending_regrant`](Self::pending_regrant)).
    pub fn install_regrant(
        &mut self,
        issuer: &AuthorityContext,
        request: &mut GrantRequest,
        lease: LeaseIdx,
    ) -> Result<(), GrantRefusal> {
        self.install_accepted(
            issuer,
            std::slice::from_mut(request),
            &[lease],
            Acceptance::Regrant,
        )
    }

    /// The acceptance of [`install_grants`](Self::install_grants) and
    /// [`install_regrant`](Self::install_regrant).
    fn install_accepted(
        &mut self,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
        leases: &[LeaseIdx],
        acceptance: Acceptance,
    ) -> Result<(), GrantRefusal> {
        assert_eq!(
            requests.len(),
            leases.len(),
            "one pre-assigned lease index per request"
        );
        // The validation once more, a large plan's pairwise check in the room step 2 reserved.
        let mut scratch = std::mem::take(&mut self.grants.scratch);
        let validated = self.validate_plan(issuer, requests, acceptance, &mut scratch);
        self.grants.scratch = scratch;
        validated.map_err(|(refusal, _)| refusal)?;
        // Nothing grows when step 2 reserved for these requests; an acceptance over the same
        // region that ran in between may have taken that capacity, and another step 2 may have
        // dropped an entry that was still empty, which this tops up.
        self.secure_grants(requests);
        for (request, &lease) in requests.iter().zip(leases) {
            // §3.4.1, §4.14.2: from here on the grant suspends others, so an attempt that was
            // admitted before is placed before this event. A transaction-local grant suspends
            // nobody: who meets it waits for the transaction (§4.16.6). The caller has stopped the
            // world for a grant over shared storage.
            if request.class == GrantClass::Ordinary {
                let writes_only = request.kind == LeaseKind::ReadOnly;
                self.shared_grant_changes(&request.coverage, writes_only);
            }
            let mut grant = Grant {
                lease,
                kind: request.kind,
                class: request.class,
                holder: request.holder,
                span: 1,
                delegation: request.delegation,
                coverage: request.coverage.flattened(),
                parent: request.parent,
                region: request.region,
                footprint: request.footprint,
                place: 0,
                saved_version: 0,
                returned: ReturnPositions::default(),
                held_for: None,
            };
            if matches!(request.class, GrantClass::TransactionLocal(_)) {
                self.grants.local += 1;
            }
            self.count_whole_region(request.region, &request.coverage, true);
            // A grant of ranges only is in no region's list (ADR-022 J row 4): counted.
            match request.region {
                Some(region) if grant.coverage.only_ranges() => {
                    *self.grants.ranged.entry(region.0).or_insert(0) += 1;
                }
                _ => self.grants.list(&mut grant),
            }
            self.grants
                .by_holder
                .entry(request.holder.0)
                .or_default()
                .push(lease);
            // A range takes its object's subdivision off the cached path (B.4 step 4), and every
            // part that names slots enters the range index.
            for_each_numbered(&grant.coverage, &mut |part_no, slots| {
                let Slots {
                    hash, first, len, ..
                } = slots;
                self.grants.ranges.insert(hash, first, len, lease, part_no);
                if let Some(s) = slots.sub.and_then(|sub| self.subdivision_entry(sub)) {
                    s.range_grants += 1;
                }
            });
            self.grants.by_lease.insert(lease, grant);
        }
        Ok(())
    }

    /// Removes the grant of `lease` (B.6: the second step of a return, after the ledger record
    /// became `Returning`) and answers it. Allocates nothing; it restores authority only, so no
    /// verdict anyone cached becomes wrong and no quiescence is needed — a returning holder
    /// flushes its own caches. A subdivision whose last range grant goes returns to the cached
    /// path. A grant of ranges only leaves the range index alone, in O(log n) a part (ADR-022 J
    /// row 4), where M4 searched the object's list of range grants and its region's list.
    pub fn remove_grant(&mut self, lease: LeaseIdx) -> Option<Grant> {
        let grant = self.grants.by_lease.remove(&lease)?;
        if matches!(grant.class, GrantClass::TransactionLocal(_)) {
            self.grants.local = self.grants.local.saturating_sub(1);
        }
        self.count_whole_region(grant.region, &grant.coverage, false);
        if let Some(region) = grant.region
            && grant.coverage.only_ranges()
        {
            if let Some(count) = self.grants.ranged.get_mut(&region.0) {
                *count = count.saturating_sub(1);
            }
        } else {
            self.grants.unlist(&grant);
        }
        if let Some(list) = self.grants.by_holder.get_mut(&grant.holder.0)
            && let Some(at) = list.iter().position(|&l| l == lease)
        {
            list.swap_remove(at);
            // A holder without grants leaves the map (ADR-022 J row 4): a member's pid is used
            // once, and M4 kept every holder's list — a family's worth of room each — for the
            // session. Freeing allocates nothing.
            if list.is_empty() {
                self.grants.by_holder.remove(&grant.holder.0);
            }
        }
        if grant.span > 1
            && let Some(at) = self.grants.blocks.iter().position(|&l| l == lease)
        {
            self.grants.blocks.swap_remove(at);
        }
        // §3.4.1, ADR-019 C.2: the issuer, which may run an attempt now, gets back the right to
        // write, and to read unless the grant left it that. A transaction-local grant returns
        // within its family, whose order covers it. A grant over shared cells records its return
        // only for the holder of the exclusive grant it was lent on from, whose cells are
        // `Granted`, a state without a version; for everyone else an exclusive one's return
        // releases the cells above the clock (B.5). Under the write lock, before anyone finds the
        // grant gone.
        if grant.class == GrantClass::Ordinary {
            for_each_part(&grant.coverage, &mut |part| match *part {
                Coverage::Subtree(sub) | Coverage::Fresh(sub) | Coverage::Range { sub, .. } => {
                    self.record_return(sub, grant.kind == LeaseKind::ReadOnly);
                }
                Coverage::Union(_) | Coverage::SharedCells { .. } => {}
            });
            // And for the attempts that met the grant over shared storage, whose refusals end
            // here: before its marks are cleared, which the caller does next.
            self.shared_grant_changes(&grant.coverage, grant.kind == LeaseKind::ReadOnly);
            if let Some(outer) = self.outer_storage_grant(&grant) {
                outer.returned.record(grant.kind == LeaseKind::ReadOnly);
            }
        }
        for_each_numbered(&grant.coverage, &mut |part_no, slots| {
            (self.grants.ranges).remove(slots.hash, slots.first, lease, part_no);
            if let Some(s) = slots.sub.and_then(|sub| self.subdivision_entry(sub)) {
                s.range_grants = s.range_grants.saturating_sub(1);
            }
        });
        // An allocation lease ends with its grant: its fresh storage consolidates (C.4; WS-A8).
        if grant.kind == LeaseKind::Allocation {
            self.end_allocation_lease(lease);
        }
        Some(grant)
    }

    /// Counts a grant of `coverage` over `region` in the region's record when it covers the whole
    /// region (`Region::lent_whole`): one more at its installation (`installed`), one fewer at its
    /// removal. A region's root never changes, so both answer alike. Allocates nothing.
    fn count_whole_region(
        &mut self,
        region: Option<RegionId>,
        coverage: &Coverage,
        installed: bool,
    ) {
        if let Some(id) = region
            && self.covers_whole_region(coverage, id)
        {
            self.count_lent_whole(id, installed);
        }
    }

    /// Whether the live grants over the whole of `region` admit an ordinary allocation into it by
    /// an execution of `ctx` that has the region's allocation authority otherwise (§4.12.2
    /// "Allocation into a lent region", §4.21.6): asked while `Region::lent_whole` is not zero,
    /// under a selection.
    ///
    /// Growth is a write of the region as a whole, so the answer is the write verdict at the
    /// region's root, the grants of ranges and subregions left out: they protect their own
    /// footprints alone (§4.13.4). An exclusive borrow excludes every execution but its holder
    /// — the innermost holder, where it was delegated —, and a read-only borrow every execution,
    /// its holder included (§4.15.5). A refusal is classified as an access's is
    /// ([`verdict_at`](Self::verdict_at), ADR-020 D.3): `Suspended` for an ordinary grant,
    /// `Coordinate` for another transaction's grant alone (§4.16.6), `Ownership` for the grant of
    /// the context's own transaction (§4.15.6), with its decider.
    #[cold]
    pub fn growth_verdict(
        &self,
        ctx: &AuthorityContext,
        region: RegionId,
    ) -> Decided<Result<(), crate::AccessFault>> {
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        let Some(tag) = self.region(region).map(|r| r.root_sub.tag()) else {
            return Decided::new(Err(Ownership), Decider::Own);
        };
        let excluded = |consulted| {
            self.subtree_verdict(ctx, tag, Access::Write, consulted)
                .is_err()
        };
        if !excluded(Consulted::All) {
            return Decided::new(Ok(()), Decider::External);
        }
        if self.grants.has_local() && !excluded(Consulted::Ordinary) {
            let mut slots = LazyProbe::new(|| None);
            let locality = if excluded(Consulted::WithoutFamily) {
                Locality::External
            } else {
                Locality::Family
            };
            if let Some(g) = self.local_exclusion(ctx, tag, Access::Write, &mut slots, locality) {
                return if locality == Locality::External {
                    Decided::new(Err(Coordinate(g.lease)), Decider::External)
                } else {
                    Decided::new(Err(Ownership), g.family_decider())
                };
            }
        }
        Decided::new(Err(Suspended), Decider::External)
    }

    /// The live exclusive grant over a shared storage from which `grant`, a grant over cells of it,
    /// was lent on (§4.15.2), if it was: its holder gets these cells back when `grant` returns, and
    /// nobody else (§4.15.4, §4.16.1). It contains them, and may have more. A lease returns after
    /// everything lent on from it, so the grant found for a returning one is the innermost exclusive
    /// grant left over its cells. One lookup; allocates nothing.
    pub fn outer_storage_grant(&self, grant: &Grant) -> Option<&Grant> {
        grant.coverage.storage()?;
        self.grants
            .get(grant.parent?)
            .filter(|outer| outer.kind == LeaseKind::Exclusive)
    }

    /// The newest clock position at which `op` over `cell` came back to the authority `ctx` uses there
    /// ([`Grant::returned`]; §3.4.1): over every grant over the cell that `ctx` holds, of either kind,
    /// and every grant outside it, since a grant within a transaction stands under an ordinary one,
    /// whose cells came back to the transaction as a whole (§16.7.2). A grant records the returns of
    /// whatever was lent on from it, so the position may be another cell's, which costs a view that
    /// is newer than it had to be. 0 when nothing was lent on and returned, and for a context that
    /// holds no grant, whose accesses meet versioned cells. Allocates nothing.
    pub fn cell_returned_since(&self, ctx: &AuthorityContext, cell: SharedCell, op: Access) -> u64 {
        let mut newest = 0;
        let _ = self.visit_cell_grants(cell, &mut |held| {
            let mut at = Some(held).filter(|g| holds_in(g, ctx));
            while let Some(grant) = at {
                newest = newest.max(grant.returned.since(op));
                at = grant.parent.and_then(|outer| self.grants.get(outer));
            }
            ControlFlow::<()>::Continue(())
        });
        newest
    }

    /// Visits the live grants that cover `cell`, over the whole storage or a part, until `f` breaks:
    /// found by the range index, O(log n + m). Allocates nothing.
    fn visit_cell_grants<'a, B>(
        &'a self,
        cell: SharedCell,
        f: &mut impl FnMut(&'a Grant) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        self.grants.visit_ranges_over(&cell.probe(), f)
    }

    /// Whether a live grant that covers `cell` satisfies `pred`.
    fn any_cell_grant(&self, cell: SharedCell, pred: impl FnMut(&Grant) -> bool) -> bool {
        self.grants.any_range_over(&cell.probe(), pred)
    }

    /// Whether a lease of `ctx` covers some of the storage of `target` (tagged `tag`, identity
    /// hash `hash`): a subtree containing its subdivision or a range of it.
    pub fn context_leases_cover(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        target: Oop,
        hash: u32,
    ) -> bool {
        let sub = SubdivisionId(tag.0);
        let probe = SlotProbe {
            target,
            hash,
            first: 0,
            len: u32::MAX,
            named: false,
        };
        ctx.leases.iter().any(|&l| {
            self.grants.get(l).is_some_and(|g| {
                g.holds(ctx.pid)
                    && (self.covers_sub(&g.coverage, sub) || range_overlaps(&g.coverage, &probe))
            })
        })
    }

    /// Whether `ctx` may perform `op` on `cell` of a shared storage while grants live over it
    /// (ADR-018 B.5; §4.15.4–4.15.6, F-34.3-018), over the whole storage or a range that contains the
    /// cell: with an exclusive grant only its holder reaches the cell — the manager included, everyone
    /// else is refused — and a holder of a read-only sub-lease of it may read; where the holder lent it
    /// on exclusively, the innermost holder alone reaches it; with read-only grants everyone reads and
    /// nobody writes. What is granted or held over other cells says nothing about this one. A
    /// refusal is [`Suspended`](crate::AccessFault::Suspended) (ADR-019 I.1, `AccessSuspended`)
    /// before any cell is touched: the authority to access the cells is the `SharedReference`, a
    /// bearer capability whose mode the primitive checked first, so a refusal here is always a
    /// live grant's suspension. The shared primitives ask only when the storage's marks say that a
    /// grant may cover the cell ([`cell_is_lent`](crate::shared::cell_is_lent)). A refusal by
    /// transaction-local grants alone is a suspension here too;
    /// [`shared_verdict`](Self::shared_verdict) tells it apart (ADR-019 F.3).
    pub fn shared_access(
        &self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
    ) -> Result<(), crate::AccessFault> {
        if self.shared_admits(ctx, cell, op, Consulted::All) {
            Ok(())
        } else {
            Err(crate::AccessFault::Suspended)
        }
    }

    /// The verdict of [`shared_access`](Self::shared_access) classified in ADR-020 D.3's order of
    /// the reasons (ADR-019 F.3, I.1; ADR-020 I.1; §4.16.6): [`SharedVerdict::Suspended`] when an
    /// ordinary grant suspends it, an independent reason (`AccessSuspended`);
    /// [`SharedVerdict::Coordinate`] when the access would be admitted were the transaction-local
    /// grants removed and another transaction's excludes it — the external access waits for the
    /// grant it names, in the storage's queue —; [`SharedVerdict::Family`] when only a grant of the
    /// context's own transaction excludes it (`OwnershipError`).
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): every `SharedStorage` verdict comes
    /// with the authority that decided it, which a member's witness records: `Own` for an
    /// admission — the `SharedReference`, or a lease the context holds over the cell —, the
    /// parent's for one by a lease an operation's pid block holds, `External` for a suspension
    /// or a coordination, a family grant's ([`Grant::family_decider`]) for its exclusion. The
    /// shared primitives ask only where a grant may cover the cell, so the decider is
    /// computed on that slow path alone.
    pub fn shared_verdict(
        &self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
    ) -> Decided<SharedVerdict> {
        if self.shared_admits(ctx, cell, op, Consulted::All) {
            let by_block = self.any_cell_grant(cell, |g| g.span > 1 && holds_in(g, ctx));
            let decider = if by_block {
                Decider::Parent
            } else {
                Decider::Own
            };
            return Decided::new(SharedVerdict::Admitted, decider);
        }
        if self.grants.has_local() && self.shared_admits(ctx, cell, op, Consulted::Ordinary) {
            let excluding = |locality: Locality| {
                self.suspending_grants(ctx, cell, op)
                    .into_iter()
                    .find(|g| g.locality(ctx.pid, ctx.family) == locality)
            };
            if !self.shared_admits(ctx, cell, op, Consulted::WithoutFamily) {
                if let Some(g) = excluding(Locality::External) {
                    return Decided::new(SharedVerdict::Coordinate(g.lease), Decider::External);
                }
            } else if let Some(g) = excluding(Locality::Family) {
                return Decided::new(SharedVerdict::Family(g.lease), g.family_decider());
            }
        }
        Decided::new(SharedVerdict::Suspended, Decider::External)
    }

    /// Whether the grants over `cell` that `consulted` names admit `op` by `ctx`: the rule of
    /// [`shared_access`](Self::shared_access).
    fn shared_admits(
        &self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
        consulted: Consulted,
    ) -> bool {
        self.visit_suspending_among(ctx, cell, op, consulted, &mut |_| ControlFlow::Break(()))
            .is_continue()
    }

    /// Whether a live grant that `which` names suspends the queued access `waiting` of another process
    /// to `cell` (§4.14.2; ADR-019 I.2): the rule of [`shared_access`](Self::shared_access) for what
    /// that process itself holds. A parked process keeps the leases it had when it queued, so the
    /// tables' record of its grants says what its context would. Allocates nothing: a return and
    /// the end of a wait ask it.
    fn is_kept_waiting(
        &self,
        cell: SharedCell,
        waiting: &AccessTicket,
        which: impl Fn(&Grant) -> bool,
    ) -> bool {
        #[cfg(test)]
        JUDGED.set(JUDGED.get() + 1);
        if let Some(awaited) = waiting.awaits {
            return self.grants.get(awaited.lease).is_some();
        }
        let pid = waiting.pid.0;
        let held = |g: &Grant| g.holds(pid);
        self.visit_suspending(
            cell,
            waiting.op,
            pid,
            |_| true,
            held,
            &mut |g| match which(g) {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            },
        )
        .is_break()
    }

    /// Whether the wait of the queued access `waiting` to `cell` has ended: no grant of the kind it
    /// waits for suspends it any more ([`AccessTicket::local`]). It may be admitted. It may also be
    /// suspended by a grant of the other kind, which it has not looked at: an ordinary grant that
    /// was accepted while it waited for a transaction-local one, under which `at:put:` signals
    /// `AccessSuspended` ("it may succeed, or fail for an independently valid reason", §4.16.6) and
    /// `awaitAt:put:` waits on; or a transaction-local grant that outlives the ordinary ones, for
    /// which it registers in the storage's pending count (ADR-020 I.5).
    fn wait_has_ended(&self, cell: SharedCell, waiting: &AccessTicket) -> bool {
        let pid = waiting.pid.0;
        !self.is_kept_waiting(cell, waiting, |g| match waiting.local {
            true => g.is_external_local(pid, None),
            false => g.class == GrantClass::Ordinary,
        })
    }

    /// The access whose turn it is among those that wait for `cell`, to be woken: the first one, in
    /// the order in which they began waiting, whose wait has ended (§4.14.2; ADR-019 I.2, F.3). It
    /// looks again: it performs, fails for an independent reason, or waits on for a grant of the
    /// other kind, and in each case passes the turn on. An access that a grant it waits for still
    /// suspends has no turn and holds nobody up. Each slot has its own turn, and accesses to
    /// different slots do not wait for each other.
    ///
    /// Whoever may have changed the answer asks under the write lock of the change and wakes the
    /// process after it: a return, for every slot that accesses wait for ([`turns`](Self::turns)),
    /// and, for its own slot, a ticket that leaves
    /// ([`leave_access_queue`](Self::leave_access_queue)) and a woken access that waits on. An
    /// acceptance ends no wait, so it need not ask. ADR-019's amendments on the turn list every
    /// event. So at any time the access whose turn it is, or one before it that will pass the turn
    /// on, has been woken since it last looked, and none is forgotten.
    ///
    /// Allocates nothing. One load while no queue lives; else it asks, for each access to the slot
    /// up to the one it answers, the grants over the slot.
    pub fn next_access_to_wake(&self, cell: SharedCell) -> Option<AccessTicket> {
        self.access_queues
            .waiting_at(cell.storage, cell.slot)
            .find(|waiting| self.wait_has_ended(cell, waiting))
            .copied()
    }

    /// The first access, in the order in which they began waiting, of those that wait for `cell` and
    /// that the live grants admit: the one that an admitted access waits for when it began to wait
    /// earlier (§4.14.2; ADR-019 I.2). Allocates nothing.
    fn next_admitted_access(&self, cell: SharedCell) -> Option<AccessTicket> {
        self.access_queues
            .waiting_at(cell.storage, cell.slot)
            .find(|waiting| !self.is_kept_waiting(cell, waiting, |_| true))
            .copied()
    }

    /// Whether the queued access `ticket` of `queue`, which the live grants admit, waits its turn:
    /// an earlier one to the same slot that they admit as well has not proceeded yet (§4.14.2;
    /// ADR-019 I.2).
    pub fn waits_its_turn(&self, queue: AccessWaitIdx, ticket: u64) -> bool {
        let queues = &self.access_queues;
        let first = (queues.ticket(queue, ticket))
            .and_then(|waiting| queues.cell(queue, waiting.slot))
            .and_then(|cell| self.next_admitted_access(cell));
        debug_assert!(
            first.is_some_and(|first| first.ticket <= ticket),
            "the tables' record of a waiting process's grants admits what its context does"
        );
        first.is_some_and(|first| first.ticket < ticket)
    }

    /// The live grants that suspend `op` on `cell` by `ctx` (ADR-018 B.5; ADR-019 I.2,
    /// I.4): empty exactly when [`shared_access`](Self::shared_access) admits the access, which
    /// asks the same function, `visit_suspending_among`. Allocates the answer (the waiting forms and
    /// the diagnostics ask, never a settlement).
    pub fn suspending_grants(
        &self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
    ) -> Vec<&Grant> {
        let mut suspending = Vec::new();
        let _ = self.visit_suspending_among(ctx, cell, op, Consulted::All, &mut |g| {
            suspending.push(g);
            ControlFlow::<()>::Continue(())
        });
        suspending
    }

    /// Visits the grants over `cell`, of those `consulted` names, that suspend `op` by `ctx`, until
    /// `f` breaks: the rule ([`visit_suspending`](Self::visit_suspending)) as
    /// [`shared_access`](Self::shared_access) and [`suspending_grants`](Self::suspending_grants) ask
    /// it, for the leases in the context.
    fn visit_suspending_among<'a, B>(
        &'a self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
        consulted: Consulted,
        f: &mut impl FnMut(&'a Grant) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let consults = |g: &Grant| consulted.consults(g, ctx);
        self.visit_suspending(cell, op, ctx.pid, consults, |g| holds_in(g, ctx), f)
    }

    /// Visits the grants over `cell`, of those `consults` names, that suspend `op` by the process
    /// `pid`, which holds the ones `held` names, until `f` breaks: the one rule of every question
    /// about a lent cell. A grant that covers other cells of the storage and not this one has no part
    /// in it, whoever holds it. Allocates nothing.
    ///
    /// Exclusive grants over one cell are nested, each lent on from the one outside it
    /// (§4.15.2). What the accessor holds decides first (§4.15.4: an exclusive lease authorizes
    /// reads and writes within its footprint): for the holder of an exclusive grant, only what
    /// was lent on from it suspends an access, however many grants enclose it. For anyone else
    /// every exclusive grant does, the outermost one included, which returns last — and every
    /// read-only grant for a write —, unless a read-only sub-lease held by `ctx` admits a read.
    /// Without an exclusive grant every read-only grant suspends a write and nothing a read.
    fn visit_suspending<'a, B>(
        &'a self,
        cell: SharedCell,
        op: Access,
        pid: u64,
        consults: impl Fn(&Grant) -> bool,
        held: impl Fn(&Grant) -> bool,
        f: &mut impl FnMut(&'a Grant) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let exclusive = |g: &Grant| g.kind == LeaseKind::Exclusive;
        let holder = self.any_cell_grant(cell, |g| consults(g) && exclusive(g) && held(g));
        let reader = op == Access::Read
            && self.any_cell_grant(cell, |g| {
                consults(g) && g.kind == LeaseKind::ReadOnly && g.parent.is_some() && held(g)
            });
        self.visit_cell_grants(cell, &mut |g| {
            let suspended = if holder {
                let from_mine = |lease| {
                    self.grants
                        .get(lease)
                        .is_some_and(|outer| exclusive(outer) && held(outer))
                };
                g.parent.is_some_and(from_mine) && suspends(g, pid, op)
            } else {
                op == Access::Write || (exclusive(g) && !reader)
            };
            match consults(g) && suspended {
                true => f(g),
                false => ControlFlow::Continue(()),
            }
        })
    }

    /// The at-once rule of a waiting access (ADR-019 I.2, F-34.3-217; §4.14.2): whether an
    /// ordinary grant that suspends `op` by `ctx` on `cell` is held by an execution of
    /// `ancestry` — the waiter and its structured ancestors, nearest first, as
    /// `mt_ledger::Ledger::structured_ancestry` answers them —, a grant that cannot return
    /// before the waiter settles; the access then signals `AccessSuspended` at once instead of
    /// queueing. A grant held by an operation's pid block is held by each of its pids (B.7).
    pub fn suspended_by_ancestry(
        &self,
        ctx: &AuthorityContext,
        cell: SharedCell,
        op: Access,
        ancestry: &[Pid],
    ) -> bool {
        self.suspending_grants(ctx, cell, op)
            .into_iter()
            .filter(|g| g.class == GrantClass::Ordinary)
            .any(|g| ancestry.iter().any(|a| g.holds(a.0)))
    }

    /// What the queued waiting access of `pid` in `queue` depends on (ADR-019 I.4; Foundation
    /// §31: "a waiting shared-storage access … as a known dependency on the holders of the
    /// ordinary grants that suspend it"): the holders of the ordinary grants that suspend it —
    /// judged with the leases over the storage that `pid` holds, as its own context would —;
    /// when none suspends it and it waits for its turn behind an earlier access to the same slot
    /// that none suspends either, that one (`next_admitted_access`); [`AccessDependency::Unknown`]
    /// otherwise (about to proceed, or no longer queued). A transaction waiting at its retry point
    /// among the queue's retry waiters (I.3, WS-A9.2b) depends on the holders alike, and never on
    /// another access: it holds no place in the order of its slot. Diagnostics only: allocates.
    pub fn access_dependency(&self, queue: AccessWaitIdx, pid: Pid) -> AccessDependency {
        let queues = &self.access_queues;
        // ADR-019 F.3, I.4 (WS-A9.3): a wait for a transaction-local grant's return depends on the
        // grant's holder, the granting attempt's process — implementation diagnostics only
        // (§4.16.7).
        if let Some(lease) = queues.lease(queue) {
            return match self.grants.get(lease) {
                Some(g) if queues.lease_waiters(queue).contains(&pid) => {
                    AccessDependency::Holders(vec![g.holder])
                }
                _ => AccessDependency::Unknown,
            };
        }
        // ADR-020 I.5: a transaction waiting at its retry point for a pending count waits behind
        // the waiters registered in it — an ordinary waiter, or an older transaction.
        if queues.count_key(queue).is_some() {
            return match queues.first_blocking(queue, None) {
                Some(first) if queues.is_count_waiter(queue, pid) => {
                    AccessDependency::Behind(first)
                }
                _ => AccessDependency::Unknown,
            };
        }
        let (op, slot, queued) = match (
            queues.ticket_of(queue, pid),
            queues.retry_waiter(queue, pid),
        ) {
            (Some(ticket), _) => (ticket.op, ticket.slot, true),
            (None, Some(waiter)) => (waiter.op, waiter.slot, false),
            (None, None) => return AccessDependency::Unknown,
        };
        let Some(cell) = queues.cell(queue, slot) else {
            return AccessDependency::Unknown;
        };
        if let Some(awaited) = queues.ticket_of(queue, pid).and_then(|t| t.awaits) {
            return match self.grants.get(awaited.lease) {
                Some(_) => AccessDependency::Holders(self.holders_awaited(pid, cell, op, awaited)),
                None => match self.next_admitted_access(cell) {
                    Some(first) if first.pid != pid => AccessDependency::Behind(first.pid),
                    _ => AccessDependency::Unknown,
                },
            };
        }
        let mut ctx = AuthorityContext::unbound(pid.0);
        ctx.leases = self
            .grants_held_by(pid.0)
            .filter(|g| g.coverage.storage() == Some(cell.storage))
            .map(|g| g.lease)
            .collect();
        let suspending = self.suspending_grants(&ctx, cell, op);
        let mut holders: Vec<Pid> = Vec::new();
        for g in &suspending {
            if g.class == GrantClass::Ordinary && !holders.contains(&g.holder) {
                holders.push(g.holder);
            }
        }
        // Only transaction-local grants of other attempts suspend it (F.3, I.4): an edge to their
        // holders, the granting attempts' processes.
        if holders.is_empty() {
            for g in &suspending {
                if g.is_external_local(pid.0, None) && !holders.contains(&g.holder) {
                    holders.push(g.holder);
                }
            }
        }
        if !holders.is_empty() {
            return AccessDependency::Holders(holders);
        }
        match self.next_admitted_access(cell).filter(|_| queued) {
            Some(first) if first.pid != pid => AccessDependency::Behind(first.pid),
            _ => AccessDependency::Unknown,
        }
    }

    /// The holders of the grants for which `pid` waits with its access `op` to the slot `cell` of an
    /// object of a shared region (§31): of every ordinary one that suspends it, and of the one it waits
    /// for now, which may be transaction-local. Diagnostics only: allocates.
    fn holders_awaited(
        &self,
        pid: Pid,
        cell: SharedCell,
        op: Access,
        awaited: AwaitedGrant,
    ) -> Vec<Pid> {
        let mut ctx = AuthorityContext::unbound(pid.0);
        ctx.leases = self.grants_held_by(pid.0).map(|g| g.lease).collect();
        let mut holders: Vec<Pid> = Vec::new();
        let now = self.grants.get(awaited.lease).map(|g| g.holder);
        let probe = SlotProbe::of_slot(cell.storage, cell.hash, cell.slot);
        self.visit_region_suspending(&ctx, awaited.tag, op, &probe, &mut |g| {
            if !holders.contains(&g.holder) {
                holders.push(g.holder);
            }
        });
        holders.extend(now.filter(|now| !holders.contains(now)));
        holders
    }

    /// Which grant an access `op` by `ctx` to an object of a shared region waits for inside a waiting-access
    /// selection (§4.14.5 "The waiting access"). `ancestry` is the accessing execution and its structured
    /// ancestors. The grants are looked at anew under one lock: what refused the access a moment ago may
    /// have returned.
    pub fn awaited(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &SlotProbe,
        ancestry: &[Pid],
    ) -> Awaited {
        let verdict = self.verdict_at(ctx, tag, op, || Some(*probe)).verdict;
        if verdict != Err(crate::AccessFault::Suspended) {
            return Awaited::Nothing;
        }
        let mut at_once = false;
        let mut found: Option<&Grant> = None;
        self.visit_region_suspending(ctx, tag, op, probe, &mut |g| {
            at_once |= ancestry.iter().any(|a| g.holds(a.0));
            // The outermost returns last, so whoever waits for it is not woken for nothing.
            if found.is_none() || g.parent.is_none() {
                found = Some(g);
            }
        });
        match found {
            Some(g) if !at_once => Awaited::Grant {
                lease: g.lease,
                slot: self.first_lent_slot(g, SubdivisionId(tag.0), probe),
            },
            _ => Awaited::AtOnce,
        }
    }

    /// Which grant an ordinary allocation by `ctx` into the shared region `region`, which a grant over the whole
    /// region excludes, waits for inside a waiting-access selection (§4.14.5 "Waiting allocation"): as
    /// [`awaited`](Self::awaited) for a write at the region's root, ranges and subregions left out. `None` where
    /// the allocation signals at once: the execution or a structured ancestor holds such a grant, or the region
    /// is not shared.
    pub fn growth_awaited(
        &self,
        ctx: &AuthorityContext,
        region: RegionId,
        ancestry: &[Pid],
    ) -> Option<LeaseIdx> {
        let no_slot = SlotProbe {
            target: Oop::NULL,
            hash: 0,
            first: 0,
            len: 0,
            named: false,
        };
        let root = self.region(region)?.root_sub.tag();
        match self.awaited(ctx, root, Access::Write, &no_slot, ancestry) {
            Awaited::Grant { lease, .. } => Some(lease),
            Awaited::AtOnce | Awaited::Nothing => None,
        }
    }

    /// Visits the ordinary grants that suspend `op` by `ctx` on the slots `probe` of an object of the
    /// shared region whose subdivision `tag` names; none for an object of another region. A grant may be
    /// visited twice. One from which a lease of `ctx` over the object was lent on suspends nothing for it
    /// (§4.15.4).
    fn visit_region_suspending<'a>(
        &'a self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &SlotProbe,
        f: &mut impl FnMut(&'a Grant),
    ) {
        let sub = SubdivisionId(tag.0);
        let Some(region) = (self.subdivision(tag).map(|s| s.region))
            .filter(|&region| self.is_shared_region(region))
        else {
            return;
        };
        let over =
            |g: &Grant| self.covers_sub(&g.coverage, sub) || range_overlaps(&g.coverage, probe);
        let encloses_mine = |g: &Grant| {
            (ctx.leases.iter().filter_map(|&l| self.grants.get(l)))
                .filter(|mine| mine.holds(ctx.pid) && mode_permits(mine.kind, op) && over(mine))
                .any(|mine| self.was_lent_on_from(mine, g.lease))
        };
        let mut visit = |g: &'a Grant| {
            let suspending = g.class == GrantClass::Ordinary && suspends(g, ctx.pid, op);
            if suspending && over(g) && !encloses_mine(g) {
                f(g);
            }
        };
        for &lease in self.grants.subtrees_of(region) {
            if let Some(g) = self.grants.get(lease) {
                visit(g);
            }
        }
        let _ = (self.grants).visit_ranges_over(probe, &mut |g: &'a Grant| {
            visit(g);
            ControlFlow::<()>::Continue(())
        });
    }

    /// Whether `grant` was lent on from the grant `outer`, directly or through others (§4.15.2).
    fn was_lent_on_from(&self, grant: &Grant, outer: LeaseIdx) -> bool {
        let mut at = grant.parent;
        while let Some(lease) = at {
            if lease == outer {
                return true;
            }
            at = self.grants.get(lease).and_then(|g| g.parent);
        }
        false
    }

    /// The first of the slots `probe` that `grant` covers: the one at which an access that touches them in
    /// their order waits.
    fn first_lent_slot(&self, grant: &Grant, sub: SubdivisionId, probe: &SlotProbe) -> u32 {
        let first = match probe.len {
            0 if probe.named => crate::fresh::NAMED_SLOTS,
            _ => probe.first,
        };
        if self.covers_sub(&grant.coverage, sub) {
            return first;
        }
        let mut lent = u32::MAX;
        for_each_range(&grant.coverage, &mut |part| {
            if range_overlaps(part, probe)
                && let Coverage::Range { first: begins, .. } = part
            {
                lent = lent.min((*begins).max(first));
            }
        });
        lent
    }

    /// The live grants `pid` holds (ADR-018 B.4: the borrow coverage of `validate_result`),
    /// those of an operation's pid block that spans it included (B.7).
    pub fn grants_held_by(&self, pid: u64) -> impl Iterator<Item = &Grant> {
        let blocks = self
            .grants
            .blocks
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .filter(move |g| g.holder.0 != pid && g.holds(pid));
        self.grants
            .held_by(pid)
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .chain(blocks)
    }

    /// Makes the installed grant of `lease` one held by an operation's pid block: the `span`
    /// pids from its holder's (ADR-018 B.7; WS-F3.6) — a read-only footprint lent to every
    /// invocation of a parallel collection or reduction, which the operation holds as one grant
    /// whatever its width. Called right after the acceptance installed it, before any invocation
    /// starts; `false` for an unknown lease or an exclusive grant (only a read-only footprint is
    /// lent to many at once).
    pub fn set_holder_span(&mut self, lease: LeaseIdx, span: u32) -> bool {
        let Some(grant) = self.grants.by_lease.get_mut(&lease) else {
            return false;
        };
        if grant.kind != LeaseKind::ReadOnly {
            return false;
        }
        grant.span = span.max(1);
        if grant.span > 1 && !self.grants.blocks.contains(&lease) {
            self.grants.blocks.push(lease);
        }
        true
    }

    /// Whether a live grant covers the storage of `target`, an object tagged `tag` whose identity
    /// hash is `hash`: a subtree containing its subdivision, or a range of it (ADR-018 C.8: the
    /// structural operations a grant forbids — registration, a resize, a layout change — refuse
    /// with `BorrowConflict` while one does).
    pub fn storage_is_lent(&self, tag: mt_core::Tag, target: Oop, hash: u32) -> bool {
        self.storage_lent_by(tag, target, hash, None) != Lent::No
    }

    /// Who lends some of the storage of `target` (tagged `tag`, identity hash `hash`), for a
    /// structural operation by the execution of `ctx` (ADR-018 C.8; ADR-019 F.3, slice WS-A9.3;
    /// ADR-020 I.1; §4.16.6: "registration, unregistration, or structural modification"), in
    /// ADR-020 D.3's order: [`Lent::Ordinary`] when an ordinary grant covers it, an independent
    /// reason for `BorrowConflict`; [`Lent::Local`] when only transaction-local grants do and one
    /// is another transaction's, which the operation waits for; [`Lent::Family`] when only grants
    /// of the execution's own transaction do (`OwnershipError`); [`Lent::No`] otherwise. With
    /// `ctx` `None` every grant counts as ordinary.
    ///
    /// The lenders are the region's listed grants that cover the subdivision and the grants with
    /// a range part over the object, which the range index finds by its identity hash (ADR-022 J
    /// row 4), confirmed against the target.
    pub fn storage_lent_by(
        &self,
        tag: mt_core::Tag,
        target: Oop,
        hash: u32,
        ctx: Option<&AuthorityContext>,
    ) -> Lent {
        self.slots_lent_by(tag, target, hash, (0, u32::MAX), ctx)
    }

    /// [`storage_lent_by`](Self::storage_lent_by) for the indexed slots `first..first + len` (0-based)
    /// of `target` alone, as the registration of a range asks (§4.13.3: a range "contains no
    /// location that a live ordinary borrow covers when it is registered"). No location, no
    /// borrow of it: an empty range meets only an allocation lease over its object.
    pub fn slots_lent_by(
        &self,
        tag: mt_core::Tag,
        target: Oop,
        hash: u32,
        (first, len): (u32, u32),
        ctx: Option<&AuthorityContext>,
    ) -> Lent {
        if self.grants.is_empty() {
            return Lent::No;
        }
        let Some(region) = self.region_of_tag(tag) else {
            return Lent::No;
        };
        let sub = SubdivisionId(tag.0);
        let probe = SlotProbe {
            target,
            hash,
            first,
            len,
            named: false,
        };
        let mut lent = LentBy::default();
        for &lease in self.grants.subtrees_of(region) {
            if let Some(g) = self.grants.get(lease)
                && (len > 0 || g.kind == LeaseKind::Allocation)
                && self.covers_sub(&g.coverage, sub)
                && lent.add(g, ctx).is_break()
            {
                return Lent::Ordinary;
            }
        }
        if self
            .grants
            .visit_ranges_over(&probe, &mut |g| lent.add(g, ctx))
            .is_break()
        {
            return Lent::Ordinary;
        }
        lent.lent()
    }

    /// Who lends one of the cells `first..first + len` (0-based) of the shared storage `storage`, whose
    /// identity hash is `hash`, for a registration by the execution of `ctx`, its manager (§4.13.3,
    /// §4.14.1), classified as [`storage_lent_by`](Self::storage_lent_by) does. An empty range has no
    /// cell that anybody could lend.
    pub fn cells_lent_by(
        &self,
        (storage, hash): (Oop, u32),
        (first, len): (u32, u32),
        ctx: &AuthorityContext,
    ) -> Lent {
        let probe = SlotProbe {
            target: storage,
            hash,
            first,
            len,
            named: false,
        };
        let mut lent = LentBy::default();
        match self
            .grants
            .visit_ranges_over(&probe, &mut |g| lent.add(g, Some(ctx)))
        {
            ControlFlow::Break(_) => Lent::Ordinary,
            ControlFlow::Continue(()) => lent.lent(),
        }
    }

    /// Who lends footprint `footprint` (ADR-018 C.8, §4.13.5; ADR-019 F.3): the grants whose
    /// footprint is `footprint` or a union containing it, classified for the unregistering
    /// execution of `ctx` as [`storage_lent_by`](Self::storage_lent_by) does.
    pub fn footprint_lent_by(
        &self,
        footprint: FootprintId,
        ctx: Option<&AuthorityContext>,
    ) -> Lent {
        let Some(record) = self.footprint(footprint) else {
            return Lent::No;
        };
        Lent::of(self.lenders_of(footprint, record.region), ctx)
    }

    /// The slow path of the barrier with grants (ADR-018 B.4 steps 1 and 3; ADR-002 (a)–(c)):
    /// the verdict for `ctx`'s `op` on objects tagged `tag`, or the refusal. Unknown and retired
    /// tags, escrowed, discarded and runtime regions refuse; the shared domain admits; the owner
    /// (or the active turn of the owning actor) is admitted unless a live grant covering the
    /// subdivision suspends it; a non-owner is admitted by a lease of its context that covers
    /// the subdivision with the operation's mode and whose own sub-leases do not suspend it there.
    /// A subdivision with live range grants answers per object and slot: without them (a check
    /// by tag alone) it refuses — use [`verdict_at`](Self::verdict_at).
    ///
    /// The verdict alone: [`verdict_at`](Self::verdict_at) answers it with its decider (ADR-020
    /// D.3), which a check by tag — the tables' `check`, the tests — does not record.
    pub fn verdict(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
    ) -> Result<Verdict, crate::AccessFault> {
        self.verdict_at(ctx, tag, op, || None).verdict
    }

    /// [`verdict`](Self::verdict) for one access to known slots (ADR-018 B.4 step 4): when the
    /// subdivision has live range grants, `probe` names the object and the slots, and the access
    /// is decided for them, never cached ([`Verdict::RangeChecked`]): a lease of the context
    /// whose range contains every slot touched admits it (unless a sub-lease it issued covers
    /// one of them); otherwise the subdivision's verdict admits it unless a range grant over one
    /// of those slots suspends the context there — an exclusive range lent to another holder,
    /// or any read-only range for a write. A bulk access is thereby admitted only when the whole
    /// interval is. `probe` runs only for such a subdivision; `None` refuses.
    ///
    /// A refusal is classified by ADR-019 I.1's rule (the module documentation):
    /// [`Suspended`](crate::AccessFault::Suspended) when the context's authority is present and
    /// only the live grants that exclude it refuse the access,
    /// [`Ownership`](crate::AccessFault::Ownership) otherwise. Admitted accesses never reach the
    /// classification.
    ///
    /// **Transaction-local exclusions** (ADR-019 F.3; ADR-020 I.1, D.3; §4.16.6) are told apart in
    /// D.3's order of the reasons, each by deciding again over fewer grants: a refusal that the
    /// ordinary grants alone give — missing authority or an ordinary grant's suspension — is an
    /// independent reason, classified by ADR-019 I.1's rule as above; otherwise the access is
    /// *otherwise authorized*, and when another transaction's grant excludes it the verdict is
    /// [`Coordinate(lease)`](crate::AccessFault::Coordinate), naming one such grant, never a
    /// refusal; when only a grant of the context's own transaction excludes it — its family's,
    /// `AuthorityContext::family` — the verdict is [`Ownership`](crate::AccessFault::Ownership),
    /// what its own authority gives under the exclusion, never `AccessSuspended` (§20.13; ADR-020
    /// I.1). While no transaction-local grant lives a refusal pays one load for it.
    ///
    /// **The decider** (ADR-020 D.3, A.3; slice WS-A10.1): the verdict comes with the authority
    /// that decided it, which a member's witness records at a refill and for every verdict the
    /// barrier never caches. An admission: region 0's `None`, the context's ownership or own lease
    /// or fresh storage `Own`, a lease an operation's pid block holds the parent's, a shared
    /// region's openness `External`. A refusal: missing authority `Own` (an escrowed or discarded
    /// unit's region `External`), an ordinary grant's suspension and another transaction's
    /// exclusion `External`, a family grant's exclusion its position or the parent's
    /// ([`Grant::family_decider`]). This is the slow path: a cache hit computes no decider.
    pub fn verdict_at(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: impl FnOnce() -> Option<SlotProbe>,
    ) -> Decided<Result<Verdict, crate::AccessFault>> {
        let mut probe = LazyProbe::new(probe);
        match self.decide(ctx, tag, op, &mut probe, Consulted::All) {
            Ok(verdict) => Decided::new(Ok(verdict), self.admission_decider(ctx, tag, op, verdict)),
            Err(_) => self.classify_refusal(ctx, tag, op, &mut probe),
        }
    }

    /// The classification of a refused access in ADR-020 D.3's order (see
    /// [`verdict_at`](Self::verdict_at)), with its decider. Called for refusals only, so it may
    /// walk.
    fn classify_refusal<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
    ) -> Decided<Result<Verdict, crate::AccessFault>> {
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        if self.has_local_exclusions()
            && self
                .decide(ctx, tag, op, probe, Consulted::Ordinary)
                .is_ok()
        {
            // Otherwise authorized (§4.16.6): only transaction-local grants refuse it — another
            // transaction's first, the family's only when nothing else does (D.3).
            if self
                .decide(ctx, tag, op, probe, Consulted::WithoutFamily)
                .is_err()
            {
                if let Some(g) = self.local_exclusion(ctx, tag, op, probe, Locality::External) {
                    return Decided::new(Err(Coordinate(g.lease)), Decider::External);
                }
            } else if let Some(g) = self.local_exclusion(ctx, tag, op, probe, Locality::Family) {
                return Decided::new(Err(Ownership), g.family_decider());
            } else if let Some(decider) = self.fresh_family_default(ctx, SubdivisionId(tag.0)) {
                // A member's transaction-local default allocation lease, which has no grant
                // entry (ADR-018 A9.1; ADR-020 H.2, slice WS-A10.2): the family's verdict too.
                return Decided::new(Err(Ownership), decider);
            }
        }
        if self.authority_present(ctx, tag, op, probe) {
            Decided::new(Err(Suspended), Decider::External)
        } else {
            Decided::new(Err(Ownership), self.missing_authority_decider(tag))
        }
    }

    /// The decider of an access a context lacks the authority for (ADR-020 D.3): the context's
    /// own authority (`Own`), but for an escrowed or discarded unit's region, a region's state
    /// (`External`), and the runtime's own storage, which nothing changes (`None`).
    fn missing_authority_decider(&self, tag: mt_core::Tag) -> Decider {
        match self
            .subdivision(tag)
            .and_then(|s| self.region(s.region))
            .map(|r| r.domain)
        {
            Some(Domain::Escrow | Domain::Discarded) => Decider::External,
            Some(Domain::Runtime) => Decider::None,
            _ => Decider::Own,
        }
    }

    /// The decider of an admitted access (ADR-020 D.3): region 0 `None`; ownership, the
    /// context's own fresh storage and its own leases `Own`; a lease an operation's pid block
    /// holds (`Grant::span` above 1: the operation's, ADR-018 B.7) the parent's; a shared region's
    /// openness, which another execution's grant would change, `External`.
    fn admission_decider(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        verdict: Verdict,
    ) -> Decider {
        let Some(sub) = self.subdivision(tag) else {
            return Decider::Own;
        };
        let sub_id = SubdivisionId(tag.0);
        // The leases of the context that permit the operation in the region.
        let held = || {
            (ctx.leases.iter().filter_map(|&l| self.grants.get(l))).filter(|g| {
                g.holds(ctx.pid) && g.region == Some(sub.region) && mode_permits(g.kind, op)
            })
        };
        // Those that cover the subdivision, by span.
        let lease_decider = || {
            let mut decider = None;
            for g in held() {
                if g.coverage.has_ranges() || self.covers_sub(&g.coverage, sub_id) {
                    if g.span <= 1 {
                        return Some(Decider::Own);
                    }
                    decider = Some(Decider::Parent);
                }
            }
            decider
        };
        match verdict {
            Verdict::Owner if sub.region == self.shared_region() => Decider::None,
            Verdict::Owner | Verdict::RangeChecked(None) => Decider::Own,
            // Decided at each access of a holder: what its loans cover is asked only where one of
            // them is an operation's.
            Verdict::Lease(_) | Verdict::RangeChecked(Some(_)) if held().all(|g| g.span <= 1) => {
                Decider::Own
            }
            Verdict::Lease(_) | Verdict::RangeChecked(Some(_)) => {
                lease_decider().unwrap_or(Decider::Own)
            }
            Verdict::Shared { .. } => lease_decider().unwrap_or(Decider::External),
        }
    }

    /// The live transaction-local grant of `locality` for `ctx` — another transaction's
    /// ([`Locality::External`]) or the context's own transaction's ([`Locality::Family`]) — over
    /// the accessed storage that excludes the access (ADR-019 F.3; ADR-020 I.1): the grant the
    /// access coordinates with, or whose exclusion decides its `OwnershipError`. Called for
    /// refusals only: the region's listed grants over the subdivision, then the grants over the
    /// slots touched through the range index (ADR-022 J row 4), never a walk over the family's.
    fn local_exclusion<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
        locality: Locality,
    ) -> Option<&Grant> {
        let region = self.subdivision(tag)?.region;
        let sub = SubdivisionId(tag.0);
        let probed = probe.get();
        let excluding =
            |g: &Grant| g.locality(ctx.pid, ctx.family) == locality && suspends(g, ctx.pid, op);
        self.grants
            .subtrees_of(region)
            .iter()
            .filter_map(|&l| self.grants.get(l))
            .find(|g| {
                excluding(g)
                    && (self.covers_sub(&g.coverage, sub)
                        || probed.is_some_and(|p| range_overlaps(&g.coverage, &p)))
            })
            .or_else(|| probed.and_then(|p| self.grants.find_range_over(&p, excluding)))
    }

    /// The decision of [`verdict_at`](Self::verdict_at) before a refusal is classified, over the
    /// live grants `consulted` names (ADR-019 F.3). For a subdivision with live range grants the
    /// grants over the slots touched — sub-leases of the context's range lease, suspending ranges
    /// — come from the range index (ADR-022 J row 4): O(log n) in the object's range grants where
    /// M4 walked them all, twice.
    fn decide<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        use crate::AccessFault::Ownership;
        let Some(sub) = self.subdivision(tag) else {
            return Err(Ownership);
        };
        if sub.range_grants == 0 {
            return self.subtree_verdict(ctx, tag, op, consulted);
        }
        let Some(probe) = probe.get() else {
            return Err(Ownership);
        };
        let domain = self.region(sub.region).map(|r| r.domain);
        // A shared region's object stays a shared access, decided per access and never cached
        // while a range grant lives over its subdivision (ADR-019 J.3, J.6).
        let shared = self.is_shared_region(sub.region);
        // A range lease of the context containing every slot touched.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if !g.holds(ctx.pid)
                || g.region != Some(sub.region)
                || !mode_permits(g.kind, op)
                || !self.lends_every_slot(g, &probe)
            {
                continue;
            }
            let lent_on = self.grants.any_range_over(&probe, |h| {
                h.parent == Some(lease) && consulted.suspends(h, ctx, op)
            });
            if !lent_on && let Some(domain) = domain {
                return Ok(if shared {
                    Verdict::Shared { cached: false }
                } else {
                    Verdict::RangeChecked(Some(domain))
                });
            }
        }
        // The subdivision's verdict, unless a range over a slot touched suspends the context.
        let verdict = self.subtree_verdict(ctx, tag, op, consulted)?;
        let suspended = self
            .grants
            .any_range_over(&probe, |g| consulted.suspends(g, ctx, op));
        if suspended {
            return Err(Ownership);
        }
        Ok(match verdict {
            Verdict::Shared { .. } => Verdict::Shared { cached: false },
            _ => Verdict::RangeChecked(verdict.lease_domain()),
        })
    }

    /// Whether one range of the live grant `g` contains every slot that `probe` touches. This is asked at
    /// each access of the holder, so the range index finds that range in a grant of many parts.
    fn lends_every_slot(&self, g: &Grant, probe: &SlotProbe) -> bool {
        if g.coverage.flat_parts().len() <= PAIRWISE_DIRECT {
            return range_contains(&g.coverage, probe);
        }
        let first = SlotProbe { len: 1, ..*probe };
        (self.grants)
            .visit_parts_over(&first, &mut |over, part| match over.lease == g.lease
                && range_contains(part, probe)
            {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            })
            .is_break()
    }

    /// The verdict by subdivision alone (steps 1 and 3 of B.4), ranges aside, over the live
    /// grants `consulted` names (ADR-019 F.3).
    fn subtree_verdict(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        use crate::AccessFault::Ownership;
        let Some(sub) = self.subdivision(tag) else {
            return Err(Ownership);
        };
        // A retired tag belongs to no region (ADR-017 H, ADR-018 G.3).
        let region_id = sub.region;
        let Some(region) = self.region(region_id) else {
            return Err(Ownership);
        };
        let sub_id = SubdivisionId(tag.0);
        match region.domain {
            // Region 0, which the barrier dispatches by its constant tag before any table.
            Domain::Shared if region_id == self.shared_region() => return Ok(Verdict::Owner),
            // A shared region of ordinary objects (ADR-019 J.3, J.6).
            Domain::Shared => {
                return self.shared_region_verdict(ctx, region_id, sub_id, op, consulted);
            }
            // An alias into an escrowed or discarded unit fails before touching contents
            // (§4.19, §4.20.1; F-34.3-033; ADR-011 E.3).
            Domain::Escrow | Domain::Discarded | Domain::Runtime => return Err(Ownership),
            Domain::Process(_) | Domain::Actor(_) => {}
        }
        // Fresh storage (B.4 step 2; WS-A8): a live allocation lease's holder alone — its
        // transaction-local holders passed over as `consulted` says (ADR-020 H.2, I.1).
        if let Some(verdict) = self.fresh_verdict(ctx, sub_id, region.domain, consulted) {
            return verdict;
        }
        // The region's listed grants: a grant of ranges only covers no subdivision, so it can
        // neither suspend the owner nor a lease here (ADR-022 J row 4).
        let grants: &[LeaseIdx] = if self.grants.is_empty() {
            &[]
        } else {
            self.grants.subtrees_of(region_id)
        };
        // Ownership (§4.2; turn authority §14.1, ADR-017 A.3), suspended by a covering grant.
        if Principal::of(ctx).holds(region.domain) {
            let suspended = grants.iter().any(|&l| {
                self.grants.get(l).is_some_and(|g| {
                    self.covers_sub(&g.coverage, sub_id) && consulted.suspends(g, ctx, op)
                })
            });
            return if suspended {
                Err(Ownership)
            } else {
                Ok(Verdict::Owner)
            };
        }
        // A lease of the context (§4.15.4–4.15.5), unless one of its sub-leases suspends it here.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if g.region != Some(region_id)
                || !g.holds(ctx.pid)
                || !mode_permits(g.kind, op)
                || !self.covers_sub(&g.coverage, sub_id)
            {
                continue;
            }
            let lent_on = grants.iter().any(|&l| {
                self.grants.get(l).is_some_and(|h| {
                    h.parent == Some(lease)
                        && self.covers_sub(&h.coverage, sub_id)
                        && consulted.suspends(h, ctx, op)
                })
            });
            if !lent_on {
                return Ok(Verdict::Lease(region.domain));
            }
        }
        Err(Ownership)
    }

    /// The verdict by subdivision over an object of the shared region of ordinary objects
    /// `region` (§4.14.5 "Access", §4.15.4–4.15.6; ADR-019 J.3, J.6), ranges aside, over the live
    /// grants `consulted` names. The region is open: every execution may read and write its
    /// objects' slots unless an accepted borrow suspends the access. So:
    ///
    /// - no live grant covers the subdivision: [`Verdict::Shared`] with `cached` — the barrier
    ///   keeps it in `cache_sh`, which every grant's or registration's acceptance over a shared
    ///   region flushes inside its quiescence round (J.6);
    /// - a grant covers it: the access is decided per access and never cached — admitted for the
    ///   holder of a covering lease of the context whose mode permits it (an exclusive borrower,
    ///   or a read-only one reading) unless a sub-lease it delegated suspends it there, and for
    ///   everyone else unless a covering grant suspends the operation (an exclusive grant held by
    ///   another, any read-only grant before a write); a refusal is `OwnershipError` here, which
    ///   [`verdict_at`](Self::verdict_at) classifies `AccessSuspended`, since the region's
    ///   openness is authority every context has ([`authority_present`](Self::authority_present)),
    ///   or `Coordinate` when only another attempt's transaction-local grant refuses it (F.3).
    fn shared_region_verdict(
        &self,
        ctx: &AuthorityContext,
        region: RegionId,
        sub: SubdivisionId,
        op: Access,
        consulted: Consulted,
    ) -> Result<Verdict, crate::AccessFault> {
        // The region's listed grants, the only ones that cover a subdivision (ADR-022 J row 4).
        let grants: &[LeaseIdx] = if self.grants.is_empty() {
            &[]
        } else {
            self.grants.subtrees_of(region)
        };
        let covering = || {
            grants
                .iter()
                .filter_map(|&l| self.grants.get(l))
                .filter(move |g| self.covers_sub(&g.coverage, sub))
        };
        if covering().next().is_none() {
            return Ok(Verdict::Shared { cached: true });
        }
        // A lease of the context (§4.15.4–4.15.5), unless one of its sub-leases suspends it here.
        for &lease in &ctx.leases {
            let Some(g) = self.grants.get(lease) else {
                continue;
            };
            if g.region != Some(region)
                || !g.holds(ctx.pid)
                || !mode_permits(g.kind, op)
                || !self.covers_sub(&g.coverage, sub)
            {
                continue;
            }
            let lent_on =
                covering().any(|h| h.parent == Some(lease) && consulted.suspends(h, ctx, op));
            if !lent_on {
                return Ok(Verdict::Shared { cached: false });
            }
        }
        // The region's openness, suspended by a covering grant (§4.15.6).
        if covering().any(|g| consulted.suspends(g, ctx, op)) {
            return Err(crate::AccessFault::Ownership);
        }
        Ok(Verdict::Shared { cached: false })
    }

    /// ADR-019 I.1's rule for a refused access (§4.11.4, §4.15.6): whether `ctx` has the
    /// authority `op` needs on objects tagged `tag` — the slots `probe` names when the
    /// subdivision has live range grants — once the live grants that exclude it are removed:
    /// ownership of a process or actor region (or the active turn of its actor, ADR-017 A.3);
    /// a lease of its context whose mode permits `op` and which covers the subdivision, or every
    /// slot touched; or a live fresh-storage holder at the subdivision or above it that the
    /// context is ([`holds_fresh_in_chain`](Self::holds_fresh_in_chain)), the others' leases
    /// having ended and consolidated (ADR-018 C.4). No suspension is consulted: an exclusive
    /// grant to another holder, a sub-lease delegated from the context's own lease, a read-only
    /// grant before a write and another holder's fresh storage are what the rule removes, while
    /// the leases the context holds stay. Unknown and retired tags, and escrowed, discarded and
    /// runtime regions, have no such authority. Called for refusals only, so it may walk.
    ///
    /// The rule removes ordinary grants; a transaction-local grant's exclusion is §4.16.6's
    /// coordination or the family's `OwnershipError`, which [`verdict_at`](Self::verdict_at) tells
    /// apart before it asks this (ADR-019 F.3, WS-A9.3; ADR-020 I.1, D.3, WS-A10.1): a refusal
    /// reaches this walk only when something besides transaction-local grants refuses it — an
    /// independent reason, decided first —, so the walk need not tell the classes apart.
    fn authority_present<F: FnOnce() -> Option<SlotProbe>>(
        &self,
        ctx: &AuthorityContext,
        tag: mt_core::Tag,
        op: Access,
        probe: &mut LazyProbe<F>,
    ) -> bool {
        let Some(sub) = self.subdivision(tag) else {
            return false;
        };
        let region_id = sub.region;
        let Some(region) = self.region(region_id) else {
            return false;
        };
        // A shared region of ordinary objects is open to every execution (§4.14.5 "Access";
        // ADR-019 J.3): only a live grant can refuse an access to it, so every refusal there is
        // a suspension (`AccessSuspended`, F-34.3-226) — the borrower's own write under its
        // read-only lease included, which the region's openness would otherwise admit.
        if self.is_shared_region(region_id) {
            return true;
        }
        if !matches!(region.domain, Domain::Process(_) | Domain::Actor(_)) {
            return false;
        }
        let sub_id = SubdivisionId(tag.0);
        let permitting = || {
            ctx.leases
                .iter()
                .filter_map(|&l| self.grants.get(l))
                .filter(|g| {
                    g.holds(ctx.pid) && g.region == Some(region_id) && mode_permits(g.kind, op)
                })
        };
        if sub.range_grants > 0
            && let Some(p) = probe.get()
            && permitting().any(|g| self.lends_every_slot(g, &p))
        {
            return true;
        }
        self.holds_fresh_in_chain(ctx, sub_id)
            || Principal::of(ctx).holds(region.domain)
            || permitting().any(|g| self.covers_sub(&g.coverage, sub_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::FootprintKind;
    use mt_core::{ActorId, Tag};
    use std::sync::Arc;

    struct World {
        t: AuthorityTables,
        region: RegionId,
        root: SubdivisionId,
        whole: FootprintId,
        a: (SubdivisionId, FootprintId),
        a1: (SubdivisionId, FootprintId),
        b: (SubdivisionId, FootprintId),
        owner: AuthorityContext,
    }

    /// A region of process 1 with subregions `a` (and `a1` inside it) and `b`, and a footprint
    /// of the whole region.
    fn world() -> World {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(region).0);
        let a = t.register_subregion(1, root).unwrap();
        let a1 = t.register_subregion(1, a.0).unwrap();
        let b = t.register_subregion(1, root).unwrap();
        let whole = t.whole_region_footprint(1, region).unwrap();
        let owner = AuthorityContext::new(1, region, root);
        World {
            t,
            region,
            root,
            whole,
            a,
            a1,
            b,
            owner,
        }
    }

    fn request(
        w: &World,
        kind: LeaseKind,
        (sub, footprint): (SubdivisionId, FootprintId),
        holder: u64,
    ) -> GrantRequest {
        GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(w.region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(holder),
            parent: None,
            manager: false,
        }
    }

    fn lease(slot: u32) -> LeaseIdx {
        LeaseIdx::new(slot, 0)
    }

    /// The transaction of process `pid`, which waits at its retry point for slot 0 of a storage.
    fn retrying(pid: u64, op: Access) -> RetryWaiter {
        RetryWaiter {
            pid: Pid(pid),
            slot: 0,
            op,
        }
    }

    fn holder(pid: u64, w: &World, leases: &[LeaseIdx]) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, w.region, w.root);
        ctx.leases = leases.to_vec();
        ctx
    }

    impl World {
        /// Installs `requests` under leases `first..`, the acceptance under the allocation
        /// guard (B.3: allocation-free on the reserved capacity).
        fn install(
            &mut self,
            issuer: &AuthorityContext,
            mut requests: Vec<GrantRequest>,
            first: u32,
        ) -> Result<Vec<LeaseIdx>, GrantRefusal> {
            let leases: Vec<LeaseIdx> = (0..requests.len() as u32)
                .map(|i| lease(first + i))
                .collect();
            self.t.reserve_grants(&requests);
            let _zone = mt_core::NoAllocZone::enter();
            self.t.install_grants(issuer, &mut requests, &leases)?;
            Ok(leases)
        }
    }

    #[test]
    fn a_grant_over_the_whole_region_excludes_growth_by_the_table_of_4_12_2() {
        // §4.12.2 "Allocation into a lent region", §4.21.6: an exclusive borrow of the whole
        // region excludes everybody but its holder — the innermost, where the borrow was
        // delegated —, a read-only one everybody, and a borrow of a part nobody. The region's
        // record counts the grants that can, so an allocation asks only while there is one.
        use crate::AccessFault::Suspended;
        let mut w = world();
        let owner = w.owner.clone();
        let whole = (w.root, w.whole);
        let lent = |w: &World| w.t.region(w.region).unwrap().lent_whole;
        let growth = |w: &World, ctx: &AuthorityContext| w.t.growth_verdict(ctx, w.region).verdict;
        let r = request(&w, LeaseKind::Exclusive, w.a, 7);
        w.install(&owner, vec![r], 0).unwrap();
        assert_eq!((lent(&w), growth(&w, &owner)), (0, Ok(())), "a subregion");
        w.t.remove_grant(lease(0)).unwrap();
        let r = GrantRequest {
            delegation: Delegation::Partition,
            ..request(&w, LeaseKind::Exclusive, whole, 7)
        };
        w.install(&owner, vec![r], 1).unwrap();
        let seven = holder(7, &w, &[lease(1)]);
        assert_eq!((lent(&w), growth(&w, &owner)), (1, Err(Suspended)));
        assert_eq!(growth(&w, &seven), Ok(()), "the holder");
        let r = request(&w, LeaseKind::Exclusive, whole, 8);
        w.install(&seven, vec![r], 2).unwrap();
        let eight = holder(8, &w, &[lease(2)]);
        assert_eq!((lent(&w), growth(&w, &seven)), (2, Err(Suspended)));
        assert_eq!(growth(&w, &eight), Ok(()), "the innermost holder");
        w.t.remove_grant(lease(2)).unwrap();
        assert_eq!((lent(&w), growth(&w, &seven)), (1, Ok(())));
        w.t.remove_grant(lease(1)).unwrap();
        assert_eq!((lent(&w), growth(&w, &owner)), (0, Ok(())));
        // Two readers, one of them through a union with the whole region.
        let union = w.t.create_union(w.region, &[w.whole]).unwrap();
        let mut in_union = request(&w, LeaseKind::ReadOnly, (w.root, union), 9);
        in_union.coverage = Coverage::Union(vec![Coverage::Subtree(w.root)]);
        // Outside `install`'s guard: the grant's copy of a union's coverage takes room of its own.
        let mut plan = vec![request(&w, LeaseKind::ReadOnly, whole, 7), in_union];
        w.t.reserve_grants(&plan);
        w.t.install_grants(&owner, &mut plan, &[lease(3), lease(4)])
            .unwrap();
        assert_eq!((lent(&w), growth(&w, &owner)), (2, Err(Suspended)));
        let reader = holder(7, &w, &[lease(3)]);
        assert_eq!(growth(&w, &reader), Err(Suspended), "a reader itself");
        w.t.remove_grant(lease(3)).unwrap();
        assert_eq!((lent(&w), growth(&w, &owner)), (1, Err(Suspended)));
        w.t.remove_grant(lease(4)).unwrap();
        assert_eq!((lent(&w), growth(&w, &owner)), (0, Ok(())));
    }

    #[test]
    fn a_transactions_own_grant_excludes_growth_as_it_excludes_an_access() {
        // §4.15.6, §4.16.6; ADR-020 D.3: over a shared region a transaction-local grant of the
        // whole region makes an execution outside the transaction coordinate, and one inside it
        // meets `OwnershipError`; an ordinary grant beside it is the independent reason and
        // decides first.
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        let mut w = shared_world();
        let manager = w.owner.clone();
        let whole = (w.root, w.whole);
        let age = 30;
        let mut r = request(&w, LeaseKind::Exclusive, whole, 7);
        r.class = GrantClass::TransactionLocal(mt_core::AttemptId(age));
        let mut parent = manager.clone();
        parent.enter_transaction(mt_core::AttemptId(age));
        w.install(&parent, vec![r], 0).unwrap();
        let scope = mt_core::ScopeIdx::new(7, 1);
        assert!(w.t.set_grant_position(lease(0), scope, 3));
        let outside = AuthorityContext::new(9, w.region, w.root);
        let decided = w.t.growth_verdict(&outside, w.region);
        assert_eq!(decided.verdict, Err(Coordinate(lease(0))));
        let sibling = member(8, &w, &[], age);
        let decided = w.t.growth_verdict(&sibling, w.region);
        assert_eq!(decided.verdict, Err(Ownership));
        assert_eq!(decided.decider, Decider::Position { scope, position: 3 });
        let member = member(7, &w, &[lease(0)], age);
        assert_eq!(w.t.growth_verdict(&member, w.region).verdict, Ok(()));
        w.t.remove_grant(lease(0)).unwrap();
        let r = request(&w, LeaseKind::ReadOnly, whole, 7);
        w.install(&manager, vec![r], 1).unwrap();
        assert_eq!(
            w.t.growth_verdict(&outside, w.region).verdict,
            Err(Suspended)
        );
    }

    #[test]
    fn a_loan_of_unions_within_unions_is_accepted_without_an_allocation() {
        // B.3 step 4, §27.6: `install` holds the acceptance to it, in a debug build.
        let mut w = world();
        let owner = w.owner.clone();
        let mut union = w.a.1;
        for depth in 1..=20 {
            union = w.t.create_union(w.region, &[union]).unwrap();
            let loan = request(&w, LeaseKind::Exclusive, (w.a.0, union), 7);
            let lease = w.install(&owner, vec![loan], 0).unwrap()[0];
            assert!(w.t.remove_grant(lease).is_some(), "{depth} deep");
        }
        let with_b = w.t.create_union(w.region, &[w.b.1, union]).unwrap();
        w.t.unregister(1, w.a.1).unwrap();
        let valid = [union, with_b, w.b.1].map(|id| w.t.footprint_is_valid(id));
        assert_eq!(valid, [false, false, true]);
    }

    #[test]
    fn a_union_asks_each_registration_once_however_often_it_is_named() {
        // §4.13.4 "Empty footprints": a union may name an empty registration, or a union of these, as
        // often as a program likes, twice at each of forty levels here. What is counted is what every
        // walk over the union goes through, and what a plan asks of the empty ones.
        let mut w = world();
        let (array, hash) = (Oop::small_integer(321).unwrap(), 0x5A);
        let empty = w.t.register_range(1, w.region, hash, 8, 5, 0).unwrap();
        let mut union = w.t.create_union(w.region, &[empty, empty]).unwrap();
        for _ in 0..39 {
            union = w.t.create_union(w.region, &[union, union]).unwrap();
        }
        let both = w.t.create_union(w.region, &[union, w.b.1, empty]).unwrap();
        assert_eq!(w.t.registrations(&union), [empty]);
        assert_eq!(w.t.registrations(&both), [w.b.1, empty]);
        assert_eq!(w.t.registrations(&empty), [empty]);
        let loan = GrantRequest {
            footprint: both,
            ..range_request(
                &w,
                LeaseKind::Exclusive,
                empty,
                (array, hash, 5, 0),
                w.a.0,
                7,
            )
        };
        let mut asked = Vec::new();
        w.t.for_each_empty(&loan, &mut |id| asked.push(id));
        assert_eq!(asked, [empty]);
        assert!(w.t.footprint_is_valid(both));
        w.t.unregister(1, empty).unwrap();
        assert!(!w.t.footprint_is_valid(union) && !w.t.footprint_is_valid(both));
    }

    #[test]
    fn an_empty_registration_overlaps_nothing_and_is_a_duplicate_of_itself() {
        // §4.13.4 "Empty footprints", §4.16.3: a zero-length range and a subregion without a
        // member are lent beside the whole region, and two of them at one position beside each
        // other; one of them named by two requests, itself or inside a union, is a duplicate
        // unless both only read. The direct check and the sweep of a large plan agree, and the
        // acceptance allocates nothing.
        let mut w = world();
        let owner = w.owner.clone();
        let (array, hash) = (Oop::small_integer(321).unwrap(), 0x5A);
        let mut range = |first, len| {
            w.t.register_range(1, w.region, hash, 200, first, len)
                .unwrap()
        };
        let (first, second) = (range(5, 0), range(5, 0));
        let filler: Vec<FootprintId> = (0..20).map(|j| range(20 + 2 * j, 1)).collect();
        let (hollow, hollow_footprint) = w.t.register_subregion(1, w.root).unwrap();
        w.t.note_members(hollow, 0);
        let union = w.t.create_union(w.region, &[w.b.1, first]).unwrap();
        let empty = |w: &World, kind, footprint, holder| {
            range_request(w, kind, footprint, (array, hash, 5, 0), w.a.0, holder)
        };
        let in_union = |w: &World, holder| GrantRequest {
            coverage: Coverage::Union(vec![
                Coverage::Subtree(w.b.0),
                empty(w, LeaseKind::Exclusive, first, holder).coverage,
            ]),
            ..request(w, LeaseKind::Exclusive, (w.b.0, union), holder)
        };
        use LeaseKind::{Exclusive, ReadOnly};
        let everything = |w: &World| {
            vec![
                request(w, Exclusive, (w.root, w.whole), 50),
                empty(w, Exclusive, first, 51),
                empty(w, Exclusive, second, 52),
                request(w, Exclusive, (hollow, hollow_footprint), 53),
            ]
        };
        let cases: Vec<(Vec<GrantRequest>, Option<usize>)> = vec![
            (everything(&w), None),
            (
                vec![
                    empty(&w, Exclusive, first, 50),
                    empty(&w, Exclusive, first, 51),
                ],
                Some(1),
            ),
            (
                vec![
                    empty(&w, ReadOnly, first, 50),
                    empty(&w, ReadOnly, first, 51),
                    empty(&w, Exclusive, first, 52),
                ],
                Some(2),
            ),
            (
                vec![
                    empty(&w, ReadOnly, first, 50),
                    empty(&w, ReadOnly, first, 51),
                ],
                None,
            ),
            (
                vec![
                    in_union(&w, 50),
                    empty(&w, Exclusive, second, 51),
                    empty(&w, ReadOnly, first, 52),
                ],
                Some(2),
            ),
            (
                vec![
                    request(&w, Exclusive, (hollow, hollow_footprint), 50),
                    request(&w, ReadOnly, (hollow, hollow_footprint), 51),
                ],
                Some(1),
            ),
        ];
        for (n, (plan, expected)) in cases.into_iter().enumerate() {
            // Disjoint ranges in front make the same plan a large one.
            let mut large: Vec<GrantRequest> = Vec::new();
            for (j, &f) in filler.iter().enumerate() {
                let slots = (array, hash, 20 + 2 * j as u32, 1);
                large.push(range_request(
                    &w,
                    Exclusive,
                    f,
                    slots,
                    w.a.0,
                    100 + j as u64,
                ));
            }
            let before = large.len();
            large.extend(plan.iter().cloned());
            assert!(plan.len() <= PAIRWISE_DIRECT && large.len() > PAIRWISE_DIRECT);
            let covers_all = plan[0].footprint == w.whole;
            for (plan, shift) in [(plan, 0), (large, before)] {
                let refused = w.t.validate_grants(&owner, &mut plan.clone()).verdict;
                let refused = refused.map_err(|r| (r.category, r.request));
                let want = if covers_all && shift > 0 {
                    // The whole region meets the ranges in front, which have a location.
                    Err((ErrorCategory::InvalidFootprint, shift))
                } else {
                    expected.map_or(Ok(()), |i| {
                        Err((ErrorCategory::InvalidFootprint, i + shift))
                    })
                };
                assert_eq!(refused, want, "case {n}, {} requests", plan.len());
                if refused.is_ok() {
                    let leases = w.install(&owner, plan, 0).unwrap();
                    for l in leases {
                        w.t.remove_grant(l).unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn a_returned_ordinary_grant_records_the_clock_position_of_what_it_gives_back() {
        // §3.4.1, ADR-019 C.2: the return records, on every subdivision the grant covered, the
        // clock plus one — for writes, and for reads unless the grant left the issuer the right
        // to read — and an access asks its subdivision and the ones above it. Nothing before the
        // return, nothing beside or above what was lent, nothing for a transaction-local grant.
        use crate::shared::{GVC, clock_lock};
        use std::sync::atomic::Ordering;
        let _clock = clock_lock();
        let clock = || GVC.load(Ordering::SeqCst);
        let since = |w: &World, sub: SubdivisionId| {
            (
                w.t.returned_since(sub.tag(), Access::Read),
                w.t.returned_since(sub.tag(), Access::Write),
            )
        };
        let mut w = world();
        let owner = w.owner.clone();
        GVC.fetch_add(3, Ordering::SeqCst);
        let r = request(&w, LeaseKind::ReadOnly, w.a, 7);
        w.install(&owner, vec![r], 0).unwrap();
        assert_eq!(since(&w, w.a.0), (0, 0), "an acceptance gives nothing back");
        w.t.remove_grant(lease(0)).unwrap();
        let read_only = clock() + 1;
        assert_eq!(since(&w, w.a.0), (0, read_only), "the right to write alone");
        GVC.fetch_add(1, Ordering::SeqCst);
        let r = request(&w, LeaseKind::Exclusive, w.a, 7);
        w.install(&owner, vec![r], 1).unwrap();
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(lease(1)).unwrap();
        }
        let exclusive = clock() + 1;
        assert!(exclusive > read_only);
        assert_eq!(since(&w, w.a.0), (exclusive, exclusive));
        assert_eq!(since(&w, w.a1.0), (exclusive, exclusive), "all beneath it");
        assert_eq!(since(&w, w.root), (0, 0), "nothing above it");
        assert_eq!(since(&w, w.b.0), (0, 0), "nothing beside it");
        assert_eq!(clock() + 1, exclusive, "no tick");
        // A range and a subtree in one union: each part's subdivision.
        let mut w = world();
        let owner = w.owner.clone();
        let mut r = request(&w, LeaseKind::Exclusive, w.b, 7);
        r.coverage = Coverage::Union(vec![
            Coverage::Subtree(w.a1.0),
            Coverage::Range {
                target: Oop::from_raw(0x4000),
                hash: 0x11,
                first: 0,
                len: 1,
                layout: 0,
                sub: w.b.0,
            },
        ]);
        // (Installed outside `World::install`'s allocation guard: a union's copy allocates.)
        let mut plan = vec![r];
        w.t.reserve_grants(&plan);
        w.t.install_grants(&owner, &mut plan, &[lease(0)]).unwrap();
        w.t.remove_grant(lease(0)).unwrap();
        let union = clock() + 1;
        assert_eq!(since(&w, w.a1.0), (union, union));
        assert_eq!(since(&w, w.b.0), (union, union));
        assert_eq!(since(&w, w.a.0), (0, 0));
        // A transaction-local grant returns within its family.
        let mut w = world();
        let owner = w.owner.clone();
        let mut r = request(&w, LeaseKind::Exclusive, w.a, 7);
        r.class = GrantClass::TransactionLocal(mt_core::AttemptId(5));
        w.install(&owner, vec![r], 0).unwrap();
        w.t.remove_grant(lease(0)).unwrap();
        assert_eq!(since(&w, w.a.0), (0, 0));
        assert_eq!(
            w.t.returned_since(Tag::VALUE, Access::Write),
            0,
            "no subdivision"
        );
    }

    /// §28.3: a change of a class's layout moves no grant. Each part over a named variable goes where
    /// the variable goes, with the index that finds it; one whose variable is removed covers
    /// nothing, and its grant stays; the parts over indexed slots stay as they are. A request that
    /// waits for its acceptance goes along the same way.
    #[test]
    fn the_grants_over_named_variables_follow_a_changed_layout() {
        use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
        use mt_core::{Branch, Format};
        use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
        let mut heap = Heap::new(HeapConfig::default());
        let class = ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 3,
            superclass: None,
            descriptor: None,
        };
        let class = heap.classes_mut().define(class).unwrap();
        let request = AllocRequest::pointers(class, 3 + 4);
        let worker = heap.worker();
        let target = heap.alloc(worker, &mut RootSet::new(), request).unwrap();
        let hash = 0x77;
        let layout = |names: &str| {
            let names = names.chars();
            names
                .map(|name| Var::new(class, name.to_string()))
                .collect()
        };
        // a b c, then c x a: b is gone.
        let map = SlotMap::of(LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: layout("abc"),
            new: layout("cxa"),
            renamed: Vec::new(),
        });
        let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
        let mut w = world();
        let sub = w.a.0;
        let part = |first, len| Coverage::Range {
            target,
            hash,
            first,
            len,
            layout: 0,
            sub,
        };
        let requests = |w: &World| {
            let union = Coverage::Union(vec![
                part(NAMED_SLOTS, 1),
                part(1, 2),
                part(NAMED_SLOTS + 1, 1),
            ]);
            [(8, union), (9, part(NAMED_SLOTS + 2, 1))].map(|(to, coverage)| GrantRequest {
                kind: LeaseKind::Exclusive,
                class: GrantClass::Ordinary,
                delegation: Delegation::None,
                footprint: w.a.1,
                region: Some(w.region),
                coverage,
                holder: Pid(to),
                parent: None,
                manager: false,
            })
        };
        let mut waiting = requests(&w);
        let mut lent = requests(&w).to_vec();
        w.t.reserve_grants(&lent);
        let owner = w.owner.clone();
        let leases = [lease(1), lease(2)];
        w.t.install_grants(&owner, &mut lent, &leases).unwrap();
        let holders = |w: &World| -> Vec<u64> {
            let slots = (0..3).map(|k| NAMED_SLOTS + k).chain(0..4);
            let holder = |first| {
                let probe = SlotProbe {
                    target,
                    hash,
                    first,
                    len: 1,
                    named: false,
                };
                let grant = w.t.grants.find_range_over(&probe, |_| true);
                grant.map_or(0, |grant| grant.holder.0)
            };
            slots.map(holder).collect()
        };
        assert_eq!(holders(&w), [8, 8, 9, 0, 8, 8, 0]);
        w.t.grants.trace(&mut |_| {});
        assert_eq!(holders(&w), [8, 8, 9, 0, 8, 8, 0], "no plan is open");
        {
            let _open = open_plan::open(heap.shared(), &plan);
            w.t.grants.trace(&mut |_| {});
            for request in &mut waiting {
                request.trace(&mut |_| {});
            }
        }
        assert_eq!(holders(&w), [9, 0, 8, 0, 8, 8, 0]);
        for (request, lease) in waiting.iter().zip(leases) {
            let grant = w.t.grants.get(lease).expect("the grant stays");
            assert_eq!(grant.coverage, request.coverage);
        }
        // Its return finds every part where it is now.
        for lease in leases {
            w.t.remove_grant(lease).unwrap();
        }
        assert_eq!(holders(&w), [0; 7]);
    }

    #[test]
    fn an_event_moves_the_state_of_the_grants_it_changes_and_no_other() {
        // §3.4.1, §4.14.2; ADR-019's amendment "Refusals and grants in an attempt's view": over
        // shared storage an establishment and a return, over owner-only storage the return alone,
        // since the issuer has no attempt open when it lends; for a read-only grant the write
        // location alone; nothing for a transaction-local grant. In a shared region everything
        // beneath the footprint moves, since an attempt records its object's subdivision alone.
        use crate::grant_versions::{GrantSubject, versions};
        use LeaseKind::{Exclusive, ReadOnly};
        const NONE: [bool; 2] = [false, false];
        const WRITES: [bool; 2] = [false, true];
        const BOTH: [bool; 2] = [true, true];
        /// Which locations of each subject `event` moves.
        fn moved<const N: usize>(
            t: &mut AuthorityTables,
            subjects: [GrantSubject; N],
            event: impl FnOnce(&mut AuthorityTables),
        ) -> [[bool; 2]; N] {
            let before = subjects.map(|s| versions(t, s));
            event(t);
            std::array::from_fn(|i| {
                let after = versions(t, subjects[i]);
                std::array::from_fn(|op| after[op] > before[i][op])
            })
        }
        fn grant(t: &mut AuthorityTables, issuer: &AuthorityContext, r: GrantRequest, n: u32) {
            let mut plan = vec![r];
            t.reserve_grants(&plan);
            let _zone = mt_core::NoAllocZone::enter();
            t.install_grants(issuer, &mut plan, &[lease(n)]).unwrap();
        }
        let _clock = crate::shared::clock_lock();
        let part = |(sub, _): (SubdivisionId, FootprintId)| GrantSubject::Subdivision(sub.tag());
        let local = GrantClass::TransactionLocal(mt_core::AttemptId(5));
        let mut w = world();
        let stripes = crate::orecs::StripeTable::default();
        assert!(w.t.stripes.set(stripes).is_ok());
        let owner = w.owner.clone();
        // An owned region.
        let subjects = [part(w.a), part(w.a1), part(w.b)];
        for (kind, class, back) in [
            (Exclusive, GrantClass::Ordinary, BOTH),
            (ReadOnly, GrantClass::Ordinary, WRITES),
            (Exclusive, local, NONE),
        ] {
            let mut r = request(&w, kind, w.a, 7);
            r.class = class;
            let at = moved(&mut w.t, subjects, |t| grant(t, &owner, r, 0));
            assert_eq!(at, [NONE; 3], "{kind:?} {class:?}");
            let at = moved(&mut w.t, subjects, |t| drop(t.remove_grant(lease(0))));
            assert_eq!(at, [back, NONE, NONE], "{kind:?} {class:?}");
        }
        // The cells of a storage.
        let storage = Oop::small_integer(500).unwrap();
        let hash = SharedCell::in_test(storage, 0).hash;
        let cells = [GrantSubject::Storage(hash), GrantSubject::Storage(hash + 1)];
        for (kind, class, event) in [
            (Exclusive, GrantClass::Ordinary, BOTH),
            (ReadOnly, GrantClass::Ordinary, WRITES),
            (Exclusive, local, NONE),
        ] {
            let mut r = cells_request(&mut w, storage, kind, 7).remove(0);
            r.class = class;
            let at = moved(&mut w.t, cells, |t| grant(t, &owner, r, 1));
            assert_eq!(at, [event, NONE], "{kind:?} {class:?}");
            let at = moved(&mut w.t, cells, |t| drop(t.remove_grant(lease(1))));
            assert_eq!(at, [event, NONE], "{kind:?} {class:?}");
        }
        // A shared region, and the registration of a subregion there: the members leave the
        // parent, which without one keeps its state.
        let region = w.t.try_create_shared_region(Principal::process(1)).unwrap();
        let root = SubdivisionId(w.t.root_tag(region).0);
        let a = w.t.register_subregion(1, root).unwrap();
        let outer = GrantSubject::Subdivision(root.tag());
        let mut within = None;
        let at = moved(&mut w.t, [outer, part(a)], |t| {
            within = Some(t.register_subregion(1, a.0).unwrap());
        });
        assert_eq!(at, [NONE; 2], "a registration without a member");
        let at = moved(&mut w.t, [outer, part(a)], |t| {
            t.members_leave(a.0.tag(), 1)
        });
        assert_eq!(at, [NONE, BOTH], "a member registered anew");
        let subjects = [outer, part(a), part(within.unwrap())];
        for (kind, class, event) in [
            (Exclusive, GrantClass::Ordinary, BOTH),
            (ReadOnly, GrantClass::Ordinary, WRITES),
            (Exclusive, local, NONE),
        ] {
            let mut r = request(&w, kind, a, 7);
            (r.region, r.class) = (Some(region), class);
            let at = moved(&mut w.t, subjects, |t| grant(t, &owner, r, 2));
            assert_eq!(at, [NONE, event, event], "{kind:?} {class:?}");
            let at = moved(&mut w.t, subjects, |t| drop(t.remove_grant(lease(2))));
            assert_eq!(at, [NONE, event, event], "{kind:?} {class:?}");
        }
    }

    #[test]
    fn an_exclusive_subtree_grant_suspends_the_owner_and_admits_the_holder() {
        // §4.15.4, B.4 step 3: the owner's retained aliases fault while the holder works — their
        // authority suspended (ADR-019 I.1: AccessSuspended), while a context without the lease
        // has none (OwnershipError); the owner's other subdivisions are untouched; the return
        // restores the owner.
        let mut w = world();
        let owner = w.owner.clone();
        let r = request(&w, LeaseKind::Exclusive, w.a, 7);
        let leases = w.install(&owner, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&w.owner, w.a.0.tag(), op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.verdict(&w.owner, w.a1.0.tag(), op),
                Err(crate::AccessFault::Suspended),
                "a descendant subregion is covered"
            );
            assert_eq!(w.t.verdict(&w.owner, w.b.0.tag(), op), Ok(Verdict::Owner));
            assert_eq!(w.t.verdict(&w.owner, w.root.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&child, w.a.0.tag(), op),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            assert_eq!(
                w.t.verdict(&child, w.b.0.tag(), op),
                Err(crate::AccessFault::Ownership),
                "outside the footprint"
            );
            let stranger = holder(8, &w, &leases);
            assert_eq!(
                w.t.verdict(&stranger, w.a.0.tag(), op),
                Err(crate::AccessFault::Ownership),
                "a lease index in another process's context grants nothing"
            );
        }
        assert!(w.t.region_has_grants(w.region));
        assert!(w.t.footprint_is_lent(w.a.1));
        assert!(!w.t.footprint_is_lent(w.b.1));
        let removed = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(leases[0]).unwrap()
        };
        assert_eq!((removed.holder, removed.footprint), (Pid(7), w.a.1));
        assert_eq!(
            w.t.verdict(&w.owner, w.a.0.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&child, w.a.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership)
        );
        assert!(!w.t.region_has_grants(w.region));
        assert_eq!(w.t.remove_grant(leases[0]), None, "once");
    }

    #[test]
    fn a_read_only_grant_stops_every_writer_and_admits_every_reader() {
        // §4.15.5: no alias writes while a read-only lease lives — not the owner's, whose write
        // is suspended (ADR-019 I.1), not the borrower's, which a read-only lease never
        // authorized (OwnershipError, §4.15.6: its permitted mode); reads proceed; compatible
        // read-only grants coexist.
        let mut w = world();
        let owner = w.owner.clone();
        let leases = w
            .install(
                &owner,
                vec![
                    request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7),
                    request(&w, LeaseKind::ReadOnly, w.a, 8),
                ],
                0,
            )
            .unwrap();
        let first = holder(7, &w, &leases[..1]);
        let second = holder(8, &w, &leases[1..]);
        for tag in [w.root.tag(), w.a.0.tag(), w.b.0.tag()] {
            assert_eq!(w.t.verdict(&w.owner, tag, Access::Read), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&w.owner, tag, Access::Write),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.verdict(&first, tag, Access::Read),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            assert_eq!(
                w.t.verdict(&first, tag, Access::Write),
                Err(crate::AccessFault::Ownership)
            );
        }
        assert_eq!(
            w.t.verdict(&second, w.a1.0.tag(), Access::Read),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&second, w.b.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership)
        );
        // A further exclusive grant over any overlapping part conflicts; a disjoint read-only
        // one is fine.
        let refusal = w
            .install(&owner, vec![request(&w, LeaseKind::Exclusive, w.b, 9)], 5)
            .unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request),
            (ErrorCategory::BorrowConflict, 0)
        );
        assert!(
            w.install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 5)
                .is_ok()
        );
    }

    #[test]
    fn a_refusal_is_suspended_exactly_when_the_authority_is_present() {
        // ADR-019 I.1, §4.11.4, §4.15.6 (F-34.3-215's distinction): AccessSuspended for authority
        // present but suspended by a live grant — the owner's, the actor's turn's, a holder's over
        // a part it lent on —, OwnershipError for authority missing — a stranger's, a holder's
        // write under its own read-only lease (its permitted mode), an unknown or escrowed
        // region's —; an admitted access is untouched.
        let mut w = world();
        let owner = w.owner.clone();
        let mut lent = request(&w, LeaseKind::Exclusive, w.a, 7);
        lent.delegation = Delegation::Partition;
        let leases = w
            .install(
                &owner,
                vec![lent, request(&w, LeaseKind::ReadOnly, w.b, 8)],
                0,
            )
            .unwrap();
        let lender = holder(7, &w, &leases[..1]);
        let sub = w
            .install(&lender, vec![request(&w, LeaseKind::Exclusive, w.a1, 9)], 2)
            .unwrap();
        let reader = holder(8, &w, &leases[1..]);
        let stranger = holder(5, &w, &[]);
        use crate::AccessFault::{Ownership, Suspended};
        let cases = [
            (&owner, w.a.0, Access::Read, Err(Suspended)),
            (&owner, w.b.0, Access::Write, Err(Suspended)),
            (&owner, w.b.0, Access::Read, Ok(Verdict::Owner)),
            (&lender, w.a1.0, Access::Write, Err(Suspended)),
            (&lender, w.b.0, Access::Write, Err(Ownership)),
            (&reader, w.b.0, Access::Write, Err(Ownership)),
            (
                &reader,
                w.b.0,
                Access::Read,
                Ok(Verdict::Lease(Domain::Process(1))),
            ),
            (&stranger, w.a.0, Access::Read, Err(Ownership)),
            (&stranger, w.root, Access::Read, Err(Ownership)),
        ];
        for (ctx, at, op, expected) in cases {
            assert_eq!(
                w.t.verdict(ctx, at.tag(), op),
                expected,
                "pid {} {op:?} {at:?}",
                ctx.pid
            );
        }
        assert_eq!(
            w.t.verdict(&holder(9, &w, &sub), w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&owner, Tag(0x7FFF_FFFF), Access::Read),
            Err(Ownership),
            "an unknown tag"
        );
        let escrowed = w.t.create_region(Domain::Escrow);
        assert_eq!(
            w.t.verdict(&owner, w.t.root_tag(escrowed), Access::Read),
            Err(Ownership),
            "an escrowed unit"
        );
        // A turn over its actor's region: suspended, not missing, while a grant covers it.
        let actor = ActorId::new(4, 0);
        let home = w.t.create_region(Domain::Actor(actor));
        let root = SubdivisionId(w.t.root_tag(home).0);
        let turn = AuthorityContext::for_turn(6, home, root, actor);
        let part =
            w.t.register_subregion(
                Principal {
                    pid: 6,
                    actor: Some(actor),
                },
                root,
            )
            .unwrap();
        let mut turns = request(&w, LeaseKind::Exclusive, part, 10);
        turns.region = Some(home);
        w.install(&turn, vec![turns], 3).unwrap();
        assert_eq!(
            w.t.verdict(&turn, part.0.tag(), Access::Read),
            Err(Suspended)
        );
        assert_eq!(
            w.t.verdict(
                &AuthorityContext::new(6, home, root),
                part.0.tag(),
                Access::Read
            ),
            Err(Ownership),
            "the turn's pid outside the turn"
        );
    }

    #[test]
    fn the_suspending_grants_are_what_shared_access_refuses_for() {
        // ADR-019 I.2, I.4: for every context and operation the suspending grants are empty
        // exactly when shared_access admits the access; the at-once rule finds a suspending grant
        // held by the waiter or a structured ancestor; a queued access depends on the holders of
        // what suspends it, and once nothing does on the head it waits behind.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let footprint = w.t.shared_storage_footprint(0x55, Domain::Process(1));
        let cells = |kind, holder, manager| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::storage_in_test(storage),
            holder: Pid(holder),
            parent: None,
            manager,
        };
        let manager = w.owner.clone();
        let exclusive = w
            .install(&manager, vec![cells(LeaseKind::Exclusive, 7, true)], 0)
            .unwrap()[0];
        let holder7 = holder(7, &w, &[exclusive]);
        let sub = w
            .install(&holder7, vec![cells(LeaseKind::ReadOnly, 8, false)], 1)
            .unwrap()[0];
        let holder8 = holder(8, &w, &[sub]);
        let stranger = holder(9, &w, &[]);
        for ctx in [&manager, &holder7, &holder8, &stranger] {
            for op in [Access::Read, Access::Write] {
                assert_eq!(
                    w.t.suspending_grants(ctx, SharedCell::in_test(storage, 0), op)
                        .is_empty(),
                    w.t.shared_access(ctx, SharedCell::in_test(storage, 0), op)
                        .is_ok(),
                    "pid {} {op:?}",
                    ctx.pid
                );
            }
        }
        let leases = |w: &World, ctx: &AuthorityContext, op| {
            w.t.suspending_grants(ctx, SharedCell::in_test(storage, 0), op)
                .iter()
                .map(|g| g.lease)
                .collect::<Vec<_>>()
        };
        assert_eq!(leases(&w, &stranger, Access::Read), vec![exclusive]);
        assert_eq!(leases(&w, &stranger, Access::Write), vec![exclusive, sub]);
        assert_eq!(
            leases(&w, &holder7, Access::Write),
            vec![sub],
            "the read-only sub-lease it lent suspends the holder's writes"
        );
        // The at-once rule (F-34.3-217): a grant of the waiter or of a structured ancestor.
        assert!(w.t.suspended_by_ancestry(
            &holder8,
            SharedCell::in_test(storage, 0),
            Access::Write,
            &[Pid(8), Pid(7)]
        ));
        assert!(
            w.t.suspended_by_ancestry(
                &stranger,
                SharedCell::in_test(storage, 0),
                Access::Read,
                &[Pid(9), Pid(7)]
            ),
            "a fork of the exclusive grant's holder"
        );
        assert!(!w.t.suspended_by_ancestry(
            &stranger,
            SharedCell::in_test(storage, 0),
            Access::Read,
            &[Pid(9), Pid(1)]
        ));
        // The diagnostics' dependency of a queued access (I.4).
        let (queue, _) =
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(9), Access::Read, false)
                .unwrap();
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        let (same, _) =
            w.t.enqueue_access(
                SharedCell::in_test(storage, 0),
                Pid(10),
                Access::Write,
                false,
            )
            .unwrap();
        assert_eq!(same, queue);
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Holders(vec![Pid(7), Pid(8)])
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(11)),
            AccessDependency::Unknown,
            "not queued"
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(sub);
            w.t.remove_grant(exclusive);
            assert_eq!(
                w.t.next_access_to_wake(SharedCell::in_test(storage, 0))
                    .map(|t| t.pid),
                Some(Pid(9)),
                "whom a return wakes, found without allocating"
            );
        }
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Behind(Pid(9))
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Unknown,
            "whose turn it is, proceeds"
        );
    }

    /// One ordinary grant of `kind` over every cell of `storage` held by `holder`.
    fn cells_request(
        w: &mut World,
        storage: Oop,
        kind: LeaseKind,
        holder: u64,
    ) -> Vec<GrantRequest> {
        let footprint = w.t.shared_storage_footprint(0x77, Domain::Process(1));
        vec![GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::storage_in_test(storage),
            holder: Pid(holder),
            parent: None,
            manager: true,
        }]
    }

    #[test]
    fn a_storage_lent_on_is_its_innermost_holders_and_waits_for_the_outermost_return() {
        // §4.15.4–4.15.5, §4.16.1; ADR-018's amendment on sub-leases of a storage: 1 (the manager)
        // lends to 7, 7 to 8, 8 to 9, exclusively, then 8 to 9 read-only. At every step, for every
        // holder and a stranger: what is admitted, and that the suspending grants are empty exactly
        // when it is and name the outermost grant for a stranger.
        let _clock = crate::shared::clock_lock();
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let manager = w.owner.clone();
        let lend = |w: &mut World, issuer: &AuthorityContext, kind, to, n| {
            let mut requests = cells_request(w, storage, kind, to);
            requests[0].delegation = Delegation::Partition;
            requests[0].manager = n == 0;
            w.install(issuer, requests, n).unwrap()[0]
        };
        // The pids whose reads, and whose writes, are admitted.
        let admitted = |w: &World, contexts: &[AuthorityContext]| {
            [Access::Read, Access::Write].map(|op| {
                let mut pids = Vec::new();
                for ctx in contexts {
                    let suspending =
                        w.t.suspending_grants(ctx, SharedCell::in_test(storage, 0), op);
                    let access = w.t.shared_access(ctx, SharedCell::in_test(storage, 0), op);
                    assert_eq!(suspending.is_empty(), access.is_ok(), "{} {op:?}", ctx.pid);
                    if access.is_ok() {
                        pids.push(ctx.pid);
                    } else if ctx.pid == 20 {
                        assert!(suspending.iter().any(|g| g.lease == lease(0)));
                    }
                }
                pids
            })
        };
        let mut contexts = vec![manager.clone(), holder(20, &w, &[])];
        let outer = lend(&mut w, &manager, LeaseKind::Exclusive, 7, 0);
        contexts.push(holder(7, &w, &[outer]));
        assert_eq!(admitted(&w, &contexts), [vec![7], vec![7]]);
        let middle = lend(&mut w, &contexts[2], LeaseKind::Exclusive, 8, 1);
        contexts.push(holder(8, &w, &[middle]));
        assert_eq!(admitted(&w, &contexts), [vec![8], vec![8]]);
        let inner = lend(&mut w, &contexts[3], LeaseKind::Exclusive, 9, 2);
        contexts.push(holder(9, &w, &[inner]));
        assert_eq!(admitted(&w, &contexts), [vec![9], vec![9]]);
        let names = |w: &World, ctx: &AuthorityContext| {
            w.t.suspending_grants(ctx, SharedCell::in_test(storage, 0), Access::Write)
                .iter()
                .map(|g| g.lease)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&w, &contexts[2]), [middle], "what it lent on itself");
        let removed = w.t.remove_grant(inner).unwrap();
        let outside = w.t.outer_storage_grant(&removed).map(|g| g.lease);
        assert_eq!(outside, Some(middle), "whose marks come back");
        assert_eq!(admitted(&w, &contexts), [vec![8], vec![8]]);
        let reader = lend(&mut w, &contexts[3], LeaseKind::ReadOnly, 9, 3);
        contexts[4] = holder(9, &w, &[reader]);
        assert_eq!(admitted(&w, &contexts), [vec![8, 9], vec![]]);
        // The positions of the returns, for the holder that lent on alone (§3.4.1): both rights
        // after the exclusive one, the right to write after the read-only one.
        let since = |w: &World, at: usize| {
            [Access::Read, Access::Write].map(|op| {
                w.t.cell_returned_since(&contexts[at], SharedCell::in_test(storage, 0), op)
            })
        };
        let [read, write] = since(&w, 3);
        assert!(read > 0 && read == write);
        assert_eq!([since(&w, 1), since(&w, 2)], [[0, 0]; 2]);
        crate::tm::raise_clock(write + 5);
        w.t.remove_grant(reader).unwrap();
        let after = since(&w, 3);
        assert!(after[0] == read && after[1] > write);
        assert_eq!(admitted(&w, &contexts), [vec![8], vec![8]]);
        let removed = w.t.remove_grant(middle).unwrap();
        assert_eq!(
            w.t.outer_storage_grant(&removed).map(|g| g.lease),
            Some(outer)
        );
        assert_eq!(admitted(&w, &contexts), [vec![7], vec![7]]);
        let removed = w.t.remove_grant(outer).unwrap();
        assert!(w.t.outer_storage_grant(&removed).is_none());
        assert_eq!(admitted(&w, &contexts).map(|pids| pids.len()), [5, 5]);
    }

    #[test]
    fn a_wait_ends_with_the_grants_that_suspend_it_and_the_order_binds_the_admitted() {
        // §4.14.2, "Waiting order": "An access waits for grants, never for another access", and it
        // does not proceed while an earlier one "is able to proceed and has not proceeded". 1 lends
        // to 7, 7 to 8, 8 to 9; a stranger, 7 and 8 wait, in this order, the one that has to wait
        // longest first. Each return gives the turn to the one it admits, and a leaving ticket to
        // the next one admitted. Everything a return or the end of a wait asks allocates nothing.
        let mut w = world();
        let storage = Oop::small_integer(502).unwrap();
        let manager = w.owner.clone();
        let lend = |w: &mut World, issuer: &AuthorityContext, kind, to, n| {
            let mut requests = cells_request(w, storage, kind, to);
            requests[0].delegation = Delegation::Partition;
            requests[0].manager = n % 10 == 0;
            let lease = w.install(issuer, requests, n).unwrap()[0];
            (lease, holder(to, w, &[lease]))
        };
        let (outer, seven) = lend(&mut w, &manager, LeaseKind::Exclusive, 7, 0);
        let (middle, eight) = lend(&mut w, &seven, LeaseKind::Exclusive, 8, 1);
        let (inner, _) = lend(&mut w, &eight, LeaseKind::Exclusive, 9, 2);
        let queued = |w: &mut World, pid, op| {
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(pid), op, false)
                .unwrap()
        };
        let (queue, stranger) = queued(&mut w, 20, Access::Write);
        let (_, outer_holder) = queued(&mut w, 7, Access::Write);
        let (_, middle_holder) = queued(&mut w, 8, Access::Read);
        let (_, reader) = queued(&mut w, 21, Access::Read);
        let turn = |w: &World| {
            w.t.next_access_to_wake(SharedCell::in_test(storage, 0))
                .map(|t| t.pid.0)
        };
        let behind = |w: &World, pid| w.t.access_dependency(queue, Pid(pid));
        assert_eq!(turn(&w), None, "every one is suspended");
        let zone = mt_core::NoAllocZone::enter();
        w.t.remove_grant(inner);
        assert_eq!(turn(&w), Some(8), "the third of the queue");
        assert!(!w.t.waits_its_turn(queue, middle_holder));
        assert_eq!(w.t.leave_access_queue(queue, middle_holder).next, None);
        w.t.remove_grant(middle);
        assert_eq!(turn(&w), Some(7));
        // It ends without its access, as a cancelled one: the others are suspended still.
        assert_eq!(w.t.leave_access_queue(queue, outer_holder).next, None);
        w.t.remove_grant(outer);
        assert_eq!(turn(&w), Some(20));
        assert!(!w.t.waits_its_turn(queue, stranger) && w.t.waits_its_turn(queue, reader));
        drop(zone);
        assert_eq!(behind(&w, 21), AccessDependency::Behind(Pid(20)));
        // A read-only grant accepted before the write has proceeded suspends it again, and the
        // read, which it admits, has the turn; its return gives the turn back to the write.
        let (lent, _) = lend(&mut w, &manager, LeaseKind::ReadOnly, 7, 10);
        assert_eq!(turn(&w), Some(21));
        assert!(!w.t.waits_its_turn(queue, reader));
        assert_eq!(behind(&w, 21), AccessDependency::Unknown);
        assert_eq!(behind(&w, 20), AccessDependency::Holders(vec![Pid(7)]));
        let _zone = mt_core::NoAllocZone::enter();
        w.t.remove_grant(lent);
        assert_eq!(turn(&w), Some(20));
        assert_eq!(w.t.leave_access_queue(queue, stranger).next, Some(Pid(21)));
        assert_eq!(w.t.leave_access_queue(queue, reader).next, None);
        assert_eq!(w.t.access_queues().queue_count(), 0);
    }

    #[test]
    fn a_grant_within_a_transaction_finds_the_return_to_the_grant_it_stands_under() {
        // §3.4.1, §16.7.2; ADR-018's amendment on sub-leases of a storage: 1 lends to 7, 7 to 10,
        // which returns; then 7's transaction lends to its closed child 8, exclusively or
        // read-only, and 8 to a closed child of its own, 9. Each of them uses cells that came back
        // to 7, so each finds the position 7 finds; what returns within the transaction records
        // none.
        let _clock = crate::shared::clock_lock();
        let mut w = world();
        let storage = Oop::small_integer(501).unwrap();
        let manager = w.owner.clone();
        let mut next = 0;
        let mut lend = |w: &mut World, issuer: &AuthorityContext, kind, attempt, to| {
            let mut requests = cells_request(w, storage, kind, to);
            requests[0].delegation = Delegation::Partition;
            requests[0].manager = issuer.pid == 1;
            if let Some(attempt) = attempt {
                requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(attempt));
            }
            next += 1;
            let lease = w.install(issuer, requests, next).unwrap()[0];
            (lease, holder(to, w, &[lease]))
        };
        let since = |w: &World, ctx: &AuthorityContext| {
            [Access::Read, Access::Write].map(|op| {
                w.t.cell_returned_since(ctx, SharedCell::in_test(storage, 0), op)
            })
        };
        let (_, outer) = lend(&mut w, &manager, LeaseKind::Exclusive, None, 7);
        let (lent_on, _) = lend(&mut w, &outer, LeaseKind::Exclusive, None, 10);
        assert_eq!(since(&w, &outer), [0, 0]);
        w.t.remove_grant(lent_on).unwrap();
        let back = since(&w, &outer);
        assert!(back[0] > 0 && back[0] == back[1]);
        for kind in [LeaseKind::Exclusive, LeaseKind::ReadOnly] {
            let (in_child, child) = lend(&mut w, &outer, kind, Some(30), 8);
            assert_eq!(since(&w, &child), back, "{kind:?}");
            let (in_grandchild, grandchild) =
                lend(&mut w, &child, LeaseKind::ReadOnly, Some(30), 9);
            assert_eq!(since(&w, &grandchild), back, "{kind:?}");
            crate::tm::raise_clock(back[1] + 5);
            w.t.remove_grant(in_grandchild).unwrap();
            assert_eq!(since(&w, &child), back, "a return within the transaction");
            w.t.remove_grant(in_child).unwrap();
            assert_eq!(since(&w, &outer), back, "a return within the transaction");
        }
        assert_eq!(since(&w, &holder(20, &w, &[])), [0, 0], "versioned cells");
    }

    #[test]
    fn a_retry_waiter_depends_on_the_suspending_holders_and_never_on_the_head() {
        // ADR-019 I.3, I.4 (WS-A9.2b): a transaction waiting at its retry point is registered in
        // the storage's queue beside the tickets, with none itself — the order of a slot is
        // its tickets' alone —, once however often it registers; its wait-chain edge goes to the
        // holders of the grants that suspend its operation (a read-only grant suspends a write
        // and no read), and never to a queued access; a return takes the retry waiters whole,
        // allocation-free, while the tickets stay and the queue lives on for them.
        let mut w = world();
        let storage = Oop::small_integer(600).unwrap();
        let manager = w.owner.clone();
        let requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 7);
        let read_only = w.install(&manager, requests, 0).unwrap()[0];
        let (queue, ticket) =
            w.t.enqueue_access(
                SharedCell::in_test(storage, 0),
                Pid(9),
                Access::Write,
                false,
            )
            .unwrap();
        assert_eq!(
            w.t.register_retry_wait(SharedCell::in_test(storage, 0), Pid(12), Access::Write),
            queue,
            "the storage's queue"
        );
        assert_eq!(
            w.t.register_retry_wait(SharedCell::in_test(storage, 0), Pid(12), Access::Write),
            queue
        );
        w.t.register_retry_wait(SharedCell::in_test(storage, 0), Pid(13), Access::Read);
        let (_, behind) =
            w.t.enqueue_access(
                SharedCell::in_test(storage, 0),
                Pid(10),
                Access::Write,
                false,
            )
            .unwrap();
        let queues = w.t.access_queues();
        assert_eq!(
            queues
                .tickets(queue)
                .iter()
                .map(|t| t.pid)
                .collect::<Vec<_>>(),
            [Pid(9), Pid(10)],
            "the tickets are the queued accesses' alone"
        );
        assert_eq!(
            queues.retry_waiters(queue),
            [retrying(12, Access::Write), retrying(13, Access::Read)],
            "each registered once"
        );
        assert_eq!((queues.waiting(), queues.retrying()), (2, 2));
        assert_eq!(
            queues.retry_waiter(queue, Pid(9)),
            None,
            "a ticket is no retry wait"
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(12)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        assert_eq!(
            w.t.access_dependency(queue, Pid(13)),
            AccessDependency::Unknown,
            "a read-only grant suspends no read: the read is about to proceed"
        );
        // A return: the grant goes and the retry waiters are taken, under one write lock and
        // without allocating; beside them the return wakes whose turn it is among the tickets.
        let taken = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(read_only);
            let turn =
                w.t.next_access_to_wake(SharedCell::in_test(storage, 0))
                    .map(|t| t.pid);
            let taken = w.t.take_retry_waiters(storage);
            assert_eq!(turn, Some(Pid(9)));
            taken
        };
        assert_eq!(
            taken.as_slice(),
            [retrying(12, Access::Write), retrying(13, Access::Read)]
        );
        let queues = w.t.access_queues();
        assert_eq!((queues.waiting(), queues.retrying()), (2, 0));
        assert_eq!(queues.queue_count(), 1, "the tickets keep the queue");
        assert_eq!(
            w.t.access_dependency(queue, Pid(10)),
            AccessDependency::Behind(Pid(9))
        );
        // A retry waiter that registers again behind a ticket waits for no turn: once nothing
        // suspends it, it proceeds, whoever is queued.
        w.t.register_retry_wait(SharedCell::in_test(storage, 0), Pid(12), Access::Write);
        assert_eq!(
            w.t.access_dependency(queue, Pid(12)),
            AccessDependency::Unknown
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert!(w.t.leave_retry_wait(storage, Pid(12)));
            assert!(!w.t.leave_retry_wait(storage, Pid(12)), "once");
            assert_eq!(w.t.leave_access_queue(queue, ticket).next, Some(Pid(10)));
            assert_eq!(w.t.leave_access_queue(queue, behind).next, None);
        }
        assert_eq!(w.t.access_queues().queue_count(), 0, "freed when idle");
    }

    #[test]
    fn a_return_never_misses_a_retry_wait_registered_under_the_lock() {
        // ADR-019 I.3 (WS-A9.2b), "it checks the grants and registers … under the lock a return
        // takes to wake them, so no wake is lost": over many rounds, waiters on their own
        // threads check the storage's grants and register under the tables' write lock while a
        // returner removes the grant and takes the storage's retry waiters under it. Every waiter
        // that registered is in the returner's take — it is woken — and every other one found
        // the grant gone, so it waits for nothing; no registration is left behind. The take, as
        // a return makes it, allocates nothing (the guard of `mt_heap::guard` is armed in debug
        // builds).
        use std::sync::{Arc, Barrier};
        const WAITERS: u64 = 3;
        for round in 0..500 {
            let mut w = world();
            let storage = Oop::small_integer(601).unwrap();
            let manager = w.owner.clone();
            let requests = cells_request(&mut w, storage, LeaseKind::Exclusive, 7);
            let exclusive = w.install(&manager, requests, 0).unwrap()[0];
            let tables = Arc::new(crate::SharedTables::from_tables(w.t));
            let start = Arc::new(Barrier::new(WAITERS as usize + 1));
            let waiters: Vec<_> = (0..WAITERS)
                .map(|k| {
                    let (tables, start) = (Arc::clone(&tables), Arc::clone(&start));
                    std::thread::spawn(move || {
                        let pid = Pid(20 + k);
                        let ctx = AuthorityContext::unbound(pid.0);
                        start.wait();
                        let mut t = tables.write();
                        let suspended = t
                            .shared_access(&ctx, SharedCell::in_test(storage, 0), Access::Read)
                            .is_err();
                        if suspended {
                            t.register_retry_wait(
                                SharedCell::in_test(storage, 0),
                                pid,
                                Access::Read,
                            );
                        }
                        (pid, suspended)
                    })
                })
                .collect();
            start.wait();
            let taken = {
                let mut t = tables.write();
                let _zone = mt_core::NoAllocZone::enter();
                t.remove_grant(exclusive);
                t.take_retry_waiters(storage)
            };
            let mut registered: Vec<Pid> = waiters
                .into_iter()
                .map(|h| h.join().unwrap())
                .filter(|&(_, suspended)| suspended)
                .map(|(pid, _)| pid)
                .collect();
            let mut woken: Vec<Pid> = taken.as_slice().iter().map(|w| w.pid).collect();
            registered.sort_by_key(|p| p.0);
            woken.sort_by_key(|p| p.0);
            assert_eq!(
                woken, registered,
                "round {round}: every registered waiter is woken"
            );
            let t = tables.read();
            assert_eq!(
                (
                    t.access_queues().retrying(),
                    t.access_queues().queue_count()
                ),
                (0, 0),
                "round {round}: nothing is left registered"
            );
        }
    }

    #[test]
    fn a_block_grant_is_held_by_every_pid_of_its_span() {
        // ADR-018 B.7 (WS-F3.6): a read-only footprint lent to every invocation of a collection is
        // one grant held by the operation's pid block — `span` pids from its holder's — whatever
        // the width; an exclusive grant is never a block; the block leaves with the grant.
        let mut w = world();
        let owner = w.owner.clone();
        let leases = w
            .install(
                &owner,
                vec![
                    request(&w, LeaseKind::ReadOnly, w.a, 100),
                    request(&w, LeaseKind::Exclusive, w.b, 7),
                ],
                0,
            )
            .unwrap();
        assert!(w.t.set_holder_span(leases[0], 50));
        assert!(!w.t.set_holder_span(leases[1], 50), "exclusive");
        assert!(!w.t.set_holder_span(lease(9), 50), "unknown");
        for (pid, held) in [
            (99, false),
            (100, true),
            (120, true),
            (149, true),
            (150, false),
        ] {
            let invocation = holder(pid, &w, &leases[..1]);
            let verdict = w.t.verdict(&invocation, w.a.0.tag(), Access::Read);
            assert_eq!(verdict.is_ok(), held, "pid {pid}");
            assert_eq!(
                w.t.grants_held_by(pid).any(|g| g.footprint == w.a.1),
                held,
                "pid {pid}"
            );
            assert_eq!(
                w.t.verdict(&invocation, w.a.0.tag(), Access::Write),
                Err(crate::AccessFault::Ownership),
                "read-only"
            );
        }
        assert_eq!(w.t.grants_held_by(100).count(), 1, "the holder's own, once");
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(leases[0]).unwrap();
        }
        assert_eq!(w.t.grants_held_by(120).count(), 0);
        assert!(!w.t.set_holder_span(leases[0], 50), "returned");
    }

    #[test]
    fn validation_checks_authority_first_then_validity_then_overlap_and_conflicts() {
        // B.3 step 1 in §4.15.3's order; a refusal installs nothing (F-34.3-021).
        let mut w = world();
        let owner = w.owner.clone();
        let stranger = AuthorityContext::new(5, w.region, w.root);
        let mut stolen = vec![request(&w, LeaseKind::Exclusive, w.a, 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut stolen)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "a non-owner without a lease"
        );
        // An invalid footprint: OwnershipError still comes first for a stranger.
        w.t.unregister(1, w.b.1).unwrap();
        let mut invalid = vec![request(&w, LeaseKind::Exclusive, w.b, 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut invalid)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        assert_eq!(
            w.t.validate_grants(&owner, &mut invalid)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::InvalidFootprint
        );
        // Overlapping requests of one plan, one of them exclusive (§4.16.3).
        let mut overlapping = vec![
            request(&w, LeaseKind::ReadOnly, w.a1, 7),
            request(&w, LeaseKind::Exclusive, w.a, 8),
        ];
        let refusal =
            w.t.validate_grants(&owner, &mut overlapping)
                .verdict
                .unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request),
            (ErrorCategory::InvalidFootprint, 1)
        );
        let mut readers = vec![
            request(&w, LeaseKind::ReadOnly, w.a1, 7),
            request(&w, LeaseKind::ReadOnly, w.a, 8),
        ];
        assert_eq!(w.t.validate_grants(&owner, &mut readers).verdict, Ok(()));
        // A live exclusive grant conflicts with every overlapping request, an ancestor's or a
        // descendant's (§4.13.4).
        w.install(&owner, vec![request(&w, LeaseKind::Exclusive, w.a1, 7)], 0)
            .unwrap();
        for target in [w.a, w.a1, (w.root, w.whole)] {
            let mut later = vec![request(&w, LeaseKind::ReadOnly, target, 9)];
            assert_eq!(
                w.t.validate_grants(&owner, &mut later)
                    .verdict
                    .unwrap_err()
                    .category,
                ErrorCategory::BorrowConflict
            );
        }
        // Nothing was installed by the refusals: one grant lives.
        assert_eq!(w.t.grants_of_region(w.region).len(), 1);
        // A turn issues over its actor's regions (ADR-018 H).
        let mut t = AuthorityTables::new();
        let actor = ActorId::new(3, 0);
        let home = t.create_region(Domain::Actor(actor));
        let root = SubdivisionId(t.root_tag(home).0);
        let part = t
            .register_subregion(
                Principal {
                    pid: 4,
                    actor: Some(actor),
                },
                root,
            )
            .unwrap();
        let turn = AuthorityContext::for_turn(4, home, root, actor);
        let mut lent = vec![GrantRequest {
            region: Some(home),
            ..request(&w, LeaseKind::Exclusive, part, 6)
        }];
        assert_eq!(t.validate_grants(&turn, &mut lent).verdict, Ok(()));
        assert_eq!(lent[0].parent, None);
        let plain = AuthorityContext::new(4, home, root);
        assert_eq!(
            t.validate_grants(&plain, &mut lent)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "the turn's pid outside the turn"
        );
    }

    #[test]
    fn delegation_partitions_and_suspends_the_lenders_part() {
        // §4.15.2, B.8: an exclusive #partition lease lends disjoint parts on; the lender loses
        // its own access to a lent part while it is lent, keeps the rest; #none lends nothing,
        // #readOnly only read-only; a delegation cannot enlarge the footprint.
        let mut w = world();
        let owner = w.owner.clone();
        let mut top = request(&w, LeaseKind::Exclusive, w.a, 7);
        top.delegation = Delegation::Partition;
        let parent = w.install(&owner, vec![top], 0).unwrap()[0];
        let lender = holder(7, &w, &[parent]);
        let sub = request(&w, LeaseKind::Exclusive, w.a1, 8);
        let mut checked = vec![sub.clone()];
        assert_eq!(w.t.validate_grants(&lender, &mut checked).verdict, Ok(()));
        assert_eq!(
            checked[0].parent,
            Some(parent),
            "delegated from the lender's lease"
        );
        let leases = w.install(&lender, vec![sub], 1).unwrap();
        let borrower = holder(8, &w, &leases);
        assert_eq!(
            w.t.verdict(&lender, w.a1.0.tag(), Access::Read),
            Err(crate::AccessFault::Suspended),
            "the lent part is suspended for the lender: its own lease is its authority (ADR-019 I.1)"
        );
        assert_eq!(
            w.t.verdict(&lender, w.a.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1))),
            "the rest of its footprint is not"
        );
        assert_eq!(
            w.t.verdict(&borrower, w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&w.owner, w.a.0.tag(), Access::Read),
            Err(crate::AccessFault::Suspended)
        );
        assert_eq!(
            w.t.verdict(&borrower, w.b.0.tag(), Access::Read),
            Err(crate::AccessFault::Ownership),
            "outside every lease of the borrower's"
        );
        // Enlarging, or lending what another holder holds, is refused.
        let mut wider = vec![request(&w, LeaseKind::Exclusive, w.b, 9)];
        assert_eq!(
            w.t.validate_grants(&lender, &mut wider)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        let mut again = vec![request(&w, LeaseKind::ReadOnly, w.a1, 9)];
        assert_eq!(
            w.t.validate_grants(&lender, &mut again)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::BorrowConflict,
            "the part is lent exclusively already"
        );
        // #none and #readOnly.
        let mut plain = request(&w, LeaseKind::Exclusive, w.b, 10);
        plain.delegation = Delegation::None;
        let none = w.install(&owner, vec![plain], 2).unwrap()[0];
        let mut reader = request(&w, LeaseKind::ReadOnly, w.b, 11);
        assert_eq!(
            w.t.validate_grants(&holder(10, &w, &[none]), &mut [reader.clone()])
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        let mut shared = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 12);
        shared.delegation = Delegation::ReadOnly;
        let mut t2 = world();
        let o2 = t2.owner.clone();
        shared.footprint = t2.whole;
        shared.region = Some(t2.region);
        shared.coverage = Coverage::Subtree(t2.root);
        let ro = t2.install(&o2, vec![shared], 0).unwrap()[0];
        let ro_holder = holder(12, &t2, &[ro]);
        reader.region = Some(t2.region);
        reader.footprint = t2.a.1;
        reader.coverage = Coverage::Subtree(t2.a.0);
        let mut exclusive = reader.clone();
        exclusive.kind = LeaseKind::Exclusive;
        assert_eq!(
            t2.t.validate_grants(&ro_holder, &mut [reader]).verdict,
            Ok(())
        );
        assert_eq!(
            t2.t.validate_grants(&ro_holder, &mut [exclusive])
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError,
            "a read-only lease delegates read-only access only"
        );
    }

    #[test]
    fn coverages_overlap_and_contain_by_the_rules_of_4_13_4() {
        let w = world();
        let t = &w.t;
        let sub = |s: SubdivisionId| Coverage::Subtree(s);
        assert!(
            t.coverages_overlap(&sub(w.root), &sub(w.a1.0)),
            "an ancestor overlaps"
        );
        assert!(t.coverages_overlap(&sub(w.a1.0), &sub(w.a.0)));
        assert!(!t.coverages_overlap(&sub(w.a.0), &sub(w.b.0)));
        let union = Coverage::Union(vec![sub(w.a1.0), sub(w.b.0)]);
        assert!(t.coverages_overlap(&union, &sub(w.b.0)));
        assert!(!t.coverages_overlap(&union, &Coverage::Union(vec![])));
        let range = |first, len| Coverage::Range {
            target: Oop::small_integer(1).unwrap(),
            hash: 1,
            first,
            len,
            layout: 0,
            sub: w.a1.0,
        };
        assert!(t.coverages_overlap(&range(0, 2), &range(1, 3)));
        assert!(!t.coverages_overlap(&range(0, 2), &range(2, 3)));
        assert!(
            !t.coverages_overlap(&range(0, 0), &range(0, 3)),
            "an empty range"
        );
        assert!(
            t.coverages_overlap(&range(0, 1), &sub(w.a.0)),
            "a range in a subtree"
        );
        assert!(!t.coverages_overlap(&range(0, 1), &sub(w.b.0)));
        // What has ended lies in nothing, alone or in a union; an empty range lies where it is.
        let half = Coverage::Union(vec![sub(w.a1.0), Coverage::ENDED]);
        assert!(!t.coverage_contains(&sub(w.root), &Coverage::ENDED));
        assert!(!t.coverage_contains(&sub(w.root), &half));
        assert!(!t.coverage_contains(&Coverage::ENDED, &Coverage::ENDED));
        assert!(t.coverage_contains(&range(0, 4), &range(2, 0)));
        assert!(!t.coverage_contains(&range(0, 4), &range(5, 0)));
        assert!(t.coverage_contains(&sub(w.a.0), &sub(w.a1.0)));
        assert!(!t.coverage_contains(&sub(w.a1.0), &sub(w.a.0)));
        assert!(t.coverage_contains(&sub(w.root), &union));
        assert!(!t.coverage_contains(&sub(w.a.0), &union));
        assert!(t.coverage_contains(&range(0, 4), &range(1, 2)));
        assert!(!t.coverage_contains(&range(1, 2), &range(0, 4)));
        let storage = Coverage::storage_in_test(Oop::small_integer(9).unwrap());
        assert!(t.coverages_overlap(&storage, &storage.clone()));
        assert!(!t.coverages_overlap(&storage, &sub(w.root)));
        assert!(matches!(
            t.footprint(w.whole).unwrap().kind,
            FootprintKind::WholeRegion(_)
        ));
        assert!(!union.has_ranges() && range(0, 1).has_ranges());
        assert_eq!(Tag(w.root.0), w.root.tag());
    }

    #[test]
    fn nothing_stays_for_the_regions_and_objects_that_were_lent() {
        // ADR-018 G.3, ADR-022 J row 4: 500 processes lend a region of their own and a range of an object
        // in it, get both back and end. The grants keep no entry for the regions, and few for the
        // objects. A plan whose entries another plan's step 2 has dropped is accepted all the same.
        let mut w = world();
        let object = |n: u32| Oop::small_integer(i64::from(n)).unwrap();
        let regions = |w: &World| (w.t.grants.by_region.len(), w.t.grants.ranged.len());
        let before = regions(&w);
        for n in 0..500 {
            let pid = 1_000 + u64::from(n);
            let region = w.t.create_region(Domain::Process(pid));
            let root = SubdivisionId(w.t.root_tag(region).0);
            let owner = AuthorityContext::new(pid, region, root);
            let whole = w.t.whole_region_footprint(pid, region).unwrap();
            let range = w.t.register_range(pid, region, n, 4, 0, 2).unwrap();
            let slots = (object(n), n, 0, 2);
            for lent in [
                request(&w, LeaseKind::Exclusive, (root, whole), 7),
                range_request(&w, LeaseKind::Exclusive, range, slots, root, 7),
            ] {
                let lent = GrantRequest {
                    region: Some(region),
                    ..lent
                };
                let leases = w.install(&owner, vec![lent], 0).unwrap();
                assert!(!w.t.retire_region(region), "a loan of it lives");
                w.t.remove_grant(leases[0]).unwrap();
            }
            assert!(w.t.retire_region(region));
        }
        assert_eq!(regions(&w), before);
        assert!(w.t.grants.ranges.entries() < 100);

        let owner = w.owner.clone();
        let of = |w: &mut World, n: u32| {
            let range = w.t.register_range(1, w.region, n, 4, 0, 2).unwrap();
            let slots = (object(n), n, 0, 2);
            range_request(w, LeaseKind::Exclusive, range, slots, w.root, 7)
        };
        let mut plan: Vec<GrantRequest> = (1_000..1_200).map(|n| of(&mut w, n)).collect();
        let leases: Vec<LeaseIdx> = (1..=200).map(lease).collect();
        w.t.reserve_grants(&plan);
        assert!(w.t.grants.ranges.entries() >= 200);
        let other = of(&mut w, 2_000);
        w.install(&owner, vec![other], 0).unwrap();
        assert_eq!(w.t.grants.ranges.entries(), 1);
        (w.t.install_grants(&owner, &mut plan, &leases)).unwrap();
        assert_eq!(w.t.grants.ranges.len(), 201);
        assert!((1_000..1_200).all(|n| w.t.grants.names_object(n, object(n))));
    }

    #[test]
    fn a_returning_grant_leaves_its_list_without_a_look_at_the_others() {
        // B.6: loans of subregions and of storages return in any order, and each list keeps the others,
        // every one at the place that it knows.
        let mut w = world();
        let owner = w.owner.clone();
        let mut draws = Draws(0x9A6E);
        let mut live: Vec<LeaseIdx> = vec![];
        for i in 0..400 {
            let mut plan = match i % 2 {
                0 => {
                    let (sub, id) = w.t.register_subregion(1, w.root).unwrap();
                    vec![request(&w, LeaseKind::Exclusive, (sub, id), 7)]
                }
                _ => {
                    let storage = Oop::small_integer(1_000 + i).unwrap();
                    let manager = Domain::Process(1);
                    let footprint = w.t.shared_storage_footprint(i as u32, manager);
                    vec![GrantRequest {
                        region: None,
                        coverage: Coverage::storage_in_test(storage),
                        manager: true,
                        ..request(&w, LeaseKind::Exclusive, (w.root, footprint), 7)
                    }]
                }
            };
            w.t.reserve_grants(&plan);
            live.push(lease(i as u32));
            (w.t.install_grants(&owner, &mut plan, &[lease(i as u32)])).unwrap();
            while draws.below(5) < 2 && !live.is_empty() {
                let returning = live.swap_remove(draws.below(live.len() as u64) as usize);
                assert!(w.t.remove_grant(returning).is_some());
            }
            let (region, shared) = (w.t.grants.subtrees_of(w.region), w.t.grants.of_shared());
            assert_eq!(region.len() + shared.len(), live.len());
            for list in [region, shared] {
                for (place, &listed) in list.iter().enumerate() {
                    let grant = w.t.grants.get(listed).expect("it lives");
                    assert_eq!(
                        (grant.place as usize, live.contains(&listed)),
                        (place, true)
                    );
                }
            }
        }
    }

    #[test]
    fn grants_hold_their_oops_as_roots() {
        let mut t = AuthorityTables::new();
        let target = Oop::small_integer(41).unwrap();
        let lease = lease(3);
        t.grants.by_lease.insert(
            lease,
            Grant {
                lease,
                kind: LeaseKind::Exclusive,
                class: GrantClass::Ordinary,
                holder: Pid(2),
                span: 1,
                delegation: Delegation::None,
                coverage: Coverage::Union(vec![
                    Coverage::Range {
                        target,
                        hash: 0,
                        first: 0,
                        len: 1,
                        layout: 0,
                        sub: SubdivisionId(2),
                    },
                    Coverage::storage_in_test(target),
                ]),
                parent: None,
                region: None,
                footprint: FootprintId(0),
                place: 0,
                saved_version: 0,
                returned: ReturnPositions::default(),
                held_for: None,
            },
        );
        let mut seen = 0;
        mt_heap::Roots::trace(&mut t, mt_heap::Visit::Read, &mut |oop| {
            if *oop == target {
                seen += 1;
            }
        });
        assert_eq!(seen, 2);
        assert!(!t.grants.is_empty());
    }

    /// A range of `target` (identity hash `hash`) in subdivision `sub`, as a request of `w`.
    fn range_request(
        w: &World,
        kind: LeaseKind,
        footprint: FootprintId,
        (target, hash, first, len): (Oop, u32, u32, u32),
        sub: SubdivisionId,
        holder: u64,
    ) -> GrantRequest {
        GrantRequest {
            coverage: Coverage::Range {
                target,
                hash,
                first,
                len,
                layout: 0,
                sub,
            },
            ..request(w, kind, (sub, footprint), holder)
        }
    }

    fn probe(target: Oop, hash: u32, first: u32, len: u32) -> SlotProbe {
        SlotProbe {
            target,
            hash,
            first,
            len,
            named: false,
        }
    }

    #[test]
    fn range_grants_are_decided_per_object_and_slot_and_never_by_tag() {
        // ADR-018 B.4 step 4, §4.13.4: an exclusive range lent to a holder suspends the owner
        // over those slots only; the holder reaches those slots only; a bulk access is admitted
        // only when the whole interval is; another object of the same identity hash is not
        // covered (identity confirmed, B.2); the return puts the subdivision back on the
        // cached path.
        let mut w = world();
        let owner = w.owner.clone();
        let (array, twin) = (
            Oop::small_integer(77).unwrap(),
            Oop::small_integer(78).unwrap(),
        );
        let hash = 0xAB;
        let lent = w.t.register_range(1, w.region, hash, 10, 2, 3).unwrap();
        let rest = w.t.register_range(1, w.region, hash, 10, 6, 2).unwrap();
        let r = range_request(
            &w,
            LeaseKind::Exclusive,
            lent,
            (array, hash, 2, 3),
            w.root,
            7,
        );
        let leases = w.install(&owner, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        let tag = w.root.tag();
        assert_eq!(w.t.subdivision(tag).unwrap().range_grants, 1);
        let at = |t: &AuthorityTables, ctx: &AuthorityContext, p: SlotProbe, op| {
            t.verdict_at(ctx, tag, op, || Some(p)).verdict
        };
        assert_eq!(
            w.t.verdict(&w.owner, tag, Access::Read),
            Err(crate::AccessFault::Suspended),
            "never decided by tag alone: refused, the owner's authority suspended (ADR-019 I.1)"
        );
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 0, 2), op),
                Ok(Verdict::RangeChecked(None)),
                "the owner outside the range"
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 3, 1), op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(array, hash, 0, 10), op),
                Err(crate::AccessFault::Suspended),
                "a bulk access over the lent slots"
            );
            assert_eq!(
                at(&w.t, &w.owner, probe(twin, hash, 3, 1), op),
                Ok(Verdict::RangeChecked(None)),
                "another object of the same identity hash"
            );
            let named = SlotProbe {
                named: true,
                ..probe(array, hash, 0, 0)
            };
            assert_eq!(
                at(&w.t, &w.owner, named, op),
                Ok(Verdict::RangeChecked(None))
            );
            assert_eq!(
                at(&w.t, &child, probe(array, hash, 2, 3), op),
                Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
            );
            assert_eq!(
                at(&w.t, &child, probe(array, hash, 1, 2), op),
                Err(crate::AccessFault::Ownership),
                "partly outside the holder's range"
            );
            assert_eq!(
                at(&w.t, &child, named, op),
                Err(crate::AccessFault::Ownership)
            );
        }
        assert!(w.t.storage_is_lent(tag, array, hash));
        assert!(!w.t.storage_is_lent(tag, twin, hash));
        assert!(w.t.context_leases_cover(&child, tag, array, hash));
        assert!(!w.t.context_leases_cover(&w.owner, tag, array, hash));
        assert!(w.t.footprint_is_lent(lent) && !w.t.footprint_is_lent(rest));
        // Overlapping requests conflict; the disjoint range and the twin's slots do not.
        let refused = |w: &World, r: GrantRequest| {
            w.t.validate_grants(&w.owner, &mut [r])
                .verdict
                .map_err(|e| e.category)
        };
        let again = range_request(
            &w,
            LeaseKind::ReadOnly,
            lent,
            (array, hash, 2, 3),
            w.root,
            8,
        );
        assert_eq!(refused(&w, again), Err(ErrorCategory::BorrowConflict));
        let whole = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 8);
        assert_eq!(
            refused(&w, whole),
            Err(ErrorCategory::BorrowConflict),
            "the whole region contains the range"
        );
        let other = range_request(
            &w,
            LeaseKind::Exclusive,
            rest,
            (array, hash, 6, 2),
            w.root,
            8,
        );
        assert_eq!(refused(&w, other), Ok(()));
        let mut plan = vec![
            range_request(
                &w,
                LeaseKind::Exclusive,
                rest,
                (array, hash, 6, 2),
                w.root,
                8,
            ),
            range_request(
                &w,
                LeaseKind::Exclusive,
                rest,
                (array, hash, 7, 1),
                w.root,
                9,
            ),
        ];
        assert_eq!(
            w.t.validate_grants(&w.owner, &mut plan)
                .verdict
                .map_err(|e| (e.category, e.request)),
            Err((ErrorCategory::InvalidFootprint, 1))
        );
        // The return restores the cached path.
        let _zone = mt_core::NoAllocZone::enter();
        assert!(w.t.remove_grant(leases[0]).is_some());
        drop(_zone);
        assert_eq!(w.t.subdivision(tag).unwrap().range_grants, 0);
        assert_eq!(
            w.t.verdict(&w.owner, tag, Access::Write),
            Ok(Verdict::Owner)
        );
        assert!(!w.t.storage_is_lent(tag, array, hash));
    }

    #[test]
    fn a_range_lent_on_from_a_subtree_lease_suspends_its_lender_there_only() {
        // B.8 with ranges: the holder of a #partition subtree lease lends a range of an object
        // in it; the lender keeps the rest of the object and of its subtree.
        let mut w = world();
        let owner = w.owner.clone();
        let mut top = request(&w, LeaseKind::Exclusive, w.a, 7);
        top.delegation = Delegation::Partition;
        let parent = w.install(&owner, vec![top], 0).unwrap()[0];
        let lender = holder(7, &w, &[parent]);
        let (array, hash) = (Oop::small_integer(90).unwrap(), 0xCD);
        let range = w.t.register_range(1, w.region, hash, 4, 1, 2).unwrap();
        let sub = range_request(
            &w,
            LeaseKind::Exclusive,
            range,
            (array, hash, 1, 2),
            w.a.0,
            8,
        );
        let leases = w.install(&lender, vec![sub], 1).unwrap();
        let borrower = holder(8, &w, &leases);
        let tag = w.a.0.tag();
        let at = |ctx: &AuthorityContext, p: SlotProbe| {
            w.t.verdict_at(ctx, tag, Access::Write, || Some(p)).verdict
        };
        assert_eq!(
            at(&lender, probe(array, hash, 1, 1)),
            Err(crate::AccessFault::Suspended),
            "the lent slots: the lender's alias into a part it lent on (ADR-019 I.1)"
        );
        assert_eq!(
            at(&lender, probe(array, hash, 3, 1)),
            Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
        );
        assert_eq!(
            at(&borrower, probe(array, hash, 1, 2)),
            Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
        );
        assert_eq!(
            at(&borrower, probe(array, hash, 0, 1)),
            Err(crate::AccessFault::Ownership)
        );
        assert_eq!(
            w.t.verdict(&lender, w.a1.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1))),
            "the lender's other subdivisions stay on the cached path"
        );
    }

    #[test]
    fn a_registration_meets_the_borrows_of_its_own_slots() {
        // §4.13.3: a range is refused for a slot of its own that is lent, not for one beside it. A
        // subtree lent covers every slot of its members; an empty range has none (§4.13.4). A
        // storage is lent as a whole.
        let mut w = world();
        let owner = w.owner.clone();
        let (tag, array, hash) = (w.a1.0.tag(), Oop::small_integer(300).unwrap(), 0x33);
        let range = w.t.register_range(1, w.region, hash, 8, 2, 3).unwrap();
        let lent = w
            .install(
                &owner,
                vec![GrantRequest {
                    footprint: range,
                    coverage: Coverage::Range {
                        target: array,
                        hash,
                        first: 2,
                        len: 3,
                        layout: 0,
                        sub: w.a1.0,
                    },
                    ..request(&w, LeaseKind::ReadOnly, w.a1, 7)
                }],
                0,
            )
            .unwrap()[0];
        let by = |w: &World, slots| w.t.slots_lent_by(tag, array, hash, slots, Some(&owner));
        for (slots, expected) in [
            ((0, 2), Lent::No),
            ((1, 2), Lent::Ordinary),
            ((4, 1), Lent::Ordinary),
            ((5, 3), Lent::No),
            ((3, 0), Lent::No),
        ] {
            assert_eq!(by(&w, slots), expected, "{slots:?}");
        }
        w.t.remove_grant(lent).unwrap();
        let subtree = vec![request(&w, LeaseKind::Exclusive, w.a1, 7)];
        let lent = w.install(&owner, subtree, 1).unwrap()[0];
        assert_eq!(by(&w, (0, 1)), Lent::Ordinary);
        assert_eq!(by(&w, (0, 0)), Lent::No);
        w.t.remove_grant(lent).unwrap();
        assert_eq!(by(&w, (0, 8)), Lent::No);
        // A storage's cells.
        let [storage, other] = [500, 501].map(|n| Oop::small_integer(n).unwrap());
        let cells = |w: &World, storage, cells| {
            let hash = SharedCell::in_test(storage, 0).hash;
            w.t.cells_lent_by((storage, hash), cells, &owner)
        };
        let whole = GrantRequest {
            footprint: w.t.shared_storage_footprint(0x55, Domain::Process(1)),
            region: None,
            coverage: Coverage::storage_in_test(storage),
            manager: true,
            ..request(&w, LeaseKind::ReadOnly, w.a1, 7)
        };
        let lent = w.install(&owner, vec![whole], 2).unwrap()[0];
        assert_eq!(cells(&w, storage, (3, 1)), Lent::Ordinary);
        assert_eq!(cells(&w, storage, (3, 0)), Lent::No);
        assert_eq!(cells(&w, other, (3, 1)), Lent::No);
        w.t.remove_grant(lent).unwrap();
        assert_eq!(cells(&w, storage, (3, 1)), Lent::No);
    }

    #[test]
    fn shared_storage_is_lent_by_its_manager_and_suspends_every_other_access() {
        // ADR-018 B.5; §4.15.2, §4.15.4–4.15.5, F-34.3-018: only the manager lends; an
        // exclusive grant admits its holder alone (a read-only sub-lease of it reads), read-only
        // grants coexist and stop every writer; another storage is untouched. Every refusal is a
        // suspension (ADR-019 I.1): the SharedReference is the authority to the cells.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let other = Oop::small_integer(501).unwrap();
        let footprint = w.t.shared_storage_footprint(0x55, Domain::Process(1));
        assert!(w.t.footprint_is_valid(footprint));
        assert_eq!(
            w.t.unregister(1, footprint),
            Err(ErrorCategory::OwnershipError),
            "not a registration of anybody's region"
        );
        let cells = |kind, holder, manager| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::ReadOnly,
            footprint,
            region: None,
            coverage: Coverage::storage_in_test(storage),
            holder: Pid(holder),
            parent: None,
            manager,
        };
        let manager = w.owner.clone();
        assert_eq!(
            w.t.validate_grants(&manager, &mut [cells(LeaseKind::Exclusive, 7, false)])
                .verdict
                .map_err(|e| e.category),
            Err(ErrorCategory::OwnershipError),
            "not the manager"
        );
        let exclusive = w
            .install(&manager, vec![cells(LeaseKind::Exclusive, 7, true)], 0)
            .unwrap()[0];
        let holder7 = holder(7, &w, &[exclusive]);
        let reader = |w: &World, pid| holder(pid, w, &[]);
        assert_eq!(
            w.t.shared_access(&holder7, SharedCell::in_test(storage, 0), Access::Write),
            Ok(())
        );
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.shared_access(&manager, SharedCell::in_test(storage, 0), op),
                Err(crate::AccessFault::Suspended),
                "the manager too"
            );
            assert_eq!(
                w.t.shared_access(&reader(&w, 9), SharedCell::in_test(storage, 0), op),
                Err(crate::AccessFault::Suspended)
            );
            assert_eq!(
                w.t.shared_access(&manager, SharedCell::in_test(other, 0), op),
                Ok(()),
                "another storage"
            );
        }
        assert_eq!(
            w.t.validate_grants(&manager, &mut [cells(LeaseKind::ReadOnly, 8, true)])
                .verdict
                .map_err(|e| e.category),
            Err(ErrorCategory::BorrowConflict)
        );
        // The holder lends read-only on (its delegation permits it).
        let sub = w
            .install(&holder7, vec![cells(LeaseKind::ReadOnly, 8, false)], 1)
            .unwrap()[0];
        let holder8 = holder(8, &w, &[sub]);
        assert_eq!(
            w.t.shared_access(&holder8, SharedCell::in_test(storage, 0), Access::Read),
            Ok(())
        );
        assert_eq!(
            w.t.shared_access(&holder8, SharedCell::in_test(storage, 0), Access::Write),
            Err(crate::AccessFault::Suspended),
            "a reference writes unless a grant suspends it: no grant is write authority here"
        );
        assert_eq!(
            w.t.shared_access(&holder7, SharedCell::in_test(storage, 0), Access::Write),
            Err(crate::AccessFault::Suspended),
            "lent read-only: its holder's writes are suspended"
        );
        assert_eq!(
            w.t.shared_access(&holder7, SharedCell::in_test(storage, 0), Access::Read),
            Ok(())
        );
        w.t.remove_grant(sub);
        w.t.remove_grant(exclusive);
        // Read-only grants coexist; every writer stops, every reader reads.
        let readers = w
            .install(
                &manager,
                vec![
                    cells(LeaseKind::ReadOnly, 7, true),
                    cells(LeaseKind::ReadOnly, 8, true),
                ],
                2,
            )
            .unwrap();
        for ctx in [&manager, &holder(7, &w, &readers)] {
            assert_eq!(
                w.t.shared_access(ctx, SharedCell::in_test(storage, 0), Access::Read),
                Ok(())
            );
            assert_eq!(
                w.t.shared_access(ctx, SharedCell::in_test(storage, 0), Access::Write),
                Err(crate::AccessFault::Suspended)
            );
        }
        // ADR-019 I.2: what suspends a writer under read-only grants is every one of them.
        assert_eq!(
            w.t.suspending_grants(&manager, SharedCell::in_test(storage, 0), Access::Write)
                .len(),
            2
        );
        assert!(
            w.t.suspending_grants(&manager, SharedCell::in_test(storage, 0), Access::Read)
                .is_empty()
        );
        let mut seen = 0;
        mt_heap::Roots::trace(&mut w.t, mt_heap::Visit::Read, &mut |oop| {
            if *oop == storage {
                seen += 1;
            }
        });
        assert_eq!(seen, 2, "the storage is a root while lent");
    }

    /// A transaction-local request of attempt `attempt` (ADR-019 F.3).
    fn local(
        w: &World,
        kind: LeaseKind,
        at: (SubdivisionId, FootprintId),
        holder: u64,
        attempt: u64,
    ) -> GrantRequest {
        GrantRequest {
            class: GrantClass::TransactionLocal(mt_core::AttemptId(attempt)),
            ..request(w, kind, at, holder)
        }
    }

    #[test]
    fn a_transaction_local_grant_answers_coordinate_to_an_otherwise_authorized_access() {
        // ADR-019 F.3, A.5 (§4.16.6 "Governing distinction"): an access that only another
        // attempt's transaction-local grant refuses — admitted with the transaction-local
        // exclusions removed — is `Coordinate(lease)`, never a refusal: the owner's read and write
        // under an exclusive one, its write under a read-only one (its reads proceed). An
        // independent reason refuses first: a stranger's missing authority (`OwnershipError`),
        // an ordinary read-only grant beside the transaction-local one (`AccessSuspended`). The
        // holder of the grant is the attempt's family: never told to coordinate with itself.
        let mut w = world();
        let owner = w.owner.clone();
        let exclusive = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&owner, w.a.0.tag(), op),
                Err(Coordinate(exclusive))
            );
            assert_eq!(
                w.t.verdict(&owner, w.a1.0.tag(), op),
                Err(Coordinate(exclusive)),
                "a descendant subregion is covered"
            );
            assert_eq!(w.t.verdict(&owner, w.b.0.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&holder(5, &w, &[]), w.a.0.tag(), op),
                Err(Ownership),
                "a stranger has no authority to coordinate"
            );
            assert_eq!(
                w.t.verdict(&holder(7, &w, &[]), w.a.0.tag(), op),
                Err(Ownership),
                "the holder is the family: its own accesses are M6's"
            );
        }
        let read_only = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 8, 31)], 1)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Read),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Coordinate(read_only))
        );
        // An ordinary read-only grant beside it: the write's suspension is independent.
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 2)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Suspended)
        );
        w.t.remove_grant(ordinary);
        assert_eq!(
            w.t.verdict(&owner, w.b.0.tag(), Access::Write),
            Err(Coordinate(read_only))
        );
        // Every return restores the owner; no transaction-local grant lives afterwards.
        w.t.remove_grant(exclusive);
        w.t.remove_grant(read_only);
        assert!(!w.t.grants.has_local());
        for tag in [w.a.0.tag(), w.b.0.tag()] {
            assert_eq!(w.t.verdict(&owner, tag, Access::Write), Ok(Verdict::Owner));
        }
    }

    /// The context of process `pid` holding `leases`, in the transaction aged `age` (ADR-020
    /// I.1: its family).
    fn member(pid: u64, w: &World, leases: &[LeaseIdx], age: u64) -> AuthorityContext {
        let mut ctx = holder(pid, w, leases);
        ctx.enter_transaction(mt_core::AttemptId(age));
        ctx
    }

    #[test]
    fn the_family_meets_ownership_error_and_an_external_execution_coordinates() {
        // ADR-020 I.1 (§20.13, §4.15.6, §4.16.6; D.3's order): a transaction-local grant of the
        // transaction aged 30 admits its holder and delegates — the lease in their context —;
        // another execution of the same transaction, the owner among them, meets the verdict its
        // own authority gives under the exclusion, `OwnershipError`, never `AccessSuspended`;
        // an external ordinary execution and another transaction coordinate. An ordinary grant
        // refuses first (independent), another transaction's grant before a family one.
        use crate::AccessFault::{Coordinate, Ownership, Suspended};
        let mut w = world();
        let owner = w.owner.clone();
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        let parent = {
            let mut ctx = owner.clone();
            ctx.enter_transaction(mt_core::AttemptId(30));
            ctx
        };
        let other = {
            let mut ctx = owner.clone();
            ctx.enter_transaction(mt_core::AttemptId(31));
            ctx
        };
        for op in [Access::Read, Access::Write] {
            let verdict = |ctx: &AuthorityContext| w.t.verdict_at(ctx, w.a1.0.tag(), op, || None);
            assert_eq!(
                verdict(&member(7, &w, &[tl], 30)),
                Decided::new(Ok(Verdict::Lease(Domain::Process(1))), Decider::Own),
                "the holder, its lease in its context"
            );
            assert_eq!(
                verdict(&parent),
                Decided::new(Err(Ownership), Decider::Parent),
                "the owner inside the transaction: the family's own grant, no suspension"
            );
            assert_eq!(
                verdict(&member(8, &w, &[], 30)).verdict,
                Err(Ownership),
                "a sibling without authority"
            );
            assert_eq!(
                verdict(&owner),
                Decided::new(Err(Coordinate(tl)), Decider::External),
                "an external ordinary execution"
            );
            assert_eq!(
                verdict(&other),
                Decided::new(Err(Coordinate(tl)), Decider::External),
                "another transaction"
            );
        }
        // The grant held for position 2 of an operation: its decider (D.3, "position j").
        let scope = mt_core::ScopeIdx::new(4, 1);
        assert!(w.t.set_grant_position(tl, scope, 2));
        assert_eq!(
            w.t.verdict_at(&parent, w.a.0.tag(), Access::Write, || None)
                .decider,
            Decider::Position { scope, position: 2 }
        );
        // Over `b`: an ordinary read-only grant beside the family's exclusive one is independent.
        let family_b = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.b, 9, 30)], 1)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict(&parent, w.b.0.tag(), Access::Read),
            Err(Ownership)
        );
        w.t.remove_grant(family_b);
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 2)
            .unwrap()[0];
        let family_b = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 10, 30)], 3)
            .unwrap()[0];
        assert_eq!(
            w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None),
            Decided::new(Err(Suspended), Decider::External),
            "an ordinary grant decides first"
        );
        w.t.remove_grant(ordinary);
        // Another transaction's grant beside the family's: the external one decides (D.3).
        let external_b = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 11, 32)], 4)
            .unwrap()[0];
        let decided = w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None);
        assert_eq!(
            decided,
            Decided::new(Err(Coordinate(external_b)), Decider::External)
        );
        w.t.remove_grant(external_b);
        assert_eq!(
            w.t.verdict_at(&parent, w.b.0.tag(), Access::Write, || None),
            Decided::new(Err(Ownership), Decider::Parent),
            "the family's alone"
        );
        assert_eq!(
            w.t.verdict(&parent, w.b.0.tag(), Access::Read),
            Ok(Verdict::Owner),
            "a read-only grant admits every read"
        );
        w.t.remove_grant(family_b);
        w.t.remove_grant(tl);
        assert!(!w.t.grants.has_local());
    }

    #[test]
    fn an_establishment_coordinates_only_when_no_independent_reason_refuses() {
        // ADR-019 F.3 (§4.16.6: "establishment of another borrow"; "It does not require an
        // operation to wait when an independent reason already requires rejection"); ADR-020
        // I.1, I.5, D.3: an ordinary request that only another transaction's grant conflicts with
        // is refused with `local` set — the establishment waits —; a later request's invalid
        // footprint refuses independently first; an ordinary grant's conflict is
        // `BorrowConflict`. A transaction-local request meets another transaction's grant as an
        // internal conflict, and its own transaction's grant as the family's: `OwnershipError`,
        // decided by the grant's position or the parent's. Compatible read-only grants coexist;
        // an ordinary waiter's registration in the footprint's pending count holds back every
        // transaction-local request over it — past the grant's return — and no ordinary one.
        let mut w = world();
        let owner = w.owner.clone();
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        let refused =
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::Exclusive, w.a1, 8)]);
        let refusal = refused.verdict.unwrap_err();
        assert_eq!(refusal.local, Some(LocalConflict::Grant(tl)));
        assert_eq!(refusal.category, ErrorCategory::BorrowConflict);
        assert_eq!(refused.decider, Decider::External);
        let mut stale = request(&w, LeaseKind::ReadOnly, w.b, 9);
        stale.footprint = FootprintId(999);
        let refused = w.t.validate_grants(
            &owner,
            &mut [request(&w, LeaseKind::Exclusive, w.a1, 8), stale],
        );
        let refusal = refused.verdict.unwrap_err();
        assert_eq!(
            (refusal.category, refusal.request, refusal.local),
            (ErrorCategory::InvalidFootprint, 1, None),
            "an independent reason in a later request refuses first"
        );
        assert_eq!(
            refused.decider,
            Decider::External,
            "a registration's validity"
        );
        // Another transaction's transaction-local request: an internal conflict.
        let refusal =
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 31)])
                .verdict
                .unwrap_err();
        assert_eq!(refusal.local, Some(LocalConflict::Grant(tl)));
        // The same transaction's: the family's grant, `OwnershipError` (ADR-020 I.1).
        let refused =
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 30)]);
        assert_eq!(
            (
                refused.verdict.map_err(|r| (r.category, r.local)),
                refused.decider
            ),
            (Err((ErrorCategory::OwnershipError, None)), Decider::Parent)
        );
        let scope = mt_core::ScopeIdx::new(5, 1);
        assert!(w.t.set_grant_position(tl, scope, 0));
        assert_eq!(
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.a, 9, 30)])
                .decider,
            Decider::Position { scope, position: 0 }
        );
        // An ordinary grant's conflict is independent.
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 9)], 1)
            .unwrap()[0];
        let refusal =
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::Exclusive, w.b, 10)])
                .verdict
                .unwrap_err();
        assert_eq!(refusal.local, None, "an ordinary grant conflicts");
        // Read-only grants coexist: a transaction-local read-only grant beside the ordinary one.
        let ro = w
            .install(&owner, vec![local(&w, LeaseKind::ReadOnly, w.b, 11, 32)], 2)
            .unwrap()[0];
        assert!(
            w.t.validate_grants(&owner, &mut [local(&w, LeaseKind::ReadOnly, w.b, 12, 33)])
                .verdict
                .is_ok()
        );
        // An ordinary waiter registers in the footprint's pending count (I.5): another
        // transaction's read-only request is held back, an ordinary one is not.
        let (_, Some(key)) =
            w.t.register_local_wait(ro, Pid(1), PendingWaiter::Ordinary)
                .expect("the grant lives")
        else {
            panic!("a transaction-local grant has a count");
        };
        assert_eq!(key, PendingKey::Footprint(w.b.1));
        let refused = |w: &World| {
            w.t.validate_grants(&owner, &mut [local(w, LeaseKind::ReadOnly, w.b, 12, 33)])
                .verdict
        };
        assert_eq!(
            refused(&w).unwrap_err().local,
            Some(LocalConflict::Pending(key, w.b.1))
        );
        assert!(
            w.t.validate_grants(&owner, &mut [request(&w, LeaseKind::ReadOnly, w.b, 12)])
                .verdict
                .is_ok()
        );
        // The return takes the lease waiter; the count outlives the grant until the waiter's
        // access has its verdict.
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.take_local_waiters(ro).as_slice(), [Pid(1)]);
            assert!(w.t.remove_grant(ro).is_some());
            assert!(w.t.remove_grant(ordinary).is_some());
        }
        assert!(
            w.t.register_local_wait(ro, Pid(1), PendingWaiter::Ordinary)
                .is_none(),
            "no grant, no wait"
        );
        assert_eq!(
            refused(&w).unwrap_err().local,
            Some(LocalConflict::Pending(key, w.b.1))
        );
        let released = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.release_pending_of(Pid(1)).expect("registered")
        };
        assert_eq!(released.key, Some(key));
        assert!(w.t.release_pending_of(Pid(1)).is_none(), "once");
        assert!(refused(&w).is_ok());
    }

    #[test]
    fn the_holder_of_the_token_passes_whoever_began_to_wait_after_it() {
        // §16.8.2, §4.16.6 and ADR-020 I.5. Two transactions have the token, one after the other. 20
        // began to wait between their first attempts, so the first passes it, in any attempt, and it
        // goes before the second, for as long as its access waits on. While a grant keeps it waiting
        // no regrant waits for it, the holder's neither. One that began to wait after the second is
        // passed. An older transaction is passed in neither stage.
        use crate::precedence::{ALONE_AFTER, Answer, FIRST_PAUSE, HOLD_AFTER};
        let mut w = world();
        let owner = w.owner.clone();
        let ids = Arc::clone(&w.t.access_queues.attempts);
        let begins = || ids.draw().expect("ids are left");
        let a = Coverage::Subtree(w.a.0);
        let lent = |w: &World, age: AttemptId| local(w, LeaseKind::ReadOnly, w.a, 7, age.0);
        let waits = |w: &mut World, g, pid, waiter| {
            w.t.register_local_wait(g, Pid(pid), waiter)
                .expect("the grant lives")
                .1
                .expect("a transaction-local grant has a count")
        };
        let returned = |w: &mut World, g| {
            w.t.take_local_waiters(g);
            w.t.remove_grant(g).unwrap();
        };
        let plan = |w: &World, age| {
            w.t.validate_grants(&owner, &mut [lent(w, age)])
                .verdict
                .map_err(|r| r.local)
        };
        let token = Arc::clone(&w.t.precedence);
        let (oldest, first) = (begins(), begins());
        let grants = vec![lent(&w, first), lent(&w, first)];
        let [met, next] = w.install(&owner, grants, 0).unwrap()[..] else {
            panic!("two grants");
        };
        let _its_second_attempt = begins();
        let key = waits(&mut w, met, 20, PendingWaiter::Ordinary);
        returned(&mut w, met);
        let second = begins();
        let goes_first = |w: &World, age| {
            assert_eq!(plan(w, age), Err(Some(LocalConflict::Pending(key, w.a.1))));
            assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Wait(key));
        };
        let is_passed = |w: &World, age| {
            assert_eq!(plan(w, age), Ok(()));
            assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Proceed);
        };
        // At its retry point a transaction that asks for the token next waits by the same rule.
        let waits_for_it = |w: &mut World, age, urgent| {
            let queue = w.t.register_pending_wait(key, w.a.1, Pid(8), age, urgent);
            w.t.leave_pending_wait(key, Pid(8));
            queue.is_some()
        };
        for age in [first, second] {
            goes_first(&w, age);
            assert!(waits_for_it(&mut w, age, false));
        }
        assert!(!waits_for_it(&mut w, first, true));
        assert!(waits_for_it(&mut w, second, true));
        assert_eq!(token.ask(first, Pid(8), HOLD_AFTER), Answer::Holds);
        is_passed(&w, first);
        goes_first(&w, second);
        let _ = token.end(first);
        let _ = token.pay(FIRST_PAUSE);
        assert_eq!(token.ask(second, Pid(9), HOLD_AFTER), Answer::Holds);
        goes_first(&w, first);
        goes_first(&w, second);
        // Woken, it finds the other grant and waits on.
        assert_eq!(waits(&mut w, next, 20, PendingWaiter::Ordinary), key);
        assert_eq!(
            plan(&w, second),
            Err(Some(LocalConflict::Pending(key, w.a.1)))
        );
        assert_eq!(w.t.pending_regrant(&a, second), PendingRegrant::Proceed);
        returned(&mut w, next);
        goes_first(&w, second);
        // Its access performed, it waits with another one.
        w.t.release_pending_of(Pid(20)).unwrap();
        let grants = vec![lent(&w, second), lent(&w, second)];
        let [met, next] = w.install(&owner, grants, 10).unwrap()[..] else {
            panic!("two grants");
        };
        assert_eq!(waits(&mut w, met, 20, PendingWaiter::Ordinary), key);
        returned(&mut w, met);
        is_passed(&w, second);
        goes_first(&w, first);
        let older = PendingWaiter::Transaction { age: oldest };
        assert_eq!(waits(&mut w, next, 21, older), key);
        returned(&mut w, next);
        for (discards, stage) in [(HOLD_AFTER, Answer::Holds), (ALONE_AFTER, Answer::Alone)] {
            assert_eq!(token.ask(second, Pid(9), discards), stage);
            assert_eq!(
                plan(&w, second),
                Err(Some(LocalConflict::Pending(key, w.a.1)))
            );
            assert_eq!(w.t.pending_regrant(&a, second), PendingRegrant::Doom(key));
        }
    }

    #[test]
    fn the_pending_count_holds_back_younger_transactions_in_age_order() {
        // ADR-020 I.5 (D35, question 5): a doomed transaction registers with its age in the
        // pending count of the footprint whose grant it waits for; an establishment over an
        // overlapping footprint by a younger transaction meets it — past the grant's return — and
        // waits for the count (registered among its waiters, behind the registration), while an
        // older transaction's ignores it and the transaction ignores its own. A sequential regrant
        // is doomed by an older registration and waits out an ordinary one. A release wakes the
        // count's waiters, which re-check.
        let mut w = world();
        let owner = w.owner.clone();
        let g = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 50)], 0)
            .unwrap()[0];
        let (_, Some(key)) =
            w.t.register_local_wait(
                g,
                Pid(20),
                PendingWaiter::Transaction {
                    age: mt_core::AttemptId(40),
                },
            )
            .expect("the grant lives")
        else {
            panic!("a transaction-local grant has a count");
        };
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.take_local_waiters(g).as_slice(), [Pid(20)]);
            assert!(w.t.remove_grant(g).is_some());
        }
        let establish = |w: &World, age: u64, at: (SubdivisionId, FootprintId)| {
            w.t.validate_grants(&owner, &mut [local(w, LeaseKind::Exclusive, at, 8, age)])
                .verdict
                .map_err(|r| r.local)
        };
        assert_eq!(
            establish(&w, 45, w.a1),
            Err(Some(LocalConflict::Pending(key, w.a1.1))),
            "a younger transaction over an overlapping footprint"
        );
        assert_eq!(establish(&w, 35, w.a1), Ok(()), "an older one ignores it");
        assert_eq!(establish(&w, 40, w.a), Ok(()), "its own");
        assert_eq!(establish(&w, 45, w.b), Ok(()), "a disjoint footprint");
        // The younger transaction waits for the count, behind the registration; an older one has
        // nothing to wait for.
        let waiting =
            w.t.register_pending_wait(key, w.a1.1, Pid(21), mt_core::AttemptId(45), false)
                .expect("held back");
        assert_eq!(
            w.t.access_dependency(waiting, Pid(21)),
            AccessDependency::Behind(Pid(20))
        );
        assert!(
            w.t.register_pending_wait(key, w.a1.1, Pid(22), mt_core::AttemptId(35), false)
                .is_none()
        );
        // The sequential regrant (WS-F4.1 calls it): doomed by the older registration.
        let a = Coverage::Subtree(w.a.0);
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(45)),
            PendingRegrant::Doom(key)
        );
        assert_eq!(
            w.t.pending_regrant(&a, mt_core::AttemptId(35)),
            PendingRegrant::Proceed
        );
        assert_eq!(
            w.t.pending_regrant(&Coverage::Subtree(w.b.0), mt_core::AttemptId(45)),
            PendingRegrant::Proceed
        );
        // The transaction ends: its registration goes and the count's waiter is woken; the
        // re-check finds nothing holding it back and leaves.
        let released = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.release_pending_of(Pid(20)).expect("registered")
        };
        assert_eq!(released.waiters.as_slice(), [Pid(21)]);
        assert!(
            w.t.register_pending_wait(key, w.a1.1, Pid(21), mt_core::AttemptId(45), false)
                .is_none()
        );
        assert_eq!(establish(&w, 45, w.a1), Ok(()));
        assert_eq!(w.t.access_queues().queue_count(), 0, "the count is freed");
        // An ordinary waiter is waited out by a regrant, whatever the age, once the
        // transaction-local grant it waited for has returned; until then it is passed by.
        let g = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 50)], 1)
            .unwrap()[0];
        let (_, Some(key)) =
            w.t.register_local_wait(g, Pid(23), PendingWaiter::Ordinary)
                .expect("the grant lives")
        else {
            panic!("a transaction-local grant has a count");
        };
        let regrant = |w: &World| w.t.pending_regrant(&a, mt_core::AttemptId(1));
        assert_eq!(regrant(&w), PendingRegrant::Proceed);
        w.t.take_local_waiters(g);
        w.t.remove_grant(g);
        assert_eq!(regrant(&w), PendingRegrant::Wait(key));
        w.t.release_pending_of(Pid(23));
        assert_eq!(regrant(&w), PendingRegrant::Proceed);
    }

    #[test]
    fn a_wait_that_has_ended_keeps_nobody_waiting() {
        // ADR-020 I.5: 20 waited for a grant of transaction 60 and was cancelled. In its cleanup it
        // waits for one that transaction 50 lends in input order. Once that has returned nothing
        // keeps it waiting, though 60's grant still lives: 50's next member waits for it.
        let mut w = world();
        let owner = w.owner.clone();
        let age = mt_core::AttemptId(50);
        let grants = vec![
            local(&w, LeaseKind::Exclusive, w.b, 9, 60),
            local(&w, LeaseKind::Exclusive, w.a, 7, 50),
        ];
        let [foreign, passed] = w.install(&owner, grants, 0).unwrap()[..] else {
            panic!("two grants");
        };
        let ordinary = PendingWaiter::Ordinary;
        w.t.register_local_wait(foreign, Pid(20), ordinary).unwrap();
        w.t.release_pending_of(Pid(20)).unwrap();
        assert!(w.t.release_pending_of(Pid(20)).is_none());
        let (_, Some(key)) = w.t.register_local_wait(passed, Pid(20), ordinary).unwrap() else {
            panic!("a transaction-local grant has a count");
        };
        assert_eq!(w.t.take_local_waiters(passed).as_slice(), [Pid(20)]);
        w.t.remove_grant(passed).unwrap();
        let a = Coverage::Subtree(w.a.0);
        assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Wait(key));
        // Nobody is left in the queue of the grant that stands.
        assert!(w.t.take_local_waiters(foreign).is_empty());
    }

    #[test]
    fn a_regrant_waits_only_for_a_waiter_that_no_local_grant_keeps_waiting() {
        // ADR-020 I.5 with its amendment on whom a regrant waits for (§4.16.6): 20 waits for a
        // grant that transaction 50 lends in input order. It looks again after each return and
        // finds, one after the other, a grant of the same transaction, one of transaction 60 and
        // none: 50's next member does not wait for it, whoever's grant keeps it waiting, and waits
        // when none does. It asks again when 20, woken and thought able to go on, waits on. An
        // older transaction's registration dooms in every case. The installation meets the counts
        // by the same rule, an establishment by I.5's: a registration holds that back all the time.
        let mut w = world();
        let owner = w.owner.clone();
        let age = mt_core::AttemptId(50);
        let a = Coverage::Subtree(w.a.0);
        let lent = |w: &World, holder, attempt| local(w, LeaseKind::ReadOnly, w.a, holder, attempt);
        let returned = |w: &mut World, g| {
            let woken = w.t.take_local_waiters(g);
            w.t.remove_grant(g).unwrap();
            woken.as_slice().to_vec()
        };
        let grants = [lent(&w, 7, 50), lent(&w, 8, 50), lent(&w, 9, 60)];
        let [passed, enclosing, foreign] = w.install(&owner, grants.to_vec(), 0).unwrap()[..]
        else {
            panic!("three grants");
        };
        let wait = |w: &mut World, g| {
            let (_, Some(key)) =
                w.t.register_local_wait(g, Pid(20), PendingWaiter::Ordinary)
                    .expect("the grant lives")
            else {
                panic!("a transaction-local grant has a count");
            };
            key
        };
        let key = wait(&mut w, passed);
        assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Proceed);
        assert_eq!(returned(&mut w, passed), [Pid(20)]);
        // Woken, it has not looked again: the member waits, and is found when 20 waits on.
        assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Wait(key));
        for g in [enclosing, foreign] {
            assert!(w.t.register_regrant_wait(&a, Pid(30), age).is_some());
            assert_eq!(wait(&mut w, g), key);
            assert_eq!(w.t.take_waiters_behind(Pid(20)).as_slice(), [Pid(30)]);
            assert!(w.t.take_waiters_behind(Pid(20)).is_empty());
            assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Proceed);
            assert!(w.t.register_regrant_wait(&a, Pid(30), age).is_none());
            // An establishment waits for it all the same.
            let mut plan = [lent(&w, 10, 50)];
            assert_eq!(
                w.t.validate_grants(&owner, &mut plan)
                    .verdict
                    .map_err(|r| r.local),
                Err(Some(LocalConflict::Pending(key, w.a.1)))
            );
            assert_eq!(returned(&mut w, g), [Pid(20)]);
            assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Wait(key));
        }
        let mut next = lent(&w, 11, 50);
        assert_eq!(
            w.t.install_regrant(&owner, &mut next, lease(90))
                .map_err(|r| r.local),
            Err(Some(LocalConflict::Pending(key, w.a.1)))
        );
        assert!(w.t.grant(lease(90)).is_none());
        // An older transaction, kept waiting by a grant or not, dooms.
        let kept = w
            .install(&owner, vec![lent(&w, 9, 35)], 40)
            .map_err(|r| r.local);
        assert_eq!(kept, Err(Some(LocalConflict::Pending(key, w.a.1))));
        w.t.release_pending_of(Pid(20)).unwrap();
        let kept = w.install(&owner, vec![lent(&w, 9, 60)], 40).unwrap()[0];
        let older = PendingWaiter::Transaction {
            age: mt_core::AttemptId(40),
        };
        w.t.register_local_wait(kept, Pid(21), older).unwrap();
        assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Doom(key));
        returned(&mut w, kept);
        assert_eq!(w.t.pending_regrant(&a, age), PendingRegrant::Doom(key));
        w.t.release_pending_of(Pid(21)).unwrap();
        w.t.install_regrant(&owner, &mut next, lease(90)).unwrap();
        w.t.remove_grant(lease(90)).unwrap();
        assert_eq!(w.t.access_queues().queue_count(), 0);
    }

    #[test]
    fn a_regrant_judges_a_queued_access_by_every_grant_over_its_storage() {
        // As above for a storage, whose waiters queue: two live grants keep 20's write waiting, one
        // of transaction 50 and one of 60, and whichever returns first, 50's next member waits for
        // it only when both have.
        for first in [0, 1] {
            let mut w = world();
            let storage = Oop::small_integer(504).unwrap();
            let manager = w.owner.clone();
            let cells = Coverage::storage_in_test(storage);
            let mut grants = Vec::new();
            for (n, age) in [50, 60].into_iter().enumerate() {
                let mut requests =
                    cells_request(&mut w, storage, LeaseKind::ReadOnly, 7 + n as u64);
                requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(age));
                grants.push(w.install(&manager, requests, n as u32).unwrap()[0]);
            }
            let (queue, ticket) =
                w.t.enqueue_access(
                    SharedCell::in_test(storage, 0),
                    Pid(20),
                    Access::Write,
                    true,
                )
                .unwrap();
            let regrant = |w: &World| w.t.pending_regrant(&cells, mt_core::AttemptId(50));
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(regrant(&w), PendingRegrant::Proceed, "both keep it waiting");
            w.t.remove_grant(grants[first]).unwrap();
            assert_eq!(regrant(&w), PendingRegrant::Proceed, "the other one does");
            w.t.remove_grant(grants[1 - first]).unwrap();
            assert_eq!(
                regrant(&w),
                PendingRegrant::Wait(PendingKey::Storage(storage))
            );
            w.t.leave_access_queue(queue, ticket);
            assert_eq!(regrant(&w), PendingRegrant::Proceed);
        }
    }

    #[test]
    fn every_verdict_answers_its_decider() {
        // ADR-020 D.3, A.3 (slice WS-A10.1): the barrier's slow path, a storage's verdict and a
        // plan's validation answer the authority that decided them: `None` for region 0, `Own`
        // for the context's own authority — admitting (ownership, its own lease) or missing —,
        // `Parent` for a lease an operation's pid block holds, `External` for another
        // execution's grant, a registration's validity and a shared region's openness; a family
        // grant's position or the parent's (the test above).
        let mut w = world();
        let owner = w.owner.clone();
        w.install(&owner, vec![request(&w, LeaseKind::Exclusive, w.a, 5)], 0)
            .unwrap();
        let child = holder(5, &w, &[lease(0)]);
        let stranger = holder(9, &w, &[]);
        assert_eq!(
            w.t.verdict_at(
                &owner,
                mt_core::Tag(mt_core::layout::IMAGE_SHARED_TAG),
                Access::Read,
                || None
            ),
            Decided::new(Ok(Verdict::Owner), Decider::None),
            "region 0"
        );
        assert_eq!(
            w.t.verdict_at(&owner, w.b.0.tag(), Access::Write, || None),
            Decided::new(Ok(Verdict::Owner), Decider::Own),
            "the owner's own subregion"
        );
        assert_eq!(
            w.t.verdict_at(&owner, w.a.0.tag(), Access::Write, || None),
            Decided::new(Err(crate::AccessFault::Suspended), Decider::External),
            "the owner's alias into storage lent to 5"
        );
        assert_eq!(
            w.t.verdict_at(&stranger, w.b.0.tag(), Access::Read, || None),
            Decided::new(Err(crate::AccessFault::Ownership), Decider::Own),
            "authority the stranger lacks"
        );
        assert_eq!(
            w.t.verdict_at(&child, w.a.0.tag(), Access::Read, || None)
                .decider,
            Decider::Own,
            "the holder, admitted by its own lease"
        );
        // A read-only footprint lent to an operation's pid block: the operation's, the parent's.
        let block = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 100)], 1)
            .unwrap()[0];
        assert!(w.t.set_holder_span(block, 4));
        assert_eq!(
            w.t.verdict_at(
                &holder(102, &w, &[block]),
                w.b.0.tag(),
                Access::Read,
                || None
            ),
            Decided::new(Ok(Verdict::Lease(Domain::Process(1))), Decider::Parent)
        );
        w.t.remove_grant(block);
        let mut over_b = [request(&w, LeaseKind::Exclusive, w.b, 6)];
        assert_eq!(
            w.t.validate_grants(&owner, &mut over_b),
            Decided::new(Ok(()), Decider::Own)
        );
        let mut over_a = [request(&w, LeaseKind::Exclusive, w.a, 6)];
        let conflict = w.t.validate_grants(&owner, &mut over_a);
        assert_eq!(
            (conflict.verdict.map_err(|r| r.category), conflict.decider),
            (Err(ErrorCategory::BorrowConflict), Decider::External),
            "a live grant of another holder"
        );
        let refused = w.t.validate_grants(&stranger, &mut over_b);
        assert_eq!(
            (refused.verdict.map_err(|r| r.category), refused.decider),
            (Err(ErrorCategory::OwnershipError), Decider::Own),
            "the issuer's missing authority"
        );
        // A shared region's openness is external authority (a region's state).
        let mut s = shared_world();
        let open =
            s.t.verdict_at(&holder(9, &s, &[]), s.a.0.tag(), Access::Read, || None);
        assert_eq!(
            open,
            Decided::new(Ok(Verdict::Shared { cached: true }), Decider::External)
        );
        let manager = s.owner.clone();
        s.install(&manager, vec![request(&s, LeaseKind::Exclusive, s.a, 7)], 0)
            .unwrap();
        assert_eq!(
            s.t.verdict_at(
                &holder(7, &s, &[lease(0)]),
                s.a.0.tag(),
                Access::Write,
                || None
            ),
            Decided::new(Ok(Verdict::Shared { cached: false }), Decider::Own),
            "the borrower, by its lease"
        );
    }

    #[test]
    fn a_structural_operation_tells_a_transaction_local_lender_apart() {
        // ADR-019 F.3; ADR-018 C.8; ADR-020 I.1 (§4.16.6: "registration, unregistration, or
        // structural modification"): storage another transaction's grant alone lends is
        // `Lent::Local` for the owner's structural operation, which waits; an ordinary lender is
        // `Lent::Ordinary`, a `BorrowConflict`; a lender of the operator's own transaction is
        // `Lent::Family`, `OwnershipError`. A footprint's lenders are classified alike for an
        // unregistration.
        let mut w = world();
        let owner = w.owner.clone();
        let target = Oop::small_integer(77).unwrap();
        assert_eq!(
            w.t.storage_lent_by(w.a.0.tag(), target, 3, Some(&owner)),
            Lent::No
        );
        let tl = w
            .install(&owner, vec![local(&w, LeaseKind::Exclusive, w.a, 7, 30)], 0)
            .unwrap()[0];
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&owner)),
            Lent::Local(tl)
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&holder(7, &w, &[]))),
            Lent::Family(tl),
            "the holder's own"
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&member(1, &w, &[], 30))),
            Lent::Family(tl),
            "the owner inside the grant's transaction"
        );
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, None),
            Lent::Ordinary
        );
        assert!(w.t.storage_is_lent(w.a1.0.tag(), target, 3));
        assert_eq!(w.t.footprint_lent_by(w.a.1, Some(&owner)), Lent::Local(tl));
        assert_eq!(w.t.footprint_lent_by(w.b.1, Some(&owner)), Lent::No);
        let ordinary = w
            .install(&owner, vec![request(&w, LeaseKind::ReadOnly, w.b, 8)], 1)
            .unwrap()[0];
        assert_eq!(w.t.footprint_lent_by(w.b.1, Some(&owner)), Lent::Ordinary);
        assert_eq!(
            w.t.storage_lent_by(w.b.0.tag(), target, 3, Some(&owner)),
            Lent::Ordinary
        );
        w.t.remove_grant(ordinary);
        w.t.remove_grant(tl);
        assert_eq!(
            w.t.storage_lent_by(w.a1.0.tag(), target, 3, Some(&owner)),
            Lent::No
        );
    }

    /// ADR-018's amendment on the members of an ended registration: the loan of an empty range hinders
    /// neither the end of the subregion nor the next registration of its object (§4.13.4), and names the
    /// subdivision until it is returned. So that one stays, though its last member has left: the loan's
    /// return looks for it, and no census may give its tag away meanwhile.
    #[test]
    fn an_ended_subregion_stays_while_the_loan_of_an_empty_range_names_it() {
        let mut w = world();
        let owner = w.owner.clone();
        let (array, hash) = (Oop::small_integer(321).unwrap(), 0x5A);
        let (sub, id) = w.t.register_subregion(1, w.root).unwrap();
        w.t.note_members(sub, 1);
        let empty = w.t.register_range(1, w.region, hash, 8, 5, 0).unwrap();
        let loan = range_request(&w, LeaseKind::Exclusive, empty, (array, hash, 5, 0), sub, 7);
        let lease = w.install(&owner, vec![loan], 0).unwrap()[0];
        w.t.unregister(1, id).unwrap();
        w.t.members_leave(sub.tag(), 1);
        assert_eq!(w.t.subdivision(sub.tag()).unwrap().range_grants, 1);
        w.t.reissue_absent(&|_| u64::MAX);
        w.t.remove_grant(lease).unwrap();
        assert_eq!(w.t.subdivision(sub.tag()).unwrap().range_grants, 0);
    }

    /// §4.13.5: a registration is lent by a grant of a union that contains it in a union of unions, and is
    /// not unregistered before the grant has gone. A union that nobody lends, over the same
    /// registration, lends nothing.
    #[test]
    fn a_registration_is_lent_through_unions_of_unions() {
        for depth in 1..=8 {
            for transactional in [false, true] {
                let mut w = world();
                let owner = w.owner.clone();
                let mut union = w.t.create_union(w.region, &[w.a.1]).unwrap();
                for _ in 1..depth {
                    union = w.t.create_union(w.region, &[union]).unwrap();
                }
                w.t.create_union(w.region, &[union, w.b.1]).unwrap();
                let (at, what) = ((w.a.0, union), format!("{depth} deep, {transactional}"));
                let lent = if transactional {
                    local(&w, LeaseKind::Exclusive, at, 7, 30)
                } else {
                    request(&w, LeaseKind::Exclusive, at, 7)
                };
                let lease = w.install(&owner, vec![lent], 0).unwrap()[0];
                let expected = if transactional {
                    Lent::Local(lease)
                } else {
                    Lent::Ordinary
                };
                let by = |id| w.t.footprint_lent_by(id, Some(&owner));
                assert_eq!((by(w.a.1), by(w.b.1)), (expected, Lent::No), "{what}");
                assert_eq!(
                    w.t.unregister(1, w.a.1),
                    Err(ErrorCategory::BorrowConflict),
                    "{what}"
                );
                assert!(w.t.footprint_is_valid(union), "{what}");
                w.t.remove_grant(lease).unwrap();
                assert_eq!(w.t.unregister(1, w.a.1), Ok(()), "{what}");
                assert!(!w.t.footprint_is_valid(union), "{what}");
            }
        }
    }

    #[test]
    fn a_wait_ends_when_the_grants_of_the_kind_it_waits_for_are_gone() {
        // §4.16.6: "After coordination, the operation is checked against the authority and storage
        // state then applicable. It may succeed, or fail for an independently valid reason."
        // ADR-019 F.3, ADR-020 I.5: 20 and 21 wait to write for a transaction-local read-only
        // grant. An ordinary one is accepted meanwhile, and 22 begins to wait under both. The return
        // of the transaction-local grant ends the wait of 20 and 21, although the ordinary one
        // suspends them now: 20 fails and leaves, which gives the turn to 21; 21 waits on for the
        // ordinary grant, leaves the pending count and has no turn until it returns. The other way
        // round, 21 and 22 get a turn when the ordinary grant is gone and a transaction-local one is
        // left, for which they register in the count.
        let mut w = world();
        let storage = Oop::small_integer(503).unwrap();
        let manager = w.owner.clone();
        let lend = |w: &mut World, age: Option<u64>, to, n| {
            let mut requests = cells_request(w, storage, LeaseKind::ReadOnly, to);
            if let Some(age) = age {
                requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(age));
            }
            w.install(&manager, requests, n).unwrap()[0]
        };
        let turn = |w: &World| {
            w.t.next_access_to_wake(SharedCell::in_test(storage, 0))
                .map(|t| t.pid.0)
        };
        let pending = |w: &World| w.t.access_queues().pending_external(storage);
        let write = Access::Write;
        let local = lend(&mut w, Some(30), 7, 0);
        let (queue, refused) =
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(20), write, true)
                .unwrap();
        let (_, waiting) =
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(21), write, true)
                .unwrap();
        let ordinary = lend(&mut w, None, 8, 1);
        let (_, third) =
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(22), write, false)
                .unwrap();
        assert_eq!(turn(&w), None, "an acceptance ends no wait");
        let zone = mt_core::NoAllocZone::enter();
        w.t.remove_grant(local).unwrap();
        assert_eq!(turn(&w), Some(20), "suspended by the ordinary grant now");
        assert_eq!(w.t.leave_access_queue(queue, refused).next, Some(Pid(21)));
        assert!(pending(&w));
        let released = w.t.set_access_local(queue, waiting, false);
        assert_eq!(released.and_then(|r| r.cleared), Some(storage));
        assert!(!pending(&w), "it keeps no transaction waiting any more");
        assert!(w.t.set_access_local(queue, waiting, false).is_none());
        assert_eq!(turn(&w), None, "both wait for the ordinary grant");
        drop(zone);
        let local = lend(&mut w, Some(31), 7, 2);
        assert_eq!(turn(&w), None);
        w.t.remove_grant(ordinary).unwrap();
        assert_eq!(
            turn(&w),
            Some(21),
            "only the transaction-local grant is left"
        );
        assert!(w.t.set_access_local(queue, waiting, true).is_none());
        assert!(pending(&w));
        assert_eq!(turn(&w), Some(22), "whose wait has ended too");
        assert!(w.t.set_access_local(queue, third, true).is_none());
        assert_eq!(turn(&w), None);
        w.t.remove_grant(local).unwrap();
        assert_eq!(
            turn(&w),
            Some(21),
            "admitted, in the order they began to wait"
        );
        assert!(w.t.waits_its_turn(queue, third) && !w.t.waits_its_turn(queue, waiting));
        assert_eq!(w.t.leave_access_queue(queue, waiting).next, Some(Pid(22)));
        assert_eq!(w.t.leave_access_queue(queue, third).next, None);
        assert_eq!(w.t.access_queues().queue_count(), 0);
    }

    #[test]
    fn a_shared_access_coordinates_with_another_transactions_grant_only() {
        // ADR-019 F.3, I.1 (§4.16.6: "accesses through shared references"); ADR-020 I.1, I.5:
        // over a storage, an access only another transaction's grant refuses is
        // `SharedVerdict::Coordinate` — a reader and a writer under an exclusive one, a writer
        // under a read-only one —; one only its own transaction's grant refuses is
        // `SharedVerdict::Family` (`OwnershipError`); an ordinary grant beside it suspends
        // independently. The diagnostics' dependency of a waiting access goes to the granting
        // attempt's process (I.4). A ticket that waits for a transaction-local grant registers in
        // the storage's pending count, which holds back every transaction-local request over the
        // storage until the ticket leaves.
        let mut w = world();
        let storage = Oop::small_integer(500).unwrap();
        let manager = w.owner.clone();
        let mut requests = cells_request(&mut w, storage, LeaseKind::Exclusive, 7);
        requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(30));
        let tl = w.install(&manager, requests, 0).unwrap()[0];
        let reader = holder(9, &w, &[]);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.shared_verdict(&reader, SharedCell::in_test(storage, 0), op),
                Decided::new(SharedVerdict::Coordinate(tl), Decider::External)
            );
            assert_eq!(
                w.t.shared_access(&reader, SharedCell::in_test(storage, 0), op),
                Err(crate::AccessFault::Suspended),
                "shared_access refuses any suspension, as the retry point asks"
            );
            assert_eq!(
                w.t.shared_verdict(&member(9, &w, &[], 30), SharedCell::in_test(storage, 0), op),
                Decided::new(SharedVerdict::Family(tl), Decider::Parent),
                "a sibling"
            );
            assert_eq!(
                w.t.shared_verdict(
                    &member(7, &w, &[tl], 30),
                    SharedCell::in_test(storage, 0),
                    op
                ),
                Decided::new(SharedVerdict::Admitted, Decider::Own),
                "the holder, its lease in its context"
            );
        }
        assert_eq!(
            w.t.shared_verdict(
                &holder(7, &w, &[]),
                SharedCell::in_test(storage, 0),
                Access::Read
            )
            .verdict,
            SharedVerdict::Family(tl),
            "the grant API's holder without the lease in its context: its family's grant"
        );
        let (queue, ticket) =
            w.t.enqueue_access(SharedCell::in_test(storage, 0), Pid(9), Access::Write, true)
                .unwrap();
        assert!(w.t.access_queues().pending_external(storage));
        assert_eq!(
            w.t.access_dependency(queue, Pid(9)),
            AccessDependency::Holders(vec![Pid(7)])
        );
        assert!(w.t.remove_grant(tl).is_some());
        // While the write waits — registered in the storage's pending count — another
        // transaction's transaction-local request over the storage is held back, however
        // compatible; a transaction waiting for the count is woken when the last local ticket
        // leaves.
        let key = PendingKey::Storage(storage);
        let mut requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 7);
        requests[0].class = GrantClass::TransactionLocal(mt_core::AttemptId(31));
        let footprint = requests[0].footprint;
        assert_eq!(
            w.t.validate_grants(&manager, &mut requests.clone())
                .verdict
                .unwrap_err()
                .local,
            Some(LocalConflict::Pending(key, footprint))
        );
        let waiting =
            w.t.register_pending_wait(key, footprint, Pid(20), mt_core::AttemptId(31), false)
                .expect("held back");
        assert_eq!(
            w.t.access_dependency(waiting, Pid(20)),
            AccessDependency::Behind(Pid(9)),
            "the count's waiter waits behind the external access"
        );
        let left = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.leave_access_queue(queue, ticket)
        };
        let released = left.released.expect("the local ticket's registration");
        assert_eq!(released.cleared, Some(storage));
        assert_eq!(released.waiters.as_slice(), [Pid(20)]);
        assert!(!w.t.access_queues().pending_external(storage));
        assert!(
            w.t.register_pending_wait(key, footprint, Pid(20), mt_core::AttemptId(31), false)
                .is_none(),
            "nothing pends"
        );
        let ro = w.install(&manager, requests, 1).unwrap()[0];
        assert_eq!(
            w.t.shared_verdict(&reader, SharedCell::in_test(storage, 0), Access::Read)
                .verdict,
            SharedVerdict::Admitted
        );
        assert_eq!(
            w.t.shared_verdict(&reader, SharedCell::in_test(storage, 0), Access::Write)
                .verdict,
            SharedVerdict::Coordinate(ro)
        );
        let requests = cells_request(&mut w, storage, LeaseKind::ReadOnly, 8);
        let ordinary = w.install(&manager, requests, 2).unwrap()[0];
        assert_eq!(
            w.t.shared_verdict(&reader, SharedCell::in_test(storage, 0), Access::Write)
                .verdict,
            SharedVerdict::Suspended,
            "an ordinary read-only grant beside it"
        );
        w.t.remove_grant(ordinary);
        w.t.remove_grant(ro);
        assert_eq!(
            w.t.shared_verdict(&reader, SharedCell::in_test(storage, 0), Access::Write)
                .verdict,
            SharedVerdict::Admitted
        );
    }

    /// A shared region of ordinary objects managed by process 1 (ADR-019 J), with subregions `a`
    /// (and `a1` inside it) and `b`, and a footprint of the whole region.
    fn shared_world() -> World {
        let mut t = AuthorityTables::new();
        let region = t.try_create_shared_region(Principal::process(1)).unwrap();
        let root = SubdivisionId(t.root_tag(region).0);
        let a = t.register_subregion(1, root).unwrap();
        let a1 = t.register_subregion(1, a.0).unwrap();
        let b = t.register_subregion(1, root).unwrap();
        let whole = t.whole_region_footprint(1, region).unwrap();
        let owner = AuthorityContext::new(1, RegionId(99), root);
        World {
            t,
            region,
            root,
            whole,
            a,
            a1,
            b,
            owner,
        }
    }

    #[test]
    fn a_shared_region_is_open_and_its_grants_are_decided_per_access() {
        // ADR-019 J.3, J.6 (§4.14.5 "Access", "Management"; §4.15.4–4.15.6): every execution
        // reads and writes a shared region's objects — a verdict the barrier caches in its third
        // set — until a grant covers them; then each access is decided anew: a read-only grant
        // admits every read and suspends every write, the borrower's own included
        // (F-34.3-226); an exclusive grant admits its holder and suspends everyone else, the
        // manager included; a sub-lease suspends its lender there. Every refusal is
        // `AccessSuspended`: the region's openness is everyone's authority (I.1). Only the
        // manager lends.
        let mut w = shared_world();
        let manager = w.owner.clone();
        let stranger = holder(9, &w, &[]);
        let tag = |sub: SubdivisionId| sub.tag();
        for op in [Access::Read, Access::Write] {
            for ctx in [&manager, &stranger] {
                assert_eq!(
                    w.t.verdict(ctx, tag(w.a.0), op),
                    Ok(Verdict::Shared { cached: true })
                );
            }
        }
        assert!(!w.t.owns(1, w.region), "nobody owns a shared region");
        assert!(w.t.manages(1, w.region) && !w.t.manages(9, w.region));
        // Only the manager lends (B.3 step 1).
        let mut by_stranger = vec![request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7)];
        assert_eq!(
            w.t.validate_grants(&stranger, &mut by_stranger)
                .verdict
                .map_err(|r| r.category),
            Err(ErrorCategory::OwnershipError)
        );
        // A read-only borrow of the whole region.
        let r = request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7);
        let leases = w.install(&manager, vec![r], 0).unwrap();
        let child = holder(7, &w, &leases);
        for ctx in [&manager, &stranger, &child] {
            assert_eq!(
                w.t.verdict(ctx, tag(w.b.0), Access::Read),
                Ok(Verdict::Shared { cached: false }),
                "reads proceed, never cached while the grant lives"
            );
            assert_eq!(
                w.t.verdict(ctx, tag(w.b.0), Access::Write),
                Err(crate::AccessFault::Suspended),
                "every write is suspended, the borrower's own included"
            );
        }
        w.t.remove_grant(leases[0]).unwrap();
        assert_eq!(
            w.t.verdict(&stranger, tag(w.b.0), Access::Write),
            Ok(Verdict::Shared { cached: true }),
            "the return restores the openness"
        );
        // An exclusive borrow of `a`, lent on in part (`a1`) by its holder.
        let mut r = request(&w, LeaseKind::Exclusive, w.a, 7);
        r.delegation = Delegation::Partition;
        let leases = w.install(&manager, vec![r], 1).unwrap();
        let lender = holder(7, &w, &leases);
        let sub_lease = w
            .install(&lender, vec![request(&w, LeaseKind::Exclusive, w.a1, 8)], 2)
            .unwrap();
        let borrower = holder(8, &w, &sub_lease);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&lender, tag(w.a.0), op),
                Ok(Verdict::Shared { cached: false })
            );
            assert_eq!(
                w.t.verdict(&lender, tag(w.a1.0), op),
                Err(crate::AccessFault::Suspended),
                "lending a part suspends the lender there (§4.15.2)"
            );
            assert_eq!(
                w.t.verdict(&borrower, tag(w.a1.0), op),
                Ok(Verdict::Shared { cached: false })
            );
            for ctx in [&manager, &stranger] {
                assert_eq!(
                    w.t.verdict(ctx, tag(w.a.0), op),
                    Err(crate::AccessFault::Suspended)
                );
                assert_eq!(
                    w.t.verdict(ctx, tag(w.b.0), op),
                    Ok(Verdict::Shared { cached: true }),
                    "an uncovered subdivision stays open and cached"
                );
            }
        }
        // A transaction-local grant of another attempt over `b`: an otherwise authorized access
        // coordinates (F.3), never an error.
        let local_lease = w
            .install(
                &manager,
                vec![GrantRequest {
                    class: GrantClass::TransactionLocal(mt_core::AttemptId(5)),
                    ..request(&w, LeaseKind::Exclusive, w.b, 3)
                }],
                4,
            )
            .unwrap();
        assert_eq!(
            w.t.verdict(&stranger, tag(w.b.0), Access::Read),
            Err(crate::AccessFault::Coordinate(local_lease[0]))
        );
    }

    /// A deterministic generator for the plan tests (xorshift64*; std only, ADR-007).
    struct Draws(u64);

    impl Draws {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % n
        }
    }

    /// M4's pairwise check: the first request that overlaps an earlier one, one of them lent
    /// exclusively.
    fn pairwise_loop(t: &AuthorityTables, plan: &[GrantRequest]) -> Option<usize> {
        (0..plan.len()).find(|&i| {
            plan[..i]
                .iter()
                .any(|e| clash(e, &plan[i]) && t.coverages_overlap(&e.coverage, &plan[i].coverage))
        })
    }

    #[test]
    fn the_sweep_finds_the_request_the_pairwise_loop_refuses() {
        // ADR-022 J row 4 (§4.16.3, §4.13.4): over random plans of 17 to 64 requests — ranges of
        // two objects that share an identity hash and of a third, zero-length ranges, unions of
        // ranges, subtrees and unions of a range and a subtree, read-only and exclusive — the
        // sweep answers the request M4's loop over every earlier request refuses, or none.
        let w = world();
        let objects = [
            (Oop::small_integer(11).unwrap(), 5),
            (Oop::small_integer(12).unwrap(), 5),
            (Oop::small_integer(13).unwrap(), 6),
        ];
        let subs = [w.root, w.a.0, w.a1.0, w.b.0];
        let range = |d: &mut Draws, at: u64, jitter: u64| {
            let (target, hash) = objects[d.below(3) as usize];
            Coverage::Range {
                target,
                hash,
                first: (at + d.below(jitter)) as u32,
                len: d.below(3) as u32,
                layout: 0,
                sub: subs[d.below(4) as usize],
            }
        };
        let mut draws = Draws(0x0DDB_A115_EED5);
        let (mut refused, mut accepted) = (0, 0);
        for plan_no in 0..600 {
            let n = 17 + draws.below(48) as usize;
            // How far apart and how scattered the ranges are, whether subtrees are drawn at all,
            // and how many requests are read-only: plans refused anywhere, and accepted ones.
            let spread = 1 + draws.below(6);
            let jitter = 1 + draws.below(3);
            let subtrees = draws.below(3) == 0;
            let read_only = draws.below(11);
            let plan: Vec<GrantRequest> = (0..n)
                .map(|i| {
                    let at = i as u64 * spread;
                    let coverage = match draws.below(if subtrees { 50 } else { 47 }) {
                        0..40 => range(&mut draws, at, jitter),
                        40..44 => Coverage::Union(vec![
                            range(&mut draws, at, jitter),
                            range(&mut draws, at, jitter),
                        ]),
                        44..47 => Coverage::Union(vec![]),
                        47 | 48 => Coverage::Subtree(subs[draws.below(4) as usize]),
                        _ => Coverage::Union(vec![
                            range(&mut draws, at, jitter),
                            Coverage::Subtree(subs[draws.below(4) as usize]),
                        ]),
                    };
                    let kind = if draws.below(10) < read_only {
                        LeaseKind::ReadOnly
                    } else {
                        LeaseKind::Exclusive
                    };
                    GrantRequest {
                        coverage,
                        ..request(&w, kind, w.a, 100 + i as u64)
                    }
                })
                .collect();
            let expected = pairwise_loop(&w.t, &plan);
            assert_eq!(
                w.t.first_overlap_swept(&plan, &mut PlanScratch::default()),
                expected,
                "plan {plan_no}: {plan:?}"
            );
            assert_eq!(
                w.t.first_plan_overlap(&plan, &mut PlanScratch::default()),
                expected
            );
            if expected.is_some() {
                refused += 1;
            } else {
                accepted += 1;
            }
        }
        assert!(
            refused > 60 && accepted > 60,
            "both answers drawn: {refused} refused, {accepted} accepted"
        );
    }

    /// Registrations of every kind, each with what it covers: what the plans of large unions are drawn
    /// from. Subregions, some within others, and the whole region; ranges; empty ones; a storage's cells.
    fn pool(w: &mut World) -> [Vec<(FootprintId, Coverage)>; 4] {
        let object = |n: i64| Oop::small_integer(100 + n).unwrap();
        let (mut subregions, mut empty) = (vec![(w.whole, Coverage::Subtree(w.root))], vec![]);
        let mut held = vec![w.root];
        for n in 0..24 {
            let (sub, id) = w.t.register_subregion(1, w.root).unwrap();
            w.t.note_members(sub, u32::from(n < 16));
            if n >= 16 {
                empty.push((id, Coverage::Subtree(sub)));
                continue;
            }
            subregions.push((id, Coverage::Subtree(sub)));
            held.push(sub);
            if n < 6 {
                let (inner, id) = w.t.register_subregion(1, sub).unwrap();
                w.t.note_members(inner, 1);
                subregions.push((id, Coverage::Subtree(inner)));
                held.push(inner);
            }
        }
        let mut ranges = vec![];
        // Two objects share each hash.
        for n in 0..12 {
            let (target, hash) = (object(n), 0x50 + n as u32 / 2);
            let sub = held[n as usize * 3 % held.len()];
            for j in 0..6 {
                for (first, len) in [(5 * j, 1 + j % 3), (5 * j + j % 4, 0)] {
                    let id = w.t.register_range(1, w.region, hash, 40, first, len);
                    let slots = (target, hash, first, len);
                    let id = id.unwrap();
                    let part = range_request(w, LeaseKind::Exclusive, id, slots, sub, 7);
                    let part = (id, part.coverage);
                    if len > 0 { &mut ranges } else { &mut empty }.push(part);
                }
            }
        }
        let mut cells = vec![];
        for n in 0..3 {
            let (storage, manager) = (object(50 + n), Domain::Process(1));
            let hash = 0x90 + n as u32;
            let mut add = |id, cells_of| {
                let coverage = Coverage::SharedCells {
                    storage,
                    hash,
                    cells: cells_of,
                };
                cells.push((id, coverage));
            };
            for (first, len) in (0..12).map(|j| (3 * j, j % 4)) {
                let id = w.t.register_storage_ranges(hash, manager, &[(first, len)]);
                add(id, CellRange::part(first, len));
            }
            let id = w.t.shared_storage_footprint(hash, manager);
            add(id, CellRange::EVERY);
        }
        [subregions, ranges, empty, cells]
    }

    /// A plan of up to `n` requests that name unions of what `pool` has: footprints that do not overlap,
    /// and `more` that may.
    fn plan_of_unions(
        w: &mut World,
        draws: &mut Draws,
        pool: &[(FootprintId, Coverage)],
        (n, more, read_only): (usize, usize, u64),
    ) -> Vec<GrantRequest> {
        let mut named: Vec<Vec<(FootprintId, Coverage)>> = vec![vec![]; n];
        let mut taken: Vec<(FootprintId, Coverage)> = vec![];
        let mut left = pool.to_vec();
        while !left.is_empty() {
            let part = left.swap_remove(draws.below(left.len() as u64) as usize);
            if !(taken.iter()).any(|(_, t)| w.t.coverages_overlap(t, &part.1)) {
                named[draws.below(n as u64) as usize].push(part.clone());
                taken.push(part);
            }
        }
        for _ in 0..more {
            let part = pool[draws.below(pool.len() as u64) as usize].clone();
            named[draws.below(n as u64) as usize].push(part);
        }
        named.retain(|parts| !parts.is_empty());
        (named.into_iter().enumerate())
            .map(|(i, parts)| {
                let (ids, coverage): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
                let region = w.t.footprint(ids[0]).unwrap().region;
                let union = w.t.create_union(region, &ids).unwrap();
                let kind = match draws.below(10) < read_only {
                    true => LeaseKind::ReadOnly,
                    false => LeaseKind::Exclusive,
                };
                GrantRequest {
                    coverage: Coverage::Union(coverage),
                    region: (region == w.region).then_some(region),
                    manager: region != w.region,
                    ..request(w, kind, (w.root, union), 100 + i as u64)
                }
            })
            .collect()
    }

    #[test]
    fn a_small_plan_of_large_unions_is_refused_where_the_pairwise_loop_refuses_it() {
        // §4.16.3, §4.13.4: over random plans of up to 16 requests that name unions of subregions, some
        // of them within others, of ranges, of empty registrations, of all three and of a storage's
        // cells, read-only and exclusive, the sweep answers the request that the loop over every
        // earlier request refuses, or none, and the validation refuses that one. In the room that the
        // reservation has made the sweep allocates nothing.
        const PLANS: usize = 200;
        let mut w = world();
        let owner = w.owner.clone();
        let [subregions, ranges, empty, cells] = pool(&mut w);
        let mixed = [&subregions[..], &ranges, &empty].concat();
        let kinds = [&subregions, &ranges, &empty, &mixed, &cells];
        let mut draws = Draws(0x0B0A_2D27);
        for (kind, pool) in kinds.into_iter().enumerate() {
            let (mut refused, mut accepted, mut swept) = ([0; 16], 0, 0);
            for plan_no in 0..PLANS {
                let n = 2 + draws.below(15) as usize;
                let shape = (n, draws.below(4) as usize, draws.below(11));
                let mut plan = plan_of_unions(&mut w, &mut draws, pool, shape);
                let expected = w.t.first_overlap_pairwise(&plan);
                w.t.reserve_grants(&plan);
                let mut scratch = std::mem::take(&mut w.t.grants.scratch);
                let found = {
                    let _zone = mt_core::NoAllocZone::enter();
                    w.t.first_overlap_swept(&plan, &mut scratch)
                };
                w.t.grants.scratch = scratch;
                assert_eq!(found, expected, "kind {kind}, plan {plan_no}: {plan:?}");
                swept += usize::from(!few_parts(&plan));
                let verdict = w.t.validate_grants(&owner, &mut plan).verdict;
                let refusal = verdict.map_err(|r| (r.category, r.request));
                let same = expected.map_or(Ok(()), |i| Err((ErrorCategory::InvalidFootprint, i)));
                assert_eq!(refusal, same, "kind {kind}, plan {plan_no}: {plan:?}");
                match expected {
                    Some(i) => refused[i] += 1,
                    None => accepted += 1,
                }
            }
            let positions = refused.iter().filter(|&&n| n > 0).count();
            assert!(
                accepted > PLANS / 8 && positions > 8 && swept > PLANS / 2,
                "kind {kind}: {accepted} accepted, refused at {refused:?}, {swept} swept"
            );
        }
    }

    #[test]
    fn two_large_unions_are_checked_without_a_look_at_every_pair() {
        // §4.16.3: a plan of two requests may name as many footprints as a program has registered, and
        // the tables stay locked while it is checked. What is counted is every look at a part; a
        // comparison of each with each would take a million.
        const COUNT: u32 = 1_000;
        let mut w = world();
        let (array, hash) = (Oop::small_integer(321).unwrap(), 0x5A);
        type Part<'a> = &'a dyn Fn(&mut World, u32) -> (FootprintId, Coverage);
        let range = |w: &mut World, first, len| {
            let id = w.t.register_range(1, w.region, hash, 1 << 20, first, len);
            let (id, slots) = (id.unwrap(), (array, hash, first, len));
            let part = range_request(w, LeaseKind::Exclusive, id, slots, w.a.0, 7);
            (id, part.coverage)
        };
        let kinds: [Part; 3] = [
            &|w, j| range(w, 4 * j, 0),
            &|w, j| range(w, 4 * j, 3),
            &|w, _| {
                let (sub, id) = w.t.register_subregion(1, w.root).unwrap();
                w.t.note_members(sub, 1);
                (id, Coverage::Subtree(sub))
            },
        ];
        for (kind, part) in kinds.into_iter().enumerate() {
            let plan = [0, 1].map(|n| {
                let parts = (n * COUNT..(n + 1) * COUNT).map(|j| part(&mut w, j));
                let (ids, coverage): (Vec<_>, Vec<_>) = parts.unzip();
                let union = w.t.create_union(w.region, &ids).unwrap();
                GrantRequest {
                    coverage: Coverage::Union(coverage),
                    ..request(&w, LeaseKind::Exclusive, (w.root, union), 7 + u64::from(n))
                }
            });
            LOOKED.set(0);
            let found = (w.t).first_plan_overlap(&plan, &mut PlanScratch::default());
            assert_eq!(found, None, "kind {kind}");
            let looks = LOOKED.get();
            assert!(looks < 20 * COUNT as usize, "kind {kind}: {looks} looks");
            // §4.15.2: and whoever holds them all lends them on.
            let (ids, coverage) = (
                plan.clone().map(|r| r.footprint),
                plan.clone().map(|r| r.coverage),
            );
            let lent = GrantRequest {
                delegation: Delegation::Partition,
                footprint: w.t.create_union(w.region, &ids).unwrap(),
                coverage: Coverage::Union(coverage.to_vec()),
                holder: Pid(50),
                ..plan[0].clone()
            };
            let loan = lease(kind as u32);
            w.t.reserve_grants(std::slice::from_ref(&lent));
            (w.t.install_grants(&w.owner, &mut [lent], &[loan])).unwrap();
            let fifty = holder(50, &w, &[loan]);
            let mut plan = plan;
            LOOKED.set(0);
            assert_eq!(w.t.validate_grants(&fifty, &mut plan).verdict, Ok(()));
            let looks = LOOKED.get();
            assert_eq!(plan.map(|r| r.parent), [Some(loan); 2], "kind {kind}");
            w.t.remove_grant(loan).unwrap();
            assert!(looks < 40 * COUNT as usize, "kind {kind}: {looks} looks");
        }
    }

    #[test]
    fn a_large_request_beside_another_loan_is_compared_without_a_look_at_every_pair() {
        // §4.16.3, §4.11.3: another loan of the region may name as many subregions or ranges as the
        // request does. A comparison of each with each would take a million looks.
        const COUNT: u32 = 1_000;
        for (lent, asked) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut w = world();
            let owner = w.owner.clone();
            let mut union = |ranges: bool, holder: u64| {
                let array = Oop::small_integer(holder as i64).unwrap();
                let parts = (0..COUNT).map(|j| match ranges {
                    true => {
                        let id = w.t.register_range(1, w.region, 0x5A, 1 << 20, 2 * j, 1);
                        let (id, slots) = (id.unwrap(), (array, 0x5A, 2 * j, 1));
                        let part = range_request(&w, LeaseKind::Exclusive, id, slots, w.a.0, 7);
                        (id, part.coverage)
                    }
                    false => {
                        let (sub, id) = w.t.register_subregion(1, w.root).unwrap();
                        w.t.note_members(sub, 1);
                        (id, Coverage::Subtree(sub))
                    }
                });
                let (ids, coverage): (Vec<_>, Vec<_>) = parts.unzip();
                let union = w.t.create_union(w.region, &ids).unwrap();
                GrantRequest {
                    coverage: Coverage::Union(coverage),
                    ..request(&w, LeaseKind::Exclusive, (w.root, union), holder)
                }
            };
            let (first, second) = (union(lent, 7), union(asked, 8));
            let again = GrantRequest {
                holder: Pid(9),
                ..first.clone()
            };
            w.t.reserve_grants(std::slice::from_ref(&first));
            (w.t.install_grants(&owner, &mut [first], &[lease(0)])).unwrap();
            LOOKED.set(0);
            assert_eq!(w.t.validate_grants(&owner, &mut [second]).verdict, Ok(()));
            let looks = LOOKED.get();
            assert!(
                looks < 40 * COUNT as usize,
                "{lent} beside {asked}: {looks} looks"
            );
            // What does overlap is refused: the same footprint for somebody else.
            let refused = w.t.validate_grants(&owner, &mut [again]).verdict;
            assert_eq!(
                refused.map_err(|r| r.category),
                Err(ErrorCategory::BorrowConflict)
            );
        }
    }

    #[test]
    fn a_holder_of_many_ranges_reaches_the_slots_that_one_of_them_contains() {
        // §4.15.4, §4.15.5; B.4 step 4: two unions of ranges of the same two objects, with one identity
        // hash, are read by two holders beside each other. For random accesses to one slot and to several,
        // to named slots and to none, the index says of each loan what a walk through its parts says, and
        // looks at a few parts. The verdict on the access and its decider say the same and cost no more.
        let mut w = world();
        let owner = w.owner.clone();
        let objects = [70, 71].map(|n| Oop::small_integer(n).unwrap());
        let mut draws = Draws(0x4E1D);
        let mut loans = vec![];
        for (n, count) in [(0, 40), (1, 1_000)] {
            let parts = (0..count).map(|j| {
                let (target, first) = (objects[j % 2], 4 * (j / 2) as u32);
                let len = draws.below(5) as u32;
                Coverage::Range {
                    target,
                    hash: 0x44,
                    first,
                    len,
                    layout: 0,
                    sub: w.a.0,
                }
            });
            let coverage = Coverage::Union(parts.collect());
            loans.push(GrantRequest {
                coverage,
                ..request(&w, LeaseKind::ReadOnly, (w.root, w.whole), 7 + n)
            });
        }
        let leases = [lease(0), lease(1)];
        w.t.reserve_grants(&loans);
        (w.t.install_grants(&owner, &mut loans, &leases)).unwrap();
        let holders = [0, 1].map(|n| holder(7 + n, &w, &leases[n as usize..][..1]));
        let (mut held, mut looks) = (0, 0);
        for _ in 0..20_000 {
            let probe = SlotProbe {
                target: objects[draws.below(2) as usize],
                hash: 0x44,
                first: draws.below(100) as u32,
                len: draws.below(4) as u32,
                named: draws.below(20) == 0,
            };
            for (lease, holder) in leases.into_iter().zip(&holders) {
                let grant = w.t.grants.get(lease).unwrap();
                let walked = range_contains(&grant.coverage, &probe);
                assert_eq!(w.t.lends_every_slot(grant, &probe), walked, "{probe:?}");
                LOOKED.set(0);
                let verdict = (w.t).verdict_at(holder, w.a.0.tag(), Access::Read, || Some(probe));
                if walked {
                    let mine = Verdict::RangeChecked(Some(Domain::Process(1)));
                    assert_eq!(verdict, Decided::new(Ok(mine), Decider::Own));
                    looks = looks.max(LOOKED.get());
                    held += 1;
                }
                assert_eq!(verdict.verdict.is_ok(), walked, "{probe:?}");
            }
        }
        assert!(held > 5_000 && looks < 20, "{held} held, {looks} looks");
    }

    #[test]
    fn the_live_grants_that_a_large_request_meets_are_those_of_a_comparison_with_each() {
        // §4.13.4, §4.16.3: over random live loans and random requests, unions of subregions, some of
        // them within others, of ranges, of empty registrations and of all three, the lookup visits the
        // grants that a comparison of every part with every part finds, in their order. In the room that
        // the reservation has made it allocates nothing.
        let mut w = world();
        let owner = w.owner.clone();
        let [subregions, ranges, empty, _] = pool(&mut w);
        let mixed = [&subregions[..], &ranges, &empty].concat();
        let mut draws = Draws(0x11FE_10A4);
        let mut next = 0;
        for (kind, pool) in [&subregions, &ranges, &mixed].into_iter().enumerate() {
            let (mut met, mut missed) = (0, 0);
            for _ in 0..150 {
                let drawn = |w: &World, draws: &mut Draws, most: u64| {
                    let parts = (0..1 + draws.below(most))
                        .map(|_| pool[draws.below(pool.len() as u64) as usize].clone());
                    let (ids, coverage): (Vec<_>, Vec<_>) = parts.unzip();
                    GrantRequest {
                        coverage: Coverage::Union(coverage),
                        ..request(w, LeaseKind::ReadOnly, (w.root, ids[0]), 50)
                    }
                };
                // The last one is a loan of ranges with one subregion in it, which is in the region's list.
                let mut loans: Vec<GrantRequest> =
                    (0..5).map(|_| drawn(&w, &mut draws, 3)).collect();
                if let Coverage::Union(parts) = &mut loans[4].coverage {
                    parts.retain(|part| matches!(part, Coverage::Range { .. }));
                    parts.push(
                        subregions[draws.below(subregions.len() as u64) as usize]
                            .1
                            .clone(),
                    );
                    parts.push(ranges[draws.below(ranges.len() as u64) as usize].1.clone());
                }
                let leases: Vec<LeaseIdx> = (next..next + 5).map(lease).collect();
                next += 5;
                w.t.reserve_grants(&loans);
                (w.t.install_grants(&owner, &mut loans, &leases)).unwrap();
                for _ in 0..8 {
                    let mut request = drawn(&w, &mut draws, 40);
                    // Ranges that adjoin those of a loan, or share a few slots with them.
                    if let Coverage::Union(parts) = &mut request.coverage {
                        for part in parts {
                            if let Coverage::Range { first, .. } = part {
                                *first += draws.below(5) as u32;
                            }
                        }
                    }
                    w.t.reserve_grants(std::slice::from_ref(&request));
                    let asked = &mut std::mem::take(&mut w.t.grants.scratch.asked);
                    // For a few parts the reservation makes no room.
                    if few_parts(std::slice::from_ref(&request)) {
                        asked.reserve(PAIRWISE_DIRECT, 3 * PAIRWISE_DIRECT);
                    }
                    {
                        let _zone = mt_core::NoAllocZone::enter();
                        asked.fill_asked(&w.t, &request.coverage);
                    }
                    let visited = |asked: Option<&SortedParts>| {
                        let mut visited = vec![];
                        let covered = (request.region, &request.coverage, asked);
                        let _ = w.t.visit_overlapping_live(covered, &|_| true, &mut |g| {
                            visited.push(g.lease);
                            ControlFlow::<()>::Continue(())
                        });
                        visited
                    };
                    let expected = visited(None);
                    assert_eq!(
                        visited(Some(asked)),
                        expected,
                        "kind {kind}: {request:?} beside {loans:?}"
                    );
                    met += expected.len();
                    let meets = |l: &&LeaseIdx| expected.contains(l);
                    missed += leases.iter().filter(|l| !meets(l)).count();
                }
                for &lease in &leases {
                    w.t.remove_grant(lease).unwrap();
                }
            }
            assert!(
                met > 800 && missed > 800,
                "kind {kind}: {met} met, {missed} not"
            );
        }
    }

    #[test]
    fn what_a_holder_of_many_parts_may_lend_on_is_found_as_by_a_comparison_with_each() {
        // §4.15.2: over random loans of one holder, one of them returned, and random requests for parts
        // of them, narrower ranges, other footprints and ended ones, the loan that the lookup finds is
        // the one that the comparison of every part with every part finds, or both find none. In the
        // room that the reservation has made the lookup allocates nothing.
        const LOANS: usize = 120;
        let mut w = world();
        let owner = w.owner.clone();
        let [subregions, ranges, empty, cells] = pool(&mut w);
        let mixed = [&subregions[..], &ranges, &empty].concat();
        let mut draws = Draws(0x4152_5F0E);
        let mut next = 0;
        for (kind, pool) in [&mixed, &ranges, &cells].into_iter().enumerate() {
            let (mut found, mut refused) = ([0; 4], 0);
            for _ in 0..LOANS {
                let loans: Vec<GrantRequest> = (0..2 + draws.below(3))
                    .map(|_| {
                        let parts: Vec<(FootprintId, Coverage)> = (0..1 + draws.below(12))
                            .map(|_| pool[draws.below(pool.len() as u64) as usize].clone())
                            .collect();
                        let (ids, coverage): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
                        let region = w.t.footprint(ids[0]).unwrap().region;
                        GrantRequest {
                            delegation: Delegation::Partition,
                            coverage: Coverage::Union(coverage),
                            region: (region == w.region).then_some(region),
                            manager: region != w.region,
                            ..request(&w, LeaseKind::ReadOnly, (w.root, ids[0]), 50)
                        }
                    })
                    .collect();
                let leases: Vec<LeaseIdx> =
                    (0..loans.len() as u32).map(|i| lease(next + i)).collect();
                next += loans.len() as u32;
                w.t.reserve_grants(&loans);
                (w.t.install_grants(&owner, &mut loans.clone(), &leases)).unwrap();
                let returned = draws.below(2 * leases.len() as u64) as usize;
                if returned < leases.len() {
                    w.t.remove_grant(leases[returned]).unwrap();
                }
                let fifty = holder(50, &w, &leases);
                for _ in 0..12 {
                    // Mostly parts of one loan, so that some requests lie within it.
                    let within = &loans[draws.below(loans.len() as u64) as usize];
                    let Coverage::Union(parts) = &within.coverage else {
                        unreachable!()
                    };
                    let mut asked: Vec<Coverage> = (0..1 + draws.below(5))
                        .map(|_| match draws.below(12) {
                            0 => pool[draws.below(pool.len() as u64) as usize].1.clone(),
                            1 => Coverage::ENDED,
                            _ => {
                                let mut part =
                                    parts[draws.below(parts.len() as u64) as usize].clone();
                                let cut = draws.below(3) as u32;
                                if let Coverage::Range { first, len, .. }
                                | Coverage::SharedCells {
                                    cells: CellRange { first, len, .. },
                                    ..
                                } = &mut part
                                    && cut <= *len
                                {
                                    (*first, *len) = (*first + cut, *len - cut);
                                }
                                part
                            }
                        })
                        .collect();
                    if draws.below(2) == 0 {
                        let inner = asked.split_off(asked.len() / 2);
                        asked.push(Coverage::Union(inner));
                    }
                    let request = GrantRequest {
                        coverage: Coverage::Union(asked),
                        manager: false,
                        ..within.clone()
                    };
                    let compared =
                        w.t.issuer_authority(&fifty, Principal::of(&fifty), &request, 0, None);
                    // As for a plan with many parts, though this one has few.
                    w.t.reserve_held_parts(&fifty);
                    let mut scratch = std::mem::take(&mut w.t.grants.scratch);
                    let looked_up = {
                        let _zone = mt_core::NoAllocZone::enter();
                        let held = Some(&mut scratch.held_parts);
                        w.t.issuer_authority(&fifty, Principal::of(&fifty), &request, 0, held)
                    };
                    w.t.grants.scratch = scratch;
                    assert_eq!(looked_up, compared, "kind {kind}: {request:?} of {loans:?}");
                    match compared {
                        Ok(parent) => {
                            let place = leases.iter().position(|&l| Some(l) == parent);
                            found[place.unwrap()] += 1;
                        }
                        Err(_) => refused += 1,
                    }
                }
                for &lease in &leases {
                    w.t.remove_grant(lease);
                }
            }
            assert!(
                refused > 200 && found.iter().all(|&n| n > 20),
                "kind {kind}: {refused} refused, found at {found:?}"
            );
        }
    }

    #[test]
    fn a_large_plan_is_refused_where_the_pairwise_loop_refuses_it() {
        // §4.16.3 through `validate_grants` (B.3 step 1) for plans above the direct check's
        // length (ADR-022 J row 4): 40 disjoint ranges of one object pass; a range that meets an
        // earlier one is refused at its own position; a subtree over the ranges' subdivision is
        // refused at its position, once an earlier range lies inside it; read-only overlaps pass.
        let mut w = world();
        let owner = w.owner.clone();
        let (array, hash) = (Oop::small_integer(321).unwrap(), 0x5A);
        let footprints: Vec<FootprintId> = (0..40)
            .map(|j| w.t.register_range(1, w.region, hash, 80, 2 * j, 1).unwrap())
            .collect();
        let ranges = |kind| -> Vec<GrantRequest> {
            footprints
                .iter()
                .enumerate()
                .map(|(j, &f)| {
                    range_request(
                        &w,
                        kind,
                        f,
                        (array, hash, 2 * j as u32, 1),
                        w.a1.0,
                        100 + j as u64,
                    )
                })
                .collect()
        };
        let refusal = |w: &World, mut plan: Vec<GrantRequest>| {
            w.t.validate_grants(&owner, &mut plan)
                .verdict
                .map_err(|r| (r.category, r.request))
        };
        assert_eq!(refusal(&w, ranges(LeaseKind::Exclusive)), Ok(()));
        let mut meeting = ranges(LeaseKind::Exclusive);
        meeting[33].coverage = Coverage::Range {
            target: array,
            hash,
            first: 10,
            len: 1,
            layout: 0,
            sub: w.a1.0,
        };
        assert_eq!(
            refusal(&w, meeting),
            Err((ErrorCategory::InvalidFootprint, 33)),
            "slot 10 is request 5's"
        );
        let mut beside = ranges(LeaseKind::Exclusive);
        beside[20] = request(&w, LeaseKind::ReadOnly, w.a, 99);
        assert_eq!(
            refusal(&w, beside),
            Err((ErrorCategory::InvalidFootprint, 20)),
            "the subregion contains the earlier ranges' subdivision"
        );
        let mut readers = ranges(LeaseKind::ReadOnly);
        readers[20] = request(&w, LeaseKind::ReadOnly, w.a, 99);
        assert_eq!(refusal(&w, readers), Ok(()), "read-only footprints coexist");
    }

    #[test]
    fn a_family_of_range_grants_is_decided_over_its_own_slots() {
        // ADR-022 J row 4 (`family_costs`' `parks` shape; ADR-020 I.1, D.3; §20.13, §4.16.6): a
        // shared region's Array whose slots 1..=k are lent one to each member of one
        // transaction's operation, transaction-local exclusive grants held for the positions.
        // The plan is validated and accepted allocation-free (above the direct check's length),
        // no range enters the region's list, and every verdict is the walk's: a member's own slot
        // admitted by its lease, its neighbours' slots `OwnershipError` decided by their
        // positions, an external execution coordinating with the slot's grant, an unlent slot
        // open to everyone. The returns, allocation-free, leave nothing behind.
        let mut w = shared_world();
        let manager = w.owner.clone();
        let (array, hash) = (Oop::small_integer(4_242).unwrap(), 0x77);
        let k = 2_000u32;
        let age = 30;
        let footprints: Vec<FootprintId> = (0..k)
            .map(|j| {
                w.t.register_range(1, w.region, hash, k + 1, j + 1, 1)
                    .unwrap()
            })
            .collect();
        let pid = |j: u32| 1_000 + u64::from(j);
        let plan: Vec<GrantRequest> = (0..k)
            .map(|j| GrantRequest {
                class: GrantClass::TransactionLocal(mt_core::AttemptId(age)),
                ..range_request(
                    &w,
                    LeaseKind::Exclusive,
                    footprints[j as usize],
                    (array, hash, j + 1, 1),
                    w.root,
                    pid(j),
                )
            })
            .collect();
        let mut parent = manager.clone();
        parent.enter_transaction(mt_core::AttemptId(age));
        assert_eq!(
            w.t.validate_grants(&parent, &mut plan.clone()).verdict,
            Ok(())
        );
        let leases = w.install(&parent, plan, 0).unwrap();
        let scope = mt_core::ScopeIdx::new(7, 1);
        for (j, &l) in leases.iter().enumerate() {
            assert!(w.t.set_grant_position(l, scope, j as u32));
        }
        assert!(w.t.grants.subtrees_of(w.region).is_empty());
        assert_eq!(w.t.grants.ranged_in(w.region), k);
        assert!(w.t.region_has_grants(w.region));
        assert_eq!(w.t.grants_of_region(w.region).len(), k as usize);
        let tag = w.root.tag();
        let at = |ctx: &AuthorityContext, slot: u32, op| {
            w.t.verdict_at(ctx, tag, op, || Some(probe(array, hash, slot, 1)))
        };
        use crate::AccessFault::{Coordinate, Ownership};
        for j in [0, 1, k / 2, k - 2, k - 1] {
            let me = member(pid(j), &w, &[leases[j as usize]], age);
            for op in [Access::Read, Access::Write] {
                assert_eq!(
                    at(&me, j + 1, op),
                    Decided::new(Ok(Verdict::Shared { cached: false }), Decider::Own),
                    "member {j}'s own slot"
                );
                if j > 0 {
                    assert_eq!(
                        at(&me, j, op),
                        Decided::new(
                            Err(Ownership),
                            Decider::Position {
                                scope,
                                position: j - 1
                            }
                        ),
                        "member {j}'s predecessor's slot"
                    );
                }
                if j + 1 < k {
                    assert_eq!(
                        at(&me, j + 2, op),
                        Decided::new(
                            Err(Ownership),
                            Decider::Position {
                                scope,
                                position: j + 1
                            }
                        ),
                        "member {j}'s successor's slot"
                    );
                }
            }
        }
        let external = holder(9, &w, &[]);
        for slot in [1, k / 3, k] {
            assert_eq!(
                at(&external, slot, Access::Write),
                Decided::new(
                    Err(Coordinate(leases[slot as usize - 1])),
                    Decider::External
                ),
                "an external execution waits for the slot's grant"
            );
            assert_eq!(
                at(&parent, slot, Access::Read).verdict,
                Err(Ownership),
                "the parent inside the transaction"
            );
        }
        assert_eq!(
            at(&external, 0, Access::Write),
            Decided::new(Ok(Verdict::Shared { cached: false }), Decider::External),
            "an unlent slot: open, decided per access while ranges are lent"
        );
        let whole = w.t.verdict_at(&external, tag, Access::Read, || {
            Some(probe(array, hash, 0, k + 1))
        });
        assert_eq!(
            whole.verdict,
            Err(Coordinate(leases[0])),
            "the first slot's grant"
        );
        assert_eq!(
            w.t.storage_lent_by(tag, array, hash, Some(&external)),
            Lent::Local(leases[0])
        );
        assert_eq!(
            w.t.storage_lent_by(tag, array, hash, Some(&parent)),
            Lent::Family(leases[0])
        );
        assert_eq!(w.t.storage_lent_by(tag, array, hash, None), Lent::Ordinary);
        assert!(w.t.footprint_is_lent(footprints[7]));
        // Each member's list holds its one grant, not the plan's length (ADR-022 J row 4).
        assert!(
            (0..k).all(|j| w.t.grants.by_holder[&pid(j)].capacity() < 16),
            "every holder's list reserved by its own grants"
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            for &l in &leases {
                assert!(w.t.remove_grant(l).is_some());
            }
        }
        assert!(!w.t.region_has_grants(w.region));
        assert!(
            w.t.grants.by_holder.is_empty(),
            "no holder's list outlives its grants"
        );
        assert!(!w.t.footprint_is_lent(footprints[7]));
        assert_eq!(w.t.storage_lent_by(tag, array, hash, None), Lent::No);
        assert_eq!(w.t.subdivision(tag).unwrap().range_grants, 0);
        assert_eq!(
            w.t.verdict(&external, tag, Access::Write),
            Ok(Verdict::Shared { cached: true }),
            "back on the cached path"
        );
    }

    #[test]
    fn a_union_of_a_subtree_and_a_range_is_listed_and_indexed() {
        // ADR-022 J row 4: a grant whose coverage mixes a subtree and a range stays in its
        // region's list, its range part in the index too; every verdict over either part is the
        // walk's, and the return removes it from both.
        let mut w = world();
        let owner = w.owner.clone();
        let (array, hash) = (Oop::small_integer(55).unwrap(), 0xE1);
        let range = w.t.register_range(1, w.region, hash, 6, 2, 2).unwrap();
        let union = w.t.create_union(w.region, &[w.b.1, range]).unwrap();
        let r = GrantRequest {
            footprint: union,
            coverage: Coverage::Union(vec![
                Coverage::Subtree(w.b.0),
                Coverage::Range {
                    target: array,
                    hash,
                    first: 2,
                    len: 2,
                    layout: 0,
                    sub: w.root,
                },
            ]),
            ..request(&w, LeaseKind::Exclusive, w.b, 7)
        };
        // Not under the allocation guard: the acceptance clones a union's coverage into its
        // grant (WS-A6's install, unchanged here).
        let leases = vec![lease(0)];
        let mut requests = vec![r];
        w.t.reserve_grants(&requests);
        w.t.install_grants(&owner, &mut requests, &leases).unwrap();
        let child = holder(7, &w, &leases);
        assert_eq!(w.t.grants.subtrees_of(w.region), leases.as_slice());
        assert_eq!(w.t.grants.ranged_in(w.region), 0);
        let tag = w.root.tag();
        let at = |ctx: &AuthorityContext, p: SlotProbe| {
            w.t.verdict_at(ctx, tag, Access::Write, || Some(p)).verdict
        };
        assert_eq!(
            at(&w.owner, probe(array, hash, 3, 1)),
            Err(crate::AccessFault::Suspended)
        );
        assert_eq!(
            at(&w.owner, probe(array, hash, 0, 2)),
            Ok(Verdict::RangeChecked(None))
        );
        assert_eq!(
            at(&child, probe(array, hash, 2, 2)),
            Ok(Verdict::RangeChecked(Some(Domain::Process(1))))
        );
        assert_eq!(
            w.t.verdict(&w.owner, w.b.0.tag(), Access::Read),
            Err(crate::AccessFault::Suspended)
        );
        assert_eq!(
            w.t.verdict(&child, w.b.0.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(w.t.storage_lent_by(tag, array, hash, None), Lent::Ordinary);
        assert!(w.t.footprint_is_lent(range) && w.t.footprint_is_lent(w.b.1));
        assert_eq!(w.t.grants_of_region(w.region).len(), 1);
        let mut over_slot = [range_request(
            &w,
            LeaseKind::ReadOnly,
            range,
            (array, hash, 3, 1),
            w.root,
            8,
        )];
        assert_eq!(
            w.t.validate_grants(&owner, &mut over_slot)
                .verdict
                .map_err(|r| r.category),
            Err(ErrorCategory::BorrowConflict)
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert!(w.t.remove_grant(leases[0]).is_some());
        }
        assert!(!w.t.region_has_grants(w.region));
        assert_eq!(w.t.storage_lent_by(tag, array, hash, None), Lent::No);
        assert_eq!(
            w.t.verdict(&w.owner, tag, Access::Write),
            Ok(Verdict::Owner)
        );
    }

    #[test]
    fn objects_sharing_an_identity_hash_keep_their_own_range_grants() {
        // B.2's identity confirmation through the index (ADR-022 J row 4): the same slots of two
        // objects of one identity hash lent to two holders — each holder reaches its own object's
        // slots only, the owner neither object's lent slots, and an establishment over a third
        // object of that hash meets neither grant.
        let mut w = world();
        let owner = w.owner.clone();
        let hash = 0x3C;
        let (a, b, c) = (
            Oop::small_integer(301).unwrap(),
            Oop::small_integer(302).unwrap(),
            Oop::small_integer(303).unwrap(),
        );
        let fa = w.t.register_range(1, w.region, hash, 4, 0, 2).unwrap();
        let fb = w.t.register_range(1, w.region, hash, 4, 0, 2).unwrap();
        let fc = w.t.register_range(1, w.region, hash, 4, 0, 2).unwrap();
        let leases = w
            .install(
                &owner,
                vec![
                    range_request(&w, LeaseKind::Exclusive, fa, (a, hash, 0, 2), w.root, 7),
                    range_request(&w, LeaseKind::Exclusive, fb, (b, hash, 0, 2), w.root, 8),
                ],
                0,
            )
            .unwrap();
        let (seven, eight) = (holder(7, &w, &leases[..1]), holder(8, &w, &leases[1..]));
        let tag = w.root.tag();
        let at = |ctx: &AuthorityContext, target: Oop, slot: u32| {
            w.t.verdict_at(ctx, tag, Access::Write, || {
                Some(probe(target, hash, slot, 1))
            })
            .verdict
        };
        let mine = Ok(Verdict::RangeChecked(Some(Domain::Process(1))));
        assert_eq!(at(&seven, a, 1), mine);
        assert_eq!(at(&eight, b, 1), mine);
        assert_eq!(at(&seven, b, 1), Err(crate::AccessFault::Ownership));
        assert_eq!(at(&eight, a, 0), Err(crate::AccessFault::Ownership));
        for target in [a, b] {
            assert_eq!(at(&w.owner, target, 1), Err(crate::AccessFault::Suspended));
            assert_eq!(at(&w.owner, target, 2), Ok(Verdict::RangeChecked(None)));
            assert!(w.t.storage_is_lent(tag, target, hash));
        }
        assert_eq!(at(&w.owner, c, 1), Ok(Verdict::RangeChecked(None)));
        assert!(!w.t.storage_is_lent(tag, c, hash));
        assert_eq!(
            w.t.validate_grants(
                &owner,
                &mut [range_request(
                    &w,
                    LeaseKind::Exclusive,
                    fc,
                    (c, hash, 0, 2),
                    w.root,
                    9
                )]
            )
            .verdict,
            Ok(())
        );
        assert!(!w.t.grants.names_object(hash, c));
        assert!(w.t.grants.names_object(hash, a) && w.t.grants.names_object(hash, b));
    }
}
