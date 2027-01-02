//! Tests of the accesses to the objects of a shared region that wait for a borrow (Foundation §4.14.5 "The waiting
//! access", §4.14.2 "Waiting order"): which grant an access waits for, and random runs against a simple model.

use mt_core::{AccessWaitIdx, LeaseIdx, NoAllocZone, Oop, Pid};
use mt_ledger::{GrantClass, LeaseKind};

use super::waiting_order::Draw;
use super::{
    AwaitGrant, Awaited, AwaitedGrant, Coverage, Delegation, GrantRequest, SharedCell, SlotProbe,
};
use crate::context::{Access, AuthorityContext};
use crate::tables::{AuthorityTables, FootprintId, Principal, RegionId, SubdivisionId};

/// A shared region that process 1 manages, with a subregion `a`, one within it, and a subregion `b`.
struct World {
    t: AuthorityTables,
    region: RegionId,
    /// The whole region, `a`, the one within `a`, and `b`.
    parts: [(SubdivisionId, FootprintId); 4],
    leases: u32,
}

impl World {
    fn new() -> World {
        let mut t = AuthorityTables::new();
        let region = t.try_create_shared_region(Principal::process(1)).unwrap();
        let root = SubdivisionId(t.root_tag(region).0);
        let whole = (root, t.whole_region_footprint(1, region).unwrap());
        let a = t.register_subregion(1, root).unwrap();
        let within = t.register_subregion(1, a.0).unwrap();
        let b = t.register_subregion(1, root).unwrap();
        World {
            t,
            region,
            parts: [whole, a, within, b],
            leases: 0,
        }
    }

    fn context(&self, pid: u64) -> AuthorityContext {
        let mut ctx = AuthorityContext::new(pid, RegionId(99), self.parts[0].0);
        ctx.leases = self.t.grants_held_by(pid).map(|g| g.lease).collect();
        ctx
    }

    /// Lends the part `part` to `to`, by `from` out of its lease `parent` or by the manager.
    fn lend(
        &mut self,
        part: usize,
        kind: LeaseKind,
        to: u64,
        (from, parent): (u64, Option<LeaseIdx>),
    ) -> Option<LeaseIdx> {
        let (sub, footprint) = self.parts[part];
        let mut requests = vec![GrantRequest {
            kind,
            class: GrantClass::Ordinary,
            delegation: Delegation::Partition,
            footprint,
            region: Some(self.region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(to),
            parent,
            manager: from == 1,
        }];
        let issuer = self.context(from);
        self.t
            .validate_grants(&issuer, &mut requests)
            .verdict
            .ok()?;
        let lease = LeaseIdx::new(self.leases, 0);
        self.t.reserve_grants(&requests);
        self.t
            .install_grants(&issuer, &mut requests, &[lease])
            .ok()?;
        self.leases += 1;
        Some(lease)
    }

    /// The return of `lease`: whom it wakes, without an allocation.
    fn give_back(&mut self, lease: LeaseIdx) -> Vec<Pid> {
        let waiters = {
            let _zone = NoAllocZone::enter();
            let waiters = self.t.take_local_waiters(lease);
            assert!(self.t.remove_grant(lease).is_some());
            waiters
        };
        waiters.as_slice().to_vec()
    }

    /// What an access by `pid`, whose structured ancestors are `ancestors`, to slot 0 of an object of `part`
    /// waits for.
    fn awaited(&self, pid: u64, part: usize, op: Access, ancestors: &[u64]) -> Awaited {
        let ancestry: Vec<Pid> = (std::iter::once(pid).chain(ancestors.iter().copied()))
            .map(Pid)
            .collect();
        let object = Oop::small_integer(900).unwrap();
        let probe = SlotProbe::of_slot(object, 7, 0);
        let tag = self.parts[part].0.tag();
        (self.t).awaited(&self.context(pid), tag, op, &probe, &ancestry)
    }
}

#[test]
fn an_access_waits_for_the_outermost_grant_unless_its_own_or_an_ancestors_suspends_it() {
    use Access::{Read, Write};
    let mut w = World::new();
    let waits = |lease| Awaited::Grant { lease, slot: 0 };
    assert_eq!(w.awaited(9, 1, Write, &[]), Awaited::Nothing);
    // A is lent exclusively to 7, which lends what lies within it on to 8.
    let outer = w.lend(1, LeaseKind::Exclusive, 7, (1, None)).unwrap();
    let inner = w
        .lend(2, LeaseKind::Exclusive, 8, (7, Some(outer)))
        .unwrap();
    for op in [Read, Write] {
        // A stranger, and the manager itself, wait for the grant that returns last.
        assert_eq!(w.awaited(9, 2, op, &[]), waits(outer));
        assert_eq!(w.awaited(1, 2, op, &[]), waits(outer));
        assert_eq!(w.awaited(9, 1, op, &[]), waits(outer));
        assert_eq!(w.awaited(9, 3, op, &[]), Awaited::Nothing);
        // The holder of the outer grant waits for what it has lent on, and nobody for its own.
        assert_eq!(w.awaited(7, 2, op, &[]), waits(inner));
        assert_eq!(w.awaited(7, 1, op, &[]), Awaited::Nothing);
        assert_eq!(w.awaited(8, 2, op, &[7]), Awaited::Nothing);
        // A child of either holder can't wait: its parent returns the grant after it has ended.
        assert_eq!(w.awaited(10, 2, op, &[8, 7]), Awaited::AtOnce);
        assert_eq!(w.awaited(10, 1, op, &[7]), Awaited::AtOnce);
    }
    w.give_back(inner);
    w.give_back(outer);
    // A read-only grant suspends writes alone, its holder's own among them.
    let lent = w.lend(0, LeaseKind::ReadOnly, 7, (1, None)).unwrap();
    assert_eq!(w.awaited(9, 2, Write, &[]), waits(lent));
    assert_eq!(w.awaited(9, 2, Read, &[]), Awaited::Nothing);
    assert_eq!(w.awaited(7, 2, Write, &[]), Awaited::AtOnce);
}

#[test]
fn an_allocation_waits_for_a_grant_over_the_whole_region_alone() {
    let mut w = World::new();
    let growth = |w: &World, pid: u64, ancestry: &[u64]| {
        let ancestry: Vec<Pid> = ancestry.iter().copied().map(Pid).collect();
        let ctx = w.context(pid);
        let refused = w.t.growth_verdict(&ctx, w.region).verdict.is_err();
        (refused, w.t.growth_awaited(&ctx, w.region, &ancestry))
    };
    // What lies in a part of the region is lent: the region grows as before.
    let part = w.lend(1, LeaseKind::Exclusive, 7, (1, None)).unwrap();
    assert_eq!(growth(&w, 9, &[9]), (false, None));
    w.give_back(part);
    // The whole is lent to 7, which lends it on to 8: everybody else waits for the grant that returns last, 7 for what it
    // has lent on. The one that holds it now allocates, and its child neither does nor waits.
    let outer = w.lend(0, LeaseKind::Exclusive, 7, (1, None)).unwrap();
    assert_eq!(growth(&w, 7, &[7]), (false, None));
    let inner = w
        .lend(0, LeaseKind::Exclusive, 8, (7, Some(outer)))
        .unwrap();
    assert_eq!(growth(&w, 9, &[9]), (true, Some(outer)));
    assert_eq!(growth(&w, 1, &[1]), (true, Some(outer)));
    assert_eq!(growth(&w, 7, &[7]), (true, Some(inner)));
    assert_eq!(growth(&w, 8, &[8, 7]), (false, None));
    assert_eq!(growth(&w, 10, &[10, 8, 7]), (true, None));
    w.give_back(inner);
    w.give_back(outer);
    // A read-only grant keeps the region from growing for everybody, its holder included.
    let lent = w.lend(0, LeaseKind::ReadOnly, 7, (1, None)).unwrap();
    assert_eq!(growth(&w, 9, &[9]), (true, Some(lent)));
    assert_eq!(growth(&w, 7, &[7]), (true, None));
    w.give_back(lent);
    assert_eq!(growth(&w, 9, &[9]), (false, None));
}

#[test]
fn an_access_keeps_its_place_when_the_next_grant_returns_before_it_can_wait_for_it() {
    // Two writers wait for one grant. Once it has returned, the first looks, meets another grant, and that returns as
    // well before the writer registers: it still has the turn, and its ticket leaves with it.
    let mut w = World::new();
    let cell = Model::cell(1, 0);
    let tag = w.parts[1].0.tag();
    let lend = |w: &mut World, to| {
        let lease = w.lend(1, LeaseKind::ReadOnly, to, (1, None)).unwrap();
        AwaitedGrant { lease, tag }
    };
    let wait = |w: &mut World, queued, pid, grant| {
        (w.t).await_grant(queued, cell, Pid(pid), Access::Write, grant)
    };
    let grant = lend(&mut w, 7);
    let [first, second] = [20, 21].map(|pid| match wait(&mut w, None, pid, grant) {
        AwaitGrant::Waits { ticket, next: None } => ticket,
        other => panic!("{other:?}"),
    });
    assert_eq!(w.give_back(grant.lease), [Pid(20), Pid(21)]);
    assert!(w.t.lets_another_go_first(second) && !w.t.lets_another_go_first(first));
    let next = lend(&mut w, 8);
    assert!(w.give_back(next.lease).is_empty());
    let kept = AwaitGrant::Returned {
        ticket: Some(first),
        next: None,
    };
    assert_eq!(wait(&mut w, Some(first), 20, next), kept);
    assert!(w.t.lets_another_go_first(second));
    assert_eq!(w.t.leave_access_queue(first.0, first.1).next, Some(Pid(21)));
    assert!(!w.t.lets_another_go_first(second));
    assert_eq!(w.t.leave_access_queue(second.0, second.1).next, None);
    assert!(
        ![20, 21]
            .iter()
            .any(|&pid| w.t.access_queues().has_ticket(Pid(pid)))
    );
}

/// §28.3: a change of a class's layout moves no wait. Whoever waits for a variable goes on waiting for it under its
/// new number, in the order in which everybody began to; whoever waits for one that is removed waits for none that
/// another one waits for; and the indexed slots keep their numbers.
#[test]
fn whoever_waits_for_a_variable_follows_it_to_its_new_number() {
    use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
    use mt_core::{Branch, Format};
    use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet, open_plan};
    let mut heap = Heap::new(HeapConfig::default());
    let class = ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format: Format::Pointers,
        branch: Branch::Identity,
        instance_size: 3,
        superclass: None,
        descriptor: None,
    };
    let class = heap.classes_mut().define(class).unwrap();
    let request = AllocRequest::pointers(class, 3 + 4);
    let worker = heap.worker();
    let object = heap.alloc(worker, &mut RootSet::new(), request).unwrap();
    let layout = |names: &str| {
        let names = names.chars();
        names
            .map(|name| Var::new(class, name.to_string()))
            .collect()
    };
    // a b c, then c x a: b is gone.
    let map = SlotMap::of(LayoutChange {
        class,
        superclass: None,
        ephemeron: false,
        old: layout("abc"),
        new: layout("cxa"),
        renamed: Vec::new(),
    });
    let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
    let mut w = World::new();
    let tag = w.parts[0].0.tag();
    let lease = w.lend(0, LeaseKind::ReadOnly, 7, (1, None)).unwrap();
    let wait = |w: &mut World, pid, slot| {
        let cell = SharedCell {
            storage: object,
            hash: 7,
            slot,
        };
        let grant = AwaitedGrant { lease, tag };
        match (w.t).await_grant(None, cell, Pid(pid), Access::Write, grant) {
            AwaitGrant::Waits { ticket, next: None } => ticket,
            other => panic!("{other:?}"),
        }
    };
    let [a, b, c] = [0, 1, 2].map(|k| crate::fresh::NAMED_SLOTS + k);
    // Two writers of each, and of an indexed slot.
    let before: Vec<_> = (20..).zip([a, b, c, 1, a, b, c, 1]).collect();
    let mut tickets: Vec<_> = (before.iter())
        .map(|&(pid, slot)| wait(&mut w, pid, slot))
        .collect();
    w.t.access_queues.trace(&mut |_| {});
    let slots = |w: &World| -> Vec<u32> {
        let ticket = |&(queue, ticket)| w.t.access_queues().ticket(queue, ticket).unwrap().slot;
        tickets.iter().map(ticket).collect()
    };
    assert_eq!(slots(&w), [a, b, c, 1, a, b, c, 1], "no plan is open");
    {
        let _open = open_plan::open(heap.shared(), &plan);
        w.t.access_queues.trace(&mut |_| {});
    }
    let none = u32::MAX;
    assert_eq!(slots(&w), [c, none, a, 1, c, none, a, 1]);
    // One more for each comes behind those that wait already, for x behind nobody.
    tickets.extend([(28, c), (29, a), (30, 1), (31, b)].map(|(pid, slot)| wait(&mut w, pid, slot)));
    w.give_back(lease);
    let order = [(0, 4), (4, 8), (2, 6), (6, 9), (3, 7), (7, 10), (1, 5)];
    for (first, second) in order {
        assert!(!w.t.lets_another_go_first(tickets[first]), "{first}");
        assert!(w.t.lets_another_go_first(tickets[second]), "{second}");
        let (queue, ticket) = tickets[first];
        let next = w.t.leave_access_queue(queue, ticket).next;
        assert_eq!(next, Some(Pid(20 + second as u64)), "after {first}");
    }
    assert!(!w.t.lets_another_go_first(tickets[11]));
}

/// One waiting access of the model.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    pid: u64,
    /// The object, which lies in the part of the same number.
    object: usize,
    slot: u32,
    op: Access,
    place: Option<(AccessWaitIdx, u64)>,
    /// Whether it was woken since it last looked, or has not looked yet.
    awake: bool,
    /// The grant it has found and is about to wait for. That may return before it can.
    found: Option<AwaitedGrant>,
}

/// The accesses, beside the tables.
struct Model {
    w: World,
    waiting: Vec<Waiting>,
    live: Vec<(LeaseIdx, u64, usize)>,
    /// How many accesses had to let another one go first.
    gave_way: usize,
    /// How many found the next grant returned before they could wait for it.
    too_late: usize,
    made: usize,
}

impl Model {
    fn cell(object: usize, slot: u32) -> SharedCell {
        SharedCell {
            storage: Oop::small_integer(900 + object as i64).unwrap(),
            hash: object as u32,
            slot,
        }
    }

    fn wake(&mut self, pid: Option<Pid>) {
        for waiting in &mut self.waiting {
            waiting.awake |= Some(Pid(waiting.pid)) == pid;
        }
    }

    fn verdict(&self, w: &Waiting) -> Awaited {
        let cell = Self::cell(w.object, w.slot);
        let probe = SlotProbe::of_slot(cell.storage, cell.hash, cell.slot);
        let tag = self.w.parts[w.object].0.tag();
        let ctx = self.w.context(w.pid);
        (self.w.t).awaited(&ctx, tag, w.op, &probe, &[Pid(w.pid)])
    }

    /// The access `at`, which is awake, looks.
    fn look(&mut self, at: usize) {
        let w = self.waiting[at];
        if let Some(grant) = w.found {
            return self.wait(at, grant);
        }
        if let Some(place) = w.place
            && self.w.t.lets_another_go_first(place)
        {
            self.waiting[at].awake = false;
            self.gave_way += 1;
            return;
        }
        match self.verdict(&w) {
            Awaited::Grant { lease, slot } => {
                assert_eq!(slot, w.slot);
                let tag = self.w.parts[w.object].0.tag();
                self.waiting[at].found = Some(AwaitedGrant { lease, tag });
            }
            Awaited::Nothing => {
                // §4.14.2: nobody who began to wait earlier, and could go on as well, has been passed.
                if let Some((_, ticket)) = w.place {
                    let passed = (self.waiting_for(w.object, w.slot).into_iter())
                        .take_while(|e| e.place.is_some_and(|(_, earlier)| earlier < ticket))
                        .find(|e| self.verdict(e) == Awaited::Nothing);
                    assert!(passed.is_none(), "{w:?} passes {passed:?}");
                }
                self.made += 1;
                self.leave(at);
            }
            Awaited::AtOnce => panic!("nobody here holds what suspends it"),
        }
    }

    /// The access `at` waits for `grant`, unless that has returned since it looked.
    fn wait(&mut self, at: usize, grant: AwaitedGrant) {
        let w = self.waiting[at];
        let cell = Self::cell(w.object, w.slot);
        let (place, awake, next) =
            match self.w.t.await_grant(w.place, cell, Pid(w.pid), w.op, grant) {
                AwaitGrant::Waits { ticket, next } => (Some(ticket), false, next),
                AwaitGrant::Returned { ticket, next } => {
                    self.too_late += usize::from(ticket.is_some());
                    (ticket, true, next)
                }
                AwaitGrant::NoRoom { .. } => panic!("there is room"),
            };
        let waiting = &mut self.waiting[at];
        (waiting.place, waiting.awake, waiting.found) = (place, awake, None);
        self.wake(next);
    }

    /// The access `at` has been made, or was cancelled.
    fn leave(&mut self, at: usize) {
        if let Some((queue, ticket)) = self.waiting.remove(at).place {
            let next = {
                let _zone = NoAllocZone::enter();
                self.w.t.leave_access_queue(queue, ticket).next
            };
            self.wake(next);
        }
    }

    fn give_back(&mut self, at: usize) {
        let (lease, holder, _) = self.live[at];
        // What its holder has lent on returns first.
        while let Some(inner) = (self.live.iter())
            .position(|&(l, ..)| self.w.t.grant(l).is_some_and(|g| g.parent == Some(lease)))
        {
            self.give_back(inner);
        }
        self.live.retain(|&(l, ..)| l != lease);
        assert!(holder >= 100);
        for pid in self.w.give_back(lease) {
            self.wake(Some(pid));
        }
    }

    /// The accesses that wait for the slot, in the order in which they began to wait: that of their tickets.
    fn waiting_for(&self, object: usize, slot: u32) -> Vec<Waiting> {
        let mut waiting: Vec<Waiting> = (self.waiting.iter().copied())
            .filter(|w| w.place.is_some() && (w.object, w.slot) == (object, slot))
            .collect();
        waiting.sort_by_key(|w| w.place.map(|(_, ticket)| ticket));
        waiting
    }

    /// For each slot, the first access that could go on is awake, or one before it that will pass the turn on.
    fn check(&self) {
        for (object, slot) in (0..4).flat_map(|object| [(object, 0), (object, 1)]) {
            let waiting = self.waiting_for(object, slot);
            let first = waiting
                .iter()
                .position(|w| self.verdict(w) == Awaited::Nothing);
            if let Some(first) = first {
                let awake = waiting[..=first].iter().any(|w| w.awake);
                assert!(awake, "nobody has woken {:?}", waiting[first]);
            }
        }
    }

    fn step(&mut self, d: &mut Draw, pid: u64) {
        match d.below(10) {
            0 | 1 => {
                let part = d.below(4) as usize;
                let kind = match d.below(2) {
                    0 => LeaseKind::Exclusive,
                    _ => LeaseKind::ReadOnly,
                };
                // By the manager, or by somebody who holds an exclusive grant.
                let from = (self.live.iter().copied())
                    .nth(d.below(6) as usize)
                    .filter(|_| d.below(2) == 0)
                    .map_or((1, None), |(lease, holder, _)| (holder, Some(lease)));
                if let Some(lease) = self.w.lend(part, kind, pid + 100, from) {
                    self.live.push((lease, pid + 100, part));
                }
            }
            2 if !self.live.is_empty() => {
                let at = d.below(self.live.len() as u64) as usize;
                self.give_back(at);
            }
            3 if !self.waiting.is_empty() => {
                let at = d.below(self.waiting.len() as u64) as usize;
                self.leave(at);
            }
            4..7 => {
                self.waiting.push(Waiting {
                    pid: pid + 100,
                    object: d.below(4) as usize,
                    slot: d.below(2) as u32,
                    op: [Access::Read, Access::Write][d.below(2) as usize],
                    place: None,
                    awake: true,
                    found: None,
                });
                self.look(self.waiting.len() - 1);
            }
            _ => {
                self.look_somewhere(d);
            }
        }
        self.check();
    }

    fn look_somewhere(&mut self, d: &mut Draw) -> bool {
        let awake: Vec<usize> = (0..self.waiting.len())
            .filter(|&at| self.waiting[at].awake)
            .collect();
        if awake.is_empty() {
            return false;
        }
        self.look(awake[d.below(awake.len() as u64) as usize]);
        true
    }
}

#[test]
fn random_runs_make_the_accesses_to_each_slot_in_their_order_and_forget_nobody() {
    let (mut gave_way, mut too_late, mut made) = (0, 0, 0);
    for seed in 0..400 {
        let mut d = Draw(seed);
        let mut m = Model {
            w: World::new(),
            waiting: Vec::new(),
            live: Vec::new(),
            gave_way: 0,
            too_late: 0,
            made: 0,
        };
        for pid in 0..200 {
            m.step(&mut d, pid);
        }
        while !m.live.is_empty() {
            m.give_back(0);
            m.check();
        }
        while m.look_somewhere(&mut d) {
            m.check();
        }
        assert!(m.waiting.is_empty(), "seed {seed}: {:?}", m.waiting);
        assert_eq!(m.w.t.access_queues().queue_count(), 0, "seed {seed}");
        gave_way += m.gave_way;
        too_late += m.too_late;
        made += m.made;
    }
    let seen = format!("{gave_way} {too_late} {made}");
    assert!(gave_way > 200 && too_late > 20 && made > 10_000, "{seen}");
}
