//! **Where somebody other than the owner may hold an object of the unit** (§4.17.4, "What an acceptance must
//! learn", the third row; ADR-011's amendment of that name): an earlier owner that has kept an alias, the invoker
//! in whose storage a callback has linked its own, a child that still runs.
//!
//! Most of the time everything that lies in the region may go, and nobody has to be asked
//! ([`crate::unit_region`]). After a collection, or where children have allocated there, one walk through the heap
//! finds the objects of every sealed region again ([`Interpreter::find_regions_again`]), and the next units need
//! none.
//!
//! Otherwise the world stops, and the walk of [`unit_members`](super) goes through what everybody holds: every
//! process, as others may see it (in a transaction by its state at the entry), every actor by its record, and
//! what the runtime keeps to deliver. Shared storage needs no look, since nothing that somebody owns gets there.
//! What an open attempt has written counts by what was there before.
//!
//! Shared storage is looked through as well if a refusal hangs on an object that it can have, the key of an
//! ephemeron for example ([`Interpreter::ask_everybody`]). Then the walk begins at the globals too.
//!
//! What nobody holds is left out in the same stop, and not only at the acceptance: once the others go on, a weak
//! reference could yield it. To a program that looks like a collection, also if the transfer is refused after
//! all. An open attempt that has read such an object runs again.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use mt_authority::Domain;
use mt_core::ActorId;
use mt_heap::Stretches;

use super::*;

/// How many slots a step of a walk in a stop looks at: there is nobody to let go on.
const ALL: usize = usize::MAX / 2;

/// The stops in which a transfer has looked through the heap or through what everybody holds
/// (`RuntimeDiagnostics transferStops`). A program that meets a long one finds its reason here.
#[derive(Debug, Default)]
pub(crate) struct TransferStops {
    count: AtomicU64,
    total_micros: AtomicU64,
    longest_micros: AtomicU64,
    /// How many objects the last question about received regions has gone through ([`Interpreter::ask_if_it_pays`]).
    asked: AtomicU64,
    #[cfg(feature = "heap-verify")]
    turns: AtomicU64,
}

/// A transfer asks everybody about its owner's other regions once the owner has gone through this many times as many objects
/// there as the question may take, with so many for the stop itself.
const PAYS: u64 = 10;
const STOP: u64 = 1000;

/// Whether `MANYTALK_TRANSFER_ASKS` says `always` or `never`, in the build that compares every decision: the same program has to come to
/// the same decisions with both.
#[cfg(feature = "heap-verify")]
fn asks_by_order() -> Option<bool> {
    static ORDER: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *ORDER.get_or_init(
        || match std::env::var("MANYTALK_TRANSFER_ASKS").as_deref() {
            Ok("always") => Some(true),
            Ok("never") => Some(false),
            _ => None,
        },
    )
}

impl TransferStops {
    /// One that has begun then, and ends now.
    fn note(&self, begun: Instant) {
        let micros = u64::try_from(begun.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.count.fetch_add(1, Relaxed);
        self.total_micros.fetch_add(micros, Relaxed);
        self.longest_micros.fetch_max(micros, Relaxed);
    }

    /// How many there were, what they took together and the longest, in microseconds.
    pub(crate) fn read(&self) -> [u64; 3] {
        [&self.count, &self.total_micros, &self.longest_micros].map(|n| n.load(Relaxed))
    }
}

/// Tells whether something leads to an object of the unit that nobody holds.
struct LeftOut<'a> {
    at: At<'a>,
    walk: &'a UnitWalk,
    /// What leads to none.
    clean: Addresses,
}

impl LeftOut<'_> {
    fn reached_from(&mut self, from: Reached) -> bool {
        let heap = self.at.heap;
        let mut pending = vec![match from {
            Reached::Object(oop) => oop,
            Reached::Slot(oop, slot) => heap.slot(oop, slot),
            Reached::Operation(scope) => {
                let mut has = Vec::new();
                (self.at.interp.ledger)
                    .with_scope_mut(scope, |record| record.trace(&mut |oop| has.push(*oop)));
                return has
                    .into_iter()
                    .any(|oop| self.reached_from(Reached::Object(oop)));
            }
        }];
        let mut seen = Vec::new();
        while let Some(oop) = pending.pop() {
            // What somebody holds leads to what is held. That a slot of it has been written in an attempt is asked
            // for by itself.
            if !self.walk.is_unreached(heap, oop) || !self.clean.insert(oop) {
                continue;
            }
            seen.push(oop);
            let walk = self.walk;
            // What was cleared outside the unit is as good as left out (§28.4), and so is what the weak references have
            // designated that were cleared with it.
            let cleared = walk.gone.contains(oop) || (walk.doubted && walk.doubts.contains(oop));
            match walk.holding(&self.at, oop) {
                Holding::Foreign if !cleared && !walk.shared_too => {}
                holding if cleared || holding == Holding::Member => {
                    seen.iter().for_each(|oop| {
                        self.clean.remove(*oop);
                    });
                    return true;
                }
                _ if heap.format(oop).holds_oops() => {
                    let len = self.at.tables.boundary_kinds().judged_slots(heap, oop);
                    pending.extend((0..len).map(|i| heap.slot(oop, i)));
                }
                _ => {}
            }
        }
        false
    }
}

impl Interpreter {
    /// Decides about `units` with their roots in the scratch slots `roots` by what everybody holds, and
    /// leaves out what nobody does. A GC point.
    pub(super) fn walk_everywhere(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: &Range<usize>,
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
    ) -> Result<(), String> {
        #[cfg(feature = "heap-verify")]
        {
            self.everybody_decided = true;
        }
        let stop = self.stop_world(heap, process);
        let begun = Instant::now();
        let (walk, refused) = self.ask_everybody(&stop, process, roots, units, recipient, after);
        let judged = match refused {
            Some(refused) => Err(self.why_refused(&stop, &walk, &refused)),
            None => {
                self.recall_attempts(&stop, &walk);
                let held = walk.held.clone();
                self.clear_left_out(&stop, walk);
                (self.unit_walks).push(UnitWalk::decided(units.clone(), recipient, held));
                Ok(())
            }
        };
        self.world.transfer_stops.note(begun);
        judged
    }

    /// The walk from the roots and from what everybody holds, and why the units can't go, if so. Changes nothing.
    ///
    /// Most of the time everybody's own storage tells enough. But a weak reference can designate something that
    /// shared storage has too, like the key of an ephemeron, and a refusal can hang on whether somebody holds it.
    /// Then the walk begins again and goes through shared storage as well.
    fn ask_everybody(
        &mut self,
        stop: &WorldStop<'_>,
        process: &Process,
        roots: &Range<usize>,
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
    ) -> (UnitWalk, Option<Refused>) {
        let mut asked = None;
        for shared_too in [false, true] {
            let (walk, refused) =
                self.ask(stop, process, roots, units, recipient, after, shared_too);
            let told = refused.is_none() || !walk.uncertain;
            asked = Some((walk, refused));
            if told {
                break;
            }
        }
        asked.expect("asked at least once")
    }

    #[allow(clippy::too_many_arguments)]
    fn ask(
        &mut self,
        stop: &WorldStop<'_>,
        process: &Process,
        roots: &Range<usize>,
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
        shared_too: bool,
    ) -> (UnitWalk, Option<Refused>) {
        let mut walk = UnitWalk::new(units.clone(), recipient, Holders::Everybody);
        walk.step = ALL;
        walk.shared_too = shared_too;
        self.held_by_others(stop, &mut walk, None);
        if shared_too {
            // The globals, and with them the classes.
            walk.others_hold.push(self.special);
        }
        let begun = {
            let at = &At {
                interp: self,
                heap: stop,
                tables: &self.authority.read(),
            };
            (self.scratch[roots.clone()].iter()).try_for_each(|&root| walk.take_along(at, root))
        };
        self.held_by_owner(stop, process, after, &mut walk);
        let refused = match begun {
            Err(violation) => Some(violation.into()),
            Ok(()) => loop {
                match walk.step(self, stop) {
                    Ok(true) => break None,
                    Ok(false) => {}
                    Err(refused) => break Some(refused),
                }
            },
        };
        (walk, refused)
    }

    /// Asks everybody about `regions`, of `process` or its actor, which had another owner before, and takes out those of
    /// which nobody else can get at an object any more. All others stand still for that. So it is done only once the owner
    /// has spent much more on going through these regions itself. Without it, an actor that receives one unit after the other
    /// would go through all of them for each unit of its own, until a collection comes. A GC point.
    pub(super) fn ask_if_it_pays(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        regions: &mut Vec<RegionId>,
    ) {
        let asked = self.world.transfer_stops.asked.load(Relaxed);
        let pays = self.authority.read().gone_through(regions) >= PAYS * (STOP + asked);
        // No decision depends on when this is. So the build that compares every decision asks one time in four, in no order.
        #[cfg(feature = "heap-verify")]
        let pays = {
            let count = self.world.transfer_stops.turns.fetch_add(1, Relaxed);
            let one_in_four = count.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 62 == 0;
            !regions.is_empty() && asks_by_order().unwrap_or(pays || one_in_four)
        };
        if pays {
            self.ask_about(heap, process, regions);
        }
    }

    /// The question itself. A GC point, with every other process standing still.
    pub(super) fn ask_about(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        regions: &mut Vec<RegionId>,
    ) {
        let authority = Arc::clone(&self.authority);
        let stop = self.stop_world(heap, process);
        let begun = Instant::now();
        #[cfg(feature = "heap-verify")]
        self.assert_every_root_is_named(&stop, process);
        let (reached, objects) = self.reached_by_others(&stop, process, regions);
        let mut tables = authority.write();
        regions.retain(|region| {
            let somebody = reached.as_ref().is_none_or(|r| r.contains(region));
            tables.note_asked(*region, somebody);
            somebody
        });
        drop(tables);
        let stops = &self.world.transfer_stops;
        stops.asked.store(objects, Relaxed);
        stops.note(begun);
    }

    /// Those of `regions`, of `process` or its actor, of which anybody else can get at an object, and how many objects it took
    /// to find out. Whatever leads there counts, whether it holds anything or not: weak references, the variables of
    /// activations that have ended, and what an open attempt has displaced and what it has written. So does an object of
    /// somebody else's that only `process` has a reference to ([`kept_by_the_owner`](Self::kept_by_the_owner)). `None`
    /// without room for the walk.
    fn reached_by_others(
        &mut self,
        stop: &WorldStop<'_>,
        process: &Process,
        regions: &[RegionId],
    ) -> (Option<HashSet<RegionId>>, u64) {
        let owner = Principal::of(&process.authority).domain();
        let mut from = UnitWalk::new(regions[0].into(), owner.into(), Holders::Everybody);
        self.held_by_others(stop, &mut from, process.authority.actor);
        let tables = self.authority.read();
        let theirs = |r: &RegionId| tables.region(*r).is_some_and(|r| r.domain != owner);
        let registered: Vec<_> = (tables
            .registered_regions(Holders::Everybody, &regions[0].into()))
        .into_iter()
        .filter(theirs)
        .collect();
        drop(tables);
        self.add_registered(stop, &registered, &mut from);

        let tables = self.authority.read();
        let at = At {
            interp: self,
            heap: stop,
            tables: &tables,
        };
        let covered = (from.ranges.iter()).filter_map(|&range| covered_by_range(stop, range));
        let members = (from.weak.iter()).map(|&(holder, i)| stop.slot(holder, i));
        let old = from.displaced.values().map(|&(_, old)| old);
        let begin = (from.others_activations.iter().copied())
            .chain(from.others_hold.iter().copied())
            .chain(covered)
            .chain(members)
            .chain(old);
        let (mut found, mut reached) = (Found::default(), HashSet::new());
        let (kept, own) = self.kept_by_the_owner(&at, process, owner);
        let looked_at = own.order.len() as u64;
        let Some(kept) = kept else {
            return (None, looked_at);
        };
        for oop in begin.chain(kept) {
            if oop.is_reference() && found.add(oop).is_err() {
                return (None, looked_at + found.order.len() as u64);
            }
        }
        let mut next = 0;
        while let Some(&oop) = found.order.get(next) {
            next += 1;
            let region = tables.region_of_tag(stop.tag(oop));
            reached.extend(region.filter(|region| regions.contains(region)));
            if from.holding(&at, oop) == Holding::Foreign && !is_made_by_the_runtime(&at, oop)
                || !stop.format(oop).holds_oops()
            {
                continue;
            }
            for i in 0..stop.len(oop) {
                let referent = stop.slot(oop, i);
                if referent.is_reference() && found.add(referent).is_err() {
                    return (None, looked_at + next as u64);
                }
            }
        }
        (Some(reached), looked_at + next as u64)
    }

    /// Compares the two lists that every question begins with, what others hold and what `process` and its actor hold, with the
    /// collector's own list of what the runtime keeps. A root of the collector that leads to anybody's storage has to be in one of
    /// them. So a holder that nobody has thought of stops the program, and isn't taken for nobody.
    ///
    /// What it can't see:
    ///
    /// - what the processes themselves say ([`Process::for_each_held`], beside the collector's list there), since they hold less than
    ///   the collector keeps (§4.12.4);
    /// - the weak tables of the runtime, out of which nobody gets a reference;
    /// - each interpreter's own roots ([`Interpreter`]'s `trace` beside its `held`): the scratch holder, what an export keeps, and
    ///   the walks of units themselves;
    /// - the authority's tables: the targets of live grants, and the queues of those who wait for access.
    #[cfg(feature = "heap-verify")]
    fn assert_every_root_is_named(&mut self, stop: &WorldStop<'_>, process: &Process) {
        let owner = Principal::of(&process.authority).domain();
        let mut names = UnitWalk::new(RegionId(0).into(), owner.into(), Holders::Everybody);
        self.held_by_others(stop, &mut names, process.authority.actor);
        self.held_by_owner(stop, process, Afterwards::GoesOn, &mut names);
        let old = names.displaced.values().map(|&(_, old)| old);
        let mut named: HashSet<Oop> = (names.activations.iter().copied())
            .chain(names.owner_holds.iter().copied())
            .chain(names.others_activations.iter().copied())
            .chain(names.others_hold.iter().copied())
            .chain(old)
            .collect();
        // What a creator offers an actor to declare is no holder (`held_by_actor`).
        (self.ledger).each_actor(&mut |_, record| {
            named.insert(record.environment);
        });
        let mut roots = Vec::new();
        (self.world).trace(Visit::Read, &mut |oop| roots.push((*oop, "the world")));
        (self.ledger).trace_roots(&mut |oop| roots.push((*oop, "the ledger")));
        let tables = self.authority.read();
        let at = At {
            interp: self,
            heap: stop,
            tables: &tables,
        };
        let (mut seen, mut next) = (HashSet::new(), 0);
        while let Some(&(oop, by)) = roots.get(next) {
            next += 1;
            if !oop.is_reference() || named.contains(&oop) || !seen.insert(oop) {
                continue;
            }
            let region = tables.region_of_tag(stop.tag(oop));
            let domain = region.and_then(|r| tables.region(r)).map(|r| r.domain);
            assert!(
                !matches!(domain, Some(Domain::Process(_) | Domain::Actor(_))),
                "{by} keeps {oop:?}, an object of {domain:?}, and no list of what somebody holds names it"
            );
            // Further on by way of the runtime's own objects, like a message with its arguments. Its weak tables hold nothing, and
            // nobody gets a reference out of them: they answer whether something is in there.
            let weak = matches!(stop.format(oop), Format::Weak | Format::Ephemeron);
            if is_made_by_the_runtime(&at, oop) && stop.format(oop).holds_oops() && !weak {
                roots.extend((0..stop.len(oop)).map(|i| (stop.slot(oop, i), by)));
            }
        }
    }

    /// The objects in the storage of others that `process` or its actor, `owner`, has references to, and what it has gone
    /// through to find them: something that was its own before (§15.11.4). Such an object may hold one of the owner's regions, from the
    /// time when that was the other's, and the other need not hold the object any more. But if the owner sends it back to the
    /// other, or in a unit, the other gets there by it. `None` without room for the walk.
    fn kept_by_the_owner(
        &self,
        at: &At<'_>,
        process: &Process,
        owner: Domain,
    ) -> (Option<Vec<Oop>>, Found) {
        let (mut kept, mut found) = (Vec::new(), Found::default());
        if !at.tables.others_are_held_outside(owner) {
            return (Some(kept), found);
        }
        let mut own = UnitWalk::new(RegionId(0).into(), owner.into(), Holders::Everybody);
        self.held_by_owner(at.heap, process, Afterwards::GoesOn, &mut own);
        let begin = own.activations.iter().chain(&own.owner_holds).copied();
        let mut room = begin
            .filter(|oop| oop.is_reference())
            .all(|oop| found.add(oop).is_ok());
        let mut next = 0;
        while room && let Some(&oop) = found.order.get(next) {
            next += 1;
            let region = at.tables.region_of_tag(at.heap.tag(oop));
            let domain = region.and_then(|r| at.tables.region(r)).map(|r| r.domain);
            let others = domain.is_some_and(|domain| {
                domain != owner && domain != Domain::Shared && domain != Domain::Runtime
            });
            if others {
                kept.push(oop);
                continue;
            }
            if domain != Some(owner)
                && own.holding(at, oop) == Holding::Foreign
                && !is_made_by_the_runtime(at, oop)
                || !at.heap.format(oop).holds_oops()
            {
                continue;
            }
            for i in 0..at.heap.len(oop) {
                let referent = at.heap.slot(oop, i);
                room &= !referent.is_reference() || found.add(referent).is_ok();
            }
        }
        (room.then_some(kept), found)
    }

    /// Gives `walk` what everybody but the process that transfers holds, and the actor `but`, and what open attempts have
    /// displaced.
    fn held_by_others(&mut self, stop: &WorldStop<'_>, walk: &mut UnitWalk, but: Option<ActorId>) {
        let (activations, held) = (&mut walk.others_activations, &mut walk.others_hold);
        let displaced = &mut walk.displaced;
        let mut tentative = HashSet::new();
        // The processes that this worker steps itself, and the embedder's handles.
        let mut mine = Vec::new();
        self.held_by_host(&mut |what| mine.push(what));
        let this = &*self;
        let mut sort = |what: Held| match what {
            Held::Any(oop) if this.is_runtime_context(stop, oop) => activations.push(oop),
            Held::Displaced {
                object,
                slot,
                old,
                attempt,
            } => {
                let entry = displaced.entry((object, slot)).or_insert((attempt, old));
                if attempt < entry.0 {
                    *entry = (attempt, old);
                }
            }
            Held::Tentative(scope) => {
                tentative.insert(scope);
            }
            what => this.sort_held(stop, what, activations, held),
        };
        mine.into_iter().for_each(&mut sort);
        stop.each_lent(&mut |roots| roots.held(&mut sort));
        self.sched.each_parked(&mut |p| p.held(&mut sort));
        self.world.held(&mut sort);
        // Every process has said by now which operations are tentative.
        let mut kept = Vec::new();
        self.ledger
            .each_held(&tentative, &mut |oop| kept.push(*oop));
        held.extend(kept);
        self.ledger.each_actor(&mut |id, record| {
            if Some(id) == but {
                return;
            }
            self.held_by_actor(stop, record, held);
            held.extend(record.active.as_ref().map(|active| active.message));
        });
        held.retain(|oop| oop.is_reference());
        activations.retain(|oop| oop.is_reference());
    }

    /// Has every open attempt run again that has an object which `walk` leaves out.
    fn recall_attempts(&self, stop: &WorldStop<'_>, walk: &UnitWalk) {
        let tables = self.authority.read();
        let mut left_out = LeftOut {
            at: At {
                interp: self,
                heap: stop,
                tables: &tables,
            },
            walk,
            clean: Addresses::default(),
        };
        let nil = stop.nil();
        let mut reaches = |from| left_out.reached_from(from);
        stop.each_lent(&mut |roots| roots.recall(nil, &mut reaches));
        self.sched.each_parked(&mut |p| p.recall(nil, &mut reaches));
    }

    /// Goes through the heap and finds the objects of every sealed region and of `besides`, regions of `process` itself,
    /// which is in no attempt and has no children there. So they can be looked at again
    /// ([`Interpreter::whole_region_may_go`]). A GC point.
    pub(super) fn find_regions_again(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        besides: &[RegionId],
    ) {
        self.unit_finds += 1;
        let authority = Arc::clone(&self.authority);
        let stop = self.stop_world(heap, process);
        let begun = Instant::now();
        let tables = authority.read();
        let mut sealed = tables.sealed_stretches();
        for &region in besides {
            if let Some((_, Some(stretches))) = tables.region_to_allocate_in(region)
                && !tables.region_has_grants(region)
            {
                sealed.insert(region, stretches.as_ref());
            }
        }
        let all: Vec<&Stretches> = sealed.values().copied().collect();
        // Objects of one region lie side by side as a rule, and most objects are in none of these.
        let mut last = (Tag::RUNTIME, None);
        stop.find_again(&all, |tag| {
            if tag.0 < Tag::FIRST_SUBDIVISION {
                return None;
            }
            if tag != last.0 {
                let region = tables.region_of_tag(tag);
                last = (tag, region.and_then(|region| sealed.get(&region).copied()));
            }
            last.1
        });
        self.world.transfer_stops.note(begun);
    }

    /// How many walks through the heap have found regions again, on this worker.
    #[doc(hidden)]
    pub fn unit_finds(&self) -> u64 {
        self.unit_finds
    }

    /// Compares a decision that one owner's storage or the region alone has given with the one by what everybody
    /// holds.
    #[cfg(feature = "heap-verify")]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn assert_everybody_agrees(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        roots: &Range<usize>,
        units: &Units,
        recipient: Receiving,
        after: Afterwards,
        outcome: &Result<(), String>,
    ) {
        // Everybody has decided already, and may have let go or come to hold something since.
        if std::mem::take(&mut self.everybody_decided) {
            return;
        }
        let stop = self.stop_world(heap, process);
        let (_, refused) = self.ask_everybody(&stop, process, roots, units, recipient, after);
        assert!(
            outcome.is_ok() == refused.is_none(),
            "{units:?} by their owner alone: {outcome:?}, by everybody: {}",
            refused.map_or("they may go", |r| r.violation.describe())
        );
    }
}
