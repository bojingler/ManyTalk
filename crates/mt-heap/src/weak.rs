//! The collector's **weak policy** (ADR-023 B.2, C, D.6; slice WS-W2.1; spec §28.4, §29, §1.2):
//! what one collection does with the referents of a weak object, decided by that object's own H1
//! tag, and how the leader learns which owners are inside a transaction attempt at the stop.
//!
//! **The policy table** (B.2), at runtime layout version 10, by the weak object's tag:
//!
//! - 0, runtime-protected (the runtime's own tables): [`Allocation`](WeakTreatment::Allocation),
//!   every referent nothing else reaches cleared, a value's allocation included;
//! - 1, immutable contents (no operation makes a weak object read-only):
//!   [`Strong`](WeakTreatment::Strong);
//! - 2, region 0, and a shared region's (C.2): [`Strong`](WeakTreatment::Strong), since a clear
//!   would be a write no orec records;
//! - a region a live borrow or grant lends, a lease's fresh storage included (C.3 b), and a private
//!   region whose owning domain is inside a transaction attempt at the stop (C.3 a):
//!   [`Strong`](WeakTreatment::Strong) for that collection;
//! - any other private region's — a process's or an actor's —, and an escrowed, retired or
//!   discarded region's: [`Application`](WeakTreatment::Application), an identity referent nothing
//!   else reaches cleared, a value referent kept.
//!
//! The heap knows the reserved tags only ([`reserved_treatment`]); every other row is the
//! authority tables', which the runtime's [`CollectionHooks`](crate::CollectionHooks) answer through
//! [`CollectionHooks::weak_policy`](crate::CollectionHooks::weak_policy) (`mt_authority::TagReissue`
//! since slice WS-W2.1). A heap whose runtime registered no hooks — a bare heap, a test's — applies
//! [`DefaultWeakPolicy`], the table without the tables: tag 0 allocation-weak, tags 1 and 2 strong,
//! every other application-weak. An image's relocation applies the load's ([`LoadPolicy`], D.6):
//! every weak object strong but the runtime's tables, since the save cleared what nothing reached
//! and no attempt or lend exists yet.
//!
//! **The owners inside attempts** (C.3 a). They are computed once per collection, by the leader,
//! from the processes it traces: the scheduler's parked processes and the running ones the workers
//! lend at the handshake are exactly the processes a collection must trace, so each reports itself
//! while it is traced — a process inside a transaction attempt calls [`note_inside_attempt`] from
//! its `Roots::trace` (`mt_process::Process`) —, and the leader collects the reports on its own
//! thread, where every root set is traced (`gc`'s `copy`), and hands them to the hooks. Nothing on
//! an access path changes, and a process outside an attempt pays one test of its attempt id.
//!
//! **Where the treatment is applied** (`gc`'s copier). The copy records every weak object it moves
//! without scanning its slots; once the roots are traced and the scan has drained, the leader asks
//! the policy for each recorded object's tag — once per run of one tag — and forwards the slots of a
//! strong one as a pointer object's and the value referents of an application-weak one, scans again,
//! and repeats until no weak object is left undecided. The weak pass then follows the referents that
//! survived and clears the others (`GcStats::weak_refs_cleared`). A heap without weak objects asks
//! nothing.

use std::cell::RefCell;

use mt_core::ActorId;
use mt_core::layout::IMAGE_SHARED_TAG;

/// What one collection does with the referents of one weak object (ADR-023 B.2), decided by the
/// weak object's H1 tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeakTreatment {
    /// **Allocation-weak** (tag 0, the runtime's own tables — the non-resumable records of
    /// `mt_interp`'s world): every referent nothing else reaches is cleared, a value's allocation
    /// included, which is what the heap's weak format did before the policy. Nothing
    /// application-visible compares those entries.
    Allocation,
    /// **Application-weak** (a private region's, an escrowed, retired or discarded one's): an
    /// identity referent nothing else reaches is cleared; a value referent is kept, with every
    /// reference it embeds (§1.2: a value has no allocation lifetime to end, and clearing one while
    /// an identical value lives would expose allocation identity). Since D47 no store places a value
    /// in a weak slot, so keeping one is the collector's defence, never reached through the corpus.
    Application,
    /// **Strong** for this collection: every slot traced as a pointer object's — tag 1, region 0
    /// and the shared regions (C.2), a lent region or a lease's fresh storage, an owner inside a
    /// transaction attempt (C.3), and every weak object of a loaded image but the runtime's (D.6).
    Strong,
}

/// The weak policy of one collection (ADR-023 B.2): the treatment of the weak objects whose H1 tag
/// is `tag`. The collection's leader asks it inside its round, the world stopped, after every root
/// set has been traced — so it may take a lock the roots' tracing takes —, once for each run of
/// weak objects of one tag; it must not allocate in the heap. A closure `FnMut(u32) ->
/// WeakTreatment` is a policy.
pub trait WeakPolicy {
    /// The treatment of the weak objects of `tag` in this collection.
    fn treatment(&mut self, tag: u32) -> WeakTreatment;
}

impl<F: FnMut(u32) -> WeakTreatment> WeakPolicy for F {
    fn treatment(&mut self, tag: u32) -> WeakTreatment {
        self(tag)
    }
}

/// The treatment of a reserved tag, which the heap decides without the authority tables (ADR-023
/// B.2, C.2; ADR-001): tag 0 (runtime-protected) allocation-weak, tag 1 (immutable contents) and
/// region 0's tag 2 strong; `None` for every tag a subdivision may carry.
pub const fn reserved_treatment(tag: u32) -> Option<WeakTreatment> {
    match tag {
        0 => Some(WeakTreatment::Allocation),
        1 | IMAGE_SHARED_TAG => Some(WeakTreatment::Strong),
        _ => None,
    }
}

/// B.2's table without the authority tables: the policy of a heap whose runtime registered no
/// [`CollectionHooks`](crate::CollectionHooks) — the reserved tags as [`reserved_treatment`] gives
/// them, every other application-weak (no shared region, lend or attempt is known to the heap
/// alone). The runtime registers its hooks before anything runs (`mt_interp`'s
/// `install_tag_census`, which the session calls), so this is a bare heap's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefaultWeakPolicy;

impl WeakPolicy for DefaultWeakPolicy {
    fn treatment(&mut self, tag: u32) -> WeakTreatment {
        reserved_treatment(tag).unwrap_or(WeakTreatment::Application)
    }
}

/// The load's policy (ADR-023 D.6): an image's relocation (`Heap::load`) holds every weak object
/// strongly but the runtime's own tables, which keep the runtime's treatment — the save cleared
/// what nothing reached, and no attempt or lend exists yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadPolicy;

impl WeakPolicy for LoadPolicy {
    fn treatment(&mut self, tag: u32) -> WeakTreatment {
        if tag == 0 {
            WeakTreatment::Allocation
        } else {
            WeakTreatment::Strong
        }
    }
}

/// An owner inside a transaction attempt at a collection's stop (ADR-023 C.3 a), whose regions'
/// weak objects hold strongly for that collection: the logical process (its pid, the domain of its
/// own regions) and, for a process that runs an actor's turn, the actor (the domain of the actor's
/// regions). Reported by the process itself as the collection traces it
/// ([`note_inside_attempt`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AttemptOwner {
    /// The process's pid (48 bits, ADR-018 A.1).
    pub pid: u64,
    /// The actor whose turn the process runs, if any.
    pub actor: Option<ActorId>,
}

thread_local! {
    /// The owners inside attempts reported on this thread while a collection's leader traces its
    /// roots: `Some` only between [`begin_reports`] and [`end_reports`].
    static INSIDE_ATTEMPTS: RefCell<Option<Vec<AttemptOwner>>> = const { RefCell::new(None) };
}

/// Reports, from a root holder's `Roots::trace`, a process inside a transaction attempt (ADR-023
/// C.3 a): `mt_process::Process` calls it when its attempt id is set. While a collection's leader
/// traces its roots the report joins the collection's owners inside attempts; at any other time —
/// an image save's enumeration of its persisted roots, a test's trace — it does nothing. Never
/// allocates in the heap.
pub fn note_inside_attempt(owner: AttemptOwner) {
    INSIDE_ATTEMPTS.with(|reports| {
        if let Some(owners) = reports.borrow_mut().as_mut() {
            owners.push(owner);
        }
    });
}

/// Opens this thread's reports for a collection's root tracing (the leader, `gc`'s `copy`).
pub(crate) fn begin_reports() {
    INSIDE_ATTEMPTS.with(|reports| *reports.borrow_mut() = Some(Vec::new()));
}

/// Closes this thread's reports and answers them, in report order (a process traced twice would
/// report twice; the policy treats them as a set).
pub(crate) fn end_reports() -> Vec<AttemptOwner> {
    INSIDE_ATTEMPTS.with(|reports| reports.borrow_mut().take().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserved_tags_have_their_treatment_without_the_tables() {
        // ADR-023 B.2: tag 0 the runtime's tables, tag 1 and region 0 strong; every other tag is
        // a subdivision's, which only the authority tables decide.
        assert_eq!(reserved_treatment(0), Some(WeakTreatment::Allocation));
        assert_eq!(reserved_treatment(1), Some(WeakTreatment::Strong));
        assert_eq!(
            reserved_treatment(IMAGE_SHARED_TAG),
            Some(WeakTreatment::Strong)
        );
        assert_eq!(reserved_treatment(3), None);
        assert_eq!(reserved_treatment(u32::MAX - 1), None);
        let mut default = DefaultWeakPolicy;
        assert_eq!(default.treatment(0), WeakTreatment::Allocation);
        assert_eq!(default.treatment(2), WeakTreatment::Strong);
        assert_eq!(default.treatment(7), WeakTreatment::Application);
        let mut load = LoadPolicy;
        assert_eq!(load.treatment(0), WeakTreatment::Allocation);
        assert_eq!(load.treatment(7), WeakTreatment::Strong);
        let mut closure = |tag: u32| {
            if tag == 9 {
                WeakTreatment::Strong
            } else {
                WeakTreatment::Application
            }
        };
        assert_eq!(
            WeakPolicy::treatment(&mut closure, 9),
            WeakTreatment::Strong
        );
    }

    #[test]
    fn reports_are_collected_only_between_begin_and_end() {
        // ADR-023 C.3: outside a collection's root tracing a report is dropped.
        let owner = AttemptOwner {
            pid: 42,
            actor: None,
        };
        note_inside_attempt(owner);
        assert!(end_reports().is_empty(), "no reports outside a trace");
        begin_reports();
        note_inside_attempt(owner);
        note_inside_attempt(AttemptOwner {
            pid: 43,
            actor: Some(ActorId::new(1, 0)),
        });
        let reported = end_reports();
        assert_eq!(reported.len(), 2);
        assert_eq!(reported[0], owner);
        note_inside_attempt(owner);
        assert!(end_reports().is_empty(), "closed again");
    }
}
