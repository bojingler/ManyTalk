//! Tests of the waiting order of each slot (Foundation §4.14.2, "Waiting order"; ADR-019 I.2 and
//! its amendments on the turn): the turns that a return gives, what a denied allocation leaves,
//! what a return and a leaving ticket ask the grants, and random runs against a simple model.

use mt_core::{AccessWaitIdx, AttemptId, LeaseIdx, NoAllocZone, Oop, Pid};
use mt_ledger::{GrantClass, LeaseKind};

use super::{
    Coverage, Delegation, GrantRequest, JUDGED, PendingKey, PendingRegrant, PendingWaiter,
    SharedCell, SharedVerdict, Turns,
};
use crate::context::{Access, AuthorityContext};
use crate::shared::CellRange;
use crate::tables::{AuthorityTables, Domain, FootprintId, SubdivisionId};

/// A storage that process 1 manages, with the tables of its session.
struct Cells {
    t: AuthorityTables,
    storage: Oop,
    /// Process 1's context, from which the others' are made.
    manager: AuthorityContext,
    /// The number of the next lease.
    leases: u32,
}

impl Cells {
    fn new() -> Cells {
        let mut t = AuthorityTables::new();
        let region = t.create_region(Domain::Process(1));
        let root = SubdivisionId(t.root_tag(region).0);
        Cells {
            t,
            storage: Oop::small_integer(700).unwrap(),
            manager: AuthorityContext::new(1, region, root),
            leases: 0,
        }
    }

    /// The context of `pid`, with the leases over the storage that it holds.
    fn context(&self, pid: u64) -> AuthorityContext {
        let mut ctx = self.manager.clone();
        ctx.pid = pid;
        ctx.leases = self.t.grants_held_by(pid).map(|g| g.lease).collect();
        ctx
    }

    /// The whole storage lent to `to` by `from`, within the transaction aged `age` if one is given;
    /// `None` when the tables refuse it.
    fn lend(&mut self, from: u64, kind: LeaseKind, age: Option<u64>, to: u64) -> Option<LeaseIdx> {
        self.lend_cells(from, kind, age, to, CellRange::EVERY)
    }

    /// [`lend`](Self::lend) of `cells` alone.
    fn lend_cells(
        &mut self,
        from: u64,
        kind: LeaseKind,
        age: Option<u64>,
        to: u64,
        cells: CellRange,
    ) -> Option<LeaseIdx> {
        let footprint = self.t.shared_storage_footprint(0x77, Domain::Process(1));
        let mut requests = vec![GrantRequest {
            kind,
            class: age.map_or(GrantClass::Ordinary, |age| {
                GrantClass::TransactionLocal(AttemptId(age))
            }),
            delegation: Delegation::Partition,
            footprint,
            region: None,
            coverage: Coverage::cells_in_test(self.storage, cells),
            holder: Pid(to),
            parent: None,
            manager: from == 1,
        }];
        let lease = LeaseIdx::new(self.leases, 0);
        self.t.reserve_grants(&requests);
        let issuer = self.context(from);
        self.t
            .install_grants(&issuer, &mut requests, &[lease])
            .ok()?;
        self.leases += 1;
        Some(lease)
    }

    /// Queues a write of `pid` to `slot`, which waits for an ordinary grant.
    fn write(&mut self, slot: u32, pid: u64) -> (AccessWaitIdx, u64) {
        self.t
            .enqueue_access(
                SharedCell::in_test(self.storage, slot),
                Pid(pid),
                Access::Write,
                false,
            )
            .expect("room")
    }

    /// The return of `lease`: whom it wakes, without an allocation, in batches of [`Turns::ROOM`].
    fn give_back(&mut self, lease: LeaseIdx) -> Vec<Pid> {
        let mut woken = Vec::with_capacity(4096);
        let _zone = NoAllocZone::enter();
        assert!(self.t.remove_grant(lease).is_some());
        let mut turns = Some(self.t.turns(&Coverage::storage_in_test(self.storage)));
        while let Some(batch) = turns {
            woken.extend_from_slice(batch.as_slice());
            turns = self.t.further_turns(&batch);
        }
        woken
    }

    /// `pid`'s ticket leaves, without an allocation: whom that wakes.
    fn leave(&mut self, (queue, ticket): (AccessWaitIdx, u64)) -> Option<u64> {
        let _zone = NoAllocZone::enter();
        self.t
            .leave_access_queue(queue, ticket)
            .next
            .map(|pid| pid.0)
    }

    /// How many queued accesses `ask` has the tables judge.
    fn judged<T>(&mut self, ask: impl FnOnce(&mut Cells) -> T) -> (usize, T) {
        JUDGED.set(0);
        let answer = ask(self);
        (JUDGED.get(), answer)
    }
}

fn pids(range: std::ops::Range<u64>) -> Vec<Pid> {
    range.map(Pid).collect()
}

#[test]
fn a_return_wakes_the_first_of_each_slot_once_and_a_leaving_access_the_next_of_its_own() {
    // §4.14.2, "Waiting order": "accesses to different slots are not ordered against each other."
    // Two writes wait for each of 100 slots, the slots in an order of their own; 7, to which the
    // storage is lent, waits for slot 3 for what it lent on to 8. The return of the inner grant
    // wakes 7 alone, that of the outer one the first of every slot, more than one batch.
    let mut c = Cells::new();
    let outer = c.lend(1, LeaseKind::Exclusive, None, 7).unwrap();
    let inner = c.lend(7, LeaseKind::Exclusive, None, 8).unwrap();
    let slots = 100;
    const { assert!(100 > 3 * Turns::ROOM) };
    let mut tickets = vec![[(AccessWaitIdx::new(0, 0), 0); 2]; slots as usize];
    for round in 0..2u32 {
        for k in 0..slots {
            let slot = k * 37 % slots;
            let pid = 1000 * (u64::from(round) + 1) + u64::from(slot);
            tickets[slot as usize][round as usize] = c.write(slot, pid);
        }
    }
    let holders = c.write(3, 7);
    assert_eq!(c.give_back(inner), [Pid(7)], "behind two that wait on");
    assert_eq!(c.leave(holders), None);
    assert_eq!(c.give_back(outer), pids(1000..1100), "each once");
    for slot in (0..slots).rev() {
        let [first, second] = tickets[slot as usize];
        assert!(!c.t.waits_its_turn(first.0, first.1));
        assert!(c.t.waits_its_turn(second.0, second.1), "behind the first");
        assert_eq!(
            c.leave(first),
            Some(2000 + u64::from(slot)),
            "within the slot"
        );
        assert!(!c.t.waits_its_turn(second.0, second.1));
        assert_eq!(c.leave(second), None, "nothing for another slot");
    }
    assert_eq!(c.t.access_queues().queue_count(), 0);
}

#[test]
fn a_queue_that_was_freed_between_two_batches_has_nobody_left_to_wake() {
    // Between two batches the lock is free: whoever waited for the other slots may leave, and the
    // storage's next queue may take the entry. An access queued there has judged itself without the
    // grant that returned.
    let mut c = Cells::new();
    let lease = c.lend(1, LeaseKind::ReadOnly, None, 7).unwrap();
    let count = Turns::ROOM as u32 + 1;
    let tickets: Vec<_> = (0..count)
        .map(|slot| c.write(slot, 100 + u64::from(slot)))
        .collect();
    c.t.remove_grant(lease).unwrap();
    let batch = c.t.turns(&Coverage::storage_in_test(c.storage));
    assert_eq!(batch.as_slice(), pids(100..100 + u64::from(count) - 1));
    let rest = c.t.further_turns(&batch).expect("one slot is left");
    assert_eq!(rest.as_slice(), [Pid(99 + u64::from(count))]);
    assert!(c.t.further_turns(&rest).is_none());
    for ticket in tickets {
        c.leave(ticket);
    }
    c.lend(1, LeaseKind::ReadOnly, None, 7).unwrap();
    let (queue, _) = c.write(count, 200);
    assert_eq!(queue.slot, 0, "the entry again");
    let rest = c.t.further_turns(&batch).expect("asked for as before");
    assert!(rest.as_slice().is_empty());
}

#[cfg(debug_assertions)]
#[test]
fn a_denied_allocation_leaves_nothing_of_an_access_that_would_queue() {
    // §27.6.2: what cannot be recorded is refused before any effect. Every allocation that queues
    // an access is denied in turn, for a storage without a queue and for one with others waiting,
    // and for both kinds of waits; then the access queues, and leaves without allocating.
    for (others, local) in [(0, false), (0, true), (3, false), (3, true)] {
        let mut c = Cells::new();
        let storage = c.storage;
        for pid in 0..others {
            c.write(pid as u32, 20 + pid);
        }
        let seen = |c: &Cells| {
            let queues = c.t.access_queues();
            (
                queues.queue_count(),
                queues.waiting(),
                queues.registered(),
                queues.pending_external(storage),
            )
        };
        let before = seen(&c);
        assert_eq!(before, (usize::from(others > 0), others as usize, 0, false));
        let mut denied = 0;
        let (queue, ticket) = loop {
            super::deny_access_room(Some(denied));
            let queued = c.t.enqueue_access(
                SharedCell::in_test(storage, 1),
                Pid(30),
                Access::Write,
                local,
            );
            super::deny_access_room(None);
            if let Some(queued) = queued {
                break queued;
            }
            assert_eq!(seen(&c), before, "allocation {denied}");
            assert!(denied < 10);
            denied += 1;
        };
        assert_eq!(denied, if local { 4 } else { 3 }, "each was denied once");
        assert_eq!(c.t.access_queues().waiting(), others as usize + 1);
        assert_eq!(c.t.access_queues().pending_external(storage), local);
        if local {
            let registered = c.t.access_queues();
            let registered = registered.pending_registrations(PendingKey::Storage(storage));
            assert_eq!(registered[0].slot, Some(1));
        }
        {
            let _zone = NoAllocZone::enter();
            c.t.leave_access_queue(queue, ticket);
        }
        assert_eq!(seen(&c), before);
    }
}

#[test]
fn a_return_judges_each_waiting_access_at_most_once_and_a_leaving_one_those_of_its_slot() {
    // What a return costs is what it asks: the grants over the storage once for each access that it
    // judges. The order of the whole storage asked as much for one slot, and for many slots up to
    // all the accesses to the others at every leaving.
    let (many, slots) = (240u64, 40u32);
    // One slot: every one is judged while all of them wait on, the first alone once all are
    // admitted.
    let mut c = Cells::new();
    let outer = c.lend(1, LeaseKind::Exclusive, None, 7).unwrap();
    let inner = c.lend(7, LeaseKind::Exclusive, None, 8).unwrap();
    let tickets: Vec<_> = (0..many).map(|k| c.write(0, 100 + k)).collect();
    assert_eq!(c.judged(|c| c.give_back(inner)), (many as usize, vec![]));
    assert_eq!(c.judged(|c| c.give_back(outer)), (1, vec![Pid(100)]));
    for (k, &ticket) in tickets.iter().enumerate() {
        let next = (k + 1 < tickets.len()).then_some(101 + k as u64);
        let steps = usize::from(next.is_some());
        assert_eq!(c.judged(|c| c.leave(ticket)), (steps, next));
    }
    // As many accesses to 40 slots, 6 to each: the return that ends no wait judges each once, the
    // one that ends all of them one for each slot. An access that leaves while the others wait on
    // judges the 5 to its slot, and not the 234 to the others.
    let mut c = Cells::new();
    let outer = c.lend(1, LeaseKind::Exclusive, None, 7).unwrap();
    let inner = c.lend(7, LeaseKind::Exclusive, None, 8).unwrap();
    let tickets: Vec<_> = (0..many)
        .map(|k| c.write(k as u32 % slots, 100 + k))
        .collect();
    assert_eq!(c.judged(|c| c.give_back(inner)), (many as usize, vec![]));
    assert_eq!(c.judged(|c| c.leave(tickets[0])), (5, None));
    let (steps, woken) = c.judged(|c| c.give_back(outer));
    assert_eq!((steps, woken.len()), (slots as usize, slots as usize));
}

/// Numbers drawn from a seed (SplitMix64).
pub(super) struct Draw(pub(super) u64);

impl Draw {
    pub(super) fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// What the model knows of a waiting process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Parked, and not woken since it last looked.
    Asleep,
    /// Woken: it will look again, or be cancelled first.
    Woken,
    /// It looked and found its turn; it goes on to its access, which something may delay.
    Performing,
}

/// One waiting access of the model.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    pid: u64,
    slot: u32,
    op: Access,
    /// Whether it waits for a transaction-local grant.
    local: bool,
    state: State,
    place: (AccessWaitIdx, u64),
}

/// A return that has woken the first accesses it found and has released the lock.
struct Returning {
    /// What it has woken last.
    turns: Turns,
    /// The first slot that it has not come to, and where the slots of its grant end.
    rest: u32,
    end: u32,
    /// [`Model::emptied`] when it released the lock.
    emptied: usize,
}

/// The model: the waiting accesses in the order in which they began, whatever their slots, beside
/// the tables that it checks.
struct Model {
    c: Cells,
    waiting: Vec<Waiting>,
    /// The live grants with the holder that lent each and the one it was lent to.
    grants: Vec<(LeaseIdx, u64, u64)>,
    /// The returns that have accesses left to wake.
    returning: Vec<Returning>,
    /// How often the last waiting access has left.
    emptied: usize,
}

impl Model {
    fn verdict(&self, w: &Waiting) -> SharedVerdict {
        let ctx = self.c.context(w.pid);
        self.c
            .t
            .shared_verdict(&ctx, SharedCell::in_test(self.c.storage, w.slot), w.op)
            .verdict
    }

    /// Whether the wait of `w` has ended: no grant of the kind it waits for suspends it.
    fn ended(&self, w: &Waiting) -> bool {
        let ctx = self.c.context(w.pid);
        let cell = SharedCell::in_test(self.c.storage, w.slot);
        let suspending = self.c.t.suspending_grants(&ctx, cell, w.op);
        !(suspending.iter()).any(|g| (g.class != GrantClass::Ordinary) == w.local)
    }

    /// The first access to `slot` that `asked` holds for.
    fn first(&self, slot: u32, asked: impl Fn(&Self, &Waiting) -> bool) -> Option<&Waiting> {
        self.waiting
            .iter()
            .find(|w| w.slot == slot && asked(self, w))
    }

    fn wake(&mut self, pid: u64) {
        let w = self.waiting.iter_mut().find(|w| w.pid == pid);
        let w = w.expect("only a queued access is woken");
        if w.state == State::Asleep {
            w.state = State::Woken;
        }
    }

    /// The access at `at` leaves, and gives its turn to the next one of its slot.
    fn leave(&mut self, at: usize) {
        let left = self.waiting.remove(at);
        self.emptied += usize::from(self.waiting.is_empty());
        let next = self.c.leave(left.place);
        assert_eq!(next, self.first(left.slot, Self::ended).map(|w| w.pid));
        next.into_iter().for_each(|pid| self.wake(pid));
    }

    /// A process begins an access: it proceeds at once, or waits for the grants that suspend it.
    fn begin(&mut self, pid: u64, slot: u32, op: Access) {
        let mut w = Waiting {
            pid,
            slot,
            op,
            local: false,
            state: State::Asleep,
            place: (AccessWaitIdx::new(0, 0), 0),
        };
        w.local = match self.verdict(&w) {
            SharedVerdict::Admitted => return,
            SharedVerdict::Suspended => false,
            SharedVerdict::Coordinate(_) => true,
            SharedVerdict::Family(_) => unreachable!("no transaction of its own"),
        };
        let storage = self.c.storage;
        w.place = (self.c.t)
            .enqueue_access(SharedCell::in_test(storage, slot), Pid(pid), op, w.local)
            .expect("room");
        self.waiting.push(w);
    }

    /// The access at `at`, which was woken, looks again, as the primitive does under the tables'
    /// lock.
    fn look(&mut self, at: usize) {
        let w = self.waiting[at];
        let (queue, ticket) = w.place;
        let verdict = self.verdict(&w);
        if verdict == SharedVerdict::Admitted {
            let admitted = |m: &Self, w: &Waiting| m.verdict(w) == SharedVerdict::Admitted;
            let behind = self.first(w.slot, admitted).map(|first| first.pid) != Some(w.pid);
            assert_eq!(self.c.t.waits_its_turn(queue, ticket), behind);
            self.waiting[at].state = if behind {
                State::Asleep
            } else {
                State::Performing
            };
            return;
        }
        let local = matches!(verdict, SharedVerdict::Coordinate(_));
        self.waiting[at].local = local;
        self.waiting[at].state = State::Asleep;
        self.c.t.set_access_local(queue, ticket, local);
        let next = self
            .c
            .t
            .next_access_to_wake(SharedCell::in_test(self.c.storage, w.slot));
        let expected = self.first(w.slot, Self::ended).map(|w| w.pid);
        assert_eq!(next.map(|t| t.pid.0), expected);
        expected.into_iter().for_each(|pid| self.wake(pid));
    }

    /// The return of the grant at `at`, which nothing was lent on from.
    fn give_back(&mut self, at: usize) {
        let (lease, ..) = self.grants.remove(at);
        let (turns, grant) = {
            let _zone = NoAllocZone::enter();
            let grant = self.c.t.remove_grant(lease).expect("it lives");
            (self.c.t.turns(&grant.coverage), grant)
        };
        let Coverage::SharedCells { cells, .. } = grant.coverage else {
            unreachable!("only cells are lent here");
        };
        self.wakes(turns, cells.first, cells.first.saturating_add(cells.len));
    }

    /// The return at `at` goes on, under a new lock.
    fn go_on(&mut self, at: usize) {
        let returning = self.returning.remove(at);
        let turns = {
            let _zone = NoAllocZone::enter();
            self.c.t.further_turns(&returning.turns)
        };
        let turns = turns.expect("it has slots left");
        // Nobody whom it has not woken has waited all the time.
        if returning.emptied < self.emptied {
            assert!(turns.as_slice().is_empty());
            assert!(self.c.t.further_turns(&turns).is_none());
        } else {
            self.wakes(turns, returning.rest, returning.end);
        }
    }

    /// The return of a grant over the slots up to `end` has found `turns` from the slot `from` on, and
    /// wakes them: the first access whose wait has ended for each of these slots, once, as many as there
    /// is room for.
    fn wakes(&mut self, turns: Turns, from: u32, end: u32) {
        let mut slots: Vec<u32> = self.waiting.iter().map(|w| w.slot).collect();
        slots.sort_unstable();
        slots.dedup();
        let (mut expected, mut rest) = (Vec::new(), None);
        for slot in slots.into_iter().filter(|slot| (from..end).contains(slot)) {
            if expected.len() == Turns::ROOM {
                rest = Some(slot);
                break;
            }
            expected.extend(self.first(slot, Self::ended).map(|w| Pid(w.pid)));
        }
        assert_eq!(turns.as_slice(), expected);
        assert_eq!(self.c.t.further_turns(&turns).is_some(), rest.is_some());
        expected.iter().for_each(|pid| self.wake(pid.0));
        if let Some(rest) = rest {
            let emptied = self.emptied;
            self.returning.push(Returning {
                turns,
                rest,
                end,
                emptied,
            });
        }
    }

    /// Nobody is forgotten: where the wait of an access has ended, it, or one to its slot before it
    /// that will give the turn on, has been woken since it last looked, or a return is on its way to
    /// the slot. And the tables hold the
    /// accesses to each slot in the order in which they began.
    fn check(&self) {
        for w in &self.waiting {
            let coming =
                |r: &Returning| r.emptied == self.emptied && (r.rest..r.end).contains(&w.slot);
            if self.ended(w) && !self.returning.iter().any(coming) {
                let before = |v: &&Waiting| v.slot == w.slot && v.place.1 <= w.place.1;
                assert!(
                    (self.waiting.iter().filter(before)).any(|v| v.state != State::Asleep),
                    "{w:?} is forgotten among {:?}",
                    self.waiting
                );
            }
        }
        let queues = self.c.t.access_queues();
        let mut slots: Vec<(u32, u64)> = self.waiting.iter().map(|w| (w.slot, w.pid)).collect();
        slots.sort_by_key(|&(slot, _)| slot);
        let queued = queues.waiting_for(self.c.storage);
        assert!(queued.map(|t| (t.slot, t.pid.0)).eq(slots));
        let pending = self.waiting.iter().filter(|w| w.local).count();
        assert_eq!(queues.registered(), pending);
        assert_eq!(queues.pending_external(self.c.storage), pending > 0);
        // They hold back a grant of a transaction over a cell that one of them waits for, and no other.
        for cells in (0..5).flat_map(|first| (0..=4).map(move |len| CellRange::part(first, len))) {
            let over = Coverage::cells_in_test(self.c.storage, cells);
            let held_back = (self.waiting.iter())
                .any(|w| w.local && cells.contains(CellRange::part(w.slot, 1)));
            let conflict = self.c.t.pending_conflict(&over, AttemptId(1));
            assert_eq!(
                conflict.is_some(),
                held_back,
                "{cells:?} {:?}",
                self.waiting
            );
        }
    }

    /// One step of a run, drawn from `d`.
    fn step(&mut self, d: &mut Draw) {
        let of = |state| move |(at, w): (usize, &Waiting)| (w.state == state).then_some(at);
        let pick = |d: &mut Draw, at: Vec<usize>| {
            (!at.is_empty()).then(|| at[d.below(at.len() as u64) as usize])
        };
        match d.below(11) {
            0..=2 => {
                // 7 to 9 may hold a grant themselves, the others are strangers.
                let pid = 7 + d.below(14);
                let op = [Access::Read, Access::Write][d.below(2) as usize];
                if self.waiting.iter().all(|w| w.pid != pid) {
                    self.begin(pid, d.below(4) as u32, op);
                }
            }
            3 => {
                // A transaction's grants go to processes of its own, which begin no access here.
                let age = (d.below(3) == 0).then_some(30);
                let to = if age.is_some() { 4 } else { 7 } + d.below(3);
                // The manager lends, or the holder of what was lent last.
                let from = match self.grants.last() {
                    Some(&(_, _, holder)) if d.below(2) == 0 => holder,
                    _ => 1,
                };
                let kind = [LeaseKind::ReadOnly, LeaseKind::Exclusive][d.below(2) as usize];
                // The storage or a range of it, an empty one too.
                let cells = match d.below(3) {
                    0 => CellRange::EVERY,
                    _ => CellRange::part(d.below(4) as u32, d.below(4) as u32),
                };
                // Who waits receives nothing.
                if self.waiting.iter().all(|w| w.pid != to)
                    && let Some(lease) = self.c.lend_cells(from, kind, age, to, cells)
                {
                    self.grants.push((lease, from, to));
                }
            }
            4 => {
                let leaf = |&(lease, ..): &(LeaseIdx, u64, u64)| {
                    let lent_on = |&(l, ..): &(LeaseIdx, u64, u64)| {
                        self.c.t.grant(l).is_some_and(|g| g.parent == Some(lease))
                    };
                    !self.grants.iter().any(lent_on)
                };
                let leaves = self.grants.iter().enumerate();
                let leaves = leaves.filter(|(_, g)| leaf(g)).map(|(at, _)| at).collect();
                if let Some(at) = pick(d, leaves) {
                    self.give_back(at);
                }
            }
            5 | 6 => {
                let woken = self.waiting.iter().enumerate();
                if let Some(at) = pick(d, woken.filter_map(of(State::Woken)).collect()) {
                    self.look(at);
                }
            }
            7 | 8 => {
                let performing = self.waiting.iter().enumerate();
                if let Some(at) = pick(d, performing.filter_map(of(State::Performing)).collect()) {
                    self.leave(at);
                }
            }
            9 => {
                if let Some(at) = pick(d, (0..self.returning.len()).collect()) {
                    self.go_on(at);
                }
            }
            // A cancellation, or the process's end, wherever the access is.
            _ => {
                if let Some(at) = pick(d, (0..self.waiting.len()).collect()) {
                    self.leave(at);
                }
            }
        }
    }
}

#[test]
fn random_runs_wake_whoever_the_order_of_each_slot_gives_the_turn() {
    // §4.14.2; ADR-019 I.2, F.3: accesses to four slots begin, are woken, look, perform late and
    // are cancelled at any point, also while a return wakes, and the storage and ranges of it are
    // lent, lent on and given back, by ordinary grants and by those of a transaction. After every
    // step nobody whose wait has ended is forgotten; once the grants have returned and nothing is
    // cancelled, everybody proceeds.
    let (mut woken, mut waited) = (0, 0);
    for seed in 0..400 {
        let mut d = Draw(seed);
        let mut m = Model {
            c: Cells::new(),
            waiting: Vec::new(),
            grants: Vec::new(),
            returning: Vec::new(),
            emptied: 0,
        };
        for _ in 0..300 {
            m.step(&mut d);
            m.check();
            waited += usize::from(m.waiting.len() > 3);
            woken += (m.waiting.iter())
                .filter(|w| w.state != State::Asleep)
                .count();
        }
        while !m.grants.is_empty() {
            m.give_back(m.grants.len() - 1);
            m.check();
        }
        while !m.returning.is_empty() {
            m.go_on(0);
            m.check();
        }
        while !m.waiting.is_empty() {
            let going = |w: &Waiting| w.state != State::Asleep;
            let at = m.waiting.iter().position(going);
            let at = at.expect("somebody goes on while anybody waits");
            match m.waiting[at].state {
                State::Performing => m.leave(at),
                _ => m.look(at),
            }
            m.check();
        }
        assert_eq!(m.c.t.access_queues().queue_count(), 0, "seed {seed}");
    }
    assert!(woken > 10_000 && waited > 10_000, "{woken} {waited}");
}

#[test]
fn an_access_holds_back_the_transactions_that_would_lend_its_slot_and_no_others() {
    // §4.16.6 "Progress"; ADR-020 I.5 and its amendment on parts. 20 waits for slot 1 and 21 for slot
    // 3, each kept waiting by a transaction's loan. Every footprint that has none of the two is free for
    // the next transaction, at its plan, at a sequential member's turn and at the retry point.
    let mut c = Cells::new();
    let manager = Domain::Process(1);
    let first = (c.t).register_storage_ranges(0x77, manager, &[(0, 1), (1, 1), (2, 1), (3, 1)]);
    let [f0, f1, f2, f3] = [0, 1, 2, 3].map(|i| FootprintId(first.0 + i));
    let beside = c.t.create_storage_union(manager, &[f0, f2]).unwrap();
    let over_one = c.t.create_storage_union(manager, &[f0, f1]).unwrap();
    let whole = c.t.shared_storage_footprint(0x77, manager);
    let key = PendingKey::Storage(c.storage);
    let cell = |c: &Cells, slot| Coverage::cells_in_test(c.storage, CellRange::part(slot, 1));
    let union = |c: &Cells, a, b| Coverage::Union(vec![cell(c, a), cell(c, b)]);
    let wait = |c: &mut Cells, slot, pid| {
        (c.t.enqueue_access(
            SharedCell::in_test(c.storage, slot),
            Pid(pid),
            Access::Write,
            true,
        ))
        .unwrap()
    };
    let (_, one) = wait(&mut c, 1, 20);
    let (queue, three) = wait(&mut c, 3, 21);
    let age = AttemptId(50);
    let cases = |c: &Cells| {
        [
            (f0, cell(c, 0)),
            (f1, cell(c, 1)),
            (f2, cell(c, 2)),
            (f3, cell(c, 3)),
            (beside, union(c, 0, 2)),
            (over_one, union(c, 0, 1)),
            (whole, Coverage::storage_in_test(c.storage)),
        ]
    };
    let held_back = |c: &mut Cells| {
        cases(c).map(|(footprint, over)| {
            let held = c.t.pending_conflict(&over, age);
            assert_eq!(held.is_some(), held == Some(key));
            assert_eq!(
                c.t.pending_regrant(&over, age),
                held.map_or(PendingRegrant::Proceed, PendingRegrant::Wait)
            );
            let waits =
                c.t.register_pending_wait(key, footprint, Pid(30), age, false);
            assert_eq!(waits.is_some(), held.is_some(), "{footprint:?}");
            c.t.leave_pending_wait(key, Pid(30));
            held.is_some()
        })
    };
    assert_eq!(
        held_back(&mut c),
        [false, true, false, true, false, true, true]
    );
    c.t.leave_access_queue(queue, one);
    assert_eq!(
        held_back(&mut c),
        [false, false, false, true, false, false, true]
    );
    c.t.leave_access_queue(queue, three);
    assert_eq!(held_back(&mut c), [false; 7]);
    // Whoever waits for the return of a loan of a part holds back what the loan covers, and no more
    // beside somebody who waits for a slot of the same storage, here slot 3.
    for (cells, holds) in [
        (
            CellRange::part(1, 1),
            [false, true, false, true, false, true, true],
        ),
        (CellRange::EVERY, [true; 7]),
    ] {
        let lent = c
            .lend_cells(1, LeaseKind::Exclusive, Some(60), 7, cells)
            .unwrap();
        let (queue, three) = wait(&mut c, 3, 21);
        (c.t.register_local_wait(lent, Pid(22), PendingWaiter::Ordinary)).unwrap();
        c.give_back(lent);
        let held = cases(&c).map(|(_, over)| c.t.pending_conflict(&over, age).is_some());
        assert_eq!(held, holds);
        c.t.release_pending_of(Pid(22)).unwrap();
        c.t.leave_access_queue(queue, three);
    }
}
