//! The access queues of waiting shared-storage accesses (ADR-019 I.2, slice WS-A9.2; Foundation
//! §4.14.2): one FIFO per `SharedStorage` with waiters, keyed by the storage — whose oop is a
//! root of the authority tables while its queue lives — and named by an [`AccessWaitIdx`], the
//! slot of the queue and the slot's generation. Tickets are issued in arrival order; an access no
//! grant suspends never queues, so the order is among waiters only.
//!
//! **Whose turn it is.** "An access waits for grants, never for another access" (§4.14.2, "Waiting
//! order"), so it holds up nobody while a grant suspends it. The turn is the first ticket's whose
//! wait has ended: no grant of the kind it waits for suspends it any more
//! ([`AuthorityTables::next_access_to_wake`]). It then looks again, and performs, fails for an
//! independent reason, or waits on for a grant of the other kind. Only an access that the live
//! grants admit waits behind an earlier admitted one. The grants over a storage may nest, so
//! an earlier access may have to wait longer than a later one: a stranger waits for the outermost
//! grant, the holder of that grant only for what it lent on. Were the turn the head's alone, the
//! holder would wait for the stranger, and the stranger for the holder's return. The text keeps the
//! order for each slot of the storage; the queue keeps it for all of them together.
//!
//! **The lock a return takes to wake.** The queues live in the [`AuthorityTables`], behind their
//! lock: a waiting access checks the grants and enqueues under the write lock, and a return
//! removes the grant and finds the access whose turn it is under it too
//! ([`AuthorityTables::next_access_to_wake`]), so a return either finds the waiter queued and
//! wakes it — the scheduler remembers a wake that reaches a process still running toward its
//! park — or the waiter finds the grant gone.
//!
//! **The baton.** A ticket leaves its queue only with the `AccessWait` frame of its access:
//! whatever ends a queued access pops the frame, whose drop hook calls
//! [`AuthorityTables::leave_access_queue`] — the access performed, a revalidation that failed for
//! an independent reason, a cancellation delivered at the frame's `Resend`, the process's fatal
//! end — and the access whose turn it is then is answered, to be woken. A woken access that a
//! grant accepted meanwhile suspends again keeps its ticket and passes the turn on too, before it
//! parks. Leaving allocates nothing (the ticket was secured when it queued) and is idempotent: a
//! ticket leaves once, and a stale index names no queue. No queue keeps a ticket whose access has
//! ended, so the waker never needs to skip one: it wakes the process whatever that is doing, and
//! one held at a checkpoint or still running re-validates when it next runs (ADR-019 I.2 reads
//! "skips a ticket whose process no longer waits on the queue"; with tickets leaving only with
//! their frames there is none).
//!
//! **The retry waiters** (ADR-019 I.3, slice WS-A9.2b; §4.14.2: "Inside a transaction, a waiting
//! access follows the transaction's coordination and recovery rules"). Inside an attempt a waiting
//! access never queues: the attempt is rolled back and retries, and its boundary frame waits at
//! the retry point, outside any attempt, for the grants that suspended the access. That wait is
//! registered here too, in the storage's queue but beside its FIFO — [`RetryWaiters`], the
//! processes that wait to read and to write, with no ticket and no place in the order: the FIFO's
//! head never waits for them nor they for it, and a retried attempt, which may not repeat its
//! access at all, strands no queue. The process checks the grants and registers under the tables'
//! write lock ([`AuthorityTables::register_retry_wait`]), and a return removes the grant and takes
//! the storage's retry waiters under the same lock, as it finds whose turn it is in the FIFO
//! ([`AuthorityTables::take_retry_waiters`]): a return either finds the registration and wakes the
//! process, or the process finds the grant gone — no wake is lost, and a wake that reaches the
//! process still running toward its park is remembered by the scheduler for that park. Taking
//! them allocates nothing (§27.6.8: a holder's return runs in its settlement): the lists move out
//! of the table whole, and the returner wakes them after the lock. Every other end of the wait
//! leaves the registration ([`AuthorityTables::leave_retry_wait`]): the retry point's hook once
//! nothing suspends the access any more, and the boundary frame's drop hook — the cancellation the
//! retry point delivers, the fatal end —, so no registration outlives its wait to wake the
//! process later for another one. A queue lives while it holds a ticket or a retry waiter.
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
//! the storage's FIFO as a waiting form does, marked [`AccessTicket::local`], and keeps the baton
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
//! retires WS-A9.3's fairness flags — a region grant entry's `pending_external`, which died with
//! the entry at the return, and a storage's pending state of its own). Every wait for a
//! transaction-local grant registers its waiter, under the lock it checks the grant under, in the
//! **pending count** of the grant's footprint ([`PendingKey`]: a storage, or a region's
//! footprint), a queue of its own in the slot table whose registrations ([`PendingRegistration`])
//! carry the waiter's kind ([`PendingWaiter`]):
//!
//! - an **ordinary** waiter — a local ticket of a storage's FIFO, registered with its ticket and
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
//! own it ignores — is an internal conflict of the establishing attempt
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

use std::collections::VecDeque;
use std::sync::Arc;

use mt_core::layout::shared_storage_object as so;
use mt_core::{AccessWaitIdx, AttemptId, AttemptIds, LeaseIdx, Oop, Pid};
use mt_heap::SharedHeap;
use mt_ledger::WaitList;

use super::{Coverage, Grant};
use crate::context::Access;
use crate::tables::{AuthorityTables, FootprintId};

/// What a pending count is kept for (ADR-020 I.5): a `SharedStorage` — whose oop is a root of
/// the tables while it is counted — or a footprint of a region. `RetryWait::Pending` and
/// `mt_process::Process.pending` are keyed by it. Declared by slice M6.0; counted since WS-A10.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PendingKey {
    /// A `SharedStorage`'s storage object.
    Storage(Oop),
    /// A region's footprint: a registered subregion or range, or a whole region's.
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
    /// Its place in its queue's arrival order (from 1).
    pub ticket: u64,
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
}

/// The transactions waiting at their retry point for the grants over one storage (ADR-019
/// I.3), beside the storage's FIFO: no ticket and no place in its order. A return of a grant over
/// the storage takes them whole ([`AuthorityTables::take_retry_waiters`]) and wakes every one;
/// each revalidates at its retry point and registers again while a grant still suspends it.
#[derive(Debug, Default)]
pub struct RetryWaiters {
    /// The processes whose attempt's `awaitAt:` waits (a read).
    pub reads: WaitList,
    /// The processes whose attempt's `awaitAt:put:` waits (a write).
    pub writes: WaitList,
}

impl RetryWaiters {
    /// Whether nobody waits.
    pub fn is_empty(&self) -> bool {
        self.reads.is_empty() && self.writes.is_empty()
    }

    /// How many processes wait.
    pub fn len(&self) -> usize {
        self.reads.len() + self.writes.len()
    }

    /// The operation `pid` waits for, if it waits.
    pub fn op_of(&self, pid: Pid) -> Option<Access> {
        if self.reads.as_slice().contains(&pid) {
            Some(Access::Read)
        } else if self.writes.as_slice().contains(&pid) {
            Some(Access::Write)
        } else {
            None
        }
    }

    /// The waiting processes with their operations, reads first (diagnostics and tests).
    pub fn entries(&self) -> Vec<(Pid, Access)> {
        let reads = self.reads.as_slice().iter().map(|&p| (p, Access::Read));
        let writes = self.writes.as_slice().iter().map(|&p| (p, Access::Write));
        reads.chain(writes).collect()
    }

    /// Registers `pid` as waiting for `op`, once: a process registered already keeps its place
    /// (a spurious wake re-registers it), `op` replacing its operation. May allocate.
    fn register(&mut self, pid: Pid, op: Access) {
        match self.op_of(pid) {
            Some(registered) if registered == op => {}
            Some(_) => {
                self.remove(pid);
                self.list_mut(op).push(pid);
            }
            None => self.list_mut(op).push(pid),
        }
    }

    /// Removes `pid`; answers whether it waited. Allocates nothing.
    fn remove(&mut self, pid: Pid) -> bool {
        let read = self.reads.remove(pid);
        let write = self.writes.remove(pid);
        read || write
    }

    fn list_mut(&mut self, op: Access) -> &mut WaitList {
        match op {
            Access::Read => &mut self.reads,
            Access::Write => &mut self.writes,
        }
    }
}

/// What a queue serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QueueKey {
    /// A `SharedStorage`, whose oop is a root of the tables (I.2).
    Storage(Oop),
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
    /// The access whose turn it is once the ticket has left, to wake
    /// ([`AuthorityTables::next_access_to_wake`]).
    pub next: Option<Pid>,
    /// When the leaving ticket was a local one: its release from the storage's pending count —
    /// the count's waiters to wake, and the storage whose `PENDING_EXTERNAL` bit the caller clears
    /// while it still holds the lock when no ordinary waiter is left.
    pub released: Option<Released>,
}

/// The queue of one storage, of one transaction-local grant's return, or one pending count.
#[derive(Debug)]
struct AccessQueue {
    /// What the queue serves.
    key: QueueKey,
    /// The next ticket to issue.
    next_ticket: u64,
    /// The queued accesses, head first (a storage's).
    tickets: VecDeque<AccessTicket>,
    /// The transactions waiting at their retry point for the storage's grants (I.3), beside the
    /// FIFO.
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

    /// The storage the queue serves, if it serves one.
    fn storage(&self) -> Option<Oop> {
        match self.key {
            QueueKey::Storage(storage) => Some(storage),
            QueueKey::Lease(_) | QueueKey::Count(_) => None,
        }
    }

    /// Whether a count's registrations hold back an establishment by the transaction aged `age`
    /// ([`PendingRegistration::holds_back`]).
    fn blocks(&self, age: AttemptId, urgent: bool) -> bool {
        self.registrations.iter().any(|r| r.holds_back(age, urgent))
    }

    /// Whether a count holds an ordinary waiter's registration.
    fn has_ordinary(&self) -> bool {
        self.registrations
            .iter()
            .any(|r| r.waiter == PendingWaiter::Ordinary)
    }
}

/// One slot of the queue table.
#[derive(Debug, Default)]
struct QueueSlot {
    /// Advanced each time the slot's queue is freed, so a stale index names nothing. A slot whose
    /// generations are spent, at `u32::MAX`, takes no queue again.
    generation: u32,
    /// The queue, while one lives in the slot.
    queue: Option<AccessQueue>,
}

/// The FIFO access queues of the storages with waiting accesses (ADR-019 I.2), the lease queues
/// of the waits for transaction-local grants (F.3) and the pending counts (ADR-020 I.5): a slot
/// table whose live queues are found by what they serve. Behind the authority tables' lock.
#[derive(Debug, Default)]
pub struct AccessQueues {
    slots: Vec<QueueSlot>,
    /// How many queues live (so a return over an unqueued storage looks no further).
    live: usize,
    /// How many pending counts live (so an establishment looks for none while nobody waits).
    counts: usize,
    /// The session's attempt counter, the clock of [`PendingRegistration::since`].
    pub(crate) attempts: Arc<AttemptIds>,
}

impl AccessQueues {
    /// The slot of the live queue of `storage`, if one lives.
    fn slot_of(&self, storage: Oop) -> Option<usize> {
        self.slot_of_key(QueueKey::Storage(storage))
    }

    /// The slot of the live queue serving `key`, if one lives.
    fn slot_of_key(&self, key: QueueKey) -> Option<usize> {
        if self.live == 0 {
            return None;
        }
        self.slots
            .iter()
            .position(|s| s.queue.as_ref().is_some_and(|q| q.key == key))
    }

    /// The live queue `queue` names (its generation current).
    fn get(&self, queue: AccessWaitIdx) -> Option<&AccessQueue> {
        let slot = self.slots.get(queue.slot as usize)?;
        if slot.generation != queue.generation {
            return None;
        }
        slot.queue.as_ref()
    }

    /// The live queue `queue` names, mutably.
    fn get_mut(&mut self, queue: AccessWaitIdx) -> Option<&mut AccessQueue> {
        let slot = self.slots.get_mut(queue.slot as usize)?;
        if slot.generation != queue.generation {
            return None;
        }
        slot.queue.as_mut()
    }

    /// The slot of `storage`'s queue, created in a free slot when it has none. May allocate.
    fn queue_for(&mut self, storage: Oop) -> usize {
        self.queue_for_key(QueueKey::Storage(storage))
    }

    /// The slot of the queue serving `key`, created in a free slot when it has none. May
    /// allocate.
    fn queue_for_key(&mut self, key: QueueKey) -> usize {
        if let Some(slot) = self.slot_of_key(key) {
            return slot;
        }
        let free = |s: &QueueSlot| s.queue.is_none() && s.generation < u32::MAX;
        let slot = match self.slots.iter().position(free) {
            Some(free) => free,
            None => {
                self.slots.push(QueueSlot::default());
                self.slots.len() - 1
            }
        };
        self.slots[slot].queue = Some(AccessQueue {
            key,
            next_ticket: 1,
            tickets: VecDeque::new(),
            retrying: RetryWaiters::default(),
            waiters: WaitList::new(),
            registrations: Vec::new(),
            coverage: None,
        });
        self.live += 1;
        if matches!(key, QueueKey::Count(_)) {
            self.counts += 1;
        }
        slot
    }

    /// Frees the queue of `slot` once it holds no ticket, no retry waiter, no waiter and no
    /// registration, advancing the slot's generation so that its index goes stale. Allocates
    /// nothing.
    fn free_if_idle(&mut self, slot: usize) {
        let entry = &mut self.slots[slot];
        if entry.queue.as_ref().is_some_and(AccessQueue::is_idle) {
            let count = entry
                .queue
                .as_ref()
                .is_some_and(|q| matches!(q.key, QueueKey::Count(_)));
            entry.queue = None;
            entry.generation += 1;
            self.live -= 1;
            if count {
                self.counts -= 1;
            }
        }
    }

    /// Queues a waiting access of `pid` to `storage` behind every earlier one and answers its
    /// queue and ticket: the storage's queue, created in a free slot when it has none. `local`
    /// marks an access that waits for a transaction-local grant (ADR-019 F.3), which registers as
    /// an ordinary waiter in the storage's pending count (ADR-020 I.5) until it leaves. May
    /// allocate — the ticket and the registration are secured here, so that leaving never does.
    pub fn enqueue(
        &mut self,
        storage: Oop,
        pid: Pid,
        op: Access,
        local: bool,
    ) -> (AccessWaitIdx, u64) {
        let slot = self.queue_for(storage);
        let since = self.attempts.upcoming();
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut().expect("the slot's queue lives");
        let ticket = queue.next_ticket;
        queue.next_ticket += 1;
        queue.tickets.push_back(AccessTicket {
            ticket,
            pid,
            op,
            held: false,
            since,
            local,
        });
        let index = AccessWaitIdx::new(slot as u32, entry.generation);
        if local {
            self.register(
                PendingKey::Storage(storage),
                &Coverage::SharedCells { storage },
                PendingRegistration {
                    pid,
                    waiter: PendingWaiter::Ordinary,
                    since,
                },
            );
        }
        (index, ticket)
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
        let storage = q.storage()?;
        let t = q.tickets.iter_mut().find(|t| t.ticket == ticket)?;
        if t.local == local {
            return None;
        }
        t.local = local;
        let (pid, since) = (t.pid, t.since);
        let key = PendingKey::Storage(storage);
        if !local {
            return self.release_count(key, pid);
        }
        let registration = PendingRegistration {
            pid,
            waiter: PendingWaiter::Ordinary,
            since,
        };
        self.register(key, &Coverage::SharedCells { storage }, registration);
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
        self.slot_of_key(QueueKey::Count(key))
            .and_then(|slot| self.slots[slot].queue.as_ref())
    }

    /// Registers `pid`, which begins to wait now, as `waiter` in the pending count of `key`, which
    /// covers `coverage` — created when it has none (ADR-020 I.5). A process registered already
    /// keeps its registration, its kind replaced. Answers the count's queue. May allocate: the
    /// registration is the waiting side's.
    pub fn register_count(
        &mut self,
        key: PendingKey,
        coverage: &Coverage,
        pid: Pid,
        waiter: PendingWaiter,
    ) -> AccessWaitIdx {
        let since = self.attempts.upcoming();
        self.register(key, coverage, PendingRegistration { pid, waiter, since })
    }

    /// [`register_count`](Self::register_count) for a process that began to wait at
    /// `registration.since`.
    fn register(
        &mut self,
        key: PendingKey,
        coverage: &Coverage,
        registration: PendingRegistration,
    ) -> AccessWaitIdx {
        let slot = self.queue_for_key(QueueKey::Count(key));
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut().expect("the slot's queue lives");
        if queue.coverage.is_none() {
            queue.coverage = Some(coverage.clone());
        }
        let registrations = &mut queue.registrations;
        match registrations.iter_mut().find(|r| r.pid == registration.pid) {
            Some(registered) => registered.waiter = registration.waiter,
            None => registrations.push(registration),
        }
        AccessWaitIdx::new(slot as u32, entry.generation)
    }

    /// Releases the registration of `pid` in the pending count of `key`, if it has one (ADR-020
    /// I.5): the count's waiters are taken out to be woken — each re-checks the count —, and a
    /// storage left with no ordinary waiter is answered for its bit. A count left idle is freed.
    /// Idempotent; allocates nothing (a settlement runs it).
    pub fn release_count(&mut self, key: PendingKey, pid: Pid) -> Option<Released> {
        let slot = self.slot_of_key(QueueKey::Count(key))?;
        let released = {
            let queue = self.slots[slot].queue.as_mut()?;
            let at = queue.registrations.iter().position(|r| r.pid == pid)?;
            queue.registrations.remove(at);
            Released {
                key: Some(key),
                waiters: std::mem::take(&mut queue.waiters),
                cleared: key.storage().filter(|_| !queue.has_ordinary()),
            }
        };
        self.free_if_idle(slot);
        Some(released)
    }

    /// The key of a pending count in which `pid` is registered, if any (the release of every
    /// registration of a process walks them one at a time, allocation-free).
    pub fn registered_key_of(&self, pid: Pid) -> Option<PendingKey> {
        if self.counts == 0 {
            return None;
        }
        self.slots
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
        let slot = self.slot_of_key(QueueKey::Count(key))?;
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut()?;
        if !queue.waiters.as_slice().contains(&pid) {
            queue.waiters.push(pid);
        }
        Some(AccessWaitIdx::new(slot as u32, entry.generation))
    }

    /// Removes `pid` from the waiters of the pending count of `key`, if it is one (its wait
    /// ended otherwise than by a release: the count no longer holds it back, a cancellation, a
    /// fatal end); answers whether it was. A count left idle is freed. Idempotent; allocates
    /// nothing.
    pub fn leave_count_wait(&mut self, key: PendingKey, pid: Pid) -> bool {
        let Some(slot) = self.slot_of_key(QueueKey::Count(key)) else {
            return false;
        };
        let left = self.slots[slot]
            .queue
            .as_mut()
            .is_some_and(|q| q.waiters.remove(pid));
        self.free_if_idle(slot);
        left
    }

    /// The waiters of every pending count in which `pid` is registered, taken out
    /// ([`AuthorityTables::take_waiters_behind`]). One load while no count lives.
    fn take_waiters_behind(&mut self, pid: Pid) -> WaitList {
        let mut taken = WaitList::new();
        if self.counts == 0 {
            return taken;
        }
        for queue in self.slots.iter_mut().filter_map(|s| s.queue.as_mut()) {
            if queue.registrations.iter().any(|r| r.pid == pid) {
                for waiter in queue.waiters.drain() {
                    taken.push(waiter);
                }
            }
        }
        taken
    }

    /// Whether the pending count of `key` holds back an establishment by the transaction aged
    /// `age` ([`PendingRegistration::holds_back`]).
    pub fn count_blocks(&self, key: PendingKey, age: AttemptId, urgent: bool) -> bool {
        self.count(key).is_some_and(|q| q.blocks(age, urgent))
    }

    /// Every live pending count with its key, coverage and registrations (the establishments'
    /// overlap test, diagnostics).
    fn counts(&self) -> impl Iterator<Item = (PendingKey, &Coverage, &[PendingRegistration])> {
        self.slots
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
    /// what a count's waiter waits behind).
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
        let slot = self.queue_for_key(QueueKey::Lease(lease));
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut().expect("the slot's queue lives");
        if !queue.waiters.as_slice().contains(&pid) {
            queue.waiters.push(pid);
        }
        AccessWaitIdx::new(slot as u32, entry.generation)
    }

    /// Removes the registration of `pid` in `lease`'s queue, if one is left (the wait ended
    /// otherwise than by the return: a cancellation, a fatal end, a spurious wake); answers
    /// whether there was one. A queue left idle is freed. Idempotent; allocates nothing.
    pub fn leave_lease(&mut self, lease: LeaseIdx, pid: Pid) -> bool {
        let Some(slot) = self.slot_of_key(QueueKey::Lease(lease)) else {
            return false;
        };
        let left = self.slots[slot]
            .queue
            .as_mut()
            .is_some_and(|q| q.waiters.remove(pid));
        self.free_if_idle(slot);
        left
    }

    /// Removes `pid` from every lease queue, freeing those left idle: its wait has ended, and no
    /// grant keeps it waiting any more. Allocates nothing.
    fn leave_leases(&mut self, pid: Pid) {
        for slot in 0..self.slots.len() {
            let left = match self.slots[slot].queue.as_mut() {
                Some(q) if matches!(q.key, QueueKey::Lease(_)) => q.waiters.remove(pid),
                _ => false,
            };
            if left {
                self.free_if_idle(slot);
            }
        }
    }

    /// The transaction-local grants for whose return `pid` is registered (F.3). A process waits for
    /// one at a time, and its registration goes with the wait
    /// ([`release_pending_of`](AuthorityTables::release_pending_of)).
    fn leases_awaited_by(&self, pid: Pid) -> impl Iterator<Item = LeaseIdx> {
        self.slots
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
        let Some(slot) = self.slot_of_key(QueueKey::Lease(lease)) else {
            return WaitList::new();
        };
        let taken = self.slots[slot]
            .queue
            .as_mut()
            .map(|q| std::mem::take(&mut q.waiters))
            .unwrap_or_default();
        self.free_if_idle(slot);
        taken
    }

    /// The transaction-local grant whose return `queue` waits for, if it is a lease queue.
    pub fn lease(&self, queue: AccessWaitIdx) -> Option<LeaseIdx> {
        self.get(queue).and_then(|q| match q.key {
            QueueKey::Lease(lease) => Some(lease),
            QueueKey::Storage(_) | QueueKey::Count(_) => None,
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
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter(|q| matches!(q.key, QueueKey::Lease(_)))
            .map(|q| q.waiters.len())
            .sum()
    }

    /// How many transactions wait for pending counts at their retry point, over every count
    /// (ADR-020 I.5).
    pub fn count_waiting(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .filter(|q| matches!(q.key, QueueKey::Count(_)))
            .map(|q| q.waiters.len())
            .sum()
    }

    /// How many registrations the pending counts hold, over every count (ADR-020 I.5).
    pub fn registered(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.registrations.len())
            .sum()
    }

    /// Removes `ticket` from `queue` — its access ended (the baton, ADR-019 I.2) — and answers it,
    /// so that a local one's registration in the storage's pending count goes with it; whose turn
    /// it is then is the grants' to say ([`AuthorityTables::leave_access_queue`]). A queue that
    /// holds no ticket and no retry waiter any more is freed, its slot's generation advanced.
    /// Idempotent; allocates nothing.
    pub fn leave(&mut self, queue: AccessWaitIdx, ticket: u64) -> Option<AccessTicket> {
        let index = queue.slot as usize;
        let q = self.get_mut(queue)?;
        let at = q.tickets.iter().position(|t| t.ticket == ticket)?;
        let left = q.tickets.remove(at);
        self.free_if_idle(index);
        left
    }

    /// Registers `pid`, whose transaction waits at its retry point for the grants that suspend
    /// `op` on `storage` (ADR-019 I.3), among the retry waiters of the storage's queue — created
    /// when it has none —, beside the FIFO and with no ticket; registered already, it keeps its
    /// place. Answers the queue, which the process parks on (`WaitReason::Access`). May
    /// allocate: the registration is the waiting side's.
    pub fn register_retry(&mut self, storage: Oop, pid: Pid, op: Access) -> AccessWaitIdx {
        let slot = self.queue_for(storage);
        let entry = &mut self.slots[slot];
        entry
            .queue
            .as_mut()
            .expect("the slot's queue lives")
            .retrying
            .register(pid, op);
        AccessWaitIdx::new(slot as u32, entry.generation)
    }

    /// Removes the registration of `pid` among `storage`'s retry waiters, if one is left (I.3:
    /// the wait ended otherwise than by a return); answers whether there was one. A queue left
    /// idle is freed. Idempotent; allocates nothing.
    pub fn leave_retry(&mut self, storage: Oop, pid: Pid) -> bool {
        let Some(slot) = self.slot_of(storage) else {
            return false;
        };
        let left = self.slots[slot]
            .queue
            .as_mut()
            .is_some_and(|q| q.retrying.remove(pid));
        self.free_if_idle(slot);
        left
    }

    /// Takes every retry waiter of `storage` out of its queue (I.3: a return of a grant over the
    /// storage wakes them all), leaving none registered; a queue left idle is freed. Allocates
    /// nothing: the lists move out whole, and the caller wakes and drops them.
    pub fn take_retry(&mut self, storage: Oop) -> RetryWaiters {
        let Some(slot) = self.slot_of(storage) else {
            return RetryWaiters::default();
        };
        let taken = self.slots[slot]
            .queue
            .as_mut()
            .map(|q| RetryWaiters {
                reads: std::mem::take(&mut q.retrying.reads),
                writes: std::mem::take(&mut q.retrying.writes),
            })
            .unwrap_or_default();
        self.free_if_idle(slot);
        taken
    }

    /// The operation `pid` waits for at its retry point in `queue`, if it is registered there
    /// (diagnostics, I.4).
    pub fn retry_op(&self, queue: AccessWaitIdx, pid: Pid) -> Option<Access> {
        self.get(queue).and_then(|q| q.retrying.op_of(pid))
    }

    /// The retry waiters of `queue` with their operations, reads first (diagnostics and tests).
    pub fn retry_waiters(&self, queue: AccessWaitIdx) -> Vec<(Pid, Access)> {
        self.get(queue)
            .map(|q| q.retrying.entries())
            .unwrap_or_default()
    }

    /// The accesses queued for `storage`, in the order in which they began waiting (§4.14.2).
    /// Allocates nothing.
    pub fn waiting_for(&self, storage: Oop) -> impl Iterator<Item = &AccessTicket> {
        self.slot_of(storage)
            .and_then(|slot| self.slots[slot].queue.as_ref())
            .into_iter()
            .flat_map(|queue| queue.tickets.iter())
    }

    /// The ticket `ticket` of `queue`, while it is queued.
    pub fn ticket(&self, queue: AccessWaitIdx, ticket: u64) -> Option<AccessTicket> {
        self.get(queue)
            .and_then(|q| q.tickets.iter().find(|t| t.ticket == ticket).copied())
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

    /// The storage `queue` serves (`None` for a lease queue, ADR-019 F.3, and a pending count,
    /// ADR-020 I.5).
    pub fn storage(&self, queue: AccessWaitIdx) -> Option<Oop> {
        self.get(queue).and_then(AccessQueue::storage)
    }

    /// The tickets of `queue`, head first.
    pub fn tickets(&self, queue: AccessWaitIdx) -> Vec<AccessTicket> {
        self.get(queue)
            .map(|q| q.tickets.iter().copied().collect())
            .unwrap_or_default()
    }

    /// How many queues live, the pending counts among them.
    pub fn queue_count(&self) -> usize {
        self.live
    }

    /// How many accesses wait, over every queue: their tickets (the FIFOs).
    pub fn waiting(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.tickets.len())
            .sum()
    }

    /// How many transactions wait at their retry point for a storage's grants, over every queue
    /// (I.3).
    pub fn retrying(&self) -> usize {
        self.slots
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
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for queue in self.slots.iter_mut().filter_map(|s| s.queue.as_mut()) {
            match &mut queue.key {
                QueueKey::Storage(storage) => visitor(storage),
                QueueKey::Count(key) => key.trace(visitor),
                QueueKey::Lease(_) => {}
            }
            if let Some(coverage) = &mut queue.coverage {
                coverage.trace(visitor);
            }
        }
    }
}

impl AuthorityTables {
    /// The access queues (ADR-019 I.2).
    pub fn access_queues(&self) -> &AccessQueues {
        &self.access_queues
    }

    /// Queues a waiting access ([`AccessQueues::enqueue`]); the caller checked under this same
    /// write lock that a live grant suspends it, so no return can slip between the check and
    /// the queueing (I.2: "under the lock a return takes to wake"). A `local` ticket (ADR-019
    /// F.3: the access waits for a transaction-local grant) registers in the storage's pending
    /// count (ADR-020 I.5), making the storage pending external; the caller then sets its
    /// `PENDING_EXTERNAL` bit under this lock ([`mark_pending_external`]).
    pub fn enqueue_access(
        &mut self,
        storage: Oop,
        pid: Pid,
        op: Access,
        local: bool,
    ) -> (AccessWaitIdx, u64) {
        self.access_queues.enqueue(storage, pid, op, local)
    }

    /// The baton of a queued access that ends ([`AccessQueues::leave`]): its ticket leaves, and
    /// the process to wake — the access whose turn it is then
    /// ([`next_access_to_wake`](Self::next_access_to_wake)) — is answered, with the release of a
    /// local ticket's registration from the storage's pending count (ADR-020 I.5): the count's
    /// waiters, to wake, and the storage when no ordinary waiter is left — the caller clears its
    /// `PENDING_EXTERNAL` bit under this lock and wakes after it. Allocates nothing.
    pub fn leave_access_queue(&mut self, queue: AccessWaitIdx, ticket: u64) -> Left {
        let storage = self.access_queues.storage(queue);
        let (Some(storage), Some(left)) = (storage, self.access_queues.leave(queue, ticket)) else {
            return Left::default();
        };
        let released = match left.local {
            true => self
                .access_queues
                .release_count(PendingKey::Storage(storage), left.pid),
            false => None,
        };
        let next = self.next_access_to_wake(storage).map(|t| t.pid);
        Left { next, released }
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
    ) -> Option<(AccessWaitIdx, PendingKey)> {
        let grant = self.grants.get(lease)?;
        let key = grant.pending_key();
        let coverage = grant.coverage.clone();
        let queue = self.access_queues.register_lease(lease, pid);
        self.access_queues
            .register_count(key, &coverage, pid, waiter);
        Some((queue, key))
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

    /// Registers the transaction aged `age` of `pid`, whose transaction-local establishment met
    /// the pending count of `key` (ADR-020 I.5: `RetryWait::Pending`), among the count's waiters,
    /// when the count still holds it back under this write lock: `Some(queue)` to park on, `None`
    /// when it has cleared meanwhile and the retry goes on — any waiting registration of the
    /// process left. An `urgent` one waits only for whom it does not pass
    /// ([`PendingRegistration::holds_back`]): others may begin to wait again and again. May
    /// allocate.
    pub fn register_pending_wait(
        &mut self,
        key: PendingKey,
        pid: Pid,
        age: AttemptId,
        urgent: bool,
    ) -> Option<AccessWaitIdx> {
        if !self.access_queues.count_blocks(key, age, urgent) {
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
                registrations.iter().any(|r| r.holds_back(age, urgent))
                    && self.coverages_overlap(covered, coverage)
            })
            .map(|(key, _, _)| key)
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
            let holding = registrations.iter().filter(|r| r.holds_back(age, urgent));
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
    /// over its storage, any other waiter by the grant whose return it registered for; one that was
    /// woken and has not looked again yet counts as able to go on, and says so if it is not
    /// ([`take_waiters_behind`](Self::take_waiters_behind)). Allocates nothing.
    fn is_held_up(&self, key: PendingKey, pid: Pid) -> bool {
        let local = |g: &Grant| g.is_external_local(pid.0, None);
        let queued = key.storage().and_then(|storage| {
            let ticket = (self.access_queues.waiting_for(storage)).find(|t| t.pid == pid)?;
            Some((storage, ticket))
        });
        match queued {
            Some((storage, ticket)) => self.suspending_waiting(storage, ticket).any(local),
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

    /// Registers the transaction of `pid` waiting at its retry point for the grants that suspend
    /// `op` on `storage` (ADR-019 I.3; [`AccessQueues::register_retry`]); the caller checked under
    /// this same write lock that a live grant suspends the access, so no return can slip between
    /// the check and the registration ("under the lock a return takes to wake"). Answers the
    /// queue the process parks on.
    pub fn register_retry_wait(&mut self, storage: Oop, pid: Pid, op: Access) -> AccessWaitIdx {
        self.access_queues.register_retry(storage, pid, op)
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

    /// The processes queued for `storage`, in their order.
    fn waiting(q: &AccessQueues, storage: Oop) -> Vec<Pid> {
        q.waiting_for(storage).map(|t| t.pid).collect()
    }

    #[test]
    fn a_slot_with_no_generation_left_takes_no_queue() {
        // A stale index names nothing, whatever else has waited since.
        let mut q = AccessQueues::default();
        let (first, ticket) = q.enqueue(storage(1), Pid(10), Access::Write, false);
        q.leave(first, ticket).unwrap();
        q.slots[first.slot as usize].generation = u32::MAX - 1;
        let (last, ticket) = q.enqueue(storage(1), Pid(11), Access::Write, false);
        assert_eq!((last.slot, last.generation), (first.slot, u32::MAX - 1));
        q.leave(last, ticket).unwrap();
        let (next, ticket) = q.enqueue(storage(1), Pid(12), Access::Write, false);
        assert_ne!(next.slot, first.slot);
        assert_eq!(q.ticket(last, ticket), None);
        assert_eq!(q.ticket(next, ticket).map(|t| t.pid), Some(Pid(12)));
    }

    #[test]
    fn waiting_accesses_queue_in_arrival_order_per_storage() {
        // I.2, §4.14.2: tickets in arrival order; one queue per storage.
        let mut q = AccessQueues::default();
        let (a, s) = (storage(1), storage(2));
        let (qa, t1) = q.enqueue(a, Pid(10), Access::Write, false);
        let (qa2, t2) = q.enqueue(a, Pid(11), Access::Read, false);
        let (qs, t3) = q.enqueue(s, Pid(12), Access::Write, false);
        assert_eq!(qa, qa2, "one queue per storage");
        assert_ne!(qa, qs);
        assert!(t1 < t2);
        assert_eq!(t3, 1, "each queue counts its own tickets");
        assert_eq!(waiting(&q, a), [Pid(10), Pid(11)]);
        assert_eq!(waiting(&q, s), [Pid(12)]);
        assert_eq!(waiting(&q, storage(3)), []);
        assert_eq!(q.storage(qa), Some(a));
        assert_eq!(q.ticket_of(qa, Pid(11)).map(|t| t.op), Some(Access::Read));
        assert_eq!((q.queue_count(), q.waiting()), (2, 3));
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
        let (queue, t1) = q.enqueue(a, Pid(10), Access::Write, false);
        let (_, t2) = q.enqueue(a, Pid(11), Access::Write, false);
        let (_, t3) = q.enqueue(a, Pid(12), Access::Write, false);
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
        let (again, t) = q.enqueue(a, Pid(13), Access::Read, false);
        assert_eq!(again.slot, queue.slot);
        assert_ne!(again.generation, queue.generation);
        assert_eq!(t, 1);
        assert_eq!(q.leave(queue, 1), None, "a stale index");
        assert_eq!(waiting(&q, a), [Pid(13)]);
    }

    #[test]
    fn a_held_arrival_is_recorded_per_ticket() {
        let mut q = AccessQueues::default();
        let (queue, t) = q.enqueue(storage(1), Pid(10), Access::Write, false);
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
        let queue = q.register_retry(a, Pid(20), Access::Read);
        assert_eq!(q.register_retry(a, Pid(20), Access::Write), queue);
        assert_eq!(q.retry_waiters(queue), [(Pid(20), Access::Write)]);
        assert_eq!(q.retry_op(queue, Pid(20)), Some(Access::Write));
        let (fifo, ticket) = q.enqueue(a, Pid(10), Access::Read, false);
        assert_eq!(fifo, queue, "one queue per storage");
        q.register_retry(b, Pid(21), Access::Read);
        assert_eq!((q.queue_count(), q.waiting(), q.retrying()), (2, 1, 2));
        let _zone = mt_core::NoAllocZone::enter();
        assert!(q.leave(queue, ticket).is_some());
        assert_eq!(q.queue_count(), 2, "its retry waiter keeps the queue");
        assert!(q.leave_retry(a, Pid(20)));
        assert!(!q.leave_retry(a, Pid(20)), "once");
        assert_eq!(q.queue_count(), 1, "freed when idle");
        assert_eq!(
            q.retry_op(queue, Pid(20)),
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
        assert_eq!(taken_entries(&mut q, a), [(Pid(22), Access::Read)]);
    }

    /// Registers pid 22 reading `storage` and answers what a return takes.
    fn taken_entries(q: &mut AccessQueues, storage: Oop) -> Vec<(Pid, Access)> {
        q.register_retry(storage, Pid(22), Access::Read);
        q.take_retry(storage).entries()
    }

    #[test]
    fn queued_storages_are_roots_of_the_tables() {
        let mut tables = AuthorityTables::new();
        let (a, moved) = (storage(1), storage(9));
        let (c, moved_c) = (storage(3), storage(8));
        tables.enqueue_access(a, Pid(10), Access::Read, false);
        // A queue that only retry waiters hold (I.3) is a root as well.
        tables.register_retry_wait(c, Pid(11), Access::Write);
        mt_heap::Roots::trace(&mut tables, mt_heap::Visit::Copy, &mut |oop| {
            if *oop == a {
                *oop = moved;
            } else if *oop == c {
                *oop = moved_c;
            }
        });
        let next = |storage| tables.next_access_to_wake(storage).map(|t| t.pid);
        assert_eq!(next(moved), Some(Pid(10)));
        assert_eq!(next(a), None);
        assert_eq!(tables.take_retry_waiters(c).len(), 0);
        assert_eq!(
            tables.take_retry_waiters(moved_c).entries(),
            [(Pid(11), Access::Write)]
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
            let (queue, ticket) = t.enqueue_access(storage, Pid(10), Access::Write, local);
            let later = t.access_queues.attempts.draw().expect("ids are left");
            if local {
                assert!(t.set_access_local(queue, ticket, false).is_some());
            }
            assert!(!t.access_queues.count_blocks(key, later, true));
            assert!(t.set_access_local(queue, ticket, true).is_none());
            for urgent in [false, true] {
                assert!(t.access_queues.count_blocks(key, later, urgent));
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
        let (queue, t1) = t.enqueue_access(a, Pid(10), Access::Write, false);
        assert!(
            !t.access_queues().pending_external(a),
            "an ordinary grant's waiter pends nothing"
        );
        let (_, t2) = t.enqueue_access(a, Pid(11), Access::Write, true);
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
        let waiting = t
            .register_pending_wait(key, Pid(20), AttemptId(5), false)
            .expect("an ordinary waiter holds every transaction back");
        assert_eq!(
            t.register_pending_wait(key, Pid(20), AttemptId(5), false),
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
        assert_eq!(q.storage(queue), None);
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
            assert!(q.count_blocks(key, AttemptId(9), urgent));
            assert!(!q.count_blocks(key, AttemptId(3), urgent));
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
