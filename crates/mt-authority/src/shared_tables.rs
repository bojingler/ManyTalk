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
//!
//! # Tag credits and retirement (ADR-018 D.2, G.3; WS-A7)
//!
//! A tag credit is one tag an admission secured from the budget (`reserve_tag_credits`) for a
//! region that may be created later — a child's home region, created at its first allocation
//! (the child holds the credit in `Process::tag_credit` and settlement hands back an unspent one),
//! or an actor's home region, created right after its record is accepted.
//! [`SharedTables::create_region_from_credit`] spends one; a [`TagCredit`] is a credit held by a
//! local scope, a value with a destructor that hands it back (one atomic decrement,
//! allocation-free) on every path that does not spend it — `actorSpawn` keeps its home region's
//! credit in one from its reservation to the region's creation.
//! [`SharedTables::retire_owners`] is one retirement batch: the candidates are collected under
//! the read lock, the caller's judgement of the actors runs outside every tables lock (it takes
//! the ledger's, which is never taken inside the tables' lock outside a world stop, ADR-018 D.1),
//! and the confirmed regions retire under one write lock.
//!
//! # The reissue of retired tags (ADR-022 J row 5; slice WS-A12.3)
//!
//! [`TagReissue`] is the tables' part in a full collection, the heap's `mt_heap::CollectionHooks`:
//! before the copy it asks for a census of the issued range while a retired tag awaits a proof
//! ([`AuthorityTables::census_limit`]); after it, the world still stopped, the tags the census
//! proves absent become free ([`AuthorityTables::reissue_absent`]) and, when any did, every
//! authority cache is flushed inside the round — the shared epoch advanced and every process the
//! scheduler holds flushed through its [`Quiescer`] —, so that no verdict cached for a tag before
//! its retirement survives its reissue.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use mt_core::{ActorId, ErrorCategory, Oop, Tag};

use crate::Quiescer;
use crate::barrier::AccessFault;
use crate::boundary::BoundaryKinds;
use crate::context::{Access, AuthorityContext};
use crate::orecs::StripeTable;
use crate::precedence::Precedence;
use crate::tables::{
    AuthorityTables, Domain, EndpointId, FootprintId, FootprintRecord, Principal, Region, RegionId,
    RestoreError, RetiredKind, SharedTagFilter, Subdivision, SubdivisionId, TagBudget,
    TagSpaceExhausted, UnitId,
};

/// How often [`SharedTables::give_way`] looks at most whether a writer still waits.
const GIVE_WAY: usize = 1000;

/// The authority tables behind a reader-writer lock; see the module documentation.
///
/// Beside them, outside the lock, the session's striped orecs (ADR-019 D.1; slice M5.0): one
/// [`StripeTable`] per session, never a static, reached lock-free through
/// [`stripes`](Self::stripes) by every path that already holds the tables — the barrier, the
/// modes, a commit. Its size is the session's (`--orec-stripes`, [`set_stripes`](Self::set_stripes)).
///
/// And the number of live shared regions of ordinary objects (§4.14.5; ADR-019 J), read without
/// the lock, with the tables' lock-free filter of their tags: the trusted accessors that must
/// tell a shared region's tag ([`is_shared_tag`](Self::is_shared_tag)) answer at the cost of one
/// atomic load for every tag the filter does not hold — every tag of a session that creates no
/// shared region —, and only a tag the filter may hold takes the lock. Shared regions never
/// retire, so both only grow.
///
/// And the **shared epoch** (ADR-019 J.6): advanced inside every quiescence round that installs a
/// registration or a grant over a shared region, and compared by the barrier with the epoch at
/// which a context filled its third set ([`AuthorityContext::sync_shared`]) before it probes the
/// set — so a shared verdict cached before such a round admits nothing after it, also in a
/// process no flush reached: one whose worker parked through the round inside an allocation's
/// collection request (`Heap::lead`), which flushes no authority cache, unlike the executor's
/// safepoint.
///
/// And the count of live default allocation leases with fresh storage (ADR-018 A9.1), which the
/// tables share with the workers' batches they open (ADR-021 E.4 f): a worker's thread tells its
/// session's batch from another session's by it ([`holds_batch`](Self::holds_batch)).
#[derive(Debug)]
pub struct SharedTables {
    inner: RwLock<AuthorityTables>,
    /// How many wait to write ([`SharedTables::give_way`]).
    writers: AtomicU32,
    stripes: OnceLock<StripeTable>,
    /// The same table as the authority tables hold it, for the events of the grants
    /// ([`crate::grant_versions`]); `stripes` keeps its own handle, so that a shared access follows
    /// no pointer more.
    stripes_of_tables: Arc<OnceLock<StripeTable>>,
    shared_regions: AtomicU32,
    shared_epoch: AtomicU64,
    shared_tags: Arc<SharedTagFilter>,
    live_defaults: Arc<std::sync::atomic::AtomicUsize>,
    /// The precedence of a transaction that conflicts keep discarding (§16.8.2;
    /// [`crate::precedence`]), shared with the session's scheduler.
    precedence: Arc<Precedence>,
}

/// One tag credit an admission secured from the tag budget (ADR-018 D.2, G.3), held by a local
/// scope: the tag of a region the admitted work creates later, so that the creation cannot fail
/// for want of a tag. Spent by [`TagCredit::create_region`]; dropped unspent, it hands the credit
/// back to the budget — one atomic decrement under the read lock, allocation-free — so every path
/// that refuses the admission after the reservation returns it. Never dropped while its holder
/// holds the tables' lock.
#[must_use = "an unspent credit returns to the budget when dropped"]
pub struct TagCredit {
    tables: Option<Arc<SharedTables>>,
}

impl TagCredit {
    /// Secures one credit from `tables`' budget: `Err` when the tags issued and the credits held
    /// leave none, and nothing changes.
    pub fn reserve(tables: &Arc<SharedTables>) -> Result<TagCredit, TagSpaceExhausted> {
        tables.reserve_tag_credits(1)?;
        Ok(TagCredit {
            tables: Some(Arc::clone(tables)),
        })
    }

    /// Spends the credit on a fresh region of `domain` and answers it with its root tag
    /// ([`SharedTables::create_region_from_credit`]). Cannot fail.
    pub fn create_region(mut self, domain: Domain) -> (RegionId, Tag) {
        let tables = self.tables.take().expect("an unspent credit");
        let created = tables.create_region_from_credit(domain);
        // The credit's reference to the tables goes outside the lock.
        drop(tables);
        created
    }
}

impl Drop for TagCredit {
    fn drop(&mut self) {
        if let Some(tables) = self.tables.take() {
            tables.return_tag_credits(1);
        }
    }
}

impl std::fmt::Debug for TagCredit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.tables.is_some() {
            "TagCredit"
        } else {
            "TagCredit(spent)"
        })
    }
}

impl Default for SharedTables {
    fn default() -> Self {
        Self::new()
    }
}

/// What [`SharedTables::retire_owners`] retired.
#[derive(Debug)]
pub struct Retired {
    /// How many regions.
    pub regions: usize,
    /// The controls of those that had one ([`AuthorityTables::retire`]), roots of nothing any more:
    /// for the caller to use before its next safepoint.
    pub controls: Vec<Oop>,
    /// The ended managers of shared storages, whose footprints went.
    pub managers: Vec<Domain>,
}

impl SharedTables {
    /// Tables holding only the boot-created `Shared` region ([`AuthorityTables::new`]).
    pub fn new() -> SharedTables {
        SharedTables::from_tables(AuthorityTables::new())
    }

    /// Shares existing tables.
    pub fn from_tables(tables: AuthorityTables) -> SharedTables {
        let live = u32::from(tables.live_shared_region().is_some());
        let shared_tags = Arc::clone(&tables.shared_tags);
        let live_defaults = Arc::clone(&tables.fresh.live_defaults);
        let stripes_of_tables = Arc::clone(&tables.stripes);
        let precedence = Arc::clone(&tables.precedence);
        let shared = SharedTables {
            inner: RwLock::new(tables),
            writers: AtomicU32::new(0),
            stripes: OnceLock::new(),
            stripes_of_tables,
            shared_regions: AtomicU32::new(live),
            shared_epoch: AtomicU64::new(0),
            shared_tags,
            live_defaults,
            precedence,
        };
        // A std lock initialises lazily on first use; never inside a settlement.
        drop(shared.read());
        shared.precedence.warm();
        shared
    }

    /// The session's attempt counter (ADR-019 A.1), which the world draws from; the pending counts
    /// read it (ADR-020 I.5).
    pub fn attempts(&self) -> Arc<mt_core::AttemptIds> {
        Arc::clone(&self.read().access_queues().attempts)
    }

    /// Installs the session's stripe table (`--orec-stripes`, ADR-019 D.1), which the CLI
    /// allocates when it wires a session, before anything runs. `Err(table)` when the session
    /// has one already: the size is the session's and never changes.
    pub fn set_stripes(&self, table: StripeTable) -> Result<(), StripeTable> {
        self.stripes_of_tables.set(table.clone())?;
        self.stripes.set(table)
    }

    /// The session's striped orecs (ADR-019 D.1): the table [`set_stripes`](Self::set_stripes)
    /// installed, or one of [`StripeTable::DEFAULT_STRIPES`] allocated at the first call. Slice
    /// M5.0 calls it nowhere; a path that may run where nothing may allocate — a commit step,
    /// D.6 — finds the table installed by the session (or asks once before).
    pub fn stripes(&self) -> &StripeTable {
        self.stripes.get_or_init(|| {
            self.stripes_of_tables
                .get_or_init(StripeTable::default)
                .clone()
        })
    }

    /// The session's token for a transaction that conflicts keep discarding (§16.8.2).
    #[inline]
    pub fn precedence(&self) -> &Arc<Precedence> {
        &self.precedence
    }

    /// The tables for reading (several readers at once; hold it briefly and never across an
    /// allocation, which may stop the world). Never taken by a commit that holds orecs, which debug
    /// builds check: whoever has the tables may wait for its release (ADR-019 D.6).
    pub fn read(&self) -> RwLockReadGuard<'_, AuthorityTables> {
        crate::shared::holders::no_commit_here();
        self.inner.read().unwrap_or_else(|e| e.into_inner())
    }

    /// The tables for writing (one writer; the same discipline as [`SharedTables::read`]).
    pub fn write(&self) -> RwLockWriteGuard<'_, AuthorityTables> {
        crate::shared::holders::no_commit_here();
        self.writers.fetch_add(1, Ordering::Relaxed);
        let tables = self.inner.write().unwrap_or_else(|e| e.into_inner());
        self.writers.fetch_sub(1, Ordering::Relaxed);
        tables
    }

    /// For a walk that reads the tables in steps, between two of them: lets those write who wait for it. Without this the walk would have
    /// the lock back before any of them has woken up. It doesn't wait for long, since others may come all the time.
    pub fn give_way(&self) {
        for _ in 0..GIVE_WAY {
            if self.writers.load(Ordering::Relaxed) == 0 {
                return;
            }
            std::thread::yield_now();
        }
    }

    /// [`AuthorityTables::set_boundary_kinds`].
    pub fn set_boundary_kinds(&self, kinds: BoundaryKinds) {
        self.write().set_boundary_kinds(kinds);
    }

    /// [`AuthorityTables::shared_region`].
    pub fn shared_region(&self) -> RegionId {
        self.read().shared_region()
    }

    /// [`AuthorityTables::create_region`]: the uncounted creation of the boot, a restore and the
    /// tests.
    pub fn create_region(&self, domain: Domain) -> RegionId {
        self.write().create_region(domain)
    }

    /// [`AuthorityTables::try_create_region`]: run-time creation without a credit, refused
    /// before any effect once the budget is spent (ADR-018 G.3). Answers the region and the tag
    /// of its root subdivision, read under the same lock.
    pub fn try_create_region(&self, domain: Domain) -> Result<(RegionId, Tag), TagSpaceExhausted> {
        let mut tables = self.write();
        let region = tables.try_create_region(domain)?;
        Ok((region, tables.root_tag(region)))
    }

    /// [`try_create_region`](Self::try_create_region) for a region that the program selects to allocate in, and
    /// whose objects can be found again ([`AuthorityTables::region_to_allocate_in`]).
    pub fn try_create_selectable_region(
        &self,
        domain: Domain,
    ) -> Result<RegionId, TagSpaceExhausted> {
        let mut tables = self.write();
        let region = tables.try_create_region(domain)?;
        tables.note_stretches_of(region);
        Ok(region)
    }

    /// [`AuthorityTables::try_create_shared_region`]: a shared region of ordinary objects managed
    /// by `manager` (§4.14.5; ADR-019 J.1), refused before any effect once the budget is spent.
    /// Answers the region and its root tag, read under the same lock, and counts it among the
    /// live shared regions ([`has_shared_regions`](Self::has_shared_regions)) before the lock is
    /// released, so no object of it exists before the count says so.
    pub fn try_create_shared_region(
        &self,
        manager: Principal,
    ) -> Result<(RegionId, Tag), TagSpaceExhausted> {
        let mut tables = self.write();
        let region = tables.try_create_shared_region(manager)?;
        self.shared_regions.fetch_add(1, Ordering::AcqRel);
        Ok((region, tables.root_tag(region)))
    }

    /// Whether a shared region of ordinary objects lives in the session (ADR-019 J): one atomic
    /// load, without the lock.
    #[inline]
    pub fn has_shared_regions(&self) -> bool {
        self.shared_regions.load(Ordering::Acquire) != 0
    }

    /// The shared epoch (ADR-019 J.6): how many quiescence rounds have installed a registration or
    /// a grant over a shared region of ordinary objects. One atomic load, without the lock.
    #[inline]
    pub fn shared_epoch(&self) -> u64 {
        self.shared_epoch.load(Ordering::Acquire)
    }

    /// Advances the shared epoch: called inside the quiescence round of J.6, with the world
    /// stopped, after the install and before the round's release, so every cached shared verdict
    /// of every context is stale from the release on, whether or not a flush reached its process.
    pub fn advance_shared_epoch(&self) {
        self.shared_epoch.fetch_add(1, Ordering::AcqRel);
    }

    /// Whether objects tagged `tag` are **shared locations** (§3.4.1, §4.14.5; ADR-019 J.3, D.7):
    /// region 0's ([`mt_core::layout::IMAGE_SHARED_TAG`], a constant test) or a shared region's
    /// of ordinary objects — told under the read lock, and only for a tag the lock-free filter of
    /// shared tags may hold: one atomic load otherwise, every tag's while no shared region lives.
    /// For the trusted accessors, the bulk primitives and an attempt's owned writes, which have no
    /// authority context to consult; the barrier itself knows from its dispatch.
    #[inline]
    pub fn is_shared_tag(&self, tag: Tag) -> bool {
        tag.0 == mt_core::layout::IMAGE_SHARED_TAG
            || (self.shared_tags.may_contain(tag)
                && self.read().shared_region_of_tag(tag).is_some())
    }

    /// The owning domain of the objects tagged `tag`, for the measuring build `gc-census` (ADR-031
    /// I.2; slice WS-P8.1a): a live tag's region's domain, a retired tag's kind, `Unknown` when
    /// neither or when the lock is held — the census asks from inside heap accessors, which must
    /// never wait for the tables (`try_read`).
    #[cfg(feature = "gc-census")]
    pub fn census_tag_domain(&self, tag: Tag) -> mt_heap::gc_census::TagDomain {
        use mt_heap::gc_census::TagDomain as D;
        let Ok(tables) = self.inner.try_read() else {
            return D::Unknown;
        };
        match tables.region_of_tag(tag).and_then(|r| tables.region(r)) {
            Some(region) => match region.domain {
                Domain::Process(pid) => D::Process(pid),
                Domain::Actor(_) => D::Actor,
                Domain::Shared => D::Shared,
                Domain::Escrow | Domain::Discarded | Domain::Runtime => D::Other,
            },
            None => match tables.retired_tag_kind(tag) {
                Some(crate::tables::RetiredKind::Actor) => D::Actor,
                Some(crate::tables::RetiredKind::Discarded) => D::Other,
                Some(crate::tables::RetiredKind::Process) => D::Process(0),
                None => D::Unknown,
            },
        }
    }

    /// [`AuthorityTables::manages`].
    pub fn manages(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        self.read().manages(principal, region)
    }

    /// [`AuthorityTables::is_shared_region`].
    pub fn is_shared_region(&self, region: RegionId) -> bool {
        self.read().is_shared_region(region)
    }

    /// Opens a worker's batch of `n` reserved subdivision records (ADR-021 E.4 f;
    /// [`crate::batch`]), closing `previous`, the worker's used-up one: the slots are allocated
    /// before the write lock is taken, under which `AuthorityTables::open_batch` reserves their
    /// tags — once per batch, where every allocating child took the lock before. `None` when the
    /// budget has no tag to spare beside the credits held.
    pub fn open_batch(
        &self,
        previous: Option<Arc<crate::SubdivisionBatch>>,
        n: u32,
    ) -> Option<Arc<crate::SubdivisionBatch>> {
        let slots = crate::batch::SubdivisionBatch::slots(n);
        self.write().open_batch(previous, slots)
    }

    /// Whether `batch` is one these tables opened (ADR-021 E.4 f): a worker's thread keeps one
    /// batch, and a thread that ran another session before holds that session's, which these
    /// tables must neither take from nor close. The batch keeps the counters it shares with its
    /// tables alive, so the comparison of their addresses never meets a reused one.
    pub fn holds_batch(&self, batch: &crate::SubdivisionBatch) -> bool {
        batch.shares_counters_with(&self.live_defaults)
    }

    /// Moves the record of `sub` out of its worker's batch into the map, its holder living on
    /// (ADR-021 E.4 f; [`AuthorityTables::promote_default`]): under the write lock, only when a
    /// batch holds it — the read lock tells — so a record of the map costs no write lock.
    pub fn promote_default(&self, sub: SubdivisionId) -> bool {
        if !self.read().is_batched(sub) {
            return false;
        }
        self.write().promote_default(sub)
    }

    /// Closes the workers' batches and gives back the unused tags at the top of the tag space
    /// (ADR-021 E.4 f; [`AuthorityTables::close_batches`]): an image save's quiescence, before
    /// the high-water mark is recorded. Answers how many tags it gave back.
    pub fn close_batches(&self) -> u32 {
        self.write().close_batches()
    }

    /// [`AuthorityTables::create_region_from_credit`]: spends one tag credit the caller holds —
    /// a process's `tag_credit`, or a [`TagCredit`] — on a fresh region of `domain` and answers it
    /// with its root tag (ADR-018 D.2, G.3). Cannot fail.
    pub fn create_region_from_credit(&self, domain: Domain) -> (RegionId, Tag) {
        let mut tables = self.write();
        let region = tables.create_region_from_credit(domain);
        (region, tables.root_tag(region))
    }

    /// One retirement batch (ADR-018 G.3): every region of `Domain::Process(pid)` for a pid in
    /// `pids` (forgotten processes, sorted ascending) retires, sealed ones included, every
    /// managed discard and, when `actor_gone` is given, every region of an actor for which it
    /// answers `true` (reclaimed) — escrowed regions and regions a live grant names excepted
    /// (WS-A7, slice A7.4). The candidates are collected under the read lock, `actor_gone` is
    /// asked with no tables lock held, and the confirmed regions retire under one write lock
    /// ([`AuthorityTables::retire`]). The forgotten processes' default allocation leases go first
    /// (ADR-018 A9.1, [`AuthorityTables::retire_defaults`]): the fresh storage of one that never
    /// escaped retires with them. Those whose records the workers' batches hold and never
    /// escaped retire under the read lock (ADR-021 E.4 f,
    /// [`AuthorityTables::retire_batched_defaults`]); the write lock is taken for the rest only
    /// when there is some.
    pub fn retire_owners(
        &self,
        pids: &[u64],
        actor_gone: Option<&dyn Fn(ActorId) -> bool>,
    ) -> Retired {
        if !pids.is_empty() {
            let write = {
                let tables = self.read();
                tables.has_default_leases() && tables.retire_batched_defaults(pids)
            };
            if write {
                self.write().retire_defaults(pids);
            }
        }
        let (candidates, managers) = {
            let tables = self.read();
            let actors = actor_gone.is_some();
            (
                tables.retirement_candidates(pids, actors),
                tables.storage_managers(pids, actors),
            )
        };
        let ended = |domain: Domain| match domain {
            Domain::Process(_) | Domain::Discarded => true,
            Domain::Actor(actor) => actor_gone.is_some_and(|gone| gone(actor)),
            _ => false,
        };
        // The footprints of the shared storages that the owners managed (§4.14.4), which are in no
        // region that could retire.
        let managers: Vec<Domain> = managers.into_iter().filter(|&m| ended(m)).collect();
        for &manager in &managers {
            self.write().retire_storage_footprints(manager);
        }
        let confirmed: Vec<RegionId> = candidates
            .into_iter()
            .filter(|&(_, domain)| ended(domain))
            .map(|(region, _)| region)
            .collect();
        let mut retired = Retired {
            regions: 0,
            controls: Vec::new(),
            managers,
        };
        if !confirmed.is_empty() {
            retired.regions = (self.write()).retire(&confirmed, &mut retired.controls);
        }
        retired
    }

    /// [`AuthorityTables::region`] (a copy).
    pub fn region(&self, id: RegionId) -> Option<Region> {
        self.read().region(id).cloned()
    }

    /// [`AuthorityTables::region_is_sealed`].
    pub fn region_is_sealed(&self, id: RegionId) -> Option<bool> {
        self.read().region_is_sealed(id)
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

    /// [`AuthorityTables::set_region_unit`].
    pub fn set_region_unit(&self, region: RegionId, unit: UnitId, descriptor: Oop) {
        self.write().set_region_unit(region, unit, descriptor);
    }

    /// [`AuthorityTables::region_unit`].
    pub fn region_unit(&self, region: RegionId) -> Oop {
        self.read().region_unit(region)
    }

    /// [`AuthorityTables::owned_region_containing`].
    pub fn owned_region_containing(
        &self,
        principal: impl Into<Principal>,
        tag: Tag,
    ) -> Option<RegionId> {
        self.read().owned_region_containing(principal, tag)
    }

    /// [`AuthorityTables::has_control_of`].
    pub fn has_control_of(&self, principal: impl Into<Principal>, region: RegionId) -> bool {
        self.read().has_control_of(principal, region)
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
    /// B.4 step 4), its verdict with its decider (ADR-020 D.3).
    pub fn verdict_at(
        &self,
        ctx: &AuthorityContext,
        tag: Tag,
        op: Access,
        probe: impl FnOnce() -> Option<crate::grants::SlotProbe>,
    ) -> crate::tm::Decided<Result<crate::grants::Verdict, AccessFault>> {
        self.read().verdict_at(ctx, tag, op, probe)
    }

    /// [`AuthorityTables::returned_since`]: the newest position at which authority for `op` over
    /// storage tagged `tag` came back by an event of another execution (ADR-019 C.2).
    pub fn returned_since(&self, tag: Tag, op: Access) -> u64 {
        self.read().returned_since(tag, op)
    }

    /// [`AuthorityTables::register_subregion`].
    pub fn register_subregion(
        &self,
        principal: impl Into<Principal>,
        parent: SubdivisionId,
    ) -> Result<(SubdivisionId, FootprintId), ErrorCategory> {
        self.write().register_subregion(principal, parent)
    }

    /// [`AuthorityTables::members_leave`].
    pub fn members_leave(&self, tag: Tag, count: u32) {
        self.write().members_leave(tag, count);
    }

    /// [`AuthorityTables::note_members`].
    pub fn note_members(&self, sub: SubdivisionId, count: u32) {
        self.write().note_members(sub, count);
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

    /// [`AuthorityTables::range_conflict`] under the read lock (ADR-021 E.4 (e)): `same_object`
    /// runs under it, so it must read the heap only and never the tables.
    pub fn range_conflict(
        &self,
        region: RegionId,
        object_hash: u32,
        first: u32,
        len: u32,
        same_object: &mut dyn FnMut(FootprintId) -> bool,
    ) -> Option<FootprintId> {
        self.read()
            .range_conflict(region, object_hash, first, len, same_object)
    }

    /// [`AuthorityTables::ranges_of_object`].
    pub fn ranges_of_object(
        &self,
        region: RegionId,
        object_hash: u32,
    ) -> Vec<(FootprintId, u32, u32)> {
        self.read().ranges_of_object(region, object_hash)
    }

    /// [`AuthorityTables::subdivision_count`].
    pub fn subdivision_count(&self) -> usize {
        self.read().subdivision_count()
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
    pub fn shared_storage_footprint(&self, storage_hash: u32, manager: Domain) -> FootprintId {
        self.write().shared_storage_footprint(storage_hash, manager)
    }

    /// [`AuthorityTables::retire_footprints`].
    pub fn retire_footprints(&self, next: u64) {
        self.write().retire_footprints(next);
    }

    /// [`AuthorityTables::next_footprint_id`].
    pub fn next_footprint_id(&self) -> u64 {
        self.read().next_footprint_id()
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

    /// [`AuthorityTables::note_held_outside`].
    pub fn note_held_outside(&self, region: RegionId, held: bool) {
        self.write().note_held_outside(region, held);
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
    pub fn next_region_id(&self) -> u64 {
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
    pub fn retire_regions(&self, next: u64) {
        self.write().retire_regions(next);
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
    pub fn trace_roots(&self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        mt_heap::Roots::trace(&mut *self.write(), visit, visitor);
    }
}

/// The authority tables' part in every full collection (ADR-022 J row 5; slice WS-A12.3): the
/// heap's [`mt_heap::CollectionHooks`], registered once per session
/// (`mt_heap::SharedHeap::set_collection_hooks`; `mt_interp`'s `install_tag_census`, which the
/// session calls before anything runs since slice WS-W2.1, and the retirement before its first
/// batch otherwise). Since slice WS-W2.1 it also answers each collection's weak policy (ADR-023
/// B.2, C.2, C.3): [`SessionWeakPolicy`], the tables' [`AuthorityTables::weak_treatment`] of each
/// weak object's tag. The census's calls run inside the collection's round, the world stopped:
/// [`census_limit`](mt_heap::CollectionHooks::census_limit) asks for a census of the issued range
/// while a retired tag awaits a proof; [`census_taken`](mt_heap::CollectionHooks::census_taken)
/// frees every awaiting tag the census proves absent ([`AuthorityTables::reissue_absent`]) and,
/// when one became free, flushes every authority cache before the round releases the world, as
/// `mt_interp`'s `flush_every_cache_in_round` does: the shared epoch advances, which stales every
/// cached shared verdict, and `flush` — the scheduler — empties the caches of every process it
/// holds. A running process's own caches name only tags it holds authority over, none of which
/// retired (a retired tag is one nobody can hold authority over again, ADR-018 G.3, and every
/// loss of authority flushes the loser's caches).
pub struct TagReissue {
    tables: Arc<SharedTables>,
    flush: Arc<dyn Quiescer + Send + Sync>,
}

impl TagReissue {
    /// The hooks of `tables`, whose census round flushes the caches of the processes `flush` (the
    /// session's scheduler) holds.
    pub fn new(tables: Arc<SharedTables>, flush: Arc<dyn Quiescer + Send + Sync>) -> TagReissue {
        TagReissue { tables, flush }
    }
}

impl std::fmt::Debug for TagReissue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TagReissue").finish_non_exhaustive()
    }
}

impl mt_heap::CollectionHooks for TagReissue {
    fn census_limit(&self) -> Option<u32> {
        self.tables.read().census_limit()
    }

    fn census_taken(&self, census: &mt_heap::TagCensus) {
        let freed = self
            .tables
            .write()
            .reissue_absent(&|word| census.absent_mask(word));
        if freed > 0 {
            // Every authority cache, inside the round (the tables' lock released first).
            self.tables.advance_shared_epoch();
            self.flush.quiesce(&[]);
        }
    }

    fn weak_policy<'a>(
        &'a self,
        inside_attempts: &'a [mt_heap::AttemptOwner],
    ) -> Box<dyn mt_heap::WeakPolicy + 'a> {
        Box::new(SessionWeakPolicy::new(&self.tables, inside_attempts))
    }
}

/// The session's weak policy for one collection (ADR-023 B.2, C.2, C.3; slice WS-W2.1), what
/// [`TagReissue`]'s `weak_policy` answers: [`AuthorityTables::weak_treatment`] of each tag, with
/// the domains of the owners the traced processes reported inside transaction attempts — a
/// process's own regions' and its turn's actor's —, computed once per collection. The tables'
/// read lock is taken at the first tag that needs them (every tag but the reserved ones) and held
/// until the copy drops the policy, before the census's hooks run: the world is stopped and the
/// roots' tracing, which takes the write lock, is over, so no writer waits on it. The owners are
/// looked through as reported while they are few, and through a set built at the first lookup
/// when they are many — a transaction-compatible operation's members are each inside an attempt.
pub struct SessionWeakPolicy<'a> {
    tables: &'a SharedTables,
    read: Option<RwLockReadGuard<'a, AuthorityTables>>,
    owners: &'a [mt_heap::AttemptOwner],
    /// The owners' domains, built at the first lookup when there are more than
    /// [`SessionWeakPolicy::SCANNED`] owners.
    domains: Option<std::collections::HashSet<Domain>>,
}

impl<'a> SessionWeakPolicy<'a> {
    /// The owners looked through one by one; a set beyond.
    const SCANNED: usize = 16;

    /// The policy over `tables` for the owners `inside_attempts`.
    pub fn new(
        tables: &'a SharedTables,
        inside_attempts: &'a [mt_heap::AttemptOwner],
    ) -> SessionWeakPolicy<'a> {
        SessionWeakPolicy {
            tables,
            read: None,
            owners: inside_attempts,
            domains: None,
        }
    }

    /// Whether `domain` is an owner's inside an attempt: a process's own domain or its turn's
    /// actor's.
    fn is_inside(
        owners: &[mt_heap::AttemptOwner],
        domains: &mut Option<std::collections::HashSet<Domain>>,
        domain: Domain,
    ) -> bool {
        if owners.len() <= Self::SCANNED {
            return owners.iter().any(|owner| {
                domain == Domain::Process(owner.pid)
                    || owner
                        .actor
                        .is_some_and(|actor| domain == Domain::Actor(actor))
            });
        }
        domains
            .get_or_insert_with(|| {
                owners
                    .iter()
                    .flat_map(|owner| {
                        std::iter::once(Domain::Process(owner.pid))
                            .chain(owner.actor.map(Domain::Actor))
                    })
                    .collect()
            })
            .contains(&domain)
    }
}

impl std::fmt::Debug for SessionWeakPolicy<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionWeakPolicy")
            .field("owners", &self.owners)
            .finish_non_exhaustive()
    }
}

impl<'a> mt_heap::WeakPolicy for SessionWeakPolicy<'a> {
    fn treatment(&mut self, tag: u32) -> mt_heap::WeakTreatment {
        if let Some(treatment) = mt_heap::reserved_treatment(tag) {
            return treatment;
        }
        let shared: &'a SharedTables = self.tables;
        let owners = self.owners;
        let domains = &mut self.domains;
        let tables = self.read.get_or_insert_with(|| shared.read());
        tables.weak_treatment(Tag(tag), &mut |domain| {
            Self::is_inside(owners, domains, domain)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;

    #[test]
    fn who_goes_by_steps_lets_writers_in_between() {
        // Each step holds the lock for a millisecond and leaves it for an instant only.
        let t = Arc::new(SharedTables::default());
        let (writes, over) = (20, Arc::new(AtomicU32::new(0)));
        let writer = {
            let (t, over) = (Arc::clone(&t), Arc::clone(&over));
            std::thread::spawn(move || {
                for _ in 0..writes {
                    drop(t.write());
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
                over.store(1, Ordering::SeqCst);
            })
        };
        let mut steps = 0;
        while over.load(Ordering::SeqCst) == 0 {
            t.give_way();
            let tables = t.read();
            std::thread::sleep(std::time::Duration::from_millis(1));
            drop(tables);
            steps += 1;
        }
        writer.join().unwrap();
        assert!(steps <= 10 * writes, "{steps} steps for {writes} writes");
    }

    #[test]
    fn a_session_has_one_stripe_table_of_its_size() {
        // ADR-019 D.1 (slice M5.0): installed once by the session, the default otherwise.
        let configured = SharedTables::new();
        assert!(
            configured
                .set_stripes(StripeTable::new(1 << 10).unwrap())
                .is_ok()
        );
        assert_eq!(configured.stripes().len(), 1 << 10);
        assert!(
            configured
                .set_stripes(StripeTable::new(16).unwrap())
                .is_err(),
            "the size never changes"
        );
        assert_eq!(configured.stripes().len(), 1 << 10);
        let default = SharedTables::new();
        assert_eq!(default.stripes().len(), StripeTable::DEFAULT_STRIPES);
        assert!(default.set_stripes(StripeTable::new(16).unwrap()).is_err());
    }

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
        t.trace_roots(mt_heap::Visit::Read, &mut |o| visited.push(*o));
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

    #[test]
    fn a_tag_credit_is_spent_by_a_creation_or_handed_back_when_dropped() {
        // ADR-018 D.2, G.3 (WS-A7): a credit secures a tag; spent, it becomes a region's tag;
        // dropped unspent, it returns to the budget.
        let t = Arc::new(SharedTables::new());
        let issued = t.tag_budget().issued;
        // A credit a process holds as a flag (`Process::tag_credit`) is reserved and spent
        // through the tables.
        assert_eq!(t.reserve_tag_credits(1), Ok(()));
        let (held, _) = t.create_region_from_credit(Domain::Process(3));
        assert!(t.owns(3, held));
        assert_eq!(t.tag_budget().credits, 0);
        let issued = issued + 1;
        let a = TagCredit::reserve(&t).unwrap();
        let b = TagCredit::reserve(&t).unwrap();
        assert_eq!(t.tag_budget().credits, 2);
        assert_eq!(format!("{a:?}"), "TagCredit");
        let (region, tag) = a.create_region(Domain::Process(4));
        assert_eq!(t.root_tag(region), tag);
        assert!(t.owns(4, region));
        assert_eq!(
            (t.tag_budget().issued, t.tag_budget().credits),
            (issued + 1, 1)
        );
        drop(b);
        assert_eq!(t.tag_budget().credits, 0, "handed back");
        assert_eq!(Arc::strong_count(&t), 1, "no credit keeps the tables");
        // A spent budget refuses a credit and a creation before any effect.
        t.retire_tags(crate::TAG_LIMIT - 1);
        let c = TagCredit::reserve(&t).unwrap();
        assert_eq!(
            TagCredit::reserve(&t).map(|_| ()),
            Err(TagSpaceExhausted {
                requested: 1,
                available: 0
            })
        );
        assert!(t.try_create_region(Domain::Process(5)).is_err());
        let (late, _) = c.create_region(Domain::Process(5));
        assert!(t.owns(5, late));
        assert!(t.try_create_region(Domain::Process(5)).is_err());
    }

    #[test]
    fn retirement_batches_retire_forgotten_processes_and_gone_actors() {
        // ADR-018 G.3 (WS-A7): process regions by the forgotten pids, actor regions by the
        // caller's judgement, asked outside the tables' lock (the closure reads the tables).
        let t = SharedTables::new();
        let (gone, live) = (ActorId::new(1, 0), ActorId::new(2, 0));
        let p = t.try_create_region(Domain::Process(7)).unwrap().0;
        let q = t.try_create_region(Domain::Process(8)).unwrap().0;
        let g = t.try_create_region(Domain::Actor(gone)).unwrap().0;
        let l = t.try_create_region(Domain::Actor(live)).unwrap().0;
        assert_eq!(t.retire_owners(&[7], None).regions, 1);
        assert!(t.region(p).is_none() && t.region(q).is_some());
        let judge = |actor: ActorId| actor == gone && t.region_count() > 0;
        assert_eq!(t.retire_owners(&[], Some(&judge)).regions, 1);
        assert!(t.region(g).is_none() && t.region(l).is_some());
        assert_eq!(
            t.retire_owners(&[7, 9], Some(&judge)).regions,
            0,
            "nothing left"
        );
        // The footprints of shared storages, by their managers in the same way (§4.14.4).
        let of = |manager| t.shared_storage_footprint(0x50, manager);
        let managed = [
            Domain::Process(7),
            Domain::Process(8),
            Domain::Actor(gone),
            Domain::Actor(live),
        ]
        .map(of);
        let there = || managed.map(|id| t.footprint(id).is_some());
        t.retire_owners(&[7], None);
        assert_eq!(there(), [false, true, true, true]);
        t.retire_owners(&[], Some(&judge));
        assert_eq!(there(), [false, true, false, true]);
        assert!(managed.iter().all(|&id| t.footprint_is_valid(id)));
        assert_eq!(t.region_count(), 3, "shared, q, l");
        // WS-A7, slice A7.4: a forgotten owner's sealed region retires with it, and every
        // managed discard with any batch; an escrowed unit stays.
        let sealed = t.try_create_region(Domain::Process(10)).unwrap().0;
        let discard = t.try_create_region(Domain::Process(11)).unwrap().0;
        let escrowed = t.try_create_region(Domain::Process(10)).unwrap().0;
        {
            let mut w = t.write();
            w.seal(10, sealed).unwrap();
            let unit = w.seal(11, discard).unwrap();
            w.discard(discard, unit).unwrap();
            let unit = w.seal(10, escrowed).unwrap();
            w.publish_escrow(escrowed, unit, 10, EndpointId(1)).unwrap();
        }
        assert_eq!(t.retire_owners(&[], None).regions, 1, "the discard");
        assert_eq!(t.retire_owners(&[10], None).regions, 1, "the sealed region");
        assert!(t.region(escrowed).is_some());
        assert_eq!(
            [sealed, discard, escrowed].map(|r| t.region_is_sealed(r)),
            [Some(true); 3]
        );
        assert_eq!(t.region_count(), 4, "shared, q, l, the escrowed unit");
    }

    /// The scheduler's part in [`TagReissue`]'s round: counts its flushes.
    #[derive(Default)]
    struct Flushes(AtomicU32);

    impl Quiescer for Flushes {
        fn quiesce(&self, _affected: &[Domain]) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }
    }

    #[test]
    fn a_collection_frees_the_retired_tags_no_live_object_carries_and_flushes_every_cache() {
        // ADR-022 J row 5 (slice WS-A12.3) through a real heap: `TagReissue`, the tables' hooks,
        // asks for a census only while a retired tag awaits one; the collection frees the retired
        // tags no survivor carries, keeps the one a retained alias's object carries, and flushes
        // every cache inside its round — the shared epoch advanced, the scheduler's processes
        // flushed — only when a tag became free. A retained alias keeps failing, before the
        // reissue and after it, and the tag's next region is its owner's alone.
        use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
        let tables = Arc::new(SharedTables::new());
        let flushes = Arc::new(Flushes::default());
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: mt_core::Format::Pointers,
                branch: mt_core::Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let hooks = TagReissue::new(Arc::clone(&tables), Arc::clone(&flushes) as _);
        assert!(format!("{hooks:?}").contains("TagReissue"));
        assert!(heap.set_collection_hooks(Arc::new(hooks)));
        let gone = tables.create_region(Domain::Process(5));
        let other = tables.create_region(Domain::Process(5));
        let live = tables.create_region(Domain::Process(6));
        let (alias_tag, dead_tag) = (tables.root_tag(gone), tables.root_tag(other));
        let mut roots = RootSet::new();
        for (tag, keep) in [
            (alias_tag, true),
            (dead_tag, false),
            (tables.root_tag(live), true),
        ] {
            let o = heap
                .alloc(heap.worker(), &mut roots, AllocRequest::pointers(class, 1))
                .unwrap();
            heap.set_tag(o, tag);
            if keep {
                roots.push(o);
            }
        }
        // Nothing retired: no census.
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.stats().censuses, 0);
        let epoch = tables.shared_epoch();
        assert_eq!(tables.retire_owners(&[5], None).regions, 2);
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.stats().censuses, 1);
        let budget = tables.tag_budget();
        assert_eq!(
            (budget.free, budget.reissued),
            (1, 1),
            "the dead object's tag"
        );
        assert_eq!(flushes.0.load(Ordering::Acquire), 1);
        assert_eq!(tables.shared_epoch(), epoch + 1);
        assert_eq!(
            tables.retired_tag_kind(alias_tag),
            Some(RetiredKind::Process)
        );
        let reborn = tables.create_region(Domain::Process(7));
        assert_eq!(tables.root_tag(reborn), dead_tag, "issued again");
        let alias = roots[0];
        assert_eq!(heap.tag(alias), alias_tag);
        for pid in [5, 6, 7] {
            let ctx = AuthorityContext::new(pid, reborn, SubdivisionId(dead_tag.0));
            assert_eq!(
                tables.check(&ctx, heap.tag(alias), Access::Read),
                Err(AccessFault::Ownership),
                "the retained alias fails for every principal"
            );
            let verdict = tables.check(&ctx, dead_tag, Access::Write);
            assert_eq!(
                verdict.is_ok(),
                pid == 7,
                "the reissued tag is its new owner's"
            );
        }
        // A census that frees nothing flushes nothing.
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.stats().censuses, 2, "the alias's tag still awaits");
        assert_eq!(flushes.0.load(Ordering::Acquire), 1);
        // The alias dropped, the next collection frees its tag, and no census follows.
        roots.remove(0);
        heap.collect(&mut [&mut roots]);
        assert_eq!(tables.tag_budget().reissued, 2);
        assert_eq!(
            tables.retired_tag_kind(alias_tag),
            Some(RetiredKind::Process)
        );
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.stats().censuses, 3);
        assert_eq!(flushes.0.load(Ordering::Acquire), 2);
    }

    /// A process's roots that report it inside a transaction attempt while a collection traces
    /// them, as `mt_process::Process` does (ADR-023 C.3 a).
    struct InsideAttempt {
        pid: u64,
        roots: mt_heap::RootSet,
    }

    impl mt_heap::Roots for InsideAttempt {
        fn trace(&mut self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            mt_heap::note_inside_attempt(mt_heap::AttemptOwner {
                pid: self.pid,
                actor: None,
            });
            self.roots.trace(visit, visitor);
        }
    }

    #[test]
    fn the_session_weak_policy_reads_the_tables_and_the_owners_inside_attempts() {
        // ADR-023 B.2, C.2, C.3 (slice WS-W2.1) through a real heap: `TagReissue`'s weak policy
        // holds a shared region's weak object strongly, a process's private one application-weak
        // — its unreached referent cleared — unless the traced roots report the process inside an
        // attempt, and a lent region's (a default allocation lease's destination) strongly while
        // the lease lives.
        use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
        let tables = Arc::new(SharedTables::new());
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: mt_core::Format::Pointers,
                branch: mt_core::Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let hooks = TagReissue::new(Arc::clone(&tables), Arc::new(Flushes::default()) as _);
        assert!(heap.set_collection_hooks(Arc::new(hooks)));
        let private = tables.create_region(Domain::Process(5));
        let lent = tables.create_region(Domain::Process(6));
        let shared = tables
            .write()
            .try_create_shared_region(Principal::process(5))
            .unwrap();
        let tags = [
            tables.root_tag(private),
            tables.root_tag(lent),
            tables.root_tag(shared),
        ];
        // roots: one weak object per tag, each holding one referent nothing else reaches.
        let mut roots = RootSet::new();
        for tag in tags {
            let weak = heap
                .alloc(
                    heap.worker(),
                    &mut roots,
                    AllocRequest::new(class, mt_core::Format::Weak, 1).with_tag(tag),
                )
                .unwrap();
            roots.push(weak);
            let referent = heap
                .alloc(heap.worker(), &mut roots, AllocRequest::pointers(class, 0))
                .unwrap();
            let weak = *roots.last().unwrap();
            heap.set_slot(weak, 0, referent);
        }
        let referents = |heap: &Heap, roots: &RootSet| -> Vec<bool> {
            roots
                .iter()
                .map(|&w| heap.slot(w, 0) != heap.nil())
                .collect()
        };
        // Process 5 inside an attempt and process 6's region lent: all three strong.
        assert!(tables.read().add_default_leases(lent, 1, false));
        let mut inside = InsideAttempt {
            pid: 5,
            roots: RootSet::new(),
        };
        heap.collect(&mut [&mut roots, &mut inside]);
        assert_eq!(referents(&heap, &roots), [true, true, true]);
        assert_eq!(heap.stats().weak_held_strongly, 3);
        // The attempt over: process 5's region is private again; the lease still lends 6's.
        heap.collect(&mut [&mut roots]);
        assert_eq!(referents(&heap, &roots), [false, true, true]);
        // The lease returned: only the shared region holds strongly.
        tables.read().end_default_lease_of(lent, false);
        heap.collect(&mut [&mut roots]);
        assert_eq!(referents(&heap, &roots), [false, false, true]);
        assert_eq!(heap.stats().weak_refs_cleared, 2);
        // Many owners inside attempts — a transaction-compatible operation's members — are
        // looked up through a set: process 6's region is strong for the policy that names it,
        // through its pid or through its turn's actor.
        use mt_heap::WeakPolicy;
        let turn = tables.create_region(Domain::Actor(ActorId::new(2, 0)));
        let owners: Vec<mt_heap::AttemptOwner> = (100..140)
            .map(|pid| mt_heap::AttemptOwner { pid, actor: None })
            .chain([mt_heap::AttemptOwner {
                pid: 6,
                actor: Some(ActorId::new(2, 0)),
            }])
            .collect();
        let mut policy = SessionWeakPolicy::new(&tables, &owners);
        assert!(format!("{policy:?}").contains("Actor"));
        assert_eq!(
            policy.treatment(tables.root_tag(lent).0),
            mt_heap::WeakTreatment::Strong
        );
        assert_eq!(
            policy.treatment(tables.root_tag(turn).0),
            mt_heap::WeakTreatment::Strong
        );
        assert_eq!(
            policy.treatment(tables.root_tag(private).0),
            mt_heap::WeakTreatment::Application
        );
        assert_eq!(policy.treatment(0), mt_heap::WeakTreatment::Allocation);
        drop(policy);
        let few = [mt_heap::AttemptOwner {
            pid: 5,
            actor: None,
        }];
        let mut policy = SessionWeakPolicy::new(&tables, &few);
        assert_eq!(
            policy.treatment(tables.root_tag(private).0),
            mt_heap::WeakTreatment::Strong
        );
    }
}
