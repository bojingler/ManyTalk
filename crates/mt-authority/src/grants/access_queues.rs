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

use std::collections::VecDeque;

use mt_core::{AccessWaitIdx, Oop, Pid};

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

/// The queue of one storage.
#[derive(Debug)]
struct AccessQueue {
    /// The storage object (a root of the tables).
    storage: Oop,
    /// The next ticket to issue.
    next_ticket: u64,
    /// The queued accesses, head first.
    tickets: VecDeque<AccessTicket>,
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

    /// Queues a waiting access of `pid` to `storage` behind every earlier one and answers its
    /// queue and ticket: the storage's queue, created in a free slot when it has none. May
    /// allocate — the ticket is secured here, so that leaving never does.
    pub fn enqueue(&mut self, storage: Oop, pid: Pid, op: Access) -> (AccessWaitIdx, u64) {
        let slot = match self.slot_of(storage) {
            Some(slot) => slot,
            None => {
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
                });
                self.live += 1;
                slot
            }
        };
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
    /// or when nothing waits behind it. A queue whose last ticket left is freed, its slot's
    /// generation advanced. Idempotent; allocates nothing.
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
        if q.tickets.is_empty() {
            let slot = &mut self.slots[index];
            slot.queue = None;
            slot.generation = slot.generation.wrapping_add(1);
            self.live -= 1;
        }
        next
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

    /// How many accesses wait, over every queue.
    pub fn waiting(&self) -> usize {
        self.slots
            .iter()
            .filter_map(|s| s.queue.as_ref())
            .map(|q| q.tickets.len())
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
    fn queued_storages_are_roots_of_the_tables() {
        let mut tables = AuthorityTables::new();
        let (a, moved) = (storage(1), storage(9));
        tables.enqueue_access(a, Pid(10), Access::Read);
        mt_heap::Roots::trace(&mut tables, &mut |oop| {
            if *oop == a {
                *oop = moved;
            }
        });
        assert_eq!(tables.access_queue_head(moved), Some(Pid(10)));
        assert_eq!(tables.access_queue_head(a), None);
    }
}
