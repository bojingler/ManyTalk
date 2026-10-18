//! The lease record of structured execution (ADR-018 B.2; §4.15–4.16, §4.21–4.23, §27.6.2,
//! §27.6.9): the admission and settlement obligation of one borrow or allocation lease, under
//! the [`LeaseIdx`] the authority tables' grant entry shares.
//!
//! **Slice M4.0 declares the types only** (ADR-018 A.5): no slab holds a `LeaseRecord` yet and
//! nothing accepts one. [`crate::Plan::leases`] is committed against
//! [`crate::Capacities::leases`] by [`crate::Ledger::reserve`]; WS-A6 adds the slab, acceptance
//! and the allocation-free return (B.6), WS-A8 the allocation leases' tree, quota and temporary
//! footprints (C). Like every record of this crate a lease record holds raw ids only — this crate
//! depends on `mt-core` alone — and its one oop, the handle, is a ledger root.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use mt_core::{ActorId, AttemptId, ChildIdx, LeaseIdx, Oop, Pid, ScopeIdx};

use crate::WaitList;

/// What a lease grants (§4.15.2, §4.21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeaseKind {
    /// An exclusive borrow of a footprint (§4.15.4).
    Exclusive,
    /// A read-only borrow of a footprint (§4.15.5).
    ReadOnly,
    /// An allocation lease into a destination region (§4.21).
    Allocation,
}

/// The class of a grant (ADR-006 hook 6): ordinary, or transaction-local to one attempt (M5;
/// declared now and unused before it, §4.16.5–4.16.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrantClass {
    /// An ordinary grant: never waited for (§4.11.3); a conflicting request is `BorrowConflict`.
    Ordinary,
    /// A transaction-local grant of one attempt (M5).
    TransactionLocal(AttemptId),
}

/// Lifecycle of a [`LeaseRecord`] (ADR-018 B.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum LeaseState {
    /// Capacity reserved, nothing established.
    Reserved = 0,
    /// Accepted: the grant is installed and the holder may use it.
    Active = 1,
    /// Return in progress: no new delegation (B.6, first step).
    Returning = 2,
    /// Returned: the grant is gone; the record is freed once its holder has settled.
    Returned = 3,
}

impl LeaseState {
    /// The state with numeric value `v` (anything unknown reads as returned).
    pub const fn from_u8(v: u8) -> LeaseState {
        match v {
            0 => LeaseState::Reserved,
            1 => LeaseState::Active,
            2 => LeaseState::Returning,
            _ => LeaseState::Returned,
        }
    }
}

/// The designated execution that holds a lease (§7.5): a fork's child record, or one invocation
/// of a collection or reduction, which has no child record (ADR-018 F.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    /// A forked child (or an independent child of M2's machinery).
    Child(ChildIdx),
    /// Position `n` of the structured operation `scope`.
    Invocation(ScopeIdx, u32),
}

/// Who issued a lease (§4.15.3 step 1): the owner of the footprint's region — a process, or the
/// active turn of its actor — or the holder of a live lease that delegates part of it (B.8, C.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Issuer {
    /// The owning principal: its process and, for a turn, its actor.
    Owner {
        /// The issuing process.
        pid: Pid,
        /// The actor whose turn issued it, if any.
        actor: Option<ActorId>,
    },
    /// A delegating lease: this lease is its child in the lease tree.
    Lease(LeaseIdx),
}

/// The admission and settlement obligation of one lease (ADR-018 B.2): its lifecycle, its place
/// in the lease tree and in its holder's chain, what it covers and the processes waiting for its
/// return. Every link is a raw id secured at acceptance, so a return walks and unlinks without
/// allocating (§27.6.8; B.6).
#[derive(Debug)]
pub struct LeaseRecord {
    /// Lifecycle ([`LeaseState`]).
    pub state: AtomicU8,
    /// What the lease grants.
    pub kind: LeaseKind,
    /// Ordinary or transaction-local (M5).
    pub class: GrantClass,
    /// The designated execution.
    pub holder: Holder,
    /// The holder's pid.
    pub holder_pid: Pid,
    /// The issuer.
    pub issuer: Issuer,
    /// The `FootprintId` of a borrow; the fresh `SubdivisionId` of an allocation lease.
    pub footprint: u32,
    /// The `RegionId` of an allocation lease's destination.
    pub destination: u32,
    /// The remaining redelegation depth (§4.22.12.3).
    pub depth: u8,
    /// The lease carrying the tree's quota (C.6), if the tree has one.
    pub quota: Option<LeaseIdx>,
    /// The words of fresh storage the tree may still allocate, kept in the root lease of a
    /// quoted tree (C.6: descendants charge it).
    pub quota_words: AtomicU64,
    /// The parent in the lease tree (the issuing lease of a delegation).
    pub parent: Option<LeaseIdx>,
    /// The first child in the lease tree.
    pub first_child: Option<LeaseIdx>,
    /// The next sibling in the lease tree.
    pub next_sibling: Option<LeaseIdx>,
    /// The holder's next lease (the chain `Interpreter::return_all` walks, B.6).
    pub holder_next: Option<LeaseIdx>,
    /// The first temporary `FootprintId` the lease issued (chained in the tables, C.7).
    pub temporaries: Option<u32>,
    /// The highest orec version an exclusive shared-storage grant replaced (B.5).
    pub saved_version: u64,
    /// The processes waiting for this lease to return (B.6).
    pub waiters: WaitList,
    /// The `borrow_lease` or `allocation_lease` handle, `Oop::NULL` until materialised (a
    /// ledger root).
    pub handle: Oop,
}

impl LeaseRecord {
    /// The lifecycle state.
    pub fn state(&self) -> LeaseState {
        LeaseState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// Visits the record's oops.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lease_record_is_plain_data_with_one_root() {
        let mut record = LeaseRecord {
            state: AtomicU8::new(LeaseState::Active as u8),
            kind: LeaseKind::Allocation,
            class: GrantClass::Ordinary,
            holder: Holder::Invocation(ScopeIdx::new(1, 0), 7),
            holder_pid: Pid(1 << 40),
            issuer: Issuer::Owner {
                pid: Pid(2),
                actor: None,
            },
            footprint: 9,
            destination: 4,
            depth: 3,
            quota: None,
            quota_words: AtomicU64::new(0),
            parent: Some(LeaseIdx::new(0, 1)),
            first_child: None,
            next_sibling: None,
            holder_next: None,
            temporaries: None,
            saved_version: 0,
            waiters: WaitList::new(),
            handle: Oop::small_integer(5).unwrap(),
        };
        assert_eq!(record.state(), LeaseState::Active);
        record
            .state
            .store(LeaseState::Returning as u8, Ordering::Release);
        assert_eq!(record.state(), LeaseState::Returning);
        assert_eq!(LeaseState::from_u8(3), LeaseState::Returned);
        assert_eq!(LeaseState::from_u8(200), LeaseState::Returned);
        assert_ne!(
            GrantClass::TransactionLocal(AttemptId(1)),
            GrantClass::Ordinary
        );
        assert_ne!(
            Issuer::Lease(LeaseIdx::new(0, 1)),
            Issuer::Lease(LeaseIdx::new(0, 2))
        );
        let mut visited = 0;
        record.trace(&mut |_| visited += 1);
        assert_eq!(visited, 1, "the handle is the record's only oop");
    }
}
