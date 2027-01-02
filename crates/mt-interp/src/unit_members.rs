//! What a transfer takes along: the members of its unit, and what becomes of the rest of the region (§4.17.4,
//! §4.12.4; ADR-011 D.2's amendment "a transfer is judged by its whole unit").
//!
//! An object of the unit is a member as long as somebody holds it, whether or not the root reaches it, and a
//! transfer is refused when a member refers to what may not go along, or cannot change its owner itself. An
//! object that nobody holds is none, and is no reason for a refusal. So the question is who can hold one:
//!
//! | The owner | Who can hold a member that the root doesn't reach |
//! |---|---|
//! | ends with the transfer: a future, a task, a callback of `parallelCollectTransfer:` | Nobody: the owner holds nothing any more. The walk from the root decides |
//! | goes on: the sender of a message, the actor whose turn answers with a unit | The owner. A second walk goes through the owner's own storage, from its stack and bindings or from the actor's state, and hands over what it meets of the unit |
//! | either, where others can hold one ([`Interpreter::others_can_hold`]) | The owner, and others. If not everything that lies in the region may go anyway ([`crate::unit_region`]), everybody is asked ([`everybody`]) |
//!
//! **Held** is what the specification counts, which is less than the collector's roots
//! ([`Process::for_each_held`]). A block holds what its code captures. A `Context` holds its receiver and its
//! variables while its activation runs, and nothing afterwards (§28.1).
//!
//! **Left out.** An object of the unit that neither walk has reached stays behind, and nothing yields it from
//! the acceptance on ([`Interpreter::leave_out`]). What could still yield it is set to `nil`, in the unit and in
//! the owner's storage: a weak reference, an ephemeron whose key it is, a variable of an activation that has
//! ended, a registered footprint. An object of the owner that only such a thing designates, and that leads to
//! what was left out, is decided with it. So is one that only a weak reference of the unit designates, which
//! would yield it to the new owner: if the owner holds it, the unit is refused on its account, and otherwise the
//! reference is cleared. A refused transfer clears nothing.
//!
//! **Several units of one message** (§15.11.3), or of one creation of an actor, go in one event, and each may refer into
//! the others. So the decision is one about all of them together: one walk from all their roots, in which an object of any
//! of them is a member. A member of one can be held by another one alone, and a refusal keeps all of them. So nothing
//! depends on the order of the arguments.
//!
//! **What is the recipient's already** (§15.11.4). The unit of a message may refer to an object that the actor owns by
//! now and that the sender has kept a reference to. Nothing behind it is judged. But it can hold an object of the
//! unit, if the unit was the actor's before, and then the actor gets at that one through it. In that case somebody
//! else than the owner can hold something of the unit, so everybody is asked, and the walk goes on behind the object.
//!
//! **No collection decides** (§4.17.4, "Collection independence"). The collector follows more than what somebody
//! holds: registrations, for example, and the variables of activations that have ended. So whether somebody holds an
//! object is told by a walk, in the first of three that can tell it:
//!
//! 1. Through the owner's own storage. It tells of the objects of the unit and of the owner's.
//! 2. Through everybody's own storage ([`everybody`]), if others can hold something of the unit, or if a refusal hangs on
//!    a shared, a protocol or a read-only object that a weak reference designates: the walk has followed such a
//!    reference last, as if somebody held the object ([`UnitWalk::follow_untold`]). It tells of a value or a read-only
//!    object too that no shared storage can have ([`UnitWalk::is_bound`]).
//! 3. Through shared storage too, if a refusal still hangs on one. This walk tells of every object.
//!
//! An acceptance needs no more than the walk that gives it, also if it has followed something that nobody holds: that
//! may go along then.
//!
//! **In steps.** Neither walk has a limit. After [`STEP`] slots a walk lets go of the tables and answers a stop
//! that another worker waits for. Nothing of what it has seen changes meanwhile: the owner's process is in
//! here, a region with a loan isn't asked for ([`AuthorityTables::region_has_grants`]), and what the owner has
//! lent to children that run isn't looked into. A collection can move the objects, so the lists are roots, and
//! what is keyed by an address is made again from them ([`UnitWalk::refresh`]). The steps grow with that
//! work, so that beside many collections it stays in proportion.
//! A stop between two steps counts as inside an operation ([`Heap::safepoint`]). So no class changes its layout
//! before the decision is made and carried out, and the slot numbers that a walk notes stay right.
//!
//! [`AuthorityTables::region_has_grants`]: mt_authority::AuthorityTables::region_has_grants

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::ops::Range;

use mt_authority::boundary::{Holders, Holding, Member, Receiving, Units, Violation, judge_member};
use mt_authority::{AuthorityTables, IdHasher, Principal, RegionId};
use mt_core::layout::{block_closure, environment};
use mt_core::{Format, Oop, Tag};
use mt_heap::{Heap, Held, Reached, Roots, StretchWalk, Visit, WorldStop};
use mt_ledger::ActorRecord;
use mt_process::Process;

use crate::primitives::{Registered, covered_by_range, end_range, registered};
use crate::runtime::rt_slot;
use crate::unit_region::Look;
use crate::{Interpreter, capture};

mod addresses;
mod everybody;

use addresses::Addresses;
pub(crate) use everybody::TransferStops;

/// How many slots a walk looks at, at least, before it lets others go on.
pub(crate) const STEP: usize = 1 << 12;

/// What the owner of a unit does after the transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Afterwards {
    /// The process ends with the transfer, whose result it is. An actor whose turn has answered goes on, and
    /// holds its state alone.
    Ends,
    /// The process goes on behind the send.
    GoesOn,
}

/// The objects that one walk has found, and how far it has looked into them.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Each object once, in the order in which the walk found it.
    order: Vec<Oop>,
    /// The same, to ask for.
    seen: Addresses,
    /// The object that is looked into next, and its first slot that hasn't been.
    at: usize,
    slot: usize,
}

impl Found {
    pub(crate) fn contains(&self, oop: Oop) -> bool {
        self.seen.contains(oop)
    }

    /// Adds `oop` and answers whether it is new.
    pub(crate) fn add(&mut self, oop: Oop) -> Result<bool, Violation> {
        if self.order.try_reserve(1).is_err() {
            return Err(Violation::TooLarge);
        }
        let new = (self.seen.try_insert(oop)).map_err(|_| Violation::TooLarge)?;
        if new {
            self.order.push(oop);
        }
        Ok(new)
    }

    /// The next object with slots that haven't been looked at, and the first of them; `budget` pays for an
    /// object as for a slot.
    pub(crate) fn next(&self, budget: &mut usize) -> Option<(Oop, usize)> {
        let &oop = self.order.get(self.at)?;
        *budget = budget.saturating_sub(1);
        Some((oop, self.slot))
    }

    /// The walk has looked at the slots below `end` of the current object, which has `len`.
    pub(crate) fn looked(&mut self, end: usize, len: usize) {
        if end < len {
            self.slot = end;
        } else {
            self.at += 1;
            self.slot = 0;
        }
    }

    /// The slots of the current object from `from` on that `budget` pays for, and whether it has more.
    pub(crate) fn paid(
        &mut self,
        from: usize,
        len: usize,
        budget: &mut usize,
    ) -> std::ops::Range<usize> {
        let end = len.min(from + *budget);
        *budget -= end - from;
        self.looked(end, len);
        from..end
    }

    fn rebuild(&mut self) {
        self.seen.clear();
        for &oop in &self.order {
            self.seen.insert(oop);
        }
    }
}

/// A slot that designates something without holding it.
type Weak = (Oop, usize);

/// Where a decision is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The walk from the root, and then from what the owner holds.
    Members,
    /// Both are through: what the slots that hold nothing designate.
    Weak,
    /// The walk from the objects of the owner that only such slots designate.
    Doubts,
}

/// The decision about the units that go together, from its first step until what is left out has been cleared. The interpreter
/// keeps it ([`Interpreter::unit_walks`]), a root of every collection.
#[derive(Debug)]
pub(crate) struct UnitWalk {
    /// The units: whatever lies in one of them is a member if somebody holds it.
    units: Units,
    recipient: Receiving,
    /// Whose storage is looked through.
    holders: Holders,
    /// Whether shared storage is as well, where everybody's is. Then the walk tells of every object whether
    /// somebody holds it.
    shared_too: bool,
    /// The decision has been made and carried out, or nothing had to be left out. What is left to say is whether
    /// somebody other than the new owner may hold an object of a unit from now on ([`held`](Self::held)).
    decided: bool,
    phase: Phase,
    /// How many slots the next step looks at.
    step: usize,
    /// What the unit consists of, the values in it included.
    members: Found,
    /// How many of the members the roots reach; the others are the ones that the owner holds.
    from_root: Option<usize>,
    /// The contexts of the activations that run, and then what else the owner holds directly: what hasn't been
    /// asked for yet.
    activations: Vec<Oop>,
    owner_holds: Vec<Oop>,
    /// The same of everybody else, which comes after the owner's, and whether it has come.
    others_activations: Vec<Oop>,
    others_hold: Vec<Oop>,
    beyond_owner: bool,
    /// The published contents of slots in which an open attempt has written, with the attempt's id.
    displaced: HashMap<(Oop, usize), (u64, Oop)>,
    /// The storage, outside the unit, that the owner holds, or anybody.
    storage: Found,
    /// The environments of activations that have ended, which a block or another environment still leads to.
    ended: Found,
    /// What only slots that hold nothing designate, of the owner's, and what that leads to.
    doubts: Found,
    /// Whether one of them leads to an object that is left out, or to one of `gone`.
    doubted: bool,
    /// What a cleared slot of the unit has designated outside it. Nothing yields that any more, and nothing from which
    /// it can be reached (§28.4, "Clearing is final").
    gone: Found,
    /// Slots that hold nothing, and that designate an object of the unit or of the owner.
    weak: Vec<Weak>,
    /// The registered ranges of the owner's other regions, by their descriptors.
    ranges: Vec<Oop>,
    /// Ephemerons whose key nobody had reached, by the key and as a list.
    ephemerons: Vec<Oop>,
    by_key: HashMap<Oop, Vec<Oop>, BuildHasherDefault<IdHasher>>,
    /// Ephemerons whose key has been reached since: what they keep counts as held now.
    released: Vec<Oop>,
    /// What is cleared at the acceptance: slots, and whole ephemerons.
    clear: Vec<Weak>,
    clear_whole: Vec<Oop>,
    /// The same for what is in doubt, if the doubt is right, and the ranges that end then.
    clear_doubted: Vec<Weak>,
    clear_doubted_whole: Vec<Oop>,
    end_doubted: Vec<Oop>,
    /// The owner's other regions that had another owner before. That one can hold any object there, which the owner's
    /// storage doesn't tell. So the walk goes on from all of them last, as if somebody did.
    maybe_held: Vec<RegionId>,
    /// How far it has got in the last of these regions, and how many objects it has gone through there.
    lying: Option<StretchWalk>,
    gone_through: u64,
    /// It isn't known where the objects of that region lie.
    lost: bool,
    /// For each unit whether the owner has a reference to an object of it, a weak one included.
    held: Box<[bool]>,
    /// Whether the unit refers to an object that the recipient owns already, and that has been looked into.
    behind_theirs: bool,
    /// Weak slots, and ephemerons by their first slot, of which the walks can't tell whether somebody holds what
    /// they designate.
    untold: Vec<Weak>,
    /// Whether the walks have gone on from what one of them designates, though nobody may hold it.
    uncertain: bool,
    /// What [`UnitWalk::is_bound`] has found out.
    bound: Addresses,
    unbound: Addresses,
    /// A collection has moved the objects.
    moved: bool,
}

/// Why a unit stays with its owner.
struct Refused {
    violation: Violation,
    /// The object of the unit that refers to what may not go along, or cannot change its owner.
    member: Option<Oop>,
}

impl From<Violation> for Refused {
    fn from(violation: Violation) -> Refused {
        Refused {
            violation,
            member: None,
        }
    }
}

/// What a step asks for everything.
struct At<'a> {
    interp: &'a Interpreter,
    heap: &'a Heap,
    tables: &'a AuthorityTables,
}

impl Roots for UnitWalk {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for found in [
            &mut self.members,
            &mut self.storage,
            &mut self.ended,
            &mut self.doubts,
            &mut self.gone,
        ] {
            found.order.iter_mut().for_each(&mut *visitor);
        }
        for list in [
            &mut self.weak,
            &mut self.untold,
            &mut self.clear,
            &mut self.clear_doubted,
        ] {
            list.iter_mut().for_each(|(holder, _)| visitor(holder));
        }
        for list in [
            &mut self.activations,
            &mut self.owner_holds,
            &mut self.ranges,
            &mut self.ephemerons,
            &mut self.released,
            &mut self.clear_whole,
            &mut self.clear_doubted_whole,
            &mut self.end_doubted,
        ] {
            list.iter_mut().for_each(&mut *visitor);
        }
        self.moved |= visit.rewrites();
    }
}

impl UnitWalk {
    fn new(units: Units, recipient: Receiving, holders: Holders) -> UnitWalk {
        UnitWalk {
            held: vec![false; units.regions().len()].into(),
            units,
            recipient,
            holders,
            shared_too: false,
            decided: false,
            phase: Phase::Members,
            step: STEP,
            members: Found::default(),
            from_root: None,
            activations: Vec::new(),
            owner_holds: Vec::new(),
            others_activations: Vec::new(),
            others_hold: Vec::new(),
            beyond_owner: false,
            displaced: HashMap::new(),
            storage: Found::default(),
            ended: Found::default(),
            doubts: Found::default(),
            doubted: false,
            gone: Found::default(),
            weak: Vec::new(),
            ranges: Vec::new(),
            ephemerons: Vec::new(),
            by_key: HashMap::default(),
            released: Vec::new(),
            clear: Vec::new(),
            clear_whole: Vec::new(),
            clear_doubted: Vec::new(),
            clear_doubted_whole: Vec::new(),
            end_doubted: Vec::new(),
            maybe_held: Vec::new(),
            lying: None,
            gone_through: 0,
            lost: false,
            behind_theirs: false,
            untold: Vec::new(),
            uncertain: false,
            bound: Addresses::default(),
            unbound: Addresses::default(),
            moved: false,
        }
    }

    /// A decision that has been carried out, or needs nothing more: `held` says for each unit whether somebody other
    /// than the new owner may hold an object of it.
    fn decided(units: Units, recipient: Receiving, held: Box<[bool]>) -> UnitWalk {
        UnitWalk {
            decided: true,
            held,
            ..UnitWalk::new(units, recipient, Holders::Everybody)
        }
    }

    /// Makes what is keyed by addresses again, after a collection. The next step is at least as large as that
    /// was.
    fn refresh(&mut self, heap: &Heap) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        self.step = STEP;
        for found in [
            &mut self.members,
            &mut self.storage,
            &mut self.ended,
            &mut self.doubts,
            &mut self.gone,
        ] {
            found.rebuild();
            self.step = self.step.max(found.order.len());
        }
        self.by_key.clear();
        for i in 0..self.ephemerons.len() {
            let ephemeron = self.ephemerons[i];
            // One that has been released isn't waited for.
            let key = self.contents(heap, ephemeron, 0);
            if self.is_unreached(heap, key) {
                self.by_key.entry(key).or_default().push(ephemeron);
            }
        }
    }

    fn reached(&self, oop: Oop) -> bool {
        self.members.contains(oop) || self.storage.contains(oop)
    }

    /// Whether `oop`, out of a slot that holds nothing, is an object that neither walk has reached. A collection
    /// may have cleared the slot meanwhile.
    fn is_unreached(&self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference() && oop != heap.nil() && !self.reached(oop)
    }

    fn in_unit(&self, at: &At, oop: Oop) -> bool {
        (at.tables.region_of_tag(at.heap.tag(oop)))
            .is_some_and(|region| self.units.contains(region))
    }

    /// The owner has a reference to the member `oop`.
    fn note_held(&mut self, at: &At, oop: Oop) {
        let region = at.tables.region_of_tag(at.heap.tag(oop));
        if let Some(place) = region.and_then(|region| self.units.position(region)) {
            self.held[place] = true;
        }
    }

    fn holding(&self, at: &At, oop: Oop) -> Holding {
        at.tables.holding(at.heap, oop, &self.units, self.holders)
    }

    /// The published contents of slot `i` of `holder`: an open attempt may have written there.
    fn contents(&self, heap: &Heap, holder: Oop, i: usize) -> Oop {
        match self.displaced.get(&(holder, i)) {
            Some(&(_, old)) => old,
            None => heap.slot(holder, i),
        }
    }

    /// Ephemerons that wait for `oop` hold what they keep now.
    fn release(&mut self, oop: Oop) {
        if !self.by_key.is_empty()
            && let Some(waiting) = self.by_key.remove(&oop)
        {
            self.released.extend(waiting);
        }
    }

    /// A member refers to `oop`, or it is the root, or something of the owner holds it.
    fn take_along(&mut self, at: &At, oop: Oop) -> Result<(), Violation> {
        if !oop.is_reference() || at.heap.is_reference_free(oop) || self.members.contains(oop) {
            return Ok(());
        }
        match judge_member(at.heap, at.tables, oop, &self.units, self.recipient)? {
            Member::Whole => self.look_behind(at, oop)?,
            // Where the owner's storage alone is looked through, nobody else can hold anything of the unit.
            Member::Theirs if self.holders == Holders::Everybody => {
                self.behind_theirs = true;
                self.keep(oop)?;
            }
            Member::Theirs => {}
            Member::Inside => {
                if self.members.add(oop)? {
                    self.release(oop);
                }
            }
        }
        Ok(())
    }

    /// Somebody holds `oop`, which is nobody's storage. Where everybody is asked, what the runtime has made is looked
    /// into, since somebody may still get something out of it: the unit in a message that waits, for example.
    /// Anything else matters only if the walk goes through shared storage too.
    fn look_behind(&mut self, at: &At, oop: Oop) -> Result<(), Violation> {
        if self.holders != Holders::Everybody
            || at.heap.is_reference_free(oop)
            || self.storage.contains(oop)
        {
            return Ok(());
        }
        if self.shared_too || is_made_by_the_runtime(at, oop) {
            self.keep(oop)?;
        }
        if self.shared_too
            && let Ok(class) = at.interp.class_of(at.heap, oop)
        {
            self.keep(class)?;
        }
        Ok(())
    }

    /// The owner holds `oop`. Of an environment it holds the object, and not what an activation that has ended held.
    fn hold(&mut self, at: &At, oop: Oop) -> Result<(), Refused> {
        if !oop.is_reference() || self.storage.contains(oop) {
            return Ok(());
        }
        match self.holding(at, oop) {
            Holding::Foreign => self.look_behind(at, oop)?,
            Holding::Member => {
                self.note_held(at, oop);
                self.take_along(at, oop).map_err(|violation| Refused {
                    violation,
                    member: Some(oop),
                })?;
            }
            Holding::Environment => {
                self.ended.add(oop)?;
            }
            Holding::Closure | Holding::Storage | Holding::Value => self.keep(oop)?,
        }
        Ok(())
    }

    /// Adds `oop` to the storage that the owner holds.
    fn keep(&mut self, oop: Oop) -> Result<(), Violation> {
        if self.storage.add(oop)? {
            self.release(oop);
        }
        Ok(())
    }

    /// Goes on with the decision for about [`step`](Self::step) slots; `true` once it has been made.
    fn step(&mut self, interp: &Interpreter, heap: &Heap) -> Result<bool, Refused> {
        self.refresh(heap);
        let at = &At {
            interp,
            heap,
            tables: &interp.authority.read(),
        };
        let mut budget = self.step;
        while budget > 0 && !self.lost {
            if self.phase == Phase::Weak {
                budget -= 1;
                if !self.judge_weak(at)? {
                    self.phase = Phase::Doubts;
                }
            } else if self.phase == Phase::Doubts {
                match self.doubts.next(&mut budget) {
                    Some((oop, from)) if !self.doubted => {
                        self.look_into_doubt(at, oop, from, &mut budget);
                    }
                    _ => return Ok(true),
                }
            } else if let Some((oop, from)) = self.members.next(&mut budget) {
                self.look_into_member(at, oop, from, &mut budget)
                    .map_err(|violation| Refused {
                        violation,
                        member: Some(oop).filter(|&oop| self.in_unit(at, oop)),
                    })?;
            } else if let Some(ephemeron) = self.released.pop() {
                self.look_into_released(at, ephemeron)?;
            } else {
                self.from_root.get_or_insert(self.members.order.len());
                if let Some(activation) = self.activations.pop() {
                    budget -= 1;
                    self.keep(activation)?;
                } else if let Some(oop) = self.owner_holds.pop() {
                    budget -= 1;
                    self.hold(at, oop)?;
                } else if let Some((oop, from)) = self.storage.next(&mut budget) {
                    self.look_into_storage(at, oop, from, &mut budget)?;
                } else if let Some((oop, from)) = self.ended.next(&mut budget) {
                    self.look_into_ended(at, oop, from, &mut budget)?;
                } else if !(self.others_activations.is_empty() && self.others_hold.is_empty()) {
                    self.beyond_owner = true;
                    self.activations.append(&mut self.others_activations);
                    self.owner_holds.append(&mut self.others_hold);
                } else if let Some((holder, i)) = self.untold.pop() {
                    budget -= 1;
                    self.follow_untold(at, holder, i)?;
                } else if let Some(&region) = self.maybe_held.last() {
                    budget -= 1;
                    self.hold_what_lies_in(at, region)?;
                } else {
                    self.phase = Phase::Weak;
                }
            }
        }
        Ok(false)
    }

    /// Takes the next object of `region`, the last of `maybe_held`, as held. After a collection it begins with the region
    /// again, and passes over what it has reached.
    fn hold_what_lies_in(&mut self, at: &At, region: RegionId) -> Result<(), Refused> {
        if !self
            .lying
            .as_ref()
            .is_some_and(|lying| lying.holds(at.heap))
        {
            let stretches = (at.tables.region_to_allocate_in(region)).and_then(|(_, it)| it);
            self.lying = stretches.and_then(|it| it.walk(at.heap));
        }
        let Some(lying) = &mut self.lying else {
            self.lost = true;
            return Ok(());
        };
        let next = lying.next(at.heap);
        self.gone_through += u64::from(next.is_some());
        match next {
            None => {
                self.maybe_held.pop();
                self.lying = None;
                let objects = std::mem::take(&mut self.gone_through);
                at.tables.note_gone_through(region, objects);
            }
            Some(oop) if at.tables.region_of_tag(at.heap.tag(oop)) != Some(region) => {}
            Some(oop) if self.reached(oop) => {}
            Some(oop) => {
                self.uncertain = true;
                self.hold(at, oop)?;
            }
        }
        Ok(())
    }

    /// Looks at the slots of the member `oop` from `from` on. A weak slot that designates something is noted. If
    /// that is an object of the unit or of its owner, both walks tell whether it is held. Any other is judged
    /// at the end like every outgoing reference, since the weak slot still yields it after the acceptance.
    fn look_into_member(
        &mut self,
        at: &At,
        oop: Oop,
        from: usize,
        budget: &mut usize,
    ) -> Result<(), Violation> {
        let format = at.heap.format(oop);
        if !format.holds_oops() {
            self.members.looked(0, 0);
            return Ok(());
        }
        let len = at.tables.boundary_kinds().judged_slots(at.heap, oop);
        if format == Format::Ephemeron && len > 0 {
            let key = at.heap.slot(oop, 0);
            if self.is_unreached(at.heap, key) {
                if self.is_told(at, key) {
                    self.wait_for(key, oop);
                } else {
                    self.untold.push((oop, 0));
                }
                self.members.looked(len, len);
                return Ok(());
            }
        }
        for i in self.members.paid(from, len, budget) {
            let referent = at.heap.slot(oop, i);
            if format != Format::Weak {
                self.take_along(at, referent)?;
            } else if !referent.is_reference() || referent == at.heap.nil() {
                continue;
            } else {
                self.sort_weak(at, (oop, i), referent);
            }
        }
        Ok(())
    }

    /// Whether the walks tell if somebody holds `oop`, which a slot designates that holds nothing: an object of the unit
    /// or of those whose storage is looked through. Where everybody's is, they tell it of a value too, if no
    /// shared storage can have it.
    fn is_told(&mut self, at: &At, oop: Oop) -> bool {
        let holding = self.holding(at, oop);
        self.shared_too
            || holding.is_exclusive()
            || (self.holders == Holders::Everybody
                && holding == Holding::Value
                && self.is_bound(at, oop))
    }

    /// Puts `slot`, a weak one that designates `referent`, where it is decided.
    fn sort_weak(&mut self, at: &At, slot: Weak, referent: Oop) {
        if self.is_told(at, referent) {
            self.weak.push(slot);
        } else if self.holders != Holders::Everybody || self.holding(at, referent) != Holding::Value
        {
            self.untold.push(slot);
        }
        // Otherwise it is a value that shared storage can have. It may go along, and it leads to nothing that may not.
    }

    /// Whether the value or read-only object `oop` leads to what somebody owns, or to what can't cross a boundary. No
    /// shared storage has such a one, since a store that would put it there is refused.
    fn is_bound(&mut self, at: &At, oop: Oop) -> bool {
        let (mut path, mut seen) = (Vec::new(), Vec::new());
        let mut next = Some(oop);
        loop {
            if let Some(oop) = next.take()
                && oop.is_reference()
                && oop != at.heap.nil()
                && !at.heap.is_reference_free(oop)
            {
                let holding = self.holding(at, oop);
                if holding.is_exclusive()
                    || self.bound.contains(oop)
                    || judge_member(at.heap, at.tables, oop, &self.units, self.recipient).is_err()
                {
                    // What was seen beside the path may lead there as well, by a way that wasn't gone to its end.
                    for &oop in &seen {
                        self.unbound.remove(oop);
                    }
                    for &(oop, _) in &path {
                        self.bound.insert(oop);
                    }
                    return true;
                }
                if holding == Holding::Value && self.unbound.insert(oop) {
                    seen.push(oop);
                    path.push((oop, 0));
                }
            }
            let Some((value, i)) = path.last_mut() else {
                return false;
            };
            let holds = at.heap.format(*value).holds_oops();
            if holds && *i < at.tables.boundary_kinds().judged_slots(at.heap, *value) {
                next = Some(at.heap.slot(*value, *i));
                *i += 1;
            } else {
                path.pop();
            }
        }
    }

    /// Goes on from what the weak slot `i` of `holder` designates as if it were held, or from what the ephemeron
    /// `holder` keeps.
    fn follow_untold(&mut self, at: &At, holder: Oop, i: usize) -> Result<(), Refused> {
        let referent = self.contents(at.heap, holder, i);
        if !referent.is_reference() || referent == at.heap.nil() {
            // A collection has cleared it meanwhile.
            return Ok(());
        }
        let certain = self.reached(referent);
        let found = |walk: &UnitWalk| {
            walk.members.order.len() + walk.storage.order.len() + walk.ended.order.len()
        };
        let before = found(self);
        let followed = if at.heap.format(holder) == Format::Ephemeron {
            self.look_into_released(at, holder)
        } else if self.members.contains(holder) {
            self.take_along(at, referent).map_err(|violation| Refused {
                violation,
                member: Some(holder),
            })
        } else {
            self.hold(at, referent)
        };
        // A shared object, which is what such a reference designates most of the time, leads to nothing.
        self.uncertain |= !certain && (followed.is_err() || found(self) > before);
        followed
    }

    fn wait_for(&mut self, key: Oop, ephemeron: Oop) {
        self.ephemerons.push(ephemeron);
        self.by_key.entry(key).or_default().push(ephemeron);
    }

    /// The key of `ephemeron` has been reached, so what it keeps is held like what any other object holds.
    fn look_into_released(&mut self, at: &At, ephemeron: Oop) -> Result<(), Refused> {
        let in_unit = self.members.contains(ephemeron);
        for i in 0..at.heap.len(ephemeron) {
            let referent = self.contents(at.heap, ephemeron, i);
            if in_unit {
                self.take_along(at, referent).map_err(|violation| Refused {
                    violation,
                    member: Some(ephemeron),
                })?;
            } else {
                self.hold(at, referent)?;
            }
        }
        Ok(())
    }

    /// Looks at what `oop`, storage of the owner or of anybody, holds, from slot `from` on.
    fn look_into_storage(
        &mut self,
        at: &At,
        oop: Oop,
        from: usize,
        budget: &mut usize,
    ) -> Result<(), Refused> {
        let heap = at.heap;
        let shared = self.holding(at, oop) == Holding::Foreign && at.heap.tag(oop) != Tag::RUNTIME;
        // In shared storage a weak slot keeps its object: a collection never clears one there.
        let format = match heap.format(oop) {
            Format::Weak | Format::Ephemeron if shared => Format::Pointers,
            format => format,
        };
        if !format.holds_oops() {
            self.storage.looked(0, 0);
            return Ok(());
        }
        if self.holding(at, oop) == Holding::Closure && at.interp.is_runtime_closure(heap, oop) {
            self.storage.looked(0, 0);
            return self.look_into_closure(at, oop, budget);
        }
        let len = at.tables.boundary_kinds().judged_slots(heap, oop);
        if format == Format::Ephemeron && len > 0 {
            let key = self.contents(heap, oop, 0);
            if self.is_unreached(heap, key) {
                self.note_held(at, key);
                if self.is_told(at, key) {
                    self.wait_for(key, oop);
                } else {
                    self.untold.push((oop, 0));
                }
                self.storage.looked(len, len);
                return Ok(());
            }
        }
        for i in self.storage.paid(from, len, budget) {
            let referent = self.contents(heap, oop, i);
            if format == Format::Weak && referent.is_reference() {
                let holding = self.holding(at, referent);
                // A shared object leads to nothing that is left out, but can be the key of a cleared ephemeron.
                let matters = holding != Holding::Foreign
                    || (self.shared_too && !heap.is_reference_free(referent));
                if !self.note(at, referent, holding, (oop, i)) && matters {
                    self.sort_weak(at, (oop, i), referent);
                }
                continue;
            }
            self.hold(at, referent)?;
        }
        Ok(())
    }

    /// Notes `slot` of the owner's, which holds nothing, if `referent`, what it designates, is an object of a unit or the
    /// owner's alone.
    fn note(&mut self, at: &At, referent: Oop, holding: Holding, slot: Weak) -> bool {
        if holding == Holding::Member {
            self.note_held(at, referent);
        }
        if holding.is_exclusive() {
            self.weak.push(slot);
        }
        holding.is_exclusive()
    }

    /// A block of the owner holds what it has captured (§4.12.4). The contexts that it was made in lead to the
    /// other variables of activations that may have ended, and a block that doesn't use its receiver holds none.
    fn look_into_closure(&mut self, at: &At, oop: Oop, budget: &mut usize) -> Result<(), Refused> {
        let outer = self.contents(at.heap, oop, block_closure::OUTER_CONTEXT);
        let Some(captured) = captured_by(at.interp, at.heap, oop) else {
            // It doesn't tell, so everything that it can reach counts.
            self.hold(at, self.contents(at.heap, oop, block_closure::RECEIVER))?;
            for context in contexts_from(at.interp, at.heap, outer) {
                self.keep(context)?;
            }
            return Ok(());
        };
        *budget = budget.saturating_sub(captured.variables.len());
        for (context, slot) in captured.variables {
            self.hold(at, self.contents(at.heap, context, slot))?;
        }
        let receiver = self.contents(at.heap, oop, block_closure::RECEIVER);
        if captured.uses_receiver {
            self.hold(at, receiver)?;
        } else if receiver.is_reference() {
            let holding = self.holding(at, receiver);
            self.note(at, receiver, holding, (oop, block_closure::RECEIVER));
        }
        self.hold(at, outer)
    }

    /// Looks at the slots of `oop`, the environment of an activation that has ended. Of what no block has captured it
    /// holds nothing that a program could reach. So they are noted like weak references, and a unit that has gone is
    /// not kept in memory by its old owner's blocks.
    fn look_into_ended(
        &mut self,
        at: &At,
        oop: Oop,
        from: usize,
        budget: &mut usize,
    ) -> Result<(), Refused> {
        let len = at.heap.len(oop);
        for i in self.ended.paid(from, len, budget) {
            let referent = self.contents(at.heap, oop, i);
            if matches!(
                i,
                environment::PROCESS | environment::CODE | environment::VIEW
            ) || !referent.is_reference()
            {
                continue;
            }
            match self.holding(at, referent) {
                // It can be the key of a cleared ephemeron.
                Holding::Foreign if self.shared_too && !at.heap.is_reference_free(referent) => {
                    self.weak.push((oop, i));
                }
                Holding::Foreign => {}
                Holding::Environment => self.hold(at, referent)?,
                // Nobody but this variable loses a value or a read-only object by it.
                Holding::Value => self.weak.push((oop, i)),
                holding => {
                    self.note(at, referent, holding, (oop, i));
                }
            }
        }
        Ok(())
    }

    /// Decides about the next slot that holds nothing, once both walks are through; `false` when there is none
    /// left. One of the unit is cleared if nobody has reached what it designates, and if the owner has, that is
    /// judged like what any other reference designates. One of the owner is cleared if it designates an object
    /// of the unit that nobody has reached. If it designates such an object of the owner, it may stay, unless a
    /// walk from there leads to what is left out.
    fn judge_weak(&mut self, at: &At) -> Result<bool, Refused> {
        if let Some(range) = self.ranges.pop() {
            if let Some(object) = covered_by_range(at.heap, range)
                && self.is_unreached(at.heap, object)
            {
                self.end_doubted.push(range);
                self.doubts.add(object)?;
            }
            return Ok(true);
        }
        let (holder, slot) = match self.weak.pop() {
            Some((holder, i)) => (holder, Some(i)),
            None => match self.ephemerons.pop() {
                Some(ephemeron) => (ephemeron, None),
                None => return Ok(false),
            },
        };
        let referent = self.contents(at.heap, holder, slot.unwrap_or(0));
        if !referent.is_reference() || referent == at.heap.nil() {
            // A collection has cleared it meanwhile.
            return Ok(true);
        }
        let of_unit = self.in_unit(at, holder);
        if self.holding(at, holder) == Holding::Foreign {
            // What shared storage has leads to nothing that is left out.
            return Ok(true);
        }
        if self.reached(referent) {
            if of_unit && !self.members.contains(referent) {
                // All that it leads to has been reached with it, so nothing that was decided here changes.
                self.take_along(at, referent)?;
                self.phase = Phase::Members;
            }
            return Ok(true);
        }
        let left_out = of_unit || self.in_unit(at, referent);
        if of_unit && !self.in_unit(at, referent) {
            self.gone.add(referent)?;
        }
        match (slot, left_out) {
            (Some(i), true) => self.clear.push((holder, i)),
            (None, true) => self.clear_whole.push(holder),
            (Some(i), false) => self.clear_doubted.push((holder, i)),
            (None, false) => {
                self.clear_doubted_whole.push(holder);
                for i in 1..at.heap.len(holder) {
                    self.doubt(at, self.contents(at.heap, holder, i));
                }
            }
        }
        if !left_out {
            self.doubts.add(referent)?;
        }
        Ok(true)
    }

    /// Something that the owner doesn't hold leads to `oop`. If that is a member that goes, the owner can still get a
    /// reference to it afterwards.
    fn doubt(&mut self, at: &At, oop: Oop) {
        if !oop.is_reference() {
            return;
        }
        if self.reached(oop) {
            self.note_held(at, oop);
            return;
        }
        match self.holding(at, oop) {
            Holding::Foreign if !self.shared_too || at.heap.is_reference_free(oop) => {}
            Holding::Member => self.doubted = true,
            // Without room for the walk the references are cleared, as a collection could do at any time.
            _ => self.doubted |= self.doubts.add(oop).is_err(),
        }
    }

    fn look_into_doubt(&mut self, at: &At, oop: Oop, from: usize, budget: &mut usize) {
        self.doubted |= self.gone.contains(oop);
        if !at.heap.format(oop).holds_oops() {
            self.doubts.looked(0, 0);
            return;
        }
        let len = at.tables.boundary_kinds().judged_slots(at.heap, oop);
        for i in self.doubts.paid(from, len, budget) {
            self.doubt(at, self.contents(at.heap, oop, i));
        }
    }
}

/// Whether `oop` is a message, a future or the like, out of which somebody may still get something.
fn is_made_by_the_runtime(at: &At, oop: Oop) -> bool {
    at.heap.tag(oop) == Tag::RUNTIME
        && !at.tables.boundary_kinds().is_class_object(at.heap, oop)
        && at.heap.format(oop) != Format::Bytes
}

/// What a closure has captured.
struct Captured {
    /// Each variable by the context that it lives in, and its slot there.
    variables: Vec<(Oop, usize)>,
    uses_receiver: bool,
}

/// What the closure `oop` has captured, by its manifest; `None` where it doesn't tell.
fn captured_by(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<Captured> {
    let captures = capture::captures(interp, heap, oop).ok()?;
    let place = |(level, index)| capture::captured_place(interp, heap, oop, level, index).ok();
    Some(Captured {
        variables: captures
            .bindings
            .into_iter()
            .map(place)
            .collect::<Option<_>>()?,
        uses_receiver: captures.uses_receiver,
    })
}

/// The context `outer` and those around it.
fn contexts_from(interp: &Interpreter, heap: &Heap, outer: Oop) -> Vec<Oop> {
    let is_context = |&oop: &Oop| interp.is_environment(heap, oop);
    std::iter::successors(Some(outer).filter(is_context), |&oop| {
        rt_slot(heap, oop, environment::OUTER)
            .ok()
            .filter(is_context)
    })
    .collect()
}

impl Interpreter {
    /// Whether others than `process`, or the actor whose turn it runs, can hold an object of its `region`: where
    /// an earlier owner may have kept an alias, where the process is a structured child that has linked storage
    /// of its own in its invoker's (ADR-018 A9.1), and while children of it run, which can hold what they have
    /// read in storage that it has lent them. So can the log of an open attempt, but no transfer is accepted in
    /// one today (§16.6).
    fn others_can_hold(&self, process: &Process, region: RegionId, after: Afterwards) -> bool {
        let default = process.authority.default.and_then(|lease| lease.sub);
        let told = {
            let tables = self.authority.read();
            tables.region(region).is_none_or(|r| r.held_outside)
                || default.is_some_and(|sub| tables.default_has_escaped(sub))
        };
        told || (after == Afterwards::GoesOn
            && (process.attempt.is_some()
                || process
                    .open_operations()
                    .any(|scope| self.ledger.unfinished_and_kept(scope, |_| ()))))
    }

    /// Decides whether the units of `regions` may go from `process` to `recipient` together (§4.17.4), and keeps
    /// what the acceptance has to clear for [`leave_out`](Self::leave_out). Their roots are in the scratch slots
    /// from `roots` on. Otherwise it answers why not, and nothing has changed. A GC point: no oop lives in a Rust
    /// local across it.
    pub(crate) fn judge_units(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: usize,
        regions: &[RegionId],
        recipient: Receiving,
        after: Afterwards,
    ) -> Result<(), String> {
        self.unit_walks.clear();
        if regions.is_empty() {
            return Ok(());
        }
        let roots = roots..roots + regions.len();
        for &root in &self.scratch[roots.clone()] {
            // ADR-037 C.4: what crosses escapes first, with everything that it refers to.
            heap.local_escape(root);
        }
        let units = Units::from(regions);
        let outcome = self.judge_together(heap, process, &roots, regions, &units, recipient, after);
        #[cfg(feature = "heap-verify")]
        self.assert_everybody_agrees(heap, process, &roots, &units, recipient, after, &outcome);
        outcome
    }

    /// Judges the units in the cheapest way that can decide. `units` has the same regions as `regions`, which are in the order
    /// of their roots.
    #[allow(clippy::too_many_arguments)]
    fn judge_together(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: &Range<usize>,
        regions: &[RegionId],
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
    ) -> Result<(), String> {
        let others = (regions.iter()).any(|&r| self.others_can_hold(process, r, after));
        let owner = Principal::of(&process.authority).domain();
        let mut besides = self.authority.read().regions_held_outside(owner, units);
        // A process that ends holds nothing, and if nobody else does, what the roots reach decides.
        if others || after == Afterwards::GoesOn || !besides.is_empty() {
            let mut look = self.all_regions_may_go(heap, process, roots, regions, units, recipient);
            // With a young space of each process's own, children allocate there, where no walk finds their objects. If
            // nobody else can hold anything of this unit, what follows decides without stopping the others.
            if others && look == Look::Unknown && !heap.low_latency() {
                self.find_regions_again(heap, process, &besides);
                look = self.all_regions_may_go(heap, process, roots, regions, units, recipient);
            }
            if look == Look::MayGo {
                // Nobody has asked who holds what.
                let held = vec![true; units.regions().len()].into();
                (self.unit_walks).push(UnitWalk::decided(units.clone(), recipient, held));
                return Ok(());
            }
        }
        if !others {
            self.ask_if_it_pays(heap, process, &mut besides);
            match self.walk_units(heap, process, roots, units, recipient, after, besides) {
                // It hangs on something that others may hold, or nobody.
                Err((_, true)) => {}
                judged => return judged.map_err(|(why, _)| why),
            }
        }
        self.walk_everywhere(heap, process, roots, units, recipient, after)
    }

    /// Decides by the storage of the owner alone; `besides` are its other regions that had another owner before. With the reason of a refusal it answers whether that may hang on
    /// something that nobody holds.
    #[allow(clippy::too_many_arguments)]
    fn walk_units(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: &Range<usize>,
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
        besides: Vec<RegionId>,
    ) -> Result<(), (String, bool)> {
        let owner = Holders::Owner {
            domain: Principal::of(&process.authority).domain(),
            default: process.authority.default.and_then(|lease| lease.sub),
        };
        let mut walk = UnitWalk::new(units.clone(), recipient, owner);
        {
            let at = &At {
                interp: self,
                heap,
                tables: &self.authority.read(),
            };
            for &root in &self.scratch[roots.clone()] {
                if let Err(violation) = walk.take_along(at, root) {
                    return Err((violation.describe().to_owned(), false));
                }
            }
        }
        // Found before the first stop, and looked into after what the roots reach.
        self.held_by_owner(heap, process, after, &mut walk);
        walk.maybe_held = besides;
        let mut found_again = false;
        loop {
            self.authority.give_way();
            match walk.step(self, heap) {
                Ok(true) => break,
                Ok(false) if walk.lost => {
                    // Everybody is asked about the unit if the objects have moved once more, or can't be found.
                    if found_again {
                        return Err((String::new(), true));
                    }
                    (found_again, walk.lost) = (true, false);
                    let mut regions = std::mem::take(&mut walk.maybe_held);
                    self.unit_walks.push(walk);
                    // The others have to stand still anyway. What nobody but the owner can get at needs no search.
                    self.ask_about(heap, process, &mut regions);
                    let found = regions.is_empty() || !heap.low_latency();
                    if found && !regions.is_empty() {
                        self.find_regions_again(heap, process, &regions);
                    }
                    walk = self.unit_walks.pop().expect("pushed above");
                    if !found {
                        return Err((String::new(), true));
                    }
                    walk.maybe_held = regions;
                    continue;
                }
                Ok(false) => {}
                Err(refused) => {
                    return Err((self.why_refused(heap, &walk, &refused), walk.uncertain));
                }
            }
            // A run that forces collections forces one here, where another worker's could be.
            let forced = heap.gc_stress_every() != 0;
            if forced || heap.attention() != 0 {
                self.unit_walks.push(walk);
                process.authority.flush();
                let mut roots: [&mut dyn Roots; 2] = [process, self];
                if forced {
                    heap.collect(&mut roots);
                } else {
                    heap.safepoint(&mut roots);
                }
                walk = self.unit_walks.pop().expect("pushed above");
            }
        }
        self.unit_walks.push(walk);
        Ok(())
    }

    /// Gives `walk` what the owner of the unit holds directly: the process that goes on, and the state of the
    /// actor whose turn it runs or has run. And the registered footprints of its other regions, which hold
    /// nothing, but yield what they cover to whoever has a descriptor.
    fn held_by_owner(
        &self,
        heap: &Heap,
        process: &Process,
        after: Afterwards,
        walk: &mut UnitWalk,
    ) {
        let (activations, held) = (&mut walk.activations, &mut walk.owner_holds);
        if after == Afterwards::GoesOn {
            process.for_each_held(&mut |what| self.sort_held(heap, what, activations, held));
            for scope in process.open_operations() {
                self.ledger
                    .unfinished_and_kept(scope, |handle| held.push(handle));
            }
        }
        if let Some(actor) = process.authority.actor {
            self.ledger
                .with_actor(actor, |record| self.held_by_actor(heap, record, held));
        }
        held.retain(|oop| oop.is_reference());
        activations.retain(|oop| oop.is_reference());
        let ends = after == Afterwards::Ends && process.authority.actor.is_none();
        if ends && walk.holders != Holders::Everybody {
            return;
        }
        let regions = {
            let tables = self.authority.read();
            tables.registered_regions(walk.holders, &walk.units)
        };
        self.add_registered(heap, &regions, walk);
    }

    /// Gives `walk` the registered ranges of `regions`, and the members of their registered subregions.
    fn add_registered(&self, heap: &Heap, regions: &[RegionId], walk: &mut UnitWalk) {
        for what in regions.iter().flat_map(|&r| registered(self, heap, r)) {
            match what {
                Registered::Range(descriptor) => walk.ranges.push(descriptor),
                Registered::Members(members) => walk
                    .weak
                    .extend((0..heap.len(members)).map(|i| (members, i))),
            }
        }
    }

    /// What an actor holds (§4.12.4): its receiver, its policy, the bindings of its environment, and the messages that wait for
    /// it. What its creator has offered for the environment, an Array of odd length (`prim_spawn`), is no holder: nobody gets
    /// a value out of it who hasn't got it already.
    ///
    /// Both use it, the walk that asks an owner what it holds and the one that asks everybody else. So there is no second list in
    /// which something could be missing, and a new field of the record has to be given its place here.
    fn held_by_actor(&self, heap: &Heap, record: &ActorRecord, held: &mut Vec<Oop>) {
        let ActorRecord {
            reference,
            name,
            behaviour,
            reporter,
            environment,
            queue,
            active,
            // No references, and the processes of the senders that wait hold what they send themselves.
            state: _,
            initialized: _,
            regions: _,
            capacity: _,
            admission: _,
            pool: _,
            band: _,
            spawner: _,
            reporter_named: _,
            pending: _,
            handed: _,
            turns: _,
            failures: _,
            discarded: _,
            reports_dropped: _,
            holds: _,
        } = record;
        held.extend([*behaviour, *reporter, *name]);
        if environment.is_reference()
            && *environment != heap.nil()
            && heap.len(*environment).is_multiple_of(2)
        {
            held.push(*environment);
        }
        // A message is nobody's storage, and the walks of an owner don't look into it. So what it carries is named too.
        for queued in queue {
            held.push(queued.message);
            held.extend((0..heap.len(queued.message)).map(|i| heap.slot(queued.message, i)));
        }
        // A message that waits holds its target, and a turn can ask for its actor.
        if active.is_some() || !queue.is_empty() {
            held.push(*reference);
        }
        // The message of the active turn is asked for where the turn runs: that holds the arguments as long as it needs them.
    }

    /// Puts `what` into the one of the two lists that it belongs to.
    fn sort_held(&self, heap: &Heap, what: Held, activations: &mut Vec<Oop>, held: &mut Vec<Oop>) {
        match what {
            Held::Object(oop) | Held::Any(oop) => held.push(oop),
            Held::Activation(context) => activations.push(context),
            Held::Environment { closure, .. } if self.is_runtime_closure(heap, closure) => {
                held.push(closure);
            }
            Held::Environment { outer, .. } => activations.extend(contexts_from(self, heap, outer)),
            Held::Displaced { .. } | Held::Tentative(_) => {}
        }
    }

    /// The text of the refusal. For an object that the root doesn't reach it says that its owner holds it, since
    /// a program that looks right is refused on its account, and what to do.
    fn why_refused(&self, heap: &Heap, walk: &UnitWalk, refused: &Refused) -> String {
        let why = refused.violation.describe();
        let held = !walk.uncertain && walk.from_root.is_some_and(|n| walk.members.at >= n);
        let what = match refused.member {
            Some(member) if held => self.class_name_of(heap, member),
            _ => return why.to_owned(),
        };
        if walk.beyond_owner {
            return format!(
                "an object of the unit that its root does not reach cannot go along, and somebody other than its \
                 owner still holds it, an instance of {what}: a process or an actor that had the unit before, for \
                 example. It has to let go of it first. The reason: {why}"
            );
        }
        if walk.behind_theirs {
            return format!(
                "an object of the unit cannot go along, an instance of {what}: its owner still holds it, or the unit leads to \
                 it through an object that the receiving actor owns already. The reason: {why}"
            );
        }
        format!(
            "an object of the unit that its root does not reach cannot go along, and its owner still holds it, \
             an instance of {what}: let go of it first (a variable holds its object until it is assigned or its \
             method returns), or make it outside the unit's region. The reason: {why}"
        )
    }

    /// All the units that [`judge_units`](Self::judge_units) has judged last have changed their owner: whatever it has
    /// found nobody to hold is left out, and nothing yields it from here on. Called before anybody else can reach them.
    /// Allocates nothing in the heap, and is no GC point.
    pub(crate) fn leave_out(&mut self, heap: &Heap) {
        let Some(walk) = self.unit_walks.pop() else {
            debug_assert!(
                false,
                "units change their owner after they have been judged"
            );
            return;
        };
        for (&region, &held) in walk.units.regions().iter().zip(&walk.held) {
            if walk.decided || held {
                self.authority.note_held_outside(region, held);
            }
        }
        if !walk.decided {
            self.clear_left_out(heap, walk);
        }
    }

    /// Nothing else than the members is in the regions from now on, as far as anybody can tell. So the next transfer needs
    /// no more than a look at them, though what was left behind still lies there.
    fn note_members(&self, heap: &Heap, walk: &mut UnitWalk) {
        walk.refresh(heap);
        let tables = self.authority.read();
        let mut members = vec![Vec::new(); walk.units.regions().len()];
        for &oop in &walk.members.order {
            let region = tables.region_of_tag(heap.tag(oop));
            if let Some(place) = region.and_then(|region| walk.units.position(region)) {
                members[place].push(oop);
            }
        }
        for (&region, members) in walk.units.regions().iter().zip(&mut members) {
            if let Some((_, Some(stretches))) = tables.region_to_allocate_in(region) {
                heap.note_all(stretches, members);
            }
        }
    }

    /// Clears what yields an object that `walk` has found nobody to hold.
    fn clear_left_out(&mut self, heap: &Heap, mut walk: UnitWalk) {
        if walk.doubted {
            walk.clear.append(&mut walk.clear_doubted);
            walk.clear_whole.append(&mut walk.clear_doubted_whole);
            for &range in &walk.end_doubted {
                end_range(self, heap, range);
            }
        }
        self.note_members(heap, &mut walk);
        let nil = heap.nil();
        let ephemerons = (walk.clear_whole.iter())
            .flat_map(|&ephemeron| (0..heap.len(ephemeron)).map(move |i| (ephemeron, i)));
        for (holder, i) in walk.clear.iter().copied().chain(ephemerons) {
            // What an open attempt has written there is its own. The old contents have been taken out of its log.
            if !walk.displaced.contains_key(&(holder, i)) {
                heap.set_slot(holder, i, nil);
            }
        }
        // The registration of a range ends with its object, as if that had been collected. A subregion goes on
        // with the members that it has left.
        let regions = walk.units.regions().to_vec();
        for what in regions
            .iter()
            .flat_map(|&region| registered(self, heap, region))
        {
            // Only here the index is asked once more, and a region without a registration doesn't need it.
            walk.refresh(heap);
            match what {
                Registered::Range(range) => {
                    if covered_by_range(heap, range).is_some_and(|o| !walk.members.contains(o)) {
                        end_range(self, heap, range);
                    }
                }
                Registered::Members(members) => {
                    for i in 0..heap.len(members) {
                        if walk.is_unreached(heap, heap.slot(members, i)) {
                            heap.set_slot(members, i, nil);
                        }
                    }
                }
            }
        }
    }
}
