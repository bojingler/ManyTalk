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

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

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
    /// Decides about the unit of `region` with the root in the scratch slot `root` by what everybody holds, and
    /// leaves out what nobody does. A GC point.
    pub(super) fn walk_everywhere(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        root: usize,
        region: RegionId,
        recipient: Domain,
        after: Afterwards,
    ) -> Result<(), String> {
        let stop = self.stop_world(heap, process);
        let begun = Instant::now();
        let (walk, refused) = self.ask_everybody(&stop, process, root, region, recipient, after);
        let judged = match refused {
            Some(refused) => Err(self.why_refused(&stop, &walk, &refused)),
            None => {
                self.recall_attempts(&stop, &walk);
                let held = walk.held;
                self.clear_left_out(&stop, walk);
                (self.unit_walks).push(UnitWalk::decided(region, recipient, held));
                Ok(())
            }
        };
        self.world.transfer_stops.note(begun);
        judged
    }

    /// The walk from the root and from what everybody holds, and why the unit can't go, if so. Changes nothing.
    ///
    /// Most of the time everybody's own storage tells enough. But a weak reference can designate something that
    /// shared storage has too, like the key of an ephemeron, and a refusal can hang on whether somebody holds it.
    /// Then the walk begins again and goes through shared storage as well.
    fn ask_everybody(
        &mut self,
        stop: &WorldStop<'_>,
        process: &Process,
        root: usize,
        region: RegionId,
        recipient: Domain,
        after: Afterwards,
    ) -> (UnitWalk, Option<Refused>) {
        let mut asked = None;
        for shared_too in [false, true] {
            let (walk, refused) =
                self.ask(stop, process, root, region, recipient, after, shared_too);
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
        root: usize,
        region: RegionId,
        recipient: Domain,
        after: Afterwards,
        shared_too: bool,
    ) -> (UnitWalk, Option<Refused>) {
        let mut walk = UnitWalk::new(region, recipient, Holders::Everybody);
        walk.step = ALL;
        walk.shared_too = shared_too;
        self.held_by_others(stop, &mut walk);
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
            walk.take_along(at, self.scratch[root])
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

    /// Gives `walk` what everybody but the process that transfers holds, and what open attempts have displaced.
    fn held_by_others(&mut self, stop: &WorldStop<'_>, walk: &mut UnitWalk) {
        let (activations, held) = (&mut walk.others_activations, &mut walk.others_hold);
        let displaced = &mut walk.displaced;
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
            what => this.sort_held(stop, what, activations, held),
        };
        mine.into_iter().for_each(&mut sort);
        stop.each_lent(&mut |roots| roots.held(&mut sort));
        self.sched.each_parked(&mut |p| p.held(&mut sort));
        self.world.held(&mut sort);
        self.ledger
            .trace_all_but_actors(&mut |oop| sort(Held::Object(*oop)));
        self.ledger.each_actor(&mut |record| {
            self.held_by_actor(stop, record, held);
            let messages = record.queue.iter().map(|queued| queued.message);
            held.extend(messages.chain(record.active.as_ref().map(|active| active.message)));
            // A message that waits holds its target, and a turn can ask for its actor.
            if record.active.is_some() || !record.queue.is_empty() {
                held.push(record.reference);
            }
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
        root: usize,
        region: RegionId,
        recipient: Domain,
        after: Afterwards,
        outcome: &Result<(), String>,
    ) {
        let stop = self.stop_world(heap, process);
        let (_, refused) = self.ask_everybody(&stop, process, root, region, recipient, after);
        assert!(
            outcome.is_ok() == refused.is_none(),
            "the unit of {region:?} by its owner alone: {outcome:?}, by everybody: {}",
            refused.map_or("it may go", |r| r.violation.describe())
        );
    }
}
