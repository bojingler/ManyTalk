//! The **descriptors of the footprints of shared storages**, held weakly, each under the manager of its
//! storage (ADR-018 G.3 and its amendment on what a descriptor holds): what a retirement batch has to
//! find when managers have ended (§4.14.4).
//!
//! The control of a region lists its registrations. That of a shared storage is held by the program alone,
//! so no list of these is sure to be left. A batch runs on one worker and without a safepoint, so its work
//! has to grow with what has ended: it looks at what the ended managers have had described, however much
//! the others keep.

use std::collections::HashMap;
use std::sync::Mutex;

use mt_authority::Domain;
use mt_core::Oop;
use mt_heap::SharedHeap;

use crate::lock;
use crate::non_resumable::{WeakTable, places_for};

/// The descriptors in a weak table, which is filled from the first place on, with the places of each
/// manager's beside it.
///
/// Only a collection moves or clears an entry, with the world stopped, and none stops it while a worker
/// holds the lock: nobody waits for a safepoint in here. A place is given out once, so one that a manager
/// has holds its descriptor or, once that has died, `nil`. A full table is replaced by one with room for
/// three times as many as live, so the places, and the lists of them, grow with what lives and not with
/// what has ever been described.
#[derive(Debug)]
pub(crate) struct StorageDescriptors {
    table: WeakTable,
    places: Mutex<Places>,
}

#[derive(Debug, Default)]
struct Places {
    /// How many have been given out.
    taken: usize,
    /// Those of each manager that has not been taken out.
    of: HashMap<Domain, Vec<usize>>,
}

impl StorageDescriptors {
    pub(crate) fn new() -> StorageDescriptors {
        let descriptors = StorageDescriptors {
            table: WeakTable::new(),
            places: Mutex::default(),
        };
        // A lazily initialised std lock is touched here, never first inside a settlement.
        drop(lock(&descriptors.places));
        descriptors
    }

    /// Adds `descriptor`, a new one of a storage that `manager` manages, or answers how many places a new
    /// table needs.
    pub(crate) fn insert(
        &self,
        heap: &SharedHeap,
        descriptor: Oop,
        manager: Domain,
    ) -> Result<(), usize> {
        let mut places = lock(&self.places);
        let table = self.table.get();
        if table.is_null() || places.taken == heap.len(table) {
            return Err(places_for(places.live(heap, table)));
        }
        let place = places.taken;
        heap.set_slot(table, place, descriptor);
        places.taken += 1;
        places.of.entry(manager).or_default().push(place);
        Ok(())
    }

    /// Installs `table`, a fresh weak object of the length that [`insert`](Self::insert) asked for, with the
    /// descriptors that live; not when it is too small for them by now, or when the current one has room
    /// again.
    pub(crate) fn replace(&self, heap: &SharedHeap, table: Oop) {
        let mut places = lock(&self.places);
        let old = self.table.get();
        let room = !old.is_null() && places.taken < heap.len(old);
        if room || places.live(heap, old) >= heap.len(table) {
            return;
        }
        let mut taken = 0;
        let mut of = HashMap::new();
        for (&manager, before) in &places.of {
            let first = taken;
            for descriptor in entries(heap, old, before) {
                heap.set_slot(table, taken, descriptor);
                taken += 1;
            }
            if taken > first {
                of.insert(manager, (first..taken).collect());
            }
        }
        *places = Places { taken, of };
        self.table.install(table);
    }

    /// Takes out what is recorded for `manager` and calls `f` for each descriptor that no collection has
    /// cleared. Answers how many places it looked at: one for each of the manager's descriptors, those among
    /// them that have died since the table was last replaced.
    pub(crate) fn take(&self, heap: &SharedHeap, manager: Domain, f: impl FnMut(Oop)) -> usize {
        let mut places = lock(&self.places);
        let of = places.of.remove(&manager).unwrap_or_default();
        entries(heap, self.table.get(), &of).for_each(f);
        of.len()
    }

    /// Visits the table, not its entries ([`WeakTable::trace`]).
    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.table.trace(visitor);
    }
}

impl Places {
    /// How many of the managers' descriptors in `table` live.
    fn live(&self, heap: &SharedHeap, table: Oop) -> usize {
        (self.of.values())
            .map(|of| entries(heap, table, of).count())
            .sum()
    }
}

/// The descriptors at `places` of `table` that no collection has cleared.
fn entries<'a>(
    heap: &'a SharedHeap,
    table: Oop,
    places: &'a [usize],
) -> impl Iterator<Item = Oop> + 'a {
    let nil = heap.nil();
    (places.iter())
        .map(move |&place| heap.slot(table, place))
        .filter(move |&entry| entry != nil)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use mt_core::{ClassIndex, Format, Tag, WorkerId};
    use mt_heap::{AllocRequest, Compaction, Heap, HeapConfig, Roots, Visit};

    use super::*;

    /// A worker's objects, and for one of the workers the table, as the world traces it.
    struct Held<'a> {
        oops: Vec<Oop>,
        descriptors: Option<&'a StorageDescriptors>,
    }

    impl Roots for Held<'_> {
        fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.oops.trace(visit, visitor);
            if let Some(descriptors) = self.descriptors {
                descriptors.trace(visitor);
            }
        }
    }

    fn heap(workers: u32, compaction: Compaction) -> Heap {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 18,
            max_words: 1 << 24,
            workers,
            compaction,
            ..HeapConfig::default()
        });
        let nil = heap
            .alloc_with(&mut [], AllocRequest::pointers(some_class(), 1))
            .unwrap();
        heap.set_nil(nil);
        heap
    }

    /// A class none of these tests looks at.
    fn some_class() -> ClassIndex {
        ClassIndex::new(2).unwrap()
    }

    /// An object that stands for a descriptor of `manager`'s, whose number it has, recorded as
    /// `Interpreter::record_weakly` does it, and held.
    fn describe(all: &StorageDescriptors, heap: &mut Heap, held: &mut Held, manager: u64) {
        let descriptor = heap
            .alloc_with(&mut [held], AllocRequest::pointers(some_class(), 1))
            .unwrap();
        heap.set_slot(descriptor, 0, number(manager));
        held.oops.push(descriptor);
        while let Err(places) =
            all.insert(heap, *held.oops.last().unwrap(), Domain::Process(manager))
        {
            let request =
                AllocRequest::new(some_class(), Format::Weak, places).with_tag(Tag::RUNTIME);
            let table = heap.alloc_with(&mut [held], request).unwrap();
            all.replace(heap, table);
        }
    }

    fn number(manager: u64) -> Oop {
        Oop::small_integer(manager as i64).unwrap()
    }

    /// What [`StorageDescriptors::take`] answers and gives for `manager`.
    fn taken(all: &StorageDescriptors, heap: &Heap, manager: u64) -> (usize, Vec<Oop>) {
        let mut found = Vec::new();
        let looked = all.take(heap, Domain::Process(manager), |d| found.push(d));
        (looked, found)
    }

    #[test]
    fn a_manager_takes_its_own_however_many_the_others_keep() {
        for compaction in [Compaction::Auto, Compaction::Always] {
            for kept in [1, 1_000, 40_000] {
                let all = StorageDescriptors::new();
                let mut heap = heap(1, compaction);
                let mut held = Held {
                    oops: Vec::new(),
                    descriptors: Some(&all),
                };
                assert_eq!(taken(&all, &heap, 1), (0, Vec::new()), "before the first");
                for _ in 0..kept {
                    describe(&all, &mut heap, &mut held, 1);
                }
                for (manager, own) in [(2, 1), (3, 300)] {
                    for _ in 0..own {
                        describe(&all, &mut heap, &mut held, manager);
                    }
                    heap.collect(&mut [&mut held]);
                    let expected = held.oops[held.oops.len() - own..].to_vec();
                    assert_eq!(taken(&all, &heap, manager), (own, expected));
                    assert_eq!(taken(&all, &heap, manager), (0, Vec::new()), "once");
                }
                let expected = held.oops[..kept].to_vec();
                assert_eq!(taken(&all, &heap, 1), (kept, expected));
            }
        }
    }

    #[test]
    fn the_places_grow_with_what_lives() {
        // One manager that never ends has 100,000 described and keeps ten; others come and go.
        let all = StorageDescriptors::new();
        let mut heap = heap(1, Compaction::Auto);
        let mut held = Held {
            oops: Vec::new(),
            descriptors: Some(&all),
        };
        for i in 0..100_000 {
            describe(&all, &mut heap, &mut held, if i % 2 == 0 { 1 } else { i });
            held.oops.truncate(10);
            if i % 100 == 99 {
                heap.collect(&mut [&mut held]);
            }
        }
        assert!(heap.len(all.table.get()) <= 1024);
        assert!(lock(&all.places).of.len() <= 1024);
        let (looked, found) = taken(&all, &heap, 1);
        assert!(looked <= 1024, "{looked}");
        assert!(found.len() >= 5, "the first ten, every second its");
    }

    #[test]
    fn each_worker_finds_its_own_while_everything_moves() {
        // Four workers have descriptors recorded for managers of their own, drop some and end the managers,
        // while collections move everything and the table is replaced.
        const WORKERS: u32 = 4;
        const MANAGERS: u64 = 400;
        for compaction in [Compaction::Auto, Compaction::Always] {
            let all = StorageDescriptors::new();
            let mut first = heap(WORKERS, compaction);
            first.set_gc_stress_every(997);
            let shared = Arc::clone(first.shared());
            let found = AtomicUsize::new(0);
            let work = |heap: &mut Heap, worker: u64| {
                let mut held = Held {
                    oops: Vec::new(),
                    descriptors: (worker == 0).then_some(&all),
                };
                for i in 0..MANAGERS {
                    // Two at a time, so that a list has places between those of others.
                    let managers = [1, 2].map(|which| 10 * i + 2 * worker + which);
                    for each in 0..20 {
                        describe(&all, heap, &mut held, managers[each % 2]);
                        heap.safepoint(&mut [&mut held]);
                    }
                    held.oops.truncate(10);
                    heap.safepoint(&mut [&mut held]);
                    for manager in managers {
                        let (looked, of) = taken(&all, heap, manager);
                        assert!(looked <= 10, "{looked}");
                        assert!(of.iter().all(|&d| heap.slot(d, 0) == number(manager)));
                        let own =
                            (held.oops.iter()).filter(|&&d| heap.slot(d, 0) == number(manager));
                        assert!(own.clone().count() == 5 && own.clone().all(|d| of.contains(d)));
                        found.fetch_add(of.len(), Ordering::Relaxed);
                    }
                    held.oops.clear();
                }
            };
            // Attached before a worker leads a round (`SharedHeap::attach`). Worker 0 holds the table,
            // so it stays until the others are gone.
            let others: Vec<Heap> = (1..WORKERS).map(|w| shared.attach(WorkerId(w))).collect();
            let running = AtomicUsize::new(others.len());
            std::thread::scope(|threads| {
                for (i, mut heap) in others.into_iter().enumerate() {
                    let (work, running) = (&work, &running);
                    threads.spawn(move || {
                        work(&mut heap, i as u64 + 1);
                        drop(heap);
                        running.fetch_sub(1, Ordering::Release);
                    });
                }
                work(&mut first, 0);
                let mut held = Held {
                    oops: Vec::new(),
                    descriptors: Some(&all),
                };
                while running.load(Ordering::Acquire) > 0 {
                    first.safepoint(&mut [&mut held]);
                    std::thread::yield_now();
                }
            });
            assert!(first.stats().collections > 10);
            assert!(found.load(Ordering::Relaxed) >= 10 * WORKERS as usize * MANAGERS as usize);
            assert!(lock(&all.places).of.is_empty(), "{compaction:?}");
        }
    }
}
