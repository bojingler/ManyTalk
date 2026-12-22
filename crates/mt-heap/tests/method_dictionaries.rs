//! The hashed method dictionaries (`mt_heap::method_dictionary`; ADR-039 F's forcing tests of
//! slice WS-M1): every test completes its selectors with hashes it chooses, so that clusters,
//! equal hashes and sequences that wrap around the arrays' end arise at any size and in any
//! corpus. The runtime's own installs, removals and lookups over a kernel image are
//! `mt-interp`'s `tests/image.rs`.

use std::collections::HashMap;

use mt_core::layout::{class_object, method_dictionary};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::method_dictionary::{
    Inserted, MIN_CAPACITY, Malformed, MethodDictionary, capacity_for, has_room, lookup,
    shrunk_capacity,
};
use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, ImageError, ImageMeta, RootSet, mix64};

const BASE_A: u64 = 0x0000_1000_0000_0000;
const BASE_B: u64 = 0x0000_7F00_0000_0000;
const W0: WorkerId = WorkerId(0);

fn heap() -> Heap {
    Heap::new(HeapConfig {
        base: BASE_A,
        initial_words: 1 << 16,
        max_words: 1 << 24,
        ..HeapConfig::default()
    })
}

/// The classes of the tests' heaps: Array, Symbol, CompiledMethod and the class under test, whose
/// record names the class object [`World::new`] makes.
const ARRAY: u32 = 1;
const SYMBOL: u32 = 2;
const METHOD: u32 = 3;
const TESTED: u32 = 4;

fn class(i: u32) -> ClassIndex {
    ClassIndex::new(i).unwrap()
}

/// splitmix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// A heap with one class whose dictionary the test drives as the runtime does: grown before an
/// entry without room, shrunk after a removal that asks for it. Root 0 is the class object, root
/// `1 + 2i` selector `i` and root `2 + 2i` its method.
struct World {
    heap: Heap,
    roots: RootSet,
    /// Entries a growth or a shrinking moved, and how often one happened.
    moved: usize,
    rehashes: usize,
}

impl World {
    fn new() -> World {
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(ARRAY), 0))
            .unwrap();
        heap.set_nil(nil);
        for (format, branch) in [
            (Format::Pointers, Branch::Identity),
            (Format::Pointers, Branch::Identity),
            (Format::Bytes, Branch::Value),
            (Format::CompiledCode, Branch::Identity),
            (Format::Pointers, Branch::Identity),
        ] {
            heap.classes_mut()
                .define(ClassRecord {
                    name_symbol: Oop::NULL,
                    class_object: Oop::NULL,
                    format,
                    branch,
                    instance_size: 0,
                    superclass: None,
                    descriptor: None,
                })
                .unwrap();
        }
        let object = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(ARRAY), class_object::SLOT_COUNT)
                    .with_tag(Tag::RUNTIME),
            )
            .unwrap();
        roots.push(object);
        let mut world = World {
            heap,
            roots,
            moved: 0,
            rehashes: 0,
        };
        world.set_class_object(TESTED, object);
        let dictionary = world.array(method_dictionary::SLOT_COUNT);
        world.roots.push(dictionary);
        for slot in [method_dictionary::SELECTORS, method_dictionary::METHODS] {
            let array = world.array(MIN_CAPACITY);
            world.heap.set_slot(world.roots[1], slot, array);
        }
        world.heap.set_slot(
            world.roots[1],
            method_dictionary::SIZE,
            Oop::small_integer(0).unwrap(),
        );
        let dictionary = world.roots.pop().unwrap();
        world
            .heap
            .set_slot(world.roots[0], class_object::METHOD_DICTIONARY, dictionary);
        world
    }

    /// Makes `object` the class object of the class `index`, `Oop::NULL` for none.
    fn set_class_object(&mut self, index: u32, object: Oop) {
        let mut record = self.heap.classes().get(class(index)).unwrap();
        record.class_object = object;
        self.heap.classes_mut().set(class(index), record).unwrap();
    }

    fn array(&mut self, len: usize) -> Oop {
        let request = AllocRequest::pointers(class(ARRAY), len).with_tag(Tag::RUNTIME);
        self.heap.alloc(W0, &mut self.roots, request).unwrap()
    }

    /// Makes one selector for each hash, a completed Symbol whose identity hash is that hash, and
    /// a method for it.
    fn selectors(&mut self, hashes: &[u32]) {
        for (i, hash) in hashes.iter().enumerate() {
            let request = AllocRequest::bytes(class(SYMBOL), 8).in_branch(Branch::Value);
            let selector = self.heap.alloc(W0, &mut self.roots, request).unwrap();
            self.heap.set_bytes(selector, &(i as u64).to_le_bytes());
            self.heap.complete_value(selector, *hash).unwrap();
            self.roots.push(selector);
            let request =
                AllocRequest::new(class(METHOD), Format::CompiledCode, 1).with_tag(Tag::RUNTIME);
            let method = self.heap.alloc(W0, &mut self.roots, request).unwrap();
            self.heap
                .set_slot(method, 0, Oop::small_integer(i as i64).unwrap());
            self.roots.push(method);
        }
    }

    fn selector(&self, i: usize) -> Oop {
        self.roots[1 + 2 * i]
    }

    fn method(&self, i: usize) -> Oop {
        self.roots[2 + 2 * i]
    }

    fn dictionary(&self) -> MethodDictionary {
        MethodDictionary::of_class(&self.heap, self.roots[0])
            .expect("a well-formed dictionary")
            .expect("a class with one")
    }

    /// Moves the entries into arrays of `capacity` slots, as the runtime does under its stop.
    fn rehash(&mut self, capacity: usize) {
        let selectors = self.array(capacity);
        self.roots.push(selectors);
        let methods = self.array(capacity);
        let selectors = self.roots.pop().unwrap();
        let mut dictionary = self.dictionary();
        self.moved += dictionary.size();
        self.rehashes += 1;
        dictionary
            .move_into(&self.heap, selectors, methods)
            .unwrap();
        assert_eq!(self.dictionary(), dictionary, "the view follows the move");
    }

    /// Installs method `m` under selector `i` and answers the slots the installation read.
    fn install(&mut self, i: usize, m: usize) -> usize {
        let dictionary = self.dictionary();
        let at = dictionary.probe(&self.heap, self.selector(i)).unwrap();
        let mut reads = at.reads;
        if !at.found && !has_room(dictionary.size() + 1, dictionary.capacity()) {
            let mut full = dictionary;
            assert_eq!(
                full.insert(&self.heap, self.selector(i), self.method(m)),
                Ok(Inserted::Full)
            );
            assert_eq!(self.dictionary(), dictionary, "a full one writes nothing");
            self.rehash(capacity_for(dictionary.size() + 1));
            reads = self
                .dictionary()
                .probe(&self.heap, self.selector(i))
                .unwrap()
                .reads;
        }
        let inserted = self
            .dictionary()
            .insert(&self.heap, self.selector(i), self.method(m))
            .unwrap();
        assert_eq!(matches!(inserted, Inserted::Replaced(_)), at.found);
        reads
    }

    fn remove(&mut self, i: usize) -> Option<Oop> {
        let mut dictionary = self.dictionary();
        let removed = dictionary.remove(&self.heap, self.selector(i)).unwrap();
        assert_eq!(self.dictionary(), dictionary, "the view follows a removal");
        if let Some(capacity) = shrunk_capacity(dictionary.size(), dictionary.capacity()) {
            self.rehash(capacity);
        }
        removed
    }

    fn found(&self, i: usize) -> Option<Oop> {
        let object = self.dictionary().oops()[0];
        let selector = self.selector(i);
        lookup(&self.heap, object, selector, self.heap.ident_hash(selector)).unwrap()
    }

    /// The module's invariant, read slot by slot without its probe: every selector's slots from
    /// its home on are taken, each selector once, `SIZE` the count, both arrays free together,
    /// the load factor and the four slots an entry.
    fn check(&self, live: &HashMap<usize, usize>) {
        let heap = &self.heap;
        let dictionary = self.dictionary();
        let [_, selectors, methods] = dictionary.oops();
        let capacity = dictionary.capacity();
        let nil = heap.nil();
        let taken = |k: usize| heap.slot(selectors, k % capacity) != nil;
        let mut seen = 0;
        for k in 0..capacity {
            assert_eq!(taken(k), heap.slot(methods, k) != nil, "slot {k}");
            if taken(k) {
                seen += 1;
                let home = heap.ident_hash(heap.slot(selectors, k)) as usize % capacity;
                let distance = (k + capacity - home) % capacity;
                assert!((0..distance).all(|n| taken(home + n)), "a gap before {k}");
            }
        }
        assert_eq!((seen, dictionary.size()), (live.len(), live.len()));
        assert_eq!(dictionary.entries(heap).count(), live.len());
        assert!(has_room(live.len(), capacity));
        assert!(
            capacity == MIN_CAPACITY || capacity <= 4 * live.len(),
            "{capacity} slots for {} entries",
            live.len()
        );
    }
}

/// The hashes a test of `n` selectors runs over: spread, one for all, a few homes, homes at the
/// arrays' end — whose clusters wrap around to slot 0 at every capacity — and hashes equal in
/// their low 16 bits, which share a home at every capacity up to 65 536.
fn patterns(n: usize) -> Vec<(&'static str, Vec<u32>)> {
    let mut rng = Rng(7);
    let mut hashes = |f: &mut dyn FnMut(&mut Rng, u32) -> u32| -> Vec<u32> {
        (0..n as u32).map(|i| f(&mut rng, i)).collect()
    };
    vec![
        ("spread", hashes(&mut |rng, _| rng.next() as u32)),
        ("equal", hashes(&mut |_, _| 0x9E37_79B9)),
        ("few homes", hashes(&mut |rng, _| rng.next() as u32 % 3)),
        (
            "wrapping",
            hashes(&mut |rng, _| u32::MAX - rng.next() as u32 % 5),
        ),
        ("one home", hashes(&mut |_, i| i << 16 | 0xBEEF)),
    ]
}

#[test]
fn the_sizes_follow_the_load_factor() {
    assert_eq!((MIN_CAPACITY, capacity_for(0)), (4, 4));
    for size in 1..100_000usize {
        let capacity = capacity_for(size);
        assert!(capacity.is_power_of_two() && has_room(size, capacity));
        assert!(size < capacity, "a free slot ends every probe sequence");
        assert!(
            capacity == MIN_CAPACITY || !has_room(size, capacity / 2),
            "the least one"
        );
        assert!(capacity == MIN_CAPACITY || capacity < 3 * size + 1);
        assert_eq!(
            shrunk_capacity(size, capacity),
            None,
            "{size} keeps its own"
        );
        // A quarter of the slots is the bound, and what a dictionary shrinks to has room for a
        // sixth more of its slots, so installs and removals in turn at a bound do not rehash.
        for capacity in [capacity * 2, capacity * 4, capacity * 8] {
            match shrunk_capacity(size, capacity) {
                None => assert!(capacity <= 4 * size),
                Some(smaller) => {
                    assert!(capacity > 4 * size && smaller == capacity_for(size));
                    assert!(smaller < capacity);
                }
            }
        }
    }
    assert_eq!(shrunk_capacity(0, MIN_CAPACITY), None);
    assert_eq!(shrunk_capacity(0, 1 << 20), Some(MIN_CAPACITY));
}

#[test]
fn installs_and_removals_in_any_order_keep_every_selector_reachable() {
    // Against a model, over every pattern of hashes: random installs, replacements and removals,
    // growing and shrinking through every capacity from 4 to 512, the invariant read slot by slot
    // after each, every selector's answer compared with the model's at every 16th.
    const N: usize = 200;
    for (name, hashes) in patterns(N) {
        let mut world = World::new();
        world.selectors(&hashes);
        let mut rng = Rng(11);
        let mut live: HashMap<usize, usize> = HashMap::new();
        let mut sizes = Vec::new();
        for step in 0..3_000 {
            // Tides: installs prevail for a third of the steps, removals for the next.
            let installs = if step / 500 % 2 == 0 { 4 } else { 1 };
            let i = rng.below(N);
            if rng.below(5) < installs {
                let m = rng.below(N);
                world.install(i, m);
                live.insert(i, m);
            } else {
                let expected = live.remove(&i).map(|m| world.method(m));
                assert_eq!(world.remove(i), expected, "{name}, step {step}");
            }
            world.check(&live);
            sizes.push(world.dictionary().capacity());
            if step % 16 == 0 {
                for i in 0..N {
                    let expected = live.get(&i).map(|m| world.method(*m));
                    assert_eq!(
                        world.found(i),
                        expected,
                        "{name}, step {step}, selector {i}"
                    );
                }
            }
        }
        let largest = sizes.iter().max().unwrap();
        assert!(*largest >= 256, "{name}: grew to {largest}");
        for i in 0..N {
            world.remove(i);
            live.remove(&i);
            world.check(&live);
        }
        assert_eq!(world.dictionary().capacity(), MIN_CAPACITY, "{name}");
    }
}

#[test]
fn a_removal_from_a_cluster_shifts_back_what_needs_the_hole_and_nothing_else() {
    // Eight slots; the cluster 6 7 0 1 2 wraps around the end: a, b at home 6, c at home 7, d at
    // home 0, e at home 6. Each removal leaves the slots linear probing would have filled.
    let hashes = [6, 6, 7, 0, 6];
    let layout = |removed: Option<usize>| -> Vec<Option<usize>> {
        let mut world = World::new();
        world.selectors(&hashes);
        world.rehash(8);
        (0..5).for_each(|i| {
            world.install(i, i);
        });
        if let Some(i) = removed {
            let mut dictionary = world.dictionary();
            assert_eq!(
                dictionary.remove(&world.heap, world.selector(i)),
                Ok(Some(world.method(i)))
            );
        }
        let [_, selectors, _] = world.dictionary().oops();
        (0..8)
            .map(|k| (0..5).find(|i| world.heap.slot(selectors, k) == world.selector(*i)))
            .collect()
    };
    let (a, b, c, d, e) = (Some(0), Some(1), Some(2), Some(3), Some(4));
    let free = None;
    assert_eq!(layout(None), [c, d, e, free, free, free, a, b]);
    assert_eq!(layout(a), [d, e, free, free, free, free, b, c]);
    assert_eq!(layout(b), [d, e, free, free, free, free, a, c]);
    assert_eq!(layout(c), [d, e, free, free, free, free, a, b]);
    assert_eq!(layout(d), [c, e, free, free, free, free, a, b]);
    assert_eq!(layout(e), [c, d, free, free, free, free, a, b]);
}

#[test]
fn a_class_of_thousands_of_selectors_costs_a_bounded_number_of_probes() {
    // ADR-039 F: 20 000 and 70 000 methods into one class, then half of them out in a random
    // order, then all but one in a hundred: the slots read an installation and a lookup, the
    // entries moved an operation and the slots an entry bounded at every size — where the linear
    // dictionary compared the class's whole size at every installation.
    for n in [20_000usize, 70_000] {
        let mut rng = Rng(n as u64);
        let hashes: Vec<u32> = (0..n).map(|_| rng.next() as u32).collect();
        let mut world = World::new();
        world.selectors(&hashes);
        let mut reads = 0;
        for i in 0..n {
            reads += world.install(i, i);
        }
        assert!(reads < 4 * n, "{reads} slots read for {n} installations");
        assert!(world.moved < 2 * n, "{} entries moved for {n}", world.moved);
        let mean = |world: &World, of: &[usize]| {
            let dictionary = world.dictionary();
            let read = |i: &usize| {
                let at = dictionary.probe(&world.heap, world.selector(*i)).unwrap();
                at.reads
            };
            of.iter().map(read).sum::<usize>() as f64 / of.len() as f64
        };
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, rng.below(i + 1));
        }
        assert!(mean(&world, &order) < 3.0, "a hit's probes");
        for kept in [n / 2, n / 100] {
            let moved = world.moved;
            let before = order.len();
            for i in order.drain(kept..) {
                assert_eq!(world.remove(i), Some(world.method(i)));
                assert_eq!(world.found(i), None);
            }
            let removed = before - kept;
            assert!(world.moved - moved < 2 * removed, "moved by the removals");
            for i in &order {
                assert_eq!(world.found(*i), Some(world.method(*i)));
            }
            world.check(&order.iter().map(|i| (*i, *i)).collect());
            assert!(mean(&world, &order) < 3.0, "a hit's probes after removals");
        }
        // The absent ones, removed above: a miss reads to the first free slot.
        let live: Vec<usize> = order.clone();
        let absent: Vec<usize> = (0..n).filter(|i| !live.contains(i)).take(2_000).collect();
        assert!(mean(&world, &absent) < 6.0, "an absent selector's probes");
    }
}

#[test]
fn nothing_but_a_selector_is_found_and_nothing_malformed_is_read() {
    let mut world = World::new();
    world.selectors(&[5, 5, 5]);
    world.install(0, 0);
    let nil = world.heap.nil();
    let object = world.dictionary().oops()[0];
    // `nil` fills the free slots, and a send can be handed it, or an immediate, as a selector.
    for selector in [
        nil,
        Oop::NULL,
        Oop::small_integer(0).unwrap(),
        Oop::character(65).unwrap(),
    ] {
        for hash in 0..8 {
            assert_eq!(lookup(&world.heap, object, selector, hash), Ok(None));
        }
        let mut dictionary = world.dictionary();
        assert_eq!(dictionary.remove(&world.heap, selector), Ok(None));
        assert_eq!(
            dictionary.insert(&world.heap, selector, world.method(0)),
            Err(Malformed)
        );
        assert_eq!(world.dictionary().size(), 1);
    }
    for broken in [nil, Oop::small_integer(3).unwrap(), world.selector(0)] {
        assert_eq!(
            lookup(&world.heap, broken, world.selector(0), 5),
            Err(Malformed)
        );
        assert_eq!(MethodDictionary::read(&world.heap, broken), Err(Malformed));
    }
    // Arrays that are no pair of 2^k slots with room are refused before any store.
    for (a, b) in [(8, 16), (12, 12), (2, 2), (0, 0)] {
        let selectors = world.array(a);
        world.roots.push(selectors);
        let methods = world.array(b);
        let selectors = world.roots.pop().unwrap();
        let mut dictionary = world.dictionary();
        assert_eq!(
            dictionary.move_into(&world.heap, selectors, methods),
            Err(Malformed)
        );
        assert_eq!(world.found(0), Some(world.method(0)));
    }
}

/// Saves `world`'s heap as it stands and loads it at another base: the loader's answer.
fn reload(world: &mut World) -> Result<(Heap, Vec<Oop>), ImageError> {
    let image = world
        .heap
        .save(&mut [&mut world.roots], &ImageMeta::default())
        .unwrap();
    Heap::load_with(&image, BASE_B, 1 << 22).map(|loaded| (loaded.heap, loaded.roots))
}

#[test]
fn a_dictionary_is_the_same_after_collections_and_a_load() {
    // The selectors' hashes are what no move changes: every slot holds the same selector after
    // five collections and in the image loaded at another base, and nothing rehashed.
    for (name, hashes) in patterns(300) {
        let mut world = World::new();
        world.selectors(&hashes);
        (0..300).for_each(|i| {
            world.install(i, i);
        });
        (0..300).step_by(3).for_each(|i| {
            world.remove(i);
        });
        let layout = |heap: &Heap, roots: &[Oop]| -> Vec<Option<usize>> {
            let dictionary = MethodDictionary::of_class(heap, roots[0]).unwrap().unwrap();
            let [_, selectors, _] = dictionary.oops();
            (0..dictionary.capacity())
                .map(|k| (0..300).find(|i| heap.slot(selectors, k) == roots[1 + 2 * i]))
                .collect()
        };
        let before = layout(&world.heap, &world.roots);
        for _ in 0..5 {
            world.heap.collect(&mut [&mut world.roots]);
        }
        assert_eq!(layout(&world.heap, &world.roots), before, "{name}");
        let (heap, roots) = reload(&mut world).expect("a sound dictionary loads");
        assert_eq!(layout(&heap, &roots), before, "{name}");
    }
}

#[test]
fn the_loader_refuses_a_dictionary_that_would_lose_a_selector() {
    // ADR-039 E.1: each defect written into a sound dictionary of eight slots — the cluster
    // 3 4 5 of home 3 and a lone selector at 7 — is refused by name; the dictionary put right
    // loads. What an entry holds and whose the arrays are is refused as well as where it lies: a
    // send runs the method it finds, and an installation writes into the arrays it has (the review
    // of slice WS-M1).
    let small = |n: i64| Oop::small_integer(n).unwrap();
    type Defect = (&'static str, fn(&mut World));
    let slots = |world: &World| world.dictionary().oops();
    let mut world = World::new();
    world.selectors(&[3, 3, 3, 7, 1]);
    world.rehash(8);
    (0..4).for_each(|i| {
        world.install(i, i);
    });
    assert!(reload(&mut world).is_ok(), "sound");
    let unreachable = "a method dictionary's selector is not reachable from its home slot";
    let defects: Vec<Defect> = vec![
        (
            "a method dictionary's size is not the count of its selectors",
            |w| {
                let [d, _, _] = w.dictionary().oops();
                w.heap
                    .set_slot(d, method_dictionary::SIZE, Oop::small_integer(3).unwrap());
            },
        ),
        (
            "a method dictionary's size is no count within its load factor",
            |w| {
                let [d, _, _] = w.dictionary().oops();
                w.heap
                    .set_slot(d, method_dictionary::SIZE, Oop::small_integer(6).unwrap());
            },
        ),
        (
            "a method dictionary's size is no count within its load factor",
            |w| {
                let [d, _, _] = w.dictionary().oops();
                w.heap
                    .set_slot(d, method_dictionary::SIZE, Oop::small_integer(-1).unwrap());
            },
        ),
        // The entry of slot 5 beyond a free slot of its sequence.
        (unreachable, |w| {
            let [_, s, m] = w.dictionary().oops();
            for array in [s, m] {
                let moved = w.heap.slot(array, 5);
                w.heap.set_slot(array, 6, moved);
                w.heap.set_slot(array, 5, w.heap.nil());
            }
        }),
        // A selector twice: the second entry is never found.
        (unreachable, |w| {
            let [d, s, m] = w.dictionary().oops();
            for array in [s, m] {
                let first = w.heap.slot(array, 3);
                w.heap.set_slot(array, 6, first);
            }
            w.heap
                .set_slot(d, method_dictionary::SIZE, Oop::small_integer(5).unwrap());
        }),
        // The entries as a format-1 image had them: the first SIZE slots, in installation order.
        (unreachable, |w| {
            let [_, s, m] = w.dictionary().oops();
            for (array, first) in [(s, 1), (m, 2)] {
                for k in 0..8 {
                    let entry = if k < 4 {
                        w.roots[first + 2 * k]
                    } else {
                        w.heap.nil()
                    };
                    w.heap.set_slot(array, k, entry);
                }
            }
        }),
        (
            "a method dictionary's selector without a method, or the reverse",
            |w| {
                let [_, _, m] = w.dictionary().oops();
                w.heap.set_slot(m, 4, w.heap.nil());
            },
        ),
        (
            "a method dictionary's selector without a method, or the reverse",
            |w| {
                let [_, _, m] = w.dictionary().oops();
                let method = w.method(0);
                w.heap.set_slot(m, 1, method);
            },
        ),
        ("a method dictionary's arrays differ in length", |w| {
            let longer = w.array(16);
            let [d, _, _] = w.dictionary().oops();
            w.heap.set_slot(d, method_dictionary::METHODS, longer);
        }),
        (
            "a method dictionary's selectors are no array of 2^k slots, k at least 2",
            |w| {
                let odd = w.array(12);
                let [d, _, _] = w.dictionary().oops();
                w.heap.set_slot(d, method_dictionary::SELECTORS, odd);
            },
        ),
        ("a method dictionary's selector is not completed", |w| {
            // Under construction: its hash changes at its completion.
            let request = AllocRequest::bytes(class(SYMBOL), 3).in_branch(Branch::Value);
            let symbol = w.heap.alloc(W0, &mut w.roots, request).unwrap();
            let home = w.heap.ident_hash(symbol) as usize & 7;
            let [_, s, m] = w.dictionary().oops();
            let method = w.method(0);
            w.heap.set_slot(s, home, symbol);
            w.heap.set_slot(m, home, method);
        }),
        // A completed value that is no byte object, in a free slot.
        ("a method dictionary's selector is no Symbol", |w| {
            let request = AllocRequest::pointers(class(ARRAY), 0).in_branch(Branch::Value);
            let value = w.heap.alloc(W0, &mut w.roots, request).unwrap();
            w.heap.complete_value(value, 1).unwrap();
            let [_, s, m] = w.dictionary().oops();
            let method = w.method(0);
            w.heap.set_slot(s, 1, value);
            w.heap.set_slot(m, 1, method);
        }),
        ("a method dictionary's method is no CompiledMethod", |w| {
            let [_, _, m] = w.dictionary().oops();
            let symbol = w.selector(0);
            w.heap.set_slot(m, 4, symbol);
        }),
        (
            "a method dictionary's selectors and methods are one array",
            |w| {
                let [d, s, _] = w.dictionary().oops();
                w.heap.set_slot(d, method_dictionary::METHODS, s);
            },
        ),
        // Another class's dictionary with the same methods array, and one that is the same object.
        ("two method dictionaries share an array", |w| {
            let other = w.array(method_dictionary::SLOT_COUNT);
            w.roots.push(other);
            let selectors = w.array(8);
            let other = w.roots.pop().unwrap();
            let [_, s, m] = w.dictionary().oops();
            for k in 0..8 {
                let selector = w.heap.slot(s, k);
                w.heap.set_slot(selectors, k, selector);
            }
            for (slot, value) in [
                (method_dictionary::SELECTORS, selectors),
                (method_dictionary::METHODS, m),
                (method_dictionary::SIZE, Oop::small_integer(4).unwrap()),
            ] {
                w.heap.set_slot(other, slot, value);
            }
            w.roots.push(other);
            let object = w.array(class_object::SLOT_COUNT);
            let other = w.roots.pop().unwrap();
            w.heap
                .set_slot(object, class_object::METHOD_DICTIONARY, other);
            w.set_class_object(ARRAY, object);
        }),
        ("two method dictionaries share an array", |w| {
            let object = w.array(class_object::SLOT_COUNT);
            let [d, _, _] = w.dictionary().oops();
            w.heap.set_slot(object, class_object::METHOD_DICTIONARY, d);
            w.set_class_object(ARRAY, object);
        }),
        // A class object of fewer slots than a class has, whose dictionary a lookup reads all the
        // same: an unreachable selector.
        (unreachable, |w| {
            let object = w.array(class_object::METHOD_DICTIONARY + 1);
            let [d, s, m] = w.dictionary().oops();
            w.heap.set_slot(object, class_object::METHOD_DICTIONARY, d);
            w.set_class_object(TESTED, object);
            for array in [s, m] {
                let moved = w.heap.slot(array, 5);
                w.heap.set_slot(array, 6, moved);
                w.heap.set_slot(array, 5, w.heap.nil());
            }
        }),
        ("a method dictionary's shape", |w| {
            let short = w.array(2);
            w.heap
                .set_slot(w.roots[0], class_object::METHOD_DICTIONARY, short);
        }),
    ];
    for (k, (refusal, defect)) in defects.into_iter().enumerate() {
        let [dictionary, selectors, methods] = slots(&world);
        let contents = |array: Oop, n: usize| -> Vec<Oop> {
            (0..n).map(|i| world.heap.slot(array, i)).collect()
        };
        let (kept_selectors, kept_methods) = (contents(selectors, 8), contents(methods, 8));
        let mark = world.roots.len();
        for oop in [dictionary, selectors, methods] {
            world.roots.push(oop);
        }
        for oop in kept_selectors.into_iter().chain(kept_methods) {
            world.roots.push(oop);
        }
        defect(&mut world);
        assert_eq!(
            reload(&mut world).err(),
            Some(ImageError::Corrupt(refusal)),
            "defect {k}"
        );
        // Put right again.
        let (dictionary, selectors, methods) = (
            world.roots[mark],
            world.roots[mark + 1],
            world.roots[mark + 2],
        );
        for i in 0..8 {
            let (s, m) = (world.roots[mark + 3 + i], world.roots[mark + 11 + i]);
            world.heap.set_slot(selectors, i, s);
            world.heap.set_slot(methods, i, m);
        }
        let heap = &world.heap;
        heap.set_slot(dictionary, method_dictionary::SELECTORS, selectors);
        heap.set_slot(dictionary, method_dictionary::METHODS, methods);
        heap.set_slot(dictionary, method_dictionary::SIZE, small(4));
        heap.set_slot(world.roots[0], class_object::METHOD_DICTIONARY, dictionary);
        let tested = world.roots[0];
        world.set_class_object(TESTED, tested);
        world.set_class_object(ARRAY, Oop::NULL);
        while world.roots.len() > mark {
            world.roots.pop();
        }
        assert!(reload(&mut world).is_ok(), "put right after defect {k}");
    }
    // A class without a dictionary has none to check.
    world.heap.set_slot(
        world.roots[0],
        class_object::METHOD_DICTIONARY,
        world.heap.nil(),
    );
    assert!(reload(&mut world).is_ok());
}
