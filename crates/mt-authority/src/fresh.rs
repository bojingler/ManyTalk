//! Allocation leases and their fresh storage (ADR-018 C; §4.21–4.22; WS-A8): what the authority
//! tables know of an accepted allocation lease — its fresh subdivision of the destination region,
//! its holder, its accepted redelegation depth and the lease carrying its tree's quota — and the
//! verdict of the barrier's slow path for fresh storage (B.4 step 2).
//!
//! **Acceptance** (C.1, B.3). [`AuthorityTables::validate_allocations`] checks a plan's allocation
//! requests without effect under the read lock: an owner-issued request (`into:`) needs an
//! existing, unsealed region of the issuer's process or actor domain (`OwnershipError`,
//! `RegionSealed`); a redelegation (`fromLease:`) needs a live source lease held by the issuer and
//! a remaining depth that fits ([`AllocationRefusalKind::DepthExceeded`], §4.22.12.4); a live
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

use mt_core::{ErrorCategory, LeaseIdx, Pid, Tag};
use mt_ledger::{GrantClass, LeaseKind};

use crate::barrier::AccessFault;
use crate::context::AuthorityContext;
use crate::grants::{Coverage, Delegation, Grant, GrantRequest, Verdict};
use crate::tables::{
    AuthorityTables, Domain, FootprintId, IdHasher, Principal, RegionId, SubdivisionId,
    SubdivisionKind, TagSpaceExhausted,
};

/// The footprint an allocation lease's grant names: none. Footprint ids are issued from 0 and
/// never reach it, so no registration is ever "lent" through an allocation lease.
pub const NO_FOOTPRINT: FootprintId = FootprintId(u32::MAX);

/// The deepest redelegation depth a request may ask for (the ledger keeps it in a byte, ADR-018
/// B.2): far beyond any finite parallelism budget (§4.22.12.2).
pub const MAX_REDELEGATION_DEPTH: u32 = u8::MAX as u32;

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
    /// The accepted remaining redelegation depth (§4.22.12.3).
    pub depth: u8,
    /// The lease carrying the tree's quota (C.6): this lease for an owner-issued request with a
    /// quota, the source's for a redelegation, `None` for an unquoted tree.
    pub quota: Option<LeaseIdx>,
    /// The lease it was redelegated from, `None` for an owner-issued lease.
    pub parent: Option<LeaseIdx>,
    /// The live temporary footprints the lease issued (C.7), invalidated and freed when it ends.
    pub temporaries: Vec<FootprintId>,
}

/// The allocation leases of the authority tables (ADR-018 C), beside the grant table: one record
/// per live lease. Behind the tables' lock like everything else in them.
#[derive(Debug, Default)]
pub(crate) struct FreshTable {
    leases: HashMap<LeaseIdx, AllocationLeaseRecord, BuildHasherDefault<IdHasher>>,
    /// The issuing lease of each live temporary footprint, by footprint id (C.7).
    temporaries: HashMap<u32, LeaseIdx, BuildHasherDefault<IdHasher>>,
    /// Every footprint id ever established as a temporary footprint, one bit per id: set at
    /// establishment, outside every settlement, and never cleared — footprint ids are never
    /// issued again —, so a borrow of a dead temporary descriptor is told apart from one of any
    /// other footprint without allocating when its lease returns (slice A8.5).
    issued: crate::tables::Bits,
}

/// One allocation request of a plan, resolved for acceptance (ADR-018 C.1, B.3 step 1): its
/// designated holder and either a destination (`AllocationRequest into:named:`, §4.21.2) or a
/// source lease (`fromLease:named:`, §4.22.3), with the requested depth and quota. Validation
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
    /// The requested redelegation depth; `None` takes the default — 0 for an owner-issued request
    /// (§4.21.2), the source's remaining depth less one for a redelegation (§4.22.3).
    pub depth: Option<u32>,
    /// The quota in words of fresh storage for the whole lease tree (C.6), an owner-issued
    /// request's only.
    pub quota: Option<u64>,
    /// Resolved by validation: the destination region (inherited for a redelegation).
    pub region: Option<RegionId>,
    /// Resolved by validation: the subdivision the fresh one hangs under — the destination's root,
    /// or the source lease's fresh subdivision (C.1).
    pub parent_sub: Option<SubdivisionId>,
    /// Resolved by validation: the accepted remaining depth.
    pub accepted_depth: u8,
    /// Resolved by validation (the source's quota lease) and installation (the lease itself for
    /// an owner-issued request with a quota): the lease carrying the tree's quota.
    pub quota_root: Option<LeaseIdx>,
    /// Filled by installation: the lease's fresh subdivision.
    pub fresh: Option<SubdivisionId>,
}

impl AllocationGrantRequest {
    /// An owner-issued request of a lease into `region` for `holder` (`into:named:`), depth 0,
    /// unquoted.
    pub fn into(holder: Pid, region: RegionId) -> AllocationGrantRequest {
        AllocationGrantRequest {
            holder,
            destination: Some(region),
            source: None,
            depth: None,
            quota: None,
            region: None,
            parent_sub: None,
            accepted_depth: 0,
            quota_root: None,
            fresh: None,
        }
    }

    /// A redelegation of `source` to `holder` (`fromLease:named:`), at the source's depth less
    /// one.
    pub fn from_lease(holder: Pid, source: LeaseIdx) -> AllocationGrantRequest {
        AllocationGrantRequest {
            destination: None,
            source: Some(source),
            ..AllocationGrantRequest::into(holder, RegionId(0))
        }
    }

    /// The same request with the redelegation depth `depth` (`redelegationDepth:`, §4.22.2).
    pub fn with_depth(self, depth: u32) -> AllocationGrantRequest {
        AllocationGrantRequest {
            depth: Some(depth),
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
    /// destination, an ineligible destination, a source lease the issuer does not hold or that
    /// returned), `RegionSealed`, `BorrowConflict` (a live whole-region grant forbids the growth)
    /// or `InvalidFootprint` (such a borrow in the same plan).
    Category(ErrorCategory),
    /// The source lease's remaining depth does not permit the redelegation (§4.22.12.4): the
    /// corpus signals `AllocationDelegationDepthExceeded`, never memory exhaustion.
    DepthExceeded,
    /// A malformed request (a quota on a redelegation, a depth beyond
    /// [`MAX_REDELEGATION_DEPTH`]): the corpus signals `InvalidArgument`.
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

/// Whether a range part of `coverage` names `object` (confirmed by identity, B.2).
fn coverage_names(coverage: &Coverage, object: mt_core::Oop) -> bool {
    match coverage {
        Coverage::Range { target, len, .. } => *target == object && *len > 0,
        Coverage::Union(parts) => parts.iter().any(|p| coverage_names(p, object)),
        _ => false,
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

    /// The nearest live allocation lease whose fresh subdivision is `sub` or one of its
    /// ancestors (ADR-018 B.4 step 2, C.4): the lease whose holder alone reaches objects of
    /// `sub`. `None` when no such lease lives — the subdivision is ordinary storage of its region,
    /// or fresh storage whose leases all returned and consolidated into the region. One map
    /// lookup while no allocation lease lives anywhere.
    pub fn live_fresh_lease(&self, sub: SubdivisionId) -> Option<LeaseIdx> {
        if self.fresh.leases.is_empty() {
            return None;
        }
        let mut at = Some(sub);
        while let Some(s) = at {
            let record = self.subdivision(s.tag())?;
            if let SubdivisionKind::Fresh(lease) = record.kind
                && self.fresh.leases.contains_key(&lease)
            {
                return Some(lease);
            }
            at = record.parent;
        }
        None
    }

    /// The live allocation lease that holds the fresh storage of objects tagged `tag`, with the
    /// domain of its destination (ADR-018 C.3, F.4): what a primitive filling such an object, or
    /// the runtime writing a result into it, validates every stored reference against.
    pub fn fresh_storage_of(&self, tag: Tag) -> Option<(LeaseIdx, Domain)> {
        let lease = self.live_fresh_lease(SubdivisionId(tag.0))?;
        let record = self.fresh.leases.get(&lease)?;
        Some((lease, self.region(record.region)?.domain))
    }

    /// B.4 step 2 for the barrier's slow path: `Some` when a live allocation lease holds the fresh
    /// storage of subdivision `sub` (of a region of `domain`) — admitted for its holder as a lease
    /// verdict of the destination's domain (its writes validated, B.4 step 5), refused for every
    /// other principal, the destination's owner included —; `None` for storage no live lease
    /// holds, which the ownership and borrow rules decide (step 3).
    pub(crate) fn fresh_verdict(
        &self,
        ctx: &AuthorityContext,
        sub: SubdivisionId,
        domain: Domain,
    ) -> Option<Result<Verdict, AccessFault>> {
        let lease = self.live_fresh_lease(sub)?;
        let holder = self.fresh.leases.get(&lease).map(|r| r.holder);
        Some(
            if holder == Some(Pid(ctx.pid)) && ctx.leases.contains(&lease) {
                Ok(Verdict::Lease(domain))
            } else {
                Err(AccessFault::Ownership)
            },
        )
    }

    /// Whether `ctx` completes `object` (tagged `tag`, identity hash `hash`) in its own fresh
    /// storage (ADR-018 C.8, §4.21.4: an allocation lease "does not change value-construction
    /// semantics"): a live allocation lease of the context holds the object's storage and no range
    /// of the object is lent (a temporary footprint's borrow, §4.23.7, keeps its layout stable).
    /// Fresh storage counts as lent to every other principal — its owner may not relabel it —
    /// but its holder completes a value it constructed there like any value.
    pub fn completes_in_own_fresh_storage(
        &self,
        ctx: &AuthorityContext,
        tag: Tag,
        object: mt_core::Oop,
        hash: u32,
    ) -> bool {
        let Some(lease) = self.live_fresh_lease(SubdivisionId(tag.0)) else {
            return false;
        };
        let held = self
            .fresh
            .leases
            .get(&lease)
            .is_some_and(|r| r.holder.0 == ctx.pid)
            && ctx.leases.contains(&lease);
        held && !self.grants.ranges_of(hash).iter().any(|&l| {
            self.grants
                .get(l)
                .is_some_and(|g| coverage_names(&g.coverage, object))
        })
    }

    /// Whether `coverage` covers the whole of `region` (a whole-region footprint, or a union
    /// part of one): the grants that constrain its growth (§4.21.6).
    fn covers_whole_region(&self, coverage: &Coverage, region: RegionId) -> bool {
        let Some(root) = self.region(region).map(|r| r.root_sub) else {
            return false;
        };
        match coverage {
            Coverage::Subtree(s) => *s == root,
            Coverage::Union(parts) => parts.iter().any(|p| self.covers_whole_region(p, region)),
            _ => false,
        }
    }

    /// Step 1 of B.3 for a plan's allocation requests (ADR-018 C.1), without effect, in order:
    /// for an owner-issued request the destination's eligibility and the issuer's authority over
    /// it — an existing region of a process or actor domain whose principal is the issuer
    /// (`OwnershipError`; shared, escrowed, discarded and runtime regions are never eligible,
    /// §4.21.2), unsealed (`RegionSealed`); for a redelegation a live source lease held by the
    /// issuer (`OwnershipError`, §4.22.3: retaining or copying a lease never lets another
    /// execution use it) whose remaining depth permits it (`DepthExceeded`, §4.22.12.4) and no
    /// quota of its own (`InvalidArgument`: the tree's quota is the owner's, §4.22.2); then the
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
            if request.depth.is_some_and(|d| d > MAX_REDELEGATION_DEPTH) {
                return Err(AllocationRefusal {
                    kind: AllocationRefusalKind::InvalidArgument,
                    request: i,
                    reason: "a redelegation depth is an Integer from 0 to 255",
                });
            }
            let (region, parent_sub, depth, quota_root) = match (
                request.destination,
                request.source,
            ) {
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
                            "shared, escrowed, discarded and runtime regions are not eligible destinations (§4.21.2)",
                        ));
                    }
                    if !principal.holds(record.domain) {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "only the owner of the destination region (or the active turn of its actor) may issue an allocation lease into it (§4.21.2)",
                        ));
                    }
                    if record.sealed.is_some() {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::RegionSealed,
                            i,
                            "a transfer unit seals the destination region (§4.21.2)",
                        ));
                    }
                    let depth = request.depth.unwrap_or(0) as u8;
                    (region, record.root_sub, depth, None)
                }
                (None, Some(source)) => {
                    let Some(record) = self.fresh.leases.get(&source) else {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "the source allocation lease has returned (§4.22.3)",
                        ));
                    };
                    if record.holder.0 != issuer.pid || !issuer.leases.contains(&source) {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::OwnershipError,
                            i,
                            "only the designated holder of the source lease may redelegate it (§4.22.3)",
                        ));
                    }
                    if request.quota.is_some() {
                        return Err(AllocationRefusal {
                            kind: AllocationRefusalKind::InvalidArgument,
                            request: i,
                            reason: "a quota belongs to the owner's request: a redelegated lease charges its tree's (§4.22.2)",
                        });
                    }
                    let Some(remaining) = record.depth.checked_sub(1) else {
                        return Err(AllocationRefusal {
                            kind: AllocationRefusalKind::DepthExceeded,
                            request: i,
                            reason: "the source lease's remaining redelegation depth is 0 (§4.22.12.4)",
                        });
                    };
                    let depth = request.depth.unwrap_or(u32::from(remaining));
                    if depth > u32::from(remaining) {
                        return Err(AllocationRefusal {
                            kind: AllocationRefusalKind::DepthExceeded,
                            request: i,
                            reason: "the requested depth exceeds the source lease's remaining depth less one (§4.22.2)",
                        });
                    }
                    if self
                        .region(record.region)
                        .is_none_or(|r| r.sealed.is_some())
                    {
                        return Err(AllocationRefusal::category(
                            ErrorCategory::RegionSealed,
                            i,
                            "the destination region is no longer eligible (§4.22.4)",
                        ));
                    }
                    (record.region, record.fresh, depth as u8, record.quota)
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
            for &lease in self.grants.of_region(region) {
                if let Some(g) = self.grants.get(lease)
                    && blocks(g.kind, g.holder)
                    && self.covers_whole_region(&g.coverage, region)
                {
                    return Err(AllocationRefusal::category(
                        ErrorCategory::BorrowConflict,
                        i,
                        "a live whole-region grant over the destination forbids its growth (§4.21.6)",
                    ));
                }
            }
            if borrows.iter().any(|b| {
                b.region == Some(region)
                    && blocks(b.kind, b.holder)
                    && self.covers_whole_region(&b.coverage, region)
            }) {
                return Err(AllocationRefusal::category(
                    ErrorCategory::InvalidFootprint,
                    i,
                    "a whole-region borrow of the same plan forbids the destination's growth (§4.21.6)",
                ));
            }
            request.region = Some(region);
            request.parent_sub = Some(parent_sub);
            request.accepted_depth = depth;
            request.quota_root = quota_root;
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
                self.grants.reserve_entries(n, Some(region), request.holder);
            }
        }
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
                    depth: request.accepted_depth,
                    quota,
                    parent: request.source,
                    temporaries: Vec::new(),
                },
            );
            self.grants.insert(Grant {
                lease,
                kind: LeaseKind::Allocation,
                class: GrantClass::Ordinary,
                holder: request.holder,
                span: 1,
                delegation: Delegation::None,
                coverage: Coverage::Fresh(fresh),
                parent: request.source,
                region: Some(region),
                footprint: NO_FOOTPRINT,
                saved_version: 0,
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

    /// The issuing allocation lease of the live temporary footprint `id` (C.7), `None` for a
    /// registration, a freed footprint or an unknown id.
    pub fn temporary_lease_of(&self, id: FootprintId) -> Option<LeaseIdx> {
        self.fresh.temporaries.get(&id.0).copied()
    }

    /// How many temporary footprints live (`ledgerCounts`' fifteenth element, ADR-018 J).
    pub fn temporary_footprint_count(&self) -> usize {
        self.fresh.temporaries.len()
    }

    /// The validation of a temporary-footprint establishment without effect (C.7, §4.23.4): the
    /// lease lives and `ctx` is its designated holder (`OwnershipError`); `object` — tagged
    /// `tag`, identity hash `hash` — lies in the lease's current fresh storage, its own or what a
    /// returned descendant consolidated into it, but not a live descendant's, a sibling's, the
    /// destination's pre-existing members or anything private (`InvalidFootprint`, §4.23.3); the
    /// requested slot intervals (`first`, `len`; indexed slots, or [`NAMED_SLOTS`] + k for named
    /// slot k) are pairwise disjoint (`InvalidFootprint`); no live grant over the object overlaps
    /// one of them (`BorrowConflict`). The caller checks the slots exist. Answers the
    /// destination region.
    pub fn check_temporaries(
        &self,
        ctx: &AuthorityContext,
        lease: LeaseIdx,
        object: mt_core::Oop,
        tag: Tag,
        hash: u32,
        spans: &[(u32, u32)],
    ) -> Result<RegionId, ErrorCategory> {
        let Some(record) = self.fresh.leases.get(&lease) else {
            return Err(ErrorCategory::OwnershipError);
        };
        if record.holder.0 != ctx.pid || !ctx.leases.contains(&lease) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.live_fresh_lease(SubdivisionId(tag.0)) != Some(lease) {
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
        for &l in self.grants.ranges_of(hash) {
            let Some(g) = self.grants.get(l) else {
                continue;
            };
            let mut lent = false;
            for_each_range_of(&g.coverage, object, &mut |first, len| {
                lent |= spans.iter().any(|&span| meet(span, (first, len)));
            });
            if lent {
                return Err(ErrorCategory::BorrowConflict);
            }
        }
        Ok(record.region)
    }

    /// Establishes temporary footprints over `object` for the allocation lease `lease`, all or
    /// none (C.7, §4.23.4): validated once more ([`check_temporaries`](Self::check_temporaries)),
    /// then one range footprint record per span in the destination region, chained from the
    /// lease, outside every registration list — never unregistered, released only by
    /// [`release_temporary`](Self::release_temporary) or the lease's end. Answers their ids in
    /// order.
    pub fn establish_temporaries(
        &mut self,
        ctx: &AuthorityContext,
        lease: LeaseIdx,
        object: mt_core::Oop,
        tag: Tag,
        hash: u32,
        spans: &[(u32, u32)],
    ) -> Result<Vec<FootprintId>, ErrorCategory> {
        let region = self.check_temporaries(ctx, lease, object, tag, hash, spans)?;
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
            self.fresh.temporaries.insert(id.0, lease);
            self.fresh.issued.set(id.0, true);
        }
        if let Some(record) = self.fresh.leases.get_mut(&lease) {
            record.temporaries.extend_from_slice(&ids);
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
            && (self.temporary_lease_of(id).is_none() || !self.footprint_is_valid(id))
        {
            return Err(crate::GrantRefusal {
                category: ErrorCategory::InvalidFootprint,
                request: i,
                reason: "the temporary footprint is invalid: its allocation lease returned or it was released (§4.23.6)",
            });
        }
        Ok(())
    }

    /// Releases the unused temporary footprint `id` for `ctx` (C.7, §4.23.6: "an explicit
    /// descriptor-release operation may invalidate an unused descriptor"): `InvalidFootprint` for
    /// a registration, an unknown or an invalid footprint, `OwnershipError` unless `ctx` holds its
    /// issuing lease, `BorrowConflict` while it is lent — a release cannot revoke an active
    /// borrow. Invalidates it and frees its record; its id answers invalid from then on.
    pub fn release_temporary(
        &mut self,
        ctx: &AuthorityContext,
        id: FootprintId,
    ) -> Result<(), ErrorCategory> {
        let Some(lease) = self.temporary_lease_of(id) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if !self.footprint_is_valid(id) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let held = self
            .fresh
            .leases
            .get(&lease)
            .is_some_and(|r| r.holder.0 == ctx.pid)
            && ctx.leases.contains(&lease);
        if !held {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.footprint_is_lent(id) {
            return Err(ErrorCategory::BorrowConflict);
        }
        self.fresh.temporaries.remove(&id.0);
        if let Some(record) = self.fresh.leases.get_mut(&lease) {
            record.temporaries.retain(|&t| t != id);
        }
        self.invalidate(id);
        self.free_footprint(id);
        Ok(())
    }
}

/// Calls `f` with `(first, len)` of every range part of `coverage` over `object` (confirmed by
/// identity, B.2).
fn for_each_range_of(coverage: &Coverage, object: mt_core::Oop, f: &mut dyn FnMut(u32, u32)) {
    match coverage {
        Coverage::Range {
            target, first, len, ..
        } if *target == object => f(*first, *len),
        Coverage::Union(parts) => parts.iter().for_each(|p| for_each_range_of(p, object, f)),
        _ => {}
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
                Err(AccessFault::Ownership),
                "the destination owner is excluded while the lease lives"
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
        let record = w.t.allocation_lease(l).unwrap().clone();
        assert_eq!(
            (record.region, record.holder, record.depth, record.parent),
            (w.region, Pid(7), 0, None)
        );
        // The return (B.6): the grant goes, the lease consolidates into the region.
        let removed = {
            let _zone = mt_core::NoAllocZone::enter();
            w.t.remove_grant(l).unwrap()
        };
        assert_eq!(removed.kind, LeaseKind::Allocation);
        assert_eq!(w.t.allocation_lease(l), None);
        assert_eq!(w.t.live_fresh_lease(fresh), None);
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
        let mut too_deep = vec![AllocationGrantRequest::into(Pid(7), w.region).with_depth(256)];
        assert_eq!(
            w.t.validate_allocations(&owner, &mut too_deep, &[])
                .unwrap_err()
                .kind,
            AllocationRefusalKind::InvalidArgument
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
            w.t.validate_grants(&owner, &mut whole_borrow).unwrap_err();
        assert_eq!(category, ErrorCategory::BorrowConflict);
        let (sub, footprint) = w.t.register_subregion(1, w.root).unwrap();
        let mut narrow = vec![GrantRequest {
            footprint,
            coverage: Coverage::Subtree(sub),
            ..borrow(LeaseKind::Exclusive, 9)
        }];
        assert_eq!(w.t.validate_grants(&owner, &mut narrow), Ok(()));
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
            Err(AccessFault::Ownership)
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
        mt_heap::Roots::trace(&mut w.t, &mut |oop: &mut Oop| seen.push(*oop));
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
    fn redelegation_is_bounded_by_the_source_depth_and_its_holder() {
        // C.1, C.5 (§4.22.2–4.22.4, §4.22.12): a descendant's default depth is its source's less
        // one and hangs its fresh subdivision under its source's; depth zero redelegates nothing
        // (F-34.3-158), a larger request is refused before acceptance, siblings do not decrease
        // a depth (F-34.3-140), and only the source's designated holder may redelegate it — a
        // copied index is unusable (F-34.3-160). A quota belongs to the owner's request.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region).with_depth(2)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (l2, f2) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(8), l1)], 1)
            .unwrap()[0];
        let record = w.t.allocation_lease(l2).unwrap().clone();
        assert_eq!(
            (record.depth, record.parent, record.region),
            (1, Some(l1), w.region)
        );
        assert_eq!(w.t.subdivision(f2.tag()).unwrap().parent, Some(f1));
        // A sibling of l2 at the same default depth: siblings decrease nothing.
        let (l2b, _) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(9), l1)], 2)
            .unwrap()[0];
        assert_eq!(w.t.allocation_lease(l2b).unwrap().depth, 1);
        assert_eq!(w.t.allocation_lease(l1).unwrap().depth, 2);
        // Depth 0 below l2, then nothing below that.
        let g = holder(8, &[l2]);
        let (l3, f3) = w
            .accept(
                &g,
                vec![AllocationGrantRequest::from_lease(Pid(10), l2).with_depth(0)],
                3,
            )
            .unwrap()[0];
        assert_eq!(w.t.subdivision(f3.tag()).unwrap().parent, Some(f2));
        assert_eq!(
            refused(
                &w,
                &holder(10, &[l3]),
                vec![AllocationGrantRequest::from_lease(Pid(11), l3)]
            ),
            AllocationRefusalKind::DepthExceeded
        );
        assert_eq!(
            refused(
                &w,
                &b,
                vec![AllocationGrantRequest::from_lease(Pid(11), l1).with_depth(2)]
            ),
            AllocationRefusalKind::DepthExceeded,
            "at most the source's depth less one"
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
                vec![AllocationGrantRequest::from_lease(Pid(11), l3).with_depth(0)]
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
        // the destination owner the whole surviving footprint.
        let mut w = world();
        let owner = w.owner.clone();
        let (l1, f1) = w
            .accept(
                &owner,
                vec![AllocationGrantRequest::into(Pid(7), w.region).with_depth(1)],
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
        let excluded = |w: &World, ctx: &AuthorityContext, f: SubdivisionId| {
            [Access::Read, Access::Write]
                .iter()
                .all(|&op| w.t.verdict(ctx, f.tag(), op) == Err(AccessFault::Ownership))
        };
        assert!(admits(&w, &b, f1) && admits(&w, &g, f2) && admits(&w, &s, f3));
        assert!(
            excluded(&w, &b, f2),
            "the issuer is excluded from a live descendant's storage"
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
            assert!(excluded(&w, &owner, f));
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
            excluded(&w, &owner, f2),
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
                vec![AllocationGrantRequest::into(Pid(7), w.region).with_depth(1)],
                0,
            )
            .unwrap()[0];
        let b = holder(7, &[l1]);
        let (l2, f2) = w
            .accept(&b, vec![AllocationGrantRequest::from_lease(Pid(8), l1)], 1)
            .unwrap()[0];
        let (buffer, hash) = (Oop::small_integer(500).unwrap(), 0x50);
        let check = |w: &World, ctx: &AuthorityContext, tag: Tag| {
            w.t.check_temporaries(ctx, l1, buffer, tag, hash, &[(0, 4)])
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
            w.t.establish_temporaries(&b, l1, buffer, f1.tag(), hash, &[(0, 4), (3, 4)]),
            Err(ErrorCategory::InvalidFootprint),
            "overlapping ranges"
        );
        assert_eq!(w.t.temporary_footprint_count(), 0, "nothing established");
        let ids =
            w.t.establish_temporaries(
                &b,
                l1,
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
            w.t.establish_temporaries(&b, l1, buffer, f1.tag(), hash, &[(0, 3), (3, 3)])
                .unwrap();
        let slots =
            w.t.establish_temporaries(&b, l1, node, f1.tag(), node_hash, &[(NAMED_SLOTS + 1, 1)])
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
            w.t.validate_grants(&holder(99, &[l1]), &mut requests.clone()),
            Err(GrantRefusal {
                category: ErrorCategory::OwnershipError,
                request: 0,
                reason: "only the owner of the footprint's region, the manager of the shared storage or the holder of a lease that may delegate it can lend it",
            }),
            "a temporary footprint is lent by its lease's holder"
        );
        w.t.validate_grants(&b, &mut requests).unwrap();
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
                vec![AllocationGrantRequest::into(Pid(7), w.region).with_depth(1)],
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
            w.t.establish_temporaries(&c, l2, buffer, f2.tag(), hash, &[(0, 2), (2, 2)])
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
            w.t.establish_temporaries(&b, l1, buffer, f2.tag(), hash, &[(0, 2)])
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
}
