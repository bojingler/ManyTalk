//! The **regions of the units that a collection of results was handed over with** (§11.9.3, §4.17.5; ADR-018
//! F.5): what `Array >> regionAt:` answers from.
//!
//! The result of `parallelCollectTransfer:` is an ordinary `Array`, and the association of its positions with
//! the regions is no part of it: no store changes it, and a copy has none. So it stands here, under the
//! collection, which is held weakly and found by its identity hash. It names regions by their numbers, which
//! are never given again, and holds nothing of theirs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mt_authority::{Domain, RegionId};
use mt_core::Oop;
use mt_heap::SharedHeap;

use crate::lock;
use crate::non_resumable::{WeakTable, places_for};

/// The regions of one handoff, in the order of the results.
#[derive(Debug)]
pub(crate) struct Regions {
    /// The domain that has received the units.
    pub(crate) recipient: Domain,
    pub(crate) regions: Box<[RegionId]>,
}

/// The collections in a weak table, which is filled from the first place on, with what belongs to each
/// beside it.
///
/// Only a collection moves or clears an entry, with the world stopped, and none stops it while a worker holds
/// the lock: nobody waits for a safepoint in here. A full table is replaced by one with room for three times
/// as many as live, so it grows with what lives.
#[derive(Debug)]
pub(crate) struct HandedOff {
    table: WeakTable,
    places: Mutex<Places>,
}

#[derive(Debug, Default)]
struct Places {
    /// How many have been given out.
    taken: usize,
    /// Those of the collections with each identity hash.
    of: HashMap<u32, Vec<(usize, Arc<Regions>)>>,
}

impl HandedOff {
    pub(crate) fn new() -> HandedOff {
        let handed_off = HandedOff {
            table: WeakTable::new(),
            places: Mutex::default(),
        };
        // A lazily initialised std lock is touched here, never first inside a settlement.
        drop(lock(&handed_off.places));
        handed_off
    }

    /// Notes `regions` for `collection`, a new one, or answers how many places a new table needs.
    pub(crate) fn insert(
        &self,
        heap: &SharedHeap,
        collection: Oop,
        regions: &Arc<Regions>,
    ) -> Result<(), usize> {
        let mut places = lock(&self.places);
        let table = self.table.get();
        if table.is_null() || places.taken == heap.len(table) {
            return Err(places_for(places.live(heap, table)));
        }
        let place = places.taken;
        heap.set_slot(table, place, collection);
        places.taken += 1;
        let hash = heap.ident_hash(collection);
        (places.of.entry(hash).or_default()).push((place, Arc::clone(regions)));
        Ok(())
    }

    /// Installs `table`, a fresh weak object of the length that [`insert`](Self::insert) asked for, with the
    /// collections that live; not when it is too small for them by now, or when the current one has room
    /// again.
    pub(crate) fn replace(&self, heap: &SharedHeap, table: Oop) {
        let mut places = lock(&self.places);
        let old = self.table.get();
        let room = !old.is_null() && places.taken < heap.len(old);
        if room || places.live(heap, old) >= heap.len(table) {
            return;
        }
        let nil = heap.nil();
        let mut now = Places::default();
        for (&hash, before) in &places.of {
            for (place, regions) in before {
                let collection = heap.slot(old, *place);
                if collection != nil {
                    heap.set_slot(table, now.taken, collection);
                    (now.of.entry(hash).or_default()).push((now.taken, Arc::clone(regions)));
                    now.taken += 1;
                }
            }
        }
        *places = now;
        self.table.install(table);
    }

    /// The regions noted for `collection`, if it is the result of a handoff.
    pub(crate) fn of(&self, heap: &SharedHeap, collection: Oop) -> Option<Arc<Regions>> {
        let places = lock(&self.places);
        let table = self.table.get();
        (places.of.get(&heap.ident_hash(collection))?.iter())
            .find(|(place, _)| heap.slot(table, *place) == collection)
            .map(|(_, regions)| Arc::clone(regions))
    }

    /// Visits the table, not its entries ([`WeakTable::trace`]).
    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.table.trace(visitor);
    }
}

impl Places {
    /// How many of the collections in `table` live.
    fn live(&self, heap: &SharedHeap, table: Oop) -> usize {
        let nil = heap.nil();
        (self.of.values().flatten())
            .filter(|(place, _)| heap.slot(table, *place) != nil)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{ClassIndex, Format, Tag};
    use mt_heap::{AllocRequest, Compaction, Heap, HeapConfig, Roots, Visit};

    use super::*;

    /// A worker's objects, and the table as the world traces it.
    struct Held<'a>(Vec<Oop>, &'a HandedOff);

    impl Roots for Held<'_> {
        fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.0.trace(visit, visitor);
            self.1.trace(visitor);
        }
    }

    fn some_class() -> ClassIndex {
        ClassIndex::new(2).unwrap()
    }

    /// A collection handed over with `regions`, recorded as `Interpreter::record_weakly` does it, and held.
    fn hand_over(all: &HandedOff, heap: &mut Heap, held: &mut Held, regions: &[u64]) {
        let collection = heap
            .alloc_with(&mut [held], AllocRequest::pointers(some_class(), 1))
            .unwrap();
        held.0.push(collection);
        let regions = Arc::new(Regions {
            recipient: Domain::Process(7),
            regions: regions.iter().map(|&r| RegionId(r)).collect(),
        });
        while let Err(places) = all.insert(heap, *held.0.last().unwrap(), &regions) {
            let request =
                AllocRequest::new(some_class(), Format::Weak, places).with_tag(Tag::RUNTIME);
            let table = heap.alloc_with(&mut [held], request).unwrap();
            all.replace(heap, table);
        }
    }

    #[test]
    fn a_collection_keeps_its_regions_wherever_it_moves_and_the_table_grows_with_what_lives() {
        for compaction in [Compaction::Auto, Compaction::Always] {
            let all = HandedOff::new();
            let mut heap = Heap::new(HeapConfig {
                initial_words: 1 << 18,
                max_words: 1 << 24,
                compaction,
                ..HeapConfig::default()
            });
            let nil = heap
                .alloc_with(&mut [], AllocRequest::pointers(some_class(), 1))
                .unwrap();
            heap.set_nil(nil);
            let mut held = Held(Vec::new(), &all);
            for i in 0..300 {
                hand_over(&all, &mut heap, &mut held, &[i, i + 1_000]);
            }
            // Every third one lives on; many more come and go.
            held.0 = held.0.iter().copied().step_by(3).collect();
            for round in 0..20 {
                heap.collect(&mut [&mut held]);
                let kept = held.0.len();
                for _ in 0..200 {
                    hand_over(&all, &mut heap, &mut held, &[9_999]);
                }
                held.0.truncate(kept);
                assert_eq!(kept, 100, "round {round}");
            }
            heap.collect(&mut [&mut held]);
            for (i, &collection) in held.0.iter().enumerate() {
                let noted = all.of(&heap, collection).expect("noted");
                let first = 3 * i as u64;
                assert_eq!(*noted.regions, [RegionId(first), RegionId(first + 1_000)]);
                assert_eq!(noted.recipient, Domain::Process(7));
            }
            let places = heap.len(all.table.get());
            assert!(places <= 4_096, "{places} places for 100 that live");
            let other = heap
                .alloc_with(&mut [&mut held], AllocRequest::pointers(some_class(), 1))
                .unwrap();
            assert!(all.of(&heap, other).is_none(), "another object");
        }
    }
}
