//! The runtime-protected authority tables of ADR-002: domains, regions, subdivisions,
//! registered footprints (§4.13), and typed stubs for leases, shared references, transfer units
//! and endpoints.
//!
//! Everything is addressed by id; a subdivision id is the H1 tag of the objects it contains.
//! The one exception is the per-region control object (`OwnedRegion control`), an oop the
//! tables hold as a GC root so that structural mutations (`basicResize`) can find the region's
//! registrations; it is traced through [`Roots`], never dereferenced here. The tables are owned
//! by the single interpreter of M1 (one worker); M2 moves them behind the quiescence handshake
//! of [`crate::Quiescer`].

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{ActorId, ErrorCategory, Oop, Tag};
use mt_heap::Roots;

use crate::barrier::AccessFault;
use crate::boundary::BoundaryKinds;
use crate::context::{Access, AuthorityContext};

/// The ownership domain of a region (§4.2, ADR-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Domain {
    /// Owned by a logical process.
    Process(u32),
    /// Owned by an actor (its turns act under actor authority, §14.1). The id carries its
    /// slot's generation (ADR-017 amendment "M4 slice 0"): a reclaimed actor's regions keep its
    /// id, which no later actor ever has, so they stay in its domain with nobody holding turn
    /// authority over them (§15.8), and the boundary engine still classifies their objects as
    /// actor-owned.
    Actor(ActorId),
    /// Shared under a sharing protocol (versioned cells from M2).
    Shared,
    /// In transfer escrow: no application access (§4.19).
    Escrow,
    /// Discarded forever by a managed discard (§4.20.1).
    Discarded,
    /// Runtime-protected: only declared runtime protocols.
    Runtime,
}

/// Who exercises authority in a structural operation (seal, registration, escrow publication;
/// ADR-017 A.3): a logical process and, for a turn, the actor whose turn it runs. A principal
/// holds a `Process(pid)` region it owns and, during a turn, every region of its actor's domain,
/// so a turn may seal an actor-owned region for a transfer out (§14.3). A bare pid converts into
/// the process principal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Principal {
    /// The process.
    pub pid: u32,
    /// The actor whose turn the process runs, if any.
    pub actor: Option<ActorId>,
}

impl Principal {
    /// The principal of a process that runs no turn.
    pub const fn process(pid: u32) -> Principal {
        Principal { pid, actor: None }
    }

    /// The principal of an authority context (its process and its turn's actor).
    pub fn of(ctx: &AuthorityContext) -> Principal {
        Principal {
            pid: ctx.pid,
            actor: ctx.actor,
        }
    }

    /// The domain fresh regions of this principal belong to: its actor's during a turn
    /// (ADR-017 A.3: `OwnedRegion create` inside a turn creates an actor-owned region), its
    /// process's otherwise.
    pub fn domain(&self) -> Domain {
        match self.actor {
            Some(actor) => Domain::Actor(actor),
            None => Domain::Process(self.pid),
        }
    }

    /// Whether this principal holds authority over a region of `domain`.
    pub fn holds(&self, domain: Domain) -> bool {
        match domain {
            Domain::Process(pid) => pid == self.pid,
            Domain::Actor(actor) => self.actor == Some(actor),
            _ => false,
        }
    }
}

impl From<u32> for Principal {
    fn from(pid: u32) -> Principal {
        Principal::process(pid)
    }
}

impl From<&AuthorityContext> for Principal {
    fn from(ctx: &AuthorityContext) -> Principal {
        Principal::of(ctx)
    }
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

/// Identifier of a registered footprint (§4.13); a `FootprintDescriptor` object carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
    /// Live range *grants* (borrows of ranges, M4) over members of this subdivision; while
    /// non-zero the subdivision leaves the cached fast path. Registrations never touch it.
    pub range_grants: u32,
    /// Whether the registration is still valid (an unregistered subdivision keeps its tag but
    /// grants nothing narrower than its parent).
    pub valid: bool,
}

/// The region a retired subdivision belongs to: none (ADR-017 H). A tag of a saved image that no
/// restored region carries again maps to it, and every access to an object carrying such a tag
/// fails with `OwnershipError`.
pub const NO_REGION: RegionId = RegionId(u32::MAX);

/// Why a region of a saved image could not be restored (ADR-017 H).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreError {
    /// The root tag is reserved, or the tables already issued it (regions restored out of
    /// ascending tag order, twice, or after run-time regions).
    TagTaken(Tag),
}

impl std::fmt::Display for RestoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RestoreError::TagTaken(tag) => {
                write!(f, "tag {} cannot be restored: it is taken", tag.0)
            }
        }
    }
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

/// What a registered footprint denotes (§4.11.2, §4.13). Descriptors grant nothing. The target
/// object of a range is identified by the descriptor object that carries the id (the tables hold
/// its identity hash only, never its address).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FootprintKind {
    /// Logical slots `first..first + len` (0-based) of one indexed object.
    Range {
        /// Identity hash of the target object.
        object_hash: u32,
        /// First logical slot (0-based).
        first: u32,
        /// Number of slots (0 permitted).
        len: u32,
        /// Layout version of the target at registration.
        layout_ver: u32,
    },
    /// A registered subregion (the members carry its tag).
    Subregion(SubdivisionId),
    /// A union of pairwise disjoint footprints of one region; valid while every part is.
    Union(Vec<FootprintId>),
}

/// A registration record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootprintRecord {
    /// The region the footprint belongs to.
    pub region: RegionId,
    /// What it denotes.
    pub kind: FootprintKind,
    /// Whether the registration is still established (§4.13.4–4.13.5).
    pub valid: bool,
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
    pub footprint: FootprintId,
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

/// The authority tables: regions, subdivisions and footprints, indexed by id.
///
/// Subdivision ids start at [`Tag::FIRST_SUBDIVISION`]; the table is created with the `Shared`
/// region whose root subdivision carries [`IMAGE_SHARED_TAG`], so the first region created at
/// run time receives [`mt_core::layout::FIRST_DYNAMIC_TAG`].
#[derive(Debug)]
pub struct AuthorityTables {
    regions: Vec<Region>,
    subdivisions: Vec<Subdivision>,
    footprints: Vec<FootprintRecord>,
    /// The `RegionControl` object of each region (`Oop::NULL` when none exists), a GC root.
    controls: Vec<Oop>,
    next_unit: u32,
    /// The class table of the boundary engine (ADR-011 D.2), installed at start-up from the
    /// well-known classes; the barrier's shared branch (E.3) validates every region-0 store
    /// with it. Empty until installed, which admits immediates, values and shared objects only.
    boundary_kinds: BoundaryKinds,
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
            footprints: Vec::new(),
            controls: Vec::new(),
            next_unit: 1,
            boundary_kinds: BoundaryKinds::default(),
        };
        let shared = tables.create_region(Domain::Shared);
        debug_assert_eq!(tables.root_tag(shared), Tag(IMAGE_SHARED_TAG));
        tables
    }

    /// Installs the class table of the boundary engine (ADR-011 D.2), built from the image's
    /// well-known classes at start-up.
    pub fn set_boundary_kinds(&mut self, kinds: BoundaryKinds) {
        self.boundary_kinds = kinds;
    }

    /// The class table of the boundary engine.
    pub fn boundary_kinds(&self) -> &BoundaryKinds {
        &self.boundary_kinds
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
        self.controls.push(Oop::NULL);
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

    /// The region owning the objects tagged `tag` (`None` for a retired tag, ADR-017 H).
    pub fn region_of_tag(&self, tag: Tag) -> Option<RegionId> {
        self.subdivision(tag)
            .map(|s| s.region)
            .filter(|r| (r.0 as usize) < self.regions.len())
    }

    /// The next tag a subdivision would receive: one past the highest tag issued (the
    /// high-water mark an image save records, ADR-017 H).
    pub fn next_tag(&self) -> u32 {
        self.subdivisions.len() as u32 + Tag::FIRST_SUBDIVISION
    }

    /// Whether `region` can travel in an image and be restored by its root tag (ADR-017 H): a
    /// plain region — neither sealed nor in escrow, without a `RegionControl` (`OwnedRegion
    /// create` made it, and its descriptor and control name the region by an id a restore does
    /// not keep), without registered subregions or ranges (M3 persists root subdivisions only).
    /// Answers its root tag, or what it holds.
    pub fn persistable_region(&self, region: RegionId) -> Result<Tag, &'static str> {
        let r = self.region(region).ok_or("an unknown region")?;
        if r.sealed.is_some() || r.escrow.is_some() {
            return Err("a sealed transfer unit");
        }
        if self.region_control(region) != Oop::NULL {
            return Err("a region made by OwnedRegion create");
        }
        let root = self
            .subdivision(r.root_sub.tag())
            .ok_or("an unknown subdivision")?;
        if !root.children.is_empty()
            || root.range_grants > 0
            || self
                .footprints
                .iter()
                .any(|f| f.region == region && f.valid)
        {
            return Err("registered subregions or ranges");
        }
        Ok(r.root_sub.tag())
    }

    /// Retires the region ids of a saved image (ADR-017 H): the region table grows to
    /// `regions` with regions in [`Domain::Discarded`] that grant nothing, so an id a saved
    /// object names (a descriptor, a control, a transfer unit) is never issued again. Called
    /// before [`restore_region`](Self::restore_region); a retired region has no subdivision of
    /// its own (its root is the runtime tag, which no allocation selects).
    pub fn retire_regions(&mut self, regions: u32) {
        while (self.regions.len() as u32) < regions {
            self.regions.push(Region {
                domain: Domain::Discarded,
                root_sub: SubdivisionId(0),
                sealed: None,
                escrow: None,
            });
            self.controls.push(Oop::NULL);
        }
    }

    /// Retires every tag below `next` the tables have not issued (ADR-017 H): a subdivision of
    /// no region ([`NO_REGION`]), so an object of a saved image carrying such a tag stays
    /// inaccessible and a tag is never issued twice.
    pub fn retire_tags(&mut self, next: u32) {
        while self.next_tag() < next {
            self.subdivisions.push(Subdivision {
                region: NO_REGION,
                parent: None,
                children: Vec::new(),
                kind: SubdivisionKind::Registered,
                range_grants: 0,
                valid: false,
            });
        }
    }

    /// Restores a region of a saved image (ADR-017 H): a fresh region owned by `domain` whose
    /// root subdivision carries `root_tag` again, so the objects saved with that tag in H1 are
    /// its members. The subdivision table grows to the tag, the gap filled with retired tags
    /// ([`retire_tags`](Self::retire_tags)); regions are restored in ascending tag order.
    pub fn restore_region(
        &mut self,
        domain: Domain,
        root_tag: Tag,
    ) -> Result<RegionId, RestoreError> {
        match root_tag.subdivision_index() {
            Some(index) if index >= self.next_tag() => self.retire_tags(index),
            _ => return Err(RestoreError::TagTaken(root_tag)),
        }
        let region = self.create_region(domain);
        debug_assert_eq!(self.root_tag(region), root_tag);
        Ok(region)
    }

    /// Whether `tag` denotes a sealed region (allocation and structural change are rejected,
    /// §4.17.1).
    pub fn is_sealed(&self, tag: Tag) -> bool {
        self.region_of_tag(tag)
            .and_then(|r| self.region(r))
            .is_some_and(|r| r.sealed.is_some())
    }

    /// Whether `principal` owns `region` (§4.2: a process-owned region's baseline authority is
    /// its owner; §14.1: an actor-owned region's is the actor's active turn). A bare pid is the
    /// process principal.
    pub fn owns(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        let principal = principal.into();
        self.region(region)
            .is_some_and(|r| principal.holds(r.domain))
    }

    /// Records the `RegionControl` object of `region` (a GC root of the tables).
    pub fn set_region_control(&mut self, region: RegionId, control: Oop) {
        if let Some(slot) = self.controls.get_mut(region.0 as usize) {
            *slot = control;
        }
    }

    /// The `RegionControl` object of `region`, or `Oop::NULL`.
    pub fn region_control(&self, region: RegionId) -> Oop {
        self.controls
            .get(region.0 as usize)
            .copied()
            .unwrap_or(Oop::NULL)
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
        // A retired tag of a saved image belongs to no region (ADR-017 H).
        let Some(region) = self.regions.get(sub.region.0 as usize) else {
            return Err(AccessFault::Ownership);
        };
        match region.domain {
            Domain::Process(pid) if pid == ctx.pid => Ok(()),
            // Turn authority (§14.1; ADR-017 A.3): only a context built by `for_turn` carries an
            // actor, and it admits that actor's regions; a reference to the actor grants
            // nothing.
            Domain::Actor(actor) if ctx.actor == Some(actor) => Ok(()),
            Domain::Shared => Ok(()),
            // An alias into an escrowed or discarded unit fails before touching contents
            // (§4.19, §4.20.1; F-34.3-033; ADR-011 E.3): the quiescence handshake at escrow and
            // discard flushed the producer's caches, which is why the alias reaches this path.
            Domain::Escrow | Domain::Discarded => Err(AccessFault::Ownership),
            Domain::Process(_) | Domain::Actor(_) | Domain::Runtime => Err(AccessFault::Ownership),
        }
    }

    fn structural_check(
        &self,
        principal: Principal,
        region: RegionId,
    ) -> Result<(), ErrorCategory> {
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.regions[region.0 as usize].sealed.is_some() {
            return Err(ErrorCategory::RegionSealed);
        }
        Ok(())
    }

    fn add_footprint(&mut self, region: RegionId, kind: FootprintKind) -> FootprintId {
        self.footprints.push(FootprintRecord {
            region,
            kind,
            valid: true,
        });
        FootprintId(self.footprints.len() as u32 - 1)
    }

    /// Registers a child subregion under `parent` for the owner `principal` (§4.13.2) and
    /// answers its subdivision (the tag the caller writes into the members' H1 under the
    /// quiescence handshake) together with the footprint record.
    pub fn register_subregion(
        &mut self,
        principal: impl Into<Principal>,
        parent: SubdivisionId,
    ) -> Result<(SubdivisionId, FootprintId), ErrorCategory> {
        let principal = principal.into();
        let Some(parent_sub) = self.subdivision(parent.tag()) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        if !parent_sub.valid {
            return Err(ErrorCategory::InvalidFootprint);
        }
        let region = parent_sub.region;
        self.structural_check(principal, region)?;
        let sub = self.new_subdivision(region, Some(parent), SubdivisionKind::Registered);
        let id = self.add_footprint(region, FootprintKind::Subregion(sub));
        Ok((sub, id))
    }

    /// Registers a range footprint over `len` logical slots from `first` (0-based) of a member
    /// object with `object_len` slots and identity hash `object_hash` (§4.13.3). Membership and
    /// overlap with other registrations of the same object are checked by the caller, which
    /// holds the objects.
    pub fn register_range(
        &mut self,
        principal: impl Into<Principal>,
        region: RegionId,
        object_hash: u32,
        object_len: u32,
        first: u32,
        len: u32,
    ) -> Result<FootprintId, ErrorCategory> {
        let principal = principal.into();
        if self.region(region).is_none() {
            return Err(ErrorCategory::InvalidFootprint);
        }
        self.structural_check(principal, region)?;
        if first.checked_add(len).is_none_or(|end| end > object_len) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        Ok(self.add_footprint(
            region,
            FootprintKind::Range {
                object_hash,
                first,
                len,
                layout_ver: 0,
            },
        ))
    }

    /// A union footprint over valid footprints of one region (§4.13.1); pairwise disjointness
    /// is checked by the caller, which holds the targets. Unions are not registrations: they
    /// do not appear in a region's registration list.
    pub fn create_union(
        &mut self,
        region: RegionId,
        parts: &[FootprintId],
    ) -> Result<FootprintId, ErrorCategory> {
        if self.region(region).is_none()
            || parts.is_empty()
            || parts.iter().any(|&p| {
                !self.footprint_is_valid(p) || self.footprint(p).is_some_and(|f| f.region != region)
            })
        {
            return Err(ErrorCategory::InvalidFootprint);
        }
        Ok(self.add_footprint(region, FootprintKind::Union(parts.to_vec())))
    }

    /// The footprint record of `id`.
    pub fn footprint(&self, id: FootprintId) -> Option<&FootprintRecord> {
        self.footprints.get(id.0 as usize)
    }

    /// Whether the registration `id` is established: its record is valid and, for a union,
    /// every part is (§4.13.4).
    pub fn footprint_is_valid(&self, id: FootprintId) -> bool {
        match self.footprint(id) {
            Some(record) if record.valid => match &record.kind {
                FootprintKind::Union(parts) => parts.iter().all(|&p| self.footprint_is_valid(p)),
                _ => true,
            },
            _ => false,
        }
    }

    /// Invalidates the registration `id` atomically (a structural mutation the registration
    /// cannot survive, §4.13.4). A subregion's members keep their tag, which from now on grants
    /// nothing narrower than the parent.
    pub fn invalidate(&mut self, id: FootprintId) {
        if let Some(record) = self.footprints.get_mut(id.0 as usize) {
            record.valid = false;
            if let FootprintKind::Subregion(sub) = record.kind {
                self.subdivision_mut(sub).valid = false;
            }
        }
    }

    /// Unregisters `id` on behalf of `principal` (§4.13.5): `OwnershipError` for a non-owner,
    /// `InvalidFootprint` for an unknown, already invalid or union footprint.
    pub fn unregister(
        &mut self,
        principal: impl Into<Principal>,
        id: FootprintId,
    ) -> Result<(), ErrorCategory> {
        let principal = principal.into();
        let Some(record) = self.footprint(id) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        let region = record.region;
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        if !record.valid || matches!(record.kind, FootprintKind::Union(_)) {
            return Err(ErrorCategory::InvalidFootprint);
        }
        self.invalidate(id);
        Ok(())
    }

    /// Seals `region` for a transfer unit (§4.17.1): `OwnershipError` for a non-owner,
    /// `RegionSealed` when already sealed.
    pub fn seal(
        &mut self,
        principal: impl Into<Principal>,
        region: RegionId,
    ) -> Result<UnitId, ErrorCategory> {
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
        _footprint: FootprintId,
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

    /// Escrow publication (§4.18.3; ADR-011 C.3): the producer `principal` loses its authority
    /// over `region`, which the unit `unit` seals, and the region enters [`Domain::Escrow`] held
    /// for `endpoint`. `OwnershipError` for a non-owner, `TransferStateError` when the region is
    /// not sealed by `unit` or is already in escrow. The caller runs the quiescence handshake so
    /// that retained producer aliases reach the slow path (ADR-002).
    pub fn publish_escrow(
        &mut self,
        region: RegionId,
        unit: UnitId,
        principal: impl Into<Principal>,
        endpoint: EndpointId,
    ) -> Result<(), ErrorCategory> {
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        let r = &mut self.regions[region.0 as usize];
        if r.sealed != Some(unit) || r.escrow.is_some() {
            return Err(ErrorCategory::TransferStateError);
        }
        r.domain = Domain::Escrow;
        r.escrow = Some(endpoint);
        Ok(())
    }

    /// Claim acceptance (§4.19.2): the unit leaves escrow and `region` becomes owned by
    /// `recipient`; the region stays sealed by `unit` until the new owner unseals it (§4.17.3).
    /// `TransferStateError` unless the region is in escrow under `unit`.
    pub fn claim_escrow(
        &mut self,
        region: RegionId,
        unit: UnitId,
        recipient: Domain,
    ) -> Result<(), ErrorCategory> {
        let Some(r) = self.regions.get_mut(region.0 as usize) else {
            return Err(ErrorCategory::TransferStateError);
        };
        if r.domain != Domain::Escrow || r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.domain = recipient;
        r.escrow = None;
        Ok(())
    }

    /// A transfer envelope's acceptance (§15.2 items 2–3; ADR-017 B.4): the region `unit` seals
    /// moves from `principal` straight to `recipient` (an actor's domain), without escrow. The
    /// region stays sealed until the new owner unseals it, as after a claim (§4.17.3).
    /// `OwnershipError` unless `principal` owns the region, `TransferStateError` unless `unit`
    /// seals it outside escrow. The caller runs it inside a world stop, after every envelope of
    /// the message was checked (all or none), and flushes the sender's caches afterwards
    /// (ADR-015 H4), so a retained alias faults.
    pub fn transfer_to(
        &mut self,
        region: RegionId,
        unit: UnitId,
        principal: impl Into<Principal>,
        recipient: Domain,
    ) -> Result<(), ErrorCategory> {
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        let r = &mut self.regions[region.0 as usize];
        if r.sealed != Some(unit) || r.escrow.is_some() {
            return Err(ErrorCategory::TransferStateError);
        }
        r.domain = recipient;
        Ok(())
    }

    /// Managed discard (§4.20.1): application authority over `region` is revoked forever; the
    /// region becomes [`Domain::Discarded`] whether it was in escrow (abandonment of a `Ready`
    /// endpoint, recipient termination) or still the producer's (a result offered to an
    /// abandoned endpoint, §4.20.2). `TransferStateError` unless `unit` seals the region or the
    /// region is already discarded.
    pub fn discard(&mut self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        let Some(r) = self.regions.get_mut(region.0 as usize) else {
            return Err(ErrorCategory::TransferStateError);
        };
        if r.domain == Domain::Discarded {
            return Ok(());
        }
        if r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.domain = Domain::Discarded;
        r.escrow = None;
        Ok(())
    }
}

impl Roots for AuthorityTables {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.controls.iter_mut().for_each(visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    fn ctx(pid: u32, home: Tag) -> AuthorityContext {
        AuthorityContext::new(pid, RegionId(1), SubdivisionId(home.0))
    }

    /// The actor id of `slot` under generation 0.
    fn actor(slot: u32) -> ActorId {
        ActorId::new(slot, 0)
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
        assert_eq!(t.region_control(RegionId(0)), Oop::NULL);
    }

    #[test]
    fn restored_regions_keep_their_tags_and_retired_ones_grant_nothing() {
        // ADR-017 H: the ids and tags of a saved image are retired, the actor regions restored
        // with their root tags; nothing issued later collides with either.
        let mut saved = AuthorityTables::new();
        let process = saved.create_region(Domain::Process(3));
        let home = saved.create_region(Domain::Actor(actor(0)));
        let (process_tag, home_tag) = (saved.root_tag(process), saved.root_tag(home));
        let (regions, next) = (saved.region_count() as u32, saved.next_tag());
        assert_eq!(saved.persistable_region(home), Ok(home_tag));
        let mut t = AuthorityTables::new();
        t.retire_regions(regions);
        let restored = t.restore_region(Domain::Actor(actor(0)), home_tag).unwrap();
        t.retire_tags(next);
        assert_eq!(t.root_tag(restored), home_tag);
        assert!(restored.0 >= regions, "restored regions take fresh ids");
        assert_eq!(t.region(process).unwrap().domain, Domain::Discarded);
        assert_eq!(t.region_of_tag(process_tag), None);
        let turn = AuthorityContext::for_turn(9, restored, SubdivisionId(home_tag.0), actor(0));
        assert_eq!(t.check(&turn, home_tag, Access::Write), Ok(()));
        let old_owner = ctx(3, process_tag);
        assert_eq!(
            t.check(&old_owner, process_tag, Access::Read),
            Err(AccessFault::Ownership)
        );
        assert_eq!(
            t.restore_region(Domain::Actor(actor(1)), home_tag),
            Err(RestoreError::TagTaken(home_tag))
        );
        let fresh = t.create_region(Domain::Process(1));
        assert!(t.root_tag(fresh).0 >= next && fresh.0 > restored.0);
        // A region `OwnedRegion create` made, or a sealed one, does not travel.
        let mut s = AuthorityTables::new();
        let made = s.create_region(Domain::Actor(actor(0)));
        s.set_region_control(made, Oop::small_integer(1).unwrap());
        assert!(s.persistable_region(made).is_err());
        let sealed = s.create_region(Domain::Actor(actor(0)));
        s.seal(
            Principal {
                pid: 0,
                actor: Some(actor(0)),
            },
            sealed,
        )
        .unwrap();
        assert!(s.persistable_region(sealed).is_err());
    }

    #[test]
    fn turn_authority_admits_the_turns_actor_only() {
        // ADR-017 A.3, §14.1: a turn's context admits its actor's regions; no other context
        // does, and a reference grants nothing (the tables never see one).
        let mut t = AuthorityTables::new();
        let home = t.create_region(Domain::Actor(actor(4)));
        let other = t.create_region(Domain::Actor(actor(5)));
        let owned = t.create_region(Domain::Process(9));
        let (home_tag, other_tag) = (t.root_tag(home), t.root_tag(other));
        let turn = AuthorityContext::for_turn(9, home, SubdivisionId(home_tag.0), actor(4));
        assert_eq!(t.check(&turn, home_tag, Access::Write), Ok(()));
        assert_eq!(
            t.check(&turn, other_tag, Access::Read),
            Err(AccessFault::Ownership),
            "another actor's region"
        );
        let plain = AuthorityContext::new(9, owned, SubdivisionId(t.root_tag(owned).0));
        assert_eq!(
            t.check(&plain, home_tag, Access::Read),
            Err(AccessFault::Ownership),
            "a process outside the turn, even with the turn's pid"
        );
        // Structural operations follow the principal (§14.3: a turn seals for a transfer out).
        assert!(t.owns(&turn, home) && !t.owns(&turn, other) && !t.owns(9, home));
        assert_eq!(t.seal(9, home), Err(ErrorCategory::OwnershipError));
        assert!(t.seal(&turn, home).is_ok());
        assert_eq!(Principal::of(&turn).domain(), Domain::Actor(actor(4)));
        assert_eq!(Principal::process(9).domain(), Domain::Process(9));
    }

    #[test]
    fn a_reused_actor_slot_gains_nothing_of_the_reclaimed_actors_regions() {
        // ADR-017 amendment "M4 slice 0": a reclaimed actor's slot is reused under the next
        // generation. Its regions keep the old id, so a turn of the slot's next actor is denied
        // there exactly as any other principal is (§14.1, §15.8), structurally too.
        let mut t = AuthorityTables::new();
        let (old, new) = (ActorId::new(4, 0), ActorId::new(4, 1));
        let kept = t.create_region(Domain::Actor(old));
        let home = t.create_region(Domain::Actor(new));
        let (kept_tag, home_tag) = (t.root_tag(kept), t.root_tag(home));
        let turn = AuthorityContext::for_turn(12, home, SubdivisionId(home_tag.0), new);
        assert_eq!(t.check(&turn, home_tag, Access::Write), Ok(()));
        for access in [Access::Read, Access::Write] {
            assert_eq!(
                t.check(&turn, kept_tag, access),
                Err(AccessFault::Ownership),
                "the reclaimed actor's region"
            );
        }
        assert!(t.owns(&turn, home) && !t.owns(&turn, kept));
        assert!(!Principal::of(&turn).holds(Domain::Actor(old)));
        assert_eq!(t.seal(&turn, kept), Err(ErrorCategory::OwnershipError));
        assert_eq!(Principal::of(&turn).domain(), Domain::Actor(new));
    }

    #[test]
    fn a_transfer_envelope_moves_a_sealed_region_into_the_actor() {
        // ADR-017 B.4: the sender's sealed region becomes the actor's, still sealed; the sender
        // loses authority, the actor's turn gains it and may unseal.
        let mut t = AuthorityTables::new();
        let unit_region = t.create_region(Domain::Process(3));
        let tag = t.root_tag(unit_region);
        assert_eq!(
            t.transfer_to(unit_region, UnitId(1), 3, Domain::Actor(actor(7))),
            Err(ErrorCategory::TransferStateError),
            "not sealed"
        );
        let unit = t.seal(3, unit_region).unwrap();
        assert_eq!(
            t.transfer_to(unit_region, unit, 4, Domain::Actor(actor(7))),
            Err(ErrorCategory::OwnershipError),
            "not the owner"
        );
        assert_eq!(
            t.transfer_to(unit_region, unit, 3, Domain::Actor(actor(7))),
            Ok(())
        );
        let sender = AuthorityContext::new(3, unit_region, SubdivisionId(tag.0));
        assert_eq!(
            t.check(&sender, tag, Access::Read),
            Err(AccessFault::Ownership)
        );
        let turn = AuthorityContext::for_turn(8, unit_region, SubdivisionId(tag.0), actor(7));
        assert_eq!(t.check(&turn, tag, Access::Write), Ok(()));
        assert!(t.is_sealed(tag));
        assert_eq!(t.unseal(unit_region, unit), Ok(()));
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
        let control = Oop::small_integer(5).unwrap();
        t.set_region_control(b, control);
        assert_eq!(t.region_control(b), control);
        let mut visited = 0;
        t.trace(&mut |_| visited += 1);
        assert_eq!(visited, 3, "one control slot per region");
    }

    #[test]
    fn registration_sealing_and_misuse() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(a).0);
        let (child, child_fp) = t.register_subregion(1, root).unwrap();
        assert_eq!(t.subdivision(child.tag()).unwrap().parent, Some(root));
        assert_eq!(t.subdivision(root.tag()).unwrap().children, vec![child]);
        assert_eq!(t.region_of_tag(child.tag()), Some(a));
        assert!(t.footprint_is_valid(child_fp));
        assert_eq!(
            t.register_subregion(2, root),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            t.register_subregion(1, SubdivisionId(500)),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(
            t.unregister(2, child_fp),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(t.unregister(1, child_fp), Ok(()));
        assert!(!t.footprint_is_valid(child_fp));
        assert!(!t.subdivision(child.tag()).unwrap().valid);
        assert_eq!(
            t.unregister(1, child_fp),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(
            t.register_subregion(1, child),
            Err(ErrorCategory::InvalidFootprint)
        );
        let c1 = ctx(1, root.tag());
        assert_eq!(
            t.check(&c1, child.tag(), Access::Write),
            Ok(()),
            "members of an unregistered subregion keep the owner's authority"
        );
        let range = t.register_range(1, a, 0xABCD, 10, 1, 3).unwrap();
        assert!(matches!(
            t.footprint(range).unwrap().kind,
            FootprintKind::Range {
                first: 1,
                len: 3,
                ..
            }
        ));
        assert_eq!(
            t.register_range(1, a, 0xABCD, 10, 8, 3),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(
            t.register_range(2, a, 0xABCD, 10, 0, 1),
            Err(ErrorCategory::OwnershipError)
        );
        assert_eq!(
            t.check(&c1, root.tag(), Access::Read),
            Ok(()),
            "registrations grant nothing and do not leave the fast path"
        );
        let zero = t.register_range(1, a, 0xABCD, 10, 9, 0).unwrap();
        let union = t.create_union(a, &[range, zero]).unwrap();
        assert!(t.footprint_is_valid(union));
        t.invalidate(zero);
        assert!(
            !t.footprint_is_valid(union),
            "a union is valid while every part is"
        );
        assert_eq!(
            t.create_union(a, &[range, zero]),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert_eq!(t.create_union(a, &[]), Err(ErrorCategory::InvalidFootprint));
        assert_eq!(t.unregister(1, union), Err(ErrorCategory::InvalidFootprint));
        assert_eq!(t.unregister(1, zero), Err(ErrorCategory::InvalidFootprint));
        assert_eq!(
            t.unregister(1, FootprintId(99)),
            Err(ErrorCategory::InvalidFootprint)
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
            t.register_range(1, a, 1, 10, 0, 1),
            Err(ErrorCategory::RegionSealed)
        );
        assert_eq!(
            t.unseal(a, UnitId(99)),
            Err(ErrorCategory::TransferStateError)
        );
        assert_eq!(t.unseal(a, unit), Ok(()));
        assert!(!t.is_sealed(root.tag()));
        let b = t.create_region(Domain::Process(1));
        assert_eq!(
            t.create_union(b, &[range]),
            Err(ErrorCategory::InvalidFootprint),
            "one region only"
        );
    }

    #[test]
    fn escrow_claim_and_discard_move_a_sealed_region_between_domains() {
        // §4.18.3 publication, §4.19.2 claim, §4.20.1 managed discard (ADR-011 C.3).
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        let unit = t.seal(1, a).unwrap();
        assert_eq!(
            t.publish_escrow(a, unit, 2, EndpointId(7)),
            Err(ErrorCategory::OwnershipError),
            "only the owner publishes"
        );
        assert_eq!(t.publish_escrow(a, unit, 1, EndpointId(7)), Ok(()));
        let r = t.region(a).unwrap();
        assert_eq!(r.domain, Domain::Escrow);
        assert_eq!(r.escrow, Some(EndpointId(7)));
        assert_eq!(r.sealed, Some(unit), "the seal survives escrow");
        assert_eq!(
            t.publish_escrow(a, unit, 1, EndpointId(7)),
            Err(ErrorCategory::OwnershipError),
            "the producer lost its authority"
        );
        // An alias into the escrowed region fails before touching contents (F-34.3-033).
        let tag = t.root_tag(a);
        assert_eq!(
            t.check(&ctx(1, tag), tag, Access::Read),
            Err(AccessFault::Ownership)
        );
        // Claim: the recipient owns the region and may unseal it (§4.17.3).
        assert_eq!(t.claim_escrow(a, unit, Domain::Process(2)), Ok(()));
        let r = t.region(a).unwrap();
        assert_eq!(r.domain, Domain::Process(2));
        assert_eq!(r.escrow, None);
        assert!(t.owns(2, a));
        assert_eq!(t.check(&ctx(2, tag), tag, Access::Write), Ok(()));
        assert_eq!(
            t.claim_escrow(a, unit, Domain::Process(2)),
            Err(ErrorCategory::TransferStateError),
            "a second claim finds no escrow"
        );
        assert_eq!(t.unseal(a, unit), Ok(()));
        // Discard of a second unit from escrow, then idempotent.
        let b = t.create_region(Domain::Process(1));
        let unit_b = t.seal(1, b).unwrap();
        assert_eq!(t.publish_escrow(b, unit_b, 1, EndpointId(8)), Ok(()));
        assert_eq!(t.discard(b, unit_b), Ok(()));
        assert_eq!(t.region(b).unwrap().domain, Domain::Discarded);
        assert_eq!(t.discard(b, unit_b), Ok(()), "idempotent");
        assert_eq!(
            t.claim_escrow(b, unit_b, Domain::Process(2)),
            Err(ErrorCategory::TransferStateError),
            "a discarded unit is never claimable (§4.20.1)"
        );
        let tag_b = t.root_tag(b);
        assert_eq!(
            t.check(&ctx(1, tag_b), tag_b, Access::Read),
            Err(AccessFault::Ownership),
            "no authority revival"
        );
        // Discard straight from the producer's domain (a result offered to an abandoned
        // endpoint, §4.20.2) needs the unit's seal.
        let c = t.create_region(Domain::Process(1));
        assert_eq!(
            t.discard(c, UnitId(99)),
            Err(ErrorCategory::TransferStateError)
        );
        let unit_c = t.seal(1, c).unwrap();
        assert_eq!(t.discard(c, unit_c), Ok(()));
        assert_eq!(t.region(c).unwrap().domain, Domain::Discarded);
    }

    #[test]
    fn later_slice_stubs_answer_their_failure_categories() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
        assert_eq!(
            t.lease(1, LeaseKind::Exclusive, FootprintId(0)),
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
        // Escrow needs the unit's seal (§4.18.3), a claim needs escrow (§4.19.2).
        assert_eq!(
            t.publish_escrow(a, UnitId(1), 1, EndpointId(0)),
            Err(ErrorCategory::TransferStateError)
        );
        assert_eq!(
            t.claim_escrow(a, UnitId(1), Domain::Process(2)),
            Err(ErrorCategory::TransferStateError)
        );
        assert_eq!(
            t.discard(a, UnitId(1)),
            Err(ErrorCategory::TransferStateError)
        );
        let lease = Lease {
            kind: LeaseKind::Alloc { dest: a },
            footprint: FootprintId(0),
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
