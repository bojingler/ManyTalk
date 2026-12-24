//! The state of the grants as versioned locations (§3.4.1, §4.14.2, §16.3; ADR-019's amendment
//! "Refusals and grants in an attempt's view").
//!
//! A transaction is placed at one point of the committed history, and what a grant decides about
//! its accesses belongs to that point: an access that proceeded, where no ordinary grant suspends
//! it; an access that was refused, where the refusal stands. So the establishment and the return of
//! a grant are events of the same history as the writes, and the state between two of them is
//! read like any shared location.
//!
//! **Two locations per subject.** A subject ([`GrantSubject`]) is what a grant covers: a
//! `SharedStorage`, or a subdivision of a region, named by its tag. Its *read* location changes with
//! everything that suspends or restores reads, its *write* location with everything that suspends
//! or restores writes, which is every event of the first and the read-only grants besides. Both are
//! orecs of the session's stripe table (ADR-019 D.1; [`crate::orecs`]), two units of the subject's
//! own, so they need no storage of their own, outlive collections and are never saved. A location
//! shares its stripe with others: such a neighbour's write costs a reader a retry, never a wrong
//! answer (§16.7.1). The number of default allocation leases that live with a region as their
//! destination is a subject of its own with one location ([`GrantSubject::Growth`]): a borrow of the
//! whole region is refused while there is one (§4.21.6).
//!
//! - An **event** ([`change`]) is an ordinary versioned write without contents: the orec goes above
//!   the clock and above its old version, and the clock is not ticked (D.2). It comes before a
//!   returning grant's marks are cleared, so an access that the marks alone admit, without a lock
//!   of the tables, finds the new version. For whoever takes a verdict from the tables it is one
//!   step with the change of state that it stands for. Under the tables' write lock and in a world
//!   stop that is so by itself. A default allocation lease ends under the read lock, where verdicts
//!   are taken meanwhile: its state changes while the event holds the locations ([`change_with`]).
//!   No event holds one location while it waits for another: a commit does (D.5).
//! - An **access** of an attempt records the version it was decided under as a read ([`current`],
//!   [`crate::tm::Tx::admitted_under`], [`crate::tm::Tx::refused_on`]).
//! - A **refusal** is kept only if it was decided after its versions had been taken ([`Ground`]): the
//!   verdict, then the versions, then the verdict again, all under one lock of the tables. An event
//!   that such a version already contains has changed the state, so the second verdict is no refusal
//!   on its account; one that comes later leaves the version stale. An admission takes no second
//!   verdict, since an event under the read lock only ever gives back.
//! - A **plan** of an attempt records its ground whether it is admitted or refused, its allocation
//!   requests included, and an **allocation** into a shared region that of a write of the whole
//!   region (§4.12.2).
//!
//! Everything else is TL2's: an extension and a commit validate these entries with the others, a
//! family retains and folds them, and a transaction that only reads needs no validation at its end,
//! because every entry holds at its read version.
//!
//! **What takes no entry.** An ordinary access outside a transaction, shared or not. Owner-only
//! storage an attempt is admitted to: it takes the authority under a view that contains the event
//! that gave it back (`ReturnPositions`, ADR-019 C.2). A read of a cell: an exclusive grant marks
//! the cell's own orec, and the return gives it a new version (ADR-018 B.5). A verdict decided by a
//! transaction-local grant: the family's logical order places it (ADR-020 D.3).

use std::sync::atomic::Ordering;

use mt_core::{ErrorCategory, Oop, Tag};
use mt_heap::SharedHeap;
use mt_ledger::LeaseKind;

use crate::barrier::AccessFault;
use crate::context::{Access, AuthorityContext};
use crate::fresh::AllocationGrantRequest;
use crate::grants::{Coverage, GrantRefusal, GrantRequest, SlotProbe, Verdict, for_each_part};
use crate::orecs::StripeTable;
use crate::precedence::Mark;
use crate::shared::{
    CellError, GVC, Orec, OrecAt, cell_count, holding_for_all, stripe_at, wait_for_hold,
};
use crate::shared_tables::SharedTables;
use crate::tables::{AuthorityTables, SubdivisionId};
use crate::tm::{Conflict, Decided, Decider, Location, ReadEntry};

/// The first unit of a storage's two locations. A storage's cells carry their orecs inline, so no
/// slot of the object itself takes a stripe.
const STORAGE_UNIT: usize = 0x1_4D40;

/// The first unit of a subdivision's two locations, keyed by the tag instead of a hash.
const SUBDIVISION_UNIT: usize = 0x2_9A80;

/// The unit of the one location of a region's default allocation leases, keyed by its root's tag.
const GROWTH_UNIT: usize = 0x3_E7C0;

/// How often an event looks at a held stripe before it yields its thread between two looks.
const EVENT_SPINS: u32 = 64;

/// What a grant covers, as the subject of its two versioned locations; see the module
/// documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantSubject {
    /// The cells of the `SharedStorage` object with this identity hash, which no collection
    /// changes.
    Storage(u32),
    /// The objects of one subdivision of a region, by their tag.
    Subdivision(Tag),
    /// Whether ordinary default allocation leases live with a region as their destination
    /// (§4.21.6; ADR-018 A9.1), by the tag of its root. The same location for reads and writes: it
    /// refuses every borrow of the whole region.
    Growth(Tag),
}

/// The stripe that carries the state of the grants over `subject` for `op`.
#[inline]
pub(crate) fn location(stripes: &StripeTable, subject: GrantSubject, op: Access) -> OrecAt<'_> {
    let (key, unit) = match subject {
        GrantSubject::Storage(hash) => (hash, STORAGE_UNIT),
        GrantSubject::Subdivision(tag) => (tag.0, SUBDIVISION_UNIT),
        GrantSubject::Growth(tag) => return stripe_at(stripes, tag.0, GROWTH_UNIT),
    };
    let of = match op {
        Access::Read => 0,
        Access::Write => 1,
    };
    stripe_at(stripes, key, unit + of)
}

/// The state of the grants over `subject` for `op` as a read-set entry: the stripe and the version
/// it carries now. A hold of the stripe is waited for (ADR-019 D.6): it is a commit's over a
/// neighbour, or an event's, and lasts one step. The caller may have the tables' lock, so whoever
/// needs the tables waits with it, for a large commit as long as that locks, validates and writes.
pub fn current(
    stripes: &StripeTable,
    heap: &SharedHeap,
    subject: GrantSubject,
    op: Access,
) -> Result<ReadEntry, CellError> {
    let orec = location(stripes, subject, op);
    let stripe = orec.stripe().ok_or(CellError::Corrupt)?;
    let mut waits = 0u32;
    loop {
        match orec.load() {
            Some(Orec::Unlocked(version)) => return Ok(ReadEntry::Stripe { stripe, version }),
            Some(Orec::TxLocked(_)) => wait_for_hold(heap, &mut waits, || orec.load())?,
            Some(Orec::Granted(_)) | None => return Err(CellError::Corrupt),
        }
    }
}

/// An event of the grants over `subject` (§3.4.1): its write location, and unless `writes_only` its
/// read location, go above the clock and above their old versions, the clock not ticked (ADR-019
/// D.2). The caller holds the tables' write lock or stops the world, and the change of state that
/// the event stands for follows under the same lock or in the same stop, a returning grant's marks
/// included; any other event is a [`change_with`].
///
/// The locations change one after the other. Each is held while the clock is read, as an ordinary
/// write holds its orec (D.2, D.3): whoever read the old version did so before that, so the new
/// version lies above every read version under which the old one was accepted. Waits for a
/// neighbour's hold, which lasts one step and takes no lock of the tables (D.6), so the caller may
/// hold theirs, and whoever needs the tables waits with it; no stripe is held meanwhile. Allocates
/// nothing.
pub fn change(stripes: &StripeTable, subject: GrantSubject, writes_only: bool) {
    let write = location(stripes, subject, Access::Write);
    let read = (!writes_only).then(|| location(stripes, subject, Access::Read));
    for orec in [Some(write), read].into_iter().flatten() {
        release(orec, hold(orec));
    }
}

/// [`change`] of both locations with the change of state that it stands for, `effect`, made while
/// they are held: whoever finds a new version finds the new state, and an attempt that rests on the
/// old one passes no check from the first moment of the new one. For an event during which others
/// take verdicts, under the tables' read lock. `effect` touches no location of its own and takes no
/// lock.
///
/// The event waits with no stripe in its hands. A commit takes its stripes in the order of its
/// writes and waits for a hold like this one while it has some of them (D.5), so if the event did the
/// same, each could wait for the other. When the second stripe is held, the first one gets its old
/// version back, which is right because nothing has changed yet, and the event begins again once the
/// other hold has ended. The first is always the lower one: of several events in each other's way
/// the one with the highest stripe goes on. Allocates nothing. A panic of `effect` ends the
/// process, as one in a commit does (`shared::holding_for_all`).
pub fn change_with<T>(
    stripes: &StripeTable,
    subject: GrantSubject,
    effect: impl FnOnce() -> T,
) -> T {
    let read = location(stripes, subject, Access::Read);
    let write = location(stripes, subject, Access::Write);
    let (first, second) = match read.stripe().cmp(&write.stripe()) {
        std::cmp::Ordering::Less => (read, Some(write)),
        std::cmp::Ordering::Equal => (write, None),
        std::cmp::Ordering::Greater => (write, Some(read)),
    };
    let held = loop {
        let old = hold(first);
        let Some(second) = second else {
            break [Some((first, old)), None];
        };
        if let Some(other) = try_hold(second) {
            break [Some((first, old)), Some((second, other))];
        }
        first.store(Orec::Unlocked(old));
        #[cfg(test)]
        pauses::at(pauses::Place::PutBack);
        until_free(second);
    };
    #[cfg(test)]
    pauses::at(pauses::Place::Held);
    let done = holding_for_all(effect);
    for (orec, old) in held.into_iter().flatten() {
        release(orec, old);
    }
    done
}

/// Ends an event's hold of `orec`, which carried the version `old`.
fn release(orec: OrecAt<'_>, old: u64) {
    let clock = GVC.load(Ordering::SeqCst);
    orec.store(Orec::Unlocked(clock.max(old) + 1));
}

/// Takes the hold of `orec`, a stripe, for an event, and answers the version it carried; `None` if
/// somebody else has it or was faster.
fn try_hold(orec: OrecAt<'_>) -> Option<u64> {
    match orec.load() {
        Some(Orec::Unlocked(old)) => orec
            .compare_exchange(Orec::Unlocked(old), Orec::TxLocked(0))
            .then_some(old),
        state => {
            debug_assert!(
                matches!(state, Some(Orec::TxLocked(_))),
                "a stripe is free or held"
            );
            None
        }
    }
}

/// [`try_hold`], again after each hold of somebody else. There is no budget: the event has to
/// happen, and a stripe is never saved, so another's hold ends.
fn hold(orec: OrecAt<'_>) -> u64 {
    loop {
        if let Some(old) = try_hold(orec) {
            return old;
        }
        until_free(orec);
    }
}

/// Waits while somebody holds `orec`, for an event that holds nothing.
fn until_free(orec: OrecAt<'_>) {
    let mut waits = 0u32;
    while matches!(orec.load(), Some(Orec::TxLocked(_))) {
        waits = waits.saturating_add(1);
        if waits <= EVENT_SPINS {
            std::hint::spin_loop();
        } else {
            std::thread::yield_now();
        }
    }
}

/// Places at which a test runs something on its own thread in the middle of a step.
#[cfg(test)]
pub(crate) mod pauses {
    use std::cell::RefCell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Place {
        /// An event that holds its locations and has changed nothing yet.
        Held,
        /// An event that met another's hold of its second stripe and has given the first one back.
        PutBack,
        /// A verdict on an attempt's access or plan, before the versions it rests on are taken.
        Decided,
    }

    type Pause = (Place, Box<dyn FnOnce()>);

    thread_local! {
        static NEXT: RefCell<Option<Pause>> = const { RefCell::new(None) };
    }

    /// Has the thread run `pause` when it next comes to `place`.
    pub(crate) fn next_at(place: Place, pause: impl FnOnce() + 'static) {
        NEXT.with_borrow_mut(|next| *next = Some((place, Box::new(pause))));
    }

    /// Whether what [`next_at`] asked for has not run yet.
    pub(crate) fn waits() -> bool {
        NEXT.with_borrow(Option::is_some)
    }

    pub(super) fn at(place: Place) {
        if let Some((_, pause)) = NEXT.with_borrow_mut(|next| next.take_if(|n| n.0 == place)) {
            pause();
        }
    }
}

/// What a verdict rests on, above all a refusal: the versions of the grants' locations it was taken
/// under, for the attempt's read set ([`crate::tm::Tx::refused_on`]). Empty for an access's
/// admission, which `Tx::admitted_under` and `Tx::extend_past` place, and for a refusal that
/// neither an ordinary grant nor missing authority decided: another transaction's grant sends the
/// attempt to its retry point, and a grant of the transaction's own is placed by the family's order
/// (ADR-020 D.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    entries: Vec<ReadEntry>,
    /// Why the versions could not be taken: no room for them, or a stripe whose word is corrupt.
    /// The attempt then begins again instead of keeping a refusal it cannot place.
    missing: Option<Conflict>,
}

impl Ground {
    /// The entries, or the conflict that kept them from being taken.
    pub fn entries(&self) -> Result<&[ReadEntry], Conflict> {
        match self.missing {
            None => Ok(&self.entries),
            Some(conflict) => Err(conflict),
        }
    }

    /// Whether it rests on nothing that an event could change.
    fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.missing.is_none()
    }

    /// Adds everything that `other` rests on.
    pub fn join(&mut self, other: Ground) {
        if self.missing.is_none() && self.entries.try_reserve(other.entries.len()).is_err() {
            self.missing = Some(Conflict::Exhausted);
        }
        self.missing = self.missing.or(other.missing);
        if self.missing.is_none() {
            self.entries.extend(other.entries);
        }
    }

    /// Adds the state of the grants over `subject` for `op`.
    fn add(&mut self, stripes: &StripeTable, heap: &SharedHeap, subject: GrantSubject, op: Access) {
        if self.missing.is_some() {
            return;
        }
        if self.entries.try_reserve(1).is_err() {
            self.missing = Some(Conflict::Exhausted);
            return;
        }
        match current(stripes, heap, subject, op) {
            Ok(entry) => self.entries.push(entry),
            Err(_) => self.missing = Some(Conflict::ReadInvalidated),
        }
    }
}

impl AuthorityTables {
    /// An event of the grants over `subject` under the tables' write lock or in a world stop
    /// ([`change`]), while the session has a stripe table: a session installs it before anything
    /// runs.
    pub(crate) fn grants_change(&mut self, subject: GrantSubject, writes_only: bool) {
        if let Some(stripes) = self.stripes.get() {
            change(stripes, subject, writes_only);
        }
    }

    /// An event of the grants over `subject` that gives back everything, under the tables' read
    /// lock: `effect` is the change of state ([`change_with`]).
    pub(crate) fn grants_change_with<T>(
        &self,
        subject: GrantSubject,
        effect: impl FnOnce() -> T,
    ) -> T {
        match self.stripes.get() {
            Some(stripes) => change_with(stripes, subject, effect),
            None => effect(),
        }
    }

    /// An event of a grant over the subtree of `sub` in a shared region of ordinary objects: the
    /// state of the grants over every subdivision from `sub` down changes. An attempt's access to a
    /// shared region records its object's own subdivision alone, without a look at the tables, so
    /// the event goes to all of them. Allocates nothing: the room was secured as the subdivisions
    /// were registered.
    fn grants_change_beneath(&mut self, sub: SubdivisionId, writes_only: bool) {
        let mut walk = std::mem::take(&mut self.shared_walk);
        walk.push(sub);
        while let Some(sub) = walk.pop() {
            self.grants_change(GrantSubject::Subdivision(sub.tag()), writes_only);
            if let Some(record) = self.subdivision(sub.tag()) {
                walk.extend_from_slice(&record.children);
            }
        }
        self.shared_walk = walk;
    }

    /// The establishment or the return of an ordinary grant over shared storage (§3.4.1, §4.14.2):
    /// over the cells of the storage with the identity hash `storage`, or over subdivisions of a
    /// shared region of ordinary objects. `writes_only` for a read-only grant, which suspends no
    /// read. Nothing for a grant over owner-only storage, whose return `record_return` makes an
    /// event and whose establishment needs none: it takes authority from its issuer alone, which
    /// has no attempt open while it lends. Allocates nothing.
    pub(crate) fn shared_grant_changes(
        &mut self,
        coverage: &Coverage,
        storage: Option<u32>,
        writes_only: bool,
    ) {
        for_each_part(coverage, &mut |part| match *part {
            Coverage::SharedCells { .. } => {
                if let Some(hash) = storage {
                    self.grants_change(GrantSubject::Storage(hash), writes_only);
                }
            }
            Coverage::Subtree(sub) if self.shared_region_of_tag(sub.tag()).is_some() => {
                self.grants_change_beneath(sub, writes_only);
            }
            Coverage::Range { sub, .. } if self.shared_region_of_tag(sub.tag()).is_some() => {
                self.grants_change(GrantSubject::Subdivision(sub.tag()), writes_only);
            }
            _ => {}
        });
    }

    /// Adds what the verdict on `request`, one of a plan's, rests on: the state of the grants over
    /// everything it asks for, over what lies beneath and what lies around it, since a live grant
    /// over any of these can refuse it (§4.15.4, §4.16.3), and for a whole region whether default
    /// allocation leases live in it (§4.21.6). For a read-only request what suspends a read, for any
    /// other what suspends a write.
    fn add_request(
        &self,
        ground: &mut Ground,
        stripes: &StripeTable,
        heap: &SharedHeap,
        request: &GrantRequest,
    ) {
        let op = match request.kind {
            LeaseKind::ReadOnly => Access::Read,
            _ => Access::Write,
        };
        if let Some(region) = request.region
            && self.covers_whole_region(&request.coverage, region)
        {
            let root = self.root_tag(region);
            ground.add(stripes, heap, GrantSubject::Growth(root), op);
        }
        for_each_part(&request.coverage, &mut |part| match *part {
            Coverage::SharedCells { storage } => ground.add(
                stripes,
                heap,
                GrantSubject::Storage(heap.ident_hash(storage)),
                op,
            ),
            Coverage::Subtree(sub) | Coverage::Fresh(sub) => {
                self.add_around(ground, stripes, heap, sub.tag(), op);
                self.add_beneath(ground, stripes, heap, sub, op);
            }
            Coverage::Range { sub, .. } => {
                self.add_around(ground, stripes, heap, sub.tag(), op);
            }
            Coverage::Union(_) => {}
        });
    }

    /// [`validate_grants`](Self::validate_grants) for a plan of an attempt, with what the verdict
    /// rests on (§3.4.1, §4.14.2; [`Ground`]), both under the caller's lock of the tables.
    pub fn validate_grants_on(
        &self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        issuer: &AuthorityContext,
        requests: &mut [GrantRequest],
    ) -> (Decided<Result<(), GrantRefusal>>, Ground) {
        let mut decided = self.validate_grants(issuer, requests);
        loop {
            #[cfg(test)]
            pauses::at(pauses::Place::Decided);
            let ground = self.ground_of_plan(stripes, heap, requests, decided);
            if decided.verdict.is_ok() || ground.is_empty() {
                return (decided, ground);
            }
            let again = self.validate_grants(issuer, requests);
            if again == decided {
                return (decided, ground);
            }
            decided = again;
        }
    }

    /// What the verdict `decided` on a plan of `requests` rests on, for the attempt that asked:
    /// everything the plan asks for when it is admitted, so that the attempt's view contains the
    /// return that made it possible, and the refused request's part when it is refused. Empty for a
    /// plan that waits instead of being refused (`GrantRefusal::local`) and for one whose own form
    /// refuses it.
    fn ground_of_plan(
        &self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        requests: &[GrantRequest],
        decided: Decided<Result<(), GrantRefusal>>,
    ) -> Ground {
        let mut ground = Ground::default();
        match (decided.verdict, decided.decider) {
            (Ok(()), _) => {
                for request in requests {
                    self.add_request(&mut ground, stripes, heap, request);
                }
            }
            (Err(refusal), Decider::Own | Decider::External)
                if refusal.local.is_none()
                    && matches!(
                        refusal.category,
                        ErrorCategory::BorrowConflict | ErrorCategory::OwnershipError
                    ) =>
            {
                if let Some(request) = requests.get(refusal.request) {
                    self.add_request(&mut ground, stripes, heap, request);
                }
            }
            _ => {}
        }
        ground
    }

    /// What a refusal of `op` on storage tagged `tag` rests on: the state of the grants over its
    /// subdivision and over each one above it, since a grant, a lease or a unit over any of them can
    /// decide the access and gives everything beneath it back when it ends.
    pub fn ground_of_tag(
        &self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        tag: Tag,
        op: Access,
    ) -> Ground {
        let mut ground = Ground::default();
        self.add_around(&mut ground, stripes, heap, tag, op);
        ground
    }

    /// What a suspension of `op` on the cells of `storage` rests on: the state of the grants over
    /// the storage.
    pub fn ground_of_cells(
        &self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        storage: Oop,
        op: Access,
    ) -> Ground {
        let mut ground = Ground::default();
        ground.add(
            stripes,
            heap,
            GrantSubject::Storage(heap.ident_hash(storage)),
            op,
        );
        ground
    }

    /// What the verdict on the allocation request `request`, one of a plan's, rests on, admitted or
    /// refused: the state of the grants over the whole of its destination region, which decide its
    /// growth (§4.21.6).
    pub fn ground_of_allocation(
        &self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        request: &AllocationGrantRequest,
    ) -> Ground {
        let region = request.destination.or_else(|| {
            request
                .source
                .and_then(|source| self.allocation_lease(source))
                .map(|lease| lease.region)
        });
        match region.and_then(|region| self.region(region)) {
            Some(region) => self.ground_of_tag(stripes, heap, region.root_sub.tag(), Access::Write),
            None => Ground::default(),
        }
    }

    /// Adds the state of the grants over the subdivision `tag` and over each one above it.
    fn add_around(
        &self,
        ground: &mut Ground,
        stripes: &StripeTable,
        heap: &SharedHeap,
        tag: Tag,
        op: Access,
    ) {
        let mut at = Some(tag);
        while let Some(tag) = at {
            let Some(record) = self.subdivision(tag) else {
                break;
            };
            ground.add(stripes, heap, GrantSubject::Subdivision(tag), op);
            at = record.parent.map(|parent| parent.tag());
        }
    }

    /// Adds the state of the grants over every subdivision beneath `sub`.
    fn add_beneath(
        &self,
        ground: &mut Ground,
        stripes: &StripeTable,
        heap: &SharedHeap,
        sub: SubdivisionId,
        op: Access,
    ) {
        let mut walk = vec![sub];
        while let Some(at) = walk.pop() {
            // A retired child, whose storage nobody reaches, may still be in its parent's list.
            let Some(record) = self.subdivision(at.tag()) else {
                continue;
            };
            if at != sub {
                ground.add(stripes, heap, GrantSubject::Subdivision(at.tag()), op);
            }
            walk.extend_from_slice(&record.children);
        }
    }
}

impl SharedTables {
    /// The mark that holds the establishment of ordinary grants for `requests` back (§16.8.2;
    /// [`crate::precedence`]): one that stands for the state of the grants the establishment is about
    /// to change (`AuthorityTables::shared_grant_changes`), or for a cell whose orec an exclusive
    /// grant takes. Asked while marks stand.
    pub fn grants_held_back(&self, heap: &SharedHeap, requests: &[GrantRequest]) -> Option<Mark> {
        let precedence = self.precedence();
        let mut found = None;
        let mut ask = |mark: Mark| {
            if found.is_none() && precedence.holds_back(mark) {
                found = Some(mark);
            }
        };
        let tables = self.read();
        for request in requests {
            let writes_only = request.kind == LeaseKind::ReadOnly;
            let mut subject = |subject| {
                let ops: &[Access] = match writes_only {
                    true => &[Access::Write],
                    false => &[Access::Read, Access::Write],
                };
                for &op in ops {
                    if let Some(stripe) = location(self.stripes(), subject, op).stripe() {
                        ask(Mark::stripe(stripe));
                    }
                }
            };
            let mut cells = Vec::new();
            for_each_part(&request.coverage, &mut |part| match *part {
                Coverage::SharedCells { storage } => {
                    subject(GrantSubject::Storage(heap.ident_hash(storage)));
                    if !writes_only {
                        cells.push(storage);
                    }
                }
                Coverage::Subtree(sub) if tables.shared_region_of_tag(sub.tag()).is_some() => {
                    let mut walk = vec![sub];
                    while let Some(at) = walk.pop() {
                        subject(GrantSubject::Subdivision(at.tag()));
                        if let Some(record) = tables.subdivision(at.tag()) {
                            walk.extend_from_slice(&record.children);
                        }
                    }
                }
                Coverage::Range { sub, .. } if tables.shared_region_of_tag(sub.tag()).is_some() => {
                    subject(GrantSubject::Subdivision(sub.tag()));
                }
                _ => {}
            });
            for storage in cells {
                for index in 0..cell_count(heap, storage).unwrap_or(0) {
                    ask(Mark::of_location(
                        self,
                        heap,
                        Location::Cell { storage, index },
                    ));
                }
            }
        }
        found
    }

    /// [`verdict_at`](Self::verdict_at) for an attempt's access: a refusal comes with what it rests
    /// on. The verdict is taken again after the versions, under the same lock of the tables, and
    /// kept only if it stands ([`Ground`]): a default allocation lease may end between the two.
    pub fn verdict_with_ground(
        &self,
        heap: &SharedHeap,
        ctx: &AuthorityContext,
        tag: Tag,
        op: Access,
        probe: impl Fn() -> Option<SlotProbe>,
    ) -> (Decided<Result<Verdict, AccessFault>>, Ground) {
        let tables = self.read();
        let mut decided = tables.verdict_at(ctx, tag, op, &probe);
        while let (
            Err(AccessFault::Suspended | AccessFault::Ownership),
            Decider::Own | Decider::External,
        ) = (decided.verdict, decided.decider)
        {
            #[cfg(test)]
            pauses::at(pauses::Place::Decided);
            let ground = tables.ground_of_tag(self.stripes(), heap, tag, op);
            let again = tables.verdict_at(ctx, tag, op, &probe);
            if again == decided {
                return (decided, ground);
            }
            decided = again;
        }
        (decided, Ground::default())
    }
}

/// The versions `subject`'s read and write locations carry (tests of the events).
#[cfg(test)]
pub(crate) fn versions(tables: &AuthorityTables, subject: GrantSubject) -> [u64; 2] {
    let stripes = tables.stripes.get().expect("the session's stripes");
    [Access::Read, Access::Write].map(|op| match location(stripes, subject, op).load() {
        Some(Orec::Unlocked(version)) => version,
        other => panic!("{other:?}"),
    })
}
