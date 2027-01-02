//! The per-process authority context: home domain, allocation-domain stack and the two
//! per-operation tag-set caches (ADR-002), with the third set of shared regions' tags that slice
//! M5.0 declares (`cache_sh`, ADR-019 J.3) and the family that slice M6.0 declares
//! ([`AuthorityContext::family`], ADR-020 I.1).

use std::sync::Arc;

use mt_core::{ActorId, AttemptId, LeaseIdx, Oop, Pid, Tag};

use crate::tables::{RegionId, SubdivisionId};

/// Number of entries of each cache; direct-mapped by `tag & (CACHE_WAYS - 1)`.
pub const CACHE_WAYS: usize = 16;

/// A read or a write (the two operations the caches distinguish).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// A read of protected contents.
    Read,
    /// A write of protected contents.
    Write,
}

/// One entry of the allocation-domain stack: the region and subdivision fresh allocations are
/// tagged with while it is selected, and the allocation lease the selection runs under, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    /// The destination region.
    pub region: RegionId,
    /// The subdivision whose tag fresh objects receive.
    pub subdivision: SubdivisionId,
    /// The allocation lease selected through `AllocationDomain select:during:` (ADR-018 C.2,
    /// A.7): `Interpreter::alloc_tag` dispatches such a selection to the lease branch; `None` for
    /// an explicit region.
    pub lease: Option<LeaseIdx>,
    /// The lease carrying the selected lease tree's quota (ADR-018 C.6), whose counter every
    /// allocation under the selection charges; `None` for an unquoted tree and for a region, so
    /// an unquoted allocation pays one branch.
    pub quota: Option<LeaseIdx>,
}

impl Selection {
    /// A selection of an explicit region (`OwnedRegion`'s control) or of a process's own
    /// region: allocations take `subdivision`'s tag, no lease applies.
    pub const fn region(region: RegionId, subdivision: SubdivisionId) -> Selection {
        Selection {
            region,
            subdivision,
            lease: None,
            quota: None,
        }
    }

    /// The H1 tag of allocations under this selection.
    pub const fn tag(self) -> Tag {
        self.subdivision.tag()
    }
}

/// A structured child's default allocation lease (§4.3, §4.21.2; ADR-018 A9.1): where its fresh
/// storage hangs — fixed by its operation's acceptance from the invoker's selection — and, once
/// its first allocation in its default domain created it from the child's tag credit, the fresh
/// subdivision itself (kind `Default(pid)`). It has no lease index: the tables know it by its
/// holder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultLease {
    /// The destination region.
    pub region: RegionId,
    /// The subdivision the fresh one hangs under: the region's root, the issuing explicit
    /// lease's fresh subdivision, or the invoker's own default subdivision.
    pub parent: SubdivisionId,
    /// The explicit allocation lease it descends from, whose return waits for it, if any.
    pub lease: Option<LeaseIdx>,
    /// The lease carrying the quota the program's allocations charge (ADR-018 C.6), if any.
    pub quota: Option<LeaseIdx>,
    /// The fresh subdivision, `None` until it is needed (lazy, like a home region, G.3).
    pub sub: Option<SubdivisionId>,
}

impl DefaultLease {
    /// A default allocation lease under `parent` of `region`, not yet materialised.
    pub const fn under(
        region: RegionId,
        parent: SubdivisionId,
        lease: Option<LeaseIdx>,
        quota: Option<LeaseIdx>,
    ) -> DefaultLease {
        DefaultLease {
            region,
            parent,
            lease,
            quota,
            sub: None,
        }
    }
}

/// The authority a logical process executes with (ADR-002 `AuthorityContext`): its home, its
/// allocation selections, the leases it holds (ADR-018 B.2) and the two per-operation caches,
/// which the quiescence handshake (M2), a grant's acceptance by this process as issuer and a
/// lease's return by this process as holder flush (ADR-018 B.3, B.6). A flush is always safe:
/// it only costs slow-path refills.
///
/// A turn of an actor carries **turn authority** (§14.1; ADR-017 A.3): [`actor`](Self::actor)
/// names the actor whose regions the slow path admits, set by
/// [`AuthorityContext::for_turn`] and by no other constructor, so the authority belongs to the
/// turn's own context and never to a reference. Each turn is a fresh process with a fresh
/// context and empty caches (§13.2), so no verdict survives a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityContext {
    /// The owning process (a 48-bit pid, ADR-018 A.1).
    pub pid: u64,
    /// The actor whose turn this process runs, or `None` outside a turn (ADR-017 A.3). The id
    /// carries its slot's generation, so a turn's authority never extends to the regions of an
    /// earlier actor whose reclaimed slot the turn's actor reuses (ADR-017 amendment "M4 slice
    /// 0").
    pub actor: Option<ActorId>,
    /// The process's own region and root subdivision (§4.3 default allocation of a root, an
    /// independent child, a turn and a structured child with private allocation).
    pub home: Selection,
    /// A structured child's default allocation lease (§4.3; ADR-018 A9.1), `None` for every
    /// other process: when present it, not `home`, is the process's default allocation domain,
    /// and the process has no home region of its own.
    pub default: Option<DefaultLease>,
    /// The shared region in which a structured child allocates by default, since its invoker had selected it as
    /// the child was accepted (§4.21.2 "Direct shared allocation"); `None` for every other process. It lies
    /// beneath every selection of [`alloc_stack`](Self::alloc_stack), so that whoever asks for the selected
    /// domain finds it. What the process runs on goes to its own region all the same ([`home`](Self::home)).
    pub shared_default: Option<Selection>,
    /// Selected allocation domains, innermost last (`allocateDuring:`, §4.12.2), above
    /// [`shared_default`](Self::shared_default) if the process has one.
    pub alloc_stack: Vec<Selection>,
    /// The leases the process holds (ADR-018 B.2): borrows and allocation leases its accepted
    /// plans granted it, filled when the process materialises; a borrow the process returns
    /// leaves the list, an allocation lease it returns stays in it
    /// ([`AuthorityTables::in_returned_lease`](crate::AuthorityTables::in_returned_lease)). The
    /// barrier's slow path admits a non-owner through the grant of one of them; an index whose
    /// lease has returned names no grant and admits nothing.
    pub leases: Vec<LeaseIdx>,
    /// Tags that may be read: a hit at `tag & 15` equal to `tag` means "read allowed".
    pub cache_rd: [u32; CACHE_WAYS],
    /// Tags that may be written.
    pub cache_wr: [u32; CACHE_WAYS],
    /// Tags of shared regions of ordinary objects (§4.14.5; ADR-019 J.3), whose every slot is a
    /// shared location: a shared region's tag never enters [`cache_rd`](Self::cache_rd) or
    /// [`cache_wr`](Self::cache_wr); the slow path's shared verdict is cached here, a set the
    /// barrier probes only after the other two missed, and a hit sends the access to the mode's
    /// shared accessors. Declared by slice M5.0 and filled by WS-A9.4; flushed with the others.
    pub cache_sh: [u32; CACHE_WAYS],
    /// The shared epoch (`SharedTables::shared_epoch`) at which [`cache_sh`](Self::cache_sh)'s
    /// entries were admitted (ADR-019 J.6; WS-A9.4): the barrier syncs it before every probe of
    /// the third set ([`sync_shared`](Self::sync_shared)), which empties the set when a quiescence
    /// round has installed a registration or a grant over a shared region since.
    pub sh_epoch: u64,
    /// The transaction the process runs in, by its age (ADR-020 I.1, A.1): set where the mode
    /// switches — an attempt's entry ([`enter_transaction`](Self::enter_transaction)), its exit
    /// and rollback ([`leave_transaction`](Self::leave_transaction)), a member's start (WS-F4.1
    /// calls `enter_transaction` with the transaction's age when it materialises a member) — and
    /// read by every verdict path, so that a transaction-local grant admits its holder and
    /// delegates (the lease in their context), answers `OwnershipError` to the rest of its own
    /// transaction — its *family* — and `Coordinate` to an external execution
    /// (`crate::Grant::locality`). `None` outside transactions, and at a retry point between two
    /// attempts. Declared by slice M6.0; set since WS-A10.1. A change needs no cache flush: the
    /// family classifies refusals only, and the caches hold admissions (ADR-020 D.3).
    pub family: Option<AttemptId>,
    /// The waiting-access selection (`SharedRegion awaitAccessDuring:`, §4.14.5): `None` without one;
    /// inside it the process and its structured ancestors, nearest first. An access to an object of a shared
    /// region that an ordinary grant suspends waits for the grant then, unless one of them holds it. The
    /// ancestors of a process never change, so they are asked for once.
    pub awaits: Option<Arc<[Pid]>>,
    /// The access that the barrier told to wait last ([`AccessFault::Coordinate`](crate::AccessFault)),
    /// for whoever has it wait next, in the same step. Its object is a root.
    pub suspended: Option<SuspendedAccess>,
    /// What the `barrier-stats` measuring build remembers to classify a miss (ADR-021 E.4 a,
    /// slice WS-P1.2): the tags each way of the read and write sets admitted since the last
    /// flush, and whether the context was ever flushed ([`crate::barrier_stats::CacheHistory`]).
    /// Never compiled into a shipped build; it takes no part in the context's equality.
    #[cfg(feature = "barrier-stats")]
    pub stats: crate::barrier_stats::CacheHistory,
}

/// An access to an object of a shared region that waits for an ordinary grant (§4.14.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuspendedAccess {
    /// The grant that it waits for.
    pub lease: LeaseIdx,
    /// The object.
    pub object: Oop,
    /// Its identity hash.
    pub hash: u32,
    /// Its tag.
    pub tag: Tag,
    /// The slot, numbered as [`crate::SlotProbe::first`] is.
    pub slot: u32,
    /// A read or a write.
    pub op: Access,
}

impl SuspendedAccess {
    /// Visits the object. In the one visit of a change of a class's layout (§28.3) the slot takes the number that
    /// its variable has after it.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        if mt_heap::open_plan::is_open() {
            self.slot = crate::grants::translated_slot(self.object, self.slot);
        }
        visitor(&mut self.object);
    }
}

/// The value of an empty cache entry: no subdivision ever carries it (the table would need
/// 2^32 entries), and the two reserved tags 0 and 1 are dispatched before any probe.
pub(crate) const EMPTY: u32 = u32::MAX;

impl AuthorityContext {
    /// A context for process `pid` whose home region is `region` with root subdivision
    /// `subdivision`. Both caches start empty; the home tag is admitted at the first access.
    pub fn new(pid: u64, region: RegionId, subdivision: SubdivisionId) -> AuthorityContext {
        AuthorityContext {
            pid,
            actor: None,
            home: Selection::region(region, subdivision),
            default: None,
            shared_default: None,
            alloc_stack: Vec::new(),
            leases: Vec::new(),
            cache_rd: [EMPTY; CACHE_WAYS],
            cache_wr: [EMPTY; CACHE_WAYS],
            cache_sh: [EMPTY; CACHE_WAYS],
            sh_epoch: 0,
            family: None,
            awaits: None,
            suspended: None,
            #[cfg(feature = "barrier-stats")]
            stats: crate::barrier_stats::CacheHistory::default(),
        }
    }

    /// The context of a turn of actor `actor` (§14.1; ADR-017 A.3, C.1): the turn process `pid`
    /// allocates in the actor's home region (`region`, root subdivision `subdivision`) and the
    /// slow path admits every region of `Domain::Actor(actor)`. The only constructor that sets
    /// [`actor`](Self::actor). Both caches start empty.
    pub fn for_turn(
        pid: u64,
        region: RegionId,
        subdivision: SubdivisionId,
        actor: ActorId,
    ) -> AuthorityContext {
        AuthorityContext {
            actor: Some(actor),
            ..AuthorityContext::new(pid, region, subdivision)
        }
    }

    /// A context for process `pid` whose default region does not exist yet (ADR-018 G.3): a
    /// child's home region is created at its first allocation in its default domain, through
    /// `Interpreter::home_tag`, which binds it here ([`bind_home`](Self::bind_home)). Until then
    /// [`has_home`](Self::has_home) answers `false` and the home names no region
    /// ([`crate::NO_REGION`]) and the runtime tag, which no allocation of the program receives.
    pub fn unbound(pid: u64) -> AuthorityContext {
        AuthorityContext::new(pid, crate::tables::NO_REGION, SubdivisionId(Tag::RUNTIME.0))
    }

    /// Whether the process's own region exists (ADR-018 G.3): always for a host's process and a
    /// turn, from its first allocation on for a child.
    #[inline]
    pub fn has_home(&self) -> bool {
        self.home.region != crate::tables::NO_REGION
    }

    /// Binds the process's own region, created lazily (ADR-018 G.3).
    pub fn bind_home(&mut self, region: RegionId, subdivision: SubdivisionId) {
        debug_assert!(!self.has_home(), "the home region is bound once");
        self.home = Selection::region(region, subdivision);
    }

    /// The tag of the process's own region (the runtime tag while it does not exist,
    /// [`has_home`](Self::has_home)).
    pub fn home_tag(&self) -> Tag {
        self.home.tag()
    }

    /// The selected allocation domain: the innermost selection, or the home region.
    pub fn current_selection(&self) -> Selection {
        self.alloc_stack.last().copied().unwrap_or(self.home)
    }

    /// The tag fresh allocations receive right now.
    pub fn alloc_tag(&self) -> Tag {
        self.current_selection().tag()
    }

    /// Pushes a selection (`allocateDuring:` entry); answers the depth to restore on exit.
    pub fn push_selection(&mut self, selection: Selection) -> usize {
        let depth = self.alloc_stack.len();
        self.alloc_stack.push(selection);
        depth
    }

    /// Restores the stack to `depth` (mandatory cleanup on every exit, §4.12.2). Idempotent.
    pub fn restore_selection_depth(&mut self, depth: usize) {
        self.alloc_stack.truncate(depth);
    }

    /// The process, which has selected nothing yet, allocates in the shared region `region` by default (§4.21.2).
    pub fn allocate_directly_in(&mut self, region: Selection) {
        debug_assert!(self.default.is_none() && self.alloc_stack.is_empty());
        self.shared_default = Some(region);
        self.alloc_stack.push(region);
    }

    /// Replaces the current selection (`AllocationDomain privateSelect:`): `None` restores the
    /// process's default domain, `Some` replaces the innermost selection or pushes the first one.
    /// The Smalltalk side nests these through `ensure:`, so a replace-and-restore pair leaves
    /// the stack as it was.
    pub fn set_selection(&mut self, selection: Option<Selection>) {
        match selection {
            None => {
                self.alloc_stack.clear();
                self.alloc_stack.extend(self.shared_default);
            }
            Some(s) => match self.alloc_stack.last_mut() {
                Some(top) => *top = s,
                None => self.alloc_stack.push(s),
            },
        }
    }

    /// Whether `selection` is the process's own default allocation lease selected again (ADR-018
    /// A9.4): its fresh storage, which no region seal can reach while the lease lives (C.8), so
    /// the allocation path looks nothing up for it. The region is compared too: a retired
    /// region's tag may be issued again (G.3), its id never is.
    pub fn is_own_default(&self, selection: Selection) -> bool {
        selection.lease.is_none()
            && self.default.is_some_and(|default| {
                default.region == selection.region && default.sub == Some(selection.subdivision)
            })
    }

    /// Whether a domain is selected, or the process allocates in a shared region by default: its allocations
    /// go by the innermost selection then.
    pub fn has_selection(&self) -> bool {
        !self.alloc_stack.is_empty()
    }

    /// The process enters the transaction aged `age` (ADR-020 I.1, A.1): an attempt's entry — the
    /// first attempt's and every retried one's —, and a member's start (WS-F4.1), whose context
    /// joins its transaction's family. From here every verdict path tells the transaction's own
    /// transaction-local grants, its family's, from other transactions' (`crate::Grant::locality`).
    /// No cache is flushed: the family changes no admission (see [`family`](Self::family)).
    #[inline]
    pub fn enter_transaction(&mut self, age: AttemptId) {
        self.family = Some(age);
    }

    /// The process leaves its transaction (ADR-020 I.1): an attempt's commit, its rollback — for
    /// a retry the retry point runs outside any attempt —, a member's end.
    #[inline]
    pub fn leave_transaction(&mut self) {
        self.family = None;
        self.forget_suspended();
    }

    /// An attempt, or a layer of one, has ended: no wait follows the access that was told to wait last, whose
    /// object may be one that the attempt has allocated and that goes with its chunks.
    #[inline]
    pub fn forget_suspended(&mut self) {
        self.suspended = None;
    }

    /// Admits `tag` for `op` after a successful slow-path check (a write verdict also admits
    /// reads; a read verdict never admits writes; denials are never admitted).
    #[inline]
    pub fn admit(&mut self, tag: Tag, op: Access) {
        let way = (tag.0 as usize) & (CACHE_WAYS - 1);
        self.cache_rd[way] = tag.0;
        if op == Access::Write {
            self.cache_wr[way] = tag.0;
        }
        #[cfg(feature = "barrier-stats")]
        self.stats.admitted(tag, op);
    }

    /// The fast-path probe: two loads and one compare.
    #[inline]
    pub fn permits(&self, tag: Tag, op: Access) -> bool {
        let way = (tag.0 as usize) & (CACHE_WAYS - 1);
        let set = match op {
            Access::Read => &self.cache_rd,
            Access::Write => &self.cache_wr,
        };
        set[way] == tag.0
    }

    /// Admits `tag`, a shared region's subdivision, into [`cache_sh`](Self::cache_sh) after the
    /// slow path answered its shared verdict (ADR-019 J.3; WS-A9.4).
    #[inline]
    pub fn admit_shared(&mut self, tag: Tag) {
        self.cache_sh[(tag.0 as usize) & (CACHE_WAYS - 1)] = tag.0;
    }

    /// The probe of [`cache_sh`](Self::cache_sh): one load and one compare (ADR-019 J.3). The
    /// barrier syncs the set with the tables' shared epoch first ([`sync_shared`](Self::sync_shared)).
    #[inline]
    pub fn permits_shared(&self, tag: Tag) -> bool {
        self.cache_sh[(tag.0 as usize) & (CACHE_WAYS - 1)] == tag.0
    }

    /// Brings [`cache_sh`](Self::cache_sh) to the shared epoch `epoch` (ADR-019 J.6): empties it
    /// when a quiescence round has installed a registration or a grant over a shared region since
    /// its entries were admitted, so no execution keeps a shared verdict across such a round —
    /// also one whose process no flush reached. One compare while nothing was installed.
    #[inline]
    pub fn sync_shared(&mut self, epoch: u64) {
        if self.sh_epoch != epoch {
            self.cache_sh = [EMPTY; CACHE_WAYS];
            self.sh_epoch = epoch;
        }
    }

    /// Empties the three caches (quiescence handshake, grant acceptance, registration, sealing;
    /// ADR-019 J.3, J.6: the shared set with the other two).
    pub fn flush(&mut self) {
        self.cache_rd = [EMPTY; CACHE_WAYS];
        self.cache_wr = [EMPTY; CACHE_WAYS];
        self.cache_sh = [EMPTY; CACHE_WAYS];
        #[cfg(feature = "barrier-stats")]
        self.stats.flushed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_are_per_operation_tag_sets() {
        let mut c = AuthorityContext::new(7, RegionId(1), SubdivisionId(3));
        assert_eq!(c.home_tag(), Tag(3));
        assert!(!c.permits(Tag(3), Access::Read) && !c.permits(Tag(3), Access::Write));
        c.admit(Tag(3), Access::Read);
        assert!(c.permits(Tag(3), Access::Read));
        assert!(
            !c.permits(Tag(3), Access::Write),
            "a read verdict never admits writes"
        );
        c.admit(Tag(3), Access::Write);
        assert!(c.permits(Tag(3), Access::Write) && c.permits(Tag(3), Access::Read));
        // A colliding tag evicts (direct-mapped by tag & 15).
        c.admit(Tag(19), Access::Write);
        assert!(c.permits(Tag(19), Access::Write) && !c.permits(Tag(3), Access::Write));
        c.flush();
        assert!(!c.permits(Tag(19), Access::Read) && !c.permits(Tag(19), Access::Write));
        // The empty marker never matches a reserved tag.
        assert!(!c.permits(Tag::RUNTIME, Access::Read) && !c.permits(Tag::VALUE, Access::Read));
        // ADR-019 J.3: the shared set is a third set, apart from the two, and flushed with them.
        assert!(!c.permits_shared(Tag(21)));
        c.admit_shared(Tag(21));
        assert!(c.permits_shared(Tag(21)));
        assert!(
            !c.permits(Tag(21), Access::Read) && !c.permits(Tag(21), Access::Write),
            "a shared verdict never enters the read and write sets"
        );
        c.flush();
        assert!(!c.permits_shared(Tag(21)));
        assert!(!c.permits_shared(Tag::RUNTIME));
        // J.6: a later shared epoch empties the third set, alone; the same epoch keeps it.
        c.admit(Tag(3), Access::Write);
        c.admit_shared(Tag(21));
        c.sync_shared(0);
        assert!(c.permits_shared(Tag(21)));
        c.sync_shared(1);
        assert!(!c.permits_shared(Tag(21)) && c.permits(Tag(3), Access::Write));
        assert_eq!(c.sh_epoch, 1);
    }

    #[test]
    fn only_for_turn_sets_the_actor() {
        let plain = AuthorityContext::new(7, RegionId(1), SubdivisionId(3));
        assert_eq!(plain.actor, None);
        let turn = AuthorityContext::for_turn(8, RegionId(2), SubdivisionId(4), ActorId::new(5, 1));
        assert_eq!(turn.actor, Some(ActorId::new(5, 1)));
        assert_eq!((turn.pid, turn.home_tag()), (8, Tag(4)));
        assert!(
            !turn.permits(Tag(4), Access::Read),
            "a turn starts with empty caches"
        );
    }

    #[test]
    fn a_context_joins_its_transactions_family_where_the_mode_switches() {
        // ADR-020 I.1 (slice M6.0 declared the field, WS-A10.1 sets it): every constructor starts
        // outside any transaction; an attempt's entry (and a member's start) enters the family of
        // the transaction's age, its commit or rollback leaves it, and neither touches the caches,
        // which hold admissions the family does not change.
        let turn = AuthorityContext::for_turn(8, RegionId(2), SubdivisionId(4), ActorId::new(5, 1));
        for c in [
            AuthorityContext::new(7, RegionId(1), SubdivisionId(3)),
            turn,
            AuthorityContext::unbound(9),
        ] {
            assert_eq!(c.family, None);
        }
        let mut c = AuthorityContext::new(7, RegionId(1), SubdivisionId(3));
        c.admit(Tag(3), Access::Write);
        c.enter_transaction(AttemptId(40));
        assert_eq!(c.family, Some(AttemptId(40)));
        assert!(c.permits(Tag(3), Access::Write), "no flush");
        c.leave_transaction();
        assert_eq!(c.family, None);
        assert!(c.permits(Tag(3), Access::Write), "no flush");
    }

    #[test]
    fn an_unbound_home_is_bound_once() {
        // ADR-018 G.3: a child's context starts without its region; the allocation path binds it.
        let mut c = AuthorityContext::unbound(9);
        assert!(!c.has_home());
        assert_eq!(c.home.region, crate::tables::NO_REGION);
        assert_eq!(
            c.home_tag(),
            Tag::RUNTIME,
            "no program allocation receives it"
        );
        assert_eq!((c.pid, c.actor), (9, None));
        c.bind_home(RegionId(4), SubdivisionId(7));
        assert!(c.has_home());
        assert_eq!(c.home_tag(), Tag(7));
        assert_eq!(c.alloc_tag(), Tag(7));
        assert!(AuthorityContext::new(1, RegionId(0), SubdivisionId(2)).has_home());
    }

    #[test]
    fn selection_stack_push_pop_and_replace() {
        let mut c = AuthorityContext::new(1, RegionId(1), SubdivisionId(3));
        let a = Selection::region(RegionId(2), SubdivisionId(4));
        let b = Selection {
            lease: Some(LeaseIdx::new(1, 0)),
            ..Selection::region(RegionId(3), SubdivisionId(5))
        };
        assert_eq!(c.alloc_tag(), Tag(3));
        assert!(!c.has_selection());
        let depth = c.push_selection(a);
        assert_eq!((depth, c.alloc_tag()), (0, Tag(4)));
        c.push_selection(b);
        assert_eq!(c.alloc_tag(), Tag(5));
        assert_eq!(
            c.current_selection().lease,
            Some(LeaseIdx::new(1, 0)),
            "a lease selection (ADR-018 A.7)"
        );
        c.restore_selection_depth(depth);
        assert_eq!(c.alloc_tag(), Tag(3));
        c.restore_selection_depth(depth);
        c.set_selection(Some(a));
        c.set_selection(Some(b));
        assert_eq!((c.alloc_stack.len(), c.alloc_tag()), (1, Tag(5)));
        c.set_selection(Some(a));
        assert_eq!(c.alloc_tag(), Tag(4));
        c.set_selection(None);
        assert_eq!((c.alloc_tag(), c.has_selection()), (Tag(3), false));
        assert_eq!(c.current_selection(), c.home);
    }

    #[test]
    fn the_own_default_lease_is_told_by_its_region_and_its_subdivision() {
        // A tag of a retired region may be issued again (ADR-018 G.3): a selection of that region
        // is not the default lease whose fresh storage now carries the tag.
        let mut c = AuthorityContext::unbound(7);
        let own = Selection::region(RegionId(4), SubdivisionId(9));
        assert!(!c.is_own_default(own), "no default lease");
        let mut default = DefaultLease::under(RegionId(4), SubdivisionId(5), None, None);
        c.default = Some(default);
        assert!(!c.is_own_default(own), "no fresh storage yet");
        default.sub = Some(SubdivisionId(9));
        c.default = Some(default);
        assert!(c.is_own_default(own));
        assert!(!c.is_own_default(Selection::region(RegionId(2), SubdivisionId(9))));
        assert!(!c.is_own_default(Selection::region(RegionId(4), SubdivisionId(5))));
        let leased = Selection {
            lease: Some(LeaseIdx::new(0, 0)),
            ..own
        };
        assert!(!c.is_own_default(leased), "an explicit lease");
    }
}
