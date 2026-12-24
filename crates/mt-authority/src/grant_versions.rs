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
//! orecs of the session's stripe table (ADR-019 D.1; [`crate::orecs`]), two neighbouring units of
//! the subject's own, so they need no storage of their own, outlive collections and are never
//! saved. A location shares its stripe with others: such a neighbour's write costs a reader a
//! retry, never a wrong answer (§16.7.1).
//!
//! - An **event** ([`change`]) is an ordinary versioned write without contents: the orec goes above
//!   the clock and above its old version, and the clock is not ticked (D.2). It comes before the
//!   event takes effect for others: before a grant's marks are cleared and before the grant leaves
//!   the tables, and inside the world stop that installs one. So whoever acts on the new state finds
//!   the new version.
//! - An **access** of an attempt records the version it was decided under as a read ([`current`],
//!   [`crate::tm::Tx::admitted_under`], [`crate::tm::Tx::refused_on`]). A refusal takes its
//!   versions and its verdict under one lock of the tables ([`Ground`]). An event has that lock for
//!   writing or stops the world, but for the end of a default allocation lease.
//! - A **plan** of an attempt records its ground whether it is admitted or refused, and an
//!   **allocation** into a shared region that of a write of the whole region (§4.12.2).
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
use crate::shared::{CellError, GVC, Orec, OrecAt, stripe_at, wait_for_hold};
use crate::shared_tables::SharedTables;
use crate::tables::{AuthorityTables, SubdivisionId};
use crate::tm::{Conflict, Decided, Decider, ReadEntry};

/// The first unit of a storage's two locations. A storage's cells carry their orecs inline, so no
/// slot of the object itself takes a stripe.
const STORAGE_UNIT: usize = 0x1_4D40;

/// The first unit of a subdivision's two locations, keyed by the tag instead of a hash.
const SUBDIVISION_UNIT: usize = 0x2_9A80;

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
}

/// The stripe that carries the state of the grants over `subject` for `op`.
#[inline]
fn location(stripes: &StripeTable, subject: GrantSubject, op: Access) -> OrecAt<'_> {
    let (key, unit) = match subject {
        GrantSubject::Storage(hash) => (hash, STORAGE_UNIT),
        GrantSubject::Subdivision(tag) => (tag.0, SUBDIVISION_UNIT),
    };
    let of = match op {
        Access::Read => 0,
        Access::Write => 1,
    };
    stripe_at(stripes, key, unit + of)
}

/// The state of the grants over `subject` for `op` as a read-set entry: the stripe and the version
/// it carries now. A hold of the stripe is waited for (ADR-019 D.6): it is a commit's over a
/// neighbour, or an event's, and lasts one step.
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
            Some(Orec::TxLocked(_)) => wait_for_hold(heap, &mut waits)?,
            Some(Orec::Granted(_)) | None => return Err(CellError::Corrupt),
        }
    }
}

/// An event of the grants over `subject` (§3.4.1): its write location, and unless `writes_only` its
/// read location, go above the clock and above their old versions, the clock not ticked (ADR-019
/// D.2). The caller makes the event before anyone finds the state it brings: before a returning
/// grant's marks are cleared and the grant leaves the tables, and inside the world stop that
/// installs one. Waits for a neighbour's hold, which lasts one step and takes no lock of the
/// tables (D.6), so the caller may hold theirs. Allocates nothing.
///
/// Each of the two holds its stripe while it reads the clock, as an ordinary write does (D.2, D.3):
/// whoever read the old version did so before the clock was read, so the new version lies above
/// every read version under which the old one was accepted.
pub fn change(stripes: &StripeTable, subject: GrantSubject, writes_only: bool) {
    let ops: &[Access] = match writes_only {
        true => &[Access::Write],
        false => &[Access::Read, Access::Write],
    };
    for &op in ops {
        let orec = location(stripes, subject, op);
        let mut waits = 0u32;
        let old = loop {
            match orec.load() {
                Some(Orec::Unlocked(old))
                    if orec.compare_exchange(Orec::Unlocked(old), Orec::TxLocked(0)) =>
                {
                    break old;
                }
                state => debug_assert!(
                    matches!(state, Some(Orec::Unlocked(_) | Orec::TxLocked(_))),
                    "a stripe is free or held"
                ),
            }
            // No budget: the event has to happen, and a stripe is never saved, so a hold ends.
            waits = waits.saturating_add(1);
            if waits <= EVENT_SPINS {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        };
        let clock = GVC.load(Ordering::SeqCst);
        orec.store(Orec::Unlocked(clock.max(old) + 1));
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
    /// Why the versions could not be taken: no room for them, or a stripe held beyond the wait
    /// budget. The attempt then begins again instead of keeping a refusal it cannot place.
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
    /// An event of the grants over `subject` ([`change`]), while the session has a stripe table: a
    /// session installs it before anything runs.
    pub(crate) fn grants_change(&self, subject: GrantSubject, writes_only: bool) {
        if let Some(stripes) = self.stripes.get() {
            change(stripes, subject, writes_only);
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
    /// over any of these can refuse it (§4.15.4, §4.16.3). For a read-only request what suspends a
    /// read, for any other what suspends a write.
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

    /// What the verdict `decided` on a plan of `requests` rests on, for the attempt that asked
    /// (§3.4.1, §4.14.2): everything the plan asks for when it is admitted, so that the attempt's
    /// view contains the return that made it possible, and the refused request's part when it is
    /// refused. Empty for a plan that waits instead of being refused (`GrantRefusal::local`) and
    /// for one whose own form refuses it.
    pub fn ground_of_plan(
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

    /// What the verdict on the allocation request `request`, one of a plan's, rests on: the state of
    /// the grants over the whole of its destination region, which decide its growth (§4.21.6).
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
    /// [`verdict_at`](Self::verdict_at) for an attempt's access: a refusal comes with what it rests
    /// on, read under the same lock of the tables as the verdict: an event that has it for writing,
    /// or stops the world, does not fall between the two.
    pub fn verdict_with_ground(
        &self,
        heap: &SharedHeap,
        ctx: &AuthorityContext,
        tag: Tag,
        op: Access,
        probe: impl FnOnce() -> Option<SlotProbe>,
    ) -> (Decided<Result<Verdict, AccessFault>>, Ground) {
        let tables = self.read();
        let decided = tables.verdict_at(ctx, tag, op, probe);
        let ground = match (decided.verdict, decided.decider) {
            (
                Err(AccessFault::Suspended | AccessFault::Ownership),
                Decider::Own | Decider::External,
            ) => tables.ground_of_tag(self.stripes(), heap, tag, op),
            _ => Ground::default(),
        };
        (decided, ground)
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
