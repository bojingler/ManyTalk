//! The lease records of structured execution (ADR-018 B.2; §4.15–4.16, §4.21–4.23, §27.6.2,
//! §27.6.9): the admission and settlement obligation of one borrow or allocation lease, under
//! the [`LeaseIdx`] the authority tables' grant entry shares.
//!
//! **The slab (WS-A6, slice A6.1).** [`Ledger::reserve`](crate::Ledger::reserve) commits a plan's
//! leases against [`crate::Capacities::leases`] and *takes their slots* at once, so the indices
//! are known before acceptance ([`crate::Reservation::lease_idx`]): the authority tables install
//! the grants under them — the acceptance point of B.3 step 4 — and only then does
//! [`Ledger::accept_lease`](crate::Ledger::accept_lease) fill the records, which cannot fail.
//! Each record is linked into its holder's chain (`holder_next`, headed by the holder's pid) and
//! into the lease tree under the lease it was delegated from (`parent`, `first_child`,
//! `next_sibling`). A return ([`Ledger::begin_lease_return`](crate::Ledger::begin_lease_return),
//! then [`Ledger::finish_lease_return`](crate::Ledger::finish_lease_return) once the tables
//! removed the grant) unlinks the record, wakes the processes waiting for it and frees it, all
//! without allocating (§27.6.8, B.6): every link was secured at acceptance and the chain heads'
//! capacity at reservation. WS-A8 adds the allocation leases' quota and temporary footprints (C)
//! on the same records, slice A9 whether one is delegable and how many structured children's
//! default allocation leases live beneath it (ADR-018 A9.1, A9.3). Like every record of this crate a lease record holds raw
//! ids only — this crate depends on `mt-core` alone — and its one oop, the handle, is a ledger
//! root.
//!
//! A returned record is freed at once rather than when its holder settles (B.6 keeps it until
//! then): a stale index — the holder's `BorrowLease` handle, its context's lease list — reads as
//! returned through the slot's advanced generation, so nothing needs the record afterwards
//! (ADR-018 "Implementation notes (WS-A6)").

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use mt_core::{ActorId, AttemptId, ChildIdx, LeaseIdx, NoAllocZone, Oop, Pid, ScopeIdx};

use crate::{Ledger, Reservation, Slab, WaitList, lock};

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

/// The class of a grant (ADR-006 hook 6): ordinary, or transaction-local to one transaction (M5;
/// declared now and unused before it, §4.16.5–4.16.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrantClass {
    /// An ordinary grant: never waited for (§4.11.3); a conflicting request is `BorrowConflict`.
    Ordinary,
    /// A transaction-local grant of the transaction of this **age** — its first attempt's id,
    /// kept across retries, which names the transaction and every family in it (§4.11.6, §4.16.5;
    /// ADR-019 F.3; ADR-020 A.1, I.1; slice WS-A10.1, which replaced WS-A9.3's granting attempt
    /// id): an external execution that meets only such grants coordinates instead of failing
    /// (§4.16.6), another execution of the same transaction meets `OwnershipError`, and the
    /// holder and its delegates are admitted by the lease in their context.
    TransactionLocal(AttemptId),
}

impl GrantClass {
    /// The age of the transaction a transaction-local grant belongs to (ADR-020 A.1); `None` for
    /// an ordinary grant.
    pub const fn age(self) -> Option<AttemptId> {
        match self {
            GrantClass::Ordinary => None,
            GrantClass::TransactionLocal(age) => Some(age),
        }
    }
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
/// of a collection or reduction, which has no child record (ADR-018 F.3), or — for a
/// transaction-local grant (§4.16.5; ADR-019 F.3) — the attempt itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    /// A forked child (or an independent child of M2's machinery).
    Child(ChildIdx),
    /// Position `n` of the structured operation `scope`.
    Invocation(ScopeIdx, u32),
    /// A transaction's attempt that holds a transaction-local grant itself (ADR-019 F.3; slice
    /// WS-A9.3): the grant API's grants for a live attempt, which M5's Rust harness installs and
    /// M6's closed children replace by their invocations. Its process is the record's
    /// `holder_pid`; the attempt's record lists the lease (`Attempt::local_grants`) and returns
    /// it at every end of the attempt, so no settlement looks the holder up.
    Attempt(AttemptId),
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
    pub footprint: u64,
    /// The `RegionId` of an allocation lease's destination, or of a borrow's footprint
    /// (`u64::MAX` for a borrow of shared storage, which has no region): the lease's region,
    /// which `RuntimeDiagnostics leases` names by its kind and diagnostic id (ADR-021 D.7, slice
    /// A11.1), never by an address.
    pub destination: u64,
    /// Whether the allocation lease may be redelegated (§4.22.2; ADR-018 A9.3): `false` for one
    /// its owner restricted as nondelegable.
    pub delegable: bool,
    /// How many structured children's default allocation leases live beneath this allocation
    /// lease (ADR-018 A9.1): they have no records of their own, and a return waits for them as for
    /// its sub-leases (B.6). Counted at their acceptance, discounted at their settlement.
    pub default_children: AtomicU32,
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
    pub temporaries: Option<u64>,
    /// The highest orec version an exclusive shared-storage grant replaced (B.5).
    pub saved_version: u64,
    /// The processes waiting for this lease to return (B.6).
    pub waiters: WaitList,
    /// The `borrow_lease` or `allocation_lease` handle, `Oop::NULL` until materialised (a
    /// ledger root).
    pub handle: Oop,
    /// Whether a sequential-lending operation reuses the record for every grant (ADR-018 B.7):
    /// a return keeps it `Returned` for the next grant, which advances its generation
    /// ([`Ledger::regrant_lease`]), and the operation frees it when it ends
    /// ([`Ledger::free_lease`]).
    pub sequential: bool,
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

/// What [`Ledger::accept_lease`] needs to fill a reserved lease record (ADR-018 B.2, B.3 step
/// 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaseInit {
    /// What the lease grants.
    pub kind: LeaseKind,
    /// Ordinary or transaction-local (M5).
    pub class: GrantClass,
    /// The designated execution.
    pub holder: Holder,
    /// The holder's pid: the head of its chain, which `Interpreter::return_all` walks.
    pub holder_pid: Pid,
    /// The issuer.
    pub issuer: Issuer,
    /// The `FootprintId` of a borrow; the fresh `SubdivisionId` of an allocation lease.
    pub footprint: u64,
    /// The `RegionId` of an allocation lease's destination, or of a borrow's footprint
    /// (`u64::MAX` for a borrow of shared storage, which has no region).
    pub destination: u64,
    /// Whether an allocation lease may be redelegated (§4.22.2; ADR-018 A9.3); `true` for a
    /// borrow.
    pub delegable: bool,
    /// The lease this one is delegated from (B.8, C.5): its parent in the lease tree.
    pub parent: Option<LeaseIdx>,
    /// Whether a sequential-lending operation reuses the record (B.7).
    pub sequential: bool,
}

/// A plain copy of a lease record's observable fields (what [`Ledger::lease`] answers; the
/// record stays behind the table's lock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaseInfo {
    /// Lifecycle.
    pub state: LeaseState,
    /// What the lease grants.
    pub kind: LeaseKind,
    /// Ordinary or transaction-local.
    pub class: GrantClass,
    /// The designated execution.
    pub holder: Holder,
    /// The holder's pid.
    pub holder_pid: Pid,
    /// The issuer.
    pub issuer: Issuer,
    /// The footprint (or fresh subdivision) id.
    pub footprint: u64,
    /// The lease's region id — an allocation lease's destination, a borrow's footprint's region
    /// — or `u64::MAX` for a borrow of shared storage (ADR-021 D.7: the diagnostics name it).
    pub destination: u64,
    /// Whether the allocation lease may be redelegated.
    pub delegable: bool,
    /// The structured children's default allocation leases that live beneath it (A9.1).
    pub default_children: u32,
    /// The parent in the lease tree.
    pub parent: Option<LeaseIdx>,
    /// The first live lease delegated from this one, if any.
    pub first_child: Option<LeaseIdx>,
    /// Processes waiting for the lease (or its sub-leases) to return.
    pub waiters: usize,
    /// The handle, `Oop::NULL` until materialised.
    pub handle: Oop,
}

impl LeaseInfo {
    fn of(record: &LeaseRecord) -> LeaseInfo {
        LeaseInfo {
            state: record.state(),
            kind: record.kind,
            class: record.class,
            holder: record.holder,
            holder_pid: record.holder_pid,
            issuer: record.issuer,
            footprint: record.footprint,
            destination: record.destination,
            delegable: record.delegable,
            default_children: record.default_children.load(Ordering::Acquire),
            parent: record.parent,
            first_child: record.first_child,
            waiters: record.waiters.len(),
            handle: record.handle,
        }
    }
}

/// The first step of a return (ADR-018 B.6; [`Ledger::begin_lease_return`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnStep {
    /// The index is stale or the lease already returned: nothing to do (a second return is a
    /// no-op, §4.16.1).
    Returned,
    /// The lease is `Returning` and a lease delegated from it still lives: the returner waits
    /// for it (`WaitReason::Lease`) and tries again.
    Wait(LeaseIdx),
    /// The lease is `Returning` and nothing lives beneath it: the tables may remove its grant,
    /// then [`Ledger::finish_lease_return`] completes the return.
    Ready,
}

/// The buckets of the [`HolderFilter`].
const HOLDER_BUCKETS: usize = 4096;

/// Which pids may hold a lease, readable without the lease lock (ADR-018 G.4; WS-A7, slice
/// A7.3): per bucket of pids, how many of them head a holder chain — counted where the chains'
/// heads come and go, under the lock. A pid whose bucket counts none holds no lease, so the
/// settlement of an invocation under a plan that lends it nothing of its own — a read-only
/// footprint is the operation's one grant, held under the invoker's pid (B.7) — asks the lease
/// table nothing, where every settling holder took the lease lock three times. A pid in a
/// counted bucket asks the table, as before. The endpoint records count their recipients in a
/// filter of their own the same way (slice A16): a settling process that receives no endpoint
/// skips the endpoint table's sweep.
#[derive(Debug)]
pub(crate) struct HolderFilter {
    buckets: Box<[AtomicU32]>,
}

impl Default for HolderFilter {
    fn default() -> HolderFilter {
        HolderFilter {
            buckets: (0..HOLDER_BUCKETS).map(|_| AtomicU32::new(0)).collect(),
        }
    }
}

impl HolderFilter {
    fn bucket(&self, pid: Pid) -> &AtomicU32 {
        let hash = pid.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 52;
        &self.buckets[hash as usize % HOLDER_BUCKETS]
    }

    /// `pid` became the head of a holder chain (under the lease lock), or the recipient of one
    /// more endpoint record.
    pub(crate) fn add(&self, pid: Pid) {
        self.bucket(pid).fetch_add(1, Ordering::Release);
    }

    /// `pid`'s chain lost its last lease (under the lease lock), or an endpoint record it
    /// received was freed.
    pub(crate) fn remove(&self, pid: Pid) {
        self.bucket(pid).fetch_sub(1, Ordering::Release);
    }

    /// Whether `pid` may hold a lease: `false` only when it heads no chain. A lease granted to
    /// `pid` — by its creator before it ran, or by itself — is counted before `pid` asks.
    pub(crate) fn may_hold(&self, pid: Pid) -> bool {
        self.bucket(pid).load(Ordering::Acquire) > 0
    }
}

/// How many entries the map of the chains' heads has room for, for each live or reserved lease. A
/// removed entry keeps its place until the map is tidied. An insertion that finds no free place
/// tidies the map where it is while at most half of the room is in use, and allocates a larger one
/// otherwise. With twice the room it never allocates, however often the heads change: every regrant
/// in input order removes one and inserts another.
const HEADS_ROOM: usize = 2;

/// The lease records (ADR-018 B.2, D.1): the slab, the slots reservations took and have not
/// filled, and the head of each holder's chain by pid. Behind the ledger's lease lock.
#[derive(Debug, Default)]
pub(crate) struct LeaseTable {
    pub(crate) slab: Slab<LeaseRecord>,
    /// Slots taken by reservations and not yet filled.
    pub(crate) reserved: u32,
    /// The first lease of each holder (by pid), the head of its `holder_next` chain. Its
    /// capacity is twice the number of the live and reserved leases ([`HEADS_ROOM`]), so
    /// acceptance never grows it.
    heads: HashMap<u64, LeaseIdx>,
    /// The holders' pids by bucket, shared with the ledger for lock-free negative answers.
    holders: Arc<HolderFilter>,
}

impl LeaseTable {
    /// An empty table counting its holders in `holders`.
    pub(crate) fn with_holders(holders: Arc<HolderFilter>) -> LeaseTable {
        LeaseTable {
            holders,
            ..LeaseTable::default()
        }
    }

    fn get(&self, idx: LeaseIdx) -> Option<&LeaseRecord> {
        self.slab.get(idx.slot, idx.generation)
    }

    fn get_mut(&mut self, idx: LeaseIdx) -> Option<&mut LeaseRecord> {
        self.slab.get_mut(idx.slot, idx.generation)
    }

    /// Makes `idx` the head of `pid`'s chain: an existing key is overwritten, a new one fits the
    /// capacity reserved with the lease's slot. Allocates nothing.
    fn set_head(&mut self, pid: Pid, idx: LeaseIdx) {
        match self.heads.get_mut(&pid.0) {
            Some(head) => *head = idx,
            None => {
                self.heads.insert(pid.0, idx);
                self.holders.add(pid);
            }
        }
    }

    /// Unlinks `idx` (of holder `pid`) from its holder's chain. Allocates nothing.
    fn unlink_holder(&mut self, idx: LeaseIdx, pid: Pid) {
        let next = self.get(idx).and_then(|r| r.holder_next);
        let Some(head) = self.heads.get(&pid.0).copied() else {
            return;
        };
        if head == idx {
            match next {
                Some(next) => self.set_head(pid, next),
                None => {
                    if self.heads.remove(&pid.0).is_some() {
                        self.holders.remove(pid);
                    }
                }
            }
            return;
        }
        let mut at = head;
        while let Some(record) = self.get(at) {
            match record.holder_next {
                Some(n) if n == idx => {
                    if let Some(record) = self.get_mut(at) {
                        record.holder_next = next;
                    }
                    return;
                }
                Some(n) => at = n,
                None => return,
            }
        }
    }

    /// Replaces `old` by `new` among the children of `parent` (a sequential record re-granted
    /// under its slot's next generation). Allocates nothing.
    fn rename_child(&mut self, parent: LeaseIdx, old: LeaseIdx, new: LeaseIdx) {
        let Some(first) = self.get(parent).and_then(|r| r.first_child) else {
            return;
        };
        if first == old {
            if let Some(p) = self.get_mut(parent) {
                p.first_child = Some(new);
            }
            return;
        }
        let mut at = first;
        while let Some(record) = self.get(at) {
            match record.next_sibling {
                Some(n) if n == old => {
                    if let Some(record) = self.get_mut(at) {
                        record.next_sibling = Some(new);
                    }
                    return;
                }
                Some(n) => at = n,
                None => return,
            }
        }
    }

    /// Unlinks `idx` from the children of `parent`. Allocates nothing.
    fn unlink_parent(&mut self, idx: LeaseIdx, parent: LeaseIdx) {
        let next = self.get(idx).and_then(|r| r.next_sibling);
        let Some(first) = self.get(parent).and_then(|r| r.first_child) else {
            return;
        };
        if first == idx {
            if let Some(p) = self.get_mut(parent) {
                p.first_child = next;
            }
            return;
        }
        let mut at = first;
        while let Some(record) = self.get(at) {
            match record.next_sibling {
                Some(n) if n == idx => {
                    if let Some(record) = self.get_mut(at) {
                        record.next_sibling = next;
                    }
                    return;
                }
                Some(n) => at = n,
                None => return,
            }
        }
    }
}

impl Ledger {
    /// Takes `n` lease slots for a reservation (ADR-018 B.3), growing the slab and the chain
    /// heads first, so that neither grows at acceptance; answers their indices in order.
    pub(crate) fn take_lease_slots(&self, n: u32) -> Vec<LeaseIdx> {
        let mut slots = Vec::with_capacity(n as usize);
        let mut table = lock(&self.leases);
        let total = table.slab.len() + table.reserved as usize + n as usize;
        table.slab.ensure_capacity(total);
        table.reserved += n;
        let heads = table.heads.len();
        table
            .heads
            .reserve((HEADS_ROOM * total).saturating_sub(heads));
        for _ in 0..n {
            let (slot, generation) = table
                .slab
                .take_free()
                .expect("the slab grew to cover the reservation");
            slots.push(LeaseIdx::new(slot, generation));
        }
        slots
    }

    /// Fills the next lease slot `reservation` took (ADR-018 B.3 step 4, after the tables
    /// installed the grant under its index) with an `Active` record, linked into its holder's
    /// chain and under its parent lease, and answers its index — the one
    /// [`Reservation::lease_idx`] answered for it. Cannot fail and allocates nothing. A
    /// sequential-lending record (`init.sequential`, B.7) is filled `Returned` instead, linked
    /// under its parent but in no holder's chain: each grant is [`Ledger::regrant_lease`]'s.
    ///
    /// # Panics
    ///
    /// When `reservation` holds no lease capacity, or the parent lease no longer lives (a
    /// programming error: a delegated lease is accepted while its issuer holds the parent).
    pub fn accept_lease(&self, reservation: &mut Reservation<'_>, init: LeaseInit) -> LeaseIdx {
        assert!(
            reservation.leases > 0,
            "accept_lease without a reserved lease record"
        );
        let idx = reservation.lease_slots[reservation.leases_accepted];
        let mut table = lock(&self.leases);
        let holder_next = table.heads.get(&init.holder_pid.0).copied();
        let next_sibling = init.parent.map(|parent| {
            table
                .get(parent)
                .expect("the parent lease lives while a delegation is accepted")
                .first_child
        });
        let state = if init.sequential {
            LeaseState::Returned
        } else {
            LeaseState::Active
        };
        let record = LeaseRecord {
            state: AtomicU8::new(state as u8),
            kind: init.kind,
            class: init.class,
            holder: init.holder,
            holder_pid: init.holder_pid,
            issuer: init.issuer,
            footprint: init.footprint,
            destination: init.destination,
            delegable: init.delegable,
            default_children: AtomicU32::new(0),
            quota: None,
            quota_words: AtomicU64::new(0),
            parent: init.parent,
            first_child: None,
            next_sibling: next_sibling.flatten(),
            holder_next: if init.sequential { None } else { holder_next },
            temporaries: None,
            saved_version: 0,
            waiters: WaitList::new(),
            handle: Oop::NULL,
            sequential: init.sequential,
        };
        let filled = table.slab.insert_taken(idx.slot, idx.generation, record);
        debug_assert!(
            filled,
            "a reserved lease slot is empty under its generation"
        );
        if let Some(parent) = init.parent
            && let Some(p) = table.get_mut(parent)
        {
            p.first_child = Some(idx);
        }
        if !init.sequential {
            table.set_head(init.holder_pid, idx);
        }
        table.reserved = table.reserved.saturating_sub(1);
        drop(table);
        reservation.leases -= 1;
        reservation.leases_accepted += 1;
        idx
    }

    /// A copy of the observable fields of lease `idx`, or `None` for a stale index (returned).
    pub fn lease(&self, idx: LeaseIdx) -> Option<LeaseInfo> {
        self.with_lease(idx, LeaseInfo::of)
    }

    /// Runs `f` on lease `idx` under the lease lock.
    pub fn with_lease<R>(&self, idx: LeaseIdx, f: impl FnOnce(&LeaseRecord) -> R) -> Option<R> {
        lock(&self.leases).get(idx).map(f)
    }

    /// Runs `f` on lease `idx`, mutably, under the lease lock.
    pub fn with_lease_mut<R>(
        &self,
        idx: LeaseIdx,
        f: impl FnOnce(&mut LeaseRecord) -> R,
    ) -> Option<R> {
        lock(&self.leases).get_mut(idx).map(f)
    }

    /// Records `handle` (a `borrow_lease` or `allocation_lease`) as lease `idx`'s handle, a
    /// ledger root; `false` for a stale index.
    pub fn set_lease_handle(&self, idx: LeaseIdx, handle: Oop) -> bool {
        self.with_lease_mut(idx, |r| r.handle = handle).is_some()
    }

    /// Whether any lease record lives or is reserved: one atomic load, so the settlement of a
    /// holder without leases — every child of a plan without requests — takes no lock
    /// (ADR-018 B.3: such operations "touch the grant table not at all").
    pub fn has_leases(&self) -> bool {
        self.committed_leases.load(Ordering::Acquire) > 0
    }

    /// The newest live lease holder `pid` holds (the head of its chain), if any.
    pub fn first_lease_of(&self, pid: Pid) -> Option<LeaseIdx> {
        if !self.has_leases() || !self.lease_holders.may_hold(pid) {
            return None;
        }
        lock(&self.leases).heads.get(&pid.0).copied()
    }

    /// The live leases holder `pid` holds, newest first. Allocates the answer (diagnostics and
    /// tests; a return walks the chain without allocating).
    pub fn leases_of(&self, pid: Pid) -> Vec<LeaseIdx> {
        let table = lock(&self.leases);
        let mut out = Vec::new();
        let mut at = table.heads.get(&pid.0).copied();
        while let Some(idx) = at {
            out.push(idx);
            at = table.get(idx).and_then(|r| r.holder_next);
        }
        out
    }

    /// The pid of `holder`, read from a live lease it holds (an invocation, which has no child
    /// record to read it from); `None` when it holds none. Allocates nothing.
    pub fn lease_holder_pid(&self, holder: Holder) -> Option<Pid> {
        let mut table = lock(&self.leases);
        let mut found = None;
        table.slab.sweep(|_, _, record| {
            if found.is_none() && record.holder == holder {
                found = Some(record.holder_pid);
            }
            false
        });
        found
    }

    /// The live lease records in slot order with their indices (diagnostics: `RuntimeDiagnostics
    /// leases`, `OwnedRegion grants`). Allocates the answer.
    pub fn live_leases(&self) -> Vec<(LeaseIdx, LeaseInfo)> {
        let mut table = lock(&self.leases);
        let mut out = Vec::with_capacity(table.slab.len());
        table.slab.sweep(|slot, generation, record| {
            out.push((LeaseIdx::new(slot, generation), LeaseInfo::of(record)));
            false
        });
        out
    }

    /// How many live leases the process `pid` has issued as the owner of what they cover: what it lends,
    /// not what a holder lends on from it.
    pub fn leases_issued_by(&self, pid: Pid) -> usize {
        let mut table = lock(&self.leases);
        let mut count = 0;
        table.slab.sweep(|_, _, record| {
            let issued = matches!(record.issuer, Issuer::Owner { pid: owner, .. } if owner == pid);
            if issued && matches!(record.state(), LeaseState::Active | LeaseState::Returning) {
                count += 1;
            }
            false
        });
        count
    }

    /// How many leases lie between lease `idx` and the root of its lease tree (0 for a lease
    /// its footprint's owner issued); `None` for a stale index.
    pub fn lease_depth(&self, idx: LeaseIdx) -> Option<u32> {
        let table = lock(&self.leases);
        let mut depth = 0;
        let mut at = table.get(idx)?.parent;
        while let Some(parent) = at {
            depth += 1;
            at = table.get(parent).and_then(|r| r.parent);
        }
        Some(depth)
    }

    /// The lease reached from `idx` by following first children down to a lease nothing lives
    /// beneath: the next lease a descendant-first return returns (ADR-018 B.6, D.3). Allocates
    /// nothing — a naive walk would push a traversal stack (§27.6.8, X-27.6.10-05's concern).
    pub fn deepest_first_descendant(&self, idx: LeaseIdx) -> LeaseIdx {
        let table = lock(&self.leases);
        let mut at = idx;
        while let Some(child) = table.get(at).and_then(|r| r.first_child) {
            at = child;
        }
        at
    }

    /// The first step of a return (ADR-018 B.6): an `Active` lease becomes `Returning`, which
    /// forbids new delegation under it; answers whether the return may proceed or must first
    /// wait for a lease delegated from it — a sub-lease, or a structured child's default
    /// allocation lease beneath it (A9.1), for which it answers its own index. Idempotent for a
    /// lease already `Returning`; a stale index or a returned lease answers
    /// [`ReturnStep::Returned`]. Allocates nothing.
    pub fn begin_lease_return(&self, idx: LeaseIdx) -> ReturnStep {
        let _zone = NoAllocZone::enter();
        let table = lock(&self.leases);
        let Some(record) = table.get(idx) else {
            return ReturnStep::Returned;
        };
        match record.state() {
            LeaseState::Returned | LeaseState::Reserved => return ReturnStep::Returned,
            LeaseState::Active => record
                .state
                .store(LeaseState::Returning as u8, Ordering::Release),
            LeaseState::Returning => {}
        }
        match record.first_child {
            Some(child) => ReturnStep::Wait(child),
            None if record.default_children.load(Ordering::Acquire) > 0 => ReturnStep::Wait(idx),
            None => ReturnStep::Ready,
        }
    }

    /// Records `pid` as waiting for the leases delegated from `idx` to return (B.6's managed
    /// wait); `false` for a stale index or a lease nothing lives beneath any more, in which case
    /// the caller tries the return again instead of parking.
    pub fn push_lease_waiter(&self, idx: LeaseIdx, pid: Pid) -> bool {
        self.with_lease_mut(idx, |r| {
            if r.first_child.is_none() && r.default_children.load(Ordering::Acquire) == 0 {
                return false;
            }
            r.waiters.push(pid);
            true
        })
        .unwrap_or(false)
    }

    /// Counts `n` structured children's default allocation leases beneath the allocation lease
    /// `idx` (ADR-018 A9.1), at their acceptance: a return of `idx` waits for them as for its
    /// sub-leases (B.6). `false`, counting nothing, for a stale index or a lease that is no longer
    /// `Active` — a returning lease admits no new descendant.
    pub fn add_default_children(&self, idx: LeaseIdx, n: u32) -> bool {
        self.with_lease_mut(idx, |r| {
            if r.state() != LeaseState::Active {
                return false;
            }
            r.default_children.fetch_add(n, Ordering::AcqRel);
            true
        })
        .unwrap_or(false)
    }

    /// Discounts one default allocation lease beneath `idx` at its child's settlement (ADR-018
    /// A9.1; allocation-free): once nothing lives beneath a `Returning` lease any more, the
    /// processes waiting for its return are handed to `wake` after the lock is released, and try
    /// the return again.
    pub fn end_default_child(&self, idx: LeaseIdx, mut wake: impl FnMut(&mut WaitList)) {
        let _zone = NoAllocZone::enter();
        let mut woken = WaitList::new();
        {
            let mut table = lock(&self.leases);
            let Some(record) = table.get_mut(idx) else {
                return;
            };
            // Every change of the count happens under the table's lock.
            let before = record.default_children.load(Ordering::Acquire);
            if before > 0 {
                record.default_children.store(before - 1, Ordering::Release);
            }
            if before == 1
                && record.first_child.is_none()
                && record.state() == LeaseState::Returning
            {
                std::mem::swap(&mut woken, &mut record.waiters);
            }
        }
        if !woken.is_empty() {
            wake(&mut woken);
        }
    }

    /// The last step of a return (ADR-018 B.6), after the tables removed the grant: the record
    /// becomes `Returned`, leaves its holder's chain and its parent's children, and is freed —
    /// or, for a sequential-lending record, kept `Returned` for the next grant. The processes
    /// waiting on it and on its parent (a returner waiting for its sub-leases) are handed to
    /// `wake` after the lock is released. Answers `false` for a stale index, or a lease that is
    /// not `Returning` or still has a live sub-lease. Allocates nothing (§27.6.8): the record and
    /// every link were secured at acceptance.
    pub fn finish_lease_return(&self, idx: LeaseIdx, mut wake: impl FnMut(&mut WaitList)) -> bool {
        let _zone = NoAllocZone::enter();
        let mut table = lock(&self.leases);
        let Some(record) = table.get(idx) else {
            return false;
        };
        if record.state() != LeaseState::Returning
            || record.first_child.is_some()
            || record.default_children.load(Ordering::Acquire) > 0
        {
            return false;
        }
        let (pid, parent, sequential) = (record.holder_pid, record.parent, record.sequential);
        table.unlink_holder(idx, pid);
        // A sequential record stays under its parent until the operation frees it.
        if let Some(parent) = parent
            && !sequential
        {
            table.unlink_parent(idx, parent);
        }
        let mut own = WaitList::new();
        let mut parents = WaitList::new();
        if let Some(record) = table.get_mut(idx) {
            record
                .state
                .store(LeaseState::Returned as u8, Ordering::Release);
            record.holder_next = None;
            record.next_sibling = None;
            std::mem::swap(&mut own, &mut record.waiters);
        }
        if let Some(parent) = parent
            && let Some(p) = table.get_mut(parent)
        {
            std::mem::swap(&mut parents, &mut p.waiters);
        }
        let freed = !sequential && table.slab.remove(idx.slot, idx.generation).is_some();
        drop(table);
        if freed {
            self.committed_leases.fetch_sub(1, Ordering::AcqRel);
        }
        wake(&mut own);
        wake(&mut parents);
        true
    }

    /// Grants the reused record of a sequential-lending operation once more (ADR-018 B.7): a
    /// `Returned` sequential record becomes `Active` for `holder` under the slot's next
    /// generation, so a predecessor's handle, which names the earlier generation, reads as
    /// returned. Answers the new index; `None` for a stale index or a record that is not a
    /// returned sequential one. Allocates nothing: the record and its chain head's capacity were
    /// secured at the operation's admission.
    pub fn regrant_lease(
        &self,
        idx: LeaseIdx,
        holder: Holder,
        holder_pid: Pid,
    ) -> Option<LeaseIdx> {
        let _zone = NoAllocZone::enter();
        let mut table = lock(&self.leases);
        let record = table.get(idx)?;
        if !record.sequential || record.state() != LeaseState::Returned {
            return None;
        }
        let generation = table.slab.bump_generation(idx.slot, idx.generation)?;
        let next = LeaseIdx::new(idx.slot, generation);
        let holder_next = table.heads.get(&holder_pid.0).copied();
        let record = table.get_mut(next)?;
        record.holder = holder;
        record.holder_pid = holder_pid;
        record.holder_next = holder_next;
        record.handle = Oop::NULL;
        record
            .state
            .store(LeaseState::Active as u8, Ordering::Release);
        // The parent's link names the slot under its earlier generation: renamed in place.
        if let Some(parent) = record.parent {
            table.rename_child(parent, idx, next);
        }
        table.set_head(holder_pid, next);
        Some(next)
    }

    /// Records the quota of allocation lease `idx` (ADR-018 C.6; WS-A8): the lease carrying its
    /// tree's counter (`quota`, the lease itself for an owner-issued request with a quota, its
    /// source's root for a redelegation) and, for that root, the words of fresh storage the whole
    /// tree may allocate. Called by the acceptance right after `accept_lease`, before the holder
    /// can allocate; `false` for a stale index. Allocates nothing.
    pub fn set_lease_quota(&self, idx: LeaseIdx, quota: Option<LeaseIdx>, words: u64) -> bool {
        self.with_lease_mut(idx, |r| {
            r.quota = quota;
            if quota == Some(idx) {
                r.quota_words.store(words, Ordering::Release);
            }
        })
        .is_some()
    }

    /// Charges `words` to the quota counter of the root lease `root` (ADR-018 C.6: every lease of
    /// the tree charges the one counter, so redelegation never multiplies the quota, §4.22.2):
    /// `true` when the counter covered them and was decreased, `false` — nothing charged — when it
    /// does not, or when `root` no longer lives. The count is of allocations, not of live memory.
    /// One lock of the lease table; allocates nothing.
    pub fn charge_quota(&self, root: LeaseIdx, words: u64) -> bool {
        self.with_lease(root, |r| {
            r.quota_words
                .try_update(Ordering::AcqRel, Ordering::Acquire, |left| {
                    left.checked_sub(words)
                })
                .is_ok()
        })
        .unwrap_or(false)
    }

    /// Gives `words` back to the quota counter of `root` (an allocation the counter covered but
    /// the heap then refused: a refused allocation charges nothing, ADR-018 C.6).
    pub fn refund_quota(&self, root: LeaseIdx, words: u64) {
        self.with_lease(root, |r| {
            r.quota_words.fetch_add(words, Ordering::AcqRel);
        });
    }

    /// The words of fresh storage the tree whose quota `root` carries may still allocate, or
    /// `None` for a stale index (diagnostics and tests).
    pub fn quota_remaining(&self, root: LeaseIdx) -> Option<u64> {
        self.with_lease(root, |r| r.quota_words.load(Ordering::Acquire))
    }

    /// The lease carrying `idx`'s tree quota, if the tree has one; `None` for a stale index too.
    pub fn quota_lease(&self, idx: LeaseIdx) -> Option<LeaseIdx> {
        self.with_lease(idx, |r| r.quota).flatten()
    }

    /// Frees a kept `Returned` lease record (a sequential-lending operation's, when it ends;
    /// ADR-018 B.7); `false` for a stale index or a record still in use. Allocates nothing.
    pub fn free_lease(&self, idx: LeaseIdx) -> bool {
        let _zone = NoAllocZone::enter();
        let mut table = lock(&self.leases);
        let (returned, parent) = table.get(idx).map_or((false, None), |r| {
            (r.state() == LeaseState::Returned, r.parent)
        });
        if returned && let Some(parent) = parent {
            table.unlink_parent(idx, parent);
        }
        let freed = returned && table.slab.remove(idx.slot, idx.generation).is_some();
        drop(table);
        if freed {
            self.committed_leases.fetch_sub(1, Ordering::AcqRel);
        }
        freed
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
            delegable: false,
            default_children: AtomicU32::new(0),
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
            sequential: false,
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

    fn init(holder_pid: u64, parent: Option<LeaseIdx>) -> LeaseInit {
        LeaseInit {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            holder: Holder::Child(ChildIdx::new(holder_pid as u32, 0)),
            holder_pid: Pid(holder_pid),
            issuer: match parent {
                Some(p) => Issuer::Lease(p),
                None => Issuer::Owner {
                    pid: Pid(1),
                    actor: None,
                },
            },
            footprint: 3,
            destination: 2,
            delegable: true,
            parent,
            sequential: false,
        }
    }

    fn plan(leases: u32) -> crate::Plan {
        crate::Plan {
            leases,
            ..crate::Plan::default()
        }
    }

    #[test]
    fn reserved_lease_indices_are_known_before_acceptance_and_answered_in_order() {
        // ADR-018 B.3 step 4: the grants are installed under the indices first, then the records
        // are filled; an unaccepted slot goes back at release.
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(3)).unwrap();
        let indices: Vec<LeaseIdx> = (0..3).map(|i| r.lease_idx(i).unwrap()).collect();
        assert_eq!(r.lease_idx(3), None);
        assert_eq!(r.lease_indices(), &indices[..]);
        assert_eq!(ledger.counts().reserved_leases, 3);
        let a = ledger.accept_lease(&mut r, init(10, None));
        let b = ledger.accept_lease(&mut r, init(10, None));
        assert_eq!((a, b), (indices[0], indices[1]));
        assert_eq!((r.leases(), ledger.counts().leases), (1, 2));
        drop(r);
        let counts = ledger.counts();
        assert_eq!(
            (
                counts.leases,
                counts.reserved_leases,
                counts.leases_capacity
            ),
            (2, 0, 16_384)
        );
        assert_eq!(ledger.leases_of(Pid(10)), vec![b, a], "newest first");
        assert_eq!(ledger.first_lease_of(Pid(10)), Some(b));
        assert_eq!(ledger.first_lease_of(Pid(11)), None);
        // The released slot is free again: the next reservation reuses it.
        let r = ledger.reserve(plan(1)).unwrap();
        assert_eq!(r.lease_idx(0), Some(indices[2]));
    }

    #[test]
    fn a_return_waits_for_sub_leases_then_unlinks_wakes_and_frees_without_allocating() {
        // ADR-018 B.6, B.8: descendant-first, allocation-free (the NoAllocZone guard of
        // `mt_heap::guard` is not linked here, but every step enters a zone).
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(3)).unwrap();
        let root = ledger.accept_lease(&mut r, init(20, None));
        let left = ledger.accept_lease(&mut r, init(21, Some(root)));
        let right = ledger.accept_lease(&mut r, init(22, Some(root)));
        drop(r);
        assert_eq!(ledger.lease(root).unwrap().first_child, Some(right));
        assert_eq!(ledger.lease_depth(left), Some(1));
        assert_eq!(ledger.deepest_first_descendant(root), right);
        // The root's holder returns first: it must wait for both sub-leases.
        assert_eq!(ledger.begin_lease_return(root), ReturnStep::Wait(right));
        assert!(ledger.push_lease_waiter(root, Pid(20)));
        assert_eq!(ledger.lease(root).unwrap().state, LeaseState::Returning);
        assert!(
            !ledger.finish_lease_return(root, |_| {}),
            "never while a sub-lease lives"
        );
        assert_eq!(ledger.begin_lease_return(right), ReturnStep::Ready);
        let mut woken = Vec::new();
        assert!(ledger.finish_lease_return(right, |w| woken.extend(w.drain())));
        assert_eq!(woken, vec![Pid(20)], "the waiting parent holder is woken");
        assert_eq!(ledger.lease(right), None, "freed: a stale index");
        assert_eq!(ledger.begin_lease_return(right), ReturnStep::Returned);
        assert_eq!(ledger.lease(root).unwrap().first_child, Some(left));
        assert_eq!(ledger.begin_lease_return(left), ReturnStep::Ready);
        assert!(ledger.finish_lease_return(left, |_| {}));
        assert_eq!(ledger.begin_lease_return(root), ReturnStep::Ready);
        assert!(ledger.finish_lease_return(root, |_| {}));
        assert!(!ledger.finish_lease_return(root, |_| {}), "once");
        let counts = ledger.counts();
        assert_eq!((counts.leases, counts.reserved_leases), (0, 0));
        assert!(!ledger.has_leases());
        assert!(ledger.leases_of(Pid(20)).is_empty() && ledger.leases_of(Pid(21)).is_empty());
    }

    #[test]
    fn holder_chains_unlink_any_member() {
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(3)).unwrap();
        let first = ledger.accept_lease(&mut r, init(30, None));
        let middle = ledger.accept_lease(&mut r, init(30, None));
        let last = ledger.accept_lease(&mut r, init(30, None));
        drop(r);
        assert_eq!(ledger.leases_of(Pid(30)), vec![last, middle, first]);
        for (idx, rest) in [
            (middle, vec![last, first]),
            (last, vec![first]),
            (first, vec![]),
        ] {
            assert_eq!(ledger.begin_lease_return(idx), ReturnStep::Ready);
            assert!(ledger.finish_lease_return(idx, |_| {}));
            assert_eq!(ledger.leases_of(Pid(30)), rest);
        }
        assert_eq!(ledger.first_lease_of(Pid(30)), None);
    }

    #[test]
    fn regrants_to_ever_new_holders_allocate_nothing() {
        // ADR-018 B.7, §27.6.8: each return removes a holder from the map of the chains' heads and
        // each regrant enters another, beside those that stay. The map never has more room than at
        // the reservation: it did not grow.
        for standing in [1, 6, 13, 27, 55, 111] {
            let ledger = Ledger::default();
            let mut r = ledger.reserve(plan(standing + 1)).unwrap();
            let mut lease = ledger.accept_lease(
                &mut r,
                LeaseInit {
                    sequential: true,
                    ..init(1, None)
                },
            );
            for pid in 0..u64::from(standing) {
                ledger.accept_lease(&mut r, init(1_000_000 + pid, None));
            }
            drop(r);
            let room = || lock(&ledger.leases).heads.capacity();
            let reserved = room();
            for pid in 2..5_000 {
                let holder = Holder::Child(ChildIdx::new(pid as u32, 0));
                lease = ledger.regrant_lease(lease, holder, Pid(pid)).unwrap();
                assert!(room() <= reserved, "beside {standing}, at {pid}");
                assert_eq!(ledger.begin_lease_return(lease), ReturnStep::Ready);
                assert!(ledger.finish_lease_return(lease, |_| {}));
            }
        }
    }

    #[test]
    fn a_sequential_record_is_regranted_under_the_next_generation_and_freed_at_the_end() {
        // ADR-018 B.7: one record for every grant; a predecessor's index reads as returned.
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(1)).unwrap();
        let first = ledger.accept_lease(
            &mut r,
            LeaseInit {
                sequential: true,
                ..init(40, None)
            },
        );
        drop(r);
        assert_eq!(
            ledger.lease(first).unwrap().state,
            LeaseState::Returned,
            "filled returned: each grant is a re-grant"
        );
        assert_eq!(
            ledger.leases_of(Pid(40)),
            vec![],
            "in no holder's chain yet"
        );
        let granted = ledger
            .regrant_lease(first, Holder::Child(ChildIdx::new(40, 0)), Pid(40))
            .unwrap();
        assert_eq!(ledger.leases_of(Pid(40)), vec![granted]);
        assert_eq!(
            ledger.regrant_lease(granted, Holder::Child(ChildIdx::new(41, 0)), Pid(41)),
            None,
            "only a returned record is granted again"
        );
        assert_eq!(ledger.begin_lease_return(granted), ReturnStep::Ready);
        assert!(ledger.finish_lease_return(granted, |_| {}));
        assert_eq!(
            ledger.lease(granted).unwrap().state,
            LeaseState::Returned,
            "kept for the next grant"
        );
        assert_eq!(ledger.counts().leases, 1);
        let first = granted;
        let second = ledger
            .regrant_lease(first, Holder::Child(ChildIdx::new(41, 0)), Pid(41))
            .unwrap();
        assert_eq!(second.slot, first.slot);
        assert_ne!(second.generation, first.generation);
        assert_eq!(
            ledger.lease(first),
            None,
            "the predecessor's index is stale"
        );
        let info = ledger.lease(second).unwrap();
        assert_eq!((info.state, info.holder_pid), (LeaseState::Active, Pid(41)));
        assert_eq!(ledger.leases_of(Pid(40)), vec![]);
        assert_eq!(ledger.leases_of(Pid(41)), vec![second]);
        assert!(!ledger.free_lease(second), "not while active");
        assert_eq!(ledger.begin_lease_return(second), ReturnStep::Ready);
        assert!(ledger.finish_lease_return(second, |_| {}));
        assert!(ledger.free_lease(second));
        assert_eq!(ledger.counts().leases, 0);
        assert!(!ledger.has_leases());
    }

    #[test]
    fn lease_handles_are_ledger_roots() {
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(1)).unwrap();
        let idx = ledger.accept_lease(&mut r, init(50, None));
        drop(r);
        let handle = Oop::small_integer(77).unwrap();
        assert!(ledger.set_lease_handle(idx, handle));
        let mut seen = Vec::new();
        ledger.trace_roots(&mut |o| seen.push(*o));
        assert!(seen.contains(&handle));
        assert_eq!(ledger.live_leases().len(), 1);
        assert_eq!(ledger.live_leases()[0].0, idx);
        assert_eq!(ledger.live_leases()[0].1.handle, handle);
    }

    #[test]
    fn a_process_counts_what_it_has_lent_until_it_is_back() {
        // §31, D243: the leases that the owner itself issued, while they are out; neither those of
        // another issuer nor what a holder lends on.
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(3)).unwrap();
        let first = ledger.accept_lease(&mut r, init(50, None));
        let second = ledger.accept_lease(&mut r, init(51, None));
        let Issuer::Owner { pid, .. } = ledger.lease(first).unwrap().issuer else {
            panic!("issued by the owner");
        };
        assert_eq!(ledger.leases_issued_by(pid), 2);
        let delegated = ledger.accept_lease(&mut r, init(52, Some(second)));
        drop(r);
        assert_eq!(ledger.live_leases().len(), 3);
        assert_eq!(ledger.leases_issued_by(pid), 2);
        assert_eq!(ledger.leases_issued_by(Pid(99_999)), 0);
        assert_eq!(ledger.begin_lease_return(first), ReturnStep::Ready);
        assert_eq!(ledger.leases_issued_by(pid), 2, "on its way back");
        assert!(ledger.finish_lease_return(first, |_| {}));
        assert_eq!(ledger.leases_issued_by(pid), 1);
        assert!(ledger.lease(delegated).is_some());
    }

    #[test]
    fn allocation_lease_trees_keep_their_issuers_and_return_leaves_first() {
        // ADR-018 C.1, C.4, A9.3 (WS-A8, slice A9): an owner-issued allocation lease, a
        // redelegation beneath it and a nondelegable one beneath that, plus a sibling at the
        // middle level. Each record keeps whether it is delegable and its issuer; a nested return
        // reaches the deepest leaf through first children, without a traversal stack, and every
        // lease waits until nothing lives beneath it (§4.22.6).
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(4)).unwrap();
        let allocation = |holder: u64, parent: Option<LeaseIdx>, delegable: bool| LeaseInit {
            kind: LeaseKind::Allocation,
            delegable,
            ..init(holder, parent)
        };
        let root = ledger.accept_lease(&mut r, allocation(60, None, true));
        let middle = ledger.accept_lease(&mut r, allocation(61, Some(root), true));
        let sibling = ledger.accept_lease(&mut r, allocation(62, Some(root), true));
        let leaf = ledger.accept_lease(&mut r, allocation(63, Some(middle), false));
        drop(r);
        let info = |idx| ledger.lease(idx).unwrap();
        assert_eq!(
            (info(root).kind, info(root).delegable, info(root).issuer),
            (
                LeaseKind::Allocation,
                true,
                Issuer::Owner {
                    pid: Pid(1),
                    actor: None
                }
            )
        );
        assert_eq!(
            (info(leaf).delegable, info(leaf).issuer, info(leaf).parent),
            (false, Issuer::Lease(middle), Some(middle))
        );
        assert_eq!(ledger.lease_depth(leaf), Some(2));
        // The order a descendant-first return takes from the root: sibling (the newest first
        // child), then leaf, then middle, then the root itself.
        let mut order = Vec::new();
        {
            let _zone = NoAllocZone::enter();
            loop {
                let next = ledger.deepest_first_descendant(root);
                assert_eq!(ledger.begin_lease_return(next), ReturnStep::Ready);
                assert!(ledger.finish_lease_return(next, |_| {}));
                order.push(next);
                if next == root {
                    break;
                }
            }
        }
        assert_eq!(order, vec![sibling, leaf, middle, root]);
        assert_eq!(ledger.counts().leases, 0);
    }

    #[test]
    fn a_return_waits_for_the_default_leases_beneath_it() {
        // ADR-018 A9.1, B.6: a structured child's default allocation lease has no record of its
        // own; the allocation lease it descends from counts it, a return waits while the count is
        // positive and admits no new descendant meanwhile, and the last discount wakes the
        // returner.
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(1)).unwrap();
        let lease = ledger.accept_lease(
            &mut r,
            LeaseInit {
                kind: LeaseKind::Allocation,
                ..init(80, None)
            },
        );
        drop(r);
        assert!(ledger.add_default_children(lease, 2));
        assert_eq!(ledger.lease(lease).unwrap().default_children, 2);
        assert_eq!(ledger.begin_lease_return(lease), ReturnStep::Wait(lease));
        assert!(
            !ledger.add_default_children(lease, 1),
            "a returning lease admits no new descendant"
        );
        assert!(ledger.push_lease_waiter(lease, Pid(90)));
        let mut woken = Vec::new();
        ledger.end_default_child(lease, |w| woken.extend(w.drain()));
        assert!(woken.is_empty(), "one default lease still lives");
        assert!(!ledger.finish_lease_return(lease, |_| {}));
        ledger.end_default_child(lease, |w| woken.extend(w.drain()));
        assert_eq!(woken, vec![Pid(90)]);
        assert_eq!(ledger.begin_lease_return(lease), ReturnStep::Ready);
        assert!(ledger.finish_lease_return(lease, |_| {}));
        assert_eq!(ledger.counts().leases, 0);
    }

    #[test]
    fn one_quota_counter_serves_a_whole_lease_tree() {
        // ADR-018 C.6, §4.22.2 (F-34.3-171): the root lease carries the counter and its
        // descendants charge it, so redelegation never multiplies the quota; a charge the counter
        // cannot cover takes nothing, and a refund gives back what the heap then refused.
        let ledger = Ledger::default();
        let mut r = ledger.reserve(plan(2)).unwrap();
        let root = ledger.accept_lease(
            &mut r,
            LeaseInit {
                kind: LeaseKind::Allocation,
                ..init(70, None)
            },
        );
        let child = ledger.accept_lease(
            &mut r,
            LeaseInit {
                kind: LeaseKind::Allocation,
                ..init(71, Some(root))
            },
        );
        drop(r);
        assert!(ledger.set_lease_quota(root, Some(root), 100));
        assert!(ledger.set_lease_quota(child, Some(root), 0));
        assert_eq!(ledger.quota_lease(child), Some(root));
        assert_eq!(
            ledger.quota_remaining(child),
            Some(0),
            "the child keeps no counter"
        );
        {
            let _zone = NoAllocZone::enter();
            assert!(ledger.charge_quota(root, 60));
            assert!(
                !ledger.charge_quota(root, 41),
                "beyond what is left: nothing charged"
            );
            assert!(ledger.charge_quota(root, 40));
        }
        assert_eq!(ledger.quota_remaining(root), Some(0));
        ledger.refund_quota(root, 30);
        assert_eq!(ledger.quota_remaining(root), Some(30));
        assert!(
            !ledger.charge_quota(LeaseIdx::new(99, 0), 1),
            "a stale root"
        );
    }
}
