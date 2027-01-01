//! Allocation leases and their fresh storage (ADR-018 C; §4.21–4.22; WS-A8): what the authority
//! tables know of an accepted allocation lease — its fresh subdivision of the destination region,
//! its holder, whether it is delegable and the lease carrying its tree's quota — and the verdict
//! of the barrier's slow path for fresh storage (B.4 step 2).
//!
//! **Acceptance** (C.1, B.3). [`AuthorityTables::validate_allocations`] checks a plan's allocation
//! requests without effect under the read lock: an owner-issued request (`into:`) needs an
//! existing, unsealed region of the issuer's process or actor domain (`OwnershipError`,
//! `RegionSealed`); a redelegation (`fromLease:`) needs a live, delegable source lease held by
//! the issuer (`OwnershipError`, §4.22.2–4.22.3; ADR-018 A9.3); a live
//! whole-region grant over the destination — read-only to anyone, exclusive to another holder —
//! forbids the growth (`BorrowConflict`, §4.21.6), and so does such a borrow in the same plan
//! (`InvalidFootprint`). [`AuthorityTables::reserve_allocations`] secures one tag credit per lease
//! (D.2, G.3) and the tables' capacity; [`AuthorityTables::install_allocations`] creates each
//! lease's fresh subdivision `Fresh(lease)` — under the destination's root, or under the source
//! lease's fresh subdivision for a redelegation — and installs its grant ([`Coverage::Fresh`])
//! beside the borrows, allocation-free on the reserved capacity: the acceptance point, which the
//! caller runs under the write lock together with the borrows' (`install_grants`), so a plan's
//! grants are established all or none.
//!
//! **Fresh storage** (C.2, B.4 step 2). Every object allocated under a selected lease carries its
//! fresh subdivision's tag and belongs to the destination region from allocation on (§4.21.5). The
//! nearest ancestor-or-self subdivision of kind `Fresh(l)` whose lease `l` is live decides an
//! access to it: `l`'s holder is admitted ([`Verdict::Lease`] of the destination's domain, so its
//! writes are validated for the destination, B.4 step 5), everyone else — the destination owner,
//! siblings, descendants and ancestors — is refused through every alias (§4.21.5, §4.22.5),
//! subject to the range grants of temporary footprints (step 4).
//!
//! **Consolidation** (C.4, §4.22.6). A lease ends by removal: once its grant is gone its fresh
//! subdivision names a dead lease, so the walk passes it and reaches the issuing lease's fresh
//! subdivision — its holder now reaches the surviving objects — or, past the outermost lease, no
//! live lease at all: the destination region and its owner. No object is relabelled and nothing is
//! re-parented, so identity, membership and ownership are unchanged, and the return stays
//! allocation-free (§27.6.8).

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use mt_core::{ErrorCategory, LeaseIdx, Pid, ScopeIdx, Tag};
use mt_ledger::{GrantClass, LeaseKind};

use crate::barrier::AccessFault;
use crate::context::AuthorityContext;
use crate::grant_versions::GrantSubject;
use crate::grants::{
    Consulted, Coverage, Delegation, Grant, GrantRequest, Locality, SlotProbe, Verdict,
};
use crate::tables::{
    AuthorityTables, Domain, FootprintId, IdHasher, Principal, RegionId, RetiredKind,
    SubdivisionId, SubdivisionKind, TagSpaceExhausted,
};

/// The footprint an allocation lease's grant names: none. Footprint ids are issued from 0 and
/// never reach it, so no registration is ever "lent" through an allocation lease.
pub const NO_FOOTPRINT: FootprintId = FootprintId(u64::MAX);

/// Where named slots begin in the slot numbers of a range coverage (ADR-018 C.7, B.4 step 4;
/// WS-A8): a range covers logical indexed slots `0..n` of its object, and named slot `k`
/// (0-based, the `instVarAt:` numbering less one) is slot `NAMED_SLOTS + k`, so a temporary
/// footprint over "ordinary managed reference slots" (§4.23.3) is a range like any other. Indexed
/// ranges never reach it (an object's indexed slots stay below 2³¹ in a range), so the two spaces
/// never meet; the barrier's probe numbers a named slot so (`At::probe`), and an access to a whole
/// object touches every named slot.
pub const NAMED_SLOTS: u32 = 1 << 31;

/// What the tables know of one live allocation lease (ADR-018 C.1, C.5–C.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationLeaseRecord {
    /// The lease's fresh subdivision (`SubdivisionKind::Fresh(lease)`).
    pub fresh: SubdivisionId,
    /// The destination region.
    pub region: RegionId,
    /// The holder's pid.
    pub holder: Pid,
    /// Whether the lease may be redelegated (§4.22.2; ADR-018 A9.3): `false` for one its owner
    /// restricted as nondelegable.
    pub delegable: bool,
    /// The lease carrying the tree's quota (C.6): this lease for an owner-issued request with a
    /// quota, the source's for a redelegation, `None` for an unquoted tree.
    pub quota: Option<LeaseIdx>,
    /// The lease it was redelegated from, `None` for an owner-issued lease.
    pub parent: Option<LeaseIdx>,
    /// The live temporary footprints the lease issued (C.7), invalidated and freed when it ends.
    pub temporaries: Vec<FootprintId>,
}

/// Who holds a subdivision's fresh storage (B.4 step 2): an explicit allocation lease, or the
/// default allocation lease of a structured child (ADR-018 A9.1), which has no lease index and is
/// known by its holder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FreshHolder {
    /// An explicit allocation lease.
    Lease(LeaseIdx),
    /// The default allocation lease of the structured child with this pid.
    Default(Pid),
}

/// What the tables know of a structured child's default allocation lease once its fresh
/// subdivision exists (ADR-018 A9.1): created at the child's first allocation in its default
/// domain, `live` until the child settles, kept until the retirement batch that forgets the child
/// decides between retiring its storage (it never escaped) and leaving it a subdivision of its
/// destination (it did). It goes earlier where the subdivision retires earlier, with the storage of
/// an invoker or the region of an owner whom a batch before the child's has forgotten
/// (`AuthorityTables::forget_ended_default`).
#[derive(Debug)]
pub struct DefaultLeaseRecord {
    /// The fresh subdivision (`SubdivisionKind::Default(pid)`).
    pub sub: SubdivisionId,
    /// The destination region.
    pub region: RegionId,
    /// Whether the holder has not settled yet: only then does the subdivision exclude everyone
    /// but its holder. Cleared at the holder's settlement — under the read lock unless the lease
    /// issued temporary footprints ([`AuthorityTables::end_default_shared`]).
    pub live: AtomicBool,
    /// Whether the boundary engine admitted an identity object of the subdivision — or of one
    /// beneath it — for a target outside it (a result for the invoker, a validated store): set
    /// under the read lock.
    pub escaped: AtomicBool,
    /// The live temporary footprints the default lease issued (C.7), invalidated and freed when
    /// its holder settles.
    pub temporaries: Vec<FootprintId>,
    /// Ordinary, or — for a member of a transaction-compatible operation (ADR-020 H.2, H.5; slice
    /// WS-A10.2) — transaction-local, of the member's transaction: its exclusion is then the
    /// family's `OwnershipError` for every other execution of the transaction and a coordination
    /// for an external one (I.1), as an explicit lease's grant of that class gives. A default
    /// lease keeps no lease record (A9.1): its class lives here, set when its fresh subdivision is
    /// created ([`AuthorityTables::set_default_class`]).
    pub class: GrantClass,
    /// The position of the transaction-compatible operation a transaction-local default lease is
    /// held for (ADR-020 D.3's "position j", as `Grant::held_for` is for a grant).
    pub held_for: Option<(ScopeIdx, u32)>,
}

/// The allocation leases of the authority tables (ADR-018 C), beside the grant table: one record
/// per live lease, and one per structured child whose default allocation lease has fresh storage
/// (A9.1). Behind the tables' lock like everything else in them.
#[derive(Debug, Default)]
pub(crate) struct FreshTable {
    leases: HashMap<LeaseIdx, AllocationLeaseRecord, BuildHasherDefault<IdHasher>>,
    /// The default allocation leases with fresh storage, by holder pid (A9.1).
    defaults: HashMap<u64, DefaultLeaseRecord, BuildHasherDefault<IdHasher>>,
    /// How many default allocation leases with fresh storage live — `defaults`' live records and
    /// the live records of the workers' batches (ADR-021 E.4 f), which count theirs without the
    /// lock (shared with each batch): the walk of the fresh arm is skipped while no lease and no
    /// live default lease exists. Decremented under the read lock by
    /// [`AuthorityTables::end_default_shared`].
    pub(crate) live_defaults: std::sync::Arc<AtomicUsize>,
    /// How many of the live `defaults` are transaction-local (ADR-020 H.2; slice WS-A10.2): a
    /// refusal looks for a transaction-local exclusion only while one lives
    /// ([`AuthorityTables::has_local_exclusions`]). Decremented under the read lock with
    /// `live_defaults`.
    local_defaults: AtomicUsize,
    /// The issuer of each live temporary footprint, by footprint id (C.7).
    temporaries: HashMap<u64, FreshHolder, BuildHasherDefault<IdHasher>>,
    /// Every footprint id ever established as a temporary footprint, one bit per id: set at
    /// establishment, outside every settlement, and never cleared — footprint ids are never
    /// issued again —, so a borrow of a dead temporary descriptor is told apart from one of any
    /// other footprint without allocating when its lease returns (slice A8.5).
    issued: crate::tables::PagedBits,
}

impl FreshTable {
    /// Installs the default allocation lease record of a record promoted out of a worker's batch
    /// (ADR-021 E.4 f; [`AuthorityTables::promote`]): its `live` and `escaped` as the slot had
    /// them, no temporary footprint (issuing one promotes first), the ordinary class (a member of
    /// a transaction-compatible operation never takes a slot). The live count already counts it.
    pub(crate) fn install_promoted_default(
        &mut self,
        holder: Pid,
        sub: SubdivisionId,
        region: RegionId,
        live: bool,
        escaped: bool,
    ) {
        self.defaults.insert(
            holder.0,
            DefaultLeaseRecord {
                sub,
                region,
                live: AtomicBool::new(live),
                escaped: AtomicBool::new(escaped),
                temporaries: Vec::new(),
                class: GrantClass::Ordinary,
                held_for: None,
            },
        );
    }
}

/// One allocation request of a plan, resolved for acceptance (ADR-018 C.1, B.3 step 1): its
/// designated holder and either a destination (`AllocationRequest into:named:`, §4.21.2) or a
/// source lease (`fromLease:named:`, §4.22.3), whether it is delegable and its quota. Validation
/// fills the resolved fields, installation the fresh subdivision. Holds no oops: a destination is
/// a region id (the request's `RegionDescriptor` names it), a source a lease index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationGrantRequest {
    /// The designated holder's pid.
    pub holder: Pid,
    /// The destination region of an owner-issued request; `None` for a redelegation, which
    /// inherits its source's (§4.22.3).
    pub destination: Option<RegionId>,
    /// The issuing lease of a redelegation; `None` for an owner-issued request.
    pub source: Option<LeaseIdx>,
    /// Whether the lease may be redelegated: `false` for an owner-issued request restricted as
    /// `nondelegable` (§4.22.2; ADR-018 A9.3), `true` otherwise.
    pub delegable: bool,
    /// The quota in words of fresh storage for the whole lease tree (C.6), an owner-issued
    /// request's only.
    pub quota: Option<u64>,
    /// Ordinary, or transaction-local of the issuer's transaction: a plan admitted inside a
    /// transaction gives its members transaction-local allocation leases (ADR-020 H.2, H.5; slice
    /// WS-A10.2), whose grant then excludes the fresh storage transaction-locally (I.1).
    pub class: GrantClass,
    /// Resolved by validation: the destination region (inherited for a redelegation).
    pub region: Option<RegionId>,
    /// Resolved by validation: the subdivision the fresh one hangs under — the destination's root,
    /// or the source lease's fresh subdivision (C.1).
    pub parent_sub: Option<SubdivisionId>,
    /// Resolved by validation (the source's quota lease) and installation (the lease itself for
    /// an owner-issued request with a quota): the lease carrying the tree's quota.
    pub quota_root: Option<LeaseIdx>,
    /// Filled by installation: the lease's fresh subdivision.
    pub fresh: Option<SubdivisionId>,
}

impl AllocationGrantRequest {
    /// An owner-issued request of a lease into `region` for `holder` (`into:named:`), delegable
    /// and unquoted.
    pub fn into(holder: Pid, region: RegionId) -> AllocationGrantRequest {
        AllocationGrantRequest {
            holder,
            destination: Some(region),
            source: None,
            delegable: true,
            quota: None,
            class: GrantClass::Ordinary,
            region: None,
            parent_sub: None,
            quota_root: None,
            fresh: None,
        }
    }

    /// The same request of class `class` (ADR-020 H.2: transaction-local inside a transaction).
    pub fn of_class(self, class: GrantClass) -> AllocationGrantRequest {
        AllocationGrantRequest { class, ..self }
    }

    /// A redelegation of `source` to `holder` (`fromLease:named:`, §4.22.3).
    pub fn from_lease(holder: Pid, source: LeaseIdx) -> AllocationGrantRequest {
        AllocationGrantRequest {
            destination: None,
            source: Some(source),
            ..AllocationGrantRequest::into(holder, RegionId(0))
        }
    }

    /// The same request restricted as nondelegable (`nondelegable`, §4.22.2; ADR-018 A9.3).
    pub fn nondelegable(self) -> AllocationGrantRequest {
        AllocationGrantRequest {
            delegable: false,
            ..self
        }
    }

    /// The same request with a quota of `words` (`withQuota:`, C.6).
    pub fn with_quota(self, words: u64) -> AllocationGrantRequest {
        AllocationGrantRequest {
            quota: Some(words),
            ..self
        }
    }
}

/// Why an allocation request was refused (C.1; before any effect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationRefusalKind {
    /// One of §4.11.4's categories: `OwnershipError` (no allocation authority over the
    /// destination, an ineligible destination, a source lease the issuer does not hold, that
    /// returned or that is nondelegable), `RegionSealed`, `BorrowConflict` (a live whole-region
    /// grant forbids the growth) or `InvalidFootprint` (such a borrow in the same plan).
    Category(ErrorCategory),
    /// A malformed request (a quota or a restriction on a redelegation): the corpus signals
    /// `InvalidArgument`.
    InvalidArgument,
}

/// A refused allocation request (C.1): what, which request of the plan, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocationRefusal {
    /// What kind of refusal.
    pub kind: AllocationRefusalKind,
    /// The position of the refused request among the plan's allocation requests.
    pub request: usize,
    /// Why, for the message text.
    pub reason: &'static str,
}

impl AllocationRefusal {
    const fn category(category: ErrorCategory, request: usize, reason: &'static str) -> Self {
        AllocationRefusal {
            kind: AllocationRefusalKind::Category(category),
            request,
            reason,
        }
    }
}

impl AuthorityTables {
    /// The live allocation lease `lease`, if any.
    pub fn allocation_lease(&self, lease: LeaseIdx) -> Option<&AllocationLeaseRecord> {
        self.fresh.leases.get(&lease)
    }

    /// How many allocation leases live (diagnostics).
    pub fn allocation_lease_count(&self) -> usize {
        self.fresh.leases.len()
    }

    /// The nearest live holder of the fresh storage of `sub` (ADR-018 B.4 step 2, C.4, A9.1): the
    /// explicit allocation lease or the structured child's default allocation lease whose
    /// subdivision is `sub` or its nearest ancestor that is live. `None` when there is none — the
    /// subdivision is ordinary storage of its region, or fresh storage whose holders all ended and
    /// consolidated into the region. One map lookup while no lease and no default lease lives.
    pub fn live_fresh_holder(&self, sub: SubdivisionId) -> Option<FreshHolder> {
        if self.fresh.leases.is_empty() && self.fresh.live_defaults.load(Ordering::Acquire) == 0 {
            return None;
        }
        let mut at = Some(sub);
        while let Some(s) = at {
            let record = self.subdivision(s.tag())?;
            match record.kind {
                SubdivisionKind::Fresh(lease) if self.fresh.leases.contains_key(&lease) => {
                    return Some(FreshHolder::Lease(lease));
                }
                SubdivisionKind::Default(pid) if self.default_live_at(s, pid) => {
                    return Some(FreshHolder::Default(pid));
                }
                _ => {}
            }
            at = record.parent;
        }
        None
    }

    /// Whether the default allocation lease whose fresh subdivision is `sub`, held by `pid`, lives
    /// (A9.1): its record of the map, or the slot of the worker's batch that holds it (ADR-021
    /// E.4 f).
    fn default_live_at(&self, sub: SubdivisionId, pid: Pid) -> bool {
        match self.fresh.defaults.get(&pid.0) {
            Some(d) if d.sub == sub => d.live.load(Ordering::Acquire),
            _ => self.batch_slot(sub.0).is_some_and(|slot| slot.is_live()),
        }
    }

    /// Whether `pid`'s default allocation lease lives, its fresh subdivision being `sub` when the
    /// caller knows it (the context of its holder does): the map's record, or the slot of a
    /// worker's batch (ADR-021 E.4 f).
    fn default_live_of(&self, pid: Pid, sub: Option<SubdivisionId>) -> bool {
        match (self.fresh.defaults.get(&pid.0), sub) {
            (Some(d), _) => d.live.load(Ordering::Acquire),
            (None, Some(sub)) => self
                .batch_slot(sub.0)
                .is_some_and(|slot| slot.is_live() && slot.holder() == Some(pid)),
            (None, None) => false,
        }
    }

    /// The nearest live allocation lease whose fresh subdivision is `sub` or one of its
    /// ancestors (ADR-018 B.4 step 2, C.4): the lease whose holder alone reaches objects of
    /// `sub`. `None` when no such lease lives, or when a live default allocation lease holds the
    /// storage nearer ([`live_fresh_holder`](Self::live_fresh_holder), A9.1).
    pub fn live_fresh_lease(&self, sub: SubdivisionId) -> Option<LeaseIdx> {
        match self.live_fresh_holder(sub) {
            Some(FreshHolder::Lease(lease)) => Some(lease),
            _ => None,
        }
    }

    /// Whether objects tagged `tag` lie in the fresh storage of an explicit allocation lease that
    /// the process of `ctx` held and has returned (§4.21.9): its own allocations under the lease,
    /// and those of its settled descendants, consolidated into it (§4.22.6). A fresh subdivision
    /// keeps the index of its lease, whose generation no later lease repeats, and the holder's
    /// context keeps the index of a lease it returned; one that no lease record answers for has
    /// ended. `false` once the destination region is the process's own, transferred to it since.
    pub fn in_returned_lease(&self, ctx: &AuthorityContext, tag: Tag) -> bool {
        let mut at = Some(SubdivisionId(tag.0));
        while let Some(record) = at.and_then(|sub| self.subdivision(sub.tag())) {
            if let SubdivisionKind::Fresh(lease) = record.kind
                && ctx.leases.contains(&lease)
                && !self.fresh.leases.contains_key(&lease)
            {
                return self
                    .region(record.region)
                    .is_none_or(|region| region.domain != Domain::Process(ctx.pid));
            }
            at = record.parent;
        }
        false
    }

    /// Whether an object tagged `tag` is a direct member of the root subdivision of `region`, the
    /// leaf in which its owner's own allocations are placed, as a subregion's registration requires
    /// of each of its members (§4.13.2). An object that was allocated under a lease into the region
    /// is one from its allocation onward: the fresh subdivision whose tag it carries, of an explicit
    /// or of a default lease, live or ended, is bookkeeping of the runtime (§4.13.4), and so are
    /// those it lies beneath. Whether a lease still covers the object is another question
    /// ([`ordinary_lease_over`](Self::ordinary_lease_over)). A member of a registered subregion is
    /// none. Once the registration has ended it is one again (§4.13.5): it keeps the tag of the ended
    /// subdivision, which is bookkeeping from then on as well, until it is registered anew.
    pub fn is_direct_member(&self, region: RegionId, tag: Tag) -> bool {
        let Some(root) = self.region(region).map(|r| r.root_sub) else {
            return false;
        };
        let mut at = SubdivisionId(tag.0);
        while at != root {
            let Some(record) = self.subdivision(at.tag()) else {
                return false;
            };
            match (record.kind, record.parent) {
                (SubdivisionKind::Fresh(_) | SubdivisionKind::Default(_), Some(parent))
                    if record.region == region =>
                {
                    at = parent;
                }
                (SubdivisionKind::Registered, Some(parent))
                    if record.region == region && !record.valid =>
                {
                    at = parent;
                }
                _ => return false,
            }
        }
        true
    }

    /// Whether a live ordinary allocation lease covers an object tagged `tag`, so that a registration by
    /// the execution of `ctx`, which manages the region, is refused (ADR-018 C.8; §4.13.2: until the
    /// outermost lease that covers the object has returned). The
    /// leases of the object's fresh subdivision and of those it lies beneath cover it: a
    /// descendant's that has ended has passed it to its issuer's (§4.22.6). A default allocation
    /// lease has no grant entry, so [`storage_lent_by`](Self::storage_lent_by) does not find it.
    ///
    /// Passed over are the explicit leases of another execution's open transaction, for whose
    /// return the operation waits (§4.16.6, `storage_lent_by`). A default lease counts whatever its
    /// class. One that is transaction-local belongs to a member of a transaction whose process
    /// either manages the region itself, and then changes no structure inside the transaction, or
    /// allocates there under a lease of its own that is ordinary and outlasts the transaction.
    pub fn ordinary_lease_over(&self, ctx: &AuthorityContext, tag: Tag) -> bool {
        self.live_fresh_holder_where(SubdivisionId(tag.0), |holder| match holder {
            FreshHolder::Lease(_) => self.fresh_locality(ctx, holder) == Locality::Ordinary,
            FreshHolder::Default(_) => true,
        })
        .is_some()
    }

    /// The live allocation lease that holds the fresh storage of objects tagged `tag`, with the
    /// domain of its destination (ADR-018 C.3, F.4): what a primitive filling such an object, or
    /// the runtime writing a result into it, validates every stored reference against. `None`
    /// for a default allocation lease's storage, whose holder stores unvalidated (A9.1).
    pub fn fresh_storage_of(&self, tag: Tag) -> Option<(LeaseIdx, Domain)> {
        let lease = self.live_fresh_lease(SubdivisionId(tag.0))?;
        let record = self.fresh.leases.get(&lease)?;
        Some((lease, self.region(record.region)?.domain))
    }

    /// B.4 step 2 for the barrier's slow path: `Some` when a live holder has the fresh storage of
    /// subdivision `sub` (of a region of `domain`) — an explicit lease's holder admitted with a
    /// lease verdict of the destination's domain (its writes validated, B.4 step 5), a default
    /// lease's holder with an ownership verdict (its own working storage, A9.1), every other
    /// principal refused, the destination's owner included —; `None` for storage no live holder
    /// has, which the ownership and borrow rules decide (step 3).
    ///
    /// `consulted` names the holders the decision counts (ADR-020 I.1, D.3; slice WS-A10.2): the
    /// classification of a refusal asks again with the transaction-local holders, or the
    /// context's family's, passed over as if their leases had ended and consolidated (C.4) —
    /// an explicit lease by its grant's class, a default lease by its record's
    /// ([`DefaultLeaseRecord::class`]).
    pub(crate) fn fresh_verdict(
        &self,
        ctx: &AuthorityContext,
        sub: SubdivisionId,
        domain: Domain,
        consulted: Consulted,
    ) -> Option<Result<Verdict, AccessFault>> {
        let holder = match consulted {
            Consulted::All => self.live_fresh_holder(sub)?,
            _ => self.live_fresh_holder_where(sub, |holder| {
                consulted.consults_locality(self.fresh_locality(ctx, holder))
            })?,
        };
        Some(match holder {
            FreshHolder::Lease(lease) => {
                let holder = self.fresh.leases.get(&lease).map(|r| r.holder);
                if holder == Some(Pid(ctx.pid)) && ctx.leases.contains(&lease) {
                    Ok(Verdict::Lease(domain))
                } else {
                    Err(AccessFault::Ownership)
                }
            }
            FreshHolder::Default(pid) if pid.0 == ctx.pid => Ok(Verdict::Owner),
            FreshHolder::Default(_) => Err(AccessFault::Ownership),
        })
    }

    /// [`live_fresh_holder`](Self::live_fresh_holder) counting only the holders `counts` accepts:
    /// a holder it passes over is walked past as if its lease had ended and consolidated (C.4).
    /// Called for refusals only (the classification of ADR-020 D.3), so it may walk.
    fn live_fresh_holder_where(
        &self,
        sub: SubdivisionId,
        counts: impl Fn(FreshHolder) -> bool,
    ) -> Option<FreshHolder> {
        if self.fresh.leases.is_empty() && self.fresh.live_defaults.load(Ordering::Acquire) == 0 {
            return None;
        }
        let mut at = Some(sub);
        while let Some(s) = at {
            let record = self.subdivision(s.tag())?;
            let holder = match record.kind {
                SubdivisionKind::Fresh(lease) if self.fresh.leases.contains_key(&lease) => {
                    Some(FreshHolder::Lease(lease))
                }
                SubdivisionKind::Default(pid) if self.default_live_at(s, pid) => {
                    Some(FreshHolder::Default(pid))
                }
                _ => None,
            };
            if let Some(holder) = holder
                && counts(holder)
            {
                return Some(holder);
            }
            at = record.parent;
        }
        None
    }

    /// How the live fresh-storage holder `holder` stands to an execution of `ctx` (ADR-020 I.1;
    /// `Grant::locality`): an explicit lease by its grant, a default allocation lease by its
    /// record's class — the family's when the record's transaction is the context's or the
    /// context is its holder, external for another transaction's.
    pub(crate) fn fresh_locality(&self, ctx: &AuthorityContext, holder: FreshHolder) -> Locality {
        match holder {
            FreshHolder::Lease(lease) => self
                .grants
                .get(lease)
                .map_or(Locality::Ordinary, |g| g.locality(ctx.pid, ctx.family)),
            FreshHolder::Default(pid) => match self.fresh.defaults.get(&pid.0).map(|d| d.class) {
                Some(GrantClass::TransactionLocal(age))
                    if Some(age) == ctx.family || pid.0 == ctx.pid =>
                {
                    Locality::Family
                }
                Some(GrantClass::TransactionLocal(_)) => Locality::External,
                _ => Locality::Ordinary,
            },
        }
    }

    /// The decider of a refusal of `ctx`'s access to subdivision `sub` that only a live
    /// transaction-local default allocation lease of the context's own transaction gives
    /// (ADR-020 I.1, D.3; slice WS-A10.2): the position the nearest such lease on the
    /// subdivision's chain is held for, else the parent's. `None` when none excludes the context
    /// — an explicit lease's family exclusion is a grant's, which the grant table answers. Called
    /// for refusals only, so it may walk.
    pub(crate) fn fresh_family_default(
        &self,
        ctx: &AuthorityContext,
        sub: SubdivisionId,
    ) -> Option<crate::tm::Decider> {
        if !self.has_local_defaults() {
            return None;
        }
        let holder = self.live_fresh_holder_where(sub, |holder| {
            matches!(holder, FreshHolder::Default(pid) if pid.0 != ctx.pid)
                && self.fresh_locality(ctx, holder) == Locality::Family
        })?;
        let FreshHolder::Default(pid) = holder else {
            return None;
        };
        Some(
            match self.fresh.defaults.get(&pid.0).and_then(|d| d.held_for) {
                Some((scope, position)) => crate::tm::Decider::Position { scope, position },
                None => crate::tm::Decider::Parent,
            },
        )
    }

    /// Whether `ctx` holds the fresh storage `holder` names: the designated holder of a live
    /// explicit lease in its context, or the child of a live default lease.
    fn holds_fresh(&self, ctx: &AuthorityContext, holder: FreshHolder) -> bool {
        match holder {
            FreshHolder::Lease(lease) => {
                self.fresh
                    .leases
                    .get(&lease)
                    .is_some_and(|r| r.holder.0 == ctx.pid)
                    && ctx.leases.contains(&lease)
            }
            FreshHolder::Default(pid) => {
                pid.0 == ctx.pid && self.default_live_of(pid, ctx.default.and_then(|d| d.sub))
            }
        }
    }

    /// Whether `ctx` is a live fresh-storage holder of `sub` or of one of its ancestors (ADR-019
    /// I.1): the walk of [`live_fresh_holder`](Self::live_fresh_holder) with every live holder
    /// that `ctx` is not passed over, as if its lease had ended and consolidated (C.4) — the
    /// fresh-storage authority the context keeps when the rule removes the grants that exclude
    /// it. The issuer of a redelegated lease, for one, regains the storage of its descendant's at
    /// the descendant's return, so its alias into it is suspended, not missing (§4.22.6). One map
    /// lookup while no lease and no default lease lives; it walks only for a refused access.
    pub(crate) fn holds_fresh_in_chain(&self, ctx: &AuthorityContext, sub: SubdivisionId) -> bool {
        if self.fresh.leases.is_empty() && self.fresh.live_defaults.load(Ordering::Acquire) == 0 {
            return false;
        }
        let mut at = Some(sub);
        while let Some(s) = at {
            let Some(record) = self.subdivision(s.tag()) else {
                return false;
            };
            let holder = match record.kind {
                SubdivisionKind::Fresh(lease) => Some(FreshHolder::Lease(lease)),
                SubdivisionKind::Default(pid) => Some(FreshHolder::Default(pid)),
                _ => None,
            };
            if holder.is_some_and(|holder| self.holds_fresh(ctx, holder)) {
                return true;
            }
            at = record.parent;
        }
        false
    }

    /// Whether `ctx` completes `object` (tagged `tag`, identity hash `hash`) in its own fresh
    /// storage (ADR-018 C.8, §4.21.4: an allocation lease "does not change value-construction
    /// semantics"): a live allocation lease of the context — or its default allocation lease
    /// (A9.1) — holds the object's storage and no range of the object is lent (a temporary
    /// footprint's borrow, §4.23.7, keeps its layout stable). Fresh storage counts as lent to
    /// every other principal — its owner may not relabel it — but its holder completes a value
    /// it constructed there like any value.
    pub fn completes_in_own_fresh_storage(
        &self,
        ctx: &AuthorityContext,
        tag: Tag,
        object: mt_core::Oop,
        hash: u32,
    ) -> bool {
        let Some(holder) = self.live_fresh_holder(SubdivisionId(tag.0)) else {
            return false;
        };
        // The range index answers whether a live grant has a range of the object (ADR-022 J row 4).
        self.holds_fresh(ctx, holder) && !self.grants.names_object(hash, object)
    }

    /// The fresh subdivision of `pid`'s live default allocation lease, if it exists (A9.1).
    ///
    /// The map's records answer it (by pid), not a worker's batch's slots, which are found by tag
    /// (ADR-021 E.4 f): its one caller, the result validation of `pid`'s structured operation
    /// (`validate_result`'s ancestry arm and escape marking), asks it of an invoker, and an
    /// invoker's own record moves out of its batch when it admits a structured operation
    /// (`Interpreter::children_default`). An invoker whose record a batch still holds created it
    /// after its operations' admissions, so none of its children's storage lies beneath it.
    pub fn default_sub_of(&self, pid: Pid) -> Option<SubdivisionId> {
        self.fresh
            .defaults
            .get(&pid.0)
            .filter(|d| d.live.load(Ordering::Acquire))
            .map(|d| d.sub)
    }

    /// The default allocation lease record of `pid` in the map, live or settled and not yet
    /// forgotten; `None` too while a worker's batch holds it (ADR-021 E.4 f), whose record is of
    /// the ordinary class and issued no temporary footprint.
    pub fn default_lease(&self, pid: Pid) -> Option<&DefaultLeaseRecord> {
        self.fresh.defaults.get(&pid.0)
    }

    /// How many default allocation leases have fresh storage and live (diagnostics, A9.1), the
    /// workers' batches' included.
    pub fn live_default_lease_count(&self) -> usize {
        self.fresh.live_defaults.load(Ordering::Acquire)
    }

    /// Whether any default allocation lease record exists, live or awaiting its retirement batch,
    /// in the map or in a worker's batch (ADR-021 E.4 f).
    pub fn has_default_leases(&self) -> bool {
        !self.fresh.defaults.is_empty() || self.has_batched_records()
    }

    /// The fresh subdivisions the lease records name — every live allocation lease's and every
    /// default lease record's of the map —, for the reissue's debug assertion that no tag a lease
    /// names is freed (ADR-022 J row 5; `AuthorityTables::reissue_absent`).
    #[cfg(debug_assertions)]
    pub(crate) fn fresh_subdivisions(&self) -> impl Iterator<Item = SubdivisionId> + '_ {
        self.fresh
            .leases
            .values()
            .map(|lease| lease.fresh)
            .chain(self.fresh.defaults.values().map(|default| default.sub))
    }

    /// The allocation and default leases that name `sub`, in words, their regions by `region`
    /// (`AuthorityTables::who_names`).
    #[cfg(debug_assertions)]
    pub(crate) fn leases_naming(
        &self,
        sub: SubdivisionId,
        region: &dyn Fn(RegionId) -> String,
    ) -> Vec<String> {
        let leases = (self.fresh.leases.iter())
            .filter(|(_, record)| record.fresh == sub)
            .map(|(lease, record)| {
                let place = region(record.region);
                format!("{lease:?}, held by {:?}, in {place}", record.holder)
            });
        let defaults = (self.fresh.defaults.iter())
            .filter(|(_, record)| record.sub == sub)
            .map(|(pid, record)| {
                let state = match record.live.load(Ordering::Acquire) {
                    true => "live",
                    false => "settled and not forgotten yet",
                };
                let place = region(record.region);
                format!("the default lease of process {pid}, {state}, in {place}")
            });
        leases.chain(defaults).collect()
    }

    /// Whether `sub` is `pid`'s live default subdivision or lies beneath it (A9.1; the ancestry
    /// arm of `validate_result` for an invoker whose own storage is its default lease's).
    pub fn default_covers(&self, pid: Pid, sub: SubdivisionId) -> bool {
        let Some(own) = self.default_sub_of(pid) else {
            return false;
        };
        let mut at = Some(sub);
        while let Some(s) = at {
            if s == own {
                return true;
            }
            at = self.subdivision(s.tag()).and_then(|r| r.parent);
        }
        false
    }

    /// Creates the fresh subdivision of `holder`'s default allocation lease under `parent` of
    /// `region` (ADR-018 A9.1), from a tag credit the holder's admission secured (D.2, G.3): the
    /// credit is spent, the subdivision created with the next tag and the record installed, live.
    /// Called at the holder's first allocation in its default domain (or when it forks before
    /// one), outside every settlement: it may allocate.
    pub fn create_default_from_credit(
        &mut self,
        holder: Pid,
        region: RegionId,
        parent: SubdivisionId,
    ) -> SubdivisionId {
        self.return_tag_credits(1);
        let sub = self.new_subdivision(region, Some(parent), SubdivisionKind::Default(holder));
        self.fresh.defaults.insert(
            holder.0,
            DefaultLeaseRecord {
                sub,
                region,
                live: AtomicBool::new(true),
                escaped: AtomicBool::new(false),
                temporaries: Vec::new(),
                class: GrantClass::Ordinary,
                held_for: None,
            },
        );
        self.fresh.live_defaults.fetch_add(1, Ordering::AcqRel);
        sub
    }

    /// Makes `holder`'s live default allocation lease of class `class`, held for `held_for`
    /// (ADR-020 H.2, H.5, D.3; slice WS-A10.2): a member of a transaction-compatible operation
    /// creates its default lease's fresh storage inside its attempt, and the storage then excludes
    /// transaction-locally — the family's `OwnershipError`, an external coordination (I.1) —, as
    /// an explicit lease's transaction-local grant does. Called under the write lock that created
    /// the record, before any other execution can meet it. `false` when the record is missing or
    /// not live. Allocates nothing.
    pub fn set_default_class(
        &mut self,
        holder: Pid,
        class: GrantClass,
        held_for: Option<(ScopeIdx, u32)>,
    ) -> bool {
        let Some(record) = self.fresh.defaults.get_mut(&holder.0) else {
            return false;
        };
        if !*record.live.get_mut() {
            return false;
        }
        let was_local = record.class != GrantClass::Ordinary;
        record.class = class;
        record.held_for = held_for;
        match (was_local, class != GrantClass::Ordinary) {
            (false, true) => *self.fresh.local_defaults.get_mut() += 1,
            (true, false) => *self.fresh.local_defaults.get_mut() -= 1,
            _ => {}
        }
        true
    }

    /// Whether a transaction-local default allocation lease lives (ADR-020 H.2): one load.
    pub(crate) fn has_local_defaults(&self) -> bool {
        self.fresh.local_defaults.load(Ordering::Acquire) > 0
    }

    /// As [`create_default_from_credit`](Self::create_default_from_credit) for a holder without a
    /// credit: the tag comes from what the budget has left (`TagSpaceExhausted` before any
    /// effect otherwise).
    pub fn try_create_default(
        &mut self,
        holder: Pid,
        region: RegionId,
        parent: SubdivisionId,
    ) -> Result<SubdivisionId, TagSpaceExhausted> {
        self.reserve_tag_credits(1)?;
        Ok(self.create_default_from_credit(holder, region, parent))
    }

    /// Ends `holder`'s default allocation lease at its settlement (ADR-018 A9.1, C.4, C.7; inside
    /// settlement proper, allocation-free): its fresh storage stops excluding everyone else — the
    /// walk passes it to its parent, where the invoker reaches what survives —, and its temporary
    /// footprints are invalidated and freed. The record stays until the retirement batch.
    /// Answers whether a live one ended.
    pub fn end_default(&mut self, holder: Pid) -> bool {
        let Some(record) = self.fresh.defaults.get_mut(&holder.0) else {
            return false;
        };
        if !*record.live.get_mut() {
            return false;
        }
        *record.live.get_mut() = false;
        let temporaries = std::mem::take(&mut record.temporaries);
        let local = record.class != GrantClass::Ordinary;
        let sub = record.sub;
        // §3.4.1, ADR-019 C.2: the fresh storage comes back to the invoker, which may run an
        // attempt now. A transaction-local lease ends within its family, whose order covers it.
        if !local {
            self.record_return(sub, false);
        }
        self.fresh.live_defaults.fetch_sub(1, Ordering::AcqRel);
        if local {
            *self.fresh.local_defaults.get_mut() -= 1;
        }
        for id in temporaries {
            self.fresh.temporaries.remove(&id.0);
            self.invalidate(id);
            self.free_footprint(id);
        }
        true
    }

    /// [`end_default`](Self::end_default) under the tables' read lock, for a default allocation
    /// lease that issued no temporary footprint — the common case, which a settling child then
    /// passes without the write lock (ADR-018 A9.6): `live` is cleared by a release store, which
    /// the settlement's publication of the outcome orders before the invoker's first access to
    /// what survives. `None` when the lease issued temporary footprints, whose invalidation needs
    /// the write lock; otherwise whether a live one ended. Allocation-free.
    ///
    /// `sub` is the lease's fresh subdivision when the caller knows it (the holder's context
    /// does): a record a worker's batch holds is ended in its slot (ADR-021 E.4 f; a member of a
    /// transaction-compatible operation, which the role holder ends by its pid, never takes a
    /// slot). The read lock excludes the slot's promotion, which the write lock makes.
    pub fn end_default_shared(&self, holder: Pid, sub: Option<SubdivisionId>) -> Option<bool> {
        if let Some(sub) = sub
            && let Some(slot) = self.batch_slot(sub.0)
            && let Some(ended) =
                slot.end(|end| self.grants_change_with(GrantSubject::Subdivision(sub.tag()), end))
        {
            if ended {
                self.fresh.live_defaults.fetch_sub(1, Ordering::AcqRel);
            }
            return Some(ended);
        }
        let Some(record) = self.fresh.defaults.get(&holder.0) else {
            return Some(false);
        };
        if !record.temporaries.is_empty() {
            return None;
        }
        if !record.live.load(Ordering::Acquire) {
            return Some(false);
        }
        // §3.4.1, ADR-019 C.2: as in `end_default`; `live` is cleared within the event, since others
        // take verdicts under the read lock.
        let end = || record.live.swap(false, Ordering::AcqRel);
        let ended = match record.class {
            GrantClass::Ordinary => self.record_return_with(record.sub, end),
            _ => end(),
        };
        if !ended {
            return Some(false);
        }
        self.fresh.live_defaults.fetch_sub(1, Ordering::AcqRel);
        if record.class != GrantClass::Ordinary {
            self.fresh.local_defaults.fetch_sub(1, Ordering::AcqRel);
        }
        Some(true)
    }

    /// The first half of a retirement batch's default allocation leases (ADR-021 E.4 f), under
    /// the read lock: every record a worker's batch holds for a forgotten child of `pids` (sorted)
    /// that never escaped retires in its slot — its tag keeping its region's kind, so no verdict
    /// changes (ADR-018 G.3) —, as [`retire_defaults`](Self::retire_defaults) would retire it.
    /// Answers whether the write lock's half has work: a record of the map for one of `pids`, or
    /// a slot's record that escaped (it stays a subdivision of its destination, promoted).
    /// Allocates nothing.
    pub fn retire_batched_defaults(&self, pids: &[u64]) -> bool {
        debug_assert!(pids.is_sorted(), "the pids are sorted");
        let mut write = pids.iter().any(|pid| self.fresh.defaults.contains_key(pid));
        for batch in self.batches() {
            if batch.active() == 0 {
                continue;
            }
            for (_, slot) in batch.taken_slots() {
                let Some(holder) = slot.holder() else {
                    continue;
                };
                if pids.binary_search(&holder.0).is_err() {
                    continue;
                }
                let kind = slot.record().and_then(|r| self.region(r.region)).map_or(
                    RetiredKind::Process,
                    |r| match r.domain {
                        Domain::Actor(_) => RetiredKind::Actor,
                        _ => RetiredKind::Process,
                    },
                );
                match slot.retire_unescaped(kind) {
                    crate::batch::SlotRetirement::Retired => batch.deactivated(),
                    crate::batch::SlotRetirement::Kept => write = true,
                    crate::batch::SlotRetirement::Absent => {}
                }
            }
        }
        write
    }

    /// The retirement of the forgotten children `pids`' default allocation leases (ADR-018 A9.1,
    /// G.3; a retirement batch, which may allocate): each record leaves the tables, and the fresh
    /// subdivision of one that never escaped retires with its subtree — nothing outside it can
    /// reach it —, while one that escaped stays a subdivision of its destination. Answers how many
    /// subdivisions retired.
    ///
    /// A record a worker's batch holds (ADR-021 E.4 f; `pids` sorted) retires in its slot when it
    /// never escaped — [`retire_batched_defaults`](Self::retire_batched_defaults) retires those
    /// first, under the read lock — and moves into the map when it did (its lease record left
    /// behind), so it stays a child of its destination as a record of the map does. A record a
    /// batch holds has no subdivision beneath it (one is promoted before anything hangs under
    /// it), but its parent may retire here first: such orphans retire with it, keeping the
    /// parent's kind, as its subtree's walk would retire them.
    pub fn retire_defaults(&mut self, pids: &[u64]) -> usize {
        let mut retired = 0;
        let batched: Vec<(SubdivisionId, bool)> = self
            .batches()
            .iter()
            .filter(|b| b.active() > 0)
            .flat_map(|b| b.taken_slots())
            // A forgotten child has settled; a record still live is a programming error, and
            // keeping it is the safe answer (as for the map's records below).
            .filter(|(_, slot)| {
                !slot.is_live()
                    && slot
                        .holder()
                        .is_some_and(|h| pids.binary_search(&h.0).is_ok())
            })
            .map(|(tag, slot)| (SubdivisionId(tag), slot.is_escaped()))
            .collect();
        for (sub, escaped) in batched {
            if escaped {
                self.promote(sub, false);
            } else if let Some(record) = self.subdivision(sub.tag()) {
                let actor = matches!(
                    self.region(record.region).map(|r| r.domain),
                    Some(Domain::Actor(_))
                );
                retired += self.retire_batched(sub, actor);
            }
        }
        if !self.fresh.defaults.is_empty() {
            for pid in pids {
                let Some(record) = self.fresh.defaults.remove(pid) else {
                    continue;
                };
                if record.live.load(Ordering::Acquire) {
                    // A forgotten child has settled; a record still live is a programming error,
                    // and keeping it is the safe answer.
                    self.fresh.defaults.insert(*pid, record);
                    continue;
                }
                // The subdivision is still this child's: a tag is another's once it has been issued again.
                let theirs = (self.subdivision(record.sub.tag()))
                    .is_some_and(|s| s.kind == SubdivisionKind::Default(Pid(*pid)));
                if theirs && !record.escaped.load(Ordering::Acquire) {
                    let actor = matches!(
                        self.region(record.region).map(|r| r.domain),
                        Some(Domain::Actor(_))
                    );
                    retired += self.retire_subtree(record.sub, actor);
                }
            }
        }
        // The records a batch holds whose parent retired above (ADR-021 E.4 f).
        retired + self.retire_orphaned_batched(&Default::default())
    }

    /// The record of an ended default lease goes with its subdivision `sub`, whose record of `kind` has
    /// just left the map. A child's worker publishes the outcome before it forgets the child, so a batch can
    /// forget the child's invoker, or the owner of the region, first. What the child's own batch then found
    /// would name a tag that may be another's by now (ADR-022 J row 5). A record in a worker's batch has
    /// no lease record here ([`retire_orphaned_batched`](Self::retire_orphaned_batched)).
    pub(crate) fn forget_ended_default(&mut self, sub: SubdivisionId, kind: SubdivisionKind) {
        if let SubdivisionKind::Default(holder) = kind
            && let Some(record) = self.fresh.defaults.get_mut(&holder.0)
            && record.sub == sub
            && !*record.live.get_mut()
        {
            self.fresh.defaults.remove(&holder.0);
        }
    }

    /// Marks the default allocation leases an identity object tagged `object` escapes from
    /// (ADR-018 A9.1): every default subdivision on the chain from the object's subdivision up to,
    /// excluding, the first one on the chain of `target` — the subdivision of the storage the
    /// reference enters, or of the invoker's own storage for a result; the whole chain when
    /// `target` is `None`. Under the read lock (the flag is atomic); allocates nothing. A record a
    /// worker's batch holds is marked in its slot (ADR-021 E.4 f).
    pub fn note_escape(&self, object: Tag, target: Option<SubdivisionId>) {
        if self.fresh.defaults.is_empty() && !self.has_batched_records() {
            return;
        }
        let on_target_chain = |s: SubdivisionId| {
            let mut at = target;
            while let Some(t) = at {
                if t == s {
                    return true;
                }
                at = self.subdivision(t.tag()).and_then(|r| r.parent);
            }
            false
        };
        let mut at = Some(SubdivisionId(object.0));
        while let Some(s) = at {
            if on_target_chain(s) {
                return;
            }
            let Some(record) = self.subdivision(s.tag()) else {
                return;
            };
            if let SubdivisionKind::Default(pid) = record.kind {
                match self.fresh.defaults.get(&pid.0) {
                    Some(default) if default.sub == s => {
                        default.escaped.store(true, Ordering::Release);
                    }
                    _ => {
                        if let Some(slot) = self.batch_slot(s.0) {
                            slot.mark_escaped();
                        }
                    }
                }
            }
            at = record.parent;
        }
    }

    /// Whether something of the fresh storage `sub` of a structured child's default allocation lease has
    /// been linked outside it ([`note_escape`](Self::note_escape)). Of a child that has settled but is not
    /// forgotten too.
    pub fn default_has_escaped(&self, sub: SubdivisionId) -> bool {
        let Some(SubdivisionKind::Default(pid)) = self.subdivision(sub.tag()).map(|r| r.kind)
        else {
            return false;
        };
        match self.fresh.defaults.get(&pid.0) {
            Some(default) if default.sub == sub => default.escaped.load(Ordering::Acquire),
            _ => self.batch_slot(sub.0).is_some_and(|slot| slot.is_escaped()),
        }
    }

    /// Whether `coverage` covers the whole of `region` (a whole-region footprint, or a union
    /// part of one): the grants that constrain its growth (§4.21.6).
    pub(crate) fn covers_whole_region(&self, coverage: &Coverage, region: RegionId) -> bool {
        let Some(root) = self.region(region).map(|r| r.root_sub) else {
            return false;
        };
        match coverage {
            Coverage::Subtree(s) => *s == root,
            Coverage::Union(parts) => parts.iter().any(|p| self.covers_whole_region(p, region)),
            _ => false,
        }
    }

    /// Whether a live grant excludes `by` from allocating into `region` (§4.12.2, §4.21.6): a
    /// whole-region grant that is read-only, which forbids the region's growth to everyone, or
    /// exclusive to another holder. A narrower grant excludes nobody: a new object lies outside
    /// every registered subregion. For the holder of a lease that is not yet accepted, of which
    /// there is a pid alone; an execution's own allocation asks
    /// [`growth_verdict`](Self::growth_verdict). That a pid cannot tell the innermost holder of a
    /// delegated borrow decides nothing: whoever delegates the region and redelegates a lease into
    /// it holds that lease still, so `compatible_with_live` refuses the delegated borrow by itself
    /// (§4.21.6: a grant to another execution that conflicts with the holder's allocation).
    fn growth_excluded(&self, region: RegionId, by: Pid) -> bool {
        // A whole-region grant is in the region's list (ADR-022 J row 4).
        self.grants.subtrees_of(region).iter().any(|&lease| {
            self.grants.get(lease).is_some_and(|g| {
                let excludes = match g.kind {
                    LeaseKind::ReadOnly => true,
                    LeaseKind::Exclusive => g.holder != by,
                    LeaseKind::Allocation => false,
                };
                excludes && self.covers_whole_region(&g.coverage, region)
            })
        })
    }

    /// Step 1 of B.3 for a plan's allocation requests (ADR-018 C.1), without effect, in order:
    /// for an owner-issued request the destination's eligibility and the issuer's authority over
    /// it — an existing region of a process or actor domain whose principal is the issuer
    /// (`OwnershipError`; shared, escrowed, discarded and runtime regions are never eligible,
    /// §4.21.2), unsealed (`RegionSealed`); for a redelegation a live source lease held by the
    /// issuer (`OwnershipError`, §4.22.3: retaining or copying a lease never lets another
    /// execution use it) that is delegable (`OwnershipError`, §4.22.2; ADR-018 A9.3), and no quota
    /// or restriction of its own (`InvalidArgument`: the tree's quota is the owner's, §4.22.2);
    /// then the
    /// growth against the live grants over the destination — a whole-region grant that is
    /// read-only, or exclusive to another holder, forbids it (`BorrowConflict`, §4.21.6) — and
    /// against `borrows`, the same plan's borrow requests (`InvalidFootprint`). Fills each
    /// request's resolved fields; a refusal establishes nothing.
    pub fn validate_allocations(
        &self,
        issuer: &AuthorityContext,
        requests: &mut [AllocationGrantRequest],
        borrows: &[GrantRequest],
    ) -> Result<(), AllocationRefusal> {
        let principal = Principal::of(issuer);
        for (i, request) in requests.iter_mut().enumerate() {
            let (region, parent_sub, quota_root) = match (request.destination, request.source) {
                (Some(region), None) => {
                    let Some(record) = self.region(region) else {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "the destination region does not exist",
                        ));
                    };
                    if !matches!(record.domain, Domain::Process(_) | Domain::Actor(_)) {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "shared, escrowed, discarded and runtime regions are not eligible destinations",
                        ));
                    }
                    if !principal.holds(record.domain) {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "only the owner of the destination region (or the active turn of its actor) may issue an allocation lease into it",
                        ));
                    }
                    if record.sealed.is_some() {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::RegionSealed,
                            i,
                            "a transfer unit seals the destination region",
                        ));
                    }
                    (region, record.root_sub, None)
                }
                (None, Some(source)) => {
                    let Some(record) = self.fresh.leases.get(&source) else {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "the source allocation lease has returned",
                        ));
                    };
                    if record.holder.0 != issuer.pid || !issuer.leases.contains(&source) {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "only the designated holder of the source lease may redelegate it",
                        ));
                    }
                    if request.quota.is_some() || !request.delegable {
                        return Err(AllocationRefusal {
                            kind: AllocationRefusalKind::InvalidArgument,
                            request: i,
                            reason: "a quota or a restriction belongs to the owner's request: a redelegated lease shares its tree's",
                        });
                    }
                    if !record.delegable {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "the source allocation lease is nondelegable",
                        ));
                    }
                    if self
                        .region(record.region)
                        .is_none_or(|r| r.sealed.is_some())
                    {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::RegionSealed,
                            i,
                            "the destination region is no longer eligible",
                        ));
                    }
                    (record.region, record.fresh, record.quota)
                }
                _ => {
                    return Err(AllocationRefusal {
                        kind: AllocationRefusalKind::InvalidArgument,
                        request: i,
                        reason: "an allocation request names either a destination or a source lease",
                    });
                }
            };
            // §4.21.6: a read-only whole-region grant forbids membership growth; an exclusive one
            // to another holder conflicts with it. A lease's fresh subdivision lies outside every
            // registered subregion, so narrower grants are compatible.
            let designated = request.holder;
            let blocks = |kind: LeaseKind, holder: Pid| match kind {
                LeaseKind::ReadOnly => true,
                LeaseKind::Exclusive => holder != designated,
                LeaseKind::Allocation => false,
            };
            if self.growth_excluded(region, designated) {
                return Err(AllocationRefusal::category(
                    ErrorCategory::BorrowConflict,
                    i,
                    "a live whole-region grant over the destination forbids its growth",
                ));
            }
            if borrows.iter().any(|b| {
                b.region == Some(region)
                    && blocks(b.kind, b.holder)
                    && self.covers_whole_region(&b.coverage, region)
            }) {
                return Err(AllocationRefusal::category(
                    ErrorCategory::InvalidFootprint,
                    i,
                    "a whole-region borrow of the same plan forbids the destination's growth",
                ));
            }
            request.region = Some(region);
            request.parent_sub = Some(parent_sub);
            request.quota_root = quota_root;
        }
        Ok(())
    }

    /// Step 1 of B.3 for the default allocation leases of an operation's `children` (ADR-018
    /// A9.1; §4.21.2, §4.21.6), without effect: their destination `region` — the invoker's
    /// selected allocation domain — must be a live region of a process or actor domain
    /// (`OwnershipError` otherwise) and unsealed (`RegionSealed`); no live whole-region grant over
    /// it may be read-only, or exclusive (the children are new: it is another holder's,
    /// `BorrowConflict`); and no whole-region borrow of the same plan may be read-only, or
    /// exclusive to anyone but the operation's one child (`InvalidFootprint`). The refusal names
    /// request 0.
    pub fn validate_default_destination(
        &self,
        region: RegionId,
        children: &[Pid],
        borrows: &[GrantRequest],
    ) -> Result<(), AllocationRefusal> {
        let Some(record) = self.region(region) else {
            return Err(AllocationRefusal::category(
                ErrorCategory::OwnershipError,
                0,
                "the selected allocation domain no longer exists",
            ));
        };
        if !matches!(record.domain, Domain::Process(_) | Domain::Actor(_)) {
            return Err(AllocationRefusal::category(
                ErrorCategory::OwnershipError,
                0,
                "the selected allocation domain is not an eligible destination",
            ));
        }
        if record.sealed.is_some() {
            return Err(AllocationRefusal::category(
                ErrorCategory::RegionSealed,
                0,
                "a transfer unit seals the selected allocation domain",
            ));
        }
        // A whole-region grant is in the region's list (ADR-022 J row 4).
        for &lease in self.grants.subtrees_of(region) {
            if let Some(g) = self.grants.get(lease)
                && matches!(g.kind, LeaseKind::ReadOnly | LeaseKind::Exclusive)
                && self.covers_whole_region(&g.coverage, region)
            {
                return Err(AllocationRefusal::category(
                    ErrorCategory::BorrowConflict,
                    0,
                    "a live whole-region grant over the selected allocation domain forbids the children's default allocation",
                ));
            }
        }
        let alone = |holder: Pid| children.len() == 1 && children[0] == holder;
        if borrows.iter().any(|b| {
            b.region == Some(region)
                && self.covers_whole_region(&b.coverage, region)
                && (b.kind == LeaseKind::ReadOnly || !alone(b.holder))
        }) {
            return Err(AllocationRefusal::category(
                ErrorCategory::InvalidFootprint,
                0,
                "a whole-region borrow of the same plan forbids the children's default allocation",
            ));
        }
        Ok(())
    }

    /// Step 2 of B.3 for validated allocation requests (ADR-018 D.2, G.3): one tag credit per
    /// lease — its fresh subdivision's tag, so that the acceptance cannot fail for want of a tag
    /// (`TagSpaceExhausted` before any effect otherwise) — and the tables' capacity for the
    /// subdivisions, records and grants, so that [`install_allocations`](Self::install_allocations)
    /// allocates nothing. A plan that is then refused hands the credits back
    /// ([`release_allocations`](Self::release_allocations)).
    pub fn reserve_allocations(
        &mut self,
        requests: &[AllocationGrantRequest],
    ) -> Result<(), TagSpaceExhausted> {
        let n = requests.len();
        if n == 0 {
            return Ok(());
        }
        self.reserve_tag_credits(n as u32)?;
        self.fresh.leases.reserve(n);
        self.reserve_subdivisions(n);
        for request in requests {
            if let Some(parent) = request.parent_sub {
                self.reserve_children(parent, n);
            }
            if let Some(region) = request.region {
                self.grants.reserve_entries(n, Some(region));
            }
        }
        // Each holder's list by the leases it takes (ADR-022 J row 4).
        self.grants.reserve_holders(
            requests
                .iter()
                .filter(|r| r.region.is_some())
                .map(|r| r.holder.0),
        );
        Ok(())
    }

    /// Hands back the tag credits [`reserve_allocations`](Self::reserve_allocations) secured for
    /// a plan that was not accepted (one atomic decrement, D.3).
    pub fn release_allocations(&self, requests: &[AllocationGrantRequest]) {
        self.return_tag_credits(requests.len() as u32);
    }

    /// The tables' half of B.3 step 4 for allocation requests [`validate_allocations`] resolved
    /// under the same write lock: each request's fresh subdivision, from its tag credit, under its
    /// parent — the destination's root or the source lease's fresh subdivision (C.1), so
    /// siblings' footprints are distinct by construction (§4.21.6) and consolidation needs no
    /// re-parenting (C.4) — its record and its grant, under `leases` (the indices the ledger's
    /// reservation pre-assigned, in request order). Cannot fail and allocates nothing after
    /// [`reserve_allocations`](Self::reserve_allocations).
    ///
    /// [`validate_allocations`]: Self::validate_allocations
    pub fn install_allocations(
        &mut self,
        requests: &mut [AllocationGrantRequest],
        leases: &[LeaseIdx],
    ) {
        assert_eq!(
            requests.len(),
            leases.len(),
            "one pre-assigned lease index per allocation request"
        );
        for (request, &lease) in requests.iter_mut().zip(leases) {
            let (Some(region), Some(parent)) = (request.region, request.parent_sub) else {
                panic!("install_allocations without validate_allocations");
            };
            // The credit reserved at step 2 becomes this subdivision's tag.
            self.return_tag_credits(1);
            let fresh = self.new_subdivision(region, Some(parent), SubdivisionKind::Fresh(lease));
            let quota = match request.quota {
                Some(_) => Some(lease),
                None => request.quota_root,
            };
            self.fresh.leases.insert(
                lease,
                AllocationLeaseRecord {
                    fresh,
                    region,
                    holder: request.holder,
                    delegable: request.delegable,
                    quota,
                    parent: request.source,
                    temporaries: Vec::new(),
                },
            );
            self.grants.insert(Grant {
                lease,
                kind: LeaseKind::Allocation,
                // ADR-020 H.2, H.5: a member's lease of a plan admitted inside a transaction is
                // transaction-local, and so is the exclusion of its fresh storage.
                class: request.class,
                holder: request.holder,
                span: 1,
                delegation: Delegation::None,
                coverage: Coverage::Fresh(fresh),
                parent: request.source,
                region: Some(region),
                footprint: NO_FOOTPRINT,
                place: 0,
                saved_version: 0,
                returned: crate::tables::ReturnPositions::default(),
                held_for: None,
            });
            request.fresh = Some(fresh);
            request.quota_root = quota;
        }
    }

    /// Ends the allocation lease `lease` in the tables (ADR-018 B.6, C.4, C.7), called by
    /// [`remove_grant`](Self::remove_grant) once its grant is gone: its temporary footprints are
    /// invalidated and their records freed — they never migrate to an ancestor (§4.23.6), and
    /// their borrows returned before it could (they are its children in the lease tree) —, and
    /// the record leaves, so its fresh subdivision names a dead lease and consolidates into the
    /// issuing lease's or, for the outermost lease, into the destination region. Allocates
    /// nothing: a freed footprint's validity bit is clear, which needs no room.
    pub(crate) fn end_allocation_lease(&mut self, lease: LeaseIdx) {
        let Some(record) = self.fresh.leases.remove(&lease) else {
            return;
        };
        for id in record.temporaries {
            self.fresh.temporaries.remove(&id.0);
            self.invalidate(id);
            self.free_footprint(id);
        }
    }

    /// The issuer of the live temporary footprint `id` (C.7): an explicit allocation lease or a
    /// default allocation lease (A9.4); `None` for a registration, a freed footprint or an unknown
    /// id.
    pub fn temporary_issuer_of(&self, id: FootprintId) -> Option<FreshHolder> {
        self.fresh.temporaries.get(&id.0).copied()
    }

    /// The issuing explicit allocation lease of the live temporary footprint `id` (C.7), `None`
    /// for one a default allocation lease issued, a registration, a freed footprint or an unknown
    /// id.
    pub fn temporary_lease_of(&self, id: FootprintId) -> Option<LeaseIdx> {
        match self.temporary_issuer_of(id)? {
            FreshHolder::Lease(lease) => Some(lease),
            FreshHolder::Default(_) => None,
        }
    }

    /// How many temporary footprints live (`ledgerCounts`' fifteenth element, ADR-018 J).
    pub fn temporary_footprint_count(&self) -> usize {
        self.fresh.temporaries.len()
    }

    /// The validation of a temporary-footprint establishment without effect (C.7, §4.23.4): the
    /// issuer — an explicit lease or a default allocation lease (A9.4) — lives and `ctx` is its
    /// holder (`OwnershipError`); `object` — tagged `tag`, identity hash `hash` — lies in the
    /// issuer's current fresh storage, its own or what a descendant consolidated into it, but not
    /// a live descendant's, a sibling's, the destination's pre-existing members or anything
    /// private (`InvalidFootprint`, §4.23.3); the
    /// requested slot intervals (`first`, `len`; indexed slots, or [`NAMED_SLOTS`] + k for named
    /// slot k) are pairwise disjoint (`InvalidFootprint`); no live grant over the object overlaps
    /// one of them (`BorrowConflict`). The caller checks the slots exist. Answers the
    /// destination region.
    pub fn check_temporaries(
        &self,
        ctx: &AuthorityContext,
        issuer: FreshHolder,
        object: mt_core::Oop,
        tag: Tag,
        hash: u32,
        spans: &[(u32, u32)],
    ) -> Result<RegionId, ErrorCategory> {
        if !self.holds_fresh(ctx, issuer) {
            return Err(ErrorCategory::OwnershipError);
        }
        let region = match issuer {
            FreshHolder::Lease(lease) => self.fresh.leases.get(&lease).map(|r| r.region),
            FreshHolder::Default(pid) => {
                self.fresh
                    .defaults
                    .get(&pid.0)
                    .map(|d| d.region)
                    .or_else(|| {
                        // The holder's record a worker's batch holds (ADR-021 E.4 f; the
                        // establishment promotes it first).
                        ctx.default
                            .and_then(|d| d.sub)
                            .and_then(|s| self.batch_slot(s.0))
                            .and_then(|slot| slot.record())
                            .map(|r| r.region)
                    })
            }
        }
        .ok_or(ErrorCategory::OwnershipError)?;
        if self.live_fresh_holder(SubdivisionId(tag.0)) != Some(issuer) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let meet = |(f1, l1): (u32, u32), (f2, l2): (u32, u32)| {
            l1 > 0
                && l2 > 0
                && u64::from(f1) < u64::from(f2) + u64::from(l2)
                && u64::from(f2) < u64::from(f1) + u64::from(l1)
        };
        for (i, &a) in spans.iter().enumerate() {
            if spans[..i].iter().any(|&b| meet(a, b)) {
                return Err(ErrorCategory::InvalidFootprint);
            }
        }
        // A live grant over a span's slots of the object, through the range index (ADR-022 J row
        // 4): a range meets a span when both are of positive length and share a slot.
        let lent = spans.iter().any(|&(first, len)| {
            let probe = SlotProbe {
                target: object,
                hash,
                first,
                len,
                named: false,
            };
            self.grants.any_range_over(&probe, |_| true)
        });
        if lent {
            return Err(ErrorCategory::BorrowConflict);
        }
        Ok(region)
    }

    /// Establishes temporary footprints over `object` for `issuer` — an explicit allocation lease
    /// or a default allocation lease (A9.4) —, all or none (C.7, §4.23.4): validated once more
    /// ([`check_temporaries`](Self::check_temporaries)), then one range footprint record per span
    /// in the destination region, chained from the issuer, outside every registration list —
    /// never unregistered, released only by [`release_temporary`](Self::release_temporary) or the
    /// issuer's end. Answers their ids in order. A default allocation lease whose record a
    /// worker's batch holds moves into the map first (ADR-021 E.4 f): the record keeps its
    /// temporary footprints.
    pub fn establish_temporaries(
        &mut self,
        ctx: &AuthorityContext,
        issuer: FreshHolder,
        object: mt_core::Oop,
        tag: Tag,
        hash: u32,
        spans: &[(u32, u32)],
    ) -> Result<Vec<FootprintId>, ErrorCategory> {
        if let FreshHolder::Default(pid) = issuer
            && pid.0 == ctx.pid
            && let Some(sub) = ctx.default.and_then(|d| d.sub)
        {
            self.promote_default(sub);
        }
        let region = self.check_temporaries(ctx, issuer, object, tag, hash, spans)?;
        let ids: Vec<FootprintId> = spans
            .iter()
            .map(|&(first, len)| {
                self.add_footprint(
                    region,
                    crate::tables::FootprintKind::Range {
                        object_hash: hash,
                        first,
                        len,
                        layout_ver: 0,
                    },
                )
            })
            .collect();
        for id in &ids {
            self.fresh.temporaries.insert(id.0, issuer);
            self.fresh.issued.set(id.0, true);
        }
        match issuer {
            FreshHolder::Lease(lease) => {
                if let Some(record) = self.fresh.leases.get_mut(&lease) {
                    record.temporaries.extend_from_slice(&ids);
                }
            }
            FreshHolder::Default(pid) => {
                if let Some(record) = self.fresh.defaults.get_mut(&pid.0) {
                    record.temporaries.extend_from_slice(&ids);
                }
            }
        }
        Ok(ids)
    }

    /// Whether `id` was ever established as a temporary footprint (C.7), live or dead.
    pub fn was_temporary(&self, id: FootprintId) -> bool {
        self.fresh.issued.get(id.0)
    }

    /// The liveness of a temporary descriptor a borrow names (§4.23.6–4.23.7; slice A8.5):
    /// request `i` over a temporary footprint that no longer lives — its issuing lease returned,
    /// or its holder released it — is `InvalidFootprint`, whoever issues the request. Checked
    /// before the issuer's authority: B.3 keeps the issuer first so that no answer depends on
    /// when a batch of retirements runs, and a temporary descriptor's death is fixed at its
    /// lease's return or its release, not at a retirement. Every other footprint keeps that
    /// order (`Ok` here).
    pub(crate) fn temporary_alive_for(
        &self,
        request: &crate::GrantRequest,
        i: usize,
    ) -> Result<(), crate::GrantRefusal> {
        let id = request.footprint;
        if self.was_temporary(id)
            && (self.temporary_issuer_of(id).is_none() || !self.footprint_is_valid(id))
        {
            return Err(crate::GrantRefusal::new(
                ErrorCategory::InvalidFootprint,
                i,
                "the temporary footprint is invalid: its allocation lease returned or it was released",
            ));
        }
        Ok(())
    }

    /// Invalidates the temporary footprint `id` and frees its record, whoever holds its issuer
    /// (ADR-020 H.5; F-34.3-135; slice WS-A10.2): the discard of the attempt or the layer that
    /// established it — a family member's re-execution or abandonment, a layer's discard —, so
    /// that no descriptor of a discarded execution outlives it; its id answers invalid from then
    /// on, and its issuer's return finds it gone. No borrow of it lives at a discard: a
    /// member's nested operations settle inside it. `false` when it was no live temporary
    /// footprint. Allocates nothing (a discard's `NoAllocZone`).
    pub fn forget_temporary(&mut self, id: FootprintId) -> bool {
        let Some(issuer) = self.fresh.temporaries.remove(&id.0) else {
            return false;
        };
        match issuer {
            FreshHolder::Lease(lease) => {
                if let Some(record) = self.fresh.leases.get_mut(&lease) {
                    record.temporaries.retain(|&t| t != id);
                }
            }
            FreshHolder::Default(pid) => {
                if let Some(record) = self.fresh.defaults.get_mut(&pid.0) {
                    record.temporaries.retain(|&t| t != id);
                }
            }
        }
        self.invalidate(id);
        self.free_footprint(id);
        true
    }

    /// What a change of the layout of its object makes of the temporary footprint `id` over a named
    /// variable (§28.3): `now` answers the slot that a named slot of the object has after it, both
    /// counted from 0. Where there is none, its variable being removed, the footprint is invalid from then on; its record goes with its
    /// issuer, for a borrow of it may live, which covers nothing any more. In a world stop, where
    /// the grants' parts get their numbers too. Nothing for a footprint that lives no more.
    pub fn move_temporary(&mut self, id: FootprintId, now: &dyn Fn(u32) -> Option<u32>) {
        if !self.fresh.temporaries.contains_key(&id.0) || !self.footprint_is_valid(id) {
            return;
        }
        let named = self.footprint(id).and_then(|record| match record.kind {
            crate::tables::FootprintKind::Range { first, .. } => first.checked_sub(NAMED_SLOTS),
            _ => None,
        });
        let Some(slot) = named else { return };
        match now(slot) {
            Some(slot) => self.move_range(id, NAMED_SLOTS + slot),
            None => self.invalidate(id),
        }
    }

    /// Releases the unused temporary footprint `id` for `ctx` (C.7, §4.23.6: "an explicit
    /// descriptor-release operation may invalidate an unused descriptor"): `InvalidFootprint` for
    /// a registration, an unknown or an invalid footprint, `OwnershipError` unless `ctx` holds its
    /// issuer (an explicit or a default allocation lease), `BorrowConflict` while it is lent — a
    /// release cannot revoke an active
    /// borrow. Invalidates it and frees its record; its id answers invalid from then on.
    pub fn release_temporary(
        &mut self,
        ctx: &AuthorityContext,
        id: FootprintId,
    ) -> Result<(), ErrorCategory> {
        let Some(issuer) = self.temporary_issuer_of(id) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if !self.footprint_is_valid(id) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        if !self.holds_fresh(ctx, issuer) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.footprint_is_lent(id) {
            return Err(ErrorCategory::BorrowConflict);
        }
        self.fresh.temporaries.remove(&id.0);
        match issuer {
            FreshHolder::Lease(lease) => {
                if let Some(record) = self.fresh.leases.get_mut(&lease) {
                    record.temporaries.retain(|&t| t != id);
                }
            }
            FreshHolder::Default(pid) => {
                if let Some(record) = self.fresh.defaults.get_mut(&pid.0) {
                    record.temporaries.retain(|&t| t != id);
                }
            }
        }
        self.invalidate(id);
        self.free_footprint(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Access;
    use crate::grants::{GrantRefusal, SlotProbe};
    use mt_core::{ActorId, Oop};

    struct World {
        t: AuthorityTables,
        region: RegionId,
        root: SubdivisionId,
        owner: AuthorityContext,
    }

    /// A region of process 1 with a registered subregion, as the owner sees it.
    fn world() -> World {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(region).0);
        let owner = AuthorityContext::new(1, region, root);
        World {
            t,
            region,
            root,
            owner,
        }
    }

    fn lease(slot: u32) -> LeaseIdx {
        LeaseIdx::new(slot, 0)
    }

    /// The context of holder `pid` (its own home elsewhere) with `leases`.
    fn holder(pid: u64, leases: &[LeaseIdx]) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, RegionId(77), SubdivisionId(77));
        ctx.leases = leases.to_vec();
        ctx
    }

    impl World {
        /// Validates, reserves and installs `requests` issued by `issuer` under leases
        /// `first..`, the installation under the allocation guard (B.3: allocation-free on the
        /// reserved capacity).
        fn accept(
            &mut self,
            issuer: &AuthorityContext,
            mut requests: Vec<AllocationGrantRequest>,
            first: u32,
        ) -> Result<Vec<(LeaseIdx, SubdivisionId)>, AllocationRefusal> {
            self.t.validate_allocations(issuer, &mut requests, &[])?;
            self.t.reserve_allocations(&requests).unwrap();
            let leases: Vec<LeaseIdx> = (0..requests.len() as u32)
                .map(|i| lease(first + i))
                .collect();
            {
                let _zone = mt_core::NoAllocZone::enter();
                self.t.install_allocations(&mut requests, &leases);
            }
            Ok(leases
                .into_iter()
                .zip(requests.iter().map(|r| r.fresh.unwrap()))
                .collect())
        }
    }

    #[test]
    fn fresh_storage_admits_its_holder_only() {
        // C.2, B.4 step 2 (§4.21.5): the holder reaches its fresh storage, writes validated for
        // the destination's domain; the destination owner, another child and a process naming the
        // lease without holding it are refused; the region's existing storage stays the owner's
        // alone (§4.21.6, F-34.3-097).
        let mut w = world();
        let owner = w.owner.clone();
        let accepted = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap();
        let (l, fresh) = accepted[0];
        assert_eq!(w.t.subdivision(fresh.tag()).unwrap().parent, Some(w.root));
        assert_eq!(
            w.t.subdivision(fresh.tag()).unwrap().kind,
            SubdivisionKind::Fresh(l)
        );
        assert_eq!(w.t.region_of_tag(fresh.tag()), Some(w.region));
        let child = holder(7, &[l]);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&child, fresh.tag(), op),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            assert_eq!(
                w.t.verdict(&owner, fresh.tag(), op),
                Err(AccessFault::Suspended),
                "the destination owner is excluded while the lease lives: suspended (ADR-019 I.1)"
            );
            assert_eq!(
                w.t.verdict(&holder(8, &[l]), fresh.tag(), op),
                Err(AccessFault::Ownership),
                "a lease index in another process's context grants nothing"
            );
            assert_eq!(
                w.t.verdict(&holder(7, &[]), fresh.tag(), op),
                Err(AccessFault::Ownership),
                "the holder's pid without the lease in its context"
            );
            assert_eq!(
                w.t.verdict(&child, w.root.tag(), op),
                Err(AccessFault::Ownership),
                "the lease grants nothing over the region's existing members"
            );
            assert_eq!(w.t.verdict(&owner, w.root.tag(), op), Ok(Verdict::Owner));
        }
        assert_eq!(
            w.t.fresh_storage_of(fresh.tag()),
            Some((l, Domain::Process(1)))
        );
        assert_eq!(w.t.fresh_storage_of(w.root.tag()), None);
        assert!(
            w.t.region_has_grants(w.region),
            "the region does not retire"
        );
        assert!(!w.t.in_returned_lease(&child, fresh.tag()), "still live");
        let record = w.t.allocation_lease(l).unwrap().clone();
        assert_eq!(
            (
                record.region,
                record.holder,
                record.delegable,
                record.parent
            ),
            (w.region, Pid(7), true, None)
        );
        // The return (B.6): the grant goes, the lease consolidates into the region.
        let removed = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l).unwrap()
        };
        assert_eq!(removed.kind, LeaseKind::Allocation);
        assert_eq!(w.t.allocation_lease(l), None);
        assert_eq!(w.t.live_fresh_lease(fresh), None);
        // §4.21.9: only the former holder gave this storage back, and none beside it.
        assert!(w.t.in_returned_lease(&child, fresh.tag()));
        assert!(!w.t.in_returned_lease(&child, w.root.tag()));
        assert!(!w.t.in_returned_lease(&owner, fresh.tag()));
        for op in [Access::Read, Access::Write] {
            assert_eq!(w.t.verdict(&owner, fresh.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&child, fresh.tag(), op),
                Err(AccessFault::Ownership)
            );
        }
        assert_eq!(
            w.t.subdivision(fresh.tag()).unwrap().parent,
            Some(w.root),
            "nothing is re-parented: the subdivision stays where acceptance put it"
        );
        assert!(!w.t.region_has_grants(w.region));
    }

    #[test]
    fn siblings_receive_distinct_fresh_footprints_that_exclude_each_other() {
        // §4.21.6, F-34.3-099: one plan, two holders, two fresh subdivisions; neither reaches the
        // other's storage.
        let mut w = world();
        let owner = w.owner.clone();
        let accepted = w
            .accept(
                &owner,
                vec![
                    AllocationGrantRequest::into(Pid(7), w.region),
                    AllocationGrantRequest::into(Pid(8), w.region),
                ],
                0,
            )
            .unwrap();
        let ((l1, f1), (l2, f2)) = (accepted[0], accepted[1]);
        assert_ne!(f1, f2);
        let (c1, c2) = (holder(7, &[l1]), holder(8, &[l2]));
        assert_eq!(
            w.t.verdict(&c1, f1.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Process(1)))
        );
        assert_eq!(
            w.t.verdict(&c2, f1.tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert_eq!(
            w.t.verdict(&c1, f2.tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert_eq!(w.t.allocation_lease_count(), 2);
    }

    #[test]
    fn acceptance_checks_the_destination_and_the_whole_region_grants() {
        // C.1 (§4.21.2, §4.21.6; F-34.3-100): eligibility and the issuer's authority first, then
        // the grants that forbid growth; a refusal installs nothing.
        let mut w = world();
        let owner = w.owner.clone();
        let mut stranger = vec![AllocationGrantRequest::into(Pid(7), w.region)];
        let refusal =
            w.t.validate_allocations(&holder(5, &[]), &mut stranger, &[])
                .unwrap_err();
        assert_eq!(
            refusal.kind,
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError)
        );
        let shared = w.t.shared_region();
        let mut into_shared = vec![AllocationGrantRequest::into(Pid(7), shared)];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut into_shared, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError),
            "the shared region is never a destination"
        );
        let mut nowhere = vec![AllocationGrantRequest::into(Pid(7), RegionId(999))];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut nowhere, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError)
        );
        // A sealed destination.
        let sealed_region = w.t.create_region(Domain::Process(1));
        w.t.seal(1, sealed_region).unwrap();
        let mut into_sealed = vec![AllocationGrantRequest::into(Pid(7), sealed_region)];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut into_sealed, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::RegionSealed)
        );
        // Whole-region grants: read-only to anyone, exclusive to another holder.
        let whole = w.t.whole_region_footprint(1, w.region).unwrap();
        let (region, root) = (w.region, w.root);
        let borrow = |kind, holder| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint: whole,
            region: Some(region),
            coverage: Coverage::Subtree(root),
            holder: Pid(holder),
            parent: None,
            manager: false,
        };
        for (kind, to) in [(LeaseKind::ReadOnly, 7), (LeaseKind::Exclusive, 8)] {
            let mut plan = vec![AllocationGrantRequest::into(Pid(7), w.region)];
            assert_eq!(
                w.t.validate_allocations(&owner, &mut plan, &[borrow(kind, to)])
                    .unwrap_err()
                    .kind,
                AllocationRefusalKind::Category(ErrorCategory::InvalidFootprint),
                "the same plan's {kind:?} whole-region borrow to {to}"
            );
        }
        let mut same_holder = vec![AllocationGrantRequest::into(Pid(7), w.region)];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut same_holder, &[borrow(LeaseKind::Exclusive, 7)]),
            Ok(()),
            "an exclusive grant to the same child may cover existing storage (§4.21.6)"
        );
        let mut live = vec![borrow(LeaseKind::ReadOnly, 9)];
        w.t.reserve_grants(&live);
        w.t.install_grants(&owner, &mut live, &[lease(40)]).unwrap();
        let mut later = vec![AllocationGrantRequest::into(Pid(7), w.region)];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut later, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::BorrowConflict),
            "a live read-only whole-region grant forbids growth"
        );
        w.t.remove_grant(lease(40)).unwrap();
        assert_eq!(w.t.validate_allocations(&owner, &mut later, &[]), Ok(()));
        assert_eq!(w.t.allocation_lease_count(), 0, "nothing was installed");
        // A live allocation lease in turn refuses an overlapping whole-region borrow (B.3), but a
        // subregion's is compatible: the fresh subdivision lies outside it.
        let (_, _) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let mut whole_borrow = vec![borrow(LeaseKind::ReadOnly, 9)];
        let GrantRefusal { category, .. } =
            w.t.validate_grants(&owner, &mut whole_borrow)
                .verdict
                .unwrap_err();
        assert_eq!(category, ErrorCategory::BorrowConflict);
        let (sub, footprint) = w.t.register_subregion(1, w.root).unwrap();
        let mut narrow = vec![GrantRequest {
            footprint,
            coverage: Coverage::Subtree(sub),
            ..borrow(LeaseKind::Exclusive, 9)
        }];
        assert_eq!(w.t.validate_grants(&owner, &mut narrow).verdict, Ok(()));
    }

    #[test]
    fn whole_region_grants_alone_exclude_from_growth() {
        // §4.12.2, §4.21.6 (F-34.3-541): a read-only whole-region grant excludes everyone from
        // allocating into the region, its holder too, an exclusive one everyone but its holder, a
        // narrower one and an allocation lease nobody. The owner allocates again once it returned.
        let mut w = world();
        let owner = w.owner.clone();
        let (region, root) = (w.region, w.root);
        let whole = w.t.whole_region_footprint(1, region).unwrap();
        let (sub, narrow) = w.t.register_subregion(1, root).unwrap();
        let grant = |kind, footprint, covered| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(covered),
            holder: Pid(9),
            parent: None,
            manager: false,
        };
        for (kind, footprint, covered, owner_out, holder_out) in [
            (LeaseKind::ReadOnly, whole, root, true, true),
            (LeaseKind::Exclusive, whole, root, true, false),
            (LeaseKind::ReadOnly, narrow, sub, false, false),
            (LeaseKind::Exclusive, narrow, sub, false, false),
        ] {
            assert!(!w.t.growth_excluded(region, Pid(1)));
            let mut live = vec![grant(kind, footprint, covered)];
            w.t.reserve_grants(&live);
            w.t.install_grants(&owner, &mut live, &[lease(40)]).unwrap();
            assert_eq!(
                (
                    w.t.growth_excluded(region, Pid(1)),
                    w.t.growth_excluded(region, Pid(9))
                ),
                (owner_out, holder_out),
                "{kind:?} over {covered:?}"
            );
            w.t.remove_grant(lease(40)).unwrap();
        }
        w.accept(
            &owner,
            vec![AllocationGrantRequest::into(Pid(7), region)],
            0,
        )
        .unwrap();
        assert!(!w.t.growth_excluded(region, Pid(1)), "an allocation lease");
    }

    #[test]
    fn a_turn_issues_leases_into_its_actors_regions() {
        // ADR-018 H, §4.21.2: the turn's principal owns the actor's regions; the same pid outside
        // the turn does not.
        let mut t = AuthorityTables::new();
        let actor = ActorId::new(3, 0);
        let home = t.create_region(Domain::Actor(actor));
        let root = SubdivisionId(t.root_tag(home).0);
        let turn = AuthorityContext::for_turn(4, home, root, actor);
        let mut requests = vec![AllocationGrantRequest::into(Pid(9), home)];
        assert_eq!(t.validate_allocations(&turn, &mut requests, &[]), Ok(()));
        let plain = AuthorityContext::new(4, home, root);
        assert_eq!(
            t.validate_allocations(&plain, &mut requests, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError)
        );
        t.reserve_allocations(&requests).unwrap();
        t.install_allocations(&mut requests, &[lease(0)]);
        let fresh = requests[0].fresh.unwrap();
        assert_eq!(
            t.verdict(&holder(9, &[lease(0)]), fresh.tag(), Access::Write),
            Ok(Verdict::Lease(Domain::Actor(actor))),
            "stores under the lease are validated for the actor's domain"
        );
        assert_eq!(
            t.verdict(&turn, fresh.tag(), Access::Read),
            Err(AccessFault::Suspended),
            "the turn owns the destination: its authority is suspended (ADR-019 I.1)"
        );
        assert_eq!(
            t.verdict(&plain, fresh.tag(), Access::Read),
            Err(AccessFault::Ownership),
            "the same pid outside the turn has none"
        );
    }

    #[test]
    fn acceptance_spends_a_tag_credit_per_lease() {
        // D.2, G.3: a credit per lease at reservation, turned into the fresh subdivision's tag
        // at acceptance; a refused plan hands its credits back.
        let mut w = world();
        let owner = w.owner.clone();
        let before = w.t.tag_budget();
        let mut requests = vec![
            AllocationGrantRequest::into(Pid(7), w.region),
            AllocationGrantRequest::into(Pid(8), w.region),
        ];
        w.t.validate_allocations(&owner, &mut requests, &[])
            .unwrap();
        w.t.reserve_allocations(&requests).unwrap();
        assert_eq!(w.t.tag_budget().credits, before.credits + 2);
        assert_eq!(w.t.tag_budget().available(), before.available() - 2);
        w.t.release_allocations(&requests);
        assert_eq!(w.t.tag_budget(), before);
        w.t.reserve_allocations(&requests).unwrap();
        w.t.install_allocations(&mut requests, &[lease(0), lease(1)]);
        let after = w.t.tag_budget();
        assert_eq!(
            (after.issued, after.credits),
            (before.issued + 2, before.credits)
        );
        assert_eq!(after.available(), before.available() - 2);
    }

    #[test]
    fn allocation_grants_hold_no_oops() {
        // B.2: a fresh coverage is ids only; tracing the tables visits nothing of it.
        let mut w = world();
        let owner = w.owner.clone();
        w.accept(
            &owner,
            vec![AllocationGrantRequest::into(Pid(7), w.region)],
            0,
        )
        .unwrap();
        let mut seen = Vec::new();
        mt_heap::Roots::trace(&mut w.t, mt_heap::Visit::Read, &mut |oop: &mut Oop| {
            seen.push(*oop)
        });
        assert!(seen.iter().all(|o| o.is_null()), "{seen:?}");
    }

    /// The kind of `requests`' refusal when `issuer` asks for them.
    fn refused(
        w: &World,
        issuer: &AuthorityContext,
        mut requests: Vec<AllocationGrantRequest>,
    ) -> AllocationRefusalKind {
        w.t.validate_allocations(issuer, &mut requests, &[])
            .unwrap_err()
            .kind
    }

    #[test]
    fn redelegation_needs_a_delegable_source_and_its_holder() {
        // C.1, A9.3 (§4.22.2–4.22.4): a descendant hangs its fresh subdivision under its
        // source's, at any depth and for any number of siblings; a nondelegable source
        // redelegates nothing (`OwnershipError` before acceptance), and only the source's
        // designated holder may redelegate it — a copied index is unusable (F-34.3-160). A quota
        // or a restriction belongs to the owner's request.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (l2, f2) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(8), l1)], 1)
            .unwrap()[0];
        let record = w.t.allocation_lease(l2).unwrap().clone();
        assert_eq!(
            (record.delegable, record.parent, record.region),
            (true, Some(l1), w.region)
        );
        assert_eq!(w.t.subdivision(f2.tag()).unwrap().parent, Some(f1));
        // A sibling of l2.
        let (l2b, _) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(9), l1)], 2)
            .unwrap()[0];
        assert!(w.t.allocation_lease(l2b).unwrap().delegable);
        // Below l2, then below that: no depth runs out.
        let g = holder(8, &[l2]);
        let (l3, f3) = w
            .accept(&g, vec![AllocationGrantRequest::from_lease(Pid(10), l2)], 3)
            .unwrap()[0];
        assert_eq!(w.t.subdivision(f3.tag()).unwrap().parent, Some(f2));
        let (_, f4) = w
            .accept(
                &holder(10, &[l3]),
                vec![AllocationGrantRequest::from_lease(Pid(12), l3)],
                4,
            )
            .unwrap()[0];
        assert_eq!(w.t.subdivision(f4.tag()).unwrap().parent, Some(f3));
        // A nondelegable lease of the owner.
        let (l5, _) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(13), w.region).nondelegable()],
                5,
            )
            .unwrap()[0];
        assert!(!w.t.allocation_lease(l5).unwrap().delegable);
        assert_eq!(
            refused(
                &w,
                &holder(13, &[l5]),
                vec![AllocationGrantRequest::from_lease(Pid(14), l5)]
            ),
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError),
            "a nondelegable lease redelegates nothing"
        );
        assert_eq!(
            refused(
                &w,
                &b,
                vec![AllocationGrantRequest::from_lease(Pid(11), l1).nondelegable()]
            ),
            AllocationRefusalKind::InvalidArgument,
            "a restriction belongs to the owner's request"
        );
        assert_eq!(
            refused(
                &w,
                &holder(99, &[l1]),
                vec![AllocationGrantRequest::from_lease(Pid(11), l1)]
            ),
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError),
            "a copied lease index is not its holder's authority"
        );
        assert_eq!(
            refused(
                &w,
                &holder(7, &[]),
                vec![AllocationGrantRequest::from_lease(Pid(11), l1)]
            ),
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError),
            "the holder's pid without the lease in its context"
        );
        assert_eq!(
            refused(
                &w,
                &b,
                vec![AllocationGrantRequest::from_lease(Pid(11), l1).with_quota(10)]
            ),
            AllocationRefusalKind::InvalidArgument
        );
        assert_eq!(
            refused(
                &w,
                &owner,
                vec![AllocationGrantRequest::from_lease(Pid(11), l1)]
            ),
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError),
            "the destination's owner holds no lease to redelegate"
        );
        // A returned source redelegates nothing.
        w.t.remove_grant(l3).unwrap();
        assert_eq!(
            refused(
                &w,
                &holder(10, &[l3]),
                vec![AllocationGrantRequest::from_lease(Pid(11), l3)]
            ),
            AllocationRefusalKind::Category(ErrorCategory::OwnershipError)
        );
    }

    #[test]
    fn fresh_storage_consolidates_into_the_issuing_lease_then_into_the_region() {
        // C.4, §4.22.5–4.22.6 (F-34.3-161 to F-34.3-165): while a lease tree lives every fresh
        // subdivision admits its own holder alone — the issuer is excluded from its descendants'
        // storage, a descendant from its issuer's and a sibling from a sibling's —; a returned
        // descendant's storage consolidates into its issuer's, and only the outermost return gives
        // the destination owner the whole surviving footprint. ADR-019 I.1 tells the exclusions
        // apart: the issuer and the owner, who regain the storage when the leases beneath them
        // return, are suspended (AccessSuspended); a descendant and a sibling, who never would,
        // have no authority (OwnershipError).
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let tree = w
            .accept(
                &b,
                vec![
                    AllocationGrantRequest::from_lease(Pid(8), l1),
                    AllocationGrantRequest::from_lease(Pid(9), l1),
                ],
                1,
            )
            .unwrap();
        let ((l2, f2), (l3, f3)) = (tree[0], tree[1]);
        let (g, s) = (holder(8, &[l2]), holder(9, &[l3]));
        let admits = |w: &World, ctx: &AuthorityContext, f: SubdivisionId| {
            [Access::Read, Access::Write]
                .iter()
                .all(|&op| w.t.verdict(ctx, f.tag(), op).is_ok())
        };
        let refused = |w: &World, ctx: &AuthorityContext, f: SubdivisionId, fault| {
            [Access::Read, Access::Write]
                .iter()
                .all(|&op| w.t.verdict(ctx, f.tag(), op) == Err(fault))
        };
        let excluded = |w: &World, ctx: &AuthorityContext, f: SubdivisionId| {
            refused(w, ctx, f, AccessFault::Ownership)
        };
        let suspended = |w: &World, ctx: &AuthorityContext, f: SubdivisionId| {
            refused(w, ctx, f, AccessFault::Suspended)
        };
        assert!(admits(&w, &b, f1) && admits(&w, &g, f2) && admits(&w, &s, f3));
        assert!(
            suspended(&w, &b, f2),
            "the issuer is excluded from a live descendant's storage, which it regains at its return"
        );
        assert!(
            excluded(&w, &g, f1),
            "a descendant gets nothing of its issuer's (§4.22.5)"
        );
        assert!(
            excluded(&w, &s, f2) && excluded(&w, &g, f3),
            "siblings exclude each other"
        );
        for f in [f1, f2, f3] {
            assert!(suspended(&w, &owner, f));
        }
        // The descendant returns: its storage consolidates into its issuer's lease.
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l2).unwrap();
        }
        assert!(
            admits(&w, &b, f2),
            "consolidated into the issuing lease (F-34.3-164)"
        );
        assert!(excluded(&w, &g, f2) && excluded(&w, &s, f2));
        assert!(
            suspended(&w, &owner, f2),
            "the owner waits for the outermost return"
        );
        assert_eq!(w.t.fresh_storage_of(f2.tag()).map(|(l, _)| l), Some(l1));
        // The other descendant, then the outermost lease.
        w.t.remove_grant(l3).unwrap();
        assert!(admits(&w, &b, f3));
        w.t.remove_grant(l1).unwrap();
        for f in [f1, f2, f3] {
            assert!(
                admits(&w, &owner, f),
                "the whole surviving footprint (F-34.3-165)"
            );
            assert!(excluded(&w, &b, f));
            assert_eq!(w.t.fresh_storage_of(f.tag()), None);
        }
        // Nothing moved: every fresh subdivision still hangs where its acceptance put it.
        assert_eq!(w.t.subdivision(f2.tag()).unwrap().parent, Some(f1));
        assert_eq!(w.t.subdivision(f1.tag()).unwrap().parent, Some(w.root));
        assert_eq!(w.t.allocation_lease_count(), 0);
    }

    #[test]
    fn temporary_footprints_cover_the_lease_s_current_fresh_storage_all_or_none() {
        // C.7, §4.23.2–4.23.4, §4.23.6 (F-34.3-134, F-34.3-137): the holder alone establishes
        // temporary footprints, over its lease's current fresh storage only — consolidated
        // storage included, the region's members and a live descendant's storage excluded —,
        // pairwise disjoint, all or none; they are no registrations, and they die with the lease
        // without migrating to its issuer.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (l2, f2) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(8), l1)], 1)
            .unwrap()[0];
        let (buffer, hash) = (Oop::small_integer(500).unwrap(), 0x50);
        let check = |w: &World, ctx: &AuthorityContext, tag: Tag| {
            w.t.check_temporaries(ctx, FreshHolder::Lease(l1), buffer, tag, hash, &[(0, 4)])
        };
        assert_eq!(
            check(&w, &holder(9, &[l1]), f1.tag()),
            Err(ErrorCategory::OwnershipError),
            "the holder only"
        );
        assert_eq!(
            check(&w, &b, w.root.tag()),
            Err(ErrorCategory::InvalidFootprint),
            "pre-existing destination storage is not fresh storage (§4.23.2)"
        );
        assert_eq!(
            check(&w, &b, f2.tag()),
            Err(ErrorCategory::InvalidFootprint),
            "a live descendant's storage is its own (§4.23.3)"
        );
        assert_eq!(
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l1),
                buffer,
                f1.tag(),
                hash,
                &[(0, 4), (3, 4)]
            ),
            Err(ErrorCategory::InvalidFootprint),
            "overlapping ranges"
        );
        assert_eq!(w.t.temporary_footprint_count(), 0, "nothing established");
        let ids =
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l1),
                buffer,
                f1.tag(),
                hash,
                &[(0, 4), (4, 4), (NAMED_SLOTS, 1)],
            )
            .unwrap();
        assert_eq!(ids.len(), 3);
        assert_eq!(w.t.temporary_footprint_count(), 3);
        for &id in &ids {
            assert_eq!(w.t.temporary_lease_of(id), Some(l1));
            assert!(w.t.footprint_is_valid(id));
            assert_eq!(
                w.t.unregister(1, id),
                Err(ErrorCategory::InvalidFootprint),
                "never a registration"
            );
        }
        // A returned descendant's storage is the issuer's current fresh storage (§4.23.3).
        w.t.remove_grant(l2).unwrap();
        assert_eq!(check(&w, &b, f2.tag()), Ok(w.region));
        // The lease's end invalidates and frees its temporaries; nothing migrates (§4.23.6).
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l1).unwrap();
        }
        for &id in &ids {
            assert!(!w.t.footprint_is_valid(id));
            assert_eq!(w.t.temporary_lease_of(id), None);
            assert!(w.t.footprint(id).is_none(), "the record is freed");
        }
        assert_eq!(w.t.temporary_footprint_count(), 0);
    }

    #[test]
    fn a_lent_temporary_footprint_suspends_the_builder_there_only() {
        // C.7, B.4 step 4, §4.23.5 (F-34.3-136): the builder lends a range of a fresh buffer and
        // a named slot of a fresh node to two workers, under its allocation lease (the parent of
        // their leases). Each worker reaches its slots only; the builder is suspended on the lent
        // slots — and on a whole-object access touching one — and keeps the rest; a lent
        // footprint cannot be released, an unlent one can; once the borrows return, the lease's
        // end frees what is left.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (buffer, hash) = (Oop::small_integer(600).unwrap(), 0x60);
        let (node, node_hash) = (Oop::small_integer(601).unwrap(), 0x61);
        let ranges =
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l1),
                buffer,
                f1.tag(),
                hash,
                &[(0, 3), (3, 3)],
            )
            .unwrap();
        let slots =
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l1),
                node,
                f1.tag(),
                node_hash,
                &[(NAMED_SLOTS + 1, 1)],
            )
            .unwrap();
        let lend = |footprint, target, hash, first, len, to| GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(w.region),
            coverage: Coverage::Range {
                target,
                hash,
                first,
                len,
                layout: 0,
                sub: f1,
            },
            holder: Pid(to),
            parent: None,
            manager: false,
        };
        let mut requests = vec![
            lend(ranges[0], buffer, hash, 0, 3, 8),
            lend(slots[0], node, node_hash, NAMED_SLOTS + 1, 1, 9),
        ];
        assert_eq!(
            w.t.validate_grants(&holder(99, &[l1]), &mut requests.clone())
                .verdict,
            Err(GrantRefusal {
                category: ErrorCategory::OwnershipError,
                request: 0,
                reason: "only the owner of the footprint's region, the manager of the shared storage or shared region or the holder of a lease that may delegate it can lend it",
                local: None,
            }),
            "a temporary footprint is lent by its lease's holder"
        );
        w.t.validate_grants(&b, &mut requests).verdict.unwrap();
        assert_eq!(
            requests[0].parent,
            Some(l1),
            "a child of the allocation lease"
        );
        w.t.reserve_grants(&requests);
        w.t.install_grants(&b, &mut requests, &[lease(10), lease(11)])
            .unwrap();
        let (worker8, worker9) = (holder(8, &[lease(10)]), holder(9, &[lease(11)]));
        let at = |w: &World, ctx: &AuthorityContext, target, hash, first, len, named, op| {
            w.t.verdict_at(ctx, f1.tag(), op, || {
                Some(SlotProbe {
                    target,
                    hash,
                    first,
                    len,
                    named,
                })
            })
            .verdict
            .is_ok()
        };
        for op in [Access::Read, Access::Write] {
            // The buffer: slots 0-2 lent to worker 8.
            assert!(
                !at(&w, &b, buffer, hash, 1, 1, false, op),
                "the builder's alias"
            );
            assert!(
                at(&w, &b, buffer, hash, 4, 1, false, op),
                "outside the lent range"
            );
            assert!(
                !at(&w, &b, buffer, hash, 0, 6, false, op),
                "a bulk access over it"
            );
            assert!(at(&w, &worker8, buffer, hash, 0, 3, false, op));
            assert!(
                !at(&w, &worker8, buffer, hash, 3, 1, false, op),
                "its range only"
            );
            // The node: named slot 1 lent to worker 9.
            assert!(!at(&w, &b, node, node_hash, NAMED_SLOTS + 1, 1, false, op));
            assert!(at(&w, &b, node, node_hash, NAMED_SLOTS, 1, false, op));
            assert!(
                !at(&w, &b, node, node_hash, 0, 0, true, op),
                "a whole-node access touches the lent slot"
            );
            assert!(at(
                &w,
                &worker9,
                node,
                node_hash,
                NAMED_SLOTS + 1,
                1,
                false,
                op
            ));
            assert!(!at(
                &w,
                &worker9,
                node,
                node_hash,
                NAMED_SLOTS,
                1,
                false,
                op
            ));
            assert!(
                !at(&w, &worker9, buffer, hash, 0, 1, false, op),
                "nor the other"
            );
        }
        // ADR-019 I.1 (F-34.3-136): the builder's alias into a range it lent is suspended — its
        // allocation lease is its authority there —, and so is the destination owner's into the
        // live lease's storage; a worker beyond its own range has no authority at all.
        let class = |w: &World, ctx: &AuthorityContext, first, len| {
            w.t.verdict_at(ctx, f1.tag(), Access::Write, || {
                Some(SlotProbe {
                    target: buffer,
                    hash,
                    first,
                    len,
                    named: false,
                })
            })
            .verdict
        };
        assert_eq!(class(&w, &b, 1, 1), Err(AccessFault::Suspended));
        assert_eq!(
            class(&w, &b, 0, 6),
            Err(AccessFault::Suspended),
            "a bulk access over a lent slot"
        );
        assert_eq!(class(&w, &owner, 4, 1), Err(AccessFault::Suspended));
        assert_eq!(
            class(&w, &worker8, 3, 1),
            Err(AccessFault::Ownership),
            "beyond the worker's range"
        );
        assert_eq!(class(&w, &worker9, 0, 1), Err(AccessFault::Ownership));
        // Release: never while lent, nor by another process; an unlent one goes.
        assert_eq!(
            w.t.release_temporary(&b, ranges[0]),
            Err(ErrorCategory::BorrowConflict)
        );
        assert_eq!(
            w.t.release_temporary(&holder(99, &[l1]), ranges[1]),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(w.t.release_temporary(&b, ranges[1]), Ok(()));
        assert!(!w.t.footprint_is_valid(ranges[1]));
        assert_eq!(
            w.t.release_temporary(&b, ranges[1]),
            Err(ErrorCategory::InvalidFootprint),
            "once"
        );
        // The borrows return first (they are the lease's children), then the lease itself.
        w.t.remove_grant(lease(10)).unwrap();
        w.t.remove_grant(lease(11)).unwrap();
        assert!(at(&w, &b, buffer, hash, 1, 1, false, Access::Write));
        w.t.remove_grant(l1).unwrap();
        assert_eq!(w.t.temporary_footprint_count(), 0);
        assert!(!w.t.footprint_is_valid(ranges[0]) && !w.t.footprint_is_valid(slots[0]));
    }

    #[test]
    fn a_dead_temporary_descriptor_is_invalid_whoever_lends_it() {
        // §4.23.6-4.23.7 (F-34.3-137; slice A8.5): once its issuing lease returned, or its
        // holder released it, a temporary descriptor is InvalidFootprint for every issuer — the
        // ancestor holding the consolidated storage, the destination's owner, a stranger —,
        // checked before the issuer's authority. A live one keeps B.3's issuer-first order, and
        // so does every other footprint: a freed registration lent by a non-owner stays
        // OwnershipError.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, _) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (l2, f2) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(8), l1)], 1)
            .unwrap()[0];
        let c = holder(8, &[l2]);
        let stranger = holder(99, &[]);
        let (buffer, hash) = (Oop::small_integer(700).unwrap(), 0x70);
        let ids =
            w.t.establish_temporaries(
                &c,
                FreshHolder::Lease(l2),
                buffer,
                f2.tag(),
                hash,
                &[(0, 2), (2, 2)],
            )
            .unwrap();
        assert!(ids.iter().all(|&id| w.t.was_temporary(id)));
        let lend = |footprint, first| GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(w.region),
            coverage: Coverage::Range {
                target: buffer,
                hash,
                first,
                len: 2,
                layout: 0,
                sub: f2,
            },
            holder: Pid(9),
            parent: None,
            manager: false,
        };
        let category = |w: &World, issuer: &AuthorityContext, request: GrantRequest| {
            w.t.validate_grants(issuer, &mut [request])
                .verdict
                .map_err(|r| r.category)
        };
        // Alive: the issuer first, as for any footprint.
        assert_eq!(
            category(&w, &stranger, lend(ids[0], 0)),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(category(&w, &c, lend(ids[0], 0)), Ok(()));
        // Released by its holder: invalid at once, whoever lends it.
        w.t.release_temporary(&c, ids[1]).unwrap();
        for issuer in [&c, &stranger] {
            assert_eq!(
                category(&w, issuer, lend(ids[1], 2)),
                Err(ErrorCategory::InvalidFootprint)
            );
        }
        // The descendant's lease returns: its descriptor dies with it and does not migrate to l1,
        // whose holder describes the consolidated buffer anew and lends that (§4.23.3).
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l2).unwrap();
        }
        for issuer in [&b, &owner, &stranger] {
            assert_eq!(
                category(&w, issuer, lend(ids[0], 0)),
                Err(ErrorCategory::InvalidFootprint),
                "the dead descriptor, lent by {}",
                issuer.pid
            );
        }
        let anew =
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l1),
                buffer,
                f2.tag(),
                hash,
                &[(0, 2)],
            )
            .unwrap();
        assert_eq!(category(&w, &b, lend(anew[0], 0)), Ok(()));
        // Any other footprint keeps the order: a registration its owner unregistered is
        // OwnershipError for a non-owner and InvalidFootprint for the owner.
        let registration = w.t.add_footprint(
            w.region,
            crate::tables::FootprintKind::Range {
                object_hash: 0x71,
                first: 0,
                len: 2,
                layout_ver: 0,
            },
        );
        w.t.unregister(1, registration).unwrap();
        assert!(!w.t.was_temporary(registration));
        assert_eq!(
            category(&w, &stranger, lend(registration, 0)),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            category(&w, &owner, lend(registration, 0)),
            Err(ErrorCategory::InvalidFootprint)
        );
    }

    /// Creates the fresh subdivision of `holder`'s default allocation lease under `parent`, from a
    /// credit reserved first (A9.1, as the interpreter's lazy creation does).
    fn default_sub(w: &mut World, holder: u64, parent: SubdivisionId) -> SubdivisionId {
        w.t.reserve_tag_credits(1).unwrap();
        w.t.create_default_from_credit(Pid(holder), w.region, parent)
    }

    #[test]
    fn default_storage_admits_its_holder_as_its_owner_and_nobody_else() {
        // A9.1, B.4 step 2 (§4.3, §4.21.5): a structured child's default allocation lease admits
        // its holder with an ownership verdict — its own working storage, its writes not
        // validated —, refuses the destination's owner and a sibling, and once it ends the
        // storage consolidates into the region and its owner.
        let mut w = world();
        let root = w.root;
        let sub = default_sub(&mut w, 7, root);
        assert_eq!(
            w.t.subdivision(sub.tag()).unwrap().kind,
            SubdivisionKind::Default(Pid(7))
        );
        assert_eq!(w.t.subdivision(sub.tag()).unwrap().parent, Some(w.root));
        assert_eq!(w.t.default_sub_of(Pid(7)), Some(sub));
        let child = holder(7, &[]);
        let sibling = holder(8, &[]);
        for op in [Access::Read, Access::Write] {
            assert_eq!(w.t.verdict(&child, sub.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&w.owner, sub.tag(), op),
                Err(AccessFault::Suspended),
                "the destination's owner is excluded until the child settles (ADR-019 I.1)"
            );
            assert_eq!(
                w.t.verdict(&sibling, sub.tag(), op),
                Err(AccessFault::Ownership)
            );
        }
        assert_eq!(
            w.t.fresh_storage_of(sub.tag()),
            None,
            "no fill validation (A9.1)"
        );
        assert!(w.t.end_default(Pid(7)));
        assert!(!w.t.end_default(Pid(7)), "a default lease ends once");
        assert_eq!(w.t.default_sub_of(Pid(7)), None);
        for op in [Access::Read, Access::Write] {
            assert_eq!(w.t.verdict(&w.owner, sub.tag(), op), Ok(Verdict::Owner));
            assert_eq!(
                w.t.verdict(&child, sub.tag(), op),
                Err(AccessFault::Ownership)
            );
        }
    }

    #[test]
    fn a_default_lease_without_temporaries_ends_under_the_read_lock() {
        // A9.1, A9.6: a settling child ends its default allocation lease without the write lock
        // unless it issued temporary footprints; the storage consolidates exactly as by
        // `end_default`, and a second end changes nothing.
        let mut w = world();
        let root = w.root;
        let sub = default_sub(&mut w, 7, root);
        let other = default_sub(&mut w, 8, root);
        let buffer = Oop::from_raw(0x4000);
        w.t.establish_temporaries(
            &holder(8, &[]),
            FreshHolder::Default(Pid(8)),
            buffer,
            other.tag(),
            0x51,
            &[(0, 2)],
        )
        .unwrap();
        assert_eq!(w.t.live_default_lease_count(), 2);
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.end_default_shared(Pid(7), None), Some(true));
            assert_eq!(
                w.t.end_default_shared(Pid(7), None),
                Some(false),
                "ends once"
            );
            assert_eq!(
                w.t.end_default_shared(Pid(8), None),
                None,
                "temporary footprints need the write lock"
            );
            assert_eq!(
                w.t.end_default_shared(Pid(9), None),
                Some(false),
                "no record"
            );
        }
        assert_eq!(w.t.live_default_lease_count(), 1);
        assert_eq!(w.t.default_sub_of(Pid(7)), None);
        assert_eq!(
            w.t.verdict(&w.owner, sub.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&holder(7, &[]), sub.tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert!(w.t.end_default(Pid(8)));
        assert_eq!(w.t.live_default_lease_count(), 0);
    }

    #[test]
    fn an_ended_allocation_lease_records_the_clock_position_of_its_fresh_storage() {
        // §3.4.1, ADR-019 C.2: an explicit lease's return, a default lease's end under the read
        // lock and under the write lock each give the fresh storage back at the clock plus one, and
        // move the state of the grants over it for the attempts it refused (§4.14.2); a
        // transaction-local default lease does neither, so that the end of a closed child never
        // discards its own transaction's attempt, and a live one has no position.
        use crate::shared::{GVC, clock_lock};
        use std::sync::atomic::Ordering;
        let _clock = clock_lock();
        let mut w = world();
        let (owner, root) = (w.owner.clone(), w.root);
        GVC.fetch_add(1, Ordering::SeqCst);
        let position = GVC.load(Ordering::SeqCst) + 1;
        let since = |w: &World, sub: SubdivisionId| {
            [Access::Read, Access::Write].map(|op| w.t.returned_since(sub.tag(), op))
        };
        let (explicit, fresh) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(6), w.region)],
                0,
            )
            .unwrap()[0];
        let shared = default_sub(&mut w, 7, root);
        let exclusive = default_sub(&mut w, 8, root);
        let local = default_sub(&mut w, 9, root);
        assert!(w.t.set_default_class(
            Pid(9),
            GrantClass::TransactionLocal(mt_core::AttemptId(5)),
            None
        ));
        for sub in [fresh, shared, exclusive, local] {
            assert_eq!(since(&w, sub), [0, 0]);
        }
        use crate::grant_versions::{GrantSubject, versions};
        assert!(
            w.t.stripes
                .set(crate::orecs::StripeTable::default())
                .is_ok()
        );
        let state = |w: &World| {
            [fresh, shared, exclusive, local]
                .map(|sub| versions(&w.t, GrantSubject::Subdivision(sub.tag())))
        };
        let before = state(&w);
        w.t.remove_grant(explicit).unwrap();
        assert_eq!(since(&w, fresh), [position; 2]);
        assert_eq!(w.t.end_default_shared(Pid(7), None), Some(true));
        assert_eq!(since(&w, shared), [position; 2]);
        assert!(w.t.end_default(Pid(8)));
        assert_eq!(since(&w, exclusive), [position; 2]);
        assert_eq!(w.t.end_default_shared(Pid(9), None), Some(true));
        assert_eq!(since(&w, local), [0, 0]);
        let after = state(&w);
        for i in 0..3 {
            assert!((0..2).all(|op| after[i][op] > before[i][op]), "lease {i}");
        }
        assert_eq!(after[3], before[3], "the transaction's own");
        assert_eq!(
            since(&w, root),
            [0, 0],
            "the destination's own storage was never away"
        );
    }

    #[test]
    fn default_leases_nest_and_consolidate_into_their_invokers() {
        // A9.1, C.4 (§4.22.1, §4.22.5–4.22.6): a grandchild's default lease hangs beneath its
        // invoker's; while both live each holder alone reaches its own storage, the grandchild's
        // consolidates into the child's when it ends, and the whole into the region at last. The
        // child, who regains the grandchild's storage then, is suspended meanwhile (ADR-019
        // I.1); the grandchild has no authority over the child's.
        let mut w = world();
        let root = w.root;
        let c = default_sub(&mut w, 7, root);
        let g = default_sub(&mut w, 8, c);
        let (child, grandchild) = (holder(7, &[]), holder(8, &[]));
        assert_eq!(
            w.t.verdict(&grandchild, g.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&child, g.tag(), Access::Read),
            Err(AccessFault::Suspended)
        );
        assert_eq!(
            w.t.verdict(&grandchild, c.tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert!(
            w.t.default_covers(Pid(7), g),
            "beneath the child's own storage"
        );
        assert!(!w.t.default_covers(Pid(8), c));
        w.t.end_default(Pid(8));
        assert_eq!(
            w.t.verdict(&child, g.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&w.owner, g.tag(), Access::Read),
            Err(AccessFault::Suspended),
            "the child's lease still excludes the owner"
        );
        w.t.end_default(Pid(7));
        assert_eq!(
            w.t.verdict(&w.owner, g.tag(), Access::Write),
            Ok(Verdict::Owner)
        );
        assert_eq!(w.t.live_default_lease_count(), 0);
    }

    #[test]
    fn escaped_default_storage_survives_retirement_and_the_rest_retires() {
        // A9.1, G.3: an escape marks the default leases between the object and the target; at the
        // retirement batch a default subdivision that never escaped retires with its subtree,
        // its tags answering as a process's retired tags, and one that escaped stays.
        let mut w = world();
        let root = w.root;
        let c = default_sub(&mut w, 7, root);
        let g = default_sub(&mut w, 8, c);
        let quiet = default_sub(&mut w, 9, root);
        let quiet_child = default_sub(&mut w, 10, quiet);
        // The grandchild's object goes to the child (a result): only the grandchild escapes.
        w.t.note_escape(g.tag(), Some(c));
        assert!(
            w.t.default_lease(Pid(8))
                .unwrap()
                .escaped
                .load(Ordering::Acquire)
        );
        assert!(
            !w.t.default_lease(Pid(7))
                .unwrap()
                .escaped
                .load(Ordering::Acquire)
        );
        // The child's object goes to the owner's region: the child escapes.
        w.t.note_escape(c.tag(), None);
        assert!(
            w.t.default_lease(Pid(7))
                .unwrap()
                .escaped
                .load(Ordering::Acquire)
        );
        for pid in [8, 7, 10, 9] {
            w.t.end_default(Pid(pid));
        }
        assert_eq!(
            w.t.retire_defaults(&[7, 8, 9, 10]),
            2,
            "the quiet pair retires"
        );
        assert!(!w.t.has_default_leases());
        assert!(w.t.subdivision(c.tag()).is_some());
        assert!(w.t.subdivision(g.tag()).is_some());
        assert!(w.t.subdivision(quiet.tag()).is_none());
        assert!(w.t.subdivision(quiet_child.tag()).is_none());
        assert_eq!(
            w.t.retired_tag_kind(quiet.tag()),
            Some(crate::RetiredKind::Process)
        );
        assert_eq!(
            w.t.verdict(&w.owner, g.tag(), Access::Read),
            Ok(Verdict::Owner)
        );
        assert_eq!(
            w.t.verdict(&w.owner, quiet.tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert!(
            w.t.subdivision(w.root.tag()).unwrap().children.len() <= 2,
            "the root's list of children compacts"
        );
    }

    #[test]
    fn default_destinations_are_validated_and_counted_with_their_region() {
        // A9.1 (§4.21.2, §4.21.6): a sealed destination, a live whole-region grant and a
        // whole-region borrow of the same plan that is not the one child's refuse the children's
        // default leases; counted leases keep the region from retiring and refuse a later
        // whole-region borrow.
        let mut w = world();
        let owner = w.owner.clone();
        assert_eq!(
            w.t.validate_default_destination(w.region, &[Pid(7)], &[]),
            Ok(())
        );
        let sealed_region = w.t.create_region(Domain::Process(1));
        w.t.seal(1, sealed_region).unwrap();
        assert_eq!(
            w.t.validate_default_destination(sealed_region, &[Pid(7)], &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::RegionSealed)
        );
        let whole = w.t.whole_region_footprint(1, w.region).unwrap();
        let (region, root) = (w.region, w.root);
        let borrow = |kind, holder| GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint: whole,
            region: Some(region),
            coverage: Coverage::Subtree(root),
            holder: Pid(holder),
            parent: None,
            manager: false,
        };
        assert_eq!(
            w.t.validate_default_destination(
                w.region,
                &[Pid(7)],
                &[borrow(LeaseKind::Exclusive, 7)]
            ),
            Ok(()),
            "the one child's own exclusive whole-region borrow"
        );
        for (kind, children) in [
            (LeaseKind::ReadOnly, vec![Pid(7)]),
            (LeaseKind::Exclusive, vec![Pid(7), Pid(8)]),
        ] {
            assert_eq!(
                w.t.validate_default_destination(w.region, &children, &[borrow(kind, 7)])
                    .unwrap_err()
                    .kind,
                AllocationRefusalKind::Category(ErrorCategory::InvalidFootprint),
                "{kind:?} for {children:?}"
            );
        }
        assert!(w.t.add_default_leases(w.region, 2, false));
        assert_eq!(w.t.default_lease_count(w.region), 2);
        assert!(w.t.region_has_grants(w.region));
        let mut later = vec![borrow(LeaseKind::ReadOnly, 9)];
        assert_eq!(
            w.t.validate_grants(&owner, &mut later)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::BorrowConflict,
            "a whole-region borrow would cover the default leases' growth"
        );
        w.t.end_default_lease_of(w.region, false);
        w.t.end_default_lease_of(w.region, false);
        w.t.end_default_lease_of(w.region, false);
        assert_eq!(w.t.default_lease_count(w.region), 0, "never below zero");
        assert!(!w.t.region_has_grants(w.region));
        let mut live = vec![borrow(LeaseKind::ReadOnly, 9)];
        assert_eq!(w.t.validate_grants(&owner, &mut live).verdict, Ok(()));
        w.t.reserve_grants(&live);
        w.t.install_grants(&owner, &mut live, &[lease(40)]).unwrap();
        assert_eq!(
            w.t.validate_default_destination(w.region, &[Pid(7)], &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::Category(ErrorCategory::BorrowConflict)
        );
    }

    #[test]
    fn a_default_lease_issues_temporary_footprints_its_holder_alone_lends() {
        // A9.4, C.7 (§4.23.2–4.23.6): the holder of a default lease establishes temporary
        // footprints over an object of its default storage, lends them as their issuer — the
        // destination's owner may not —, and they die when the default lease ends.
        let mut w = world();
        let root = w.root;
        let sub = default_sub(&mut w, 7, root);
        let child = holder(7, &[]);
        let buffer = Oop::from_raw(0x4000);
        let issuer = FreshHolder::Default(Pid(7));
        assert_eq!(
            w.t.check_temporaries(&holder(8, &[]), issuer, buffer, sub.tag(), 0x51, &[(0, 2)]),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            w.t.check_temporaries(&child, issuer, buffer, w.root.tag(), 0x51, &[(0, 2)]),
            Err(ErrorCategory::InvalidFootprint),
            "only the default lease's own storage"
        );
        let ids =
            w.t.establish_temporaries(&child, issuer, buffer, sub.tag(), 0x51, &[(0, 2), (2, 2)])
                .unwrap();
        assert_eq!(w.t.temporary_issuer_of(ids[0]), Some(issuer));
        assert_eq!(w.t.temporary_lease_of(ids[0]), None);
        let lend = |id: FootprintId, holder: u64| GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint: id,
            region: Some(w.region),
            coverage: Coverage::Range {
                sub,
                target: buffer,
                hash: 0x51,
                first: 0,
                len: 2,
                layout: 0,
            },
            holder: Pid(holder),
            parent: None,
            manager: false,
        };
        let mut by_holder = vec![lend(ids[0], 20)];
        assert_eq!(w.t.validate_grants(&child, &mut by_holder).verdict, Ok(()));
        let mut by_owner = vec![lend(ids[0], 21)];
        assert_eq!(
            w.t.validate_grants(&w.owner, &mut by_owner)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::BorrowConflict
        );
        let mut by_stranger = vec![lend(ids[0], 22)];
        assert_eq!(
            w.t.validate_grants(&holder(9, &[]), &mut by_stranger)
                .verdict
                .unwrap_err()
                .category,
            ErrorCategory::OwnershipError
        );
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert!(w.t.end_default(Pid(7)));
        }
        assert_eq!(w.t.temporary_issuer_of(ids[0]), None);
        assert!(!w.t.footprint_is_valid(ids[1]));
    }

    #[test]
    fn transaction_local_fresh_storage_excludes_its_family_and_coordinates_outside() {
        // ADR-020 H.2, H.5, I.1, D.3 (slice WS-A10.2): a member's transaction-local allocation
        // lease — explicit, its grant of that class held for a position, or its default lease,
        // its record of that class — admits its holder as before; the parent, which owns the
        // destination and runs in the same transaction, meets OwnershipError decided by the
        // position the lease is held for, never AccessSuspended (ADR-019 I.1's class for an
        // ordinary grant); the owner outside the transaction meets the explicit lease's
        // coordination. Once the leases end the owner is admitted again.
        let mut w = world();
        let age = mt_core::AttemptId(40);
        let class = GrantClass::TransactionLocal(age);
        let scope = ScopeIdx::new(3, 1);
        let outside = w.owner.clone();
        let (l, fresh) = w
            .accept(
                &outside,
                vec![AllocationGrantRequest::into(Pid(7), w.region).of_class(class)],
                0,
            )
            .unwrap()[0];
        assert_eq!(w.t.grant(l).map(|g| g.class), Some(class));
        assert!(w.t.set_grant_position(l, scope, 2));
        assert!(w.t.has_local_exclusions());
        let mut member = holder(7, &[l]);
        member.enter_transaction(age);
        let mut parent = w.owner.clone();
        parent.enter_transaction(age);
        for op in [Access::Read, Access::Write] {
            assert_eq!(
                w.t.verdict(&member, fresh.tag(), op),
                Ok(Verdict::Lease(Domain::Process(1)))
            );
            let decided = w.t.verdict_at(&parent, fresh.tag(), op, || None);
            assert_eq!(decided.verdict, Err(AccessFault::Ownership));
            assert_eq!(
                decided.decider,
                crate::tm::Decider::Position { scope, position: 2 }
            );
            let decided = w.t.verdict_at(&outside, fresh.tag(), op, || None);
            assert_eq!(decided.verdict, Err(AccessFault::Coordinate(l)));
            assert_eq!(decided.decider, crate::tm::Decider::External);
        }
        // A member's default lease, made transaction-local at its creation.
        let root = w.root;
        let sub = default_sub(&mut w, 9, root);
        assert!(w.t.set_default_class(Pid(9), class, Some((scope, 4))));
        assert!(w.t.has_local_defaults());
        let mut defaulted = holder(9, &[]);
        defaulted.enter_transaction(age);
        for op in [Access::Read, Access::Write] {
            assert_eq!(w.t.verdict(&defaulted, sub.tag(), op), Ok(Verdict::Owner));
            let decided = w.t.verdict_at(&parent, sub.tag(), op, || None);
            assert_eq!(decided.verdict, Err(AccessFault::Ownership));
            assert_eq!(
                decided.decider,
                crate::tm::Decider::Position { scope, position: 4 }
            );
        }
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert_eq!(w.t.end_default_shared(Pid(9), None), Some(true));
            w.t.remove_grant(l).unwrap();
        }
        assert!(!w.t.has_local_defaults());
        assert!(!w.t.has_local_exclusions());
        for op in [Access::Read, Access::Write] {
            assert_eq!(w.t.verdict(&parent, fresh.tag(), op), Ok(Verdict::Owner));
            assert_eq!(w.t.verdict(&parent, sub.tag(), op), Ok(Verdict::Owner));
        }
    }

    #[test]
    fn what_a_lease_allocated_is_a_direct_member_of_its_destination() {
        // §4.13.2, §4.13.4, §4.21.5: an object that carries the fresh subdivision of an explicit or
        // of a default lease is a direct member of the destination's root subdivision all along,
        // while the lease lives and after it, a descendant's beneath it as well. A member of a
        // registered subregion is none, nor is another region's object.
        let mut w = world();
        let owner = w.owner.clone();
        let root = w.root;
        let first = AllocationGrantRequest::into(Pid(7), w.region);
        let (l1, f1) = w.accept(&owner, vec![first], 0).unwrap()[0];
        let inner = AllocationGrantRequest::from_lease(Pid(8), l1);
        let (l2, f2) = w.accept(&holder(7, &[l1]), vec![inner], 1).unwrap()[0];
        let beneath = default_sub(&mut w, 9, f2);
        let beside = default_sub(&mut w, 10, root);
        let (part, _) = w.t.register_subregion(&owner, root).unwrap();
        let elsewhere = w.t.create_region(Domain::Process(1));
        let other = SubdivisionId(w.t.root_tag(elsewhere).0);
        let members = |w: &World| {
            [root, f1, f2, beneath, beside].map(|s| w.t.is_direct_member(w.region, s.tag()))
        };
        let none = |w: &World| {
            [part, other, crate::tables::SubdivisionId(Tag::RUNTIME.0)]
                .map(|s| w.t.is_direct_member(w.region, s.tag()))
        };
        assert_eq!((members(&w), none(&w)), ([true; 5], [false; 3]));
        assert!(!w.t.is_direct_member(elsewhere, f1.tag()));
        assert!(w.t.end_default(Pid(9)) && w.t.end_default(Pid(10)));
        w.t.remove_grant(l2).unwrap();
        w.t.remove_grant(l1).unwrap();
        assert_eq!((members(&w), none(&w)), ([true; 5], [false; 3]));
        // What escaped keeps its place when the child is forgotten.
        w.t.note_escape(beside.tag(), None);
        w.t.retire_defaults(&[9, 10]);
        assert!(w.t.is_direct_member(w.region, beside.tag()));
        assert!(!w.t.is_direct_member(w.region, beneath.tag()), "retired");
    }

    #[test]
    fn the_members_of_an_ended_subregion_belong_to_the_one_around_it() {
        // §4.13.5: an unregistered subregion's members are direct members of the subdivision around it
        // again, without a new tag. The tables nest subregions, though no operation of the corpus does
        // (§4.13.1): the inner one stays registered when the outer one ends, and its members are the
        // region's once it has ended too. An ended subregion takes no new one within it.
        let mut w = world();
        let owner = w.owner.clone();
        let (outer, outer_id) = w.t.register_subregion(&owner, w.root).unwrap();
        let (inner, inner_id) = w.t.register_subregion(&owner, outer).unwrap();
        let direct = |w: &World| [outer, inner].map(|s| w.t.is_direct_member(w.region, s.tag()));
        assert_eq!(direct(&w), [false, false]);
        w.t.unregister(&owner, outer_id).unwrap();
        assert_eq!(direct(&w), [true, false]);
        assert!(!w.t.footprint_is_valid(outer_id) && w.t.footprint_is_valid(inner_id));
        assert_eq!(
            w.t.register_subregion(&owner, outer),
            Err(ErrorCategory::InvalidFootprint)
        );
        w.t.unregister(&owner, inner_id).unwrap();
        assert_eq!(direct(&w), [true, true]);
        let elsewhere = w.t.create_region(Domain::Process(1));
        assert!(!w.t.is_direct_member(elsewhere, outer.tag()));
        // What is registered next ends nothing of this: neither old descriptor becomes valid.
        w.t.register_subregion(&owner, w.root).unwrap();
        assert_eq!(
            [outer_id, inner_id].map(|id| w.t.footprint_is_valid(id)),
            [false; 2]
        );
    }

    #[test]
    fn a_live_lease_covers_what_was_allocated_under_it_until_the_outermost_has_ended() {
        // C.8, §4.21.5, §4.22.6: an explicit lease and a default one alike, which no grant tells
        // of. A returned descendant's storage is its issuer's until that lease has returned too.
        // Another transaction's explicit lease is waited for: `storage_lent_by` names it.
        use crate::grants::Lent;
        let mut w = world();
        let owner = w.owner.clone();
        let object = Oop::small_integer(1).unwrap();
        let root = w.root;
        let beside = default_sub(&mut w, 10, root);
        assert_eq!(
            w.t.storage_lent_by(beside.tag(), object, 1, Some(&owner)),
            Lent::No,
            "a default lease has no grant"
        );
        let into = |pid| AllocationGrantRequest::into(Pid(pid), w.region);
        let (outer, class) = (
            into(7),
            GrantClass::TransactionLocal(mt_core::AttemptId(40)),
        );
        let local = into(11).of_class(class);
        let (l1, f1) = w.accept(&owner, vec![outer], 0).unwrap()[0];
        let inner = AllocationGrantRequest::from_lease(Pid(8), l1);
        let (l2, f2) = w.accept(&holder(7, &[l1]), vec![inner], 1).unwrap()[0];
        let beneath = default_sub(&mut w, 9, f2);
        let (l3, f3) = w.accept(&owner, vec![local], 2).unwrap()[0];
        let covered = |w: &World| {
            [root, beside, f1, f2, beneath, f3].map(|s| w.t.ordinary_lease_over(&owner, s.tag()))
        };
        assert_eq!(covered(&w), [false, true, true, true, true, false]);
        assert_eq!(
            w.t.storage_lent_by(f3.tag(), object, 1, Some(&owner)),
            Lent::Local(l3)
        );
        assert!(w.t.end_default(Pid(9)) && w.t.end_default(Pid(10)));
        w.t.remove_grant(l2).unwrap();
        assert_eq!(covered(&w), [false, false, true, true, true, false]);
        w.t.remove_grant(l1).unwrap();
        assert_eq!(covered(&w), [false; 6]);
    }

    #[test]
    fn a_discard_forgets_the_temporary_footprints_its_execution_established() {
        // ADR-020 H.5 (F-34.3-135; §4.23.8: "child or parent rollback invalidates affected
        // temporary descriptors"; slice WS-A10.2): a temporary footprint a discarded execution
        // established is invalidated and freed at the discard, allocation-free, its issuer's
        // list updated, so that the lease's later return finds only the survivors.
        let mut w = world();
        let owner = w.owner.clone();
        let (l, fresh) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l]);
        let (buffer, hash) = (Oop::small_integer(600).unwrap(), 0x60);
        let ids =
            w.t.establish_temporaries(
                &b,
                FreshHolder::Lease(l),
                buffer,
                fresh.tag(),
                hash,
                &[(0, 1), (1, 1)],
            )
            .unwrap();
        {
            let _zone = mt_core::NoAllocZone::enter();
            assert!(w.t.forget_temporary(ids[0]));
            assert!(!w.t.forget_temporary(ids[0]), "once");
        }
        assert!(!w.t.footprint_is_valid(ids[0]));
        assert_eq!(w.t.temporary_issuer_of(ids[0]), None);
        assert!(w.t.footprint(ids[0]).is_none(), "the record is freed");
        assert_eq!(w.t.allocation_lease(l).unwrap().temporaries, vec![ids[1]]);
        assert_eq!(w.t.temporary_footprint_count(), 1);
        {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l).unwrap();
        }
        assert!(!w.t.footprint_is_valid(ids[1]));
        assert_eq!(w.t.temporary_footprint_count(), 0);
    }
}
