//! The per-process authority context: home domain, allocation-domain stack and the two
//! per-operation tag-set caches (ADR-002).

use mt_core::{ActorId, LeaseIdx, Tag};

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
    /// The process's own region and root subdivision (§4.3 default allocation).
    pub home: Selection,
    /// Selected allocation domains, innermost last (`allocateDuring:`, §4.12.2).
    pub alloc_stack: Vec<Selection>,
    /// The leases the process holds (ADR-018 B.2): borrows and allocation leases its accepted
    /// plans granted it, filled when the process materialises and shrunk when one returns. The
    /// barrier's slow path admits a non-owner through the grant of one of them; an index whose
    /// lease has returned names no grant and admits nothing.
    pub leases: Vec<LeaseIdx>,
    /// Tags that may be read: a hit at `tag & 15` equal to `tag` means "read allowed".
    pub cache_rd: [u32; CACHE_WAYS],
    /// Tags that may be written.
    pub cache_wr: [u32; CACHE_WAYS],
}

/// The value of an empty cache entry: no subdivision ever carries it (the table would need
/// 2^32 entries), and the two reserved tags 0 and 1 are dispatched before any probe.
const EMPTY: u32 = u32::MAX;

impl AuthorityContext {
    /// A context for process `pid` whose home region is `region` with root subdivision
    /// `subdivision`. Both caches start empty; the home tag is admitted at the first access.
    pub fn new(pid: u64, region: RegionId, subdivision: SubdivisionId) -> AuthorityContext {
        AuthorityContext {
            pid,
            actor: None,
            home: Selection::region(region, subdivision),
            alloc_stack: Vec::new(),
            leases: Vec::new(),
            cache_rd: [EMPTY; CACHE_WAYS],
            cache_wr: [EMPTY; CACHE_WAYS],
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

    /// Replaces the current selection (`AllocationDomain privateSelect:`): `None` restores the
    /// process's own region, `Some` replaces the innermost selection or pushes the first one.
    /// The Smalltalk side nests these through `ensure:`, so a replace-and-restore pair leaves
    /// the stack as it was.
    pub fn set_selection(&mut self, selection: Option<Selection>) {
        match selection {
            None => self.alloc_stack.clear(),
            Some(s) => match self.alloc_stack.last_mut() {
                Some(top) => *top = s,
                None => self.alloc_stack.push(s),
            },
        }
    }

    /// Whether an explicit selection is active (`AllocationDomain current` answers non-nil).
    pub fn has_selection(&self) -> bool {
        !self.alloc_stack.is_empty()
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

    /// Empties both caches (quiescence handshake, grant acceptance, registration, sealing).
    pub fn flush(&mut self) {
        self.cache_rd = [EMPTY; CACHE_WAYS];
        self.cache_wr = [EMPTY; CACHE_WAYS];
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
}
