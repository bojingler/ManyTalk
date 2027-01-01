//! The access queues of waiting shared-storage accesses (ADR-019 I.2, slice WS-A9.2; Foundation
//! §4.14.2): one queue per object that accesses wait for, a `SharedStorage`, and in it the order of
//! each slot. A queue is found by the object — whose oop is a root of the authority tables while it
//! lives — and named by an [`AccessWaitIdx`], its entry in the table and the entry's generation.
//! Tickets are issued in arrival order and kept by slot; an access no grant suspends never queues,
//! so the order is among waiters only.
//!
//! **Whose turn it is.** "An access waits for grants, never for another access" (§4.14.2, "Waiting
//! order"), so it holds up nobody while a grant suspends it. Each slot has a turn of its own: that
//! of the first of its tickets whose wait has ended, no grant of the kind it waits for suspending
//! it any more ([`AuthorityTables::next_access_to_wake`]). It then looks again, and performs, fails
//! for an independent reason, or waits on for a grant of the other kind. An access that the live
//! grants admit waits for an earlier one to the same slot that they admit too, and for no other:
//! "accesses to different slots are not ordered against each other". The grants over a storage may
//! nest, so an earlier access may have to wait longer than a later one: a stranger waits for the
//! outermost grant, the holder of that grant only for what it lent on. Were the turn the head's
//! alone, the holder would wait for the stranger, and the stranger for the holder's return.
//!
//! **The lock a return takes to wake.** The queues live in the [`AuthorityTables`], behind their
//! lock: a waiting access checks the grants and enqueues under the write lock, and a return
//! removes the grant and finds the accesses whose turn it is, one for each slot, under it too
//! ([`AuthorityTables::turns`]), so a return either finds the waiter queued and
//! wakes it — the scheduler remembers a wake that reaches a process still running toward its
//! park — or the waiter finds the grant gone. A return may not allocate, so it finds as many as
//! [`Turns`] holds under that lock and the others, slot by slot, under a new one
//! ([`AuthorityTables::further_turns`]).
//!
//! **The baton.** A ticket leaves its queue only with the `AccessWait` frame of its access:
//! whatever ends a queued access pops the frame, whose drop hook calls
//! [`AuthorityTables::leave_access_queue`] — the access performed, a revalidation that failed for
//! an independent reason, a cancellation delivered at the frame's `Resend`, the process's fatal
//! end — and the access to the same slot whose turn it is then is answered, to be woken. A woken
//! access that a grant accepted meanwhile suspends again keeps its ticket and passes the turn of
//! its slot on too, before it parks. Neither changes anything for another slot. Leaving allocates
//! nothing (the ticket was secured when it queued; one whose room is denied never queues) and is
//! idempotent: a ticket leaves once, and a stale index names no queue. No queue keeps a ticket
//! whose access has ended, so the waker never needs to skip one: it wakes the process whatever that
//! is doing, and one held at a checkpoint or still running re-validates when it next runs (ADR-019
//! I.2 reads "skips a ticket whose process no longer waits on the queue"; with tickets leaving only
//! with their frames there is none).
//!
//! **The retry waiters** (ADR-019 I.3, slice WS-A9.2b; §4.14.2: "Inside a transaction, a waiting
//! access follows the transaction's coordination and recovery rules"). Inside an attempt a waiting
//! access never queues: the attempt is rolled back and retries, and its boundary frame waits at
//! the retry point, outside any attempt, for the grants that suspended the access. That wait is
//! registered here too, in the storage's queue but beside its tickets — [`RetryWaiters`], the
//! processes that wait, each with the slot and the operation, with no ticket and no place in the
//! order of a slot: no queued access waits for them nor they for one, and a retried attempt, which
//! may not repeat its access at all, strands no queue. The process checks the grants and registers
//! under the tables' write lock ([`AuthorityTables::register_retry_wait`]), and a return removes
//! the grant and takes the storage's retry waiters under the same lock, as it finds whose turn it
//! is among the tickets ([`AuthorityTables::take_retry_waiters`]): a return either finds the
//! registration and wakes the process, or the process finds the grant gone — no wake is lost, and a
//! wake that reaches the process still running toward its park is remembered by the scheduler for
//! that park. Taking them allocates nothing (§27.6.8: a holder's return runs in its settlement):
//! the list moves out of the table whole, whatever the slots, and the returner wakes them after the
//! lock. Every other end of the wait leaves the registration
//! ([`AuthorityTables::leave_retry_wait`]): the retry point's hook once nothing suspends the access
//! any more, and the boundary frame's drop hook — the cancellation the retry point delivers, the
//! fatal end —, so no registration outlives its wait to wake the process later for another one. A
//! queue lives while it holds a ticket or a retry waiter.
//!
//! I.3 words the wait as one "on the suspending leases themselves (their `waiters`)". The
//! registration lives here instead because a return removes the grant under the tables' lock but
//! wakes a lease's `waiters` later, under the ledger's lock, and the two locks never nest: a check
//! under one and a registration under the other would be two critical sections with a return
//! between them. Here the check, the registration, the removal and the take share one lock, the
//! diagnostics find the storage and the operation a waiter waits for (I.4), and a return of any
//! grant over the storage wakes the waiters, each of which revalidates and waits again while
//! another grant suspends it.
//!
//! **Transaction-local grants** (ADR-019 F.3; §4.16.6; slice WS-A9.3). An external access to a
//! storage that only transaction-local grants of other transactions exclude — `at:` and `at:put:`
//! as well as the waiting forms, which §4.16.6 makes coordinate transparently — takes a ticket of
//! the storage's queue as a waiting form does, marked [`AccessTicket::local`], and keeps the baton
//! rule. Every other wait for a transaction-local grant — a bytecode's (`ReExecute`), a
//! primitive's or an establishment's (`Resend`), an attempt's at its retry point — waits for that
//! grant's return in a **lease queue**, keyed by the grant's lease instead of a storage, with no
//! ticket: [`AuthorityTables::register_local_wait`] registers the process under the write lock
//! only while the grant lives, and the grant's return takes the queue's waiters whole under the
//! lock that removes the grant ([`AuthorityTables::take_local_waiters`]) and wakes them after it,
//! allocation-free — no wake is lost. The diagnostics read a lease queue's dependency as the
//! grant's holder, the granting attempt's process (I.4: an `#access` edge, diagnostics only,
//! §4.16.7).
//!
//! **The pending count per footprint** (ADR-020 I.5; D35, question 5; slice WS-A10.1, which
//! retires WS-A9.3's fairness flags — a region grant entry's `pending_external`, which died
//! with the entry at the return, and a storage's pending state of its own). Every wait for a
//! transaction-local grant registers its waiter, under the lock it checks the grant under, in
//! the **pending count** of the grant's footprint ([`PendingKey`]: a storage, or a footprint of
//! a region or of a part of a storage), a queue of its own in the slot table whose
//! registrations ([`PendingRegistration`]) carry the waiter's kind ([`PendingWaiter`]):
//!
//! - an **ordinary** waiter — a local ticket of a storage, registered with its slot and
//!   released when the ticket leaves or waits on for an ordinary grant; a parked bytecode,
//!   primitive, establishment or structural
//!   operation, registered with the lease-queue wait and released by the re-executed operation
//!   itself once it has its verdict — performed, refused for an independent reason —, or when the
//!   waiter is cancelled or ends (`mt_process::Process::pending`; the interpreter's
//!   `local_grants`);
//! - a **doomed transaction**, with its age: an attempt that met another transaction's grant and
//!   waits for its return at the retry point (`RetryWait::Lease`), released when the transaction
//!   ends or waits at its retry point for ordinary grants.
//!
//! A count outlives the grant its registrations waited for, so no re-grant slips between a return
//! and the woken waiter's re-execution. An establishment of a transaction-local grant over a
//! footprint that overlaps a count the establishing transaction does not outrank — an ordinary
//! registration, or an older transaction's ([`PendingWaiter::blocks`]); a younger one's and its
//! own it ignores, and in a storage's count that of an access to a slot which the footprint does not
//! have — is an internal conflict of the establishing attempt
//! ([`AuthorityTables::pending_conflict`]), which retries and waits at its retry point among the
//! count's waiters ([`AuthorityTables::register_pending_wait`], `RetryWait::Pending`), woken at
//! every release. A wait on a count therefore goes from a younger transaction to an older one or
//! to an ordinary waiter, which waits only for a grant's return: no cycle, and the oldest waiting
//! transaction is served at the grant's next return. That holds because nobody stays registered
//! while it waits for an ordinary grant: such a grant returns only when its holder settles
//! (§4.14.2), and the holder may be the one that waits on the count. A sequential regrant asks
//! [`AuthorityTables::pending_regrant`]: an older transaction's registration dooms the regranting
//! transaction, and an ordinary waiter is waited out unless a live transaction-local grant,
//! whoever's it is, keeps it waiting. So a member waits only for somebody who needs nothing that
//! such a grant withholds, and no circle passes through a regrant.
//! While a storage's count holds an ordinary registration the storage is **pending external**
//! ([`AccessQueues::pending_external`]), mirrored in its `PENDING_EXTERNAL` bit
//! ([`mark_pending_external`]) by the callers under the same lock.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, TryReserveError, VecDeque};
use std::hash::BuildHasherDefault;
use std::sync::Arc;

use mt_core::layout::shared_storage_object as so;
use mt_core::{AccessWaitIdx, AttemptId, AttemptIds, LeaseIdx, Oop, Pid, Tag};
use mt_heap::{SharedHeap, open_plan};
use mt_ledger::{GrantClass, WaitList};

use super::{Coverage, Grant, SharedCell, for_each_part};
use crate::context::Access;
use crate::shared::CellRange;
use crate::tables::{AuthorityTables, FootprintId, FootprintKind};

/// What a pending count is kept for (ADR-020 I.5): a `SharedStorage` — whose oop is a root of
/// the tables while it is counted — or a footprint of a region. `RetryWait::Pending` and
/// `mt_process::Process.pending` are keyed by it. Declared by slice M6.0; counted since WS-A10.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PendingKey {
    /// A `SharedStorage`'s storage object.
    Storage(Oop),
    /// A footprint of a region — a registered subregion or range, a union, or the whole region's — or
    /// of a part of a storage: a registered range or a union.
    Footprint(FootprintId),
}

impl PendingKey {
    /// The storage object, for a storage's key.
    pub const fn storage(self) -> Option<Oop> {
        match self {
            PendingKey::Storage(storage) => Some(storage),
            PendingKey::Footprint(_) => None,
        }
    }

    /// Visits the oop the key holds, if any (a footprint's holds none).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        if let PendingKey::Storage(storage) = self {
            visitor(storage);
        }
    }
}

/// Who waits in a pending count (ADR-020 I.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PendingWaiter {
    /// An ordinary execution waiting for a transaction-local grant's return: no conflicting
    /// transaction-local grant over the footprint is established until its access has its
    /// verdict.
    Ordinary,
    /// A doomed transaction of age `age` waiting at its retry point: a conflicting establishment
    /// by a younger transaction waits for it, an older one's ignores it (older wins, as commits
    /// do, ADR-019 B.9).
    Transaction {
        /// The transaction's age (ADR-020 A.1).
        age: AttemptId,
    },
}

impl PendingWaiter {
    /// Whether this registration holds back an establishment by the transaction aged `age`
    /// (ADR-020 I.5; D35, question 5): an ordinary waiter's always; a transaction's when it is
    /// older — "an older transaction's establishment ignores a younger one's registration, and
    /// every transaction ignores its own".
    pub fn blocks(self, age: AttemptId) -> bool {
        match self {
            PendingWaiter::Ordinary => true,
            PendingWaiter::Transaction { age: registered } => registered < age,
        }
    }
}

/// One registration in a pending count (ADR-020 I.5): the waiting process and its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PendingRegistration {
    /// The waiting process.
    pub pid: Pid,
    /// The slot of the storage that a queued access waits for ([`AccessTicket::slot`]), the one that
    /// the registration holds back; `None` for whoever waits for the return of one grant, whose
    /// footprint the count covers and the registration holds back.
    pub slot: Option<u32>,
    /// Its kind: ordinary, or a transaction with its age.
    pub waiter: PendingWaiter,
    /// When the process began to wait, in the clock of the ages: every transaction whose first
    /// attempt began before that has a smaller age. A registration that is kept, since the access
    /// was issued again and waits on, keeps it.
    pub since: AttemptId,
}

impl PendingRegistration {
    /// Whether the registration holds back an establishment by the transaction aged `age`:
    /// [`PendingWaiter::blocks`]. An `urgent` transaction, which conflicts keep discarding (it has
    /// the session's token, §16.8.2, or asks for it next), passes the ordinary accesses that began
    /// to wait after its first attempt began. So it waits for one access of each process at most, and
    /// an access waits only for transactions that had begun before it did (§4.16.6 "Progress"). No
    /// transaction passes an older one.
    pub fn holds_back(self, age: AttemptId, urgent: bool) -> bool {
        let passed = urgent && self.waiter == PendingWaiter::Ordinary && age < self.since;
        self.waiter.blocks(age) && !passed
    }
}

/// What a sequential regrant over a footprint meets in the pending counts (ADR-020 I.5; D35,
/// question 5: "a younger holder's own sequential regrant meets the registration too and dooms
/// that holder; a regrant waits out an ordinary waiter's count"), as
/// [`AuthorityTables::pending_regrant`] answers it: WS-F4.1's sequential lending only calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingRegrant {
    /// Nobody to wait for: no count over the footprint, or none but younger transactions and
    /// ordinary waiters that a live transaction-local grant keeps waiting. The regrant is accepted.
    Proceed,
    /// An older transaction waits for the footprint: the regranting transaction is doomed (E.3)
    /// and its outermost attempt retries, returning every grant, and waits for this count — an
    /// older transaction's retry may need the holder's other grants, so waiting here could close a
    /// cycle.
    Doom(PendingKey),
    /// An ordinary waiter that no live transaction-local grant keeps waiting: the member waits
    /// among the count's waiters ([`AuthorityTables::register_regrant_wait`]). It asks again at
    /// each release, and when such a waiter waits on for another grant
    /// ([`AuthorityTables::take_waiters_behind`]).
    Wait(PendingKey),
}

/// What a release from a pending count hands its caller to do once the tables' lock is released
/// (ADR-020 I.5): the count's waiters, to wake — each re-checks the count at its retry point —
/// and, for a storage's count left with no ordinary registration, the storage, whose
/// `PENDING_EXTERNAL` bit the caller clears while it still holds the lock.
#[derive(Debug, Default)]
pub struct Released {
    /// The count released from.
    pub key: Option<PendingKey>,
    /// The transactions waiting for the count at their retry point, taken out to be woken.
    pub waiters: WaitList,
    /// A storage no ordinary waiter waits for any more: its `PENDING_EXTERNAL` bit clears.
    pub cleared: Option<Oop>,
}

/// Sets or clears the `PENDING_EXTERNAL` bit of `storage`'s `STATE` word (ADR-019 F.3; layout
/// `shared_storage_object`; ADR-006 "anti-starvation"), with a compare-exchange loop, as every
/// change of `STATE` is made. The caller holds the tables' write lock and changes the storage's
/// pending count in the same step ([`AccessQueues::pending_external`]), so the bit and the count
/// agree for every accessor; the bit refuses nothing by itself
/// (`crate::shared::state_permits_write`). Allocation-free.
pub fn mark_pending_external(heap: &SharedHeap, storage: Oop, on: bool) {
    if !storage.is_reference()
        || !heap.format(storage).holds_oops()
        || heap.len(storage) < so::NAMED_SLOTS
    {
        return;
    }
    loop {
        let current = heap.slot_seqcst(storage, so::STATE);
        let Some(word) = current.small_integer_value() else {
            return;
        };
        let next = if on {
            word | so::PENDING_EXTERNAL
        } else {
            word & !so::PENDING_EXTERNAL
        };
        if next == word {
            return;
        }
        let Some(next) = Oop::small_integer(next) else {
            return;
        };
        if heap
            .compare_exchange_slot(storage, so::STATE, current, next)
            .is_ok()
        {
            return;
        }
    }
}

/// One queued waiting access (ADR-019 I.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessTicket {
    /// Its number in its queue (from 1), a smaller one than that of whoever began to wait after it.
    pub ticket: u64,
    /// The slot that the access is to, from 0: accesses to one slot are ordered, accesses to
    /// different ones are not (§4.14.2).
    pub slot: u32,
    /// The waiting process.
    pub pid: Pid,
    /// A read (`awaitAt:`) or a write (`awaitAt:put:`): which grants suspend it.
    pub op: Access,
    /// Whether its last arrival at `#awaitParked` was held (ADR-019 P): the re-executed access
    /// arrives there again before anything else, so that only the hold's release — never a wake
    /// meant for the queue — lets it go on.
    pub held: bool,
    /// When the access began to wait, in the clock of the ages: its registrations' own moment
    /// ([`PendingRegistration::since`]), whatever it waited for in between.
    pub since: AttemptId,
    /// What the access has waited for since its last look: a transaction-local grant of another
    /// transaction (ADR-019 F.3), or, `false`, an ordinary grant. A ticket that waits for a
    /// transaction-local grant is registered as an ordinary waiter in the storage's pending count
    /// (ADR-020 I.5), which stops transaction-local (re-)grants over the storage until the ticket
    /// leaves or waits on for an ordinary grant ([`AuthorityTables::set_access_local`]).
    pub local: bool,
    /// For an access to an object of a region (§4.14.5), what it waits for: one grant that suspends it.
    /// `None` for an access to a shared storage, whose wait the grants over its cell decide.
    pub awaits: Option<AwaitedGrant>,
}

/// The grant that a waiting access to an object of a shared region waits for (§4.14.5 "The waiting
/// access"). While it lives the access can't proceed; once it has returned the access looks again, and
/// finds another one or proceeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AwaitedGrant {
    /// The grant's lease.
    pub lease: LeaseIdx,
    /// The tag of the object, by which the grants over it are found.
    pub tag: Tag,
}

/// What an access that a grant suspends finds when it is about to wait
/// ([`AuthorityTables::await_grant`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwaitGrant {
    /// It waits under this ticket. `next` is an access to wake: the turn has passed on.
    Waits {
        /// The queue and the ticket.
        ticket: (AccessWaitIdx, u64),
        /// Who has the turn now.
        next: Option<Pid>,
    },
    /// The grant has returned meanwhile: the access is made again at once.
    Returned {
        /// The ticket under which the access has waited so far, which it keeps with its place until it is
        /// made: whoever is behind it lets it go first.
        ticket: Option<(AccessWaitIdx, u64)>,
        /// Who has the turn now.
        next: Option<Pid>,
    },
    /// The room for its ticket is denied, and nothing is queued.
    NoRoom {
        /// Who has the turn now.
        next: Option<Pid>,
    },
}

/// One transaction waiting at its retry point (ADR-019 I.3): what its waiting access was to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryWaiter {
    /// The waiting process.
    pub pid: Pid,
    /// The slot of the storage, from 0.
    pub slot: u32,
    /// A read (`awaitAt:`) or a write (`awaitAt:put:`): which grants suspend it.
    pub op: Access,
}

/// The transactions waiting at their retry point for the grants over one storage (ADR-019
/// I.3), beside the queued accesses to it: no ticket and no place in the order of any slot. A
/// return of a grant over the storage takes them whole ([`AuthorityTables::take_retry_waiters`])
/// and wakes every one; each revalidates at its retry point and registers again while a grant still
/// suspends it.
#[derive(Debug, Default)]
pub struct RetryWaiters(Vec<RetryWaiter>);

impl RetryWaiters {
    /// Whether nobody waits.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many processes wait.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The waiting transactions, in the order in which they registered.
    pub fn as_slice(&self) -> &[RetryWaiter] {
        &self.0
    }

    /// The same, for the scheduler to wake them in an order of its own.
    pub fn as_mut_slice(&mut self) -> &mut [RetryWaiter] {
        &mut self.0
    }

    /// What `pid` waits for, if it waits.
    pub fn of(&self, pid: Pid) -> Option<RetryWaiter> {
        self.0.iter().find(|w| w.pid == pid).copied()
    }

    /// Registers `waiter`, once: a process registered already (a spurious wake registers it again)
    /// keeps its place, what it waits for replaced. May allocate.
    fn register(&mut self, waiter: RetryWaiter) {
        match self.0.iter_mut().find(|w| w.pid == waiter.pid) {
            Some(registered) => *registered = waiter,
            None => self.0.push(waiter),
        }
    }

    /// Removes `pid`; answers whether it waited. Allocates nothing.
    fn remove(&mut self, pid: Pid) -> bool {
        let at = self.0.iter().position(|w| w.pid == pid);
        at.map(|at| self.0.remove(at)).is_some()
    }
}

/// The accesses that one return wakes ([`AuthorityTables::turns`]): for each slot the one whose
/// turn it is. A return may not allocate (§27.6.8) and wakes after the tables' lock is released, so
/// it takes as many as fit here and asks for the others under a new lock.
#[derive(Debug)]
pub struct Turns {
    pids: [Pid; Turns::ROOM],
    count: usize,
    /// The queue, the first slot that this did not come to, and where the slots end.
    rest: Option<(AccessWaitIdx, u64, u64)>,
}

impl Default for Turns {
    /// Nobody to wake.
    fn default() -> Turns {
        Turns {
            pids: [Pid(0); Turns::ROOM],
            count: 0,
            rest: None,
        }
    }
}

impl Turns {
    /// How many accesses are woken under one lock; few in this crate's tests, whose random runs come
    /// to the next lock so.
    pub const ROOM: usize = if cfg!(test) { 2 } else { 32 };

    /// The processes to wake, by slot.
    pub fn as_slice(&self) -> &[Pid] {
        &self.pids[..self.count]
    }

    /// The same, for the scheduler to wake them in an order of its own.
    pub fn as_mut_slice(&mut self) -> &mut [Pid] {
        &mut self.pids[..self.count]
    }
}

/// `None` when `reserve` is denied its allocation.
fn room(reserve: impl FnOnce() -> Result<(), TryReserveError>) -> Option<()> {
    #[cfg(debug_assertions)]
    if denied() {
        return None;
    }
    reserve().ok()
}

#[cfg(debug_assertions)]
thread_local! {
    static DENIED: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Debug builds, for the tests: denies this thread the `nth` allocation from now on (from 0) of
/// those that queue an access, once; `None` for none.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn deny_access_room(nth: Option<u32>) {
    DENIED.set(nth);
}

/// Whether the allocation that is about to be made is the one to deny.
#[cfg(debug_assertions)]
fn denied() -> bool {
    match DENIED.get() {
        Some(0) => {
            DENIED.set(None);
            true
        }
        Some(n) => {
            DENIED.set(Some(n - 1));
            false
        }
        None => false,
    }
}

/// What a queue serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum QueueKey {
    /// An object whose slots accesses wait for: a `SharedStorage`, whose oop is a root of the
    /// tables (I.2).
    Object(Oop),
    /// A transaction-local grant (ADR-019 F.3): the processes waiting for its return.
    Lease(LeaseIdx),
    /// A pending count (ADR-020 I.5): its registrations, and the transactions whose
    /// establishment met it, waiting at their retry point.
    Count(PendingKey),
}

/// What the leaving of a queued access hands its caller to do once the tables' lock is released
/// ([`AuthorityTables::leave_access_queue`]; ADR-019 I.2, F.3; ADR-020 I.5).
#[derive(Debug, Default)]
pub struct Left {
    /// The access to the same slot whose turn it is once the ticket has left, to wake
    /// ([`AuthorityTables::next_access_to_wake`]).
    pub next: Option<Pid>,
    /// When the leaving ticket was a local one: its release from the storage's pending count —
    /// the count's waiters to wake, and the storage whose `PENDING_EXTERNAL` bit the caller clears
    /// while it still holds the lock when no ordinary waiter is left.
    pub released: Option<Released>,
}

/// What a storage's pending count covers: the storage, whatever the slot that is waited for.
fn whole_of(storage: Oop, hash: u32) -> Coverage {
    Coverage::SharedCells {
        storage,
        hash,
        cells: CellRange::EVERY,
    }
}

/// The queue of one object, of one transaction-local grant's return, or one pending count.
#[derive(Debug)]
struct AccessQueue {
    /// What the queue serves.
    key: QueueKey,
    /// The identity hash of the object whose accesses wait here, by which the grants over a slot are
    /// found; 0 for every other queue.
    hash: u32,
    /// The next ticket to issue.
    next_ticket: u64,
    /// An object's queued accesses, by slot and, for one slot, in the order in which they began to
    /// wait: the order of a slot is the run of its tickets.
    tickets: VecDeque<AccessTicket>,
    /// The transactions waiting at their retry point for the storage's grants (I.3), beside the
    /// tickets.
    retrying: RetryWaiters,
    /// The processes waiting for a transaction-local grant's return (a lease queue's, F.3), taken
    /// whole by the return; for a pending count, the transactions waiting at their retry point
    /// for the count (ADR-020 I.5), taken whole by every release.
    waiters: WaitList,
    /// A pending count's registrations, in registration order (ADR-020 I.5).
    registrations: Vec<PendingRegistration>,
    /// What a pending count's key covers — the coverage of the grant its first registration
    /// waited for —, which an establishment's request is tested against; its oops are roots of the
    /// tables. `None` for every other queue.
    coverage: Option<Coverage>,
}

impl AccessQueue {
    /// Whether the queue holds nobody any more, and is freed.
    fn is_idle(&self) -> bool {
        self.tickets.is_empty()
            && self.retrying.is_empty()
            && self.waiters.is_empty()
            && self.registrations.is_empty()
    }

    /// The object whose accesses the queue orders, if it orders any.
    fn object(&self) -> Option<Oop> {
        match self.key {
            QueueKey::Object(object) => Some(object),
            QueueKey::Lease(_) | QueueKey::Count(_) => None,
        }
    }

    /// The slot `slot` of that object, as the grants are asked about it.
    fn cell(&self, slot: u32) -> Option<SharedCell> {
        self.object().map(|storage| SharedCell {
            storage,
            hash: self.hash,
            slot,
        })
    }

    /// The accesses that wait for `slot`, in the order in which they began to wait (§4.14.2).
    fn waiting_at(&self, slot: u32) -> impl Iterator<Item = &AccessTicket> {
        let first = self.tickets.partition_point(|t| t.slot < slot);
        (self.tickets.range(first..)).take_while(move |t| t.slot == slot)
    }

    /// Queues `ticket` behind the ones for its slot. Allocates nothing within the room secured.
    fn queue(&mut self, ticket: AccessTicket) {
        let behind = self.tickets.partition_point(|t| t.slot <= ticket.slot);
        self.tickets.insert(behind, ticket);
    }

    /// In the one visit of a change of a class's layout (§28.3): each access that waits for a variable goes on
    /// waiting for it under the number that the variable has after the change, in the order of its slot.
    /// Allocates nothing.
    fn translate(&mut self) {
        let Some(object) = self.object() else {
            return;
        };
        let mut moved = false;
        for ticket in (self.tickets.iter_mut()).filter(|ticket| ticket.awaits.is_some()) {
            let slot = super::translated_slot(object, ticket.slot);
            moved |= std::mem::replace(&mut ticket.slot, slot) != slot;
        }
        if moved {
            (self.tickets.make_contiguous())
                .sort_unstable_by_key(|ticket| (ticket.slot, ticket.ticket));
        }
    }

    /// Whether a count's registrations hold back an establishment by the transaction aged `age`
    /// ([`PendingRegistration::holds_back`]) over the footprint that has the slots `names`.
    fn blocks(&self, age: AttemptId, urgent: bool, names: impl Fn(u32) -> bool) -> bool {
        (self.registrations.iter()).any(|r| r.holds_back(age, urgent) && r.slot.is_none_or(&names))
    }

    /// Whether a count holds an ordinary waiter's registration.
    fn has_ordinary(&self) -> bool {
        self.registrations
            .iter()
            .any(|r| r.waiter == PendingWaiter::Ordinary)
    }
}

/// One entry of the queue table.
#[derive(Debug, Default)]
struct QueueEntry {
    /// Advanced each time the entry's queue is freed, so a stale index names nothing. An entry whose
    /// generations are spent, at `u32::MAX`, takes no queue again.
    generation: u32,
    /// The queue, while one lives in the entry.
    queue: Option<AccessQueue>,
    /// While none lives in it, the entry freed before it and not used again yet.
    next_free: Option<u32>,
}

/// The access queues of the objects with waiting accesses (ADR-019 I.2), the lease queues
/// of the waits for transaction-local grants (F.3) and the pending counts (ADR-020 I.5): a table
/// whose live queues are found by what they serve. Behind the authority tables' lock.
#[derive(Debug, Default)]
pub struct AccessQueues {
    entries: Vec<QueueEntry>,
    /// The entry of every live queue, by what the queue serves.
    by_key: HashMap<QueueKey, u32, BuildHasherDefault<DefaultHasher>>,
    /// The entry freed last and not used again yet.
    free: Option<u32>,
    /// How many pending counts live (so an establishment looks for none while nobody waits).
    counts: usize,
    /// The session's attempt counter, the clock of [`PendingRegistration::since`].
    pub(crate) attempts: Arc<AttemptIds>,
}

impl AccessQueues {
    /// The entry of the live queue serving `key`, if one lives; one load while none does.
    fn index_of(&self, key: QueueKey) -> Option<usize> {
        self.by_key.get(&key).map(|&index| index as usize)
    }

    /// The live queue of `object`'s accesses, if one lives.
    fn of_object(&self, object: Oop) -> Option<&AccessQueue> {
        self.index_of(QueueKey::Object(object))
            .and_then(|index| self.entries[index].queue.as_ref())
    }

    /// The live queue `queue` names (its generation current).
    fn get(&self, queue: AccessWaitIdx) -> Option<&AccessQueue> {
        let entry = self.entries.get(queue.slot as usize)?;
        if entry.generation != queue.generation {
            return None;
        }
        entry.queue.as_ref()
    }

    /// The live queue `queue` names, mutably.
    fn get_mut(&mut self, queue: AccessWaitIdx) -> Option<&mut AccessQueue> {
        let entry = self.entries.get_mut(queue.slot as usize)?;
        if entry.generation != queue.generation {
            return None;
        }
        entry.queue.as_mut()
    }

    /// The entry of the queue serving `key`, created in a free entry when it has none. May
    /// allocate.
    fn queue_for(&mut self, key: QueueKey) -> usize {
        if let Some(index) = self.index_of(key) {
            return index;
        }
        let index = match self.free {
            Some(free) => free as usize,
            None => {
                self.entries.push(QueueEntry::default());
                self.entries.len() - 1
            }
        };
        self.free = self.entries[index].next_free.take();
        self.entries[index].queue = Some(AccessQueue {
            key,
            hash: 0,
            next_ticket: 1,
            tickets: VecDeque::new(),
            retrying: RetryWaiters::default(),
            waiters: WaitList::new(),
            registrations: Vec::new(),
            coverage: None,
        });
        self.by_key.insert(key, index as u32);
        if matches!(key, QueueKey::Count(_)) {
            self.counts += 1;
        }
        index
    }

    /// Frees the queue of the entry `index` once it holds no ticket, no retry waiter, no waiter and
    /// no registration, advancing the entry's generation so that its index goes stale. Allocates
    /// nothing.
    fn free_if_idle(&mut self, index: usize) {
        let entry = &mut self.entries[index];
        let Some(queue) = entry.queue.take_if(|q| q.is_idle()) else {
            return;
        };
        entry.generation += 1;
        if entry.generation < u32::MAX {
            entry.next_free = self.free.replace(index as u32);
        }
        self.by_key.remove(&queue.key);
        if matches!(queue.key, QueueKey::Count(_)) {
            self.counts -= 1;
        }
    }

    /// Queues a waiting access of `pid` to `cell` behind every earlier one to that slot, and answers
    /// its queue and ticket: the storage's queue, created when it has none.
    /// `local` marks an access that waits for a transaction-local grant (ADR-019 F.3), which
    /// registers as an ordinary waiter in the storage's pending count (ADR-020 I.5) until it
    /// leaves.
    ///
    /// Allocates the room of the ticket and of the registration, so that leaving never does. `None`
    /// when the room is denied, and then nothing is queued, registered or created.
    pub fn enqueue(
        &mut self,
        cell: SharedCell,
        pid: Pid,
        op: Access,
        local: bool,
    ) -> Option<(AccessWaitIdx, u64)> {
        let SharedCell { storage, slot, .. } = cell;
        let index = self.secure(storage, local)?;
        let since = self.attempts.upcoming();
        let entry = &mut self.entries[index];
        let queue = entry.queue.as_mut().expect("the entry's queue lives");
        queue.hash = cell.hash;
        let hash = cell.hash;
        let ticket = queue.next_ticket;
        queue.next_ticket += 1;
        queue.queue(AccessTicket {
            ticket,
            slot,
            pid,
            op,
            held: false,
            since,
            local,
            awaits: None,
        });
        let index = AccessWaitIdx::new(index as u32, entry.generation);
        if local {
            self.register(
                PendingKey::Storage(storage),
                &whole_of(storage, hash),
                PendingRegistration {
                    pid,
                    slot: Some(slot),
                    waiter: PendingWaiter::Ordinary,
                    since,
                },
            );
        }
        Some((index, ticket))
    }

    /// Has the queued access of `pid` wait for `grant` and leave the queue of the one it waited for.
    fn set_awaited(&mut self, (queue, ticket): (AccessWaitIdx, u64), grant: AwaitedGrant) {
        let Some(t) =
            (self.get_mut(queue)).and_then(|q| q.tickets.iter_mut().find(|t| t.ticket == ticket))
        else {
            return;
        };
        let (pid, before) = (t.pid, t.awaits.replace(grant));
        if let Some(before) = before.filter(|before| before.lease != grant.lease) {
            self.leave_lease(before.lease, pid);
        }
        self.register_lease(grant.lease, pid);
    }

    /// The entry of `storage`'s queue with room for one more ticket and, for a `local` one, room
    /// for its registration in the storage's pending count; `None` when an allocation is denied, no
    /// queue left that was not there before.
    fn secure(&mut self, storage: Oop, local: bool) -> Option<usize> {
        // The table's own room first: as many queues as may be created here.
        room(|| self.entries.try_reserve(2))?;
        room(|| self.by_key.try_reserve(2))?;
        let index = self.queue_for(QueueKey::Object(storage));
        let count = local.then(|| self.queue_for(QueueKey::Count(PendingKey::Storage(storage))));
        let secured = (|| {
            let queue = self.entries[index].queue.as_mut()?;
            room(|| queue.tickets.try_reserve(1))?;
            if let Some(count) = count {
                let count = self.entries[count].queue.as_mut()?;
                room(|| count.registrations.try_reserve(1))?;
            }
            Some(index)
        })();
        if secured.is_none() {
            // Whichever was there before holds somebody, and stays.
            self.free_if_idle(index);
            if let Some(count) = count {
                self.free_if_idle(count);
            }
        }
        secured
    }

    /// Records what the queued `ticket` of `queue` waits on for: a transaction-local grant
    /// (`local`; ADR-019 F.3) or an ordinary one. While it waits for a transaction-local grant it
    /// is registered as an ordinary waiter in the storage's pending count (ADR-020 I.5). It
    /// registers when it begins to, and its registration is released when it waits on for an
    /// ordinary grant: the holder of that grant may itself need a transaction-local grant over the
    /// storage before it settles, and must not wait for the access that waits for it. Answers the
    /// release. May allocate the registration.
    pub fn set_local(
        &mut self,
        queue: AccessWaitIdx,
        ticket: u64,
        local: bool,
    ) -> Option<Released> {
        let q = self.get_mut(queue)?;
        let (storage, hash) = (q.object()?, q.hash);
        let t = q.tickets.iter_mut().find(|t| t.ticket == ticket)?;
        if t.local == local {
            return None;
        }
        t.local = local;
        let (pid, slot, since) = (t.pid, t.slot, t.since);
        let key = PendingKey::Storage(storage);
        if !local {
            return self.release_count(key, pid);
        }
        let registration = PendingRegistration {
            pid,
            slot: Some(slot),
            waiter: PendingWaiter::Ordinary,
            since,
        };
        self.register(key, &whole_of(storage, hash), registration);
        None
    }

    /// Whether `storage` is **pending external** (ADR-019 F.3; ADR-020 I.5; §4.16.6
    /// "Progress"): its pending count holds an ordinary waiter's registration — an access that
    /// waits for a transaction-local grant. One load while no count lives.
    pub fn pending_external(&self, storage: Oop) -> bool {
        self.count(PendingKey::Storage(storage))
            .is_some_and(AccessQueue::has_ordinary)
    }

    /// The live pending count of `key`, if one lives.
    fn count(&self, key: PendingKey) -> Option<&AccessQueue> {
        if self.counts == 0 {
            return None;
        }
        self.index_of(QueueKey::Count(key))
            .and_then(|index| self.entries[index].queue.as_ref())
    }

    /// Registers `pid`, which begins to wait now, as `waiter` in the pending count of `key`, which
    /// covers `coverage` — created when it has none (ADR-020 I.5). A process registered already
    /// keeps its registration and its moment; the kind and the slot are those of the wait that
    /// begins. Answers the count's queue. May allocate: the
    /// registration is the waiting side's.
    pub fn register_count(
        &mut self,
        key: PendingKey,
        coverage: &Coverage,
        pid: Pid,
        waiter: PendingWaiter,
    ) -> AccessWaitIdx {
        let since = self.attempts.upcoming();
        let registration = PendingRegistration {
            pid,
            slot: None,
            waiter,
            since,
        };
        self.register(key, coverage, registration)
    }

    /// [`register_count`](Self::register_count) for a process that began to wait at
    /// `registration.since`.
    fn register(
        &mut self,
        key: PendingKey,
        coverage: &Coverage,
        registration: PendingRegistration,
    ) -> AccessWaitIdx {
        let index = self.queue_for(QueueKey::Count(key));
        let entry = &mut self.entries[index];
        let queue = entry.queue.as_mut().expect("the entry's queue lives");
        if queue.coverage.is_none() {
            queue.coverage = Some(coverage.clone());
        }
        let registrations = &mut queue.registrations;
        match registrations.iter_mut().find(|r| r.pid == registration.pid) {
            Some(registered) => {
                registered.waiter = registration.waiter;
                registered.slot = registration.slot;
            }
            None => registrations.push(registration),
        }
        AccessWaitIdx::new(index as u32, entry.generation)
    }

    /// Releases the registration of `pid` in the pending count of `key`, if it has one (ADR-020
    /// I.5): the count's waiters are taken out to be woken — each re-checks the count —, and a
    /// storage left with no ordinary waiter is answered for its bit. A count left idle is freed.
    /// Idempotent; allocates nothing (a settlement runs it).
    pub fn release_count(&mut self, key: PendingKey, pid: Pid) -> Option<Released> {
        let index = self.index_of(QueueKey::Count(key))?;
        let released = {
            let queue = self.entries[index].queue.as_mut()?;
            let at = queue.registrations.iter().position(|r| r.pid == pid)?;
            queue.registrations.remove(at);
            Released {
                key: Some(key),
                waiters: std::mem::take(&mut queue.waiters),
                cleared: key.storage().filter(|_| !queue.has_ordinary()),
            }
        };
        self.free_if_idle(index);
        Some(released)
    }

    /// The key of a pending count in which `pid` is registered, if any (the release of every
    /// registration of a process walks them one at a time, allocation-free).
    pub fn registered_key_of(&self, pid: Pid) -> Option<PendingKey> {
        if self.counts == 0 {
            return None;
        }
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .find_map(|q| match q.key {
                QueueKey::Count(key) if q.registrations.iter().any(|r| r.pid == pid) => Some(key),
                _ => None,
            })
    }

    /// Registers `pid` among the waiters of the pending count of `key` (ADR-020 I.5): a
    /// transaction whose establishment met the count waits at its retry point until a release
    /// wakes it. Answers the count's queue, which the process parks on; `None` when no such count
    /// lives. Registered already, it keeps its place. May allocate.
    pub fn register_count_wait(&mut self, key: PendingKey, pid: Pid) -> Option<AccessWaitIdx> {
        let index = self.index_of(QueueKey::Count(key))?;
        let entry = &mut self.entries[index];
        let queue = entry.queue.as_mut()?;
        if !queue.waiters.as_slice().contains(&pid) {
            queue.waiters.push(pid);
        }
        Some(AccessWaitIdx::new(index as u32, entry.generation))
    }

    /// Removes `pid` from the waiters of the pending count of `key`, if it is one (its wait
    /// ended otherwise than by a release: the count no longer holds it back, a cancellation, a
    /// fatal end); answers whether it was. A count left idle is freed. Idempotent; allocates
    /// nothing.
    pub fn leave_count_wait(&mut self, key: PendingKey, pid: Pid) -> bool {
        let Some(index) = self.index_of(QueueKey::Count(key)) else {
            return false;
        };
        let left = self.entries[index]
            .queue
            .as_mut()
            .is_some_and(|q| q.waiters.remove(pid));
        self.free_if_idle(index);
        left
    }

    /// The waiters of every pending count in which `pid` is registered, taken out
    /// ([`AuthorityTables::take_waiters_behind`]). One load while no count lives.
    fn take_waiters_behind(&mut self, pid: Pid) -> WaitList {
        let mut taken = WaitList::new();
        if self.counts == 0 {
            return taken;
        }
        for queue in self.entries.iter_mut().filter_map(|s| s.queue.as_mut()) {
            if queue.registrations.iter().any(|r| r.pid == pid) {
                for waiter in queue.waiters.drain() {
                    taken.push(waiter);
                }
            }
        }
        taken
    }

    /// Whether the pending count of `key` holds back an establishment by the transaction aged
    /// `age` ([`PendingRegistration::holds_back`]) over a footprint that the count's overlaps and
    /// that has, of a storage's slots, those for which `names` answers true.
    pub fn count_blocks(
        &self,
        key: PendingKey,
        age: AttemptId,
        urgent: bool,
        names: impl Fn(u32) -> bool,
    ) -> bool {
        self.count(key)
            .is_some_and(|q| q.blocks(age, urgent, names))
    }

    /// Every live pending count with its key, coverage and registrations (the establishments'
    /// overlap test, diagnostics).
    fn counts(&self) -> impl Iterator<Item = (PendingKey, &Coverage, &[PendingRegistration])> {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter_map(|q| match (q.key, &q.coverage) {
                (QueueKey::Count(key), Some(coverage)) => {
                    Some((key, coverage, q.registrations.as_slice()))
                }
                _ => None,
            })
    }

    /// Whether `pid` waits among the waiters of the pending count `queue` (diagnostics).
    pub fn is_count_waiter(&self, queue: AccessWaitIdx, pid: Pid) -> bool {
        self.get(queue).is_some_and(|q| {
            matches!(q.key, QueueKey::Count(_)) && q.waiters.as_slice().contains(&pid)
        })
    }

    /// The pending count `queue` names, if it names one.
    pub fn count_key(&self, queue: AccessWaitIdx) -> Option<PendingKey> {
        self.get(queue).and_then(|q| match q.key {
            QueueKey::Count(key) => Some(key),
            _ => None,
        })
    }

    /// The pid of the first registration of the pending count `queue` that holds back the
    /// transaction aged `age`, or of the first registration when `age` is `None` (diagnostics:
    /// what a count's waiter waits behind; in a storage's count it may be one that waits for another
    /// slot, beside the one that holds the waiter back).
    pub fn first_blocking(&self, queue: AccessWaitIdx, age: Option<AttemptId>) -> Option<Pid> {
        self.get(queue).and_then(|q| {
            q.registrations
                .iter()
                .find(|r| age.is_none_or(|age| r.waiter.blocks(age)))
                .map(|r| r.pid)
        })
    }

    /// Registers `pid` waiting for the return of the transaction-local grant `lease` (ADR-019
    /// F.3) in the grant's lease queue — created when it has none — and answers the queue the
    /// process parks on; registered already, it keeps its place. The caller checked under this
    /// same write lock that the grant lives. May allocate.
    pub fn register_lease(&mut self, lease: LeaseIdx, pid: Pid) -> AccessWaitIdx {
        let index = self.queue_for(QueueKey::Lease(lease));
        let entry = &mut self.entries[index];
        let queue = entry.queue.as_mut().expect("the entry's queue lives");
        if !queue.waiters.as_slice().contains(&pid) {
            queue.waiters.push(pid);
        }
        AccessWaitIdx::new(index as u32, entry.generation)
    }

    /// Removes the registration of `pid` in `lease`'s queue, if one is left (the wait ended
    /// otherwise than by the return: a cancellation, a fatal end, a spurious wake); answers
    /// whether there was one. A queue left idle is freed. Idempotent; allocates nothing.
    pub fn leave_lease(&mut self, lease: LeaseIdx, pid: Pid) -> bool {
        let Some(index) = self.index_of(QueueKey::Lease(lease)) else {
            return false;
        };
        let left = self.entries[index]
            .queue
            .as_mut()
            .is_some_and(|q| q.waiters.remove(pid));
        self.free_if_idle(index);
        left
    }

    /// Removes `pid` from every lease queue, freeing those left idle: its wait has ended, and no
    /// grant keeps it waiting any more. Allocates nothing.
    fn leave_leases(&mut self, pid: Pid) {
        for index in 0..self.entries.len() {
            let left = match self.entries[index].queue.as_mut() {
                Some(q) if matches!(q.key, QueueKey::Lease(_)) => q.waiters.remove(pid),
                _ => false,
            };
            if left {
                self.free_if_idle(index);
            }
        }
    }

    /// The transaction-local grants for whose return `pid` is registered (F.3). A process waits for
    /// one at a time, and its registration goes with the wait
    /// ([`release_pending_of`](AuthorityTables::release_pending_of)).
    fn leases_awaited_by(&self, pid: Pid) -> impl Iterator<Item = LeaseIdx> {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter_map(move |q| match q.key {
                QueueKey::Lease(lease) if q.waiters.as_slice().contains(&pid) => Some(lease),
                _ => None,
            })
    }

    /// Takes every waiter of `lease`'s queue out (the grant's return wakes them all), leaving
    /// none and freeing the queue. One load while no queue lives; allocates nothing: the list
    /// moves out whole, and the caller wakes and drops it.
    pub fn take_lease(&mut self, lease: LeaseIdx) -> WaitList {
        let Some(index) = self.index_of(QueueKey::Lease(lease)) else {
            return WaitList::new();
        };
        let taken = self.entries[index]
            .queue
            .as_mut()
            .map(|q| std::mem::take(&mut q.waiters))
            .unwrap_or_default();
        self.free_if_idle(index);
        taken
    }

    /// The transaction-local grant whose return `queue` waits for, if it is a lease queue.
    pub fn lease(&self, queue: AccessWaitIdx) -> Option<LeaseIdx> {
        self.get(queue).and_then(|q| match q.key {
            QueueKey::Lease(lease) => Some(lease),
            QueueKey::Object(_) | QueueKey::Count(_) => None,
        })
    }

    /// The processes waiting in `queue` for a transaction-local grant's return (diagnostics and
    /// tests).
    pub fn lease_waiters(&self, queue: AccessWaitIdx) -> Vec<Pid> {
        self.get(queue)
            .filter(|q| matches!(q.key, QueueKey::Lease(_)))
            .map(|q| q.waiters.as_slice().to_vec())
            .unwrap_or_default()
    }

    /// How many processes wait for transaction-local grants' returns, over every lease queue.
    pub fn lease_waiting(&self) -> usize {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter(|q| matches!(q.key, QueueKey::Lease(_)))
            .map(|q| q.waiters.len())
            .sum()
    }

    /// How many transactions wait for pending counts at their retry point, over every count
    /// (ADR-020 I.5).
    pub fn count_waiting(&self) -> usize {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter(|q| matches!(q.key, QueueKey::Count(_)))
            .map(|q| q.waiters.len())
            .sum()
    }

    /// How many registrations the pending counts hold, over every count (ADR-020 I.5).
    pub fn registered(&self) -> usize {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.registrations.len())
            .sum()
    }

    /// Removes `ticket` from `queue` — its access ended (the baton, ADR-019 I.2) — and answers it,
    /// so that a local one's registration in the storage's pending count goes with it; whose turn
    /// it is then is the grants' to say ([`AuthorityTables::leave_access_queue`]). A queue that
    /// holds no ticket and no retry waiter any more is freed, its entry's generation advanced.
    /// Idempotent; allocates nothing.
    pub fn leave(&mut self, queue: AccessWaitIdx, ticket: u64) -> Option<AccessTicket> {
        let index = queue.slot as usize;
        let q = self.get_mut(queue)?;
        let at = q.tickets.iter().position(|t| t.ticket == ticket)?;
        let left = q.tickets.remove(at);
        self.free_if_idle(index);
        left
    }

    /// Registers the process `pid`, whose transaction waits at its retry point for the grants that
    /// suspend its `op` on `cell` (ADR-019 I.3), among the retry waiters of the storage's queue —
    /// created when it has none —, beside the tickets and with none itself; registered already, it
    /// keeps its place. Answers the queue, which the process parks on (`WaitReason::Access`). May
    /// allocate: the registration is the waiting side's.
    pub fn register_retry(&mut self, cell: SharedCell, pid: Pid, op: Access) -> AccessWaitIdx {
        let index = self.queue_for(QueueKey::Object(cell.storage));
        let entry = &mut self.entries[index];
        let queue = entry.queue.as_mut().expect("the entry's queue lives");
        queue.hash = cell.hash;
        queue.retrying.register(RetryWaiter {
            pid,
            slot: cell.slot,
            op,
        });
        AccessWaitIdx::new(index as u32, entry.generation)
    }

    /// Removes the registration of `pid` among `storage`'s retry waiters, if one is left (I.3:
    /// the wait ended otherwise than by a return); answers whether there was one. A queue left
    /// idle is freed. Idempotent; allocates nothing.
    pub fn leave_retry(&mut self, storage: Oop, pid: Pid) -> bool {
        let Some(index) = self.index_of(QueueKey::Object(storage)) else {
            return false;
        };
        let left = self.entries[index]
            .queue
            .as_mut()
            .is_some_and(|q| q.retrying.remove(pid));
        self.free_if_idle(index);
        left
    }

    /// Takes every retry waiter of `storage` out of its queue (I.3: a return of a grant over the
    /// storage wakes them all), leaving none registered; a queue left idle is freed. Allocates
    /// nothing: the list moves out whole, and the caller wakes and drops it.
    pub fn take_retry(&mut self, storage: Oop) -> RetryWaiters {
        let Some(index) = self.index_of(QueueKey::Object(storage)) else {
            return RetryWaiters::default();
        };
        let taken = self.entries[index]
            .queue
            .as_mut()
            .map(|q| std::mem::take(&mut q.retrying))
            .unwrap_or_default();
        self.free_if_idle(index);
        taken
    }

    /// What `pid` waits for at its retry point in `queue`, if it is registered there (diagnostics,
    /// I.4).
    pub fn retry_waiter(&self, queue: AccessWaitIdx, pid: Pid) -> Option<RetryWaiter> {
        self.get(queue).and_then(|q| q.retrying.of(pid))
    }

    /// The retry waiters of `queue`, in the order in which they registered (diagnostics and tests).
    pub fn retry_waiters(&self, queue: AccessWaitIdx) -> &[RetryWaiter] {
        self.get(queue).map_or(&[], |q| q.retrying.as_slice())
    }

    /// The accesses queued for the slots of `storage`, by slot and, for one slot, in the order in
    /// which they began waiting (§4.14.2). Allocates nothing.
    pub fn waiting_for(&self, storage: Oop) -> impl Iterator<Item = &AccessTicket> {
        (self.of_object(storage).into_iter()).flat_map(|queue| queue.tickets.iter())
    }

    /// The accesses queued for the slot `slot` of `storage`, in the order in which they began
    /// waiting: the one order there is (§4.14.2). Allocates nothing.
    pub fn waiting_at(&self, storage: Oop, slot: u32) -> impl Iterator<Item = &AccessTicket> {
        (self.of_object(storage).into_iter()).flat_map(move |queue| queue.waiting_at(slot))
    }

    /// The ticket `ticket` of `queue`, while it is queued.
    pub fn ticket(&self, queue: AccessWaitIdx, ticket: u64) -> Option<AccessTicket> {
        self.get(queue)
            .and_then(|q| q.tickets.iter().find(|t| t.ticket == ticket).copied())
    }

    /// Whether `pid` has a ticket anywhere: nobody has one any more at its end. For builds with debug assertions.
    pub fn has_ticket(&self, pid: Pid) -> bool {
        (self.entries.iter().filter_map(|entry| entry.queue.as_ref()))
            .any(|queue| queue.tickets.iter().any(|ticket| ticket.pid == pid))
    }

    /// The ticket of `pid` in `queue` (diagnostics: a waiting process knows its queue only).
    pub fn ticket_of(&self, queue: AccessWaitIdx, pid: Pid) -> Option<AccessTicket> {
        self.get(queue)
            .and_then(|q| q.tickets.iter().find(|t| t.pid == pid).copied())
    }

    /// Records whether the last `#awaitParked` arrival of `ticket` held ([`AccessTicket::held`]);
    /// `false` when the ticket is not queued. Allocates nothing.
    pub fn set_held(&mut self, queue: AccessWaitIdx, ticket: u64, held: bool) -> bool {
        match self
            .get_mut(queue)
            .and_then(|q| q.tickets.iter_mut().find(|t| t.ticket == ticket))
        {
            Some(t) => {
                t.held = held;
                true
            }
            None => false,
        }
    }

    /// The object whose accesses `queue` orders (`None` for a lease queue, ADR-019 F.3, and a
    /// pending count, ADR-020 I.5).
    pub fn object(&self, queue: AccessWaitIdx) -> Option<Oop> {
        self.get(queue).and_then(AccessQueue::object)
    }

    /// The slot `slot` of that object, as the grants are asked about it.
    pub fn cell(&self, queue: AccessWaitIdx, slot: u32) -> Option<SharedCell> {
        self.get(queue).and_then(|queue| queue.cell(slot))
    }

    /// The tickets of `queue`, by slot and, for one slot, in the order in which they began waiting.
    pub fn tickets(&self, queue: AccessWaitIdx) -> Vec<AccessTicket> {
        self.get(queue)
            .map(|q| q.tickets.iter().copied().collect())
            .unwrap_or_default()
    }

    /// How many queues live, the pending counts among them.
    pub fn queue_count(&self) -> usize {
        self.by_key.len()
    }

    /// How many accesses wait, over every queue: their tickets.
    pub fn waiting(&self) -> usize {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.tickets.len())
            .sum()
    }

    /// How many transactions wait at their retry point for a storage's grants, over every queue
    /// (I.3).
    pub fn retrying(&self) -> usize {
        self.entries
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.retrying.len())
            .sum()
    }

    /// The registrations of the pending count kept for `key` (ADR-020 I.5), in registration
    /// order; none while nobody waits.
    pub fn pending_registrations(&self, key: PendingKey) -> &[PendingRegistration] {
        self.count(key).map_or(&[], |q| q.registrations.as_slice())
    }

    /// How many waiters the pending count kept for `key` holds (ADR-020 I.5).
    pub fn pending_count(&self, key: PendingKey) -> usize {
        self.pending_registrations(key).len()
    }

    /// Visits the storages of the live queues and the oops of the pending counts — a storage's
    /// key, the coverage's storage or range targets (roots of the tables); a lease queue and a
    /// footprint's key hold none.
    ///
    /// The queues are found by these oops, so they are entered again once one of them has moved: no
    /// more than there were, in the room there is.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let mut moved = false;
        let translating = open_plan::is_open();
        for queue in self.entries.iter_mut().filter_map(|s| s.queue.as_mut()) {
            if translating {
                queue.translate();
            }
            let before = queue.key;
            match &mut queue.key {
                QueueKey::Object(object) => visitor(object),
                QueueKey::Count(key) => key.trace(visitor),
                QueueKey::Lease(_) => {}
            }
            moved |= queue.key != before;
            if let Some(coverage) = &mut queue.coverage {
                coverage.trace(visitor);
            }
        }
        if moved {
            self.by_key.clear();
            for (index, entry) in self.entries.iter().enumerate() {
                if let Some(queue) = &entry.queue {
                    self.by_key.insert(queue.key, index as u32);
                }
            }
        }
    }
}

impl AuthorityTables {
    /// The access queues (ADR-019 I.2).
    pub fn access_queues(&self) -> &AccessQueues {
        &self.access_queues
    }

    /// Queues a waiting access to `cell` ([`AccessQueues::enqueue`]); the
    /// caller checked under this same write lock that a live grant suspends it, so no return can
    /// slip between the check and the queueing (I.2: "under the lock a return takes to wake"). A
    /// `local` ticket (ADR-019 F.3: the access waits for a transaction-local grant) registers in
    /// the storage's pending count (ADR-020 I.5), making the storage pending external; the caller
    /// then sets its `PENDING_EXTERNAL` bit under this lock ([`mark_pending_external`]). `None`
    /// when its room is denied: nothing has changed then.
    pub fn enqueue_access(
        &mut self,
        cell: SharedCell,
        pid: Pid,
        op: Access,
        local: bool,
    ) -> Option<(AccessWaitIdx, u64)> {
        self.access_queues.enqueue(cell, pid, op, local)
    }

    /// The baton of a queued access that ends ([`AccessQueues::leave`]): its ticket leaves, and
    /// the process to wake — the access to the same slot whose turn it is then
    /// ([`next_access_to_wake`](Self::next_access_to_wake)) — is answered, with the release of a
    /// local ticket's registration from the storage's pending count (ADR-020 I.5): the count's
    /// waiters, to wake, and the storage when no ordinary waiter is left — the caller clears its
    /// `PENDING_EXTERNAL` bit under this lock and wakes after it. Allocates nothing.
    pub fn leave_access_queue(&mut self, queue: AccessWaitIdx, ticket: u64) -> Left {
        // The queue may go with its last ticket, so what names the slot is taken first.
        let named = (self.access_queues.get(queue)).and_then(|q| Some((q.object()?, q.hash)));
        let (Some((storage, hash)), Some(left)) = (named, self.access_queues.leave(queue, ticket))
        else {
            return Left::default();
        };
        if let Some(awaited) = left.awaits {
            self.access_queues.leave_lease(awaited.lease, left.pid);
        }
        let released = match left.local {
            true => self
                .access_queues
                .release_count(PendingKey::Storage(storage), left.pid),
            false => None,
        };
        let cell = SharedCell {
            storage,
            hash,
            slot: left.slot,
        };
        let next = self.next_access_to_wake(cell).map(|t| t.pid);
        Left { next, released }
    }

    /// The accesses that the return of a grant of `coverage`, over cells of a shared storage, wakes:
    /// for each slot it covered that accesses wait for, the one whose turn it is
    /// ([`next_access_to_wake`](Self::next_access_to_wake)), once; for no other slot has anything
    /// changed. The caller has removed the grant under this same write lock and wakes them after it.
    /// As many as [`Turns`] holds; it asks for the others with
    /// [`further_turns`](Self::further_turns). Allocates nothing.
    ///
    /// Of a union the slots between its parts are asked for as well, which changes no answer: a wait
    /// that has ended there has had its turn answered before, and to be woken twice does no harm.
    pub fn turns(&self, coverage: &Coverage) -> Turns {
        let queues = &self.access_queues;
        let queue = (coverage.storage()).and_then(|s| queues.index_of(QueueKey::Object(s)));
        let Some(index) = queue else {
            return Turns::default();
        };
        let (mut first, mut end) = (u64::MAX, 0);
        super::for_each_slots(coverage, &mut |slots| {
            if slots.len > 0 {
                first = first.min(u64::from(slots.first));
                end = end.max(u64::from(slots.first) + u64::from(slots.len));
            }
        });
        let queue = AccessWaitIdx::new(index as u32, queues.entries[index].generation);
        self.turns_from(queue, first, end)
    }

    /// The accesses to wake for the slots that `turns` did not come to, `None` when it came to all.
    /// The caller may have released the lock in between. Whoever waits for one of them and began
    /// before the return is still queued there, or has left and passed the turn on; whoever began
    /// after it has judged itself without the grant.
    pub fn further_turns(&self, turns: &Turns) -> Option<Turns> {
        let (queue, first, end) = turns.rest?;
        Some(self.turns_from(queue, first, end))
    }

    /// [`turns`](Self::turns) for the slots of `queue`'s object from `first` on, up to `end`. Asks the
    /// grants once for each access up to the one it answers for its slot, and goes from there to the
    /// next slot.
    fn turns_from(&self, queue: AccessWaitIdx, first: u64, end: u64) -> Turns {
        let mut turns = Turns::default();
        let Some(q) = self.access_queues.get(queue) else {
            return turns;
        };
        let mut from = q.tickets.partition_point(|t| u64::from(t.slot) < first);
        while let Some(waiting) = q.tickets.get(from).filter(|t| u64::from(t.slot) < end) {
            let slot = waiting.slot;
            let Some(cell) = q.cell(slot) else {
                return turns;
            };
            if turns.count == Turns::ROOM {
                turns.rest = Some((queue, u64::from(slot), end));
                break;
            }
            let mut waiting = q.tickets.range(from..).take_while(|t| t.slot == slot);
            if let Some(turn) = waiting.find(|t| self.wait_has_ended(cell, t)) {
                turns.pids[turns.count] = turn.pid;
                turns.count += 1;
            }
            from = q.tickets.partition_point(|t| t.slot <= slot);
        }
        turns
    }

    /// Registers the process `pid` waiting for the return of the transaction-local grant `lease`
    /// (ADR-019 F.3; [`AccessQueues::register_lease`]) under the write lock that the return takes
    /// to remove the grant and take the waiters, so no wake is lost — and, in the same step, as
    /// `waiter` in the pending count of the grant's footprint ([`crate::Grant::pending_key`];
    /// ADR-020 I.5): an ordinary execution as an ordinary waiter, an attempt at its retry point as
    /// a doomed transaction with its age. Answers the lease queue to park on and the count's key;
    /// `None` when the grant does not live any more, and the caller executes its operation again
    /// at once. May allocate.
    pub fn register_local_wait(
        &mut self,
        lease: LeaseIdx,
        pid: Pid,
        waiter: PendingWaiter,
    ) -> Option<(AccessWaitIdx, Option<PendingKey>)> {
        let grant = self.grants.get(lease)?;
        let key = (grant.class != GrantClass::Ordinary).then(|| grant.pending_key());
        let coverage = grant.coverage.clone();
        let queue = self.access_queues.register_lease(lease, pid);
        if let Some(key) = key {
            self.access_queues
                .register_count(key, &coverage, pid, waiter);
        }
        Some((queue, key))
    }

    /// The access `op` of `pid` to the slot `cell` of an object of a shared region, which `grant`
    /// suspends, waits for it in the order of its slot (§4.14.5, §4.14.2), under the write lock that a
    /// return takes: it finds the grant gone, or the return finds the process in the grant's queue
    /// ([`take_local_waiters`](Self::take_local_waiters)), so no wake is lost.
    ///
    /// `queued` is the ticket under which the process has waited so far. It keeps its place if it waited for
    /// this very access, and passes the turn of the slot on, since it can't proceed now. Otherwise that
    /// access has been made, or won't be: its ticket leaves.
    pub fn await_grant(
        &mut self,
        queued: Option<(AccessWaitIdx, u64)>,
        cell: SharedCell,
        pid: Pid,
        op: Access,
        grant: AwaitedGrant,
    ) -> AwaitGrant {
        let same = queued.filter(|&(queue, ticket)| {
            self.access_queues.object(queue) == Some(cell.storage)
                && (self.access_queues.ticket(queue, ticket))
                    .is_some_and(|t| t.slot == cell.slot && t.op == op)
        });
        let next = match (queued, same) {
            (Some((queue, ticket)), None) => self.leave_access_queue(queue, ticket).next,
            _ => None,
        };
        if self.grants.get(grant.lease).is_none() {
            return AwaitGrant::Returned { ticket: same, next };
        }
        let ticket = match same {
            Some(ticket) => ticket,
            None => match self.access_queues.enqueue(cell, pid, op, false) {
                Some(ticket) => ticket,
                None => return AwaitGrant::NoRoom { next },
            },
        };
        self.access_queues.set_awaited(ticket, grant);
        let next = match same {
            Some(_) => self.next_access_to_wake(cell).map(|t| t.pid),
            None => next,
        };
        AwaitGrant::Waits { ticket, next }
    }

    /// The queued access `ticket`, which waits for a grant over an object of a shared region, waits for
    /// `lease` from now on, a transaction-local grant (§4.16.6): it keeps its place and passes the turn
    /// on. Answers who has it.
    pub fn await_local_grant(
        &mut self,
        ticket: (AccessWaitIdx, u64),
        lease: LeaseIdx,
    ) -> Option<Pid> {
        let waiting = self.access_queues.ticket(ticket.0, ticket.1)?;
        let tag = waiting.awaits?.tag;
        let cell = self.access_queues.cell(ticket.0, waiting.slot)?;
        self.access_queues
            .set_awaited(ticket, AwaitedGrant { lease, tag });
        self.next_access_to_wake(cell).map(|t| t.pid)
    }

    /// Whether the woken access `ticket` has to let another one go first (§4.14.2 "Waiting order"): the grant
    /// it waited for has returned, and so has that of an access to the same slot that began to wait
    /// earlier and hasn't proceeded.
    pub fn lets_another_go_first(&self, (queue, ticket): (AccessWaitIdx, u64)) -> bool {
        let returned = (self.access_queues.ticket(queue, ticket))
            .and_then(|t| t.awaits)
            .is_some_and(|awaited| self.grants.get(awaited.lease).is_none());
        returned && self.waits_its_turn(queue, ticket)
    }

    /// Leaves the registration of `pid` in `lease`'s queue, if one is left (ADR-019 F.3; the
    /// drop hook of a `ReExecute` frame or of a boundary frame waiting at its retry point).
    /// Allocates nothing.
    pub fn leave_local_wait(&mut self, lease: LeaseIdx, pid: Pid) -> bool {
        self.access_queues.leave_lease(lease, pid)
    }

    /// The processes waiting for the return of the grant `lease` (ADR-019 F.3), taken out to be
    /// woken, under the write lock that removes the grant (`Interpreter::return_lease`). One
    /// load while no queue lives; allocates nothing.
    pub fn take_local_waiters(&mut self, lease: LeaseIdx) -> WaitList {
        self.access_queues.take_lease(lease)
    }

    /// Registers the transaction aged `age` of `pid`, whose transaction-local establishment over
    /// `footprint` met the pending count of `key` (ADR-020 I.5: `RetryWait::Pending`), among the
    /// count's waiters, when the count still holds it back under this write lock: `Some(queue)` to
    /// park on, `None` when it has cleared meanwhile and the retry goes on — any waiting
    /// registration of the process left. A storage's count may hold accesses to other slots, which
    /// come and go and are none of its business. An `urgent` one waits only for whom it does not
    /// pass ([`PendingRegistration::holds_back`]): others may begin to wait again and again. May
    /// allocate.
    pub fn register_pending_wait(
        &mut self,
        key: PendingKey,
        footprint: FootprintId,
        pid: Pid,
        age: AttemptId,
        urgent: bool,
    ) -> Option<AccessWaitIdx> {
        let names = |slot| self.footprint_names_slot(footprint, slot);
        if !self.access_queues.count_blocks(key, age, urgent, names) {
            self.access_queues.leave_count_wait(key, pid);
            return None;
        }
        self.access_queues.register_count_wait(key, pid)
    }

    /// Leaves the wait of `pid` on the pending count of `key`, if one is left (ADR-020 I.5: the
    /// boundary frame's drop hook). Allocates nothing.
    pub fn leave_pending_wait(&mut self, key: PendingKey, pid: Pid) -> bool {
        self.access_queues.leave_count_wait(key, pid)
    }

    /// Releases one registration of `pid` from the pending counts — the first found — and answers
    /// what the caller does after the lock (ADR-020 I.5: wake the count's waiters, clear a
    /// storage's bit); `None` when `pid` is registered nowhere. The release of every registration
    /// of a process calls it until `None`, taking the lock each time, so that no list is merged:
    /// allocation-free (a settlement runs it).
    ///
    /// The wait that `pid` registered for has ended, by its verdict, a cancellation or the end of the
    /// process, so it leaves the lease queues too: a registration left there would say of its next
    /// wait that the earlier grant keeps it waiting ([`pending_regrant`](Self::pending_regrant)).
    pub fn release_pending_of(&mut self, pid: Pid) -> Option<Released> {
        let key = self.access_queues.registered_key_of(pid)?;
        self.access_queues.leave_leases(pid);
        self.access_queues.release_count(key, pid)
    }

    /// The pending count an establishment of a transaction-local grant over `coverage` by the
    /// transaction aged `age` meets (ADR-020 I.5; D35, question 5): a count whose coverage
    /// overlaps it and which holds an ordinary waiter or an older transaction — a younger one's
    /// registration and the transaction's own are ignored, and what the token's holder passes
    /// ([`PendingRegistration::holds_back`]). One load while no count lives.
    pub fn pending_conflict(&self, coverage: &Coverage, age: AttemptId) -> Option<PendingKey> {
        if self.access_queues.counts == 0 {
            return None;
        }
        let urgent = self.precedence.has(age);
        self.access_queues
            .counts()
            .find(|(_, covered, registrations)| {
                let mut holding = registrations.iter().filter(|r| r.holds_back(age, urgent));
                holding.any(|r| self.waits_over(r, covered, coverage))
            })
            .map(|(key, _, _)| key)
    }

    /// Whether what `registration` waits for, in a count that covers `covered`, overlaps `coverage`:
    /// the one slot of a queued access, or else the count's footprint.
    fn waits_over(
        &self,
        registration: &PendingRegistration,
        covered: &Coverage,
        coverage: &Coverage,
    ) -> bool {
        let Some((slot, storage)) = registration.slot.zip(covered.storage()) else {
            return self.coverages_overlap(covered, coverage);
        };
        let cell = CellRange::part(slot, 1);
        let mut names = false;
        for_each_part(coverage, &mut |part| {
            if let Coverage::SharedCells {
                storage: of, cells, ..
            } = *part
            {
                names |= of == storage && cells.contains(cell);
            }
        });
        names
    }

    /// Whether `footprint`, a shared storage's, a range's of it or a union's of these, has the slot
    /// `slot`; `false` for one whose record is gone.
    fn footprint_names_slot(&self, footprint: FootprintId, slot: u32) -> bool {
        let names = |id: &FootprintId| match self.footprint(*id).map(|record| &record.kind) {
            Some(FootprintKind::SharedStorage { .. }) => true,
            Some(&FootprintKind::StorageRange { first, len, .. }) => {
                CellRange::part(first, len).contains(CellRange::part(slot, 1))
            }
            _ => false,
        };
        self.registrations(&footprint).iter().any(names)
    }

    /// The rule of a sequential regrant of a transaction-local grant over `coverage` by the
    /// transaction aged `age` (ADR-020 I.5 and its amendment on whom a regrant waits for; D35,
    /// question 5): an overlapping count with an older transaction's registration dooms the
    /// regranting transaction ([`PendingRegrant::Doom`], before any ordinary waiter's count); an
    /// ordinary waiter is waited out ([`PendingRegrant::Wait`]), unless a live transaction-local
    /// grant keeps it waiting; otherwise the regrant proceeds. Its own and younger transactions'
    /// registrations are ignored, and what the token's holder passes, as at any other establishment
    /// ([`PendingRegistration::holds_back`]). The rule is for the rest, the holder's too.
    ///
    /// The two kinds differ since the answer does: a doomed transaction returns every grant before
    /// it waits, so no circle closes whatever the older one still waits for; a member that waits
    /// here keeps its transaction's grants.
    pub fn pending_regrant(&self, coverage: &Coverage, age: AttemptId) -> PendingRegrant {
        if self.access_queues.counts == 0 {
            return PendingRegrant::Proceed;
        }
        let urgent = self.precedence.has(age);
        let mut wait = None;
        for (key, covered, registrations) in self.access_queues.counts() {
            if !self.coverages_overlap(covered, coverage) {
                continue;
            }
            let holding = (registrations.iter())
                .filter(|r| r.holds_back(age, urgent) && self.waits_over(r, covered, coverage));
            for registration in holding {
                match registration.waiter {
                    PendingWaiter::Transaction { .. } => return PendingRegrant::Doom(key),
                    PendingWaiter::Ordinary => {
                        if wait.is_none() && !self.is_held_up(key, registration.pid) {
                            wait = Some(key);
                        }
                    }
                }
            }
        }
        wait.map_or(PendingRegrant::Proceed, PendingRegrant::Wait)
    }

    /// Whether a live transaction-local grant, whoever's it is, keeps the ordinary waiter `pid`
    /// waiting that is registered in the count of `key`. A queued access is judged by every grant
    /// over its slot, any other waiter by the grant whose return it registered for; one that was
    /// woken and has not looked again yet counts as able to go on, and says so if it is not
    /// ([`take_waiters_behind`](Self::take_waiters_behind)). Allocates nothing.
    fn is_held_up(&self, key: PendingKey, pid: Pid) -> bool {
        let local = |g: &Grant| g.is_external_local(pid.0, None);
        let queued = (key.storage())
            .and_then(|storage| self.access_queues.of_object(storage))
            .and_then(|queue| {
                let ticket = queue.tickets.iter().find(|t| t.pid == pid)?;
                Some((queue.cell(ticket.slot)?, ticket))
            });
        match queued {
            Some((cell, ticket)) => self.is_kept_waiting(cell, ticket, local),
            None => (self.access_queues.leases_awaited_by(pid))
                .any(|lease| self.grants.get(lease).is_some_and(local)),
        }
    }

    /// [`pending_regrant`](Self::pending_regrant) once more under the write lock, the member `pid`
    /// registered in the same step among the waiters of the count that it has to wait for: the
    /// queue to park on, `None` when the rule answers otherwise now. No release and no waiter that
    /// waits on for another grant slips in between. May allocate.
    pub fn register_regrant_wait(
        &mut self,
        coverage: &Coverage,
        pid: Pid,
        age: AttemptId,
    ) -> Option<AccessWaitIdx> {
        match self.pending_regrant(coverage, age) {
            PendingRegrant::Wait(key) => self.access_queues.register_count_wait(key, pid),
            PendingRegrant::Proceed | PendingRegrant::Doom(_) => None,
        }
    }

    /// Whoever waits for a count in which `pid` is registered, taken out to be woken after the
    /// lock: `pid` waits on, now for the return of another grant. A regrant has to ask again, since
    /// it does not wait for one that a grant keeps waiting (`is_held_up`); a transaction at its
    /// retry point registers again. May allocate.
    pub fn take_waiters_behind(&mut self, pid: Pid) -> WaitList {
        self.access_queues.take_waiters_behind(pid)
    }

    /// Records the hold of a ticket's `#awaitParked` arrival ([`AccessQueues::set_held`]).
    pub fn set_access_held(&mut self, queue: AccessWaitIdx, ticket: u64, held: bool) -> bool {
        self.access_queues.set_held(queue, ticket, held)
    }

    /// Records what a queued ticket waits on for, a transaction-local grant (`local`; ADR-019 F.3)
    /// or an ordinary one ([`AccessQueues::set_local`]), with its registration in the storage's
    /// pending count (ADR-020 I.5). The caller then sets the storage's `PENDING_EXTERNAL` bit, or
    /// clears it as the release answered says, under this lock, and wakes the count's waiters after
    /// it.
    pub fn set_access_local(
        &mut self,
        queue: AccessWaitIdx,
        ticket: u64,
        local: bool,
    ) -> Option<Released> {
        self.access_queues.set_local(queue, ticket, local)
    }

    /// Registers the transaction of `pid` waiting at its retry point for the grants that suspend its
    /// `op` on `cell` (ADR-019 I.3; [`AccessQueues::register_retry`]); the caller checked
    /// under this same write lock that a live grant suspends the access, so no return can slip
    /// between the check and the registration ("under the lock a return takes to wake"). Answers
    /// the queue the process parks on.
    pub fn register_retry_wait(&mut self, cell: SharedCell, pid: Pid, op: Access) -> AccessWaitIdx {
        self.access_queues.register_retry(cell, pid, op)
    }

    /// Leaves the registration of `pid` among `storage`'s retry waiters, if one is left (I.3;
    /// [`AccessQueues::leave_retry`]). Allocates nothing.
    pub fn leave_retry_wait(&mut self, storage: Oop, pid: Pid) -> bool {
        self.access_queues.leave_retry(storage, pid)
    }

    /// The retry waiters of `storage`, taken out to be woken by the return of a grant over it,
    /// under the write lock that removes the grant (I.3; ADR-018 B.6 as amended;
    /// [`AccessQueues::take_retry`]). One load while no queue lives; allocates nothing.
    pub fn take_retry_waiters(&mut self, storage: Oop) -> RetryWaiters {
        self.access_queues.take_retry(storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage(n: i64) -> Oop {
        Oop::small_integer(n).unwrap()
    }

    /// The transaction of process `pid`, which waits at its retry point for slot 0.
    fn retrying(pid: u64, op: Access) -> RetryWaiter {
        RetryWaiter {
            pid: Pid(pid),
            slot: 0,
            op,
        }
    }

    /// The processes queued for `storage`, in their order.
    fn waiting(q: &AccessQueues, storage: Oop) -> Vec<Pid> {
        q.waiting_for(storage).map(|t| t.pid).collect()
    }

    #[test]
    fn an_entry_with_no_generation_left_takes_no_queue() {
        // A stale index names nothing, whatever else has waited since.
        let mut q = AccessQueues::default();
        let cell = SharedCell::in_test(storage(1), 0);
        let wait =
            |q: &mut AccessQueues, pid| q.enqueue(cell, Pid(pid), Access::Write, false).unwrap();
        let (first, ticket) = wait(&mut q, 10);
        q.leave(first, ticket).unwrap();
        q.entries[first.slot as usize].generation = u32::MAX - 1;
        let (last, ticket) = wait(&mut q, 11);
        assert_eq!((last.slot, last.generation), (first.slot, u32::MAX - 1));
        q.leave(last, ticket).unwrap();
        let (next, ticket) = wait(&mut q, 12);
        assert_ne!(next.slot, first.slot);
        assert_eq!(q.ticket(last, ticket), None);
        assert_eq!(q.ticket(next, ticket).map(|t| t.pid), Some(Pid(12)));
    }

    #[test]
    fn the_accesses_to_a_slot_queue_in_the_order_in_which_they_began_to_wait() {
        // I.2, §4.14.2: one queue per storage; tickets in arrival order for each slot, whatever slots
        // the others are to.
        let mut q = AccessQueues::default();
        let (a, s) = (storage(1), storage(2));
        let (qa, t1) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(10), Access::Write, false)
            .unwrap();
        let (qa2, t2) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(11), Access::Read, false)
            .unwrap();
        let (qs, t3) = q
            .enqueue(SharedCell::in_test(s, 0), Pid(12), Access::Write, false)
            .unwrap();
        assert_eq!(qa, qa2, "one queue per storage");
        assert_ne!(qa, qs);
        assert!(t1 < t2);
        assert_eq!(t3, 1, "each queue counts its own tickets");
        assert_eq!(waiting(&q, a), [Pid(10), Pid(11)]);
        assert_eq!(waiting(&q, s), [Pid(12)]);
        assert_eq!(waiting(&q, storage(3)), []);
        assert_eq!(q.object(qa), Some(a));
        assert_eq!(q.ticket_of(qa, Pid(11)).map(|t| t.op), Some(Access::Read));
        assert_eq!((q.queue_count(), q.waiting()), (2, 3));
        for (slot, pid) in [(7, 20), (3, 21), (7, 22), (0, 23), (3, 24)] {
            let (queue, ticket) = q
                .enqueue(SharedCell::in_test(a, slot), Pid(pid), Access::Read, false)
                .unwrap();
            assert_eq!(queue, qa);
            assert_eq!(q.ticket(queue, ticket).map(|t| t.slot), Some(slot));
        }
        let at = |slot| q.waiting_at(a, slot).map(|t| t.pid.0).collect::<Vec<_>>();
        assert_eq!(
            [at(0), at(3), at(7)],
            [vec![10, 11, 23], vec![21, 24], vec![20, 22]]
        );
        assert_eq!([at(1), at(8)], [vec![], vec![]]);
        assert_eq!(q.waiting_at(s, 7).count(), 0, "another storage's");
        assert_eq!(waiting(&q, a), [10, 11, 23, 21, 24, 20, 22].map(Pid));
    }

    #[test]
    fn the_baton_passes_on_every_exit_allocation_free() {
        // I.2's baton: whatever ends a queued access removes its ticket and leaves the order of
        // the others; leaving twice changes nothing; the last ticket frees the queue and a stale
        // index names nothing. Whom the leaving wakes is the grants' to say
        // (`a_wait_ends_with_the_grants_that_suspend_it_and_the_order_binds_the_admitted`). Under
        // the allocation guard (§27.6.8: a cancellation's unwind and a fatal end's settlement run
        // the hook).
        let mut q = AccessQueues::default();
        let a = storage(1);
        let (queue, t1) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(10), Access::Write, false)
            .unwrap();
        let (_, t2) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(11), Access::Write, false)
            .unwrap();
        let (_, t3) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(12), Access::Write, false)
            .unwrap();
        let _zone = mt_core::NoAllocZone::enter();
        assert_eq!(q.leave(queue, t2).map(|t| t.pid), Some(Pid(11)));
        assert_eq!(q.leave(queue, t2), None, "once");
        assert!(q.waiting_for(a).map(|t| t.pid).eq([Pid(10), Pid(12)]));
        assert_eq!(q.leave(queue, t1).map(|t| t.pid), Some(Pid(10)));
        // The last one leaves: the queue is freed, its index stale.
        assert_eq!(q.leave(queue, t3).map(|t| t.pid), Some(Pid(12)));
        assert_eq!(q.queue_count(), 0);
        assert_eq!(q.waiting_for(a).count(), 0);
        assert!(!q.set_held(queue, t3, true));
        drop(_zone);
        // The slot is reused under its next generation; the old index names nothing there.
        let (again, t) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(13), Access::Read, false)
            .unwrap();
        assert_eq!(again.slot, queue.slot);
        assert_ne!(again.generation, queue.generation);
        assert_eq!(t, 1);
        assert_eq!(q.leave(queue, 1), None, "a stale index");
        assert_eq!(waiting(&q, a), [Pid(13)]);
    }

    #[test]
    fn a_held_arrival_is_recorded_per_ticket() {
        let mut q = AccessQueues::default();
        let (queue, t) = q
            .enqueue(
                SharedCell::in_test(storage(1), 0),
                Pid(10),
                Access::Write,
                false,
            )
            .unwrap();
        assert!(!q.ticket(queue, t).unwrap().held);
        assert!(q.set_held(queue, t, true));
        assert!(q.ticket(queue, t).unwrap().held);
        assert!(q.set_held(queue, t, false));
        assert!(!q.ticket(queue, t).unwrap().held);
    }

    #[test]
    fn retry_waiters_keep_their_queue_and_leave_or_are_taken_without_allocating() {
        // ADR-019 I.3 (WS-A9.2b): a queue lives while it holds a ticket or a retry waiter; a
        // retry waiter registers once, under its latest operation; leaving and taking allocate
        // nothing, are idempotent and free a queue left idle, whose index then goes stale; a
        // ticket's leaving keeps a queue its retry waiters still hold.
        let mut q = AccessQueues::default();
        let (a, b) = (storage(1), storage(2));
        let queue = q.register_retry(SharedCell::in_test(a, 0), Pid(20), Access::Read);
        assert_eq!(
            q.register_retry(SharedCell::in_test(a, 0), Pid(20), Access::Write),
            queue
        );
        assert_eq!(q.retry_waiters(queue), [retrying(20, Access::Write)]);
        assert_eq!(
            q.retry_waiter(queue, Pid(20)),
            Some(retrying(20, Access::Write))
        );
        let (fifo, ticket) = q
            .enqueue(SharedCell::in_test(a, 0), Pid(10), Access::Read, false)
            .unwrap();
        assert_eq!(fifo, queue, "one queue per storage");
        q.register_retry(SharedCell::in_test(b, 0), Pid(21), Access::Read);
        assert_eq!((q.queue_count(), q.waiting(), q.retrying()), (2, 1, 2));
        let _zone = mt_core::NoAllocZone::enter();
        assert!(q.leave(queue, ticket).is_some());
        assert_eq!(q.queue_count(), 2, "its retry waiter keeps the queue");
        assert!(q.leave_retry(a, Pid(20)));
        assert!(!q.leave_retry(a, Pid(20)), "once");
        assert_eq!(q.queue_count(), 1, "freed when idle");
        assert_eq!(
            q.retry_waiter(queue, Pid(20)),
            None,
            "a stale index names nothing"
        );
        let taken = q.take_retry(b);
        assert_eq!(taken.len(), 1);
        assert!(q.take_retry(b).is_empty(), "taken whole, once");
        assert!(!q.leave_retry(b, Pid(21)), "nothing is left to leave");
        assert_eq!((q.queue_count(), q.retrying()), (0, 0));
        drop(taken);
        drop(_zone);
        q.register_retry(SharedCell::in_test(a, 0), Pid(22), Access::Read);
        assert_eq!(q.take_retry(a).as_slice(), [retrying(22, Access::Read)]);
    }

    #[test]
    fn queued_storages_are_roots_of_the_tables() {
        let mut tables = AuthorityTables::new();
        let (a, moved) = (storage(1), storage(9));
        let (c, moved_c) = (storage(3), storage(8));
        tables
            .enqueue_access(SharedCell::in_test(a, 0), Pid(10), Access::Read, false)
            .unwrap();
        // A queue that only retry waiters hold (I.3) is a root as well.
        tables.register_retry_wait(SharedCell::in_test(c, 0), Pid(11), Access::Write);
        mt_heap::Roots::trace(&mut tables, mt_heap::Visit::Copy, &mut |oop| {
            if *oop == a {
                *oop = moved;
            } else if *oop == c {
                *oop = moved_c;
            }
        });
        let next = |storage| {
            tables
                .next_access_to_wake(SharedCell::in_test(storage, 0))
                .map(|t| t.pid)
        };
        assert_eq!(next(moved), Some(Pid(10)));
        assert_eq!(next(a), None);
        assert_eq!(tables.take_retry_waiters(c).len(), 0);
        assert_eq!(
            tables.take_retry_waiters(moved_c).as_slice(),
            [retrying(11, Access::Write)]
        );
    }

    #[test]
    fn a_queued_access_keeps_the_moment_it_began_to_wait() {
        // §4.16.6: the access waits for a lending, then for a borrow, during which it is not
        // registered, and then for a lending again. A transaction that began after it does not pass
        // it, with the token or without.
        let mut t = AuthorityTables::new();
        let storage = storage(1);
        let key = PendingKey::Storage(storage);
        for local in [true, false] {
            let (queue, ticket) = t
                .enqueue_access(
                    SharedCell::in_test(storage, 0),
                    Pid(10),
                    Access::Write,
                    local,
                )
                .unwrap();
            let later = t.access_queues.attempts.draw().expect("ids are left");
            if local {
                assert!(t.set_access_local(queue, ticket, false).is_some());
            }
            assert!(!t.access_queues.count_blocks(key, later, true, |_| true));
            assert!(t.set_access_local(queue, ticket, true).is_none());
            for urgent in [false, true] {
                assert!(t.access_queues.count_blocks(key, later, urgent, |_| true));
            }
            let _ = t.leave_access_queue(queue, ticket);
        }
    }

    #[test]
    fn a_ticket_is_in_the_pending_count_while_it_waits_for_a_transaction_local_grant() {
        // ADR-019 F.3; ADR-020 I.5 (WS-A10.1): a ticket that waits for a transaction-local grant
        // registers as an ordinary waiter in its storage's pending count, which makes the
        // storage pending external, and keeps it so until it leaves or waits on for an ordinary
        // grant; a transaction waiting for the count is kept among the count's waiters, not
        // taken by a return (`take_retry`), and handed over at the release of a registration.
        // Leaving and releasing allocate nothing; the queues are freed when idle.
        let mut t = AuthorityTables::new();
        let a = storage(1);
        let (queue, t1) = t
            .enqueue_access(SharedCell::in_test(a, 0), Pid(10), Access::Write, false)
            .unwrap();
        assert!(
            !t.access_queues().pending_external(a),
            "an ordinary grant's waiter pends nothing"
        );
        let (_, t2) = t
            .enqueue_access(SharedCell::in_test(a, 0), Pid(11), Access::Write, true)
            .unwrap();
        assert!(t.access_queues().pending_external(a));
        assert!(t.set_access_local(queue, t1, true).is_none());
        let key = PendingKey::Storage(a);
        assert_eq!(
            t.access_queues().pending_registrations(key).len(),
            2,
            "the first waits for a transaction-local grant too now"
        );
        let released = t
            .set_access_local(queue, t1, false)
            .expect("it waits on for an ordinary one");
        assert_eq!(released.cleared, None, "the second is registered still");
        assert!(t.set_access_local(queue, t1, true).is_none());
        assert_eq!(
            t.access_queues()
                .pending_registrations(key)
                .iter()
                .map(|r| (r.pid, r.waiter))
                .collect::<Vec<_>>(),
            [
                (Pid(11), PendingWaiter::Ordinary),
                (Pid(10), PendingWaiter::Ordinary)
            ]
        );
        let whole = t.shared_storage_footprint(0, crate::Domain::Process(1));
        let waiting = t
            .register_pending_wait(key, whole, Pid(20), AttemptId(5), false)
            .expect("an ordinary waiter holds every transaction back");
        assert_eq!(
            t.register_pending_wait(key, whole, Pid(20), AttemptId(5), false),
            Some(waiting),
            "once"
        );
        assert!(t.access_queues().is_count_waiter(waiting, Pid(20)));
        assert_eq!(
            t.access_queues()
                .first_blocking(waiting, Some(AttemptId(5))),
            Some(Pid(11))
        );
        let _zone = mt_core::NoAllocZone::enter();
        assert!(
            t.take_retry_waiters(a).is_empty(),
            "a return takes no count waiter"
        );
        let left = t.leave_access_queue(queue, t1);
        assert_eq!(left.next, Some(Pid(11)), "the baton passes");
        let released = left.released.expect("a local ticket's registration goes");
        assert_eq!(released.waiters.as_slice(), [Pid(20)], "woken to re-check");
        assert_eq!(released.cleared, None, "another ordinary waiter is left");
        assert!(t.access_queues().pending_external(a));
        let left = t.leave_access_queue(queue, t2);
        let released = left
            .released
            .expect("the last local ticket's registration goes");
        assert!(released.waiters.is_empty());
        assert_eq!(released.cleared, Some(a), "no ordinary waiter is left");
        assert!(!t.access_queues().pending_external(a));
        drop(_zone);
        assert_eq!(t.access_queues().queue_count(), 0, "freed once idle");
    }

    #[test]
    fn a_registration_names_the_slot_of_the_wait_that_began_last() {
        // ADR-020 I.5: a process has one registration in a count. One that registers again keeps
        // its place and its moment, and the slot is the new wait's, or none for a wait that has no
        // ticket.
        let mut t = AuthorityTables::new();
        let (a, pid) = (storage(1), Pid(10));
        let key = PendingKey::Storage(a);
        let registered = |t: &AuthorityTables| {
            let one = t.access_queues().pending_registrations(key);
            assert_eq!(one.len(), 1);
            (one[0].slot, one[0].waiter, one[0].since)
        };
        t.enqueue_access(SharedCell::in_test(a, 2), pid, Access::Write, true)
            .unwrap();
        let (slot, waiter, since) = registered(&t);
        assert_eq!((slot, waiter), (Some(2), PendingWaiter::Ordinary));
        t.enqueue_access(SharedCell::in_test(a, 5), pid, Access::Read, true)
            .unwrap();
        assert_eq!(registered(&t), (Some(5), PendingWaiter::Ordinary, since));
        let cells = Coverage::storage_in_test(a);
        let age = PendingWaiter::Transaction { age: AttemptId(3) };
        t.access_queues.register_count(key, &cells, pid, age);
        assert_eq!(registered(&t), (None, age, since));
    }

    #[test]
    fn a_lease_queue_holds_the_waiters_of_one_grant_and_is_taken_whole() {
        // ADR-019 F.3 (WS-A9.3): the processes waiting for a transaction-local grant's return
        // register once each in the grant's lease queue — no ticket, no storage —, leave it on
        // every other end of their wait, and the return takes the rest whole, freeing the queue
        // and staling its index. Leaving and taking allocate nothing.
        let mut q = AccessQueues::default();
        let lease = LeaseIdx::new(3, 1);
        let queue = q.register_lease(lease, Pid(10));
        assert_eq!(q.register_lease(lease, Pid(10)), queue, "once");
        assert_eq!(q.register_lease(lease, Pid(11)), queue);
        assert_ne!(
            q.register_lease(LeaseIdx::new(4, 1), Pid(12)),
            queue,
            "one queue per grant"
        );
        assert_eq!(q.lease(queue), Some(lease));
        assert_eq!(q.object(queue), None);
        assert_eq!(q.lease_waiters(queue), [Pid(10), Pid(11)]);
        assert_eq!(q.lease_waiting(), 3);
        let _zone = mt_core::NoAllocZone::enter();
        assert!(q.leave_lease(lease, Pid(11)));
        assert!(!q.leave_lease(lease, Pid(11)), "once");
        let taken = q.take_lease(lease);
        assert_eq!(taken.as_slice(), [Pid(10)]);
        assert!(q.take_lease(lease).is_empty(), "taken whole, once");
        drop(taken);
        drop(_zone);
        assert_eq!(q.lease(queue), None, "a stale index names nothing");
        assert_eq!(q.queue_count(), 1, "the other grant's queue lives on");
    }

    #[test]
    fn a_count_holds_back_younger_transactions_and_ordinary_waiters_hold_back_all() {
        // ADR-020 I.5 (D35, question 5): an ordinary registration holds back every
        // establishment; a transaction's only the younger ones' — an older transaction ignores
        // it, and a transaction ignores its own. A process registers once per count, its kind
        // replaced; its release wakes the count's waiters and frees an idle count.
        assert!(PendingWaiter::Ordinary.blocks(AttemptId(1)));
        let old = PendingWaiter::Transaction { age: AttemptId(5) };
        assert!(old.blocks(AttemptId(6)), "a younger establishment waits");
        assert!(!old.blocks(AttemptId(5)), "its own");
        assert!(!old.blocks(AttemptId(4)), "an older one ignores it");
        let mut q = AccessQueues::default();
        let key = PendingKey::Footprint(FootprintId(7));
        let coverage = Coverage::Subtree(crate::tables::SubdivisionId(40));
        let at = q.register_count(key, &coverage, Pid(30), old);
        assert_eq!(q.register_count(key, &coverage, Pid(30), old), at, "once");
        assert_eq!(q.pending_count(key), 1);
        for urgent in [false, true] {
            assert!(q.count_blocks(key, AttemptId(9), urgent, |_| true));
            assert!(!q.count_blocks(key, AttemptId(3), urgent, |_| true));
        }
        assert_eq!(q.register_count_wait(key, Pid(31)), Some(at));
        assert_eq!(q.count_waiting(), 1);
        assert_eq!(q.registered_key_of(Pid(30)), Some(key));
        assert_eq!(q.count_key(at), Some(key));
        let _zone = mt_core::NoAllocZone::enter();
        let released = q.release_count(key, Pid(30)).expect("registered");
        assert_eq!(released.waiters.as_slice(), [Pid(31)]);
        assert_eq!(released.cleared, None, "a footprint has no bit");
        assert!(q.release_count(key, Pid(30)).is_none(), "once");
        drop(released);
        drop(_zone);
        assert_eq!(q.queue_count(), 0, "an idle count is freed");
        assert_eq!(q.registered_key_of(Pid(30)), None);
    }
}
