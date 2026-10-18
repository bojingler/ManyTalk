//! The authority tables shared by every worker (ADR-011 A.2; ADR-002 "the tables are owned by
//! the single interpreter of M1; M2 moves them behind the quiescence handshake").
//!
//! [`SharedTables`] wraps [`AuthorityTables`] in a `RwLock` and offers the same operations with
//! `&self`: queries take the read lock and answer copies, mutations take the write lock. None of
//! them is on the barrier's fast path — the per-process caches of [`AuthorityContext`] answer
//! that without touching the tables — so the lock is taken on cache misses, region creation,
//! registration, sealing, escrow and boundary validation only. Structural changes that must be
//! seen by every worker at once (grant acceptance, escrow, discard) are followed by the
//! quiescence handshake the interpreter runs (`Quiescer`), which flushes every worker's caches.

use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use mt_core::{ErrorCategory, Oop, Tag};

use crate::barrier::AccessFault;
use crate::boundary::BoundaryKinds;
use crate::context::{Access, AuthorityContext};
use crate::tables::{
    AuthorityTables, Domain, EndpointId, FootprintId, FootprintRecord, Principal, Region, RegionId,
    RestoreError, RetiredKind, Subdivision, SubdivisionId, TagBudget, TagSpaceExhausted, UnitId,
};

/// The authority tables behind a reader-writer lock; see the module documentation.
#[derive(Debug)]
pub struct SharedTables {
    inner: RwLock<AuthorityTables>,
}

impl Default for SharedTables {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedTables {
    /// Tables holding only the boot-created `Shared` region ([`AuthorityTables::new`]).
    pub fn new() -> SharedTables {
        SharedTables::from_tables(AuthorityTables::new())
    }

    /// Shares existing tables.
    pub fn from_tables(tables: AuthorityTables) -> SharedTables {
        let shared = SharedTables {
            inner: RwLock::new(tables),
        };
        // A std lock initialises lazily on first use; never inside a settlement.
        drop(shared.read());
        shared
    }

    /// The tables for reading (several readers at once; hold it briefly and never across an
    /// allocation, which may stop the world).
    pub fn read(&self) -> RwLockReadGuard<'_, AuthorityTables> {
        self.inner.read().unwrap_or_else(|e| e.into_inner())
    }

    /// The tables for writing (one writer; the same discipline as [`SharedTables::read`]).
    pub fn write(&self) -> RwLockWriteGuard<'_, AuthorityTables> {
        self.inner.write().unwrap_or_else(|e| e.into_inner())
    }

    /// [`AuthorityTables::set_boundary_kinds`].
    pub fn set_boundary_kinds(&self, kinds: BoundaryKinds) {
        self.write().set_boundary_kinds(kinds);
    }

    /// [`AuthorityTables::shared_region`].
    pub fn shared_region(&self) -> RegionId {
        self.read().shared_region()
    }

    /// [`AuthorityTables::create_region`].
    pub fn create_region(&self, domain: Domain) -> RegionId {
        self.write().create_region(domain)
    }

    /// [`AuthorityTables::region`] (a copy).
    pub fn region(&self, id: RegionId) -> Option<Region> {
        self.read().region(id).cloned()
    }

    /// [`AuthorityTables::region_count`].
    pub fn region_count(&self) -> usize {
        self.read().region_count()
    }

    /// [`AuthorityTables::subdivision`] (a copy).
    pub fn subdivision(&self, tag: Tag) -> Option<Subdivision> {
        self.read().subdivision(tag).cloned()
    }

    /// [`AuthorityTables::root_tag`].
    pub fn root_tag(&self, region: RegionId) -> Tag {
        self.read().root_tag(region)
    }

    /// [`AuthorityTables::region_of_tag`].
    pub fn region_of_tag(&self, tag: Tag) -> Option<RegionId> {
        self.read().region_of_tag(tag)
    }

    /// [`AuthorityTables::is_sealed`].
    pub fn is_sealed(&self, tag: Tag) -> bool {
        self.read().is_sealed(tag)
    }

    /// [`AuthorityTables::owns`].
    pub fn owns(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        self.read().owns(principal, region)
    }

    /// [`AuthorityTables::set_region_control`].
    pub fn set_region_control(&self, region: RegionId, control: Oop) {
        self.write().set_region_control(region, control);
    }

    /// [`AuthorityTables::region_control`].
    pub fn region_control(&self, region: RegionId) -> Oop {
        self.read().region_control(region)
    }

    /// [`AuthorityTables::check`]: the slow path of the barrier.
    pub fn check(&self, ctx: &AuthorityContext, tag: Tag, op: Access) -> Result<(), AccessFault> {
        self.read().check(ctx, tag, op)
    }

    /// [`AuthorityTables::verdict`]: the slow path of the barrier with its caching rule
    /// (ADR-018 B.4).
    pub fn verdict(
        &self,
        ctx: &AuthorityContext,
        tag: Tag,
        op: Access,
    ) -> Result<crate::grants::Verdict, AccessFault> {
        self.read().verdict(ctx, tag, op)
    }

    /// [`AuthorityTables::verdict_at`]: the slow path for one access to known slots (ADR-018
    /// B.4 step 4).
    pub fn verdict_at(
        &self,
        ctx: &AuthorityContext,
        tag: Tag,
        op: Access,
        probe: impl FnOnce() -> Option<crate::grants::SlotProbe>,
    ) -> Result<crate::grants::Verdict, AccessFault> {
        self.read().verdict_at(ctx, tag, op, probe)
    }

    /// [`AuthorityTables::register_subregion`].
    pub fn register_subregion(
        &self,
        principal: impl Into<Principal>,
        parent: SubdivisionId,
    ) -> Result<(SubdivisionId, FootprintId), ErrorCategory> {
        self.write().register_subregion(principal, parent)
    }

    /// [`AuthorityTables::register_range`].
    pub fn register_range(
        &self,
        principal: impl Into<Principal>,
        region: RegionId,
        object_hash: u32,
        object_len: u32,
        first: u32,
        len: u32,
    ) -> Result<FootprintId, ErrorCategory> {
        self.write()
            .register_range(principal, region, object_hash, object_len, first, len)
    }

    /// [`AuthorityTables::create_union`].
    pub fn create_union(
        &self,
        region: RegionId,
        parts: &[FootprintId],
    ) -> Result<FootprintId, ErrorCategory> {
        self.write().create_union(region, parts)
    }

    /// [`AuthorityTables::shared_storage_footprint`].
    pub fn shared_storage_footprint(&self, storage_hash: u32) -> FootprintId {
        self.write().shared_storage_footprint(storage_hash)
    }

    /// [`AuthorityTables::footprint`] (a copy).
    pub fn footprint(&self, id: FootprintId) -> Option<FootprintRecord> {
        self.read().footprint(id).cloned()
    }

    /// [`AuthorityTables::footprint_is_valid`].
    pub fn footprint_is_valid(&self, id: FootprintId) -> bool {
        self.read().footprint_is_valid(id)
    }

    /// [`AuthorityTables::invalidate`].
    pub fn invalidate(&self, id: FootprintId) {
        self.write().invalidate(id);
    }

    /// [`AuthorityTables::unregister`].
    pub fn unregister(
        &self,
        principal: impl Into<Principal>,
        id: FootprintId,
    ) -> Result<(), ErrorCategory> {
        self.write().unregister(principal, id)
    }

    /// [`AuthorityTables::seal`].
    pub fn seal(
        &self,
        principal: impl Into<Principal>,
        region: RegionId,
    ) -> Result<UnitId, ErrorCategory> {
        self.write().seal(principal, region)
    }

    /// [`AuthorityTables::unseal`].
    pub fn unseal(&self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        self.write().unseal(region, unit)
    }

    /// [`AuthorityTables::publish_escrow`].
    pub fn publish_escrow(
        &self,
        region: RegionId,
        unit: UnitId,
        principal: impl Into<Principal>,
        endpoint: EndpointId,
    ) -> Result<(), ErrorCategory> {
        self.write()
            .publish_escrow(region, unit, principal, endpoint)
    }

    /// [`AuthorityTables::claim_escrow`].
    pub fn claim_escrow(
        &self,
        region: RegionId,
        unit: UnitId,
        recipient: Domain,
    ) -> Result<(), ErrorCategory> {
        self.write().claim_escrow(region, unit, recipient)
    }

    /// [`AuthorityTables::transfer_to`].
    pub fn transfer_to(
        &self,
        region: RegionId,
        unit: UnitId,
        principal: impl Into<Principal>,
        recipient: Domain,
    ) -> Result<(), ErrorCategory> {
        self.write().transfer_to(region, unit, principal, recipient)
    }

    /// [`AuthorityTables::discard`].
    pub fn discard(&self, region: RegionId, unit: UnitId) -> Result<(), ErrorCategory> {
        self.write().discard(region, unit)
    }

    /// [`AuthorityTables::next_tag`].
    pub fn next_tag(&self) -> u32 {
        self.read().next_tag()
    }

    /// [`AuthorityTables::next_region_id`].
    pub fn next_region_id(&self) -> u32 {
        self.read().next_region_id()
    }

    /// [`AuthorityTables::retired_tag_kind`].
    pub fn retired_tag_kind(&self, tag: Tag) -> Option<RetiredKind> {
        self.read().retired_tag_kind(tag)
    }

    /// [`AuthorityTables::retire_region`].
    pub fn retire_region(&self, region: RegionId) -> bool {
        self.write().retire_region(region)
    }

    /// [`AuthorityTables::free_footprint`].
    pub fn free_footprint(&self, id: FootprintId) -> bool {
        self.write().free_footprint(id)
    }

    /// [`AuthorityTables::tag_budget`].
    pub fn tag_budget(&self) -> TagBudget {
        self.read().tag_budget()
    }

    /// [`AuthorityTables::reserve_tag_credits`] under the read lock.
    pub fn reserve_tag_credits(&self, n: u32) -> Result<(), TagSpaceExhausted> {
        self.read().reserve_tag_credits(n)
    }

    /// [`AuthorityTables::return_tag_credits`] under the read lock (allocation-free).
    pub fn return_tag_credits(&self, n: u32) {
        self.read().return_tag_credits(n);
    }

    /// [`AuthorityTables::persistable_region`].
    pub fn persistable_region(&self, region: RegionId) -> Result<Tag, &'static str> {
        self.read().persistable_region(region)
    }

    /// [`AuthorityTables::retire_regions`].
    pub fn retire_regions(&self, regions: u32) {
        self.write().retire_regions(regions);
    }

    /// [`AuthorityTables::retire_tags`].
    pub fn retire_tags(&self, next: u32) {
        self.write().retire_tags(next);
    }

    /// [`AuthorityTables::restore_region`].
    pub fn restore_region(&self, domain: Domain, root_tag: Tag) -> Result<RegionId, RestoreError> {
        self.write().restore_region(domain, root_tag)
    }

    /// Visits every oop the tables hold (the region controls); the collector's root
    /// enumeration, run while the world is stopped.
    pub fn trace_roots(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        mt_heap::Roots::trace(&mut *self.write(), visitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    #[test]
    fn shared_tables_answer_like_the_plain_ones() {
        let t = SharedTables::new();
        assert_eq!(
            t.root_tag(t.shared_region()).0,
            mt_core::layout::IMAGE_SHARED_TAG
        );
        let a = t.create_region(Domain::Process(1));
        assert_eq!(t.root_tag(a), Tag(FIRST_DYNAMIC_TAG));
        assert!(t.owns(1, a) && !t.owns(2, a));
        assert_eq!(t.region(a).map(|r| r.domain), Some(Domain::Process(1)));
        assert_eq!(t.region_of_tag(Tag(FIRST_DYNAMIC_TAG)), Some(a));
        assert_eq!(t.region_count(), 2);
        assert!(
            t.subdivision(Tag(FIRST_DYNAMIC_TAG))
                .unwrap()
                .parent
                .is_none()
        );
        let unit = t.seal(1, a).unwrap();
        assert!(t.is_sealed(Tag(FIRST_DYNAMIC_TAG)));
        assert_eq!(t.publish_escrow(a, unit, 1, EndpointId(3)), Ok(()));
        assert_eq!(t.region(a).map(|r| r.domain), Some(Domain::Escrow));
        assert_eq!(t.claim_escrow(a, unit, Domain::Process(2)), Ok(()));
        assert!(t.owns(2, a));
        assert_eq!(t.unseal(a, unit), Ok(()));
        assert_eq!(t.discard(a, unit), Err(ErrorCategory::TransferStateError));
        let ctx = AuthorityContext::new(2, a, SubdivisionId(t.root_tag(a).0));
        assert_eq!(t.check(&ctx, t.root_tag(a), Access::Write), Ok(()));
        t.set_region_control(a, Oop::small_integer(5).unwrap());
        let mut visited = Vec::new();
        t.trace_roots(&mut |o| visited.push(*o));
        assert!(visited.contains(&Oop::small_integer(5).unwrap()));
        assert_eq!(t.footprint(FootprintId(99)), None);
        assert!(format!("{t:?}").contains("SharedTables"));
        assert_eq!(SharedTables::default().region_count(), 1);
        // The M4.0 storage through the lock (ADR-018 A.7, G.3).
        assert_eq!(t.next_region_id(), 2);
        assert_eq!(t.retired_tag_kind(Tag(FIRST_DYNAMIC_TAG)), None);
        assert_eq!(t.reserve_tag_credits(2), Ok(()));
        assert_eq!(t.tag_budget().credits, 2);
        t.return_tag_credits(2);
        assert_eq!(t.tag_budget().credits, 0);
        assert!(!t.free_footprint(FootprintId(99)));
        let b = t.create_region(Domain::Actor(mt_core::ActorId::new(0, 0)));
        let tag = t.root_tag(b);
        assert!(t.retire_region(b));
        assert_eq!(t.retired_tag_kind(tag), Some(RetiredKind::Actor));
    }
}
