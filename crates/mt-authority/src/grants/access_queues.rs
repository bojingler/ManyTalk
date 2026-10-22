//! The access queues of waiting shared-storage accesses (ADR-019 I.2, slice WS-A9.2; Foundation
//! §4.14.2): one FIFO per `SharedStorage` with waiters, keyed by the storage — whose oop is a
//! root of the authority tables while its queue lives — and named by an [`AccessWaitIdx`], the
//! slot of the queue and the slot's generation. Tickets are issued in arrival order, so "waiting
//! accesses to the same storage proceed in the order in which they began waiting"; an access no
//! grant suspends never queues, so the order is among waiters only.
//!
//! **The lock a return takes to wake.** The queues live in the [`AuthorityTables`], behind their
//! lock: a waiting access checks the grants and enqueues under the write lock, and a return
//! removes the grant and reads the queue's head under it too
//! ([`AuthorityTables::access_queue_head`]), so a return either finds the waiter queued and wakes
//! it — the scheduler remembers a wake that reaches a process still running toward its park —
//! or the waiter finds the grant gone.
//!
//! **The baton.** A ticket leaves its queue only with the `AccessWait` frame of its access:
//! whatever ends a queued access pops the frame, whose drop hook calls
//! [`AuthorityTables::leave_access_queue`] — the access performed, a revalidation that failed for
//! an independent reason, a cancellation delivered at the frame's `Resend`, the process's fatal
//! end — and the leaving head's successor is answered, to be woken. Leaving allocates nothing
//! (the ticket was secured when it queued) and is idempotent: a ticket leaves once, and a stale
//! index names no queue. No queue keeps a ticket whose access has ended, so the waker never needs
//! to skip one: it wakes the head whatever the head is doing, and a head held at a checkpoint or
//! still running re-validates when it next runs (ADR-019 I.2 reads "skips a ticket whose process
//! no longer waits on the queue"; with tickets leaving only with their frames there is none).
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
//! the storage's retry waiters under the same lock, as it reads the FIFO's head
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
//! storage that only transaction-local grants of other attempts exclude — `at:` and `at:put:` as
//! well as the waiting forms, which §4.16.6 makes coordinate transparently — takes a ticket of
//! the storage's FIFO as a waiting form does, marked [`AccessTicket::local`], and keeps the
//! baton rule. While a local ticket is queued the storage is **pending external**
//! ([`AccessQueues::pending_external`], mirrored in the storage's `PENDING_EXTERNAL` bit by
//! [`mark_pending_external`] under the same lock): establishing a transaction-local grant over
//! it then fails inside the establishing attempt as an internal conflict (F.3's fairness), the
//! attempt retries and its retry waits — registered among the storage's
//! [`RetryWaiters::pending`] — until the last local ticket has left, when the leaving access's
//! hook takes and wakes them. The flag outlives the grant the tickets waited for, so a woken
//! waiter performs before any re-grant: no re-grant can slip between a return and the access it
//! released.
//!
//! Every other wait for a transaction-local grant — a bytecode's (`ReExecute`), a primitive's or
//! an establishment's (`Resend`), an attempt's at its retry point — waits for that grant's
//! return in a **lease queue**, keyed by the grant's lease instead of a storage, with no ticket:
//! [`AuthorityTables::register_local_wait`] registers the process under the write lock only while
//! the grant lives, and the grant's return takes the queue's waiters whole under the lock that
//! removes the grant ([`AuthorityTables::take_local_waiters`]) and wakes them after it,
//! allocation-free — no wake is lost. An external execution's registration also sets the grant
//! entry's fairness flag (`Grant::pending_external`, "a flag of the grant entry for regions"),
//! which clears with the entry. The diagnostics read a lease queue's dependency as the grant's
//! holder, the granting attempt's process (I.4: an `#access` edge, diagnostics only, §4.16.7).
//!
//! **The pending count per footprint** (ADR-020 I.5; D35, question 5; slice M6.0 declares it).
//! M6 moves F.3's fairness flags into one count per footprint, keyed by a storage or a region's
//! footprint ([`PendingKey`]): a doomed transaction registers in it with its age, and an ordinary
//! waiter registers too ([`PendingWaiter`]), released by the re-executed access itself once it
//! has its verdict (`mt_process::Process.pending` names the registration). An establishment of a
//! conflicting transaction-local grant by a transaction younger than a registered one, or over a
//! footprint an ordinary waiter's registration holds, retries and waits for the count
//! (`RetryWait::Pending`, keyed by the same [`PendingKey`]); an older transaction ignores a
//! younger one's registration. Slice M6.0 declares the key, the registrations and the count
//! ([`AccessQueues::pending_registrations`]), which nothing fills; WS-A10.1 builds the
//! registration, the release and the waits, and retires the flags above.

use std::collections::VecDeque;

use mt_core::layout::shared_storage_object as so;
use mt_core::{AccessWaitIdx, AttemptId, LeaseIdx, Oop, Pid};
use mt_heap::SharedHeap;
use mt_ledger::WaitList;

use crate::context::Access;
use crate::tables::{AuthorityTables, FootprintId};

/// What a pending count is kept for (ADR-020 I.5): a `SharedStorage` — whose oop is a root of
/// the tables while it is counted — or a footprint of a region. `RetryWait::Pending` and
/// `mt_process::Process.pending` are keyed by it. Declared by slice M6.0.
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

/// One registration in a pending count (ADR-020 I.5): the waiting process and its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PendingRegistration {
    /// The waiting process.
    pub pid: Pid,
    /// Its kind: ordinary, or a transaction with its age.
    pub waiter: PendingWaiter,
}

/// Sets or clears the `PENDING_EXTERNAL` bit of `storage`'s `STATE` word (ADR-019 F.3; layout
/// `shared_storage_object`; ADR-006 "anti-starvation"), with a compare-exchange loop, as every
/// change of `STATE` is made. The caller holds the tables' write lock and changes the storage's
/// pending state in the same step ([`AccessQueues::pending_external`]), so the bit and the queue
/// agree for every accessor; the bit refuses nothing by itself
/// (`crate::shared::state_permits_write`). Allocation-free. (The helper lives beside the queues
/// rather than in `crate::shared`, WS-T2's, until WS-T2.2 has merged.)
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
    /// Whether the access waited for a transaction-local grant of another attempt (ADR-019 F.3):
    /// while such a ticket is queued the storage is pending external, which stops
    /// transaction-local (re-)grants over it. Set when the access queues or waits again for such
    /// a grant, and kept until it leaves.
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
    /// The processes whose attempt's transaction-local grant over the storage was refused while
    /// the storage was pending external (ADR-019 F.3's fairness; slice WS-A9.3): they wait until
    /// the last local ticket has left, not for a return, so a return does not take them
    /// ([`AuthorityTables::take_retry_waiters`] leaves them).
    pub pending: WaitList,
}

impl RetryWaiters {
    /// Whether nobody waits.
    pub fn is_empty(&self) -> bool {
        self.reads.is_empty() && self.writes.is_empty() && self.pending.is_empty()
    }

    /// How many processes wait.
    pub fn len(&self) -> usize {
        self.reads.len() + self.writes.len() + self.pending.len()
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
        let pending = self.pending.remove(pid);
        read || write || pending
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
}

/// What the leaving of a queued access hands its caller to do once the tables' lock is released
/// ([`AuthorityTables::leave_access_queue`]; ADR-019 I.2, F.3).
#[derive(Debug, Default)]
pub struct Left {
    /// The queue's next head, to wake, when the leaving ticket was the head.
    pub next: Option<Pid>,
    /// When the leaving ticket was the storage's last local one (F.3): the storage, whose
    /// `PENDING_EXTERNAL` bit the caller clears while it still holds the lock, and the attempts
    /// that waited at their retry point for that, to wake.
    pub cleared: Option<(Oop, WaitList)>,
}

/// The queue of one storage, or of one transaction-local grant's return.
#[derive(Debug)]
struct AccessQueue {
    /// What the queue serves.
    key: QueueKey,
    /// The next ticket to issue.
    next_ticket: u64,
    /// The queued accesses, head first (a storage's).
    tickets: VecDeque<AccessTicket>,
    /// The transactions waiting at their retry point for the storage's grants (I.3), beside the
    /// FIFO, and those waiting for its pending external state to clear (F.3).
    retrying: RetryWaiters,
    /// The processes waiting for a transaction-local grant's return (a lease queue's, F.3),
    /// taken whole by the return.
    waiters: WaitList,
}

impl AccessQueue {
    /// Whether the queue holds nobody any more, and is freed.
    fn is_idle(&self) -> bool {
        self.tickets.is_empty() && self.retrying.is_empty() && self.waiters.is_empty()
    }

    /// The storage the queue serves, if it serves one.
    fn storage(&self) -> Option<Oop> {
        match self.key {
            QueueKey::Storage(storage) => Some(storage),
            QueueKey::Lease(_) => None,
        }
    }

    /// Whether a ticket waiting for a transaction-local grant is queued (F.3).
    fn has_local(&self) -> bool {
        self.tickets.iter().any(|t| t.local)
    }
}

/// One slot of the queue table.
#[derive(Debug, Default)]
struct QueueSlot {
    /// Advanced each time the slot's queue is freed, so a stale index names nothing.
    generation: u32,
    /// The queue, while one lives in the slot.
    queue: Option<AccessQueue>,
}

/// The FIFO access queues of the storages with waiting accesses (ADR-019 I.2): a slot table
/// whose live queues are found by their storage. Behind the authority tables' lock.
#[derive(Debug, Default)]
pub struct AccessQueues {
    slots: Vec<QueueSlot>,
    /// How many queues live (so a return over an unqueued storage looks no further).
    live: usize,
    /// The pending counts per footprint (ADR-020 I.5): each key with its registrations. Declared
    /// by slice M6.0 and empty; WS-A10.1 fills it.
    pending: Vec<(PendingKey, Vec<PendingRegistration>)>,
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
        let slot = match self.slots.iter().position(|s| s.queue.is_none()) {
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
        });
        self.live += 1;
        slot
    }

    /// Frees the queue of `slot` once it holds no ticket and no retry waiter, advancing the
    /// slot's generation so that its index goes stale. Allocates nothing.
    fn free_if_idle(&mut self, slot: usize) {
        let entry = &mut self.slots[slot];
        if entry.queue.as_ref().is_some_and(AccessQueue::is_idle) {
            entry.queue = None;
            entry.generation = entry.generation.wrapping_add(1);
            self.live -= 1;
        }
    }

    /// Queues a waiting access of `pid` to `storage` behind every earlier one and answers its
    /// queue and ticket: the storage's queue, created in a free slot when it has none. `local`
    /// marks an access that waits for a transaction-local grant (ADR-019 F.3; the storage is
    /// pending external while it is queued). May allocate — the ticket is secured here, so that
    /// leaving never does.
    pub fn enqueue(
        &mut self,
        storage: Oop,
        pid: Pid,
        op: Access,
        local: bool,
    ) -> (AccessWaitIdx, u64) {
        let slot = self.queue_for(storage);
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut().expect("the slot's queue lives");
        let ticket = queue.next_ticket;
        queue.next_ticket += 1;
        queue.tickets.push_back(AccessTicket {
            ticket,
            pid,
            op,
            held: false,
            local,
        });
        (AccessWaitIdx::new(slot as u32, entry.generation), ticket)
    }

    /// Marks the queued `ticket` of `queue` as waiting for a transaction-local grant (ADR-019
    /// F.3): it keeps the mark until it leaves. `false` when the ticket is not queued. Allocates
    /// nothing.
    pub fn set_local(&mut self, queue: AccessWaitIdx, ticket: u64) -> bool {
        match self
            .get_mut(queue)
            .and_then(|q| q.tickets.iter_mut().find(|t| t.ticket == ticket))
        {
            Some(t) => {
                t.local = true;
                true
            }
            None => false,
        }
    }

    /// Whether `storage` is **pending external** (ADR-019 F.3; §4.16.6 "Progress"): an access
    /// to it that waits for a transaction-local grant is queued. One load while no queue lives.
    pub fn pending_external(&self, storage: Oop) -> bool {
        self.slot_of(storage)
            .and_then(|slot| self.slots[slot].queue.as_ref())
            .is_some_and(AccessQueue::has_local)
    }

    /// Registers `pid`, whose attempt's transaction-local grant over `storage` was refused while
    /// the storage was pending external, among the storage's pending waiters (ADR-019 F.3): it
    /// waits at its retry point until the last local ticket has left. Answers the queue the
    /// process parks on; the caller checked under this same write lock that the storage is
    /// pending. May allocate.
    pub fn register_pending(&mut self, storage: Oop, pid: Pid) -> AccessWaitIdx {
        let slot = self.queue_for(storage);
        let entry = &mut self.slots[slot];
        let queue = entry.queue.as_mut().expect("the slot's queue lives");
        if !queue.retrying.pending.as_slice().contains(&pid) {
            queue.retrying.pending.push(pid);
        }
        AccessWaitIdx::new(slot as u32, entry.generation)
    }

    /// The pending waiters of `storage`, taken out to be woken once it is no longer pending
    /// external (ADR-019 F.3): nothing while a local ticket is queued. A queue left idle is freed.
    /// Allocates nothing.
    pub fn take_pending_if_clear(&mut self, storage: Oop) -> WaitList {
        let Some(slot) = self.slot_of(storage) else {
            return WaitList::new();
        };
        let taken = match self.slots[slot].queue.as_mut() {
            Some(q) if !q.has_local() => std::mem::take(&mut q.retrying.pending),
            _ => WaitList::new(),
        };
        self.free_if_idle(slot);
        taken
    }

    /// Whether `pid` waits among the pending waiters of `queue` (diagnostics).
    pub fn is_pending_waiter(&self, queue: AccessWaitIdx, pid: Pid) -> bool {
        self.get(queue)
            .is_some_and(|q| q.retrying.pending.as_slice().contains(&pid))
    }

    /// The pid of the first ticket of `queue` that waits for a transaction-local grant
    /// (diagnostics: what a pending waiter waits behind).
    pub fn first_local(&self, queue: AccessWaitIdx) -> Option<Pid> {
        self.get(queue)
            .and_then(|q| q.tickets.iter().find(|t| t.local))
            .map(|t| t.pid)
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
            QueueKey::Storage(_) => None,
        })
    }

    /// The processes waiting in `queue` for a transaction-local grant's return (diagnostics and
    /// tests).
    pub fn lease_waiters(&self, queue: AccessWaitIdx) -> Vec<Pid> {
        self.get(queue)
            .map(|q| q.waiters.as_slice().to_vec())
            .unwrap_or_default()
    }

    /// How many processes wait for transaction-local grants' returns, over every lease queue.
    pub fn lease_waiting(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.waiters.len())
            .sum()
    }

    /// Removes `ticket` from `queue` — its access ended (the baton, ADR-019 I.2) — and answers
    /// the process to wake: the new head when the leaving ticket was the head, `None` otherwise
    /// or when nothing waits behind it. A queue that holds no ticket and no retry waiter any more
    /// is freed, its slot's generation advanced. Idempotent; allocates nothing.
    pub fn leave(&mut self, queue: AccessWaitIdx, ticket: u64) -> Option<Pid> {
        let index = queue.slot as usize;
        let q = self.get_mut(queue)?;
        let at = q.tickets.iter().position(|t| t.ticket == ticket)?;
        q.tickets.remove(at);
        let next = if at == 0 {
            q.tickets.front().map(|t| t.pid)
        } else {
            None
        };
        self.free_if_idle(index);
        next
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
    /// storage wakes them all), leaving none registered; a queue left idle is freed. The pending
    /// waiters (F.3) stay: they wait for the storage's pending external state to clear, not for
    /// a return. Allocates nothing: the lists move out whole, and the caller wakes and drops
    /// them.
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
                pending: WaitList::new(),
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

    /// The process at the head of `storage`'s queue, if any (a return wakes it, ADR-019 I.2).
    /// Allocates nothing.
    pub fn head_of(&self, storage: Oop) -> Option<Pid> {
        let slot = self.slot_of(storage)?;
        self.slots[slot]
            .queue
            .as_ref()
            .and_then(|q| q.tickets.front())
            .map(|t| t.pid)
    }

    /// The head ticket of `queue`.
    pub fn head(&self, queue: AccessWaitIdx) -> Option<AccessTicket> {
        self.get(queue).and_then(|q| q.tickets.front().copied())
    }

    /// Whether `ticket` heads `queue`: only the head performs (FIFO, §4.14.2).
    pub fn is_head(&self, queue: AccessWaitIdx, ticket: u64) -> bool {
        self.head(queue).is_some_and(|t| t.ticket == ticket)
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

    /// The storage `queue` serves (`None` for a lease queue, ADR-019 F.3).
    pub fn storage(&self, queue: AccessWaitIdx) -> Option<Oop> {
        self.get(queue).and_then(AccessQueue::storage)
    }

    /// The tickets of `queue`, head first.
    pub fn tickets(&self, queue: AccessWaitIdx) -> Vec<AccessTicket> {
        self.get(queue)
            .map(|q| q.tickets.iter().copied().collect())
            .unwrap_or_default()
    }

    /// How many queues live.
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

    /// How many transactions wait at their retry point, over every queue (I.3).
    pub fn retrying(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.retrying.len())
            .sum()
    }

    /// The registrations of the pending count kept for `key` (ADR-020 I.5), oldest first; none
    /// while nobody waits. Slice M6.0: always none (WS-A10.1 registers).
    pub fn pending_registrations(&self, key: PendingKey) -> &[PendingRegistration] {
        self.pending
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(&[], |(_, registrations)| registrations.as_slice())
    }

    /// How many waiters the pending count kept for `key` holds (ADR-020 I.5).
    pub fn pending_count(&self, key: PendingKey) -> usize {
        self.pending_registrations(key).len()
    }

    /// Visits the storages of the live queues and of the pending counts (roots of the tables); a
    /// lease queue and a footprint's count hold none.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for queue in self.slots.iter_mut().filter_map(|s| s.queue.as_mut()) {
            if let QueueKey::Storage(storage) = &mut queue.key {
                visitor(storage);
            }
        }
        for (key, _) in &mut self.pending {
            key.trace(visitor);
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
    /// F.3: the access waits for a transaction-local grant) makes the storage pending external;
    /// the caller then sets its `PENDING_EXTERNAL` bit under this lock ([`mark_pending_external`]).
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
    /// the process to wake — the next head — is answered, with the storage's pending waiters
    /// when the leaving ticket was its last local one (ADR-019 F.3: the storage is no longer
    /// pending external; the caller clears its `PENDING_EXTERNAL` bit under this lock and wakes
    /// them after it). Allocates nothing.
    pub fn leave_access_queue(&mut self, queue: AccessWaitIdx, ticket: u64) -> Left {
        let storage = self.access_queues.storage(queue);
        let was_pending = storage.is_some_and(|s| self.access_queues.pending_external(s));
        let next = self.access_queues.leave(queue, ticket);
        let cleared = match storage {
            Some(storage) if was_pending && !self.access_queues.pending_external(storage) => {
                Some((storage, self.access_queues.take_pending_if_clear(storage)))
            }
            _ => None,
        };
        Left { next, cleared }
    }

    /// Registers the process `pid` waiting for the return of the transaction-local grant `lease`
    /// (ADR-019 F.3; [`AccessQueues::register_lease`]) under the write lock that the return takes
    /// to remove the grant and take the waiters, so no wake is lost; `None` when the grant does
    /// not live any more, and the caller executes its operation again at once. An `external`
    /// waiter — an ordinary execution, not an attempt at its retry point — sets the grant entry's
    /// fairness flag (`Grant::pending_external`). May allocate.
    pub fn register_local_wait(
        &mut self,
        lease: LeaseIdx,
        pid: Pid,
        external: bool,
    ) -> Option<AccessWaitIdx> {
        let grant = self.grants.get_mut(lease)?;
        if external {
            grant.pending_external = true;
        }
        Some(self.access_queues.register_lease(lease, pid))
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

    /// Registers the transaction of `pid`, whose transaction-local grant over `storage` was
    /// refused while the storage was pending external (ADR-019 F.3), among its pending waiters,
    /// when it still is under this write lock: `Some(queue)` to park on, `None` when the flag has
    /// cleared meanwhile and the retry goes on. May allocate.
    pub fn register_pending_wait(&mut self, storage: Oop, pid: Pid) -> Option<AccessWaitIdx> {
        if !self.access_queues.pending_external(storage) {
            return None;
        }
        Some(self.access_queues.register_pending(storage, pid))
    }

    /// The head of `storage`'s queue, which a return of a grant over the storage wakes, read
    /// under the lock that removes the grant (ADR-019 I.2; ADR-018 B.6 as amended). One load
    /// while no queue lives; allocates nothing.
    pub fn access_queue_head(&self, storage: Oop) -> Option<Pid> {
        self.access_queues.head_of(storage)
    }

    /// Records the hold of a ticket's `#awaitParked` arrival ([`AccessQueues::set_held`]).
    pub fn set_access_held(&mut self, queue: AccessWaitIdx, ticket: u64, held: bool) -> bool {
        self.access_queues.set_held(queue, ticket, held)
    }

    /// Marks a queued ticket as waiting for a transaction-local grant (ADR-019 F.3;
    /// [`AccessQueues::set_local`]); the caller then sets the storage's `PENDING_EXTERNAL` bit
    /// under this lock.
    pub fn set_access_local(&mut self, queue: AccessWaitIdx, ticket: u64) -> bool {
        self.access_queues.set_local(queue, ticket)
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

    #[test]
    fn waiting_accesses_queue_in_arrival_order_per_storage() {
        // I.2, §4.14.2: tickets in arrival order; one queue per storage; the head performs.
        let mut q = AccessQueues::default();
        let (a, s) = (storage(1), storage(2));
        let (qa, t1) = q.enqueue(a, Pid(10), Access::Write, false);
        let (qa2, t2) = q.enqueue(a, Pid(11), Access::Read, false);
        let (qs, t3) = q.enqueue(s, Pid(12), Access::Write, false);
        assert_eq!(qa, qa2, "one queue per storage");
        assert_ne!(qa, qs);
        assert!(t1 < t2);
        assert_eq!(t3, 1, "each queue counts its own tickets");
        assert!(q.is_head(qa, t1) && !q.is_head(qa, t2));
        assert_eq!(q.head_of(a), Some(Pid(10)));
        assert_eq!(q.head_of(s), Some(Pid(12)));
        assert_eq!(q.head_of(storage(3)), None);
        assert_eq!(q.storage(qa), Some(a));
        assert_eq!(q.ticket_of(qa, Pid(11)).map(|t| t.op), Some(Access::Read));
        assert_eq!((q.queue_count(), q.waiting()), (2, 3));
    }

    #[test]
    fn the_baton_passes_on_every_exit_allocation_free() {
        // I.2's baton: whatever ends a queued access removes its ticket; the head's leaving
        // answers the next head (to wake), anyone else's nothing; leaving twice changes
        // nothing; the last ticket frees the queue and a stale index names nothing. Under the
        // allocation guard (§27.6.8: a cancellation's unwind and a fatal end's settlement run
        // the hook).
        let mut q = AccessQueues::default();
        let a = storage(1);
        let (queue, t1) = q.enqueue(a, Pid(10), Access::Write, false);
        let (_, t2) = q.enqueue(a, Pid(11), Access::Write, false);
        let (_, t3) = q.enqueue(a, Pid(12), Access::Write, false);
        let _zone = mt_core::NoAllocZone::enter();
        // A cancelled waiter behind the head: no wake, the order of the others kept.
        assert_eq!(q.leave(queue, t2), None);
        assert_eq!(q.leave(queue, t2), None, "once");
        assert!(q.is_head(queue, t1));
        // The head performs (or fails its revalidation, or ends fatally): the next one is woken.
        assert_eq!(q.leave(queue, t1), Some(Pid(12)));
        assert!(q.is_head(queue, t3));
        // The last one leaves: the queue is freed, its index stale.
        assert_eq!(q.leave(queue, t3), None);
        assert_eq!(q.queue_count(), 0);
        assert_eq!(q.head(queue), None);
        assert!(!q.set_held(queue, t3, true));
        drop(_zone);
        // The slot is reused under its next generation; the old index names nothing there.
        let (again, t) = q.enqueue(a, Pid(13), Access::Read, false);
        assert_eq!(again.slot, queue.slot);
        assert_ne!(again.generation, queue.generation);
        assert_eq!(t, 1);
        assert_eq!(q.leave(queue, 1), None, "a stale index");
        assert!(q.is_head(again, 1));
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
        assert_eq!(q.leave(queue, ticket), None);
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
        mt_heap::Roots::trace(&mut tables, &mut |oop| {
            if *oop == a {
                *oop = moved;
            } else if *oop == c {
                *oop = moved_c;
            }
        });
        assert_eq!(tables.access_queue_head(moved), Some(Pid(10)));
        assert_eq!(tables.access_queue_head(a), None);
        assert_eq!(tables.take_retry_waiters(c).len(), 0);
        assert_eq!(
            tables.take_retry_waiters(moved_c).entries(),
            [(Pid(11), Access::Write)]
        );
    }

    #[test]
    fn local_tickets_keep_a_storage_pending_until_the_last_one_leaves() {
        // ADR-019 F.3 (WS-A9.3; §4.16.6 "Progress"): a ticket that waits for a transaction-local
        // grant makes its storage pending external, and keeps it so until it leaves — whatever
        // else happens meanwhile —; an attempt registered to wait for the flag is kept beside the
        // FIFO, not taken by a return (`take_retry`), and handed over once the last local ticket
        // has left. Leaving and taking allocate nothing; the queue is freed when idle.
        let mut q = AccessQueues::default();
        let a = storage(1);
        let (queue, t1) = q.enqueue(a, Pid(10), Access::Write, false);
        assert!(
            !q.pending_external(a),
            "an ordinary grant's waiter pends nothing"
        );
        let (_, t2) = q.enqueue(a, Pid(11), Access::Write, true);
        assert!(q.pending_external(a));
        assert!(
            q.set_local(queue, t1),
            "the first waits for a local grant too now"
        );
        assert_eq!(q.register_pending(a, Pid(20)), queue);
        assert_eq!(q.register_pending(a, Pid(20)), queue, "once");
        assert!(q.is_pending_waiter(queue, Pid(20)));
        assert_eq!(q.first_local(queue), Some(Pid(10)));
        let _zone = mt_core::NoAllocZone::enter();
        assert!(
            q.take_retry(a).is_empty(),
            "a return takes no pending waiter"
        );
        assert!(q.take_pending_if_clear(a).is_empty(), "still pending");
        assert_eq!(q.leave(queue, t1), Some(Pid(11)), "the baton passes");
        assert!(q.pending_external(a));
        assert_eq!(q.leave(queue, t2), None);
        assert!(!q.pending_external(a));
        let taken = q.take_pending_if_clear(a);
        assert_eq!(taken.as_slice(), [Pid(20)]);
        drop(taken);
        drop(_zone);
        assert_eq!(q.queue_count(), 0, "freed once idle");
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
    fn the_pending_external_bit_is_set_and_cleared_alone() {
        // ADR-019 F.3; layout `shared_storage_object`: `mark_pending_external` sets and clears the
        // storage's `PENDING_EXTERNAL` bit and nothing else of `STATE`, which records no grant for
        // it and refuses no write (ADR-006's anti-starvation bit).
        use mt_core::{ClassIndex, Format, Tag, WorkerId};
        use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let request = AllocRequest::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            so::slot_count(2),
        )
        .with_tag(Tag::RUNTIME);
        let s = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
        crate::shared::initialise(&heap, s, 2, Oop::small_integer(0).unwrap(), Oop::NULL);
        crate::shared::grant_read_only(&heap, s);
        mark_pending_external(&heap, s, true);
        assert_eq!(
            crate::shared::state(&heap, s),
            Some(so::PENDING_EXTERNAL | 1)
        );
        crate::shared::return_read_only(&heap, s);
        assert_eq!(crate::shared::state(&heap, s), Some(so::PENDING_EXTERNAL));
        assert!(!crate::shared::has_grants(&heap, s), "no grant");
        assert_eq!(crate::shared::state_permits_write(&heap, s), Ok(()));
        mark_pending_external(&heap, s, true);
        assert_eq!(
            crate::shared::state(&heap, s),
            Some(so::PENDING_EXTERNAL),
            "idempotent"
        );
        mark_pending_external(&heap, s, false);
        assert_eq!(crate::shared::state(&heap, s), Some(0));
    }
}
