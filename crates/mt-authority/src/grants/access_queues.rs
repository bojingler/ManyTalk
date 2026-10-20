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

use std::collections::VecDeque;

use mt_core::{AccessWaitIdx, Oop, Pid};
use mt_ledger::WaitList;

use crate::context::Access;
use crate::tables::AuthorityTables;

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

/// The queue of one storage.
#[derive(Debug)]
struct AccessQueue {
    /// The storage object (a root of the tables).
    storage: Oop,
    /// The next ticket to issue.
    next_ticket: u64,
    /// The queued accesses, head first.
    tickets: VecDeque<AccessTicket>,
    /// The transactions waiting at their retry point for the storage's grants (I.3), beside the
    /// FIFO.
    retrying: RetryWaiters,
}

impl AccessQueue {
    /// Whether the queue holds nobody any more, and is freed.
    fn is_idle(&self) -> bool {
        self.tickets.is_empty() && self.retrying.is_empty()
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
}

impl AccessQueues {
    /// The slot of the live queue of `storage`, if one lives.
    fn slot_of(&self, storage: Oop) -> Option<usize> {
        if self.live == 0 {
            return None;
        }
        self.slots
            .iter()
            .position(|s| s.queue.as_ref().is_some_and(|q| q.storage == storage))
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
        if let Some(slot) = self.slot_of(storage) {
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
            storage,
            next_ticket: 1,
            tickets: VecDeque::new(),
            retrying: RetryWaiters::default(),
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
    /// queue and ticket: the storage's queue, created in a free slot when it has none. May
    /// allocate — the ticket is secured here, so that leaving never does.
    pub fn enqueue(&mut self, storage: Oop, pid: Pid, op: Access) -> (AccessWaitIdx, u64) {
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
        });
        (AccessWaitIdx::new(slot as u32, entry.generation), ticket)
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
    /// storage wakes them all), leaving none registered; a queue left idle is freed. Allocates
    /// nothing: the lists move out whole, and the caller wakes and drops them.
    pub fn take_retry(&mut self, storage: Oop) -> RetryWaiters {
        let Some(slot) = self.slot_of(storage) else {
            return RetryWaiters::default();
        };
        let taken = self.slots[slot]
            .queue
            .as_mut()
            .map(|q| std::mem::take(&mut q.retrying))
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

    /// The storage `queue` serves.
    pub fn storage(&self, queue: AccessWaitIdx) -> Option<Oop> {
        self.get(queue).map(|q| q.storage)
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

    /// Visits the storages of the live queues (roots of the tables).
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for queue in self.slots.iter_mut().filter_map(|s| s.queue.as_mut()) {
            visitor(&mut queue.storage);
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
    /// the queueing (I.2: "under the lock a return takes to wake").
    pub fn enqueue_access(&mut self, storage: Oop, pid: Pid, op: Access) -> (AccessWaitIdx, u64) {
        self.access_queues.enqueue(storage, pid, op)
    }

    /// The baton of a queued access that ends ([`AccessQueues::leave`]): its ticket leaves, and
    /// the process to wake — the next head — is answered. Allocates nothing.
    pub fn leave_access_queue(&mut self, queue: AccessWaitIdx, ticket: u64) -> Option<Pid> {
        self.access_queues.leave(queue, ticket)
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
        let (qa, t1) = q.enqueue(a, Pid(10), Access::Write);
        let (qa2, t2) = q.enqueue(a, Pid(11), Access::Read);
        let (qs, t3) = q.enqueue(s, Pid(12), Access::Write);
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
        let (queue, t1) = q.enqueue(a, Pid(10), Access::Write);
        let (_, t2) = q.enqueue(a, Pid(11), Access::Write);
        let (_, t3) = q.enqueue(a, Pid(12), Access::Write);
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
        let (again, t) = q.enqueue(a, Pid(13), Access::Read);
        assert_eq!(again.slot, queue.slot);
        assert_ne!(again.generation, queue.generation);
        assert_eq!(t, 1);
        assert_eq!(q.leave(queue, 1), None, "a stale index");
        assert!(q.is_head(again, 1));
    }

    #[test]
    fn a_held_arrival_is_recorded_per_ticket() {
        let mut q = AccessQueues::default();
        let (queue, t) = q.enqueue(storage(1), Pid(10), Access::Write);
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
        let (fifo, ticket) = q.enqueue(a, Pid(10), Access::Read);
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
        tables.enqueue_access(a, Pid(10), Access::Read);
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
}
