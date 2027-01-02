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
//!
//! # Storage (ADR-018 A.7, G.3; slice M4.0)
//!
//! Regions, subdivisions and footprints are held **by id in maps** rather than vectors, each
//! with a high-water mark: ids are issued in ascending order and never reissued, and so are tags
//! until a full collection proves one absent (below). A tag
//! below the mark without a subdivision record is **retired** and belongs to no region — the
//! `NO_REGION` semantics of ADR-017 H, now without a record per tag — and two bits per retired
//! tag record the kind of its former region, a process's, an actor's or a managed discard
//! ([`RetiredKind`]), and one more whether it was sealed, so the boundary engine classifies an
//! object of a retired region and `is_sealed` answers exactly as before; one bit per retired
//! region id keeps its descriptor's `isSealed` ([`AuthorityTables::region_is_sealed`]). A freed
//! footprint record leaves one bit, its validity at that moment, so `FootprintDescriptor
//! isValid` answers as it did. [`AuthorityTables::retire_region`] and
//! [`AuthorityTables::free_footprint`] are the storage operations; when they run — a forgotten
//! process, a reclaimed actor, a discard, a returned lease — is WS-A7's and WS-A8's (G.3, C.7).
//! The **tag budget** ([`TagBudget`]) counts the tags issued and the tag credits admissions
//! hold (D.2): an image lineage holds at most [`TagBudget::limit`] tags at once.
//!
//! # The census and the reissue of retired tags (ADR-022 J rows 5 and 6; slice WS-A12.3)
//!
//! A retired tag may still be carried by an object something reaches — a retained alias, which
//! must keep failing —, so it is issued again only once a full collection has proved that no live
//! object carries it: every retired tag **awaits a census** (a list of runs of tags, appended as
//! tags retire); a collection whose hooks see one waiting ([`AuthorityTables::census_limit`]) notes
//! every survivor's H1 tag in a bitmap over the issued range (`mt_heap::census`)
//! and, the world still stopped, hands it to [`AuthorityTables::reissue_absent`], which turns every
//! awaiting tag the census proves absent into a **free** tag — its kind bits cleared — and
//! `mt_authority::TagReissue` flushes every authority cache inside the round. A free tag is
//! issued again before the high-water mark grows, with a fresh record (`range_grants` 0, the
//! parent and kind of its new creation, no lease): by [`AuthorityTables::create_region`], a
//! registration, a lease's fresh storage, and a worker's batch, which takes a run of free tags.
//! A tag a live grant, a lease, a pending registration or a batch names is never reissued: grants
//! and leases name live subdivisions only (a region a grant names never retires; ADR-022's notes
//! of slice A12.2), a pending registration holds no tag, and a tag in a batch the tables still
//! hold waits until the batch leaves them. A tag a live object carries stays awaiting, census
//! after census, until the object dies.
//!
//! # Creation and retirement (ADR-018 G.3; WS-A7)
//!
//! Run-time creation takes a tag from the budget: [`AuthorityTables::try_create_region`] and a
//! subregion registration refuse a spent budget before any effect (`ResourceExhausted` to the
//! program), and [`AuthorityTables::create_region_from_credit`] turns a credit an admission
//! secured into the tag of the region it creates — a child's lazy home region, an actor's home —
//! so that creation cannot fail. [`AuthorityTables::create_region`] stays the uncounted form of
//! the boot, a restore and the tests. Retirement is batched: the owners that can never hold
//! authority again — forgotten processes, reclaimed actors — are matched against the live regions
//! once ([`AuthorityTables::retirement_candidates`]) and their regions retire together
//! ([`AuthorityTables::retire`]), the footprint records of every one of them freed in one pass —
//! sealed ones too, since only their owner could unseal them, and with them every managed discard,
//! which nobody can ever hold again (WS-A7, slice A7.4).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{ActorId, ErrorCategory, LeaseIdx, Oop, Tag};
use mt_heap::{Roots, Stretches, Visit};
pub use mt_ledger::LeaseKind;

use crate::barrier::AccessFault;
use crate::boundary::{BoundaryKinds, Units};
use crate::context::{Access, AuthorityContext};
use crate::grant_versions::GrantSubject;
use crate::orecs::StripeTable;

/// The ownership domain of a region (§4.2, ADR-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Domain {
    /// Owned by a logical process (its 48-bit pid since M4.0, ADR-018 A.1).
    Process(u64),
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

impl Domain {
    /// The SmallInteger that names this domain as the manager of a shared storage in the slots of the
    /// storage and of its control (§4.14.4: "The creating process or actor domain owns the
    /// management capability"): a process by its pid, an actor by its packed id `p` as `-1 - p`.
    /// `None` for a domain that manages none.
    pub fn manager_payload(self) -> Option<i64> {
        match self {
            Domain::Process(pid) => i64::try_from(pid).ok(),
            Domain::Actor(actor) => actor.pack().map(|packed| -1 - packed),
            _ => None,
        }
    }

    /// The domain that [`manager_payload`](Self::manager_payload) wrote.
    pub fn from_manager_payload(payload: i64) -> Option<Domain> {
        match u64::try_from(payload) {
            Ok(pid) => Some(Domain::Process(pid)),
            Err(_) => ActorId::unpack(-1 - payload).map(Domain::Actor),
        }
    }
}

/// Who exercises authority in a structural operation (seal, registration, escrow publication;
/// ADR-017 A.3): a logical process and, for a turn, the actor whose turn it runs. A principal
/// holds a `Process(pid)` region it owns and, during a turn, every region of its actor's domain,
/// so a turn may seal an actor-owned region for a transfer out (§14.3). A bare pid converts into
/// the process principal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Principal {
    /// The process (a 48-bit pid, ADR-018 A.1).
    pub pid: u64,
    /// The actor whose turn the process runs, if any.
    pub actor: Option<ActorId>,
}

impl Principal {
    /// The principal of a process that runs no turn.
    pub const fn process(pid: u64) -> Principal {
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

impl From<u64> for Principal {
    fn from(pid: u64) -> Principal {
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
pub struct RegionId(pub u64);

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
pub struct UnitId(pub u64);

/// Identifier of a transfer endpoint (§4.18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EndpointId(pub u32);

/// Identifier of a registered footprint (§4.13); a `FootprintDescriptor` object carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FootprintId(pub u64);

/// How a subdivision came to exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubdivisionKind {
    /// Registered by the owner (§4.13.2) or the root subdivision of a region.
    Registered,
    /// The fresh-storage footprint of an allocation lease (§4.21.5; ADR-018 C.1), under the
    /// [`LeaseIdx`] the ledger's record and the grant entry share (A.1).
    Fresh(LeaseIdx),
    /// The fresh storage of the default allocation lease of the structured child `pid` (§4.3,
    /// §4.21.2; ADR-018 A9.1), which has no lease index: the tables know it by its holder.
    Default(mt_core::Pid),
}

/// Where on the global version clock ([`crate::shared::GVC`]) authority over a subdivision's
/// storage last came back to those it was withheld from, by an event of another execution (§3.4.1;
/// ADR-019 C.2): the return of an ordinary grant, the end of an allocation lease, a unit's
/// acceptance by an actor. An attempt that takes the authority afterwards does so under a view that
/// contains the event (`AuthorityTables::returned_since`, `AccessMode::takes_authority`).
///
/// A position is the clock's value at the event plus one, what an ordinary shared write at that
/// moment would release its orec at; 0 is no event. Two are kept, since the return of a read-only
/// grant gives back the right to write alone. They are atomics because a default allocation lease
/// ends under the tables' read lock. They live and go with the subdivision's record, two words of
/// 64 bits that never wrap, and no image holds them: no attempt spans a save. An exclusive grant
/// over a shared storage keeps a pair of its own (`Grant::returned`).
#[derive(Debug, Default)]
pub struct ReturnPositions {
    reads: AtomicU64,
    writes: AtomicU64,
}

impl ReturnPositions {
    /// Records an event that gives back the right to write and, unless `writes_only`, the right to
    /// read. The caller calls it after the last access under the authority that ends and before
    /// the authority it gives back is usable: before the grant, the lease's `live` or the region's
    /// domain changes. The clock is read sequentially consistent (ADR-019 D.3's argument, the
    /// event's read of the clock in the place of a write's). Allocation-free, no tick.
    pub(crate) fn record(&self, writes_only: bool) {
        let position = crate::shared::GVC.load(Ordering::SeqCst) + 1;
        if !writes_only {
            self.reads.fetch_max(position, Ordering::AcqRel);
        }
        self.writes.fetch_max(position, Ordering::AcqRel);
    }

    /// The position since which `op` is given back, 0 when no event gave it.
    pub fn since(&self, op: Access) -> u64 {
        match op {
            Access::Read => self.reads.load(Ordering::Acquire),
            Access::Write => self.writes.load(Ordering::Acquire),
        }
    }
}

impl Clone for ReturnPositions {
    fn clone(&self) -> ReturnPositions {
        ReturnPositions {
            reads: AtomicU64::new(self.since(Access::Read)),
            writes: AtomicU64::new(self.since(Access::Write)),
        }
    }
}

impl PartialEq for ReturnPositions {
    fn eq(&self, other: &ReturnPositions) -> bool {
        self.since(Access::Read) == other.since(Access::Read)
            && self.since(Access::Write) == other.since(Access::Write)
    }
}

impl Eq for ReturnPositions {}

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
    /// Whether the registration is still valid. An unregistered subregion's members keep its tag, but it
    /// grants nothing narrower than its parent, whose direct members they are (§4.13.5).
    pub valid: bool,
    /// How many of `children` retired since the list was last compacted (ADR-018 A9.1: a
    /// retired default subdivision leaves its parent's list lazily, so retiring stays O(1)
    /// amortised).
    pub retired_children: u32,
    /// How many objects carry the tag of a registered subregion: as many as it was registered with
    /// ([`note_members`](AuthorityTables::note_members)), and once it has ended one fewer for each that is
    /// registered anew ([`members_leave`](AuthorityTables::members_leave)). Exact but for members
    /// that have died, which still count: a subregion never gains one, and an object leaves its tag
    /// nowhere else. None before, and for a subdivision of any other kind. A valid one without a member is an
    /// empty footprint, which overlaps nothing (§4.13.4).
    pub members: Option<u32>,
    /// Where on the global version clock authority over its storage last came back by an event of
    /// another execution (§3.4.1; ADR-019 C.2).
    pub returned: ReturnPositions,
}

/// The region a retired subdivision belongs to: none (ADR-017 H). A tag of a saved image that no
/// restored region carries again maps to it, and every access to an object carrying such a tag
/// fails with `OwnershipError`. Since M4.0 a retired tag has no subdivision record at all (it is
/// a tag below [`AuthorityTables::next_tag`] that the map does not hold, ADR-018 A.7); the
/// constant names the meaning, and no region ever takes its id.
pub const NO_REGION: RegionId = RegionId(u64::MAX);

/// The kind of the region a retired tag belonged to (ADR-018 G.3): two bits per retired tag, so
/// that retirement changes no verdict — the boundary engine classifies an object carrying a
/// retired tag `ProcessOwned`, `ActorOwned` or `Discarded` exactly as before, and the barrier
/// answers `OwnershipError`. A tag of a saved image that no restored region carries reads as
/// [`RetiredKind::Process`], as an unknown tag always has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RetiredKind {
    /// The region belonged to a process (or its kind is unknown).
    Process,
    /// The region belonged to an actor.
    Actor,
    /// The region was a managed discard (§4.20.1; WS-A7, slice A7.4).
    Discarded,
}

/// The exclusive upper bound of subdivision tags: `u32::MAX` is the empty marker of the
/// per-operation caches (`AuthorityContext`, ADR-002), so no subdivision ever carries it.
pub const TAG_LIMIT: u32 = u32::MAX;

/// The tag budget of an image lineage (ADR-018 G.3, D.2): tags are 32-bit (H1, ADR-001) and the
/// high-water mark travels with a saved image, so the tag space, not the pid space, bounds a
/// long-running image. Admission secures a tag credit for every child and invocation (the tag of
/// the home region it creates should it ever allocate) and a tag for every allocation lease, so an
/// admission the space cannot cover fails with `ResourceExhausted` before acceptance, never later.
///
/// Since slice WS-A11.5 (ADR-021 E.4 f) the workers' batches of reserved subdivision records
/// ([`crate::SubdivisionBatch`]) hold tags below the high-water mark that no subdivision carries
/// yet: [`reserved`](Self::reserved) counts them apart, and the tags available are fewer by at most
/// the batches' unused tags.
///
/// Since slice WS-A12.3 (ADR-022 J row 5) a full collection's census returns the retired tags no
/// live object carries ([`free`](Self::free), counted in [`reissued`](Self::reissued)), which are
/// issued again before the high-water mark grows: the limit bounds the tags **held at once** —
/// [`held`](Self::held) —, no longer the tags a lineage ever issues, so a workload exhausts the
/// budget only by spending it between two full collections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagBudget {
    /// Subdivision records created so far by this image lineage — the map's and the batches'
    /// slots' —, a reissued tag counted again at each issue (64 bits: with reissue the count is
    /// not bounded by the tag space). `issued` less the live subdivisions is the records that
    /// retired.
    pub issued: u64,
    /// Tag credits held by admissions, not yet turned into tags or handed back.
    pub credits: u32,
    /// Tags the workers' batches reserved and have not handed out (ADR-021 E.4 f): neither issued
    /// nor available; at most the workers times [`crate::BATCH_TAGS`] while the batches are open
    /// (a worker replaces its batch when it is used up, an image save gives the unused tails at
    /// the top back, and the unused tags of a batch that left the tables await a census).
    pub reserved: u32,
    /// Tags a census proved absent that nothing has issued again (ADR-022 J row 5): available,
    /// below the high-water mark.
    pub free: u32,
    /// The tags the censuses returned to the budget so far in this session — retired tags no live
    /// object carried, and the unused tags of batches that left the tables — whether or not they
    /// have been issued again (ADR-022 J row 5; `RuntimeDiagnostics tagBudget`'s `reissued`).
    pub reissued: u64,
    /// The tags held now: below the high-water mark and not [`free`](Self::free) — the live
    /// subdivisions, the retired tags awaiting a census or still carried by a live object, the
    /// batches' reserved tags.
    pub held: u32,
    /// The subdivision tags a lineage can hold at once: tags 2 to 2³² − 2, that is 2³² − 3.
    pub limit: u32,
}

impl TagBudget {
    /// The tags still available to new credits or creations: the limit less the tags held and
    /// less the credits.
    pub const fn available(self) -> u32 {
        self.limit
            .saturating_sub(self.held)
            .saturating_sub(self.credits)
    }
}

/// The tag space cannot cover a request (ADR-018 G.3): reported as `ResourceExhausted` before
/// any effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagSpaceExhausted {
    /// Tags requested.
    pub requested: u32,
    /// Tags still available.
    pub available: u32,
}

impl std::fmt::Display for TagSpaceExhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the tag space is exhausted: {} tag(s) requested, {} available",
            self.requested, self.available
        )
    }
}

impl std::error::Error for TagSpaceExhausted {}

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
    /// How many live grants cover the whole region: borrows of its whole-region footprint, or of
    /// a union with it (§4.12.2 "Allocation into a lent region"; ADR-018's amendment of the slice
    /// regions). Kept by [`AuthorityTables::install_grants`] and
    /// [`AuthorityTables::remove_grant`]. While it is not zero an ordinary allocation into the
    /// region asks [`AuthorityTables::growth_verdict`]; at zero no grant can exclude one, so the
    /// allocation's one look at this record decides.
    pub lent_whole: u32,
    /// Whether somebody other than the owner may hold a reference to an object of the region: an alias
    /// that an earlier owner has kept (§4.17.2, §4.17.4 "What an acceptance must learn"). Each transfer says it
    /// anew ([`AuthorityTables::note_held_outside`]).
    pub held_outside: bool,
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
    /// The whole region (`RegionControl >> wholeRegionFootprint`; §4.13.4 whole-region grants,
    /// ADR-018 B.3): its root subdivision and everything beneath it. Not a registration: it is
    /// in no registration list, cannot be unregistered and stays valid while the region lives.
    WholeRegion(SubdivisionId),
    /// Every cell of a `SharedStorage` (`SharedStorageControl >> footprint`; ADR-018 B.5), by
    /// the storage object's identity hash; the descriptor names the storage. A
    /// shared storage has no region record: the record names the shared region. Not a
    /// registration either.
    SharedStorage {
        /// Identity hash of the storage object.
        storage_hash: u32,
        /// The process or the actor that manages the storage: the record goes when it has ended.
        manager: Domain,
    },
    /// Cells `first..first + len` (0-based) of a `SharedStorage`: a registration by the storage's
    /// manager (§4.14.1; `SharedStorageControl >> registerRangeFrom:length:`), whose record names
    /// the shared region as [`SharedStorage`](Self::SharedStorage)'s does. A storage never changes
    /// its size, so nothing but the unregistration ends it.
    StorageRange {
        /// Identity hash of the storage object.
        storage_hash: u32,
        /// First cell (0-based).
        first: u32,
        /// Number of cells (0 permitted).
        len: u32,
        /// The process or the actor that manages the storage: it unregisters the range, and the
        /// record goes when it has ended.
        manager: Domain,
    },
}

impl FootprintKind {
    /// Who manages the shared storage that this footprint covers, whole or a range of it.
    pub fn storage_manager(&self) -> Option<Domain> {
        match self {
            FootprintKind::SharedStorage { manager, .. }
            | FootprintKind::StorageRange { manager, .. } => Some(*manager),
            _ => None,
        }
    }

    /// Where the sorted index of the valid ranges has this one: the identity hash of the object,
    /// the first slot and the length.
    fn indexed(&self) -> Option<(u32, u32, u32)> {
        match *self {
            FootprintKind::Range {
                object_hash,
                first,
                len,
                ..
            }
            | FootprintKind::StorageRange {
                storage_hash: object_hash,
                first,
                len,
                ..
            } => Some((object_hash, first, len)),
            _ => None,
        }
    }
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
    /// What a union is made of: the ranges, subregions and storages among its parts and in the unions
    /// among them, each once and in the order of their ids. A union may name an empty registration, or a
    /// union of these, as often as a program likes, since it overlaps nothing (§4.13.4), so a walk from part
    /// to part may take twice as long with each union around it. Whoever asks something of a
    /// union asks these ([`AuthorityTables::registrations`]). Empty for any other footprint.
    pub registrations: Arc<[FootprintId]>,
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

/// A hasher for the dense ids of the tables (the multiplicative hash of a counter; std
/// only, ADR-007): the barrier's slow path looks a tag up on every cache miss.
#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ u64::from(b)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (n ^ self.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// A map keyed by a table id: a tag of 32 bits, or the number of a region or a footprint of 64.
type IdMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;

/// A region's sorted index of valid range registrations (ADR-021 E.4 (e)): `(identity hash of
/// the target, first slot, footprint id)` → length. See [`AuthorityTables::range_conflict`].
type RangeIndex = BTreeMap<(u32, u32, u64), u32>;

/// One bit per number of a region or a footprint, in pages that exist where a bit has been set. The
/// numbers of a session begin where those of its image end, so a vector from 0 on would hold words for
/// all that the image has given out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PagedBits(IdMap<u64, Box<[u64; PAGE_WORDS]>>);

/// The words of a page of [`PagedBits`]: 4,096 numbers in half a kibibyte.
const PAGE_WORDS: usize = 64;

impl PagedBits {
    /// The page of `number`, the word in it and the bit in that.
    fn place(number: u64) -> (u64, usize, u64) {
        let (page, word) = (
            number / 64 / PAGE_WORDS as u64,
            number / 64 % PAGE_WORDS as u64,
        );
        (page, word as usize, 1 << (number % 64))
    }

    pub(crate) fn get(&self, number: u64) -> bool {
        let (page, word, bit) = PagedBits::place(number);
        self.0
            .get(&page)
            .is_some_and(|words| words[word] & bit != 0)
    }

    pub(crate) fn set(&mut self, number: u64, value: bool) {
        let (page, word, bit) = PagedBits::place(number);
        if value {
            let words = self
                .0
                .entry(page)
                .or_insert_with(|| Box::new([0; PAGE_WORDS]));
            words[word] |= bit;
        } else if let Some(words) = self.0.get_mut(&page) {
            words[word] &= !bit;
        }
    }
}

/// One bit per tag, growing on demand: a tag beyond the words reads as clear.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bits(Vec<u64>);

impl Bits {
    pub(crate) fn get(&self, id: u32) -> bool {
        self.0
            .get((id / 64) as usize)
            .is_some_and(|word| (word >> (id % 64)) & 1 == 1)
    }

    pub(crate) fn set(&mut self, id: u32, value: bool) {
        let word = (id / 64) as usize;
        if word >= self.0.len() {
            if !value {
                return;
            }
            self.0.resize(word + 1, 0);
        }
        if value {
            self.0[word] |= 1 << (id % 64);
        } else {
            self.0[word] &= !(1 << (id % 64));
        }
    }

    /// Clears the bits of the ids `start..end`, a word at a time (a census's reissue, ADR-022 J
    /// row 5).
    pub(crate) fn clear_range(&mut self, start: u32, end: u32) {
        let end = u64::from(end).min(self.0.len() as u64 * 64);
        let mut at = u64::from(start);
        while at < end {
            let word = (at / 64) as usize;
            let base = word as u64 * 64;
            let hi = (end - base).min(64);
            self.0[word] &= !bit_span((at - base) as u32, hi as u32);
            at = base + hi;
        }
    }
}

/// The bits `lo..hi` of a word (`lo < hi <= 64`).
fn bit_span(lo: u32, hi: u32) -> u64 {
    let ones = if hi - lo >= 64 {
        u64::MAX
    } else {
        (1u64 << (hi - lo)) - 1
    };
    ones << lo
}

/// The numbers that regions, footprints and transfer units have are below this: 2⁶², since a descriptor
/// holds its number as a SmallInteger. At a million a second they last more than a hundred thousand years.
pub const NUMBER_LIMIT: u64 = 1 << 62;

/// The next number of a region, a footprint or a transfer unit, raised in the same step, under the
/// tables' write lock as every change of them. No number is given twice (ADR-018 G.3): what still has
/// the old one would name the new record, and region 0 is the shared one.
fn take_number(next: &mut u64) -> u64 {
    let number = *next;
    assert!(
        number < NUMBER_LIMIT,
        "the numbers are used up (ADR-018 G.3)"
    );
    *next += 1;
    number
}

/// Appends the run of tags `start..end` to `runs`, joining it to the last run when they meet: the
/// lists of runs of the census and the reissue (ADR-022 J row 5).
fn push_run(runs: &mut Vec<(u32, u32)>, start: u32, end: u32) {
    if start >= end {
        return;
    }
    match runs.last_mut() {
        Some(last) if last.1 == start => last.1 = end,
        _ => runs.push((start, end)),
    }
}

/// `runs` sorted by their first tag, overlapping and adjacent runs joined.
fn merged_runs(mut runs: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    runs.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::with_capacity(runs.len());
    for (start, end) in runs {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// Appends the runs of tags of `word` whose bits `mask` sets (bit `i` for tag `64 * word + i`;
/// never tag 2³² − 1, [`TAG_LIMIT`], which no subdivision carries).
fn push_mask_runs(runs: &mut Vec<(u32, u32)>, word: u32, mut mask: u64) {
    let base = u64::from(word) * 64;
    while mask != 0 {
        let start = mask.trailing_zeros();
        let len = (mask >> start).trailing_ones();
        let (a, b) = (base + u64::from(start), base + u64::from(start + len));
        debug_assert!(b <= u64::from(TAG_LIMIT), "a run within the tag space");
        push_run(runs, a as u32, b.min(u64::from(TAG_LIMIT)) as u32);
        mask &= !bit_span(start, start + len);
    }
}

/// A live region with its `RegionControl` object (`Oop::NULL` when none exists), a GC root, and
/// the number of structured operations' default allocation leases that live with it as their
/// destination (ADR-018 A9.1: one per fork child and one per collection or reduction, counted at
/// acceptance and discounted when the child settles or the operation ends; atomic, so the read
/// lock suffices). While it is positive the region neither retires, nor becomes a transfer
/// unit, nor is lent whole. Those of a transaction's own operations are counted apart, since their
/// end is no event for the transaction ([`crate::grant_versions`]).
///
/// A shared region of ordinary objects (§4.14.5; ADR-019 J.1) records its managing principal
/// besides — the creating process, or its actor during a turn —, the one principal that holds
/// its management capability: it registers subregions and ranges and lends them
/// ([`AuthorityTables::manages`]). Its domain is [`Domain::Shared`], which nobody owns; `None`
/// for every other region, region 0 included (it has no management capability, J.8).
#[derive(Debug)]
struct RegionEntry {
    region: Region,
    control: Oop,
    /// The `TransferUnit` descriptor of the unit that seals the region ([`AuthorityTables::region_unit`]),
    /// or `Oop::NULL`.
    unit: Oop,
    default_leases: AtomicU32,
    local_default_leases: AtomicU32,
    manager: Option<Principal>,
    /// The tags of the subregions that have ended and lost their last member
    /// ([`AuthorityTables::members_leave`]), as runs: they retire with the region. Empty for a shared
    /// region, which never does.
    left: Vec<(u32, u32)>,
    /// The footprint of the whole region, once somebody has asked for it
    /// ([`AuthorityTables::whole_region_footprint`]).
    whole: Option<FootprintId>,
    /// Where the objects of the region lie, if the program has created it
    /// ([`AuthorityTables::region_to_allocate_in`]).
    stretches: Option<Arc<Stretches>>,
    /// How many objects of the region its owner's transfers have gone through because of [`Region::held_outside`] since
    /// everybody was asked about it, and how often that was in vain ([`AuthorityTables::gone_through`]).
    gone_through: AtomicU64,
    asked_in_vain: AtomicU32,
    /// The regions before and after it in its list ([`AuthorityTables::held_outside`]).
    beside: [Option<u64>; 2],
}

/// How many lists [`AuthorityTables::held_outside`] has.
const LISTS: usize = 256;

/// The list for the regions of `owner`. A region that nobody owns is in none.
fn list_of(owner: Domain) -> Option<usize> {
    match owner {
        Domain::Process(pid) => Some(pid as usize % LISTS),
        Domain::Actor(actor) => Some(actor.slot as usize % LISTS),
        _ => None,
    }
}

/// The authority tables: regions, subdivisions and footprints, held by id in maps (ADR-018
/// A.7; see the module documentation).
///
/// Subdivision ids start at [`Tag::FIRST_SUBDIVISION`]; the table is created with the `Shared`
/// region whose root subdivision carries [`IMAGE_SHARED_TAG`], so the first region created at
/// run time receives [`mt_core::layout::FIRST_DYNAMIC_TAG`].
#[derive(Debug)]
pub struct AuthorityTables {
    /// The live regions by id, each with its control.
    regions: IdMap<u64, RegionEntry>,
    /// One past the highest region id issued; ids are never reissued.
    next_region: u64,
    /// The live subdivisions by tag.
    subdivisions: IdMap<u32, Subdivision>,
    /// One past the highest tag issued (the high-water mark an image save records, ADR-017 H);
    /// a tag below it without a record is retired.
    next_tag: u32,
    /// The retired tags whose region belonged to an actor (G.3); every other retired tag's
    /// belonged to a process, or to no known owner.
    actor_tags: Bits,
    /// The retired tags of managed discards (WS-A7, slice A7.4): they classify `Discarded`.
    discarded_tags: Bits,
    /// The retired tags of regions that were sealed when they retired (A7.4): `is_sealed`.
    sealed_tags: Bits,
    /// The retired region ids of regions that were sealed when they retired (A7.4): a
    /// `RegionDescriptor`'s `isSealed`.
    sealed_regions: PagedBits,
    /// The live footprint records by id.
    footprints: IdMap<u64, FootprintRecord>,
    /// The **valid range registrations of each region, sorted** (ADR-021 E.4 (e), slice A11.1):
    /// one map per region id, keyed by `(the target's identity hash, first slot, footprint id)`
    /// and holding the range's length, so that §4.13.4's disjointness test of a new range costs
    /// O(log n) over its two neighbours ([`range_conflict`](Self::range_conflict)) where M4's
    /// walk over every registration of the region cost O(n) — 3.5 s for 2 000 footprints, over
    /// 80 s for 10 000 (ADR-020 Q.2, WS-F4.3). A range enters when it is registered
    /// ([`add_footprint`](Self::add_footprint)) and leaves when it is invalidated, freed or its
    /// region retires; zero-length ranges are indexed too, since a zero-length range strictly
    /// inside another overlaps it (`RegionControl >> registerRangeOf:from:length:`'s rule). The
    /// footprint id in the key keeps two objects whose identity hashes collide apart: the caller
    /// confirms a hit against the descriptor's target before it refuses.
    ranges: IdMap<u64, RangeIndex>,
    /// The footprints of shared storages, whole or a range, by the manager of the storage, whose
    /// records go when it has ended ([`retire_storage_footprints`](Self::retire_storage_footprints)):
    /// no region's retirement frees them.
    storage_footprints: HashMap<Domain, BTreeSet<u64>>,
    /// The live regions of which somebody other than their owner may hold an object ([`Region::held_outside`]): the first one
    /// of each list. The owner says in which list a region is, and the records themselves link it. So a region gets another
    /// owner without allocating, also where a process settles and must not fail (§27.6.8).
    held_outside: Box<[Option<u64>; LISTS]>,
    /// The footprint that stands for a whole storage, by its manager and its identity hash
    /// ([`keep_whole_storage`](Self::keep_whole_storage)).
    whole_storages: HashMap<(Domain, u32), FootprintId>,
    /// One past the highest footprint id issued; ids are never reissued.
    next_footprint: u64,
    /// The freed footprint ids that were valid when their record was freed (G.3).
    valid_freed: PagedBits,
    /// Tag credits held by admissions (D.2, G.3), shared with the workers' batches, which spend a
    /// child's credit without the lock (ADR-021 E.4 f).
    tag_credits: Arc<AtomicU32>,
    /// The workers' batches of reserved subdivision records (ADR-021 E.4 f, slice WS-A11.5;
    /// [`crate::batch`]), ordered by their first tag: a taken slot's record answers
    /// [`subdivision`](Self::subdivision) as one of the map does.
    batches: Vec<Arc<crate::batch::SubdivisionBatch>>,
    /// Every tag ever reserved for a batch (a batch closed at an image save gives its unused tail
    /// back, and one leaving the tables hands its unused tags to the census).
    batch_tags: u64,
    /// The slots taken in batches that left the tables (their records retired or promoted).
    dropped_taken: u64,
    /// The subdivision records created in the map
    /// ([`install_subdivision`](Self::install_subdivision)): with the slots taken and the
    /// restored lineage's tags, the budget's `issued`.
    map_issued: u64,
    /// The tags a restored image's lineage issued before this session (the gaps of
    /// [`retire_tags`](Self::retire_tags)), counted as issued and retired.
    inherited: u64,
    /// The retired tags **awaiting a census** (ADR-022 J row 5; slice WS-A12.3): runs of tags,
    /// appended as tags retire — a record leaving the map, a batch leaving the tables with its
    /// retired, promoted-and-retired and unused slots, a restore's gaps —, sorted and merged by
    /// [`reissue_absent`](Self::reissue_absent), which keeps the tags a live object still carries.
    awaiting: Vec<(u32, u32)>,
    /// The **free** tags: retired tags a census proved absent, not issued again yet — runs,
    /// ascending and disjoint, below the high-water mark, the highest never ending at it (it is
    /// lowered instead, [`trim_free_top`](Self::trim_free_top)), none in a batch's range.
    free: Vec<(u32, u32)>,
    /// How many tags `free` holds.
    free_count: u32,
    /// The tags the censuses returned to the budget in this session (the budget's `reissued`).
    reissued: u64,
    /// The records whose list of children may still name retired children (`retire_subtree`
    /// removes a child from its parent's list lazily, ADR-018 A9.1): compacted before a census
    /// frees a tag, so that no live list names a tag issued again.
    lazy_parents: Vec<u32>,
    /// The grant table (ADR-018 B.2): what the barrier consults about borrows.
    pub(crate) grants: crate::grants::GrantTable,
    /// The allocation leases (ADR-018 C; WS-A8): one record per live lease, beside its grant.
    pub(crate) fresh: crate::fresh::FreshTable,
    /// The queues of the waiting shared-storage accesses (ADR-019 I.2; WS-A9.2), behind the
    /// tables' lock so that a waiter's check and enqueueing and a return's wake exclude each
    /// other.
    pub(crate) access_queues: crate::grants::AccessQueues,
    /// The session's token for a transaction that conflicts keep discarding (§16.8.2), which
    /// [`crate::SharedTables`] holds too: its holder passes the accesses that began to wait after it
    /// began ([`PendingRegistration::holds_back`](crate::PendingRegistration::holds_back)).
    pub(crate) precedence: Arc<crate::precedence::Precedence>,
    next_unit: u64,
    /// The class table of the boundary engine (ADR-011 D.2), installed at start-up from the
    /// well-known classes; the barrier's shared branch (E.3) validates every region-0 store
    /// with it. Empty until installed, which admits immediates, values and shared objects only.
    boundary_kinds: BoundaryKinds,
    /// The tags of the shared regions of ordinary objects as a lock-free filter (ADR-019 J.3),
    /// shared with [`crate::SharedTables`], which answers `is_shared_tag` from it without the
    /// lock for every tag no shared region carries.
    pub(crate) shared_tags: Arc<SharedTagFilter>,
    /// The session's striped orecs, whose table [`crate::SharedTables`] holds too, for the events of
    /// the grants, which are versioned writes ([`crate::grant_versions`]). Empty until the session
    /// installs its table, before anything runs, or someone reads a shared location first: before
    /// that nobody has read a location an event could change.
    pub(crate) stripes: Arc<OnceLock<StripeTable>>,
    /// The room of a walk over the subdivisions of a shared region
    /// ([`grants_change_beneath`](Self::grants_change_beneath)): empty between two walks, with
    /// capacity for all of `shared_subdivisions` and a root, so that a grant's return allocates
    /// nothing.
    pub(crate) shared_walk: Vec<SubdivisionId>,
    /// How many subdivisions the lists of children in shared regions of ordinary objects name, those
    /// included that have retired since a list was last compacted
    /// ([`compact_children`](Self::compact_children)).
    shared_subdivisions: usize,
}

/// The words of a [`SharedTagFilter`]: 256 × 64 bits.
const SHARED_TAG_FILTER_WORDS: usize = 256;

/// A lock-free, conservative set of the tags of shared regions of ordinary objects (ADR-019 J.3;
/// WS-A9.4): one bit per `tag mod 16384`, set under the tables' write lock when a subdivision of
/// such a region takes its tag — before any object can carry it — and never cleared, since shared
/// regions never retire, so their tags never return to a census (ADR-022 J row 5; a reissued
/// tag a shared region takes is set like any other), nor does an ended subregion's. A clear bit says that no shared region
/// carries the tag, which the trusted accessors and an attempt's owned writes ask on their paths
/// (one atomic load); a set bit only that one may, which the tables then decide under the lock.
/// Empty while no shared region lives, region 0 never in it.
#[derive(Debug)]
pub(crate) struct SharedTagFilter([AtomicU64; SHARED_TAG_FILTER_WORDS]);

impl SharedTagFilter {
    fn new() -> SharedTagFilter {
        SharedTagFilter(std::array::from_fn(|_| AtomicU64::new(0)))
    }

    fn bit(tag: Tag) -> (usize, u64) {
        let i = (tag.0 as usize) % (SHARED_TAG_FILTER_WORDS * 64);
        (i / 64, 1u64 << (i % 64))
    }

    /// Records `tag` as a shared region's.
    fn insert(&self, tag: Tag) {
        let (word, bit) = Self::bit(tag);
        self.0[word].fetch_or(bit, Ordering::AcqRel);
    }

    /// Whether `tag` may be a shared region's: `false` is certain.
    #[inline]
    pub(crate) fn may_contain(&self, tag: Tag) -> bool {
        let (word, bit) = Self::bit(tag);
        self.0[word].load(Ordering::Acquire) & bit != 0
    }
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
            regions: IdMap::default(),
            next_region: 0,
            subdivisions: IdMap::default(),
            next_tag: Tag::FIRST_SUBDIVISION,
            actor_tags: Bits::default(),
            discarded_tags: Bits::default(),
            sealed_tags: Bits::default(),
            sealed_regions: PagedBits::default(),
            footprints: IdMap::default(),
            storage_footprints: HashMap::new(),
            held_outside: Box::new([None; LISTS]),
            whole_storages: HashMap::new(),
            ranges: IdMap::default(),
            next_footprint: 0,
            valid_freed: PagedBits::default(),
            tag_credits: Arc::new(AtomicU32::new(0)),
            batches: Vec::new(),
            batch_tags: 0,
            dropped_taken: 0,
            map_issued: 0,
            inherited: 0,
            awaiting: Vec::new(),
            free: Vec::new(),
            free_count: 0,
            reissued: 0,
            lazy_parents: Vec::new(),
            grants: crate::grants::GrantTable::default(),
            fresh: crate::fresh::FreshTable::default(),
            access_queues: crate::grants::AccessQueues::default(),
            precedence: Arc::default(),
            next_unit: 1,
            boundary_kinds: BoundaryKinds::default(),
            shared_tags: Arc::new(SharedTagFilter::new()),
            stripes: Arc::new(OnceLock::new()),
            shared_walk: Vec::new(),
            shared_subdivisions: 0,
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
    ///
    /// The uncounted form, for the boot, a restore and the tests: it takes the next tag without
    /// consulting the budget (a debug assertion guards the space) — a free tag first, which a
    /// census proved absent (ADR-022 J row 5). Run-time creation uses
    /// [`try_create_region`](Self::try_create_region) or
    /// [`create_region_from_credit`](Self::create_region_from_credit) (ADR-018 G.3).
    pub fn create_region(&mut self, domain: Domain) -> RegionId {
        let root = self.issue_tag();
        self.create_region_rooted(domain, root)
    }

    /// A region of `domain` whose root subdivision takes the tag `root` (the caller took it from
    /// the free tags or the high-water mark).
    fn create_region_rooted(&mut self, domain: Domain, root: SubdivisionId) -> RegionId {
        let region = RegionId(take_number(&mut self.next_region));
        let sub = self.install_subdivision(root, region, None, SubdivisionKind::Registered);
        self.regions.insert(
            region.0,
            RegionEntry {
                region: Region {
                    domain,
                    root_sub: sub,
                    sealed: None,
                    escrow: None,
                    lent_whole: 0,
                    held_outside: false,
                },
                control: Oop::NULL,
                unit: Oop::NULL,
                default_leases: AtomicU32::new(0),
                local_default_leases: AtomicU32::new(0),
                manager: None,
                left: Vec::new(),
                whole: None,
                stretches: None,
                gone_through: AtomicU64::new(0),
                asked_in_vain: AtomicU32::new(0),
                beside: [None; 2],
            },
        );
        region
    }

    /// Notes from now on where the objects of `region` lie, which is empty: a region that the program has
    /// created (`OwnedRegion create`) and selects to allocate in.
    pub(crate) fn note_stretches_of(&mut self, region: RegionId) {
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.stretches = Some(Arc::default());
        }
    }

    /// The record of `region` and where its objects lie, for an allocation in it and for the walk over all of
    /// them (`mt_interp::unit_region`). Everything that the region's owner allocates while it selects the region
    /// is noted there. What comes into the region in another way gives the stretches up: a fresh subdivision
    /// of a lease, a child's default domain, an attempt.
    pub fn region_to_allocate_in(
        &self,
        region: RegionId,
    ) -> Option<(&Region, Option<&Arc<Stretches>>)> {
        let entry = self.regions.get(&region.0)?;
        Some((&entry.region, entry.stretches.as_ref()))
    }

    /// Every region with stretches into which nobody allocates as it is: a unit seals it, so that it has neither a
    /// selection that is admitted nor a lease.
    pub fn sealed_stretches(&self) -> HashMap<RegionId, &Stretches> {
        (self.regions.iter())
            .filter(|(_, entry)| entry.region.sealed.is_some())
            .filter_map(|(&id, entry)| Some((RegionId(id), &**entry.stretches.as_ref()?)))
            .collect()
    }

    /// Somebody other than the owner may allocate in `region` from now on.
    fn give_up_stretches_of(&self, region: RegionId) {
        let entry = self.regions.get(&region.0);
        if let Some(stretches) = entry.and_then(|entry| entry.stretches.as_ref()) {
            stretches.give_up();
        }
    }

    /// Run-time creation of a region without a credit (ADR-018 G.3: `OwnedRegion create`, a
    /// host's process): the tag comes from what the budget has left after the credits admissions
    /// hold, and a spent budget is refused before any effect.
    pub fn try_create_region(&mut self, domain: Domain) -> Result<RegionId, TagSpaceExhausted> {
        self.take_tag()?;
        Ok(self.create_region(domain))
    }

    /// Run-time creation of a **shared region of ordinary objects** (`SharedRegion create`,
    /// §4.14.5; ADR-019 J.1): an empty region of [`Domain::Shared`] with a fresh root tag from
    /// the budget — refused before any effect once the budget is spent, as
    /// [`try_create_region`](Self::try_create_region) —, managed by `manager`, the creating
    /// process or, during a turn, its actor ([`manages`](Self::manages)). Its objects are shared
    /// storage for every execution (§3.4.1): the barrier's slow path answers
    /// [`crate::Verdict::Shared`] for its tags, never ownership.
    pub fn try_create_shared_region(
        &mut self,
        manager: Principal,
    ) -> Result<RegionId, TagSpaceExhausted> {
        let region = self.try_create_region(Domain::Shared)?;
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.manager = Some(manager);
        }
        // Before any object carries the root tag (J.3: the lock-free filter of shared tags); a
        // subregion's tag enters it in `new_subdivision`.
        self.shared_tags.insert(self.root_tag(region));
        Ok(region)
    }

    /// Whether `region` is a shared region of ordinary objects (§4.14.5; ADR-019 J): a live region
    /// of [`Domain::Shared`] other than region 0, the boot shared region, which has no manager and
    /// is dispatched by its constant tag before any table is consulted (J.8).
    pub fn is_shared_region(&self, region: RegionId) -> bool {
        region != self.shared_region()
            && self
                .regions
                .get(&region.0)
                .is_some_and(|entry| entry.region.domain == Domain::Shared)
    }

    /// The shared region of ordinary objects whose objects carry `tag` (ADR-019 J.3), `None` for
    /// region 0, the reserved tags, owned regions and retired tags.
    pub fn shared_region_of_tag(&self, tag: Tag) -> Option<RegionId> {
        self.region_of_tag(tag)
            .filter(|&region| self.is_shared_region(region))
    }

    /// A live shared region of ordinary objects, if any (ADR-019 J.8: an image keeps region 0 as
    /// its only shared region, so a save refuses while one lives).
    pub fn live_shared_region(&self) -> Option<RegionId> {
        self.regions
            .iter()
            .map(|(&id, _)| RegionId(id))
            .find(|&region| self.is_shared_region(region))
    }

    /// The principal that manages the shared region `region` (ADR-019 J.1), `None` for any other
    /// region.
    pub fn manager_of(&self, region: RegionId) -> Option<Principal> {
        self.regions.get(&region.0).and_then(|entry| entry.manager)
    }

    /// Whether `principal` holds the **structural authority** over `region` (§4.13, §4.15.2,
    /// §4.14.5 "Management"): the owner of an owned region ([`owns`](Self::owns)), or the manager
    /// of a shared region — the creating process, or any turn of its actor when an actor's turn
    /// created it (ADR-019 J.1). Registrations, whole-region footprints and the lending of
    /// footprints ask this; access to the region's objects never does — a shared region's
    /// objects are open to every execution (J.3).
    pub fn manages(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        let principal = principal.into();
        match self.regions.get(&region.0) {
            Some(entry) if entry.region.domain == Domain::Shared => {
                entry.manager.is_some_and(|manager| match manager.actor {
                    Some(actor) => principal.actor == Some(actor),
                    None => manager.pid == principal.pid,
                })
            }
            Some(entry) => principal.holds(entry.region.domain),
            None => false,
        }
    }

    /// Run-time creation of a region from a tag credit an admission secured (ADR-018 D.2, G.3: a
    /// child's lazy home region, an actor's home region): the credit becomes the region's tag, so
    /// the creation cannot fail and leaves what the budget has available unchanged. The caller
    /// holds the credit (a process's `tag_credit`, or a [`crate::TagCredit`]).
    pub fn create_region_from_credit(&mut self, domain: Domain) -> RegionId {
        debug_assert!(
            self.tag_credits.load(Ordering::Acquire) > 0,
            "a creation from a credit nobody holds"
        );
        self.return_tag_credits(1);
        self.create_region(domain)
    }

    /// The tags available to new credits and creations (ADR-018 G.3; [`TagBudget::available`]) in
    /// O(1): the lineage's limit less every tag held below the high-water mark — issued, retired
    /// and not proved absent yet, or reserved in a worker's batch (ADR-021 E.4 f) — and less the
    /// credits held, `credits` the count to read them as. The free tags a census returned are
    /// below the mark and available (ADR-022 J row 5).
    fn spare_with(&self, credits: u32) -> u32 {
        (TAG_LIMIT - Tag::FIRST_SUBDIVISION)
            .saturating_sub(self.held_tags())
            .saturating_sub(credits)
    }

    /// The tags held below the high-water mark: all of them but the free ones.
    fn held_tags(&self) -> u32 {
        (self.next_tag - Tag::FIRST_SUBDIVISION) - self.free_count
    }

    /// The tag of a new subdivision record of the map: the highest free tag, which a census proved
    /// absent (ADR-022 J row 5), else the next above the high-water mark. Allocates nothing.
    fn issue_tag(&mut self) -> SubdivisionId {
        if let Some(run) = self.free.last_mut() {
            run.1 -= 1;
            let tag = run.1;
            if run.0 == run.1 {
                self.free.pop();
            }
            self.free_count -= 1;
            return SubdivisionId(tag);
        }
        debug_assert!(self.next_tag < TAG_LIMIT, "the tag space is exhausted");
        let id = SubdivisionId(self.next_tag);
        self.next_tag += 1;
        id
    }

    /// Checks that the budget can issue one more tag beside the credits held (ADR-018 G.3):
    /// `Err` and nothing changes otherwise. The caller holds the write lock, which excludes the
    /// reservations of credits (they take the read lock) — a credit spent meanwhile without the
    /// lock, by a worker's batch, only leaves more —, so the budget cannot shrink before the tag
    /// is taken.
    fn take_tag(&self) -> Result<(), TagSpaceExhausted> {
        let available = self.spare_with(self.tag_credits.load(Ordering::Acquire));
        if available == 0 {
            return Err(TagSpaceExhausted {
                requested: 1,
                available,
            });
        }
        Ok(())
    }

    /// Creates a subdivision of `region` under `parent` (a root when `None`), taking the next
    /// tag — a free one first (ADR-022 J row 5), with a fresh record: no range grant, no child,
    /// the parent and kind given here. Allocates nothing once
    /// [`reserve_subdivisions`](Self::reserve_subdivisions) and
    /// [`reserve_children`](Self::reserve_children) secured the room (an allocation lease's fresh
    /// subdivision at acceptance, ADR-018 C.1).
    pub(crate) fn new_subdivision(
        &mut self,
        region: RegionId,
        parent: Option<SubdivisionId>,
        kind: SubdivisionKind,
    ) -> SubdivisionId {
        // The tag budget (G.3): run-time creation checks it before any effect (`take_tag`), or
        // spends a credit; the uncounted forms (the boot, a restore, the tests) only assert the
        // space, which is never wrapped.
        let id = self.issue_tag();
        if kind != SubdivisionKind::Registered {
            self.give_up_stretches_of(region);
        }
        self.install_subdivision(id, region, parent, kind)
    }

    /// Installs the record of a new subdivision `id` (a tag no record carries: a free one, or one
    /// from the high-water mark) of `region` under `parent`, counted among the tags issued.
    fn install_subdivision(
        &mut self,
        id: SubdivisionId,
        region: RegionId,
        parent: Option<SubdivisionId>,
        kind: SubdivisionKind,
    ) -> SubdivisionId {
        debug_assert!(
            !self.subdivisions.contains_key(&id.0) && self.batch_of(id.0).is_none(),
            "a tag no record and no batch holds"
        );
        self.map_issued += 1;
        self.subdivisions.insert(
            id.0,
            Subdivision {
                region,
                parent,
                children: Vec::new(),
                kind,
                range_grants: 0,
                valid: true,
                retired_children: 0,
                members: None,
                returned: ReturnPositions::default(),
            },
        );
        if let Some(p) = parent {
            // A parent still in a worker's batch moves into the map first (ADR-021 E.4 f): a
            // slot's record never changes once published.
            self.promote_default(p);
            self.subdivision_mut(p).children.push(id);
            // A subdivision of a shared region of ordinary objects (a registration, J.6) enters
            // the filter of shared tags before any object carries its tag; a root's has no region
            // entry yet, which `try_create_shared_region` adds.
            if self.is_shared_region(region) {
                self.shared_tags.insert(id.tag());
                self.shared_subdivisions += 1;
                self.shared_walk.reserve(self.shared_subdivisions + 1);
            }
        }
        id
    }

    /// Secures room for `n` more subdivision records (ADR-018 C.1: an acceptance that creates
    /// fresh subdivisions allocates nothing).
    pub(crate) fn reserve_subdivisions(&mut self, n: usize) {
        self.subdivisions.reserve(n);
    }

    /// Secures room for `n` more children of subdivision `parent`.
    pub(crate) fn reserve_children(&mut self, parent: SubdivisionId, n: usize) {
        if let Some(s) = self.subdivisions.get_mut(&parent.0) {
            s.children.reserve(n);
        }
    }

    /// Counts `n` default allocation leases whose destination is `region` (ADR-018 A9.1), at
    /// their acceptance, `local` for those of a transaction's own operation; `false` for a region
    /// that does not live. No event of the grants (§3.4.1): the region's owner accepts them, or an
    /// execution whose lease into the region refuses a borrow of the whole of it already, so no
    /// attempt rests on there being none.
    pub fn add_default_leases(&self, region: RegionId, n: u32, local: bool) -> bool {
        let Some(entry) = self.regions.get(&region.0) else {
            return false;
        };
        match local {
            true => &entry.local_default_leases,
            false => &entry.default_leases,
        }
        .fetch_add(n, Ordering::AcqRel);
        self.give_up_stretches_of(region);
        true
    }

    /// Discounts one default allocation lease of `region` (ADR-018 A9.1; allocation-free), when
    /// its child settles or its operation ends, `local` as at its acceptance. The end of the last
    /// ordinary one gives the region back to a borrow of the whole of it, an event of the grants
    /// (§3.4.1, §4.14.2; [`GrantSubject::Growth`]); the end of a transaction's own is placed by the
    /// transaction's order (ADR-020 D.3).
    pub fn end_default_lease_of(&self, region: RegionId, local: bool) {
        let Some(entry) = self.regions.get(&region.0) else {
            return;
        };
        let count = match local {
            true => &entry.local_default_leases,
            false => &entry.default_leases,
        };
        let mut n = count.load(Ordering::Acquire);
        while n > 0 {
            let end = || count.compare_exchange(n, n - 1, Ordering::AcqRel, Ordering::Acquire);
            let ended = if n == 1 && !local {
                let root = entry.region.root_sub.tag();
                self.grants_change_with(GrantSubject::Growth(root), end)
            } else {
                end()
            };
            match ended {
                Ok(_) => return,
                Err(actual) => n = actual,
            }
        }
    }

    /// How many default allocation leases live with `region` as their destination (A9.1).
    pub fn default_lease_count(&self, region: RegionId) -> u32 {
        self.regions.get(&region.0).map_or(0, |entry| {
            entry.default_leases.load(Ordering::Acquire)
                + entry.local_default_leases.load(Ordering::Acquire)
        })
    }

    /// Retires the subdivision `sub` with every subdivision beneath it (ADR-018 A9.1, G.3): their
    /// records leave the tables, each tag keeping the bits of its region's kind — `actor` for an
    /// actor's region — so no verdict changes, and `sub` leaves its parent's list of children
    /// lazily (the list is compacted in place once half of it has retired, and before a census
    /// frees a tag, ADR-022 J row 5). Each retired tag awaits a census. Runs in a retirement
    /// batch, outside every settlement. Answers how many subdivisions retired.
    pub(crate) fn retire_subtree(&mut self, sub: SubdivisionId, actor: bool) -> usize {
        let Some(parent) = self.subdivisions.get(&sub.0).map(|s| s.parent) else {
            return 0;
        };
        let mut retired = 0;
        let mut stack = vec![sub];
        while let Some(s) = stack.pop() {
            if let Some(record) = self.subdivisions.remove(&s.0) {
                self.forget_ended_default(s, record.kind);
                stack.extend(record.children);
                self.actor_tags.set(s.0, actor);
                push_run(&mut self.awaiting, s.0, s.0 + 1);
                retired += 1;
            }
        }
        if let Some(p) = parent {
            self.child_retired(p);
        }
        retired
    }

    /// The record of a child of `parent` has gone: the list of children is compacted in place once half of it
    /// has retired.
    fn child_retired(&mut self, parent: SubdivisionId) {
        let Some(record) = self.subdivisions.get_mut(&parent.0) else {
            return;
        };
        record.retired_children += 1;
        let compact = record.retired_children as usize * 2 > record.children.len();
        if record.retired_children == 1 {
            self.lazy_parents.push(parent.0);
        }
        if compact {
            self.compact_children(parent);
        }
    }

    /// Takes the retired children out of the list of `parent`, if it may name one.
    fn compact_children(&mut self, parent: SubdivisionId) {
        let Some(record) =
            (self.subdivisions.get_mut(&parent.0)).filter(|record| record.retired_children > 0)
        else {
            return;
        };
        let region = record.region;
        let mut children = std::mem::take(&mut record.children);
        let named = children.len();
        children.retain(|c| self.subdivisions.contains_key(&c.0));
        if self.is_shared_region(region) {
            self.shared_subdivisions -= named - children.len();
        }
        if let Some(record) = self.subdivisions.get_mut(&parent.0) {
            record.children = children;
            record.retired_children = 0;
        }
    }

    /// The region record.
    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(&id.0).map(|entry| &entry.region)
    }

    /// One grant over the whole of `region` more, or one fewer ([`Region::lent_whole`]): the
    /// grants' installation and removal alone call it.
    pub(crate) fn count_lent_whole(&mut self, region: RegionId, installed: bool) {
        if let Some(entry) = self.regions.get_mut(&region.0) {
            let lent = &mut entry.region.lent_whole;
            *lent = if installed {
                lent.saturating_add(1)
            } else {
                lent.saturating_sub(1)
            };
        }
    }

    /// Number of live regions, the shared region included (`ledgerCounts`' `regions`, ADR-018
    /// G.3: retired regions are not counted).
    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    /// One past the highest region id issued (the region high-water mark an image save
    /// records, ADR-017 H); ids are never reissued.
    pub fn next_region_id(&self) -> u64 {
        self.next_region
    }

    /// The subdivision carrying `tag`, `None` for the reserved tags, unknown tags and retired
    /// tags: a record of the map, or one a worker's batch holds (ADR-021 E.4 f), which answers
    /// alike — out of line, so a record of the map costs what it did before the batches.
    ///
    /// Not `#[inline]`, as before the batches: inlined into the barrier's slow path (`decide`,
    /// `subtree_verdict`), it slowed the scan of a region's range grants there — `family_costs`'
    /// `parks` rows 1.3–1.8 % —; as a call they run 2.4–5 % faster than main 32e8193's
    /// (ADR-021's notes of slice A11.5).
    pub fn subdivision(&self, tag: Tag) -> Option<&Subdivision> {
        let index = tag.subdivision_index()?;
        match self.subdivisions.get(&index) {
            Some(record) => Some(record),
            None => self.batched_record(index),
        }
    }

    /// The record a worker's batch holds for the tag `index`, if a slot answers for one
    /// (ADR-021 E.4 f): [`subdivision`](Self::subdivision)'s path when the map misses.
    #[cold]
    #[inline(never)]
    fn batched_record(&self, index: u32) -> Option<&Subdivision> {
        self.batch_slot(index)?.record()
    }

    /// Records at `sub` that an event of the running execution gives back authority over its
    /// storage and everything beneath it ([`ReturnPositions::record`], which says when to call
    /// it), for the attempts it admits from now on, and changes the state of the grants over it,
    /// for those it refused before ([`grants_change`](Self::grants_change)); nothing for a retired
    /// subdivision, whose storage nobody reaches. Under the tables' write lock.
    pub(crate) fn record_return(&mut self, sub: SubdivisionId, writes_only: bool) {
        if let Some(record) = self.subdivision(sub.tag()) {
            record.returned.record(writes_only);
            self.grants_change(GrantSubject::Subdivision(sub.tag()), writes_only);
        }
    }

    /// [`record_return`](Self::record_return) of reads and writes under the tables' read lock:
    /// `effect` is the change of state that gives the storage back, made within the event
    /// ([`grants_change_with`](Self::grants_change_with)).
    pub(crate) fn record_return_with<T>(
        &self,
        sub: SubdivisionId,
        effect: impl FnOnce() -> T,
    ) -> T {
        let Some(record) = self.subdivision(sub.tag()) else {
            return effect();
        };
        record.returned.record(false);
        self.grants_change_with(GrantSubject::Subdivision(sub.tag()), effect)
    }

    /// The newest position at which authority for `op` over storage tagged `tag` came back by an
    /// event of another execution (§3.4.1; ADR-019 C.2; [`ReturnPositions`]), over its subdivision
    /// and the ones above it, since a grant of a subtree, a lease's consolidation and a unit's
    /// acceptance each give back everything beneath their subdivision; 0 when none did. An attempt
    /// asks after an admitting verdict, on the barrier's slow path: the position was stored before
    /// the authority was given back, so an access that was admitted because of the event finds it.
    pub fn returned_since(&self, tag: Tag, op: Access) -> u64 {
        let mut newest = 0;
        let mut at = self.subdivision(tag);
        while let Some(record) = at {
            newest = newest.max(record.returned.since(op));
            at = record.parent.and_then(|p| self.subdivision(p.tag()));
        }
        newest
    }

    fn subdivision_mut(&mut self, id: SubdivisionId) -> &mut Subdivision {
        self.promote_default(id);
        self.subdivisions
            .get_mut(&id.0)
            .expect("a live subdivision")
    }

    /// The live subdivision `id`, mutably (the grant table's range counts, ADR-018 B.4 step 4):
    /// a record a worker's batch holds moves into the map first (ADR-021 E.4 f).
    pub(crate) fn subdivision_entry(&mut self, id: SubdivisionId) -> Option<&mut Subdivision> {
        self.promote_default(id);
        self.subdivisions.get_mut(&id.0)
    }

    /// The batch slot of `tag`'s index, if a worker's batch holds it (ADR-021 E.4 f): the batches
    /// are ordered by their first tag, so a binary search finds the one whose range contains it.
    pub(crate) fn batch_slot(&self, index: u32) -> Option<&crate::batch::BatchSlot> {
        self.batch_of(index)?.slot(index)
    }

    /// The batch whose tags contain `index`.
    fn batch_of(&self, index: u32) -> Option<&Arc<crate::batch::SubdivisionBatch>> {
        if self.batches.is_empty() {
            return None;
        }
        let after = self.batches.partition_point(|b| b.first() <= index);
        let batch = self.batches.get(after.checked_sub(1)?)?;
        (index < batch.end()).then_some(batch)
    }

    /// Whether `sub` is a record a worker's batch holds and answers for (ADR-021 E.4 f).
    pub fn is_batched(&self, sub: SubdivisionId) -> bool {
        self.batch_slot(sub.0).is_some_and(|slot| slot.is_active())
            && !self.subdivisions.contains_key(&sub.0)
    }

    /// Opens a worker's batch of reserved subdivision records (ADR-021 E.4 f; [`crate::batch`]),
    /// under the write lock: `previous`, the worker's used-up batch, is closed; closed batches
    /// whose every slot retired, moved into the map or stayed unused leave the tables, their
    /// retired tags' bits moving into the tables' bits; then up to `slots.len()` consecutive tags —
    /// as many as the budget has to spare beside the credits held, which it reserves for good —
    /// are taken for the new batch, which answers for its slots from now on: a run of free tags a
    /// census proved absent when one holds them all (ADR-022 J row 5), else from the high-water
    /// mark, else the highest free run's tags when the mark has fewer left. `None` when the
    /// budget has none to spare: the child then creates its subdivision from its own credit as
    /// before ([`AuthorityTables::create_default_from_credit`]), which cannot fail. `slots` is
    /// allocated by the caller before it takes the lock ([`crate::SharedTables::open_batch`]).
    pub(crate) fn open_batch(
        &mut self,
        previous: Option<Arc<crate::batch::SubdivisionBatch>>,
        slots: Box<[crate::batch::BatchSlot]>,
    ) -> Option<Arc<crate::batch::SubdivisionBatch>> {
        if let Some(previous) = previous {
            previous.close();
        }
        self.drop_spent_batches();
        let spare = self.spare_with(self.tag_credits.load(Ordering::Acquire));
        let want = u32::try_from(slots.len()).unwrap_or(u32::MAX).min(spare);
        if want == 0 {
            return None;
        }
        let (first, n) = self.reserve_batch_tags(want);
        let mut slots = slots.into_vec();
        slots.truncate(n as usize);
        self.batch_tags += u64::from(n);
        let batch = Arc::new(crate::batch::SubdivisionBatch::new(
            first,
            slots.into_boxed_slice(),
            Arc::clone(&self.tag_credits),
            Arc::clone(&self.fresh.live_defaults),
        ));
        // The list stays ordered by first tag: a batch of free tags lies below the mark, in no
        // other batch's range.
        let at = self.batches.partition_point(|b| b.first() < first);
        self.batches.insert(at, Arc::clone(&batch));
        Some(batch)
    }

    /// `want` consecutive tags for a batch (`want` at most what the budget spares), as `(first,
    /// count)`: the top of the highest free run that holds them all (ADR-022 J row 5), else from
    /// the high-water mark, else — the mark having fewer left — the highest free run's top tags,
    /// fewer than `want`. So a batch is whole while the free tags allow, and the free tags are
    /// issued before the mark grows.
    fn reserve_batch_tags(&mut self, want: u32) -> (u32, u32) {
        let whole = self.free.iter().rposition(|&(a, b)| b - a >= want);
        let take = match whole {
            Some(i) => Some((i, want)),
            None if TAG_LIMIT - self.next_tag >= want => None,
            None => self
                .free
                .len()
                .checked_sub(1)
                .map(|i| (i, want.min(self.free[i].1 - self.free[i].0))),
        };
        match take {
            Some((i, n)) => {
                let run = &mut self.free[i];
                run.1 -= n;
                let first = run.1;
                if run.0 == run.1 {
                    self.free.remove(i);
                }
                self.free_count -= n;
                (first, n)
            }
            None => {
                let first = self.next_tag;
                debug_assert!(
                    u64::from(first) + u64::from(want) <= u64::from(TAG_LIMIT),
                    "the tag space is exhausted"
                );
                self.next_tag += want;
                (first, want)
            }
        }
    }

    /// The closed batches whose every slot retired, moved into the map or stayed unused leave
    /// the tables (ADR-021 E.4 f): each retired slot's tag keeps its bits in the tables' bits, as
    /// a retired record of the map does, and its taken slots join the count of tags issued. Their
    /// tags await a census (ADR-022 J row 5): the retired slots', the promoted slots' whose
    /// record has left the map since, and the unused ones, which no holder ever had — they are
    /// no longer reserved.
    fn drop_spent_batches(&mut self) {
        if !self.has_spent_batches() {
            return;
        }
        let batches = std::mem::take(&mut self.batches);
        for batch in batches {
            if !(batch.is_closed() && batch.active() == 0) {
                self.batches.push(batch);
                continue;
            }
            for (tag, slot) in batch.taken_slots() {
                if let Some((kind, sealed)) = slot.retired_bits() {
                    self.actor_tags.set(tag, kind == RetiredKind::Actor);
                    self.discarded_tags.set(tag, kind == RetiredKind::Discarded);
                    self.sealed_tags.set(tag, sealed);
                    push_run(&mut self.awaiting, tag, tag + 1);
                } else if !self.subdivisions.contains_key(&tag) {
                    // Promoted, and retired from the map while the batch was held.
                    push_run(&mut self.awaiting, tag, tag + 1);
                }
            }
            let (unused, end) = (batch.first() + batch.taken(), batch.end());
            if unused < end {
                push_run(&mut self.awaiting, unused, end);
                self.batch_tags -= u64::from(end - unused);
            }
            self.dropped_taken += u64::from(batch.taken());
        }
    }

    /// Whether a closed batch whose every slot retired, moved into the map or stayed unused is
    /// still in the tables (it leaves them at the next
    /// [`drop_spent_batches`](Self::drop_spent_batches)).
    fn has_spent_batches(&self) -> bool {
        self.batches
            .iter()
            .any(|b| b.is_closed() && b.active() == 0)
    }

    /// Moves the record of `sub` out of its worker's batch into the map (ADR-021 E.4 f; under the
    /// write lock): with its place in its parent's list of children and, `keep_lease`, its
    /// default allocation lease's record (its `live` and `escaped` as the slot had them) — a
    /// record whose holder's retirement batch promotes it leaves its lease record behind, as an
    /// escaped one of the map does (ADR-018 A9.1). A slot's record is promoted before anything
    /// changes it: its holder invokes a structured operation (its subdivision becomes a parent),
    /// issues temporary footprints, a subdivision is created beneath it or a range grant counts
    /// on it. Answers whether it moved; a record of the map, or none, stays where it is. A tag
    /// outside every batch's range answers before the map is asked.
    pub fn promote(&mut self, sub: SubdivisionId, keep_lease: bool) -> bool {
        if self.batch_of(sub.0).is_none() || self.subdivisions.contains_key(&sub.0) {
            return false;
        }
        let Some(batch) = self.batch_of(sub.0).cloned() else {
            return false;
        };
        let Some(promoted) = batch.slot(sub.0).and_then(|slot| slot.promote()) else {
            return false;
        };
        batch.deactivated();
        let crate::batch::Promoted {
            record,
            live,
            escaped,
        } = promoted;
        let (region, parent, kind) = (record.region, record.parent, record.kind);
        if let Some(p) = parent {
            // A batched record hangs under a record of the map (the invoker's own default
            // subdivision is promoted when it becomes a parent); a batched parent moves first.
            self.promote(p, true);
        }
        self.subdivisions.insert(sub.0, record);
        if let Some(p) = parent
            && let Some(parent) = self.subdivisions.get_mut(&p.0)
        {
            parent.children.push(sub);
        }
        if keep_lease && let SubdivisionKind::Default(holder) = kind {
            self.fresh
                .install_promoted_default(holder, sub, region, live, escaped);
        }
        true
    }

    /// [`promote`](Self::promote) of a record whose holder lives on (a parent, a mutable access):
    /// nothing to do, and no lookup, while the tables hold no batch.
    #[inline]
    pub fn promote_default(&mut self, sub: SubdivisionId) -> bool {
        !self.batches.is_empty() && self.promote(sub, true)
    }

    /// The workers' batches the tables hold (ADR-021 E.4 f), ordered by their first tag.
    pub(crate) fn batches(&self) -> &[Arc<crate::batch::SubdivisionBatch>] {
        &self.batches
    }

    /// Whether a worker's batch answers for a record (ADR-021 E.4 f).
    pub(crate) fn has_batched_records(&self) -> bool {
        self.batches.iter().any(|b| b.active() > 0)
    }

    /// Retires the record of `sub` that a worker's batch holds (ADR-021 E.4 f; under the write
    /// lock), its tag keeping `actor` — what [`retire_subtree`](Self::retire_subtree) does for a
    /// record of the map, which has no subdivision beneath it either. Answers 1 when it retired.
    pub(crate) fn retire_batched(&mut self, sub: SubdivisionId, actor: bool) -> usize {
        let Some(batch) = self.batch_of(sub.0) else {
            return 0;
        };
        let kind = if actor {
            RetiredKind::Actor
        } else {
            RetiredKind::Process
        };
        match batch.slot(sub.0) {
            Some(slot) if slot.retire(kind, false) => {
                batch.deactivated();
                1
            }
            _ => 0,
        }
    }

    /// Retires the records the workers' batches still answer for whose region no longer lives or
    /// whose parent retired (ADR-021 E.4 f; under the write lock, after a retirement batch's
    /// regions or subtrees went): a record of a slot is no child in its parent's list, so the
    /// walks of [`retire`](Self::retire) and [`retire_subtree`](Self::retire_subtree) pass it by.
    /// Its tag keeps the bits it would have kept: the region's kind and seal from `regions` (the
    /// regions just retired), else its parent's retired kind. Answers how many retired.
    pub(crate) fn retire_orphaned_batched(
        &mut self,
        regions: &IdMap<u64, (RetiredKind, bool)>,
    ) -> usize {
        let mut retired = 0;
        for batch in &self.batches {
            if batch.active() == 0 {
                continue;
            }
            for (_, slot) in batch.taken_slots() {
                let Some(record) = slot.record() else {
                    continue;
                };
                let bits = if let Some(&bits) = regions.get(&record.region.0) {
                    Some(bits)
                } else if !self.regions.contains_key(&record.region.0) {
                    Some((RetiredKind::Process, false))
                } else {
                    record.parent.and_then(|p| {
                        let gone = !self.subdivisions.contains_key(&p.0)
                            && !self.batch_slot(p.0).is_some_and(|s| s.is_active());
                        gone.then(|| {
                            let kind = if self.actor_tags.get(p.0) {
                                RetiredKind::Actor
                            } else {
                                RetiredKind::Process
                            };
                            (kind, false)
                        })
                    })
                };
                if let Some((kind, sealed)) = bits
                    && slot.retire(kind, sealed)
                {
                    batch.deactivated();
                    retired += 1;
                }
            }
        }
        retired
    }

    /// Gives back the unused tags of the workers' batches that sit at the top of the tag space
    /// (ADR-021 E.4 f: an image save's quiescence, before the high-water mark is recorded): every
    /// batch is closed, and the unused tail of the batch ending at the mark is given back, then
    /// the next one's, so a saved image's mark counts only tags issued — unless a batch with a
    /// taken slot lies above another's unused tail, whose tags then stay reserved. Answers how
    /// many tags it gave back.
    pub fn close_batches(&mut self) -> u32 {
        for batch in &self.batches {
            batch.close();
        }
        let mut given = 0;
        while let Some(batch) = self.batches.last() {
            if batch.end() != self.next_tag {
                break;
            }
            let back = batch.shrink_to_taken();
            self.next_tag -= back;
            self.batch_tags -= u64::from(back);
            given += back;
            if batch.taken() > 0 {
                break;
            }
            self.batches.pop();
        }
        self.drop_spent_batches();
        given
    }

    /// The tag of a region's root subdivision: what ordinary members and fresh allocations
    /// into the region carry in H1.
    pub fn root_tag(&self, region: RegionId) -> Tag {
        self.regions[&region.0].region.root_sub.tag()
    }

    /// The region owning the objects tagged `tag` (`None` for a retired tag, ADR-017 H, ADR-018
    /// G.3).
    pub fn region_of_tag(&self, tag: Tag) -> Option<RegionId> {
        self.subdivision(tag)
            .map(|s| s.region)
            .filter(|r| self.regions.contains_key(&r.0))
    }

    /// The high-water mark: one past the highest tag issued or reserved (the mark an image save
    /// records, ADR-017 H), the tag a new subdivision receives once no free tag is left — the free
    /// ones below it are issued first (ADR-022 J row 5).
    pub fn next_tag(&self) -> u32 {
        self.next_tag
    }

    /// The kind of owner of a retired tag (ADR-018 G.3): `Some` for a tag below the high-water
    /// mark that has no subdivision record — retired by [`retire_region`](Self::retire_region)
    /// or by a restore ([`retire_tags`](Self::retire_tags)), and a free tag, whose bits a census
    /// cleared (ADR-022 J row 5: no object carries it) —, `None` for a live, reserved or
    /// never-issued tag.
    pub fn retired_tag_kind(&self, tag: Tag) -> Option<RetiredKind> {
        let index = tag.subdivision_index()?;
        if index >= self.next_tag || self.subdivisions.contains_key(&index) {
            return None;
        }
        if !self.batches.is_empty()
            && let Some(answer) = self.batched_retired(index)
        {
            return answer.map(|(kind, _)| kind);
        }
        Some(if self.discarded_tags.get(index) {
            RetiredKind::Discarded
        } else if self.actor_tags.get(index) {
            RetiredKind::Actor
        } else {
            RetiredKind::Process
        })
    }

    /// What a worker's batch says of the tag `index` below the high-water mark that the map does
    /// not hold (ADR-021 E.4 f): `Some(Some(bits))` for a retired slot — its region's kind and
    /// seal, which the slot keeps until its spent batch leaves the tables —, `Some(None)` for a
    /// slot that answers for its record or was never taken (no retired tag), `None` when no batch
    /// decides (none holds the tag, or the slot's record was promoted and retired from the map,
    /// whose bits the tables keep).
    #[cold]
    #[inline(never)]
    fn batched_retired(&self, index: u32) -> Option<Option<(RetiredKind, bool)>> {
        let slot = self.batch_slot(index)?;
        if let Some(bits) = slot.retired_bits() {
            return Some(Some(bits));
        }
        if slot.is_active() || slot.is_reserved() {
            return Some(None);
        }
        None
    }

    /// Whether the region `id` is sealed (§4.17.1), answered for a retired region too (ADR-018
    /// G.3; WS-A7, slice A7.4): `Some(true)` while a live one is sealed or for one that was
    /// sealed when it retired, `Some(false)` otherwise, `None` for an id never issued. A
    /// `RegionDescriptor` asks it (`isSealed`), whenever its region retired.
    pub fn region_is_sealed(&self, id: RegionId) -> Option<bool> {
        match self.regions.get(&id.0) {
            Some(entry) => Some(entry.region.sealed.is_some()),
            None if id.0 < self.next_region => Some(self.sealed_regions.get(id.0)),
            None => None,
        }
    }

    /// Retires `region` (ADR-018 G.3): its record, its subdivisions and its footprint records
    /// leave the tables; each tag keeps its bits — the kind of the region, process, actor or
    /// discard, and whether it was sealed —, the region id one bit (sealed), and each footprint
    /// id one bit, its validity now, so no verdict, classification or descriptor answer changes;
    /// none of the ids is ever issued again, and a tag only once a census has proved that no live
    /// object carries it (ADR-022 J row 5). A region of a process or actor domain
    /// outside escrow retires — the caller vouches that its owner is gone, since only the owner
    /// could unseal a sealed one (WS-A7, slice A7.4) —, and so does a managed discard; shared,
    /// escrowed and runtime regions are untouched (`false`, and nothing changes). Which regions
    /// retire and when — a forgotten process, a reclaimed actor, a discard — is WS-A7's
    /// ([`retire`](Self::retire), batched); a region a live grant names never retires (WS-A6:
    /// `false` while one lives). Runs outside every settlement: it allocates (the footprint ids
    /// it frees).
    pub fn retire_region(&mut self, region: RegionId) -> bool {
        self.retire(&[region], &mut Vec::new()) == 1
    }

    /// Whether `region` may retire (G.3): a region of a process or actor domain outside escrow,
    /// sealed or not, or a managed discard, that no live grant names (WS-A6). Answers the bits
    /// its tags keep: its kind and whether it is sealed.
    fn retirable(&self, region: RegionId) -> Option<(RetiredKind, bool)> {
        let r = &self.regions.get(&region.0)?.region;
        if self.region_has_grants(region) || r.escrow.is_some() {
            return None;
        }
        let kind = match r.domain {
            Domain::Process(_) => RetiredKind::Process,
            Domain::Actor(_) => RetiredKind::Actor,
            Domain::Discarded => RetiredKind::Discarded,
            _ => return None,
        };
        Some((kind, r.sealed.is_some()))
    }

    /// The live regions whose owners may have gone (ADR-018 G.3), for a retirement batch: every
    /// region of `Domain::Process(pid)` outside escrow for a pid in `pids` (sorted ascending —
    /// the forgotten processes), sealed ones included, since only their owner could unseal them;
    /// with `actors`, every actor region outside escrow with its domain, for the caller to keep
    /// those whose actor was reclaimed; and every managed discard, which nobody can ever hold
    /// again (WS-A7, slice A7.4). One pass over the live regions; the caller decides outside the
    /// tables' lock and retires with [`retire`](Self::retire).
    pub fn retirement_candidates(&self, pids: &[u64], actors: bool) -> Vec<(RegionId, Domain)> {
        debug_assert!(pids.is_sorted(), "the pids are sorted");
        self.regions
            .iter()
            .filter(|(_, entry)| {
                let r = &entry.region;
                r.escrow.is_none()
                    && match r.domain {
                        Domain::Process(pid) => pids.binary_search(&pid).is_ok(),
                        Domain::Actor(_) => actors,
                        Domain::Discarded => true,
                        _ => false,
                    }
            })
            .map(|(&id, entry)| (RegionId(id), entry.region.domain))
            .collect()
    }

    /// Retires every region of `regions` that may retire (see
    /// [`retire_region`](Self::retire_region)) and answers how many did: the footprint records of
    /// all of them are freed in one pass over the footprints, each keeping its validity bit,
    /// then each region's subdivision tree goes, each tag keeping its kind and sealed bits, then
    /// the region records, each id keeping its sealed bit (ADR-018 G.3, a retirement batch). Ids
    /// that are not live, or not retirable, are skipped, those of a saved image among them
    /// ([`retire_regions`](Self::retire_regions)). Only subdivisions of the region itself go.
    ///
    /// The controls of those that had one are added to `controls`: their descriptors still hold what
    /// the registrations covered, which nobody but the caller reaches the heap to take from them.
    /// No root holds the controls any more, so the caller does it before its next safepoint.
    pub fn retire(&mut self, regions: &[RegionId], controls: &mut Vec<Oop>) -> usize {
        let retiring: IdMap<u64, (RetiredKind, bool)> = regions
            .iter()
            .filter_map(|&r| self.retirable(r).map(|bits| (r.0, bits)))
            .collect();
        if retiring.is_empty() {
            return 0;
        }
        // The footprints first: a union's validity reads its parts (of its own region), so every
        // answer is taken before any record goes.
        let freed: Vec<(u64, bool)> = self
            .footprints
            .iter()
            .filter(|(_, f)| retiring.contains_key(&f.region.0))
            .map(|(&id, _)| (id, self.footprint_is_valid(FootprintId(id))))
            .collect();
        for (id, valid) in freed {
            self.footprints.remove(&id);
            self.valid_freed.set(id, valid);
        }
        let mut stack = Vec::new();
        for (&region, &(kind, sealed)) in &retiring {
            // The region's range index goes with its footprint records (E.4 e), and what the grants
            // keep for it: nobody lends in it any more, since only its owner did, who has gone.
            self.ranges.remove(&region);
            self.grants.forget_region(RegionId(region));
            self.unlist(region);
            let entry = self
                .regions
                .remove(&region)
                .expect("a retirable region is live");
            self.sealed_regions.set(region, sealed);
            if !entry.control.is_null() {
                controls.push(entry.control);
            }
            for &(first, end) in &entry.left {
                for tag in first..end {
                    self.actor_tags.set(tag, kind == RetiredKind::Actor);
                    self.discarded_tags.set(tag, kind == RetiredKind::Discarded);
                    self.sealed_tags.set(tag, sealed);
                }
                push_run(&mut self.awaiting, first, end);
            }
            stack.push(entry.region.root_sub);
            while let Some(sub) = stack.pop() {
                if self
                    .subdivisions
                    .get(&sub.0)
                    .is_none_or(|s| s.region.0 != region)
                {
                    continue;
                }
                if let Some(s) = self.subdivisions.remove(&sub.0) {
                    self.forget_ended_default(sub, s.kind);
                    stack.extend(s.children);
                    self.actor_tags.set(sub.0, kind == RetiredKind::Actor);
                    self.discarded_tags
                        .set(sub.0, kind == RetiredKind::Discarded);
                    self.sealed_tags.set(sub.0, sealed);
                    // It awaits a census (ADR-022 J row 5).
                    push_run(&mut self.awaiting, sub.0, sub.0 + 1);
                }
            }
        }
        // The records of the retired regions that the workers' batches still answer for — a
        // holder forgotten after its destination's owner — retire with them (ADR-021 E.4 f).
        self.retire_orphaned_batched(&retiring);
        retiring.len()
    }

    /// Frees the record of footprint `id` (ADR-018 G.3, C.7: an unregistered footprint, or a
    /// temporary one when its lease returns), keeping its validity at this moment as one bit:
    /// the id answers that validity from now on and is never issued again. `false` for an id
    /// without a record.
    pub fn free_footprint(&mut self, id: FootprintId) -> bool {
        if !self.footprints.contains_key(&id.0) {
            return false;
        }
        let valid = self.footprint_is_valid(id);
        self.unindex_range(id);
        let record = self.footprints.remove(&id.0);
        if let Some(FootprintKind::SharedStorage {
            storage_hash,
            manager,
        }) = record.as_ref().map(|r| &r.kind)
            && self.whole_storages.get(&(*manager, *storage_hash)) == Some(&id)
        {
            self.whole_storages.remove(&(*manager, *storage_hash));
        }
        if let Some(manager) = record.and_then(|r| r.kind.storage_manager())
            && let Some(managed) = self.storage_footprints.get_mut(&manager)
        {
            managed.remove(&id.0);
            if managed.is_empty() {
                self.storage_footprints.remove(&manager);
            }
        }
        self.valid_freed.set(id.0, valid);
        true
    }

    /// Who manages a shared storage and may have ended (ADR-018 G.3), for a retirement batch: the
    /// processes among `pids` with a footprint in the tables and, with `actors`, every actor with
    /// one, for the caller to keep those that are gone.
    pub fn storage_managers(&self, pids: &[u64], actors: bool) -> Vec<Domain> {
        if self.storage_footprints.is_empty() {
            return Vec::new();
        }
        let processes = pids.iter().map(|&pid| Domain::Process(pid));
        let all = actors.then(|| self.storage_footprints.keys().copied());
        processes
            .filter(|domain| self.storage_footprints.contains_key(domain))
            .chain((all.into_iter().flatten()).filter(|d| matches!(d, Domain::Actor(_))))
            .collect()
    }

    /// Frees the footprints of the shared storages that `manager` managed, which has ended (ADR-018
    /// G.3): nobody can lend or unregister them any more. Each id answers from now on what it
    /// answers now ([`free_footprint`](Self::free_footprint)). Answers how many went. Outside every
    /// settlement, as the regions' retirement.
    pub fn retire_storage_footprints(&mut self, manager: Domain) -> usize {
        let ids = (self.storage_footprints.remove(&manager)).unwrap_or_default();
        for &id in &ids {
            self.free_footprint(FootprintId(id));
        }
        ids.len()
    }

    /// Retires the footprint ids of a saved image (ADR-017 H): every id below `next` that this
    /// session has not issued is invalid for ever, since no registration lives on in an image.
    pub fn retire_footprints(&mut self, next: u64) {
        self.next_footprint = self.next_footprint.max(next);
    }

    /// Lets the transfer units go on from `next`, whose numbers begin anew in each session, for a test
    /// with great numbers. In debug builds only.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn retire_units(&mut self, next: u64) {
        self.next_unit = self.next_unit.max(next);
    }

    /// Takes a valid range registration out of its region's sorted index (E.4 e): what
    /// invalidation, freeing and unregistration do before the record changes; a no-op for any
    /// other footprint.
    fn unindex_range(&mut self, id: FootprintId) {
        let Some(record) = self.footprints.get(&id.0) else {
            return;
        };
        if let Some((object_hash, first, _)) = record.kind.indexed()
            && record.valid
            && let Some(index) = self.ranges.get_mut(&record.region.0)
        {
            index.remove(&(object_hash, first, id.0));
            if index.is_empty() {
                self.ranges.remove(&record.region.0);
            }
        }
    }

    /// The tag budget: tags issued, credits held, tags the workers' batches reserved and have not
    /// handed out, the free tags and the tags the censuses returned, the tags held and the
    /// lineage's limit (ADR-018 G.3; ADR-021 E.4 h, f; ADR-022 J row 5). The tags issued are the
    /// records created — the map's, the slots the batches handed out, sums over the batches held,
    /// and the restored lineage's tags —, a reissued tag counted again; the tags held, the
    /// high-water mark's less the free ones.
    pub fn tag_budget(&self) -> TagBudget {
        let taken: u64 = self.dropped_taken
            + self
                .batches
                .iter()
                .map(|b| u64::from(b.taken()))
                .sum::<u64>();
        let reserved = self.batch_tags.saturating_sub(taken);
        TagBudget {
            issued: self.inherited + self.map_issued + taken,
            credits: self.tag_credits.load(Ordering::Acquire),
            reserved: u32::try_from(reserved).unwrap_or(u32::MAX),
            free: self.free_count,
            reissued: self.reissued,
            held: self.held_tags(),
            limit: TAG_LIMIT - Tag::FIRST_SUBDIVISION,
        }
    }

    /// Whether the retired tag `tag` awaits a census's proof (ADR-022 J row 5; diagnostics and
    /// tests): retired, not yet proved absent — or still carried by a live object.
    pub fn awaits_census(&self, tag: Tag) -> bool {
        self.awaiting
            .iter()
            .any(|&(start, end)| (start..end).contains(&tag.0))
    }

    /// Whether `tag` is free (ADR-022 J row 5; diagnostics and tests): a census proved that no live
    /// object carries it and nothing has issued it again.
    pub fn is_free_tag(&self, tag: Tag) -> bool {
        self.free
            .iter()
            .any(|&(start, end)| (start..end).contains(&tag.0))
    }

    /// The census the tables need of the next full collection (ADR-022 J row 5; the hooks'
    /// `census_limit`, `mt_heap::CollectionHooks`): `Some(limit)` — the tags below the high-water
    /// mark — while a retired tag awaits a proof or a spent batch waits to leave the tables with
    /// its tags, `None` otherwise, so that a collection with nothing to prove notes nothing.
    pub fn census_limit(&self) -> Option<u32> {
        (!self.awaiting.is_empty() || self.has_spent_batches()).then_some(self.next_tag)
    }

    /// The weak policy's treatment of the weak objects tagged `tag` at a collection (ADR-023 B.2,
    /// C.2, C.3; slice WS-W2.1), asked by its leader with the world stopped (the hooks'
    /// `weak_policy`, `mt_authority::TagReissue`): the reserved tags as the heap gives them
    /// ([`mt_heap::reserved_treatment`]: tag 0, the runtime's tables, allocation-weak; tag 1 and
    /// region 0's strong); a shared region's subdivision strong, since its readers validate
    /// against orecs that a clear would not bump (C.2); a process's or an actor's region strong
    /// while a live grant or a structured operation's default allocation lease names it — a
    /// borrow, an allocation lease's fresh storage, a transaction-local grant
    /// ([`region_has_grants`](Self::region_has_grants), A12.2's index; C.3 b) — or while its
    /// domain is one `inside_attempt` answers for, an owner inside a transaction attempt at the
    /// stop (C.3 a), and application-weak otherwise; an escrowed or discarded region's, and a
    /// tag no live record carries — retired, free or never issued —, application-weak: no
    /// execution reads them until a claim, which takes the slots as they are (Companion §1.2,
    /// §4.20.1). Reads the tables only; computed afresh at every collection, so no access path
    /// changes.
    pub fn weak_treatment(
        &self,
        tag: Tag,
        inside_attempt: &mut dyn FnMut(Domain) -> bool,
    ) -> mt_heap::WeakTreatment {
        use mt_heap::WeakTreatment::{Application, Strong};
        if let Some(treatment) = mt_heap::reserved_treatment(tag.0) {
            return treatment;
        }
        let Some(region) = self.subdivision(tag).map(|sub| sub.region) else {
            return Application;
        };
        let Some(entry) = self.regions.get(&region.0) else {
            return Application;
        };
        match entry.region.domain {
            // `Runtime` names no region the tables create; strong is the safe reading.
            Domain::Shared | Domain::Runtime => Strong,
            Domain::Escrow | Domain::Discarded => Application,
            domain @ (Domain::Process(_) | Domain::Actor(_)) => {
                if self.region_has_grants(region) || inside_attempt(domain) {
                    Strong
                } else {
                    Application
                }
            }
        }
    }

    /// The reissue of retired tags (ADR-022 J rows 5 and 6; slice WS-A12.3), with the world stopped
    /// after a full collection's census: `absent(word)` answers, as the bit mask of the tags
    /// `64 * word ..= 64 * word + 63`, which of them the census proved that no live object carries
    /// (`mt_heap::TagCensus::absent_mask`; a tag outside the census never). In order:
    ///
    /// 1. the spent batches leave the tables, their tags awaiting the proof
    ///    (`drop_spent_batches`);
    /// 2. every record whose list of children may still name a retired child is compacted, so
    ///    that no live list names a tag about to be issued again;
    /// 3. each awaiting tag the census proves absent becomes **free** — its kind and seal bits
    ///    cleared, so its next record starts afresh —, a tag a live object carries stays awaiting
    ///    for the next census, and a tag inside a batch the tables still hold leaves the list, to
    ///    return with its batch;
    /// 4. the free run that reaches the high-water mark lowers the mark instead
    ///    (`trim_free_top`).
    ///
    /// The caller flushes every authority cache before the world runs again
    /// (`mt_authority::TagReissue`). A free tag is issued again before the mark grows, by a
    /// record of the map or a worker's batch, with a fresh record. Answers how many tags became
    /// free. Allocates in the tables' lists only, never in the heap.
    pub fn reissue_absent(&mut self, absent: &dyn Fn(u32) -> u64) -> u32 {
        self.drop_spent_batches();
        self.compact_lazy_parents();
        let runs = merged_runs(std::mem::take(&mut self.awaiting));
        let mut kept: Vec<(u32, u32)> = Vec::new();
        let mut freed: Vec<(u32, u32)> = Vec::new();
        let mut held = 0;
        for (start, end) in runs {
            let end = end.min(self.next_tag);
            let mut at = start;
            while at < end {
                // The batches held are ordered and disjoint; `at` only grows.
                while self.batches.get(held).is_some_and(|b| b.end() <= at) {
                    held += 1;
                }
                let (until, in_batch) = match self.batches.get(held) {
                    Some(batch) if batch.first() <= at => (batch.end().min(end), true),
                    Some(batch) => (batch.first().min(end), false),
                    None => (end, false),
                };
                if !in_batch {
                    Self::sort_by_census(at, until, absent, &mut kept, &mut freed);
                }
                at = until;
            }
        }
        self.awaiting = kept;
        let count: u32 = freed.iter().map(|&(a, b)| b - a).sum();
        if count == 0 {
            return 0;
        }
        #[cfg(debug_assertions)]
        self.assert_unnamed(&freed);
        for &(a, b) in &freed {
            self.actor_tags.clear_range(a, b);
            self.discarded_tags.clear_range(a, b);
            self.sealed_tags.clear_range(a, b);
        }
        let all = std::mem::take(&mut self.free);
        self.free = merged_runs(all.into_iter().chain(freed).collect());
        self.free_count += count;
        self.reissued += u64::from(count);
        self.trim_free_top();
        count
    }

    /// Sorts the awaiting tags `start..end` by the census, 64 at a time: those it proves absent
    /// into `freed`, the others into `kept`.
    fn sort_by_census(
        start: u32,
        end: u32,
        absent: &dyn Fn(u32) -> u64,
        kept: &mut Vec<(u32, u32)>,
        freed: &mut Vec<(u32, u32)>,
    ) {
        let mut at = start;
        while at < end {
            let word = at / 64;
            let base = word * 64;
            let hi = (u64::from(end) - u64::from(base)).min(64) as u32;
            let mask = bit_span(at - base, hi);
            let gone = absent(word) & mask;
            push_mask_runs(freed, word, gone);
            push_mask_runs(kept, word, mask & !gone);
            at = base + hi;
        }
    }

    /// Compacts the lists of children that may still name retired children (ADR-018 A9.1's lazy
    /// removal): before a census frees their tags, so that no live list names a tag issued again
    /// (ADR-022 J row 5).
    fn compact_lazy_parents(&mut self) {
        for p in std::mem::take(&mut self.lazy_parents) {
            self.compact_children(SubdivisionId(p));
        }
    }

    /// Lowers the high-water mark over the free run that reaches it (ADR-022 J row 5): those tags
    /// are free, so no record, batch or object holds one, and the mark — the census's range, a
    /// saved image's mark — stays at the highest tag held.
    fn trim_free_top(&mut self) {
        while let Some(&(start, end)) = self.free.last() {
            if end != self.next_tag {
                break;
            }
            self.next_tag = start;
            self.free_count -= end - start;
            self.free.pop();
        }
    }

    /// The tags the tables' structures name besides the records' own (debug builds: the reissue's
    /// assertion that none of them is freed, ADR-022 J row 5): every live grant's subdivisions,
    /// every allocation and default lease's fresh subdivision, every valid footprint's, every
    /// record's parent, a batch's records' included.
    #[cfg(debug_assertions)]
    fn assert_unnamed(&self, freed: &[(u32, u32)]) {
        use crate::grants::Coverage;
        fn subdivisions_of(coverage: &Coverage, named: &mut std::collections::HashSet<u32>) {
            match coverage {
                Coverage::Subtree(sub) | Coverage::Fresh(sub) | Coverage::Range { sub, .. } => {
                    named.insert(sub.0);
                }
                Coverage::Union(parts) => parts.iter().for_each(|p| subdivisions_of(p, named)),
                Coverage::SharedCells { .. } => {}
            }
        }
        let mut named = std::collections::HashSet::new();
        for &region in self.regions.keys() {
            for grant in self.grants_of_region(RegionId(region)) {
                subdivisions_of(&grant.coverage, &mut named);
            }
        }
        named.extend(self.fresh_subdivisions().map(|s| s.0));
        named.extend((self.footprints.values()).filter_map(Self::subdivision_named_by));
        named.extend(
            self.subdivisions
                .values()
                .filter_map(|s| s.parent.map(|p| p.0)),
        );
        for batch in &self.batches {
            for (_, slot) in batch.taken_slots() {
                if let Some(parent) = slot.record().and_then(|r| r.parent) {
                    named.insert(parent.0);
                }
            }
        }
        for &(a, b) in freed {
            for tag in a..b {
                assert!(
                    !self.subdivisions.contains_key(&tag) && !named.contains(&tag),
                    "a reissued tag {tag} is named by a live record, grant or lease: {}",
                    self.who_names(tag).join("; ")
                );
            }
        }
    }

    /// The tag of the subdivision that the valid footprint `record` names, for that assertion.
    #[cfg(debug_assertions)]
    fn subdivision_named_by(record: &FootprintRecord) -> Option<u32> {
        match record.kind {
            FootprintKind::Subregion(sub) | FootprintKind::WholeRegion(sub) if record.valid => {
                Some(sub.0)
            }
            _ => None,
        }
    }

    /// Who names `tag`, for the text of the assertion above: its own record, grants, allocation and
    /// default leases, footprints, and the records whose parent it is, in the map or in a worker's batch.
    #[cfg(debug_assertions)]
    fn who_names(&self, tag: u32) -> Vec<String> {
        use crate::grants::Coverage;
        fn covers(coverage: &Coverage, tag: u32) -> bool {
            match coverage {
                Coverage::Subtree(sub) | Coverage::Fresh(sub) | Coverage::Range { sub, .. } => {
                    sub.0 == tag
                }
                Coverage::Union(parts) => parts.iter().any(|part| covers(part, tag)),
                Coverage::SharedCells { .. } => false,
            }
        }
        let region = |id: RegionId| match self.region(id) {
            Some(record) => format!("region {} of {:?}", id.0, record.domain),
            None => format!("region {}, which has retired", id.0),
        };
        let mut who = Vec::new();
        if let Some(own) = self.subdivisions.get(&tag) {
            let place = region(own.region);
            who.push(format!("its own record, {:?} in {place}", own.kind));
        }
        for &id in self.regions.keys() {
            for grant in self.grants_of_region(RegionId(id)) {
                if covers(&grant.coverage, tag) {
                    who.push(format!(
                        "the {:?} grant of {:?}, held by {:?} and {} more, in {}",
                        grant.kind,
                        grant.lease,
                        grant.holder,
                        grant.span.saturating_sub(1),
                        region(RegionId(id))
                    ));
                }
            }
        }
        who.extend(self.leases_naming(SubdivisionId(tag), &region));
        for (id, record) in &self.footprints {
            if Self::subdivision_named_by(record) == Some(tag) {
                who.push(format!("footprint {id} in {}", region(record.region)));
            }
        }
        let is_parent = |record: &Subdivision| record.parent.is_some_and(|p| p.0 == tag);
        for (child, record) in &self.subdivisions {
            if is_parent(record) {
                let place = region(record.region);
                who.push(format!(
                    "the parent of tag {child}, {:?} in {place}",
                    record.kind
                ));
            }
        }
        for batch in &self.batches {
            for (child, slot) in batch.taken_slots() {
                if let Some(record) = slot.record().filter(|record| is_parent(record)) {
                    let place = region(record.region);
                    who.push(format!(
                        "the parent of tag {child} in a worker's batch, {:?} in {place}",
                        record.kind
                    ));
                }
            }
        }
        who
    }

    /// Secures `n` tag credits for an admission (ADR-018 D.2) under the read lock: `Err` when the
    /// tags below the high-water mark — issued, or reserved in a worker's batch — and the credits
    /// held leave fewer than `n`, and nothing changes. The mark is stable meanwhile (creation and
    /// a batch's reservation hold the write lock), so concurrent admissions only race each other
    /// on the one counter — and a worker's batch spending a child's credit, which only leaves
    /// more.
    pub fn reserve_tag_credits(&self, n: u32) -> Result<(), TagSpaceExhausted> {
        let mut credits = self.tag_credits.load(Ordering::Acquire);
        loop {
            let available = self.spare_with(credits);
            if n > available {
                return Err(TagSpaceExhausted {
                    requested: n,
                    available,
                });
            }
            match self.tag_credits.compare_exchange_weak(
                credits,
                credits + n,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(()),
                Err(actual) => credits = actual,
            }
        }
    }

    /// Hands `n` tag credits back (an admission refused after securing them, or a child that
    /// settled without allocating: one atomic decrement, allocation-free, D.3). Saturates at
    /// zero.
    pub fn return_tag_credits(&self, n: u32) {
        let _ = self
            .tag_credits
            .try_update(Ordering::AcqRel, Ordering::Acquire, |credits| {
                Some(credits.saturating_sub(n))
            });
    }

    /// Whether `region` can travel in an image and be restored by its root tag (ADR-017 H): a
    /// plain region — neither sealed nor in escrow, without a `RegionControl` (`OwnedRegion
    /// create` made it, and its descriptor and control name the region by an id a restore does
    /// not keep), without registered subregions or ranges (M3 persists root subdivisions only).
    /// Answers its root tag, or what it holds.
    pub fn persistable_region(&self, region: RegionId) -> Result<Tag, &'static str> {
        let r = self.region(region).ok_or("an unknown region")?;
        // ADR-019 J.8: an image keeps region 0 as its only shared region.
        if self.is_shared_region(region) {
            return Err("a shared region");
        }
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
                .values()
                .any(|f| f.region == region && f.valid)
            // A default allocation lease's record a worker's batch holds is a child of the root
            // its list does not name (ADR-021 E.4 f).
            || self.batches.iter().any(|b| {
                b.active() > 0
                    && b
                        .taken_slots()
                        .any(|(_, s)| s.record().is_some_and(|r| r.region == region))
            })
        {
            return Err("registered subregions or ranges");
        }
        Ok(r.root_sub.tag())
    }

    /// Retires the region ids of a saved image (ADR-017 H): every id below `next` is one that this
    /// session has not issued and never does, so an id a saved object names (a descriptor, a control, a
    /// transfer unit) names no later region. Called before [`restore_region`](Self::restore_region). Such
    /// a region is in no table, as after a retirement batch (ADR-018 G.3): it grants nothing, and a
    /// descriptor naming it answers `isSealed` false.
    pub fn retire_regions(&mut self, next: u64) {
        self.next_region = self.next_region.max(next);
    }

    /// Retires every tag below `next` the tables have not issued (ADR-017 H): the high-water
    /// mark rises to `next`, and the tags below it without a record belong to no region
    /// ([`NO_REGION`]; ADR-018 A.7: no record per tag), so an object of a saved image carrying
    /// such a tag stays inaccessible. Their kind is unknown: they read as
    /// [`RetiredKind::Process`]. They count among the tags issued — the lineage's — and await a
    /// census (ADR-022 J row 5): the session's first collection returns those no saved object
    /// carries, so a tag is issued twice only after such a proof.
    pub fn retire_tags(&mut self, next: u32) {
        if next > self.next_tag {
            push_run(&mut self.awaiting, self.next_tag, next);
            self.inherited += u64::from(next - self.next_tag);
            self.next_tag = next;
        }
    }

    /// Restores a region of a saved image (ADR-017 H): a fresh region owned by `domain` whose
    /// root subdivision carries `root_tag` again, so the objects saved with that tag in H1 are
    /// its members. The subdivision table grows to the tag, the gap filled with retired tags
    /// ([`retire_tags`](Self::retire_tags)); regions are restored in ascending tag order. The root
    /// takes `root_tag` itself, never a free tag.
    pub fn restore_region(
        &mut self,
        domain: Domain,
        root_tag: Tag,
    ) -> Result<RegionId, RestoreError> {
        match root_tag.subdivision_index() {
            Some(index) if index >= self.next_tag() && index < TAG_LIMIT => {
                self.retire_tags(index);
            }
            _ => return Err(RestoreError::TagTaken(root_tag)),
        }
        self.next_tag += 1;
        let region = self.create_region_rooted(domain, SubdivisionId(root_tag.0));
        debug_assert_eq!(self.root_tag(region), root_tag);
        Ok(region)
    }

    /// Whether `tag` denotes a sealed region (allocation and structural change are rejected,
    /// §4.17.1) — or, for a retired tag, a region that was sealed when it retired (ADR-018 G.3;
    /// WS-A7, slice A7.4).
    pub fn is_sealed(&self, tag: Tag) -> bool {
        match self.region_of_tag(tag) {
            Some(region) => self.region(region).is_some_and(|r| r.sealed.is_some()),
            None => {
                self.retired_tag_kind(tag).is_some()
                    && tag.subdivision_index().is_some_and(|index| {
                        // A retired record of a worker's batch keeps its bit in its slot
                        // (ADR-021 E.4 f).
                        if !self.batches.is_empty()
                            && let Some(Some((_, sealed))) = self.batched_retired(index)
                        {
                            sealed
                        } else {
                            self.sealed_tags.get(index)
                        }
                    })
            }
        }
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
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.control = control;
        }
    }

    /// The `RegionControl` object of `region`, or `Oop::NULL`.
    pub fn region_control(&self, region: RegionId) -> Oop {
        self.regions
            .get(&region.0)
            .map_or(Oop::NULL, |entry| entry.control)
    }

    /// Records the descriptor of the unit that seals `region` (a GC root of the tables). It holds nothing of
    /// the region's. Nothing for a region that is not sealed by `unit` any more.
    pub fn set_region_unit(&mut self, region: RegionId, unit: UnitId, descriptor: Oop) {
        if let Some(entry) = self.regions.get_mut(&region.0)
            && entry.region.sealed == Some(unit)
        {
            entry.unit = descriptor;
        }
    }

    /// The descriptor of the unit that seals `region` (§4.17.5), or `Oop::NULL`. The same object whoever
    /// owns the region by now.
    pub fn region_unit(&self, region: RegionId) -> Oop {
        self.regions
            .get(&region.0)
            .map_or(Oop::NULL, |entry| entry.unit)
    }

    /// The region that `principal` has created with `OwnedRegion create`, or received, and that an object
    /// tagged `tag` is a member of, whatever subdivision holds it (§4.17.5). Asks nothing about
    /// grants: what is lent keeps its owner. `None` for a home region, which has no control, for shared
    /// storage and for a region of anybody else's.
    pub fn owned_region_containing(
        &self,
        principal: impl Into<Principal>,
        tag: Tag,
    ) -> Option<RegionId> {
        self.region_of_tag(tag)
            .filter(|&region| self.has_control_of(principal, region))
    }

    /// Whether `region` is an explicitly created region that `principal` owns.
    pub fn has_control_of(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        let principal = principal.into();
        (self.regions.get(&region.0))
            .is_some_and(|entry| !entry.control.is_null() && principal.holds(entry.region.domain))
    }

    /// The slow path of the barrier (ADR-002 `authority::check`, ADR-018 B.4): `Ok` when
    /// [`verdict`](Self::verdict) admits `ctx`'s `op` on objects tagged `tag` — ownership (a
    /// process's own region, or turn authority over its actor's, ADR-017 A.3) not suspended by a
    /// live grant, the shared domain, or a lease of the context —, `OwnershipError` before
    /// touching contents otherwise (unknown and retired tags, escrowed and discarded units,
    /// F-34.3-033). The barrier itself asks [`verdict`](Self::verdict), which says how to cache.
    pub fn check(&self, ctx: &AuthorityContext, tag: Tag, op: Access) -> Result<(), AccessFault> {
        self.verdict(ctx, tag, op).map(|_| ())
    }

    /// A footprint of the whole of `region` for its owner `principal` (§4.13.4 whole-region
    /// grants; ADR-018 B.3, `RegionControl >> wholeRegionFootprint`): `OwnershipError` for a
    /// non-owner. Not a registration. A region has one, which stands for the region however often it is
    /// asked for; the descriptors that tell of it are the caller's to make.
    pub fn whole_region_footprint(
        &mut self,
        principal: impl Into<Principal>,
        region: RegionId,
    ) -> Result<FootprintId, ErrorCategory> {
        // The owner, or a shared region's manager (§4.14.5 "Management"; ADR-019 J.6).
        if !self.manages(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        let entry = &self.regions[&region.0];
        if let Some(whole) = entry.whole {
            return Ok(whole);
        }
        let whole = self.add_footprint(region, FootprintKind::WholeRegion(entry.region.root_sub));
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.whole = Some(whole);
        }
        Ok(whole)
    }

    /// A footprint of every cell of the shared storage whose storage object has identity hash
    /// `storage_hash` and whose manager is `manager` (ADR-018 B.5): the manager's check is the
    /// caller's, who holds the storage's control. Not a registration. Another one each time: the caller
    /// knows the storage itself, and asks [`whole_storage`](Self::whole_storage) first.
    pub fn shared_storage_footprint(&mut self, storage_hash: u32, manager: Domain) -> FootprintId {
        let region = self.shared_region();
        let kind = FootprintKind::SharedStorage {
            storage_hash,
            manager,
        };
        self.add_footprint(region, kind)
    }

    /// The footprint kept for the whole storage of `manager` with the identity hash `storage_hash`.
    pub fn whole_storage(&self, storage_hash: u32, manager: Domain) -> Option<FootprintId> {
        self.whole_storages.get(&(manager, storage_hash)).copied()
    }

    /// Keeps `id` as the footprint that stands for the whole storage however often it is asked for,
    /// as a region has one: a record for each question would stay until the manager ends. An identity
    /// hash is not unique. The caller keeps one for one living storage alone of those that share a hash
    /// and a manager, and recognises it itself: the tables hold no objects.
    ///
    /// So one that was kept there before is a storage's that has died, and with it every descriptor that
    /// named it. It ends here, invalid for good.
    pub fn keep_whole_storage(&mut self, storage_hash: u32, manager: Domain, id: FootprintId) {
        let before = self.whole_storages.insert((manager, storage_hash), id);
        if let Some(ended) = before.filter(|&before| before != id) {
            self.invalidate(ended);
            self.free_footprint(ended);
        }
    }

    /// Registers `ranges`, each `(first, len)` in cells from 0, of the shared storage whose storage
    /// object has identity hash `storage_hash`, for its manager `manager` (§4.13.3, §4.14.1): all of
    /// them or none, in one step. Answers the first id; the others follow in the order of `ranges`.
    ///
    /// The manager's check, the bounds and that the ranges have no common cell are the caller's; so
    /// is the overlap with what is registered already, which it asks
    /// [`storage_range_conflict`](Self::storage_range_conflict).
    pub fn register_storage_ranges(
        &mut self,
        storage_hash: u32,
        manager: Domain,
        ranges: &[(u32, u32)],
    ) -> FootprintId {
        let region = self.shared_region();
        let id = FootprintId(self.next_footprint);
        self.footprints.reserve(ranges.len());
        for &(first, len) in ranges {
            let kind = FootprintKind::StorageRange {
                storage_hash,
                first,
                len,
                manager,
            };
            self.add_footprint(region, kind);
        }
        id
    }

    /// The valid registration that has a cell in common with `first..first + len` (0-based) of the
    /// shared storage whose object has identity hash `storage_hash`, if any
    /// ([`range_conflict`](Self::range_conflict)). `same_storage` answers whether a registration is
    /// of this storage and not of another one with the same hash.
    pub fn storage_range_conflict(
        &self,
        storage_hash: u32,
        (first, len): (u32, u32),
        same_storage: &mut dyn FnMut(FootprintId) -> bool,
    ) -> Option<FootprintId> {
        self.range_conflict(self.shared_region(), storage_hash, first, len, same_storage)
    }

    fn structural_check(
        &self,
        principal: Principal,
        region: RegionId,
    ) -> Result<(), ErrorCategory> {
        // The owner, or a shared region's manager (§4.13, §4.14.5 "Management"; ADR-019 J.6).
        if !self.manages(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        if self.region(region).is_some_and(|r| r.sealed.is_some()) {
            return Err(ErrorCategory::RegionSealed);
        }
        Ok(())
    }

    /// What a union of `parts` is made of ([`FootprintRecord::registrations`]).
    fn registrations_among(&self, parts: &[FootprintId]) -> Arc<[FootprintId]> {
        let mut parts = parts.to_vec();
        parts.sort_unstable();
        parts.dedup();
        let mut all: Vec<FootprintId> = (parts.iter())
            .flat_map(|part| self.registrations(part))
            .copied()
            .collect();
        all.sort();
        all.dedup();
        all.into()
    }

    pub(crate) fn add_footprint(&mut self, region: RegionId, kind: FootprintKind) -> FootprintId {
        let id = FootprintId(take_number(&mut self.next_footprint));
        if let Some(manager) = kind.storage_manager() {
            (self.storage_footprints.entry(manager).or_default()).insert(id.0);
        }
        if let Some((object_hash, first, len)) = kind.indexed() {
            // The region's sorted index of valid ranges (ADR-021 E.4 e).
            self.ranges
                .entry(region.0)
                .or_default()
                .insert((object_hash, first, id.0), len);
        }
        let registrations = match &kind {
            FootprintKind::Union(parts) => self.registrations_among(parts),
            _ => Arc::default(),
        };
        self.footprints.insert(
            id.0,
            FootprintRecord {
                region,
                kind,
                valid: true,
                registrations,
            },
        );
        id
    }

    /// Registers a child subregion under `parent` for the owner `principal` (§4.13.2) and
    /// answers its subdivision (the tag the caller writes into the members' H1 under the
    /// quiescence handshake) together with the footprint record. `ResourceFailure` when the tag
    /// budget is spent (ADR-018 G.3), after the owner and validity checks and before any effect.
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
        // The subregion's tag comes from the budget (ADR-018 G.3): a spent budget is a resource
        // failure before any effect (`ResourceExhausted` to the program).
        self.take_tag()
            .map_err(|_| ErrorCategory::ResourceFailure)?;
        let sub = self.new_subdivision(region, Some(parent), SubdivisionKind::Registered);
        let id = self.add_footprint(region, FootprintKind::Subregion(sub));
        Ok((sub, id))
    }

    /// Objects tagged `tag` leave their subdivision for a subregion just registered, in the round that
    /// registers it, `count` of them, once their new tags are written. What an attempt read of the grants
    /// over them in a shared region, it read under this tag (§3.4.1, §4.14.2): the root's, or for a
    /// former member that of the subregion that has ended, which no later grant concerns. It stands for them
    /// no longer, so the state of the grants under the tag changes, and the attempt looks again, whether or not
    /// the subregion still has a record then. Nobody else's reads are touched by a registration.
    pub fn members_leave(&mut self, tag: Tag, count: u32) {
        if self.shared_region_of_tag(tag).is_some() {
            self.grants_change(GrantSubject::Subdivision(tag), false);
        }
        let sub = SubdivisionId(tag.0);
        if let Some(record) = self.subdivisions.get_mut(&sub.0)
            && !record.valid
            && let Some(members) = &mut record.members
        {
            *members = members.saturating_sub(count);
            self.remove_if_left(sub);
        }
    }

    /// Removes the record of a subregion that has ended and whose last member has left it (§4.13.5;
    /// ADR-018's amendment on the members of an ended registration): no object carries its tag.
    ///
    /// The tag stays taken and awaits no census as long as the region is there. Those live on who had
    /// authority under it, so their caches and the reads of a transaction may still name it, which says
    /// nothing about anything while nobody can meet the tag again. A census gives away only tags on which
    /// nobody has a verdict any more ([`crate::TagReissue`]): this one's turn comes with the region's own, for
    /// a shared region never.
    ///
    /// One that a live loan of an empty range names keeps its record, since the loan's return looks for it,
    /// and so does one with subdivisions beneath it.
    fn remove_if_left(&mut self, sub: SubdivisionId) {
        let left = self.subdivisions.get(&sub.0).is_some_and(|record| {
            record.kind == SubdivisionKind::Registered
                && !record.valid
                && record.members == Some(0)
                && record.range_grants == 0
                && record.children.is_empty()
        });
        let Some(record) = left.then(|| self.subdivisions.remove(&sub.0)).flatten() else {
            return;
        };
        if let Some(parent) = record.parent {
            self.child_retired(parent);
        }
        if !self.is_shared_region(record.region)
            && let Some(entry) = self.regions.get_mut(&record.region.0)
        {
            push_run(&mut entry.left, sub.0, sub.0 + 1);
        }
    }

    /// Notes how many members the subregion `sub`, just registered, has ([`Subdivision::members`]): its
    /// caller moves them. Before anyone can lend it.
    pub fn note_members(&mut self, sub: SubdivisionId, count: u32) {
        self.subdivision_mut(sub).members = Some(count);
    }

    /// Whether `sub` is a subregion registered without a member ([`Subdivision::members`]).
    pub fn is_memberless(&self, sub: SubdivisionId) -> bool {
        (self.subdivision(sub.tag())).is_some_and(|s| s.valid && s.members == Some(0))
    }

    /// Registers a range footprint over `len` logical slots from `first` (0-based) of a member
    /// object with `object_len` slots and identity hash `object_hash` (§4.13.3). Membership and
    /// overlap with other registrations of the same object are checked by the caller, which
    /// holds the objects — through [`range_conflict`](Self::range_conflict), the O(log n) test
    /// over the region's sorted index of valid ranges that the new range then joins (ADR-021
    /// E.4 (e), slice A11.1).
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

    /// The valid range registration of `region` that overlaps `first..first + len` (0-based) of
    /// the object with identity hash `object_hash`, if one exists — §4.13.4's disjointness test
    /// in O(log n) over the region's sorted index (ADR-021 E.4 (e), slice A11.1). The index is
    /// keyed by the identity hash, which two live objects may share, so every candidate is
    /// confirmed by `same_object`, which answers whether the footprint's descriptor names the
    /// very object (the caller holds the descriptors; it finds one by its id in O(log n)): a
    /// confirmed overlap is the answer, a colliding object's range is skipped. The walk reads
    /// the two neighbours of `(object_hash, first)` and goes on only past collisions: among the
    /// predecessors it stops at the first range of the same object that has a length and ends
    /// before `first` (its earlier ranges, pairwise disjoint and sorted, end earlier still — a
    /// zero-length predecessor decides nothing, since a range over its position may precede it);
    /// among the successors at the first range starting at or after the new range's end, whatever
    /// its object. Overlap is `RegionControl >> registerRangeOf:from:length:`'s rule: a common
    /// slot. A zero-length range has none, so it overlaps nothing, whatever contains its position
    /// (§4.13.4 "Empty footprints"), and any number of them may be registered at one position.
    pub fn range_conflict(
        &self,
        region: RegionId,
        object_hash: u32,
        first: u32,
        len: u32,
        same_object: &mut dyn FnMut(FootprintId) -> bool,
    ) -> Option<FootprintId> {
        if len == 0 {
            return None;
        }
        let index = self.ranges.get(&region.0)?;
        let overlaps = |f: u32, l: u32| -> bool {
            let (a, la, b, lb) = (u64::from(first), u64::from(len), u64::from(f), u64::from(l));
            l > 0 && a < b + lb && b < a + la
        };
        for (&(hash, f, id), &l) in index.range(..(object_hash, first, 0)).rev() {
            if hash != object_hash {
                break;
            }
            if overlaps(f, l) {
                if same_object(FootprintId(id)) {
                    return Some(FootprintId(id));
                }
            } else if l > 0 && same_object(FootprintId(id)) {
                break;
            }
        }
        for (&(hash, f, id), &l) in index.range((object_hash, first, 0)..) {
            if hash != object_hash {
                break;
            }
            if overlaps(f, l) {
                if same_object(FootprintId(id)) {
                    return Some(FootprintId(id));
                }
            } else if u64::from(f) >= u64::from(first) + u64::from(len) {
                break;
            }
        }
        None
    }

    /// The valid range registrations of `region` over the object with identity hash
    /// `object_hash`, as `(footprint, first, len)` in slot order (ADR-021 E.4 (e)): what a
    /// resize of the object invalidates (`basicResize:`, §4.13.4) without a walk over the
    /// region's registrations. A colliding object's ranges are listed too; the caller confirms
    /// each against its descriptor.
    pub fn ranges_of_object(
        &self,
        region: RegionId,
        object_hash: u32,
    ) -> Vec<(FootprintId, u32, u32)> {
        self.ranges.get(&region.0).map_or_else(Vec::new, |index| {
            index
                .range((object_hash, 0, 0)..=(object_hash, u32::MAX, u64::MAX))
                .map(|(&(_, first, id), &len)| (FootprintId(id), first, len))
                .collect()
        })
    }

    /// How many subdivisions live — the tags issued that have a record, in the map or in a
    /// worker's batch (ADR-021 E.4 f) (`RuntimeDiagnostics tagBudget`'s `retired` is the issued
    /// records beyond them, a reissued tag's earlier records among them; ADR-021 E.4 (h), ADR-022
    /// J row 5).
    pub fn subdivision_count(&self) -> usize {
        self.subdivisions.len()
            + self
                .batches
                .iter()
                .map(|b| b.active() as usize)
                .sum::<usize>()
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

    /// [`create_union`](Self::create_union) of footprints of one shared storage, managed by `manager`:
    /// the record goes with those of the parts when the manager has ended
    /// ([`retire_storage_footprints`](Self::retire_storage_footprints)).
    pub fn create_storage_union(
        &mut self,
        manager: Domain,
        parts: &[FootprintId],
    ) -> Result<FootprintId, ErrorCategory> {
        let id = self.create_union(self.shared_region(), parts)?;
        (self.storage_footprints.entry(manager).or_default()).insert(id.0);
        Ok(id)
    }

    /// The footprint record of `id` (`None` for a freed or never-issued id).
    pub fn footprint(&self, id: FootprintId) -> Option<&FootprintRecord> {
        self.footprints.get(&id.0)
    }

    /// One past the highest footprint id issued; ids are never reissued (ADR-018 G.3).
    pub fn next_footprint_id(&self) -> u64 {
        self.next_footprint
    }

    /// Whether the registration `id` is established: its record is valid and, for a union, every
    /// registration it is made of is (§4.13.4). A freed record answers the validity it had when it was
    /// freed (ADR-018 G.3); an id never issued is invalid. Allocates nothing: the acceptance of a loan asks
    /// it ([`install_grants`](Self::install_grants)).
    pub fn footprint_is_valid(&self, id: FootprintId) -> bool {
        let established = |id: &FootprintId| match self.footprint(*id) {
            Some(record) => record.valid,
            None => id.0 < self.next_footprint && self.valid_freed.get(id.0),
        };
        established(&id) && self.registrations(&id).iter().all(established)
    }

    /// The registrations that the footprint `id` is made of: those of a union however deep the unions
    /// within it lie, each once ([`FootprintRecord::registrations`]), and any other footprint itself.
    pub fn registrations<'a>(&'a self, id: &'a FootprintId) -> &'a [FootprintId] {
        match self.footprint(*id) {
            Some(record) if matches!(record.kind, FootprintKind::Union(_)) => &record.registrations,
            _ => std::slice::from_ref(id),
        }
    }

    /// Invalidates the registration `id` atomically (a structural mutation the registration
    /// cannot survive, §4.13.4). A subregion's members keep their tag, which from now on grants
    /// nothing narrower than the parent.
    pub fn invalidate(&mut self, id: FootprintId) {
        self.unindex_range(id);
        if let Some(record) = self.footprints.get_mut(&id.0) {
            record.valid = false;
            if let FootprintKind::Subregion(sub) = record.kind
                && let Some(s) = self.subdivisions.get_mut(&sub.0)
            {
                s.valid = false;
            }
        }
    }

    /// Gives the valid range `id` another first slot, in its record and in the index.
    pub(crate) fn move_range(&mut self, id: FootprintId, to: u32) {
        self.unindex_range(id);
        let Some(record) = self.footprints.get_mut(&id.0) else {
            return;
        };
        let FootprintKind::Range {
            object_hash,
            ref mut first,
            len,
            ..
        } = record.kind
        else {
            return;
        };
        *first = to;
        let ranges = self.ranges.entry(record.region.0).or_default();
        ranges.insert((object_hash, to, id.0), len);
    }

    /// Unregisters `id` on behalf of `principal` (§4.13.5): `OwnershipError` for a non-owner, or for
    /// a range of a shared storage for anyone but the storage's manager (§4.14.1),
    /// `InvalidFootprint` for an unknown, already invalid, union or whole-region footprint,
    /// `BorrowConflict` while a live lease depends on it (§4.13.5: unregistration does not revoke
    /// an accepted borrow; ADR-018 C.8). The record is freed at once (ADR-018 G.3): its id answers
    /// invalid from then on and is never issued again. The members of a subregion keep its tag, and
    /// its subdivision stays for that, ended, until the last of them has been registered anew
    /// ([`members_leave`](Self::members_leave)): they are direct members of the one around it again
    /// ([`is_direct_member`](Self::is_direct_member)), without a write to any of them.
    pub fn unregister(
        &mut self,
        principal: impl Into<Principal>,
        id: FootprintId,
    ) -> Result<(), ErrorCategory> {
        let principal = principal.into();
        let Some(record) = self.footprint(id) else {
            return Err(ErrorCategory::InvalidFootprint);
        };
        let permitted = match record.kind {
            FootprintKind::StorageRange { manager, .. } => principal.holds(manager),
            _ => self.manages(principal, record.region),
        };
        if !permitted {
            return Err(ErrorCategory::OwnershipError);
        }
        if !record.valid
            || matches!(
                record.kind,
                FootprintKind::Union(_)
                    | FootprintKind::WholeRegion(_)
                    | FootprintKind::SharedStorage { .. }
            )
            // A temporary footprint is its lease's, never a registration (ADR-018 C.7; WS-A8).
            || self.temporary_lease_of(id).is_some()
        {
            return Err(ErrorCategory::InvalidFootprint);
        }
        if self.footprint_is_lent(id) {
            return Err(ErrorCategory::BorrowConflict);
        }
        let subregion = match record.kind {
            FootprintKind::Subregion(sub) => Some(sub),
            _ => None,
        };
        self.invalidate(id);
        self.free_footprint(id);
        if let Some(sub) = subregion {
            // One without a member: nobody will leave it.
            self.remove_if_left(sub);
        }
        Ok(())
    }

    /// Seals `region` for a transfer unit (§4.17.1): `OwnershipError` for a non-owner,
    /// `BorrowConflict` while a live grant covers the region (ADR-018 C.8), `RegionSealed` when
    /// already sealed.
    pub fn seal(
        &mut self,
        principal: impl Into<Principal>,
        region: RegionId,
    ) -> Result<UnitId, ErrorCategory> {
        if !self.owns(principal, region) {
            return Err(ErrorCategory::OwnershipError);
        }
        // A unit's definition is a structural change no live grant over the region permits
        // (ADR-018 C.8).
        if self.region_has_grants(region) {
            return Err(ErrorCategory::BorrowConflict);
        }
        let Some(entry) = self.regions.get_mut(&region.0) else {
            return Err(ErrorCategory::OwnershipError);
        };
        let r = &mut entry.region;
        if r.sealed.is_some() {
            return Err(ErrorCategory::RegionSealed);
        }
        let unit = UnitId(take_number(&mut self.next_unit));
        r.sealed = Some(unit);
        Ok(unit)
    }

    /// Removes the seal `unit` from its region (a transfer that was abandoned before escrow).
    pub fn unseal(&mut self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        let Some(r) = self.regions.get_mut(&region.0).map(|e| &mut e.region) else {
            return Err(ErrorCategory::TransferStateError);
        };
        if r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.sealed = None;
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.unit = Oop::NULL;
        }
        Ok(())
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
        let Some(r) = self.regions.get_mut(&region.0).map(|e| &mut e.region) else {
            return Err(ErrorCategory::OwnershipError);
        };
        if r.sealed != Some(unit) || r.escrow.is_some() {
            return Err(ErrorCategory::TransferStateError);
        }
        r.escrow = Some(endpoint);
        self.change_owner(region, Domain::Escrow);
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
        let Some(r) = self.regions.get_mut(&region.0).map(|e| &mut e.region) else {
            return Err(ErrorCategory::TransferStateError);
        };
        if r.domain != Domain::Escrow || r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.escrow = None;
        self.change_owner(region, recipient);
        Ok(())
    }

    /// The acceptance of a unit with a message (§15.2 items 2–3, §15.11.3; ADR-017 B.4): the region `unit` seals
    /// moves from `principal` straight to `recipient` (an actor's domain), without escrow. The
    /// region stays sealed until the new owner unseals it, as after a claim (§4.17.3).
    /// `OwnershipError` unless `principal` owns the region, `TransferStateError` unless `unit`
    /// seals it outside escrow. The caller runs it inside a world stop, after every unit of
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
        let Some(r) = self.regions.get_mut(&region.0).map(|e| &mut e.region) else {
            return Err(ErrorCategory::OwnershipError);
        };
        if r.sealed != Some(unit) || r.escrow.is_some() {
            return Err(ErrorCategory::TransferStateError);
        }
        // §3.4.1, ADR-019 C.2: the recipient may be an actor whose turn runs an attempt now.
        self.record_return(SubdivisionId(self.root_tag(region).0), false);
        self.change_owner(region, recipient);
        Ok(())
    }

    /// The region of every registered range and subregion, in no order and once for each.
    pub(crate) fn registrations_by_region(&self) -> impl Iterator<Item = RegionId> + '_ {
        (self.footprints.values())
            .filter(|f| {
                f.valid
                    && matches!(
                        f.kind,
                        FootprintKind::Range { .. } | FootprintKind::Subregion(_)
                    )
            })
            .map(|f| f.region)
    }

    /// The regions of `owner`, but `except`, of which somebody else may hold an object ([`Region::held_outside`]).
    pub fn regions_held_outside(&self, owner: Domain, except: &Units) -> Vec<RegionId> {
        let theirs = |region: &Region| region.held_outside && region.domain == owner;
        let mut next = list_of(owner).and_then(|list| self.held_outside[list]);
        let listed = std::iter::from_fn(|| {
            let id = next?;
            let entry = &self.regions[&id];
            next = entry.beside[1];
            Some((id, &entry.region))
        });
        let mut found: Vec<RegionId> = (listed.filter(|(_, region)| theirs(region)))
            .map(|(id, _)| RegionId(id))
            .collect();
        debug_assert_eq!(
            found.len(),
            (self.regions.values())
                .filter(|entry| theirs(&entry.region))
                .count()
        );
        found.retain(|&id| !except.contains(id));
        found
    }

    /// Whether somebody may hold an object of a region that is not `owner`'s and not shared ([`Region::held_outside`]), one
    /// in escrow included.
    pub fn others_are_held_outside(&self, owner: Domain) -> bool {
        (self.regions.values())
            .map(|entry| &entry.region)
            .any(|region| {
                region.held_outside && region.domain != owner && region.domain != Domain::Shared
            })
    }

    /// Puts `region` into the list of its owner, if it belongs there and is in none.
    fn list(&mut self, region: u64) {
        let Some(entry) = self.regions.get_mut(&region) else {
            return;
        };
        let owner = entry.region.domain;
        let Some(list) = list_of(owner).filter(|_| entry.region.held_outside) else {
            return;
        };
        let after = self.held_outside[list].replace(region);
        entry.beside = [None, after];
        if let Some(entry) = after.and_then(|id| self.regions.get_mut(&id)) {
            entry.beside[0] = Some(region);
        }
    }

    /// Takes `region` out of the list of its owner, if it is in it.
    fn unlist(&mut self, region: u64) {
        let Some(entry) = self.regions.get_mut(&region) else {
            return;
        };
        let owner = entry.region.domain;
        let Some(list) = list_of(owner).filter(|_| entry.region.held_outside) else {
            return;
        };
        let [before, after] = std::mem::take(&mut entry.beside);
        match before.and_then(|id| self.regions.get_mut(&id)) {
            Some(entry) => entry.beside[1] = after,
            None => self.held_outside[list] = after,
        }
        if let Some(entry) = after.and_then(|id| self.regions.get_mut(&id)) {
            entry.beside[0] = before;
        }
    }

    /// A transfer of the owner has gone through `objects` of `region`, as somebody else may hold one of them.
    pub fn note_gone_through(&self, region: RegionId, objects: u64) {
        if let Some(entry) = self.regions.get(&region.0) {
            entry.gone_through.fetch_add(objects, Ordering::Relaxed);
        }
    }

    /// How many objects of `regions` their owner's transfers have gone through since everybody was asked about them. Those of a
    /// region that somebody else did have something of count half as much after each such answer.
    pub fn gone_through(&self, regions: &[RegionId]) -> u64 {
        (regions
            .iter()
            .filter_map(|region| self.regions.get(&region.0)))
        .map(|entry| {
            let in_vain = entry.asked_in_vain.load(Ordering::Relaxed);
            entry.gone_through.load(Ordering::Relaxed) >> in_vain.min(63)
        })
        .sum()
    }

    /// Everybody has been asked about `region`. If nobody but its owner can get at an object of it, it counts like one that
    /// has had no other owner.
    pub fn note_asked(&mut self, region: RegionId, somebody: bool) {
        if let Some(entry) = self.regions.get_mut(&region.0) {
            *entry.gone_through.get_mut() = 0;
            *entry.asked_in_vain.get_mut() += u32::from(somebody);
        }
        if !somebody {
            self.note_held_outside(region, false);
        }
    }

    /// The one place where a region gets another owner. It allocates nothing.
    fn change_owner(&mut self, region: RegionId, owner: Domain) {
        self.unlist(region.0);
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.region.domain = owner;
            *entry.gone_through.get_mut() = 0;
            *entry.asked_in_vain.get_mut() = 0;
        }
        self.list(region.0);
    }

    /// Whether somebody other than the owner of `region` may hold a reference to an object of it, from the transfer
    /// that is being accepted on ([`Region::held_outside`]). It allocates nothing.
    pub fn note_held_outside(&mut self, region: RegionId, held: bool) {
        self.unlist(region.0);
        if let Some(entry) = self.regions.get_mut(&region.0) {
            entry.region.held_outside = held;
        }
        self.list(region.0);
    }

    /// Managed discard (§4.20.1): application authority over `region` is revoked forever; the
    /// region becomes [`Domain::Discarded`] whether it was in escrow (abandonment of a `Ready`
    /// endpoint, recipient termination) or still the producer's (a result offered to an
    /// abandoned endpoint, §4.20.2). `TransferStateError` unless `unit` seals the region or the
    /// region is already discarded.
    pub fn discard(&mut self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        let Some(r) = self.regions.get_mut(&region.0).map(|e| &mut e.region) else {
            // A retired region that was sealed — a discard, or a unit whose owner is gone
            // (ADR-018 G.3; WS-A7, slice A7.4) — is out of every application's reach for good,
            // as a discard leaves it.
            if region.0 < self.next_region && self.sealed_regions.get(region.0) {
                return Ok(());
            }
            return Err(ErrorCategory::TransferStateError);
        };
        if r.domain == Domain::Discarded {
            return Ok(());
        }
        if r.sealed != Some(unit) {
            return Err(ErrorCategory::TransferStateError);
        }
        r.escrow = None;
        self.change_owner(region, Domain::Discarded);
        Ok(())
    }
}

impl Roots for AuthorityTables {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in self.regions.values_mut() {
            visitor(&mut entry.control);
            if !entry.unit.is_null() {
                visitor(&mut entry.unit);
            }
        }
        // Range targets and shared storages of live grants (ADR-018 B.2).
        self.grants.trace(visitor);
        // The storages of the access queues (ADR-019 I.2).
        self.access_queues.trace(visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    fn ctx(pid: u64, home: Tag) -> AuthorityContext {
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
    fn the_numbers_go_on_beyond_32_bits() {
        // ADR-018 G.3: no number is given twice, and region 0 stays the shared one.
        let mut t = AuthorityTables::new();
        let mine = t.create_region(Domain::Process(1));
        let old = t.register_range(1, mine, 0x50, 9, 0, 1).unwrap();
        t.unregister(1, old).unwrap();
        let last = u64::from(u32::MAX);
        (t.next_region, t.next_footprint, t.next_unit) = (last, last, last);
        for number in [last, last + 1, last + 2] {
            let region = t.create_region(Domain::Process(2));
            let first = 2 * (number - last) as u32;
            let footprint = t.register_range(1, mine, 0x50, 9, first, 1).unwrap();
            let unit = t.seal(2, region).unwrap();
            assert_eq!((region.0, footprint.0, unit.0), (number, number, number));
            assert!(t.footprint_is_valid(footprint));
            assert_eq!(t.discard(region, unit), Ok(()));
        }
        assert_eq!(t.region(RegionId(0)).unwrap().domain, Domain::Shared);
        assert_eq!(t.region(mine).unwrap().domain, Domain::Process(1));
        assert!(!t.footprint_is_valid(old), "it has ended");
        // The end of the numbers is an assertion's.
        t.next_region = NUMBER_LIMIT - 1;
        assert_eq!(t.create_region(Domain::Process(3)).0, NUMBER_LIMIT - 1);
        let beyond = std::panic::AssertUnwindSafe(|| t.create_region(Domain::Process(3)));
        assert!(std::panic::catch_unwind(beyond).is_err());
    }

    #[test]
    fn the_bits_of_the_numbers_take_the_pages_that_have_one() {
        // A session on an image that has given out a million million footprints.
        let mut bits = PagedBits::default();
        let first = 1_000_000_000_000;
        for number in [first, first + 1, first + 4096, 3] {
            assert!(!bits.get(number));
            bits.set(number, true);
            assert!(bits.get(number));
        }
        assert_eq!(bits.0.len(), 3, "pages");
        assert!(!bits.get(first - 1) && !bits.get(first + 2) && !bits.get(first + 4095));
        bits.set(first, false);
        bits.set(7 * first, false);
        assert_eq!((bits.get(first), bits.get(first + 1)), (false, true));
        assert_eq!(bits.0.len(), 3, "a cleared bit takes none");
    }

    #[test]
    fn restored_regions_keep_their_tags_and_retired_ones_grant_nothing() {
        // ADR-017 H: the ids and tags of a saved image are retired, the actor regions restored
        // with their root tags; nothing issued later collides with either.
        let mut saved = AuthorityTables::new();
        let process = saved.create_region(Domain::Process(3));
        let home = saved.create_region(Domain::Actor(actor(0)));
        let (process_tag, home_tag) = (saved.root_tag(process), saved.root_tag(home));
        let (regions, next) = (saved.next_region_id(), saved.next_tag());
        assert_eq!(saved.persistable_region(home), Ok(home_tag));
        let mut t = AuthorityTables::new();
        t.retire_regions(regions);
        let restored = t.restore_region(Domain::Actor(actor(0)), home_tag).unwrap();
        t.retire_tags(next);
        assert_eq!(t.root_tag(restored), home_tag);
        assert!(restored.0 >= regions, "restored regions take fresh ids");
        assert_eq!(t.region(process), None);
        assert_eq!(t.region_count(), 2, "the shared one and the restored one");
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
    fn regions_that_had_another_owner_are_found_by_the_one_they_have() {
        let mut t = AuthorityTables::new();
        let (sender, first, second) = (
            Domain::Process(3),
            Domain::Actor(actor(7)),
            Domain::Actor(actor(8)),
        );
        let none = RegionId(u64::MAX);
        let own = t.create_region(sender);
        let given = t.create_region(sender);
        let unit = t.seal(3, given).unwrap();
        t.note_held_outside(given, true);
        assert_eq!(t.regions_held_outside(sender, &none.into()), [given]);
        assert_eq!(t.regions_held_outside(sender, &given.into()), []);
        // By a message, and by a claim.
        t.transfer_to(given, unit, 3, first).unwrap();
        assert_eq!(t.regions_held_outside(sender, &none.into()), []);
        assert_eq!(t.regions_held_outside(first, &none.into()), [given]);
        let turn =
            AuthorityContext::for_turn(9, given, SubdivisionId(t.root_tag(given).0), actor(7));
        t.publish_escrow(given, unit, &turn, EndpointId(1)).unwrap();
        assert_eq!(t.regions_held_outside(first, &none.into()), []);
        t.claim_escrow(given, unit, second).unwrap();
        assert_eq!(t.regions_held_outside(second, &none.into()), [given]);
        // What its owner has gone through there counts half after an answer in vain.
        t.note_gone_through(given, 10);
        t.note_asked(given, true);
        t.note_gone_through(given, 10);
        assert_eq!(t.gone_through(&[own, given]), 5);
        // Nobody else has anything of it: it is found no more. Nor is one that retires.
        t.note_asked(given, false);
        assert_eq!(t.regions_held_outside(second, &none.into()), []);
        t.note_held_outside(given, true);
        assert!(t.retire_region(given));
        assert_eq!(t.regions_held_outside(second, &none.into()), []);
    }

    #[test]
    fn a_region_that_had_another_owner_changes_its_owner_without_allocating() {
        // §27.6.8: a process that ends gives back what it has not claimed, and nothing may fail there. Three regions, so
        // that each is the first, the last or in between in a list.
        for order in [[0, 1, 2], [1, 0, 2], [2, 1, 0]] {
            let mut t = AuthorityTables::new();
            let none = RegionId(u64::MAX);
            let recipient = Domain::Process(4);
            let given = [(); 3].map(|()| {
                let region = t.create_region(Domain::Process(3));
                (region, t.seal(3, region).unwrap())
            });
            {
                let _zone = mt_core::NoAllocZone::enter();
                for (region, unit) in given {
                    t.note_held_outside(region, true);
                    t.publish_escrow(region, unit, 3, EndpointId(1)).unwrap();
                    t.claim_escrow(region, unit, recipient).unwrap();
                }
            }
            let mut left = given.map(|(region, _)| region).to_vec();
            for at in order {
                let (region, unit) = given[at];
                {
                    let _zone = mt_core::NoAllocZone::enter();
                    t.discard(region, unit).unwrap();
                }
                left.retain(|&other| other != region);
                let mut found = t.regions_held_outside(recipient, &none.into());
                found.sort_unstable_by_key(|region| region.0);
                assert_eq!(found, left);
            }
        }
    }

    #[test]
    fn a_unit_in_a_message_moves_into_the_actor_sealed() {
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
        assert_eq!(t.returned_since(tag, Access::Read), 0, "nothing moved");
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
        // §3.4.1, ADR-019 C.2: an attempt a turn of the actor runs takes the unit past the event.
        for op in [Access::Read, Access::Write] {
            assert!(t.returned_since(tag, op) > 0);
        }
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
        t.trace(Visit::Read, &mut |_| visited += 1);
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
    fn retired_tags_keep_their_verdicts_and_freed_footprints_their_validity() {
        // ADR-018 A.7, G.3: retirement removes the records and keeps one bit per tag (the kind of
        // its former owner) and one per footprint id (its validity), so no verdict and no
        // descriptor answer changes, and nothing is issued twice.
        let mut t = AuthorityTables::new();
        let process = t.create_region(Domain::Process(7));
        let actor_region = t.create_region(Domain::Actor(actor(3)));
        let (ptag, atag) = (t.root_tag(process), t.root_tag(actor_region));
        let root = SubdivisionId(ptag.0);
        let (child, child_fp) = t.register_subregion(7, root).unwrap();
        let range = t.register_range(7, process, 0xAB, 4, 0, 2).unwrap();
        let gone = t.register_range(7, process, 0xAB, 4, 2, 2).unwrap();
        t.unregister(7, gone).unwrap();
        let union = t.create_union(process, &[child_fp, range]).unwrap();
        let owner = ctx(7, ptag);
        let turn = AuthorityContext::for_turn(8, actor_region, SubdivisionId(atag.0), actor(3));
        let before = |t: &AuthorityTables| {
            [ptag, child.tag(), atag].map(|tag| {
                (
                    t.check(&owner, tag, Access::Read),
                    t.check(&turn, tag, Access::Read),
                    t.is_sealed(tag),
                )
            })
        };
        let verdicts = before(&t);
        let validity = [child_fp, range, gone, union].map(|f| t.footprint_is_valid(f));
        assert_eq!(validity, [true, true, false, true]);
        let (regions, tags, footprints) = (t.next_region_id(), t.next_tag(), t.next_footprint_id());
        assert_eq!(t.retired_tag_kind(ptag), None, "a live tag is not retired");
        assert!(t.retire_region(process) && t.retire_region(actor_region));
        assert!(!t.retire_region(process), "once");
        assert!(
            !t.retire_region(t.shared_region()),
            "only process and actor regions retire"
        );
        // The verdicts the owner had are gone with it; nobody else's change.
        assert_eq!(
            t.check(&owner, ptag, Access::Read),
            Err(AccessFault::Ownership)
        );
        assert_eq!(before(&t)[1].1, verdicts[1].1);
        assert_eq!(before(&t).map(|v| v.2), verdicts.map(|v| v.2), "isSealed");
        assert_eq!(
            [child_fp, range, gone, union].map(|f| t.footprint_is_valid(f)),
            validity,
            "every footprint answers as before"
        );
        assert_eq!(t.footprint(range), None, "the record is freed");
        assert_eq!(t.retired_tag_kind(ptag), Some(RetiredKind::Process));
        assert_eq!(t.retired_tag_kind(child.tag()), Some(RetiredKind::Process));
        assert_eq!(t.retired_tag_kind(atag), Some(RetiredKind::Actor));
        assert_eq!(t.region_of_tag(ptag), None);
        assert_eq!(t.region(process), None);
        assert_eq!(t.region_count(), 1, "the live regions: the shared one");
        assert_eq!(
            (t.next_region_id(), t.next_tag(), t.next_footprint_id()),
            (regions, tags, footprints),
            "the marks stay"
        );
        let fresh = t.create_region(Domain::Process(9));
        assert!(
            fresh.0 >= regions && t.root_tag(fresh).0 >= tags,
            "an id never reissued, a tag not before a census proves it absent (ADR-022 J row 5)"
        );
        // A freed footprint keeps its validity; an id never issued is invalid.
        let mut u = AuthorityTables::new();
        let r = u.create_region(Domain::Process(1));
        let kept = u.register_range(1, r, 1, 3, 0, 1).unwrap();
        assert!(u.free_footprint(kept) && !u.free_footprint(kept));
        assert!(u.footprint_is_valid(kept));
        assert!(!u.footprint_is_valid(FootprintId(u.next_footprint_id())));
        // A restored image's retired tags have no record and read as a process's (ADR-017 H).
        let mut restored = AuthorityTables::new();
        restored.retire_tags(40);
        assert_eq!(restored.next_tag(), 40);
        assert_eq!(restored.subdivision(Tag(30)), None);
        assert_eq!(
            restored.retired_tag_kind(Tag(30)),
            Some(RetiredKind::Process)
        );
        assert_eq!(restored.retired_tag_kind(Tag(40)), None, "not issued yet");
        assert_eq!(restored.retired_tag_kind(Tag::VALUE), None, "reserved");
    }

    #[test]
    fn the_tag_budget_counts_tags_issued_and_credits_held() {
        // ADR-018 G.3, D.2: 2^32 - 3 tags per image lineage (u32::MAX is the caches' empty
        // marker); admissions secure credits against what is left.
        let mut t = AuthorityTables::new();
        let budget = t.tag_budget();
        assert_eq!(budget.limit, u32::MAX - 2);
        assert_eq!(
            (budget.issued, budget.credits),
            (1, 0),
            "the shared region's tag"
        );
        t.create_region(Domain::Process(1));
        assert_eq!(t.tag_budget().issued, 2);
        assert_eq!(t.reserve_tag_credits(5), Ok(()));
        assert_eq!(t.tag_budget().credits, 5);
        assert_eq!(t.tag_budget().available(), budget.limit - 2 - 5);
        t.return_tag_credits(2);
        t.return_tag_credits(10);
        assert_eq!(t.tag_budget().credits, 0, "saturates");
        // A lineage near its end refuses before any effect.
        t.retire_tags(TAG_LIMIT - 3);
        assert_eq!(t.tag_budget().available(), 3);
        assert_eq!(
            t.reserve_tag_credits(4),
            Err(TagSpaceExhausted {
                requested: 4,
                available: 3
            })
        );
        assert_eq!(t.tag_budget().credits, 0);
        assert_eq!(t.reserve_tag_credits(3), Ok(()));
        assert_eq!(t.tag_budget().available(), 0);
        assert!(
            TagSpaceExhausted {
                requested: 1,
                available: 0
            }
            .to_string()
            .contains("exhausted")
        );
    }

    #[test]
    fn run_time_creation_spends_the_budget_or_a_credit() {
        // ADR-018 G.3 (WS-A7): creation without a credit takes what the credits leave and is
        // refused before any effect once nothing is left; creation from a credit cannot fail and
        // leaves the available tags unchanged; a subregion's registration takes a tag too.
        let mut t = AuthorityTables::new();
        let owner = t.try_create_region(Domain::Process(1)).unwrap();
        let root = SubdivisionId(t.root_tag(owner).0);
        t.retire_tags(TAG_LIMIT - 3);
        assert_eq!(t.tag_budget().available(), 3);
        assert_eq!(t.reserve_tag_credits(2), Ok(()));
        let before = (t.next_region_id(), t.next_tag(), t.region_count());
        let free = t.try_create_region(Domain::Process(2)).unwrap();
        assert_eq!(t.tag_budget().available(), 0);
        assert_eq!(
            t.try_create_region(Domain::Process(2)),
            Err(TagSpaceExhausted {
                requested: 1,
                available: 0
            }),
            "two credits are held"
        );
        assert_eq!(
            t.register_subregion(1, root),
            Err(ErrorCategory::ResourceFailure),
            "a subregion takes a tag"
        );
        assert_eq!(
            (t.next_region_id(), t.next_tag(), t.region_count()),
            (before.0 + 1, before.1 + 1, before.2 + 1),
            "only the first creation took effect"
        );
        let a = t.create_region_from_credit(Domain::Process(3));
        let b = t.create_region_from_credit(Domain::Actor(actor(1)));
        assert_eq!(t.tag_budget().credits, 0);
        assert_eq!(t.tag_budget().available(), 0);
        assert_eq!(t.next_tag(), TAG_LIMIT, "the lineage's last tag");
        assert!(t.owns(3, a) && t.region(b).is_some() && t.owns(2, free));
        // An ownership refusal still comes first.
        assert_eq!(
            t.register_subregion(2, root),
            Err(ErrorCategory::OwnershipError)
        );
    }

    #[test]
    fn an_unregistered_footprints_record_is_freed() {
        // ADR-018 G.3: `unregister:` frees the record at once; the id answers invalid, a union
        // over it turns invalid, the subregion's members keep its (now invalid) subdivision.
        let mut t = AuthorityTables::new();
        let r = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(r).0);
        let (sub, sub_fp) = t.register_subregion(1, root).unwrap();
        let range = t.register_range(1, r, 9, 4, 0, 1).unwrap();
        let union = t.create_union(r, &[sub_fp, range]).unwrap();
        assert_eq!(t.unregister(1, sub_fp), Ok(()));
        assert_eq!(t.footprint(sub_fp), None, "freed");
        assert!(!t.footprint_is_valid(sub_fp) && !t.footprint_is_valid(union));
        assert!(t.footprint_is_valid(range));
        assert!(!t.subdivision(sub.tag()).unwrap().valid);
        assert_eq!(
            t.unregister(1, sub_fp),
            Err(ErrorCategory::InvalidFootprint)
        );
        assert!(t.next_footprint_id() > union.0, "never reissued");
    }

    #[test]
    fn the_ranges_of_a_storage_are_its_managers() {
        // §4.13.3 to §4.13.5, §4.14.1, §4.14.4: a batch takes ids that follow one another; a common
        // cell is a conflict, an empty range has none, and another storage with the same hash is
        // no conflict; any turn of the managing actor unregisters, and nobody else.
        let mut t = AuthorityTables::new();
        let manager = Domain::Actor(actor(3));
        let turn = |pid| Principal {
            pid,
            actor: Some(actor(3)),
        };
        let ids = [(0, 2), (4, 0), (2, 3)];
        let first = t.register_storage_ranges(0x50, manager, &ids);
        let [a, empty, c] = [0, 1, 2].map(|i| FootprintId(first.0 + i));
        assert_eq!(t.next_footprint_id(), first.0 + 3);
        assert!([a, empty, c].iter().all(|&id| t.footprint_is_valid(id)));
        let conflict =
            |t: &AuthorityTables, range| t.storage_range_conflict(0x50, range, &mut |_| true);
        assert_eq!(conflict(&t, (1, 1)), Some(a));
        assert_eq!(conflict(&t, (4, 6)), Some(c));
        assert_eq!(conflict(&t, (5, 1)), None);
        assert_eq!(conflict(&t, (3, 0)), None);
        assert_eq!(t.storage_range_conflict(0x50, (0, 9), &mut |_| false), None);
        assert_eq!(t.storage_range_conflict(0x51, (0, 9), &mut |_| true), None);
        for stranger in [
            Principal::process(7),
            Principal {
                pid: 7,
                actor: Some(actor(4)),
            },
        ] {
            assert_eq!(
                t.unregister(stranger, a),
                Err(ErrorCategory::OwnershipError)
            );
        }
        assert!(t.footprint_is_valid(a));
        assert_eq!(t.unregister(turn(8), a), Ok(()));
        assert!(!t.footprint_is_valid(a) && t.footprint_is_valid(c));
        assert_eq!(conflict(&t, (1, 1)), None);
        assert!(t.footprint(a).is_none(), "the record is freed");
        assert_eq!(
            t.unregister(turn(9), a),
            Err(ErrorCategory::InvalidFootprint)
        );
    }

    #[test]
    fn the_footprints_of_a_storage_go_with_its_manager() {
        // ADR-018 G.3: no region retires with them. Each id keeps its answer, and what another
        // process manages stays.
        let mut t = AuthorityTables::new();
        let (ended, other) = (Domain::Process(7), Domain::Process(8));
        let whole = t.shared_storage_footprint(0x50, ended);
        let range = t.register_storage_ranges(0x50, ended, &[(0, 1), (1, 1)]);
        let unregistered = FootprintId(range.0 + 1);
        t.unregister(7, unregistered).unwrap();
        // A union goes with its parts, one of an unregistered range is none.
        let union = t.create_storage_union(ended, &[range]).unwrap();
        assert_eq!(
            t.create_storage_union(ended, &[range, unregistered]),
            Err(ErrorCategory::InvalidFootprint)
        );
        let kept = t.register_storage_ranges(0x50, other, &[(0, 1)]);
        let by_actor = t.shared_storage_footprint(0x51, Domain::Actor(actor(1)));
        assert_eq!(t.storage_managers(&[5, 7], false), [ended]);
        assert_eq!(
            t.storage_managers(&[], true),
            [Domain::Actor(actor(1))],
            "the caller judges the actors"
        );
        assert_eq!(
            t.retire_storage_footprints(ended),
            3,
            "one was freed before"
        );
        assert!(
            [whole, range, union]
                .iter()
                .all(|&id| t.footprint(id).is_none())
        );
        assert_eq!(
            [whole, range, union, unregistered].map(|id| t.footprint_is_valid(id)),
            [true, true, true, false]
        );
        assert_eq!(
            t.storage_range_conflict(0x50, (0, 2), &mut |_| true),
            Some(kept)
        );
        assert!(t.footprint(by_actor).is_some());
        assert_eq!(t.retire_storage_footprints(ended), 0);
        assert!(t.storage_managers(&[7], false).is_empty());
    }

    #[test]
    fn what_is_kept_for_a_whole_storage_goes_with_its_manager() {
        // §4.14.1, ADR-018 G.3: one for a hash and a manager, the last that was kept.
        let mut t = AuthorityTables::new();
        let (one, two) = (Domain::Process(7), Domain::Process(8));
        let ids = [one, one, two].map(|manager| t.shared_storage_footprint(0x50, manager));
        assert_eq!(t.whole_storage(0x50, one), None);
        t.keep_whole_storage(0x50, one, ids[0]);
        t.keep_whole_storage(0x50, two, ids[2]);
        assert_eq!(t.whole_storage(0x50, one), Some(ids[0]));
        // Another storage with that hash comes when the first has died, whose footprint ends.
        t.keep_whole_storage(0x50, one, ids[1]);
        assert!(t.footprint(ids[0]).is_none() && !t.footprint_is_valid(ids[0]));
        for _ in 0..2 {
            assert_eq!(t.whole_storage(0x50, one), Some(ids[1]));
            assert!(t.footprint_is_valid(ids[1]));
            t.keep_whole_storage(0x50, one, ids[1]);
        }
        assert_eq!(t.retire_storage_footprints(one), 1);
        assert_eq!(t.whole_storage(0x50, one), None);
        assert_eq!(t.whole_storage(0x50, two), Some(ids[2]));
    }

    #[test]
    fn the_footprints_of_a_saved_image_are_never_issued_again() {
        // ADR-017 H, §4.13.4: no registration lives on in an image, so that every id the saving
        // session issued is invalid, whatever is registered later.
        let mut t = AuthorityTables::new();
        t.retire_footprints(3);
        assert!((0..4).all(|id| !t.footprint_is_valid(FootprintId(id))));
        let id = t.register_storage_ranges(0x50, Domain::Process(1), &[(0, 1)]);
        assert_eq!(id, FootprintId(3));
        t.retire_footprints(2);
        assert_eq!(t.next_footprint_id(), 4, "the mark never falls");
    }

    #[test]
    fn a_manager_is_named_by_one_integer() {
        // §4.14.4: the slots of a storage and of its control name a process or an actor.
        let actors = [ActorId::new(0, 0), ActorId::new(9, 4)].map(Domain::Actor);
        for domain in [Domain::Process(1), Domain::Process(1 << 40)]
            .into_iter()
            .chain(actors)
        {
            let payload = domain.manager_payload().expect("a payload");
            assert_eq!(Domain::from_manager_payload(payload), Some(domain));
            assert!(Oop::small_integer(payload).is_some());
            assert_eq!(payload < 0, matches!(domain, Domain::Actor(_)));
        }
        assert_eq!(Domain::Shared.manager_payload(), None);
    }

    #[test]
    fn a_retirement_batch_retires_the_owners_regions_together() {
        // ADR-018 G.3: the candidates of forgotten processes and of actors, then one batch; the
        // footprints of every retired region are freed in one pass with their validity, and
        // regions that may not retire stay. A forgotten owner's sealed region retires with the
        // others (WS-A7, slice A7.4: only its owner could have unsealed it).
        let mut t = AuthorityTables::new();
        let home = t.create_region(Domain::Process(5));
        let made = t.create_region(Domain::Process(5));
        let other = t.create_region(Domain::Process(6));
        let sealed = t.create_region(Domain::Process(5));
        t.seal(5, sealed).unwrap();
        let turn_home = t.create_region(Domain::Actor(actor(2)));
        let live_actor = t.create_region(Domain::Actor(actor(3)));
        let root = SubdivisionId(t.root_tag(made).0);
        let (sub, sub_fp) = t.register_subregion(5, root).unwrap();
        let range = t.register_range(5, made, 7, 4, 0, 2).unwrap();
        let union = t.create_union(made, &[sub_fp, range]).unwrap();
        let kept = t.register_range(6, other, 8, 4, 0, 2).unwrap();
        let mut candidates = t.retirement_candidates(&[3, 5, 9], false);
        candidates.sort_by_key(|(r, _)| *r);
        assert_eq!(
            candidates,
            vec![
                (home, Domain::Process(5)),
                (made, Domain::Process(5)),
                (sealed, Domain::Process(5))
            ],
            "the other process's region stays"
        );
        let mut with_actors = t.retirement_candidates(&[], true);
        with_actors.sort_by_key(|(r, _)| *r);
        assert_eq!(
            with_actors,
            vec![
                (turn_home, Domain::Actor(actor(2))),
                (live_actor, Domain::Actor(actor(3)))
            ]
        );
        let tags = [
            t.root_tag(home),
            t.root_tag(made),
            sub.tag(),
            t.root_tag(turn_home),
        ];
        assert_eq!(
            t.retire(
                &[
                    home,
                    made,
                    sealed,
                    turn_home,
                    RegionId(999),
                    t.shared_region()
                ],
                &mut Vec::new()
            ),
            4,
            "the unknown and shared regions are skipped"
        );
        assert_eq!(t.retire(&[home], &mut Vec::new()), 0, "once");
        assert_eq!(
            tags.map(|tag| t.retired_tag_kind(tag)),
            [
                Some(RetiredKind::Process),
                Some(RetiredKind::Process),
                Some(RetiredKind::Process),
                Some(RetiredKind::Actor)
            ]
        );
        for id in [sub_fp, range, union] {
            assert_eq!(t.footprint(id), None, "freed");
            assert!(t.footprint_is_valid(id), "valid when freed");
        }
        assert!(
            t.footprint(kept).is_some(),
            "another region's footprint stays"
        );
        assert!(t.region(sealed).is_none() && t.region(other).is_some());
        assert_eq!(
            t.region_is_sealed(sealed),
            Some(true),
            "its descriptor answers as before"
        );
        assert!(t.region(live_actor).is_some());
        assert_eq!(t.region_count(), 3, "shared, other, the live actor's");
    }

    #[test]
    fn later_slice_stubs_answer_their_failure_categories() {
        let mut t = AuthorityTables::new();
        let a = t.create_region(Domain::Process(1));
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
        let endpoint = Endpoint {
            state: EndpointState::Pending,
            recipient: Domain::Escrow,
            unit: UnitId(1),
        };
        assert_eq!(endpoint.state, EndpointState::Pending);
        assert_eq!(TransferUnit { region: a }.region, a);
    }

    #[test]
    fn sealed_units_and_discards_retire_keeping_every_answer() {
        // ADR-018 G.3 (WS-A7, slice A7.4): a region its owner left sealed and a managed discard
        // retire too — the caller vouches that the owner is gone —, each tag keeping its kind
        // (process, actor, discard) and its sealed bit and each region id its sealed bit, so the
        // barrier, `is_sealed`, `retired_tag_kind` (the boundary engine's classification) and a
        // descriptor's `isSealed` answer as before. An escrowed unit and the shared region do not
        // retire; a region a restore retired owns no subdivision.
        let mut t = AuthorityTables::new();
        let sealed = t.create_region(Domain::Process(7));
        let sealed_actor = t.create_region(Domain::Actor(actor(3)));
        let discarded = t.create_region(Domain::Process(8));
        let escrowed = t.create_region(Domain::Process(9));
        let plain = t.create_region(Domain::Process(7));
        let tags = [sealed, sealed_actor, discarded, escrowed, plain].map(|r| t.root_tag(r));
        let (child, _) = t.register_subregion(7, SubdivisionId(tags[0].0)).unwrap();
        t.seal(7, sealed).unwrap();
        let turn = Principal {
            pid: 5,
            actor: Some(actor(3)),
        };
        t.seal(turn, sealed_actor).unwrap();
        let unit = t.seal(8, discarded).unwrap();
        t.discard(discarded, unit).unwrap();
        let escrow_unit = t.seal(9, escrowed).unwrap();
        t.publish_escrow(escrowed, escrow_unit, 9, EndpointId(1))
            .unwrap();
        let stranger = ctx(42, Tag(FIRST_DYNAMIC_TAG));
        let answers = |t: &AuthorityTables| {
            [tags[0], child.tag(), tags[1], tags[2], tags[3], tags[4]]
                .map(|tag| (t.check(&stranger, tag, Access::Read), t.is_sealed(tag)))
        };
        let before = answers(&t);
        let descriptors = |t: &AuthorityTables| {
            [sealed, sealed_actor, discarded, escrowed, plain].map(|r| t.region_is_sealed(r))
        };
        assert_eq!(
            descriptors(&t),
            [Some(true), Some(true), Some(true), Some(true), Some(false)]
        );
        // The batch: the owners of `sealed`, `discarded`, `escrowed` and `plain` are gone, and
        // so is the actor; every managed discard is a candidate whoever owned it.
        let mut ids: Vec<RegionId> = t
            .retirement_candidates(&[7, 8, 9], true)
            .iter()
            .map(|&(r, _)| r)
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            vec![sealed, sealed_actor, discarded, plain],
            "every one but the escrowed unit"
        );
        assert_eq!(t.retire(&ids, &mut Vec::new()), 4);
        assert_eq!(
            answers(&t),
            before,
            "the barrier and is_sealed answer as before"
        );
        assert_eq!(
            descriptors(&t),
            [Some(true), Some(true), Some(true), Some(true), Some(false)],
            "a descriptor answers as before"
        );
        assert_eq!(
            t.region_is_sealed(RegionId(t.next_region_id())),
            None,
            "never issued"
        );
        assert_eq!(
            [tags[0], child.tag(), tags[1], tags[2], tags[4]].map(|tag| t.retired_tag_kind(tag)),
            [
                Some(RetiredKind::Process),
                Some(RetiredKind::Process),
                Some(RetiredKind::Actor),
                Some(RetiredKind::Discarded),
                Some(RetiredKind::Process),
            ]
        );
        assert!(t.region(escrowed).is_some(), "an escrowed unit stays");
        assert_eq!(
            t.region_count(),
            2,
            "the shared region and the escrowed unit"
        );
        assert_eq!(
            t.discard(discarded, unit),
            Ok(()),
            "a discard of a retired discard is a no-op, as it was"
        );
        // A restore's retired ids are in no table: each is an issued one of a region that is not sealed.
        let mut u = AuthorityTables::new();
        u.retire_regions(1 << 40);
        let live = u.create_region(Domain::Process(1));
        assert_eq!((live.0, u.region_count()), (1 << 40, 2));
        let retired = RegionId(3);
        assert_eq!(u.region(retired), None);
        assert_eq!(u.retire(&[retired], &mut Vec::new()), 0);
        assert_eq!(u.region_of_tag(u.root_tag(live)), Some(live));
        assert_eq!(u.region_is_sealed(retired), Some(false));
    }

    #[test]
    fn a_shared_region_is_managed_by_its_creator_and_owned_by_nobody() {
        // ADR-019 J.1, J.6, J.8 (§4.14.5): a shared region of ordinary objects belongs to the
        // shared domain; its manager — the creating process, or any turn of the creating actor —
        // holds the structural authority (registration, whole-region footprints, lending), nobody
        // owns it, it never seals, retires or travels in an image, and region 0 has no manager.
        let mut t = AuthorityTables::new();
        assert_eq!(t.live_shared_region(), None);
        let budget = t.tag_budget().issued;
        let region = t.try_create_shared_region(Principal::process(3)).unwrap();
        assert_eq!(
            t.tag_budget().issued,
            budget + 1,
            "its tag comes from the budget"
        );
        assert_eq!(t.region(region).unwrap().domain, Domain::Shared);
        assert!(t.is_shared_region(region) && !t.is_shared_region(t.shared_region()));
        assert_eq!(t.shared_region_of_tag(t.root_tag(region)), Some(region));
        assert_eq!(t.shared_region_of_tag(Tag(IMAGE_SHARED_TAG)), None);
        assert_eq!(t.live_shared_region(), Some(region));
        assert_eq!(t.manager_of(region), Some(Principal::process(3)));
        assert!(t.manages(3, region) && !t.manages(4, region));
        assert!(!t.owns(3, region), "the shared domain is nobody's");
        assert!(
            !t.manages(3, t.shared_region()),
            "region 0 has no manager (J.8)"
        );
        let root = SubdivisionId(t.root_tag(region).0);
        assert_eq!(
            t.register_subregion(4, root),
            Err(ErrorCategory::OwnershipError)
        );
        // J.3's lock-free filter holds the root's tag and every subregion's, never region 0's or
        // an owned region's (but by a collision of their bits).
        let (sub, _) = t.register_subregion(3, root).unwrap();
        assert!(t.shared_tags.may_contain(root.tag()) && t.shared_tags.may_contain(sub.tag()));
        assert!(!t.shared_tags.may_contain(Tag(IMAGE_SHARED_TAG)));
        let owned = t.create_region(Domain::Process(3));
        let (owned_sub, _) = t
            .register_subregion(3, SubdivisionId(t.root_tag(owned).0))
            .unwrap();
        assert!(!t.shared_tags.may_contain(t.root_tag(owned)));
        assert!(!t.shared_tags.may_contain(owned_sub.tag()));
        assert_eq!(
            t.whole_region_footprint(4, region),
            Err(ErrorCategory::OwnershipError)
        );
        // One record for the region, however often its manager asks (§4.13.4).
        let whole = t.whole_region_footprint(3, region).unwrap();
        assert_eq!(t.whole_region_footprint(3, region), Ok(whole));
        assert_ne!(t.whole_region_footprint(3, owned), Ok(whole));
        // Never a transfer unit, never retired, never in an image (J.6, J.8).
        assert_eq!(t.seal(3, region), Err(ErrorCategory::OwnershipError));
        assert!(!t.retire_region(region));
        assert_eq!(t.persistable_region(region), Err("a shared region"));
        // An actor's turn creates one its actor manages, whichever turn asks.
        let turn = Principal {
            pid: 5,
            actor: Some(actor(2)),
        };
        let managed = t.try_create_shared_region(turn).unwrap();
        assert!(t.manages(
            Principal {
                pid: 6,
                actor: Some(actor(2))
            },
            managed
        ));
        assert!(
            !t.manages(5, managed),
            "the turn's process alone is not the actor"
        );
    }
}

/// The sorted range index of ADR-021 E.4 (e) (slice A11.1).
#[cfg(test)]
mod range_index_tests {
    use super::*;

    const HASH: u32 = 0xABCD;

    fn region() -> (AuthorityTables, RegionId) {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        (t, region)
    }

    /// `range_conflict` of the one object whose hash is `HASH`, every candidate confirmed.
    fn conflict(
        t: &AuthorityTables,
        region: RegionId,
        first: u32,
        len: u32,
    ) -> Option<FootprintId> {
        t.range_conflict(region, HASH, first, len, &mut |_| true)
    }

    #[test]
    fn the_index_answers_the_overlapping_neighbour_and_nothing_else() {
        let (mut t, region) = region();
        let a = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        let b = t.register_range(1, region, HASH, 100, 20, 10).unwrap();
        assert_eq!(conflict(&t, region, 5, 2), Some(a));
        assert_eq!(conflict(&t, region, 9, 1), Some(a));
        assert_eq!(
            conflict(&t, region, 10, 10),
            None,
            "touching ranges are disjoint"
        );
        assert_eq!(conflict(&t, region, 15, 10), Some(b));
        assert_eq!(conflict(&t, region, 25, 10), Some(b));
        assert_eq!(conflict(&t, region, 30, 10), None);
        assert_eq!(
            conflict(&t, region, 5, 0),
            None,
            "a zero-length range strictly inside: no common slot (§4.13.4)"
        );
        assert_eq!(
            conflict(&t, region, 10, 0),
            None,
            "a zero-length range at the end"
        );
        assert_eq!(
            conflict(&t, region, 0, 0),
            None,
            "a zero-length range at the start"
        );
        assert_eq!(
            conflict(&t, region, 0, 30),
            Some(a),
            "a range covering both"
        );
        // Another object of the region, by another hash, conflicts with nothing of this one.
        assert_eq!(
            t.range_conflict(region, HASH + 1, 0, 100, &mut |_| true),
            None
        );
        assert_eq!(
            t.ranges_of_object(region, HASH),
            vec![(a, 0, 10), (b, 20, 10)],
            "in slot order"
        );
        assert!(t.ranges_of_object(region, HASH + 1).is_empty());
        assert!(t.ranges_of_object(RegionId(7), HASH).is_empty());
    }

    #[test]
    fn a_zero_length_range_at_a_slot_hides_no_positive_range_there() {
        // The predecessor walk stops at a same-object range that ends before the new one only
        // when it has a length: [10, 10) registered after [10, 20) must not hide it.
        let (mut t, region) = region();
        let positive = t.register_range(1, region, HASH, 100, 10, 10).unwrap();
        let empty = t.register_range(1, region, HASH, 100, 10, 0).unwrap();
        assert!(empty.0 > positive.0);
        assert_eq!(conflict(&t, region, 10, 5), Some(positive));
        assert_eq!(conflict(&t, region, 12, 1), Some(positive));
        assert_eq!(conflict(&t, region, 0, 10), None);
    }

    #[test]
    fn a_registered_zero_length_range_overlaps_nothing_and_hides_nothing() {
        // §4.13.4 "Empty footprints": [5, 5) registered inside [0, 10) conflicts with no range,
        // whichever comes first, nor does a second one at its position; and the walk over the
        // predecessors of a later slot goes on past them to the range that does overlap.
        let (mut t, region) = region();
        let empty = t.register_range(1, region, HASH, 100, 5, 0).unwrap();
        assert_eq!(conflict(&t, region, 0, 10), None, "a range around it");
        let around = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        assert_eq!(conflict(&t, region, 5, 0), None);
        let second = t.register_range(1, region, HASH, 100, 5, 0).unwrap();
        assert_eq!(conflict(&t, region, 7, 1), Some(around));
        assert_eq!(conflict(&t, region, 5, 1), Some(around));
        assert_eq!(
            t.ranges_of_object(region, HASH),
            vec![(around, 0, 10), (empty, 5, 0), (second, 5, 0)]
        );
    }

    #[test]
    fn a_colliding_objects_ranges_are_skipped_and_the_true_conflict_still_found() {
        // Two objects with the same identity hash: the caller tells them apart by their
        // descriptors. The colliding object's range is skipped past, and the real object's range
        // behind it is still found.
        let (mut t, region) = region();
        let mine = t.register_range(1, region, HASH, 100, 0, 100).unwrap();
        let other = t.register_range(1, region, HASH, 100, 50, 2).unwrap();
        let mut only_mine = |id: FootprintId| id == mine;
        assert_eq!(
            t.range_conflict(region, HASH, 55, 3, &mut only_mine),
            Some(mine),
            "the colliding [50, 52) is skipped, [0, 100) found behind it"
        );
        assert_eq!(
            t.range_conflict(region, HASH, 51, 1, &mut |id| id == other),
            Some(other)
        );
        let mut nobody = |_: FootprintId| false;
        assert_eq!(t.range_conflict(region, HASH, 51, 1, &mut nobody), None);
    }

    #[test]
    fn invalidating_freeing_unregistering_and_retiring_leave_the_index() {
        let (mut t, region) = region();
        let a = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        assert_eq!(conflict(&t, region, 0, 10), Some(a));
        t.invalidate(a);
        assert_eq!(
            conflict(&t, region, 0, 10),
            None,
            "an invalid range blocks nothing"
        );
        assert!(t.ranges_of_object(region, HASH).is_empty());
        let b = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        assert_eq!(conflict(&t, region, 0, 10), Some(b));
        assert_eq!(t.unregister(1, b), Ok(()));
        assert_eq!(conflict(&t, region, 0, 10), None);
        let c = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        assert!(t.free_footprint(c));
        assert_eq!(conflict(&t, region, 0, 10), None);
        let d = t.register_range(1, region, HASH, 100, 0, 10).unwrap();
        assert_eq!(conflict(&t, region, 0, 10), Some(d));
        assert!(t.retire_region(region));
        assert_eq!(conflict(&t, region, 0, 10), None);
        assert!(t.ranges_of_object(region, HASH).is_empty());
    }

    #[test]
    fn a_registration_asks_about_one_neighbour_however_many_there_are() {
        // ADR-021 E.4 (e): the disjointness test reads the neighbours of the new range and not the
        // others. It asks `same_object` about every range with a length that it comes past, but for
        // the successor that ends it, so the questions count its steps, on any machine alike. The
        // ranges come in order, in reverse and scattered.
        for n in [1_000u32, 10_000] {
            let orders: [fn(u32, u32) -> u32; 3] =
                [|i, _| i, |i, n| n - 1 - i, |i, n| i * 7_919 % n];
            for (order, slot) in orders.iter().enumerate() {
                let (mut t, region) = region();
                for i in 0..n {
                    let first = slot(i, n);
                    let mut asked = 0;
                    let found = t.range_conflict(region, HASH, first, 1, &mut |_| {
                        asked += 1;
                        true
                    });
                    assert_eq!(found, None, "order {order}: slot {first} is free");
                    assert!(asked <= 1, "order {order}: {asked} of {i} ranges for one");
                    t.register_range(1, region, HASH, n, first, 1).unwrap();
                }
                assert_eq!(t.ranges_of_object(region, HASH).len(), n as usize);
                let mut asked = 0;
                let found = t.range_conflict(region, HASH, n / 2, 1, &mut |_| {
                    asked += 1;
                    true
                });
                assert!(found.is_some() && asked <= 2, "an overlap after {asked}");
            }
        }
    }
}

/// The census and the reissue of retired tags (ADR-022 J rows 5 and 6; slice WS-A12.3).
#[cfg(test)]
mod reissue_tests {
    use super::*;
    use crate::batch::SubdivisionBatch;
    use mt_core::Pid;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    /// What a full collection's census answers, 64 tags at a time, of a heap whose live objects
    /// carry the tags `carried` (`mt_heap::TagCensus::absent_mask`): every tag from the first
    /// dynamic one below `limit` but those.
    fn census(limit: u32, carried: &[u32]) -> impl Fn(u32) -> u64 + '_ {
        move |word| {
            (0..64u32).fold(0u64, |mask, i| {
                let tag = word * 64 + i;
                let absent = (FIRST_DYNAMIC_TAG..limit).contains(&tag) && !carried.contains(&tag);
                mask | (u64::from(absent) << i)
            })
        }
    }

    /// The context of `region`'s owner `pid`.
    fn owner(t: &AuthorityTables, pid: u64, region: RegionId) -> AuthorityContext {
        AuthorityContext::new(pid, region, SubdivisionId(t.root_tag(region).0))
    }

    #[test]
    fn a_retired_tag_is_reissued_only_after_a_census_proves_it_absent() {
        // ADR-022 J row 5: a retired tag awaits a census; one a live object carries — a retained
        // alias's — stays retired, census after census, and keeps failing for every principal;
        // one the census proves absent becomes free, and the next creation takes it, before the
        // high-water mark grows, with a fresh record: no parent, no child, no range grant, its new
        // region's.
        let mut t = AuthorityTables::new();
        assert_eq!(t.census_limit(), None, "nothing awaits a proof");
        let gone = t.create_region(Domain::Process(5));
        let kept = t.create_region(Domain::Process(6));
        let root = SubdivisionId(t.root_tag(gone).0);
        let (sub, _) = t.register_subregion(5, root).unwrap();
        let alias = t.root_tag(gone);
        let before = t.tag_budget();
        assert_eq!(t.retire(&[gone], &mut Vec::new()), 1);
        let mark = t.next_tag();
        assert_eq!(t.census_limit(), Some(mark));
        // Never before a proof: a creation takes the mark's next tag.
        let early = t.create_region(Domain::Process(7));
        assert_eq!(t.root_tag(early).0, mark);
        let mark = t.next_tag();
        // The census: a live object (the retained alias) carries the region's root tag.
        assert_eq!(t.reissue_absent(&census(mark, &[alias.0])), 1);
        assert_eq!(t.retired_tag_kind(alias), Some(RetiredKind::Process));
        assert_eq!(
            t.census_limit(),
            Some(mark),
            "the carried tag awaits the next census"
        );
        let budget = t.tag_budget();
        assert_eq!((budget.free, budget.reissued), (1, 1));
        assert_eq!(budget.held, before.held, "one tag issued, one freed");
        assert_eq!(budget.available(), before.available());
        // The free tag goes to the next creation, with a fresh record.
        let reborn = t.create_region(Domain::Process(8));
        assert_eq!(t.root_tag(reborn), sub.tag(), "the free tag first");
        assert_eq!(t.next_tag(), mark, "the mark does not grow");
        assert_eq!(
            t.subdivision(sub.tag()),
            Some(&Subdivision {
                region: reborn,
                parent: None,
                children: Vec::new(),
                kind: SubdivisionKind::Registered,
                range_grants: 0,
                valid: true,
                retired_children: 0,
                members: None,
                returned: ReturnPositions::default(),
            }),
            "a fresh record"
        );
        assert_eq!(t.retired_tag_kind(sub.tag()), None);
        assert_eq!(
            t.check(&owner(&t, 8, reborn), sub.tag(), Access::Write),
            Ok(())
        );
        let old = AuthorityContext::new(5, gone, root);
        assert_eq!(
            t.check(&old, sub.tag(), Access::Read),
            Err(AccessFault::Ownership),
            "its former owner holds nothing of it"
        );
        for ctx in [old, owner(&t, 8, reborn), owner(&t, 6, kept)] {
            for op in [Access::Read, Access::Write] {
                assert_eq!(
                    t.check(&ctx, alias, op),
                    Err(AccessFault::Ownership),
                    "the retained alias still fails"
                );
            }
        }
        assert_eq!(
            t.tag_budget().issued,
            before.issued + 2,
            "the reissued tag counted again"
        );
        // The alias gone, the next census frees the root tag too.
        assert_eq!(t.reissue_absent(&census(mark, &[])), 1);
        assert_eq!(t.census_limit(), None);
        assert_eq!(t.tag_budget().reissued, 2);
        let last = t.create_region(Domain::Process(9));
        assert_eq!(t.root_tag(last), alias, "issued again, after its proof");
    }

    #[test]
    fn an_ended_subregion_goes_with_its_last_member() {
        // §4.13.5, ADR-018's amendment on the members of an ended registration: once the last member has
        // been registered anew no object carries the tag, so the record goes. The tag is never issued
        // again, whatever a census says, for who had authority under it lives on. A thousand phases of two subregions leave no more to a loan of the whole region, which
        // goes through every subdivision beneath the root, than one.
        let mut t = AuthorityTables::new();
        let shared = t.try_create_shared_region(Principal::process(3)).unwrap();
        let owned = t.create_region(Domain::Process(3));
        for region in [shared, owned] {
            let root = SubdivisionId(t.root_tag(region).0);
            let before = t.subdivision_count();
            let register = |t: &mut AuthorityTables, members| {
                let (sub, id) = t.register_subregion(3, root).unwrap();
                t.note_members(sub, members);
                (sub, id)
            };
            let (old, id) = register(&mut t, 3);
            t.unregister(3, id).unwrap();
            t.members_leave(old.tag(), 1);
            t.members_leave(root.tag(), 1);
            assert!(
                t.is_direct_member(region, old.tag()),
                "two members carry it"
            );
            t.members_leave(old.tag(), 2);
            assert!(t.subdivision(old.tag()).is_none());
            // One without a member goes when it ends.
            let (hollow, id) = register(&mut t, 0);
            assert!(t.is_memberless(hollow));
            t.unregister(3, id).unwrap();
            assert!(t.subdivision(hollow.tag()).is_none());

            let mut phase = [register(&mut t, 2), register(&mut t, 2)];
            for _ in 0..1000 {
                for (_, id) in phase {
                    t.unregister(3, id).unwrap();
                }
                let next = [register(&mut t, 2), register(&mut t, 2)];
                // Each takes a member of either.
                for (sub, _) in [phase, phase].concat() {
                    t.members_leave(sub.tag(), 1);
                }
                phase = next;
                let beneath = &t.subdivision(root.tag()).unwrap().children;
                assert!(beneath.len() <= 5, "{beneath:?}");
            }
            assert_eq!(t.subdivision_count(), before + 2);
        }
        assert_eq!(t.census_limit(), None, "no tag awaits a census");
        let (mark, held) = (t.next_tag(), t.tag_budget().held);
        assert_eq!(t.reissue_absent(&census(mark, &[])), 0);
        assert!(held >= 4000 && t.tag_budget().held == held);
        let next = t.create_region(Domain::Process(4));
        assert_eq!(t.root_tag(next).0, mark, "a new tag");
        assert!(t.shared_subdivisions <= 4, "{}", t.shared_subdivisions);
        // The owned region's go with it: those two thousand, the three before them and what it has.
        assert_eq!(t.retire(&[owned], &mut Vec::new()), 1);
        let mark = t.next_tag();
        assert_eq!(t.reissue_absent(&census(mark, &[])), 2000 + 2 + 3);
    }

    #[test]
    fn the_mark_comes_down_over_free_tags_at_its_top() {
        // ADR-022 J row 5: free tags that reach the high-water mark lower it, so the census's
        // range and a saved image's mark stay at the highest tag held; the budget is unchanged.
        let mut t = AuthorityTables::new();
        let low = t.create_region(Domain::Process(1));
        let top = t.create_region(Domain::Process(2));
        let top_tag = t.root_tag(top);
        let before = t.tag_budget();
        assert_eq!(t.retire(&[top], &mut Vec::new()), 1);
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 1);
        assert_eq!(t.next_tag(), top_tag.0, "the mark comes down");
        let after = t.tag_budget();
        assert_eq!(
            (after.free, after.reissued, after.held),
            (0, 1, before.held - 1)
        );
        assert_eq!(after.available(), before.available() + 1);
        assert_eq!(t.retired_tag_kind(top_tag), None, "above the mark");
        let again = t.create_region(Domain::Process(3));
        assert_eq!(t.root_tag(again), top_tag);
        // A restore takes its own root tag, never a free one: the tables grow to it.
        let mut r = AuthorityTables::new();
        let a = r.create_region(Domain::Process(1));
        let _b = r.create_region(Domain::Process(2));
        r.retire(&[a], &mut Vec::new());
        assert_eq!(r.reissue_absent(&census(r.next_tag(), &[])), 1);
        let restored = r.restore_region(Domain::Process(4), Tag(40)).unwrap();
        assert_eq!(r.root_tag(restored), Tag(40));
        assert_eq!(r.tag_budget().free, 1, "the free tag stays free");
        assert!(r.retired_tag_kind(Tag(30)).is_some());
        assert_eq!(
            r.census_limit(),
            Some(41),
            "the restore's gap awaits a census"
        );
        assert!(t.region(low).is_some());
    }

    #[test]
    fn a_retired_childs_tag_leaves_its_parents_list_before_it_is_reissued() {
        // ADR-018 A9.1 takes a retired default subdivision out of its parent's list lazily; the
        // census compacts the list before it frees the tag (ADR-022 J row 5), so that the parent's
        // own retirement later never walks into the tag's next record.
        let mut t = AuthorityTables::new();
        let dest = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(dest).0);
        t.reserve_tag_credits(3).unwrap();
        let p = t.create_default_from_credit(Pid(10), dest, root);
        let g1 = t.create_default_from_credit(Pid(11), dest, p);
        let g2 = t.create_default_from_credit(Pid(12), dest, p);
        assert!(t.end_default(Pid(11)));
        assert_eq!(t.retire_defaults(&[11]), 1);
        assert!(
            t.subdivision(p.tag()).unwrap().children.contains(&g1),
            "left lazily"
        );
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 1);
        assert_eq!(
            t.subdivision(p.tag()).unwrap().children,
            vec![g2],
            "compacted first"
        );
        let other = t.create_region(Domain::Process(2));
        assert_eq!(t.root_tag(other), g1.tag(), "g1's tag issued again");
        assert!(t.end_default(Pid(12)) && t.end_default(Pid(10)));
        assert_eq!(t.retire_defaults(&[10, 12]), 2, "p and g2");
        assert_eq!(
            t.region_of_tag(g1.tag()),
            Some(other),
            "the new record lives"
        );
    }

    #[test]
    #[cfg(debug_assertions)]
    fn the_assertion_of_the_reissue_says_who_names_a_tag() {
        let mut t = AuthorityTables::new();
        let dest = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(dest).0);
        t.reserve_tag_credits(1).unwrap();
        let p = t.create_default_from_credit(Pid(10), dest, root);
        let batch = t.open_batch(None, SubdivisionBatch::slots(2)).unwrap();
        let g = batch.take(Pid(11), dest, p, false).unwrap();
        assert_eq!(
            t.who_names(p.0),
            [
                "its own record, Default(Pid(10)) in region 1 of Process(1)".to_owned(),
                "the default lease of process 10, live, in region 1 of Process(1)".to_owned(),
                format!(
                    "the parent of tag {} in a worker's batch, Default(Pid(11)) in region 1 of Process(1)",
                    g.0
                ),
            ]
        );
        assert_eq!(t.who_names(t.next_tag()), [""; 0]);
    }

    #[test]
    fn a_child_forgotten_after_its_regions_owner_names_no_tag_that_is_issued_again() {
        // A child's worker publishes its outcome before it forgets the child (ADR-018 G.3). Its
        // invoker may have ended by then, and the batch that takes the invoker's region has not heard
        // of the child. The same for an actor's region and for a discarded one, which any batch takes.
        for domain in [
            Domain::Process(1),
            Domain::Actor(ActorId::new(3, 0)),
            Domain::Discarded,
        ] {
            let mut t = AuthorityTables::new();
            let dest = t.create_region(domain);
            let root = SubdivisionId(t.root_tag(dest).0);
            t.reserve_tag_credits(1).unwrap();
            t.create_default_from_credit(Pid(10), dest, root);
            assert!(t.end_default(Pid(10)));
            assert_eq!(t.retire(&[dest], &mut Vec::new()), 1);
            assert!(!t.has_default_leases(), "its lease record went with it");
            assert_eq!(t.live_default_lease_count(), 0);
            assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 2);
            let others = [2, 3].map(|pid| t.create_region(Domain::Process(pid)));
            assert_eq!(
                t.retire_defaults(&[10]),
                0,
                "nothing of the child's is left"
            );
            for other in others {
                assert_eq!(
                    t.region_of_tag(t.root_tag(other)),
                    Some(other),
                    "another's record lives"
                );
            }
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(
        expected = "the default lease of process 10, live, in region 1, which has retired"
    )]
    fn a_live_lease_record_whose_region_retires_is_a_programming_error() {
        let mut t = AuthorityTables::new();
        let dest = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(dest).0);
        t.reserve_tag_credits(1).unwrap();
        t.create_default_from_credit(Pid(10), dest, root);
        assert_eq!(t.retire(&[dest], &mut Vec::new()), 1);
        t.reissue_absent(&census(t.next_tag(), &[]));
    }

    #[test]
    fn a_child_forgotten_after_its_invoker_names_no_tag_that_is_issued_again() {
        // As above, where the invoker is a child itself: its storage retires with what its children
        // had beneath it. The records in the workers' batches have a test of their own (ADR-021 E.4 f).
        let mut t = AuthorityTables::new();
        let dest = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(dest).0);
        t.reserve_tag_credits(2).unwrap();
        let p = t.create_default_from_credit(Pid(10), dest, root);
        t.create_default_from_credit(Pid(11), dest, p);
        assert!(t.end_default(Pid(11)) && t.end_default(Pid(10)));
        assert_eq!(t.retire_defaults(&[10]), 2);
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 2);
        let others = [2, 3].map(|pid| t.create_region(Domain::Process(pid)));
        assert_eq!(
            t.retire_defaults(&[11]),
            0,
            "nothing of the child's is left"
        );
        for other in others {
            assert_eq!(
                t.region_of_tag(t.root_tag(other)),
                Some(other),
                "another's record lives"
            );
        }
    }

    #[test]
    fn a_batch_returns_its_tags_once_it_leaves_the_tables_and_a_free_run_fills_the_next() {
        // ADR-022 J row 6: a retired slot's tag is reissued by proof once its batch has left the
        // tables — a batch a live record pins keeps its retired slots' tags, whose range it still
        // answers for —; a batch's unused tags were no holder's and come back with them; the next
        // batch takes a run of free tags whole, its slots fresh records.
        let mut t = AuthorityTables::new();
        let dest = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(dest).0);
        let batch = t.open_batch(None, SubdivisionBatch::slots(4)).unwrap();
        let a = batch.take(Pid(7), dest, root, false).unwrap();
        let b = batch.take(Pid(8), dest, root, false).unwrap();
        for (pid, sub) in [(7, a), (8, b)] {
            assert_eq!(t.end_default_shared(Pid(pid), Some(sub)), Some(true));
        }
        assert!(
            !t.retire_batched_defaults(&[7, 8]),
            "both retire in their slots"
        );
        assert_eq!(t.census_limit(), None, "the open batch holds its tags");
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 0);
        // The worker's next batch closes it; spent, it leaves the tables, and its four tags — two
        // retired, two unused — await a census.
        let mark = t.next_tag();
        let next = t
            .open_batch(Some(batch), SubdivisionBatch::slots(4))
            .unwrap();
        assert_eq!(next.first(), mark, "nothing is free yet");
        assert_eq!(
            t.tag_budget().reserved,
            4,
            "the unused tags are no longer reserved"
        );
        assert_eq!(t.census_limit(), Some(t.next_tag()));
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 4);
        // Another worker's batch takes the free run whole.
        let third = t.open_batch(None, SubdivisionBatch::slots(4)).unwrap();
        assert_eq!((third.first(), third.unused()), (a.0, 4));
        assert_eq!(t.tag_budget().free, 0);
        let c = third.take(Pid(9), dest, root, false).unwrap();
        assert_eq!(c, a, "a slot of a reissued tag");
        assert_eq!(
            t.subdivision(c.tag())
                .map(|r| (r.kind, r.parent, r.range_grants)),
            Some((SubdivisionKind::Default(Pid(9)), Some(root), 0))
        );
        // `next` holds a live record and a retired one: closed, the live one pins it, and its
        // retired slot's tag stays out of reach.
        let live = next.take(Pid(20), dest, root, false).unwrap();
        let dead = next.take(Pid(21), dest, root, false).unwrap();
        assert_eq!(t.end_default_shared(Pid(21), Some(dead)), Some(true));
        assert!(!t.retire_batched_defaults(&[21]));
        let fourth = t
            .open_batch(Some(next), SubdivisionBatch::slots(4))
            .unwrap();
        assert_eq!(t.census_limit(), None, "a pinned batch awaits nothing");
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 0);
        assert_eq!(t.retired_tag_kind(dead.tag()), Some(RetiredKind::Process));
        // Its last record retired, the next batch drops it — and `fourth`, which it closes unused
        // —, and their eight tags come back.
        assert_eq!(t.end_default_shared(Pid(20), Some(live)), Some(true));
        assert!(!t.retire_batched_defaults(&[20]));
        let _fifth = t
            .open_batch(Some(fourth), SubdivisionBatch::slots(4))
            .unwrap();
        assert_eq!(t.reissue_absent(&census(t.next_tag(), &[])), 8);
        assert_eq!(t.tag_budget().reissued, 12);
        assert_eq!(
            t.tag_budget().reserved,
            3 + 4,
            "the open batches' unused tags, the third's and the fifth's"
        );
    }

    #[test]
    fn the_weak_policy_follows_the_tables() {
        // ADR-023 B.2, C.2, C.3 (slice WS-W2.1): the reserved tags as the heap gives them; a
        // shared region strong; a process's or an actor's region application-weak unless its
        // domain is inside an attempt or a lend names it; a subregion follows its region; a
        // retired, a discarded and a never-issued tag application-weak.
        use mt_heap::WeakTreatment::{Allocation, Application, Strong};
        let mut t = AuthorityTables::new();
        let mut none = |_: Domain| false;
        let mut every = |_: Domain| true;
        assert_eq!(t.weak_treatment(Tag::RUNTIME, &mut every), Allocation);
        assert_eq!(t.weak_treatment(Tag::VALUE, &mut none), Strong);
        assert_eq!(t.weak_treatment(Tag(IMAGE_SHARED_TAG), &mut none), Strong);
        let process = t.create_region(Domain::Process(3));
        let other = t.create_region(Domain::Process(4));
        let turn = t.create_region(Domain::Actor(ActorId::new(1, 0)));
        let shared = t.try_create_shared_region(Principal::process(3)).unwrap();
        let (pt, ot, at, st) = (
            t.root_tag(process),
            t.root_tag(other),
            t.root_tag(turn),
            t.root_tag(shared),
        );
        for tag in [pt, ot, at] {
            assert_eq!(t.weak_treatment(tag, &mut none), Application, "{tag:?}");
        }
        assert_eq!(t.weak_treatment(st, &mut none), Strong, "C.2");
        let mut inside = |domain: Domain| {
            domain == Domain::Process(3) || domain == Domain::Actor(ActorId::new(1, 0))
        };
        assert_eq!(
            t.weak_treatment(pt, &mut inside),
            Strong,
            "C.3 a: a process inside an attempt"
        );
        assert_eq!(
            t.weak_treatment(at, &mut inside),
            Strong,
            "C.3 a: a turn's actor"
        );
        assert_eq!(
            t.weak_treatment(ot, &mut inside),
            Application,
            "another process"
        );
        // C.3 b: a structured child's default allocation lease names its destination — fresh
        // storage lent while the lease lives.
        assert!(t.add_default_leases(other, 1, false));
        assert_eq!(t.weak_treatment(ot, &mut none), Strong);
        t.end_default_lease_of(other, false);
        assert_eq!(t.weak_treatment(ot, &mut none), Application);
        // A registered subregion's tag is its region's.
        let (sub, _) = t
            .register_subregion(Principal::process(3), SubdivisionId(pt.0))
            .expect("the owner registers a subregion");
        let sub_tag = sub.tag();
        assert_ne!(sub_tag, pt);
        assert_eq!(t.weak_treatment(sub_tag, &mut none), Application);
        assert_eq!(t.weak_treatment(sub_tag, &mut inside), Strong);
        // Retired and never issued: nobody reads them.
        assert!(t.retire_region(other));
        assert_eq!(t.weak_treatment(ot, &mut every), Application);
        assert_eq!(
            t.weak_treatment(Tag(t.next_tag() + 7), &mut every),
            Application
        );
    }
}
