//! The runtime-protected authority tables of ADR-002: domains, regions, subdivisions,
//! footprints, and typed stubs for leases, shared references, transfer units and endpoints.
//!
//! Everything is addressed by id; a subdivision id is the H1 tag of the objects it contains.
//! The tables are owned by the single interpreter of M1 (one worker); M2 moves them behind the
//! quiescence handshake of [`crate::Quiescer`].

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{ErrorCategory, Tag};

use crate::barrier::AccessFault;
use crate::context::{Access, AuthorityContext};

/// The ownership domain of a region (§4.2, ADR-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Domain {
    /// Owned by a logical process.
    Process(u32),
    /// Owned by an actor (its turns act under actor authority, §14.1).
    Actor(u32),
    /// Shared under a sharing protocol (versioned cells from M2).
    Shared,
    /// In transfer escrow: no application access (§4.19).
    Escrow,
    /// Discarded forever by a managed discard (§4.20.1).
    Discarded,
    /// Runtime-protected: only declared runtime protocols.
    Runtime,
}

/// Identifier of a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionId(pub u32);

/// Identifier of a subdivision; numerically equal to the H1 tag of its members.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SubdivisionId(pub u32);

impl SubdivisionId {
    /// The H1 tag written into members of this subdivision.
    pub const fn tag(self) -> Tag {
        Tag(self.0)
    }
}

/// Identifier of a transfer unit (seals a region, §4.17).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UnitId(pub u32);

/// Identifier of a transfer endpoint (§4.18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EndpointId(pub u32);

/// Identifier of a lease (§4.15, §4.21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LeaseId(pub u32);

/// Identifier of a registered footprint (§4.13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FootprintId(pub u32);

/// How a subdivision came to exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubdivisionKind {
    /// Registered by the owner (§4.13.2) or the root subdivision of a region.
    Registered,
    /// The fresh-storage footprint of an allocation lease (§4.21.5).
    Fresh(LeaseId),
}

/// A subdivision of a region: the unit of ownership tagging.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subdivision {
    /// The region it belongs to.
    pub region: RegionId,
    /// The parent subdivision, `None` for a root.
    pub parent: Option<SubdivisionId>,
    /// Direct children.
    pub children: Vec<SubdivisionId>,
    /// Origin.
    pub kind: SubdivisionKind,
    /// Live range grants over members of this subdivision (uncached when non-zero).
    pub range_grants: u32,
    /// Whether the registration is still valid (an unregistered subdivision keeps its tag but
    /// grants nothing narrower than its parent).
    pub valid: bool,
}

/// A region: a domain plus its subdivision tree, seal and escrow state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// The owning domain.
    pub domain: Domain,
    /// The root subdivision (the tag of ordinary members).
    pub root_sub: SubdivisionId,
    /// The transfer unit sealing the region, if any (§4.17.1).
    pub sealed: Option<UnitId>,
    /// The escrow endpoint holding the region, if any (§4.19).
    pub escrow: Option<EndpointId>,
}

/// A footprint descriptor (§4.11.2, §4.13). Descriptors grant nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Footprint {
    /// A whole subdivision.
    Sub(SubdivisionId),
    /// A range of logical slots of one object, identified by its identity hash (never an
    /// address) and the layout version at registration.
    Range {
        /// Identity hash of the object.
        object_hash: u32,
        /// First logical slot.
        first: u32,
        /// Number of slots.
        len: u32,
        /// Layout version at registration.
        layout_ver: u32,
    },
    /// A union of pairwise disjoint footprints of one region.
    Union(Vec<Footprint>),
}

/// The kind of a lease (ADR-002); leases arrive with M4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseKind {
    /// Exclusive borrow.
    Exclusive,
    /// Read-only borrow.
    ReadOnly,
    /// Allocation lease into a destination region.
    Alloc {
        /// Destination region.
        dest: RegionId,
    },
}

/// A lease record (typed stub; no lease is ever established in M1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lease {
    /// The kind.
    pub kind: LeaseKind,
    /// The footprint it covers.
    pub footprint: Footprint,
    /// The principal process.
    pub principal: u32,
}

/// Read-write or read-only sharing (§4.14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedMode {
    /// Read and write.
    ReadWrite,
    /// Read only.
    ReadOnly,
}

/// A bearer shared reference (typed stub; shared storage arrives with M2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedRef {
    /// The shared region.
    pub region: RegionId,
    /// The access mode.
    pub mode: SharedMode,
}

/// A transfer unit: seals its region while pending (typed stub).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferUnit {
    /// The sealed region.
    pub region: RegionId,
}

/// Endpoint states (§4.18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointState {
    /// Not yet ready.
    Pending,
    /// Ready to be claimed.
    Ready,
    /// Claimed once.
    Claimed,
    /// Abandoned by the recipient.
    Abandoned,
    /// Failed before readiness.
    Failed,
    /// Cancelled.
    Cancelled,
}

/// A transfer endpoint (typed stub).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// The state.
    pub state: EndpointState,
    /// The recipient domain.
    pub recipient: Domain,
    /// The unit it delivers.
    pub unit: UnitId,
}

/// The authority tables: regions and subdivisions, indexed by id.
///
/// Subdivision ids start at [`Tag::FIRST_SUBDIVISION`]; the table is created with the `Shared`
/// region whose root subdivision carries [`IMAGE_SHARED_TAG`], so the first region created at
/// run time receives [`mt_core::layout::FIRST_DYNAMIC_TAG`].
#[derive(Debug)]
pub struct AuthorityTables {
    regions: Vec<Region>,
    subdivisions: Vec<Subdivision>,
    next_unit: u32,
}

impl Default for AuthorityTables {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthorityTables {
    /// Tables holding only the boot-created `Shared` region (tag [`IMAGE_SHARED_TAG`]).
    pub fn new() -> AuthorityTables {
        let mut tables = AuthorityTables {
            regions: Vec::new(),
            subdivisions: Vec::new(),
            next_unit: 1,
        };
        let shared = tables.create_region(Domain::Shared);
        debug_assert_eq!(tables.root_tag(shared), Tag(IMAGE_SHARED_TAG));
        tables
    }

    /// The boot-created shared region (image globals, class-side state).
    pub fn shared_region(&self) -> RegionId {
        RegionId(0)
    }

    /// Establishes a fresh, empty region owned by `domain` with one root subdivision (§4.12.1,
    /// `OwnedRegion create`; also the process-owned region of every new process, §4.3).
    pub fn create_region(&mut self, domain: Domain) -> RegionId {
        let region = RegionId(self.regions.len() as u32);
        let sub = self.new_subdivision(region, None, SubdivisionKind::Registered);
        self.regions.push(Region {
            domain,
            root_sub: sub,
            sealed: None,
            escrow: None,
        });
        region
    }

    fn new_subdivision(
        &mut self,
        region: RegionId,
        parent: Option<SubdivisionId>,
        kind: SubdivisionKind,
    ) -> SubdivisionId {
        let id = SubdivisionId(self.subdivisions.len() as u32 + Tag::FIRST_SUBDIVISION);
        self.subdivisions.push(Subdivision {
            region,
            parent,
            children: Vec::new(),
            kind,
            range_grants: 0,
            valid: true,
        });
        if let Some(p) = parent {
            self.subdivision_mut(p).children.push(id);
        }
        id
    }

    /// The region record.
    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(id.0 as usize)
    }

    /// Number of regions, the shared region included.
    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    /// The subdivision carrying `tag`, `None` for the reserved tags and unknown tags.
    pub fn subdivision(&self, tag: Tag) -> Option<&Subdivision> {
        let index = tag.subdivision_index()? - Tag::FIRST_SUBDIVISION;
        self.subdivisions.get(index as usize)
    }

    fn subdivision_mut(&mut self, id: SubdivisionId) -> &mut Subdivision {
        &mut self.subdivisions[(id.0 - Tag::FIRST_SUBDIVISION) as usize]
    }

    /// The tag of a region's root subdivision: what ordinary members and fresh allocations
    /// into the region carry in H1.
    pub fn root_tag(&self, region: RegionId) -> Tag {
        self.regions[region.0 as usize].root_sub.tag()
    }

    /// The region owning the objects tagged `tag`.
    pub fn region_of_tag(&self, tag: Tag) -> Option<RegionId> {
        self.subdivision(tag).map(|s| s.region)
    }

    /// Whether `tag` denotes a sealed region (allocation and structural change are rejected,
    /// §4.17.1).
    pub fn is_sealed(&self, tag: Tag) -> bool {
        self.region_of_tag(tag)
            .and_then(|r| self.region(r))
            .is_some_and(|r| r.sealed.is_some())
    }

    /// Whether the process `pid` owns `region` (§4.2: a process-owned region's baseline
    /// authority is its owner).
    pub fn owns(&self, pid: u32, region: RegionId) -> bool {
        self.region(region)
            .is_some_and(|r| r.domain == Domain::Process(pid))
    }

    /// The slow path of the barrier (ADR-002 `authority::check`): subdivision → region →
    /// (a) the context's process owns the region, or the region is shared (plain access in
    /// M1), (b) otherwise a lease would have to cover the subdivision — none exist in M1 —
    /// (c) otherwise `OwnershipError` before touching contents. Range-granted subdivisions are
    /// never cached: the caller must re-check every access, so they are reported as a denial
    /// here until M4 adds per-object range checks.
    pub fn check(&self, ctx: &AuthorityContext, tag: Tag, _op: Access) -> Result<(), AccessFault> {
        let Some(sub) = self.subdivision(tag) else {
            return Err(AccessFault::Ownership);
        };
        if sub.range_grants > 0 {
            return Err(AccessFault::Ownership);
        }
        let region = &self.regions[sub.region.0 as usize];
        match region.domain {
            Domain::Process(pid) if pid == ctx.pid => Ok(()),
            Domain::Shared => Ok(()),
            _ => Err(AccessFault::Ownership),
        }
    }

    /// Registers a child subregion under `parent` for the owner `principal` (§4.13.2). The
    /// members' H1 rewrite happens in the caller under the quiescence handshake; this records
    /// the structure and hands out the new tag.
    pub fn register_subregion(
        &mut self,
        principal: u32,
        parent: SubdivisionId,
    ) -> Result<SubdivisionId, ErrorCategory> {
        let Some(parent_sub) = self.subdivision(parent.tag()) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if !parent_sub.valid {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let region = parent_sub.region;
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.regions[region.0 as usize].sealed.is_some() {
            return Err(ErrorCategory::RegionSealed);
        }
        Ok(self.new_subdivision(region, Some(parent), SubdivisionKind::Registered))
    }

    /// Registers a range footprint over `len` logical slots from `first` of an object of
    /// `object_len` slots in subdivision `sub` (§4.13.3). Range-granted subdivisions leave the
    /// cached fast path (`range_grants > 0`).
    pub fn register_range(
        &mut self,
        principal: u32,
        sub: SubdivisionId,
        object_hash: u32,
        object_len: u32,
        first: u32,
        len: u32,
    ) -> Result<Footprint, ErrorCategory> {
        let Some(s) = self.subdivision(sub.tag()) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if !s.valid {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let region = s.region;
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.regions[region.0 as usize].sealed.is_some() {
            return Err(ErrorCategory::RegionSealed);
        }
        if first.checked_add(len).is_none_or(|end| end > object_len) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        self.subdivision_mut(sub).range_grants += 1;
        Ok(Footprint::Range {
            object_hash,
            first,
            len,
            layout_ver: 0,
        })
    }

    /// Invalidates a registered subregion (§4.13.5); its members keep their tag, which from now
    /// on grants nothing narrower than the parent. `InvalidFootprint` for roots, unknown or
    /// already invalid subdivisions; `OwnershipError` for a non-owner.
    pub fn unregister(&mut self, principal: u32, sub: SubdivisionId) -> Result<(), ErrorCategory> {
        let Some(s) = self.subdivision(sub.tag()) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if s.parent.is_none() || !s.valid {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let region = s.region;
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        self.subdivision_mut(sub).valid = false;
        Ok(())
    }

    /// Seals `region` for a transfer unit (§4.17.1): `OwnershipError` for a non-owner,
    /// `RegionSealed` when already sealed.
    pub fn seal(&mut self, principal: u32, region: RegionId) -> Result<UnitId, ErrorCategory> {
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        let r = &mut self.regions[region.0 as usize];
        if r.sealed.is_some() {
            return Err(ErrorCategory::RegionSealed);
        }
        let unit = UnitId(self.next_unit);
        self.next_unit += 1;
        r.sealed = Some(unit);
        Ok(unit)
    }

    /// Removes the seal `unit` from its region (a transfer that was abandoned before escrow).
    pub fn unseal(&mut self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        let Some(r) = self.regions.get_mut(region.0 as usize) else {
            return Err(ErrorCategory::TransferStateError);
        };
        if r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.sealed = None;
        Ok(())
    }

    /// Exclusive or read-only borrow (§4.15): not available before M4; a borrow request
    /// therefore reports the incompatible-grant category.
    pub fn lease(
        &mut self,
        _principal: u32,
        _kind: LeaseKind,
        _footprint: Footprint,
    ) -> Result<LeaseId, ErrorCategory> {
        Err(ErrorCategory::BorrowConflict)
    }

    /// Return of a lease (§4.15.7, §4.22.6): no lease exists, so the footprint is invalid.
    pub fn return_lease(&mut self, _lease: LeaseId) -> Result<(), ErrorCategory> {
        Err(ErrorCategory::InvalidFootprint)
    }

    /// Shared references (§4.14) arrive with M2: creating one for anything but the `Shared`
    /// domain is an ownership failure; the shared region itself is runtime-managed.
    pub fn share(
        &mut self,
        region: RegionId,
        _mode: SharedMode,
    ) -> Result<SharedRef, ErrorCategory> {
        match self.region(region).map(|r| r.domain) {
            Some(Domain::Shared) => Err(ErrorCategory::ResourceFailure),
            _ => Err(ErrorCategory::OwnershipError),
        }
    }

    /// Escrow of a sealed region (§4.19): the endpoint protocol arrives with M2, so the
    /// operation is invalid for every endpoint state.
    pub fn escrow(
        &mut self,
        _unit: UnitId,
        _recipient: Domain,
    ) -> Result<EndpointId, ErrorCategory> {
        Err(ErrorCategory::TransferStateError)
    }

    /// Claim of an endpoint (§4.18.3): no endpoint exists, so the operation is invalid for its
    /// state.
    pub fn claim(&mut self, _endpoint: EndpointId) -> Result<RegionId, ErrorCategory> {
        Err(ErrorCategory::TransferStateError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    fn ctx(pid: u32, home: Tag) -> AuthorityContext {
        AuthorityContext::new(pid, RegionId(1), SubdivisionId(home.0))
    }

    #[test]
    fn boot_tables_have_the_shared_region_at_image_shared_tag() {
        let t = AuthorityTables::new();
        assert_eq!(t.root_tag(t.shared_region()), Tag(IMAGE_SHARED_TAG));
        assert_eq!(t.region(t.shared_region()).unwrap().domain, Domain::Shared);
        assert_eq!(t.subdivision(Tag::RUNTIME), None);
        assert_eq!(t.subdivision(Tag::VALUE), None);
        assert_eq!(t.subdivision(Tag(99)), None);
        assert_eq!(t.region_count(), 1);
    }

    #[test]
    fn process_regions_take_dynamic_tags_in_order() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        let b = t.create_region(Domain::Process(2));
        assert_eq!(t.root_tag(a), Tag(FIRST_DYNAMIC_TAG));
        assert_eq!(t.root_tag(b), Tag(FIRST_DYNAMIC_TAG + 1));
        assert!(t.owns(1, a) && !t.owns(2, a) && t.owns(2, b));
        assert_eq!(t.region_of_tag(Tag(FIRST_DYNAMIC_TAG + 1)), Some(b));
        let c1 = ctx(1, t.root_tag(a));
        assert_eq!(t.check(&c1, t.root_tag(a), Access::Write), Ok(()));
        assert_eq!(
            t.check(&c1, t.root_tag(b), Access::Read),
            Err(AccessFault::Ownership)
        );
        assert_eq!(t.check(&c1, Tag(IMAGE_SHARED_TAG), Access::Read), Ok(()));
        assert_eq!(
            t.check(&c1, Tag(77), Access::Read),
            Err(AccessFault::Ownership)
        );
    }

    #[test]
    fn registration_sealing_and_misuse() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(a).0);
        let child = t.register_subregion(1, root).unwrap();
        assert_eq!(t.subdivision(child.tag()).unwrap().parent, Some(root));
        assert_eq!(t.subdivision(root.tag()).unwrap().children, vec![child]);
        assert_eq!(t.region_of_tag(child.tag()), Some(a));
        assert_eq!(
            t.register_subregion(2, root),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            t.register_subregion(1, SubdivisionId(500)),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(t.unregister(1, root), Err(ErrorCategory::InvalidFootprint));
        assert_eq!(t.unregister(2, child), Err(ErrorCategory::OwnershipError));
        assert_eq!(t.unregister(1, child), Ok(()));
        assert_eq!(t.unregister(1, child), Err(ErrorCategory::InvalidFootprint));
        assert_eq!(
            t.register_subregion(1, child),
            Err(ErrorCategory::InvalidFootprint)
        );
        let range = t.register_range(1, root, 0xABCD, 10, 2, 3).unwrap();
        assert!(matches!(
            range,
            Footprint::Range {
                first: 2,
                len: 3,
                ..
            }
        ));
        assert_eq!(
            t.register_range(1, root, 0xABCD, 10, 8, 3),
            Err(ErrorCategory::InvalidFootprint)
        );
        let c1 = ctx(1, root.tag());
        assert_eq!(
            t.check(&c1, root.tag(), Access::Read),
            Err(AccessFault::Ownership),
            "range-granted subdivisions are never cached"
        );
        assert_eq!(t.seal(2, a), Err(ErrorCategory::OwnershipError));
        let unit = t.seal(1, a).unwrap();
        assert!(t.is_sealed(root.tag()));
        assert_eq!(t.seal(1, a), Err(ErrorCategory::RegionSealed));
        assert_eq!(
            t.register_subregion(1, root),
            Err(ErrorCategory::RegionSealed)
        );
        assert_eq!(
            t.unseal(a, UnitId(99)),
            Err(ErrorCategory::TransferStateError)
        );
        assert_eq!(t.unseal(a, unit), Ok(()));
        assert!(!t.is_sealed(root.tag()));
    }

    #[test]
    fn later_slice_stubs_answer_their_failure_categories() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        assert_eq!(
            t.lease(1, LeaseKind::Exclusive, Footprint::Sub(SubdivisionId(3))),
            Err(ErrorCategory::BorrowConflict)
        );
        assert_eq!(
            t.return_lease(LeaseId(0)),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(
            t.share(a, SharedMode::ReadOnly),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            t.share(t.shared_region(), SharedMode::ReadWrite),
            Err(ErrorCategory::ResourceFailure)
        );
        assert_eq!(
            t.escrow(UnitId(1), Domain::Process(2)),
            Err(ErrorCategory::TransferStateError)
        );
        assert_eq!(
            t.claim(EndpointId(0)),
            Err(ErrorCategory::TransferStateError)
        );
        let lease = Lease {
            kind: LeaseKind::Alloc { dest: a },
            footprint: Footprint::Union(vec![]),
            principal: 1,
        };
        assert_eq!(lease.principal, 1);
        let endpoint = Endpoint {
            state: EndpointState::Pending,
            recipient: Domain::Escrow,
            unit: UnitId(1),
        };
        assert_eq!(endpoint.state, EndpointState::Pending);
        assert_eq!(TransferUnit { region: a }.region, a);
    }
}
