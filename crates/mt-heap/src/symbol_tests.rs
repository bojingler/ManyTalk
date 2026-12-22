//! ADR-038 E's forcing tests of the hashed symbol table (`crate::symbols`; slice WS-S1): each
//! forces its condition at a size of its own, whatever a corpus holds, and what an operation costs
//! is counted, never timed (`crate::symbols::counted`). The names are interned here as every
//! interning path interns them: a lookup, a completed Symbol, the insertion and, where it asks for
//! one, a larger table (`Interpreter::intern`, `LiveHeap::intern_symbol`). After every step that
//! matters the table's invariants are checked entry by entry (`SharedHeap::check_symbols`).

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use mt_core::layout::{special_objects, symbol_table, well_known_classes};
use mt_core::{AttemptId, Branch, ClassIndex, Format, Header0, Oop, Tag};

use crate::copy_tests::{Rng, config};
use crate::gc::{Cause, SYMBOL_PIECE, hold_helpers_here, last_symbol_pass, share_symbols_here};
use crate::space::HEADER_WORDS;
use crate::symbols::{
    Counts, Insertion, MIN_SLOTS, SymbolCounts, TOMBSTONE, count_oop, counted, has_room, slots_for,
};
use crate::{
    AllocRequest, ClassRecord, Compaction, Heap, HeapConfig, ImageError, ImageMeta, RootSet,
    SharedHeap,
};

/// A heap with an image root as `mt-boot` lays it out as far as the symbol table goes: `nil` an
/// object of its own, the well-known classes naming `Symbol`, and an empty symbol table.
struct Image {
    heap: Heap,
    /// The image root, then what a test holds.
    roots: RootSet,
    pointers: ClassIndex,
    symbol: ClassIndex,
}

/// The place of the first root a test adds.
const HELD: usize = 1;

fn record(format: Format, branch: Branch, class_object: Oop) -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object,
        format,
        branch,
        instance_size: 0,
        superclass: None,
        descriptor: None,
    }
}

impl Image {
    fn new(config: HeapConfig) -> Image {
        let mut heap = Heap::new(config);
        let mut roots = RootSet::new();
        let w = heap.worker();
        let define = |heap: &Heap, record| heap.classes_mut().define(record).unwrap();
        let pointers = define(&heap, record(Format::Pointers, Branch::Identity, Oop::NULL));
        // Behind garbage, so that every collection moves `nil`, a compaction too.
        heap.alloc(w, &mut roots, AllocRequest::pointers(pointers, 10))
            .unwrap();
        let nil = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 0))
            .unwrap();
        heap.set_nil(nil);
        for len in [
            special_objects::COUNT,
            symbol_table::SLOT_COUNT,
            MIN_SLOTS,
            well_known_classes::COUNT,
            1,
        ] {
            let object = heap
                .alloc(w, &mut roots, AllocRequest::pointers(pointers, len))
                .unwrap();
            roots.push(object);
        }
        let (special, table, slots, known, class) =
            (roots[0], roots[1], roots[2], roots[3], roots[4]);
        let symbol = define(&heap, record(Format::Bytes, Branch::Value, class));
        heap.set_slot(known, well_known_classes::SYMBOL, class);
        heap.set_slot(special, special_objects::WELL_KNOWN_CLASSES, known);
        heap.set_slot(special, special_objects::SYMBOL_TABLE, table);
        heap.set_slot(table, symbol_table::SYMBOLS, slots);
        heap.set_slot(table, symbol_table::SIZE, count_oop(0));
        heap.set_slot(table, symbol_table::TOMBSTONES, count_oop(0));
        heap.set_image_root(special);
        roots.truncate(HELD);
        Image {
            heap,
            roots,
            pointers,
            symbol,
        }
    }

    /// `saved` loaded as `config` says.
    fn load(saved: &[u8], config: HeapConfig, classes: [ClassIndex; 2]) -> Image {
        let loaded = Heap::load_configured(saved, config).unwrap();
        let mut roots = RootSet::new();
        roots.extend(loaded.roots.iter().copied());
        Image {
            heap: loaded.heap,
            roots,
            pointers: classes[0],
            symbol: classes[1],
        }
    }

    fn find(&self, name: &[u8]) -> Option<Oop> {
        let hash = self.heap.symbol_hash(name);
        self.heap.find_symbol(hash, name).unwrap()
    }

    /// A completed Symbol of the stored hash `hash`, not interned.
    fn symbol_of(&mut self, name: &[u8], hash: u32) -> Oop {
        let request = AllocRequest::bytes(self.symbol, name.len()).in_branch(Branch::Value);
        let w = self.heap.worker();
        let symbol = self.heap.alloc(w, &mut self.roots, request).unwrap();
        self.heap.set_bytes(symbol, name);
        self.heap.complete_value(symbol, hash).unwrap();
        symbol
    }

    /// The interned Symbol `name`, which nothing here holds.
    fn intern(&mut self, name: &[u8]) -> Oop {
        let hash = self.heap.symbol_hash(name);
        if let Some(found) = self.heap.find_symbol(hash, name).unwrap() {
            return found;
        }
        let symbol = self.symbol_of(name, hash);
        let at = self.roots.len();
        self.roots.push(symbol);
        loop {
            let larger = self.roots.get(at + 1).copied();
            let slots = match self.heap.insert_symbol(self.roots[at], larger).unwrap() {
                Insertion::Interned(symbol) => {
                    self.roots.truncate(at);
                    return symbol;
                }
                Insertion::Rehash { slots } => slots,
            };
            self.roots.truncate(at + 1);
            let request = AllocRequest::pointers(self.pointers, slots);
            let w = self.heap.worker();
            let larger = self.heap.alloc(w, &mut self.roots, request).unwrap();
            self.roots.push(larger);
        }
    }

    /// Interns `name` and roots it.
    fn hold(&mut self, name: &[u8]) -> Oop {
        let symbol = self.intern(name);
        self.roots.push(symbol);
        symbol
    }

    fn table(&self) -> (Oop, Oop) {
        let table = self
            .heap
            .slot(self.heap.image_root(), special_objects::SYMBOL_TABLE);
        (table, self.heap.slot(table, symbol_table::SYMBOLS))
    }

    /// The table's numbers as it records them.
    fn numbers(&self) -> SymbolCounts {
        let (table, slots) = self.table();
        let number = |k| self.heap.slot(table, k).small_integer_value().unwrap() as usize;
        SymbolCounts {
            slots: self.heap.len(slots),
            symbols: number(symbol_table::SIZE),
            tombstones: number(symbol_table::TOMBSTONES),
        }
    }

    /// The numbers, every invariant checked.
    fn check(&self) -> SymbolCounts {
        let counts = self
            .heap
            .check_symbols()
            .unwrap_or_else(|fault| panic!("{fault}"));
        assert_eq!(counts, self.numbers());
        counts
    }

    /// What a collection does to an entry nothing holds, without the collection: its slot a
    /// tombstone.
    fn drop_entry(&self, symbol: Oop) {
        let (table, slots) = self.table();
        let mask = self.heap.len(slots) - 1;
        let mut at = self.heap.ident_hash(symbol) as usize & mask;
        while self.heap.slot(slots, at) != symbol {
            at = (at + 1) & mask;
        }
        self.heap.set_slot(slots, at, TOMBSTONE);
        let n = self.numbers();
        self.heap
            .set_slot(table, symbol_table::SIZE, count_oop(n.symbols - 1));
        self.heap
            .set_slot(table, symbol_table::TOMBSTONES, count_oop(n.tombstones + 1));
    }

    /// A pointer object of `len` `nil`s.
    fn array(&mut self, len: usize, branch: Branch) -> Oop {
        let request = AllocRequest::pointers(self.pointers, len).in_branch(branch);
        let w = self.heap.worker();
        self.heap.alloc(w, &mut self.roots, request).unwrap()
    }

    fn collect(&mut self) {
        self.heap.collect(&mut [&mut self.roots]);
    }

    /// Every slot of the table, an entry by its spelling: what two heaps' tables have in common.
    fn slots(&self) -> Vec<Slot> {
        let (_, slots) = self.table();
        (0..self.heap.len(slots))
            .map(|at| match self.heap.slot(slots, at) {
                entry if entry == self.heap.nil() => Slot::Empty,
                TOMBSTONE => Slot::Tombstone,
                entry => Slot::Symbol(self.heap.bytes(entry).to_vec()),
            })
            .collect()
    }
}

/// A slot of the table as a test compares it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    Empty,
    Tombstone,
    Symbol(Vec<u8>),
}

fn name(i: usize) -> Vec<u8> {
    format!("name{i}").into_bytes()
}

/// The ways a collection settles the table: `Copier`, the parallel copy, the sliding compaction at
/// one thread and at four.
fn collectors() -> [(&'static str, HeapConfig); 4] {
    let compacting = |threads| HeapConfig {
        compaction: Compaction::Always,
        ..config(threads)
    };
    [
        ("the serial copy", config(0)),
        ("the parallel copy", config(4)),
        ("the compaction", compacting(1)),
        ("the parallel compaction", compacting(4)),
    ]
}

/// *Sizes.* 2^20 fresh names interned one after another: a probe sequence reads fewer than three
/// slots in the mean at every size of the table, the table is never past half full and every rehash
/// leaves four slots for each entry it moved; afterwards every name is found and `SIZE` is exact.
#[test]
fn a_million_names_are_interned_by_probes_that_stay_short() {
    const NAMES: usize = 1 << 20;
    let mut image = Image::new(config(4));
    let mut window = Counts::default();
    let mut moved = 0;
    for i in 0..NAMES {
        let (symbol, did) = counted(|| image.intern(&name(i)));
        image.roots.push(symbol);
        window.searches += did.searches;
        window.probes += did.probes;
        moved += did.rehashed;
        let n = image.numbers();
        assert_eq!((n.symbols, n.tombstones), (i + 1, 0));
        assert!(2 * n.symbols <= n.slots, "{n:?}: more than half in use");
        if did.rehashes > 0 {
            assert_eq!((did.rehashes, did.rehashed), (1, i as u64));
            // Half the slots in use, every one by a Symbol: the table doubles, no more (RV-S1's
            // finding 5).
            assert_eq!(n.slots, 4 * i, "{n:?} after a rehash");
        }
        if (i + 1).is_power_of_two() && i >= 63 {
            assert!(
                window.probes < 3 * window.searches,
                "up to {} names: {window:?}",
                i + 1
            );
            window = Counts::default();
        }
    }
    assert!(moved < 2 * NAMES as u64, "{moved} entries rehashed");
    assert_eq!(image.check().symbols, NAMES);
    let (_, did) = counted(|| {
        for i in 0..NAMES {
            assert_eq!(image.find(&name(i)), Some(image.roots[HELD + i]));
        }
    });
    assert!(did.probes < 3 * did.searches, "{did:?}");
    // One comparison of the bytes a lookup, and the few of two names of one hash.
    assert!(
        did.compared < NAMES as u64 + 1000,
        "{did:?}: bytes compared where the hashes differ"
    );
    let absent = counted(|| (NAMES..2 * NAMES).all(|i| image.find(&name(i)).is_none()));
    assert!(absent.0 && absent.1.probes < 3 * absent.1.searches);
    assert!(absent.1.compared < 1000, "{:?}", absent.1);
}

/// *The collector.* 100 000 Symbols, every second one held: a collection drops the others, their
/// slots tombstones, moves no entry and leaves the held ones found; a dropped name interned again
/// is a new Symbol, `==` to every later one of its spelling (§1.1).
#[test]
fn every_collector_drops_what_nothing_holds_and_moves_no_entry() {
    const NAMES: usize = 100_000;
    for (what, config) in collectors() {
        let mut image = Image::new(config);
        for i in 0..NAMES {
            if i % 2 == 0 {
                image.hold(&name(i));
            } else {
                // Held until the collection below, so that it alone drops them.
                let symbol = image.intern(&name(i));
                image.roots.push(symbol);
            }
        }
        let before = image.check();
        assert_eq!((before.symbols, before.tombstones), (NAMES, 0), "{what}");
        let places = |image: &Image| {
            let (_, slots) = image.table();
            (0..image.heap.len(slots))
                .filter(|&at| {
                    let entry = image.heap.slot(slots, at);
                    entry.is_reference() && entry != image.heap.nil()
                })
                .map(|at| (image.heap.bytes(image.heap.slot(slots, at)).to_vec(), at))
                .collect::<HashMap<_, _>>()
        };
        let was = places(&image);
        let mut at = 0;
        image.roots.retain(|_| {
            at += 1;
            at <= HELD || (at - 1 - HELD).is_multiple_of(2)
        });
        let dropped = image.heap.stats().symbols_dropped;
        let nil = image.heap.nil();
        image.collect();
        assert_ne!(
            image.heap.nil(),
            nil,
            "{what}: nil moved, the empty slots with it"
        );
        assert_eq!(
            image.check(),
            SymbolCounts {
                symbols: NAMES / 2,
                tombstones: NAMES / 2,
                ..before
            },
            "{what}"
        );
        assert_eq!(
            image.heap.stats().symbols_dropped - dropped,
            NAMES as u64 / 2,
            "{what}"
        );
        for (spelling, at) in places(&image) {
            assert_eq!(was[&spelling], at, "{what}: an entry moved");
        }
        for i in 0..NAMES {
            let found = image.find(&name(i));
            let held = (i % 2 == 0).then(|| image.roots[HELD + i / 2]);
            assert_eq!(found, held, "{what}: {i}");
        }
        let again = image.hold(&name(1));
        assert_eq!(image.intern(&name(1)), again, "{what}");
        image.collect();
        assert_eq!(image.find(&name(1)), image.roots.last().copied(), "{what}");
        image.check();
    }
}

/// *The collector*, a frozen region's re-form (ADR-038 H): a region Symbol nothing holds is kept
/// by every global collection and dropped by a re-form, which rebuilds the table without a
/// tombstone at the rehash rule's length — and with it the tombstones run-time names left.
#[test]
fn a_re_form_drops_the_regions_symbols_and_rebuilds_the_table() {
    const NAMES: usize = 100_000;
    const KEPT: usize = NAMES / 4;
    let mut built = Image::new(config(1));
    for i in 0..NAMES {
        built.hold(&name(i));
    }
    let saved = built
        .heap
        .save(&mut [&mut built.roots], &ImageMeta::default())
        .unwrap();
    let classes = [built.pointers, built.symbol];
    drop(built);
    for threads in [0, 4] {
        let frozen = HeapConfig {
            frozen: true,
            ..config(threads)
        };
        let mut image = Image::load(&saved, frozen, classes);
        assert!(image.heap.frozen_code().formed);
        let before = image.check();
        assert_eq!((before.symbols, before.tombstones), (NAMES, 0));
        assert!(image.heap.shared.in_region(image.roots[HELD]));
        // Run-time names: the first 1 000 held until the re-form folds them, the others dropped.
        image.roots.truncate(HELD + KEPT);
        for i in NAMES..NAMES + 2000 {
            image.hold(&name(i));
        }
        let len = image.roots.len();
        image.roots.truncate(len - 1000);
        image.collect();
        assert_eq!(
            image.check(),
            SymbolCounts {
                symbols: NAMES + 1000,
                tombstones: 1000,
                ..before
            },
            "{threads}: a global collection keeps the region's Symbols"
        );
        image.heap.collect_code_garbage(&mut [&mut image.roots]);
        assert_eq!(image.heap.frozen_code().reforms.count, 1, "{threads}");
        let live = KEPT + 1000;
        assert!(slots_for(live) < before.slots, "the rebuild shortens it");
        assert_eq!(
            image.check(),
            SymbolCounts {
                slots: slots_for(live),
                symbols: live,
                tombstones: 0
            },
            "{threads}"
        );
        for i in 0..NAMES + 2000 {
            let held = match i {
                i if i < KEPT => Some(image.roots[HELD + i]),
                i if (NAMES..NAMES + 1000).contains(&i) => {
                    Some(image.roots[HELD + KEPT + i - NAMES])
                }
                _ => None,
            };
            assert_eq!(image.find(&name(i)), held, "{threads}: {i}");
        }
        let again = image.hold(&name(NAMES - 1));
        assert_eq!(image.intern(&name(NAMES - 1)), again);
        image.collect();
        image.check();
    }
}

/// *The collector*, a re-form at the smallest table: nothing held, the table comes down to
/// [`MIN_SLOTS`] and takes names again.
#[test]
fn a_re_form_brings_an_emptied_table_down_to_the_least_one() {
    let mut built = Image::new(config(1));
    for i in 0..5000 {
        built.hold(&name(i));
    }
    let saved = built
        .heap
        .save(&mut [&mut built.roots], &ImageMeta::default())
        .unwrap();
    let frozen = HeapConfig {
        frozen: true,
        ..config(1)
    };
    let mut image = Image::load(&saved, frozen, [built.pointers, built.symbol]);
    image.roots.truncate(HELD);
    image.heap.collect_code_garbage(&mut [&mut image.roots]);
    let empty = SymbolCounts {
        slots: MIN_SLOTS,
        symbols: 0,
        tombstones: 0,
    };
    assert_eq!(image.check(), empty);
    for i in 0..5000 {
        image.hold(&name(i));
    }
    assert_eq!(image.check().symbols, 5000);
}

/// *Tombstones.* Names interned and dropped by the next collection, one after another, until the
/// table holds no more without a rehash: lookups stay right throughout, no probe sequence passes
/// the slots in use, and the next insertion rehashes them away — into a table no longer.
#[test]
fn tombstones_fill_the_table_to_the_rehash_that_clears_them() {
    for (what, config) in [collectors()[0], collectors()[2]] {
        for held in [0, 5, 60, 500] {
            let mut image = Image::new(config);
            for i in 0..held {
                image.hold(&name(i));
            }
            let mut fresh = held;
            loop {
                let (_, did) = counted(|| image.intern(&name(fresh)));
                let n = image.numbers();
                assert!(
                    did.probes <= did.searches * (n.slots as u64 / 2 + 1),
                    "{what}, {held} held: {did:?} in {n:?}"
                );
                image.collect();
                fresh += 1;
                let n = image.check();
                assert_eq!(n.symbols, held, "{what}");
                assert_eq!(image.find(&name(fresh - 1)), None);
                for i in 0..held {
                    assert_eq!(image.find(&name(i)), Some(image.roots[HELD + i]));
                }
                if did.rehashes == 0 && !has_room(n.symbols, n.tombstones, n.slots) {
                    break;
                }
            }
            let full = image.numbers();
            assert!(full.tombstones > 0, "{what}, {held} held: {full:?}");
            let (symbol, did) = counted(|| image.intern(&name(fresh)));
            assert_eq!((did.rehashes, did.rehashed), (1, held as u64), "{what}");
            let after = image.check();
            assert_eq!(after.tombstones, 0, "{what}, {held} held");
            assert_eq!(after.slots, slots_for(held), "{what}, {held} held");
            assert_eq!(image.find(&name(fresh)), Some(symbol));
        }
    }
}

/// `rounds` rounds of one entry dropped and one interned over a steady `live` Symbols, `collect`ed
/// or dropped by hand; the entries rehashed and the insertions, the filling's included.
fn churn(image: &mut Image, live: usize, rounds: usize, collect: bool) -> (u64, u64) {
    let (mut moved, mut inserted) = (0, 0);
    let mut intern = |image: &mut Image, i: usize| {
        let (symbol, did) = counted(|| image.intern(&name(i)));
        inserted += 1;
        moved += did.rehashed;
        if did.rehashes > 0 {
            let n = image.numbers();
            assert!(
                n.slots >= 2 * live.min(n.symbols) && (n.slots <= 8 * n.symbols),
                "{live} live: {n:?} after a rehash"
            );
        }
        symbol
    };
    for i in 0..live {
        let symbol = intern(image, i);
        image.roots.push(symbol);
    }
    for round in 0..rounds {
        let at = HELD + round % live;
        if collect {
            image.roots.swap_remove(at);
            image.collect();
        } else {
            image.drop_entry(image.roots[at]);
            image.roots.swap_remove(at);
        }
        let symbol = intern(image, live + round);
        image.roots.push(symbol);
    }
    let n = image.check();
    assert_eq!(n.symbols, live);
    (moved, inserted)
}

/// *Tombstones, taken again.* An insertion takes the first tombstone its probe passes, in the wrap
/// around the table's end too, and gives `TOMBSTONES` one back; the names behind it stay found.
#[test]
fn an_insertion_takes_the_first_tombstone_of_its_probe_sequence() {
    const SLOTS: usize = 32;
    for home in [3, SLOTS - 2] {
        let mut image = Image::new(config(1));
        let array = image.array(SLOTS, Branch::Identity);
        let (table, _) = image.table();
        image.heap.set_slot(table, symbol_table::SYMBOLS, array);
        let mut names = (0..)
            .map(name)
            .filter(|n| image.heap.symbol_hash(n) as usize & (SLOTS - 1) == home);
        let names: Vec<Vec<u8>> = names.by_ref().take(7).collect();
        let at = |image: &Image, k: usize| image.heap.slot(array, (home + k) & (SLOTS - 1));
        let first: Vec<Oop> = names[..4].iter().map(|n| image.hold(n)).collect();
        for (k, &symbol) in first.iter().enumerate() {
            assert_eq!(at(&image, k), symbol, "one after another");
        }
        image.drop_entry(first[0]);
        image.drop_entry(first[2]);
        for (n, place, left) in [(4, 0, 1), (5, 2, 0), (6, 4, 0)] {
            let symbol = image.hold(&names[n]);
            assert_eq!(at(&image, place), symbol, "home {home}: name {n}");
            assert_eq!(image.check().tombstones, left);
        }
        for (n, found) in [
            (0, None),
            (1, Some(first[1])),
            (2, None),
            (3, Some(first[3])),
        ] {
            assert_eq!(image.find(&names[n]), found);
        }
    }
}

/// *The lock.* Every lookup and insertion, and every reader of the whole table, waits for the symbol
/// lock: none answers while another thread holds it.
#[test]
fn nothing_reads_or_changes_the_table_without_the_symbol_lock() {
    use std::sync::{Arc, mpsc};
    use std::time::Duration;
    let mut image = Image::new(config(1));
    let known = image.hold(b"known");
    let hash = image.heap.symbol_hash(b"new");
    let new = image.symbol_of(b"new", hash);
    type Operation = fn(&SharedHeap, Oop);
    let operations: [(&str, Operation); 4] = [
        ("find_symbol", |heap, _| {
            let found = heap.find_symbol(heap.symbol_hash(b"known"), b"known");
            assert!(found.unwrap().is_some());
        }),
        ("insert_symbol", |heap, new| {
            let done = heap.insert_symbol(new, None).unwrap();
            assert_eq!(done, Insertion::Interned(new));
        }),
        ("symbols", |heap, _| assert!(!heap.symbols().is_empty())),
        ("check_symbols", |heap, _| {
            heap.check_symbols().unwrap();
        }),
    ];
    for (what, operation) in operations {
        let shared = Arc::clone(image.heap.shared());
        let (started, starts) = mpsc::channel();
        let (done, ends) = mpsc::channel();
        let held = shared.symbols_lock();
        let thread = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                started.send(()).unwrap();
                operation(&shared, new);
                done.send(()).unwrap();
            })
        };
        starts.recv().unwrap();
        let early = ends.recv_timeout(Duration::from_millis(100));
        assert_eq!(early, Err(mpsc::RecvTimeoutError::Timeout), "{what}");
        drop(held);
        ends.recv().unwrap();
        thread.join().unwrap();
    }
    assert_eq!(image.find(b"known"), Some(known));
    assert_eq!(image.find(b"new"), Some(new));
}

/// *The lock*, from eight threads at once (RV-S1's test): each inserts a Symbol of its own for every
/// one of 3 000 names, through every rehash, and all are answered the one the table took.
#[test]
fn threads_inserting_the_same_names_get_one_symbol_a_spelling() {
    use std::sync::{Arc, Barrier};
    const THREADS: usize = 8;
    const NAMES: usize = 3000;
    for round in 0..10 {
        let mut image = Image::new(config(1));
        // Every thread's own completed Symbols and larger tables, allocated before the race.
        let own: Vec<(Vec<Oop>, Vec<Oop>)> = (0..THREADS)
            .map(|_| {
                let symbols = (0..NAMES).map(|i| {
                    let hash = image.heap.symbol_hash(&name(i));
                    image.symbol_of(&name(i), hash)
                });
                let symbols = symbols.collect();
                let tables = (3..15).map(|k| image.array(1 << k, Branch::Identity));
                (symbols, tables.collect())
            })
            .collect();
        let shared = Arc::clone(image.heap.shared());
        let barrier = Arc::new(Barrier::new(THREADS));
        let threads: Vec<_> = own
            .into_iter()
            .enumerate()
            .map(|(t, (mine, mut tables))| {
                let (shared, barrier) = (Arc::clone(&shared), Arc::clone(&barrier));
                std::thread::spawn(move || {
                    barrier.wait();
                    let mut got = vec![Oop::NULL; NAMES];
                    for n in 0..NAMES {
                        let i = (n + t * 7) % NAMES;
                        let mut larger = None;
                        got[i] = loop {
                            match shared.insert_symbol(mine[i], larger).unwrap() {
                                Insertion::Interned(symbol) => break symbol,
                                Insertion::Rehash { slots } => {
                                    let at = tables
                                        .iter()
                                        .position(|&array| shared.len(array) >= slots)
                                        .unwrap();
                                    larger = Some(tables.remove(at));
                                }
                            }
                        };
                        let hash = shared.symbol_hash(&name(i));
                        let found = shared.find_symbol(hash, &name(i)).unwrap();
                        assert_eq!(found, Some(got[i]));
                    }
                    got
                })
            })
            .collect();
        let got: Vec<Vec<Oop>> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert!(got.iter().all(|g| *g == got[0]), "{round}: one a spelling");
        let n = image.check();
        assert_eq!((n.symbols, n.tombstones), (NAMES, 0), "{round}");
    }
}

/// *A model of the table* (RV-S1's test): names interned, held, dropped, collected and re-formed at
/// random over universes of 6 to 2 100 names, by every collector, with the frozen region and
/// without it, with `--low-latency` and without it. The invariants hold and every held name is found
/// throughout; a re-form leaves the held Symbols alone, no tombstone and the rule's slots for them,
/// or the slots it had where those are fewer; what is left is saved and loaded.
#[test]
fn a_model_of_the_table_holds_over_every_collector() {
    let mut configs = Vec::new();
    for (threads, low_latency) in [(0, false), (1, false), (1, true), (4, false), (4, true)] {
        for compaction in [Compaction::Never, Compaction::Always] {
            for frozen in [false, true] {
                configs.push(HeapConfig {
                    compaction,
                    frozen,
                    low_latency,
                    ..config(threads)
                });
            }
        }
    }
    for config in configs {
        let (threads, compaction) = (config.copy_threads, config.compaction);
        let what = format!(
            "{threads} threads, {compaction:?}, frozen {}, low latency {}",
            config.frozen, config.low_latency
        );
        for (seed, universe) in [6, 12, 40, 200, 900, 2100].into_iter().enumerate() {
            let mut rng = Rng(0x9E37_79B9 ^ ((seed as u64 + 1) * 7919));
            let (saved, classes) = saved_image(universe / 3);
            let mut image = Image::load(&saved, config, classes);
            // `roots[HELD + k]` is the Symbol of the name `held[k]`.
            let mut held: Vec<usize> = (0..universe / 3).collect();
            let mut reforms = 0;
            for step in 0..1200 {
                let at = format!("{what}: {universe} names, step {step}");
                match rng.next(100) {
                    0..=44 => {
                        let i = rng.next(universe as u64) as usize;
                        let symbol = image.intern(&name(i));
                        match held.iter().position(|&h| h == i) {
                            Some(k) => assert_eq!(symbol, image.roots[HELD + k], "{at}"),
                            None => {
                                image.roots.push(symbol);
                                held.push(i);
                            }
                        }
                    }
                    45..=60 => {
                        let i = rng.next(universe as u64) as usize;
                        let symbol = image.intern(&name(i));
                        assert_eq!(symbol, image.intern(&name(i)), "{at}");
                    }
                    61..=90 if !held.is_empty() => {
                        let k = rng.next(held.len() as u64) as usize;
                        held.swap_remove(k);
                        image.roots.swap_remove(HELD + k);
                    }
                    61..=96 => {
                        image.collect();
                        let n = image.check();
                        assert!(n.symbols >= held.len(), "{at}: {n:?}");
                        assert!(config.frozen || n.symbols == held.len(), "{at}: {n:?}");
                    }
                    _ => {
                        let before = image.numbers();
                        image.heap.collect_code_garbage(&mut [&mut image.roots]);
                        let n = image.check();
                        let done = image.heap.frozen_code().reforms.count;
                        if done > reforms {
                            reforms = done;
                            let expected = SymbolCounts {
                                slots: slots_for(held.len()).min(before.slots),
                                symbols: held.len(),
                                tombstones: 0,
                            };
                            assert_eq!(n, expected, "{at}");
                        }
                    }
                }
                if step % 10 == 0 {
                    image.check();
                    for (k, &i) in held.iter().enumerate() {
                        assert_eq!(image.find(&name(i)), Some(image.roots[HELD + k]), "{at}");
                    }
                }
            }
            assert_eq!(
                config.frozen,
                reforms > 0,
                "{what}: re-forms where a region is"
            );
            if config.frozen {
                continue;
            }
            let saved = image
                .heap
                .save(&mut [&mut image.roots], &ImageMeta::default())
                .unwrap();
            let back = Image::load(&saved, config, classes);
            assert_eq!(back.check().symbols, held.len());
            for (k, &i) in held.iter().enumerate() {
                assert_eq!(back.find(&name(i)), Some(back.roots[HELD + k]), "{what}");
            }
        }
    }
}

/// An image of `names` interned Symbols, each held by a root, and its classes.
fn saved_image(names: usize) -> (Vec<u8>, [ClassIndex; 2]) {
    let mut image = Image::new(config(1));
    for i in 0..names {
        image.hold(&name(i));
    }
    let saved = image
        .heap
        .save(&mut [&mut image.roots], &ImageMeta::default())
        .unwrap();
    (saved, [image.pointers, image.symbol])
}

/// *Churn at the threshold.* A steady live set just below, at and just above every rehash point up
/// to 2^16, one Symbol dropped and one interned a round, 50 000 rounds: the entries rehashed an
/// insertion stay under two, the slots a live entry at least two and at most eight after a rehash.
/// Doubling a full table and "twice the need" both fail this.
#[test]
fn churn_at_every_rehash_point_rehashes_less_than_two_entries_an_insertion() {
    for k in 0..=16 {
        for live in [(1usize << k) - 1, 1 << k, (1 << k) + 1] {
            if live == 0 {
                continue;
            }
            let mut image = Image::new(config(1));
            let (moved, inserted) = churn(&mut image, live, 50_000, false);
            assert!(
                moved < 2 * inserted,
                "{live} live: {moved} entries rehashed by {inserted} insertions"
            );
        }
    }
}

/// The rule itself at every live set from 1 to 2^16, by arithmetic: a rehash with `live - 1`
/// entries, its insertion the first of those that fill the table's half with no tombstone taken
/// again — the worst case —, moves at most one entry for each, and leaves two to eight slots a live
/// entry.
#[test]
fn the_rehash_rule_is_amortised_at_every_live_set() {
    for live in 1..=1usize << 16 {
        let slots = slots_for(live - 1);
        assert!(has_room(live - 1, 0, slots));
        let insertions = slots / 2 - (live - 1);
        assert!(live - 1 <= insertions, "{live} live in {slots} slots");
        assert!((2 * live..=8 * live).contains(&slots), "{live}: {slots}");
    }
}

/// *Churn* with every drop a collection's own, by the copy and by the compaction, over small live
/// sets.
#[test]
fn churn_under_collections_rehashes_less_than_two_entries_an_insertion() {
    for (what, config) in [collectors()[0], collectors()[2]] {
        for live in [1, 2, 3, 4, 7, 8, 9, 31, 32, 33] {
            let mut image = Image::new(config);
            let (moved, inserted) = churn(&mut image, live, 500, true);
            assert!(moved < 2 * inserted, "{what}, {live} live: {moved}");
        }
    }
}

/// *Hash collisions.* Names of one semantic hash, found by a birthday search under the heap's salt,
/// are distinct Symbols, each found: a hash only places an entry, the bytes decide.
#[test]
fn names_of_one_hash_are_distinct_symbols() {
    let mut image = Image::new(config(1));
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut pairs = Vec::new();
    for i in 0..1 << 18 {
        if let Some(other) = seen.insert(image.heap.symbol_hash(&name(i)), i) {
            pairs.push((other, i));
        }
    }
    assert!(!pairs.is_empty(), "2^18 names hold no pair of one hash");
    for &(a, b) in &pairs {
        let (a, b) = (name(a), name(b));
        assert_eq!(image.heap.symbol_hash(&a), image.heap.symbol_hash(&b));
        let first = image.hold(&a);
        assert_eq!(image.find(&b), None, "not the other's Symbol");
        let second = image.hold(&b);
        assert_ne!(first, second);
        let (found, did) = counted(|| (image.find(&a), image.find(&b)));
        assert_eq!(found, (Some(first), Some(second)));
        assert!(did.compared <= 3, "{did:?}");
    }
    image.check();
    // The first of each pair dropped: the second, behind its tombstone, is found still.
    let mut at = 0;
    image.roots.retain(|_| {
        at += 1;
        at <= HELD || (at - 1 - HELD) % 2 == 1
    });
    image.collect();
    image.check();
    for (i, &(a, b)) in pairs.iter().enumerate() {
        assert_eq!(image.find(&name(a)), None);
        assert_eq!(image.find(&name(b)), Some(image.roots[HELD + i]));
    }
}

/// *Hash collisions*, a cluster: 10 000 names whose home slots lie within 64 neighbouring ones at
/// every length the table takes, one run of 10 000 entries in the end. Interning and finding them
/// costs probes linear in the cluster, and ends.
#[test]
fn a_cluster_of_ten_thousand_names_costs_probes_linear_in_it() {
    const NAMES: usize = 10_000;
    const WINDOW: u32 = 64;
    let mut image = Image::new(config(1));
    // The table's longest length on the way: a rehash at half full takes it to four times that.
    let longest = {
        let mut slots = MIN_SLOTS;
        while !has_room(NAMES - 1, 0, slots) {
            slots = slots_for(slots / 2);
        }
        slots as u32
    };
    let names: Vec<Vec<u8>> = (0..)
        .map(name)
        .filter(|name| image.heap.symbol_hash(name) & (longest - 1) < WINDOW)
        .take(NAMES)
        .collect();
    let (_, did) = counted(|| {
        for name in &names {
            image.hold(name);
        }
    });
    let n = image.check();
    assert_eq!((n.slots, n.symbols), (longest as usize, NAMES));
    let bound = |searches: u64| searches * (NAMES as u64 + 1);
    assert!(did.probes <= bound(did.searches), "{did:?}");
    let (_, did) = counted(|| {
        for (i, name) in names.iter().enumerate() {
            assert_eq!(image.find(name), Some(image.roots[HELD + i]));
        }
    });
    assert!(did.probes <= bound(did.searches), "{did:?}");
    assert!(
        did.probes > did.searches * NAMES as u64 / 4,
        "no cluster: {did:?}"
    );
    assert!(did.compared < 2 * NAMES as u64, "{did:?}");
}

/// *Long names.* 100 000 names of 1 000 bytes that differ in their last bytes alone, and names of
/// 1 MiB: the bytes are compared once a lookup, where the hashes agree — a sorted table compared
/// some 17 whole prefixes.
#[test]
fn near_identical_long_names_are_compared_once_a_lookup() {
    let mut image = Image::new(config(1));
    let long = |len: usize, i: usize| {
        let mut name = vec![b'a'; len];
        let digits = format!("{i:06}");
        name[len - digits.len()..].copy_from_slice(digits.as_bytes());
        name
    };
    for (len, names) in [(1000, 100_000), (1 << 20, 8)] {
        let first = image.roots.len();
        let (_, did) = counted(|| {
            for i in 0..names {
                image.hold(&long(len, i));
            }
        });
        assert!(did.compared <= names as u64 / 1000 + 1, "{len}: {did:?}");
        let (_, did) = counted(|| {
            for i in 0..names {
                assert_eq!(image.find(&long(len, i)), Some(image.roots[first + i]));
            }
        });
        assert_eq!(did.searches, names as u64);
        assert!(
            did.compared <= (names + names / 1000 + 1) as u64,
            "{len}: {did:?}"
        );
    }
    image.check();
}

/// *Images.* A saved table with tombstones, loaded and loaded again after a second save: its
/// entries where they were, no table rebuilt.
#[test]
fn a_saved_table_is_loaded_as_it_was() {
    let mut image = Image::new(config(1));
    for i in 0..300 {
        image.hold(&name(i));
    }
    image.roots.truncate(HELD + 200);
    let saved = image
        .heap
        .save(&mut [&mut image.roots], &ImageMeta::default())
        .unwrap();
    let kept = image.check();
    assert_eq!((kept.symbols, kept.tombstones), (200, 100));
    let classes = [image.pointers, image.symbol];
    let mut loaded = Image::load(&saved, config(1), classes);
    assert_eq!(loaded.check(), kept);
    for i in 0..300 {
        let held = (i < 200).then(|| loaded.roots[HELD + i]);
        assert_eq!(loaded.find(&name(i)), held);
    }
    let again = loaded
        .heap
        .save(&mut [&mut loaded.roots], &ImageMeta::default())
        .unwrap();
    assert!(saved == again, "a load and a save change nothing");
}

/// The saved table's words: the file's word indices of its `SIZE` slot — `TOMBSTONES` follows it —
/// and of its first slot, found by the counts `n`, which must be the image's alone; and the word of
/// its `nil`.
fn table_words(saved: &[u8], n: SymbolCounts) -> (usize, usize, u64) {
    let word = |i: usize| u64::from_le_bytes(saved[8 * i..8 * i + 8].try_into().unwrap());
    let words = saved.len() / 8;
    let counts = [count_oop(n.symbols).raw(), count_oop(n.tombstones).raw()];
    let sizes: Vec<usize> = (1..words - 1)
        .filter(|&i| [word(i), word(i + 1)] == counts)
        .collect();
    assert_eq!(sizes.len(), 1, "the counts {n:?} mark the table");
    let size = sizes[0];
    // The table's first word lies three below its SIZE: two headers and SYMBOLS. Its own reference
    // is slot 5 of the image root, whose reference is the third word of the metadata segment.
    let table = size - 3;
    let metadata = (0..word(9) as usize)
        .map(|k| 10 + 3 * k)
        .find(|&toc| word(toc) == 1)
        .map(|toc| word(toc + 1) as usize / 8)
        .unwrap();
    let root = word(metadata + 2);
    // An object at the reference `o` starts at the file's word `table + (o − table's) / 8`.
    let at =
        |o: u64, table_ref: u64| (table as i64 + (o.wrapping_sub(table_ref) as i64 >> 3)) as u64;
    let nil = word(metadata + 1);
    let slot = special_objects::SYMBOL_TABLE;
    let table_ref = (slot..words)
        .filter(|&i| (i - slot..i).all(|k| word(k) == nil))
        .find(|&i| at(root, word(i)) == (i - slot - 2) as u64)
        .map(word)
        .unwrap();
    let first = at(word(size - 1), table_ref) as usize + 2;
    (size, first, nil)
}

/// *Images.* A completed Symbol outside the table — what `Symbol basicNew:` and `complete` leave — is
/// loaded, whether the table holds its spelling or not (RV-S1's finding 3): the table's Symbol of
/// the spelling stays the one a lookup and an interning answer, and the copy equals it by its bytes
/// and hash. One with another hash than its name's, or a name that is not UTF-8, is refused outside
/// the table too, since no completion leaves it.
#[test]
fn an_images_symbols_outside_the_table_are_loaded_when_a_completion_could_leave_them() {
    let saved_with = |stray: &[u8], flip: u32| {
        let mut image = Image::new(config(1));
        for i in 0..20 {
            image.hold(&name(i));
        }
        let hash = image.heap.symbol_hash(stray) ^ flip;
        let symbol = image.symbol_of(stray, hash);
        image.roots.push(symbol);
        let saved = image
            .heap
            .save(&mut [&mut image.roots], &ImageMeta::default())
            .unwrap();
        (saved, [image.pointers, image.symbol])
    };
    for (stray, interned) in [(name(3), true), (b"stray".to_vec(), false)] {
        let (saved, classes) = saved_with(&stray, 0);
        for frozen in [false, true] {
            let config = HeapConfig {
                frozen,
                ..config(1)
            };
            let mut image = Image::load(&saved, config, classes);
            for _ in 0..2 {
                let copy = *image.roots.last().unwrap();
                assert_eq!(image.check().symbols, 20);
                assert_eq!(
                    image.find(&stray),
                    interned.then(|| image.roots[HELD + 3]),
                    "never the copy"
                );
                assert_eq!(image.heap.bytes(copy), &stray[..]);
                assert_eq!(image.heap.ident_hash(copy), image.heap.symbol_hash(&stray));
                image.collect();
            }
            let copy = image.roots.len() - 1;
            let symbol = image.intern(&stray);
            assert_ne!(symbol, image.roots[copy], "the copy is not interned");
        }
    }
    for (stray, flip, what) in [
        (&b"stray"[..], 1, "a Symbol's stored hash is not its name's"),
        (&[0xFF, 0xFE][..], 0, "a Symbol's name is not UTF-8"),
    ] {
        let (saved, _) = saved_with(stray, flip);
        assert_eq!(
            Heap::load_configured(&saved, config(1)).map(|_| ()).err(),
            Some(ImageError::Corrupt(what))
        );
    }
}

/// *Images.* The loader refuses a table no probe can trust: an entry beyond an empty slot of its
/// probe sequence, a stored hash that is not its name's, a name that is not UTF-8, a spelling
/// twice, an entry that is no Symbol, wrong counts, a length that is no 2^k, a table past half full;
/// an image without a table; and a table, its array or an image root that is a value.
#[test]
fn an_image_with_a_table_no_probe_can_trust_is_refused() {
    const NAMES: usize = 37;
    let build = || {
        let mut image = Image::new(config(1));
        for i in 0..NAMES + 9 {
            image.hold(&name(i));
        }
        image.roots.truncate(HELD + NAMES);
        image.collect();
        image
    };
    let save = |image: &mut Image| {
        image
            .heap
            .save(&mut [&mut image.roots], &ImageMeta::default())
            .unwrap()
    };
    let refused = |saved: &[u8], what: &'static str| {
        let answer = Heap::load_configured(saved, config(1)).map(|_| ()).err();
        assert_eq!(answer, Some(ImageError::Corrupt(what)));
    };
    let mut image = build();
    let n = image.check();
    assert_eq!((n.symbols, n.tombstones, n.slots), (NAMES, 9, 128));
    let sound = save(&mut image);
    assert!(Heap::load_configured(&sound, config(1)).is_ok());

    // In the file: the counts, an immediate that is no tombstone, a tombstone more, a tombstone in
    // an entry's place.
    let (size, first, nil) = table_words(&sound, n);
    let patched = |at: usize, value: Oop| {
        let mut saved = sound.clone();
        saved[8 * at..8 * at + 8].copy_from_slice(&value.raw().to_le_bytes());
        saved
    };
    let wrong_counts = "symbol table: SIZE or TOMBSTONES is not its count";
    refused(&patched(size, count_oop(NAMES - 1)), wrong_counts);
    refused(&patched(size, count_oop(NAMES + 1)), wrong_counts);
    refused(&patched(size + 1, count_oop(8)), wrong_counts);
    refused(&patched(size + 1, Oop::from_raw(nil)), wrong_counts);
    let no_symbol = "symbol table: an entry that is no Symbol";
    let word = |i: usize| u64::from_le_bytes(sound[8 * i..8 * i + 8].try_into().unwrap());
    let tombstone = (first..first + n.slots)
        .find(|&i| word(i) == TOMBSTONE.raw())
        .unwrap();
    refused(&patched(tombstone, count_oop(7)), no_symbol);
    let entry = (first..first + n.slots)
        .find(|&i| Oop::from_raw(word(i)).is_reference() && word(i) != nil)
        .unwrap();
    refused(&patched(entry, TOMBSTONE), wrong_counts);
    // An entry whose header says it is completed and yet an identity object, which no completion
    // writes: the word index of its header by its distance from the array's.
    let array = word(size - symbol_table::SIZE + symbol_table::SYMBOLS);
    let header = first - 2 + (word(entry).wrapping_sub(array) as i64 / 8) as usize;
    let h0 = Header0::from_raw(word(header));
    assert!(h0.completed() && h0.branch() == Branch::Value, "a Symbol's");
    let identity = h0
        .with_flag(Header0::BRANCH, false)
        .with_reference_free(false)
        .with_ascii(false);
    refused(
        &patched(header, Oop::from_raw(identity.raw())),
        "a completed Symbol that is no byte value",
    );

    // In the heap: an entry moved past an empty slot.
    let mut image = build();
    let (_, slots) = image.table();
    let nil = image.heap.nil();
    let at = |image: &Image, k: usize| image.heap.slot(slots, k & (n.slots - 1));
    let from = (0..n.slots)
        .find(|&k| at(&image, k) == image.roots[HELD])
        .unwrap();
    let to = (from + 1..from + n.slots)
        .filter(|&k| at(&image, k) == nil)
        .nth(1)
        .unwrap();
    let moved = image.roots[HELD];
    image.heap.set_slot(slots, from, TOMBSTONE);
    image.heap.set_slot(slots, to & (n.slots - 1), moved);
    let (table, _) = image.table();
    image
        .heap
        .set_slot(table, symbol_table::TOMBSTONES, count_oop(10));
    refused(
        &save(&mut image),
        "symbol table: a Symbol beyond an empty slot of its probe sequence",
    );

    // A stored hash that is not the name's, its entry where that hash puts it.
    let put = |image: &mut Image, entry: Oop| {
        let (table, slots) = image.table();
        let nil = image.heap.nil();
        let mut at = image.heap.ident_hash(entry) as usize & (n.slots - 1);
        while image.heap.slot(slots, at) != nil {
            at = (at + 1) & (n.slots - 1);
        }
        image.heap.set_slot(slots, at, entry);
        image
            .heap
            .set_slot(table, symbol_table::SIZE, count_oop(NAMES + 1));
        image.roots.push(entry);
    };
    let mut image = build();
    let hash = image.heap.symbol_hash(b"other");
    let symbol = image.symbol_of(b"other", hash ^ 1);
    put(&mut image, symbol);
    refused(
        &save(&mut image),
        "a Symbol's stored hash is not its name's",
    );

    // A spelling twice.
    let mut image = build();
    let hash = image.heap.symbol_hash(&name(3));
    let symbol = image.symbol_of(&name(3), hash);
    put(&mut image, symbol);
    refused(&save(&mut image), "symbol table: a spelling twice");

    // An entry of another class, and an uncompleted Symbol.
    let mut image = build();
    let string = image
        .heap
        .classes_mut()
        .define(record(Format::Bytes, Branch::Value, Oop::NULL))
        .unwrap();
    let symbol = image.symbol;
    image.symbol = string;
    let hash = image.heap.symbol_hash(b"other");
    let other = image.symbol_of(b"other", hash);
    put(&mut image, other);
    refused(&save(&mut image), no_symbol);
    let mut image = build();
    let w = image.heap.worker();
    let request = AllocRequest::bytes(symbol, 5).in_branch(Branch::Value);
    let raw = image.heap.alloc(w, &mut image.roots, request).unwrap();
    image.heap.set_bytes(raw, b"other");
    put(&mut image, raw);
    refused(&save(&mut image), no_symbol);

    // A name that is not UTF-8.
    let mut image = build();
    let not_text = [0xFF, 0xFE];
    let hash = image.heap.symbol_hash(&not_text);
    let symbol = image.symbol_of(&not_text, hash);
    put(&mut image, symbol);
    refused(&save(&mut image), "a Symbol's name is not UTF-8");

    // A table past half full by its tombstones alone, and by both.
    for (names, tombstones) in [(0, 9), (4, 5), (8, 1)] {
        let mut image = Image::new(config(1));
        let array = image.array(16, Branch::Identity);
        let (table, _) = image.table();
        image.heap.set_slot(table, symbol_table::SYMBOLS, array);
        for i in 0..names {
            image.hold(&name(i));
        }
        let nil = image.heap.nil();
        for _ in 0..tombstones {
            let at = (0..16).find(|&k| image.heap.slot(array, k) == nil).unwrap();
            image.heap.set_slot(array, at, TOMBSTONE);
        }
        let left = count_oop(tombstones);
        image.heap.set_slot(table, symbol_table::TOMBSTONES, left);
        refused(
            &save(&mut image),
            "symbol table: more than half its slots in use",
        );
    }

    // No table: slot 5 `nil`, an immediate, format 1's two slots; an image root of another length,
    // whatever its table is.
    let shape = "symbol table: its shape";
    for table in [None, Some(TOMBSTONE)] {
        let mut image = build();
        let root = image.heap.image_root();
        let word = table.unwrap_or(image.heap.nil());
        image
            .heap
            .set_slot(root, special_objects::SYMBOL_TABLE, word);
        refused(&save(&mut image), shape);
    }
    let mut image = build();
    let old = image.array(2, Branch::Identity);
    let (_, slots) = image.table();
    image.heap.set_slot(old, symbol_table::SYMBOLS, slots);
    image
        .heap
        .set_slot(old, symbol_table::SIZE, count_oop(NAMES));
    let root = image.heap.image_root();
    image
        .heap
        .set_slot(root, special_objects::SYMBOL_TABLE, old);
    refused(&save(&mut image), shape);
    let no_root = "the image root is no special-objects array";
    for len in [special_objects::COUNT - 1, special_objects::COUNT + 1] {
        let mut image = build();
        let root = image.array(len, Branch::Identity);
        for k in 0..len.min(special_objects::COUNT) {
            let value = image.heap.slot(image.heap.image_root(), k);
            image.heap.set_slot(root, k, value);
        }
        image.heap.set_image_root(root);
        refused(&save(&mut image), no_root);
    }

    // The array, the table or the root a value, completed or not: it would be frozen with the code,
    // its entries no longer weak.
    let no_slots = "symbol table: its slots are no Array of 2^k, k at least 3";
    for completed in [false, true] {
        for (of, what) in [(0, no_slots), (1, shape), (2, no_root)] {
            let mut image = build();
            let (table, slots) = image.table();
            let root = image.heap.image_root();
            let old = [slots, table, root][of];
            let len = image.heap.len(old);
            let value = image.array(len, Branch::Value);
            for k in 0..len {
                image.heap.set_slot(value, k, image.heap.slot(old, k));
            }
            if completed {
                image.heap.complete_value(value, 7).unwrap();
            }
            match of {
                0 => image.heap.set_slot(table, symbol_table::SYMBOLS, value),
                1 => image
                    .heap
                    .set_slot(root, special_objects::SYMBOL_TABLE, value),
                _ => image.heap.set_image_root(value),
            }
            refused(&save(&mut image), what);
        }
    }

    // A length that is no 2^k, and a table past half full, the entries of each placed by their
    // hashes.
    for (slots, names, what) in [
        (
            96,
            4,
            "symbol table: its slots are no Array of 2^k, k at least 3",
        ),
        (
            4,
            1,
            "symbol table: its slots are no Array of 2^k, k at least 3",
        ),
        (16, 9, "symbol table: more than half its slots in use"),
    ] {
        let mut image = Image::new(config(1));
        let request = AllocRequest::pointers(image.pointers, slots);
        let w = image.heap.worker();
        let array = image.heap.alloc(w, &mut image.roots, request).unwrap();
        let (table, _) = image.table();
        image.heap.set_slot(table, symbol_table::SYMBOLS, array);
        for i in 0..names {
            let hash = image.heap.symbol_hash(&name(i));
            let symbol = image.symbol_of(&name(i), hash);
            image.roots.push(symbol);
            let nil = image.heap.nil();
            let mut at = hash as usize % slots;
            while image.heap.slot(array, at) != nil {
                at = (at + 1) % slots;
            }
            image.heap.set_slot(array, at, symbol);
        }
        image
            .heap
            .set_slot(table, symbol_table::SIZE, count_oop(names));
        refused(&save(&mut image), what);
    }
}

/// What the collections of a run left: every slot, the numbers and the Symbols dropped, after each.
type Settled = Vec<(Vec<Slot>, SymbolCounts, u64)>;

/// A table of every kind of slot, settled by two collections as `config` says: `saved` loaded, its
/// `names` Symbols in the frozen region or, without one, every third of them held; as many run-time
/// names again, a third of them held by a root and a third only by what a held object's slot
/// reaches, the others dropped, tombstones for the second collection, before which as many are
/// interned once more, all held.
fn settled(saved: &[u8], names: usize, config: HeapConfig, classes: [ClassIndex; 2]) -> Settled {
    let mut image = Image::load(saved, config, classes);
    let mut at = 0;
    image.roots.retain(|_| {
        at += 1;
        at <= HELD || (at - 1 - HELD).is_multiple_of(3)
    });
    let w = image.heap.worker();
    for i in names..2 * names {
        let symbol = image.intern(&name(i));
        match i % 3 {
            0 => image.roots.push(symbol),
            1 => {
                image.roots.push(symbol);
                let request = AllocRequest::pointers(image.pointers, 1);
                let holder = image.heap.alloc(w, &mut image.roots, request).unwrap();
                let symbol = image.roots.pop().unwrap();
                image.heap.set_slot(holder, 0, symbol);
                image.roots.push(holder);
            }
            _ => {}
        }
    }
    let mut settled = Settled::new();
    let mut collect = |image: &mut Image| {
        let dropped = image.heap.stats().symbols_dropped;
        image.collect();
        let counts = image.check();
        let dropped = image.heap.stats().symbols_dropped - dropped;
        settled.push((image.slots(), counts, dropped));
    };
    collect(&mut image);
    for i in 2 * names..3 * names {
        image.hold(&name(i));
    }
    collect(&mut image);
    settled
}

/// Undoes [`share_symbols_here`] when a test ends.
struct Sharing;

impl Drop for Sharing {
    fn drop(&mut self) {
        share_symbols_here(SYMBOL_PIECE, SYMBOL_PIECE);
    }
}

/// *The shared pass* (ADR-038 H (d); slice WS-S3). The threads' pass leaves what the serial copy's
/// leaves — every slot, `SIZE`, `TOMBSTONES`, the Symbols dropped — whatever the threads and the
/// pieces: more threads than slots, a piece of one slot, pieces that do not divide the table, one
/// longer than it; in a copy and in a compaction, the frozen region holding Symbols or none.
#[test]
fn the_shared_pass_settles_every_table_as_the_serial_copy_does() {
    let _sharing = Sharing;
    for names in [0, 1, 3, 40, 1500] {
        let (saved, classes) = saved_image(names);
        for frozen in [false, true] {
            let config = |threads, compaction| HeapConfig {
                frozen,
                compaction,
                ..config(threads)
            };
            let serial = settled(&saved, names, config(0, Compaction::Never), classes);
            assert_eq!(last_symbol_pass(), None, "the serial copy shares nothing");
            let slots = serial[0].0.len();
            for threads in [2, 3, 8, 16] {
                for piece in [1, 5, 64, SYMBOL_PIECE] {
                    if slots / piece > 2000 {
                        continue;
                    }
                    for compaction in [Compaction::Never, Compaction::Always] {
                        share_symbols_here(0, piece);
                        let shared = settled(&saved, names, config(threads, compaction), classes);
                        let what = format!(
                            "{names} names, {slots} slots, region {frozen}: {compaction:?} at \
                             {threads} threads by {piece}"
                        );
                        assert!(last_symbol_pass().is_some(), "{what}: shared");
                        for (k, (shared, serial)) in shared.iter().zip(&serial).enumerate() {
                            assert_eq!(shared.1, serial.1, "{what}: collection {k}");
                            assert_eq!(shared.2, serial.2, "{what}: collection {k}, dropped");
                            assert!(shared.0 == serial.0, "{what}: collection {k}, a slot");
                        }
                    }
                }
            }
        }
    }
}

/// *The shared pass* at the shipped piece: a table is shared where each thread of the collection has
/// a piece of it, and stays on the leader at one slot size less and at one thread; the tables are
/// the serial copy's either way.
#[test]
fn a_table_is_shared_where_each_thread_has_a_piece_of_it() {
    // The tables hold 4 to 8 slots a name after a rehash; the run triples the names.
    for names in [SYMBOL_PIECE / 16, SYMBOL_PIECE, 4 * SYMBOL_PIECE] {
        let (saved, classes) = saved_image(names);
        let serial = settled(&saved, names, config(0), classes);
        let slots = serial[1].0.len();
        for threads in [1, 2, 4, 8, 16] {
            for compaction in [Compaction::Never, Compaction::Always] {
                let config = HeapConfig {
                    compaction,
                    ..config(threads)
                };
                last_symbol_pass();
                let what = format!("{slots} slots, {compaction:?} at {threads} threads");
                assert!(settled(&saved, names, config, classes) == serial, "{what}");
                assert_eq!(
                    last_symbol_pass().is_some(),
                    threads > 1 && slots >= threads as usize * SYMBOL_PIECE,
                    "{what}: shared"
                );
            }
        }
    }
}

/// *The shared pass* begins after the last copy: a chain of ephemerons, each one's key and Symbol
/// held by the value side of the one before it alone, so that the last Symbol is reached at the
/// end of the fixpoint. Every one is kept, and the Symbol of an ephemeron whose key nothing holds
/// is dropped, as the serial copy does it; the leader's own pass over a table not shared alike.
#[test]
fn the_shared_pass_sees_what_the_ephemerons_fixpoint_reached_last() {
    const CHAIN: usize = 300;
    let _sharing = Sharing;
    let forms = [0, usize::MAX / 64].map(|least| collectors().map(|(w, c)| (least, w, c)));
    for (least, what, config) in forms.into_iter().flatten() {
        share_symbols_here(least, 16);
        let mut image = Image::new(config);
        let ephemeron = image
            .heap
            .classes_mut()
            .define(record(Format::Ephemeron, Branch::Identity, Oop::NULL))
            .unwrap();
        let w = image.heap.worker();
        let key = |image: &mut Image| {
            let request = AllocRequest::pointers(image.pointers, 1);
            image.heap.alloc(w, &mut image.roots, request).unwrap()
        };
        // Roots: the first key, the ephemerons last to first, then while the chain is laid out
        // the current key.
        let first = key(&mut image);
        image.roots.push(first);
        image.roots.push(first);
        for i in 0..CHAIN {
            let current = image.roots.len() - 1;
            let next = key(&mut image);
            image.roots.push(next);
            let symbol = image.intern(&name(i));
            image.roots.push(symbol);
            let request = AllocRequest::new(ephemeron, Format::Ephemeron, 3);
            let link = image.heap.alloc(w, &mut image.roots, request).unwrap();
            for (slot, root) in [current, current + 1, current + 2].into_iter().enumerate() {
                image.heap.set_slot(link, slot, image.roots[root]);
            }
            let next = image.roots[current + 1];
            image.roots.truncate(current);
            image.roots.push(link);
            image.roots.push(next);
        }
        // One more ephemeron whose key nothing else holds, its Symbol dropped with it.
        let lost = key(&mut image);
        image.roots.push(lost);
        let symbol = image.intern(b"lost");
        image.roots.push(symbol);
        let request = AllocRequest::new(ephemeron, Format::Ephemeron, 3);
        let link = image.heap.alloc(w, &mut image.roots, request).unwrap();
        let symbol = image.roots.pop().unwrap();
        let lost = image.roots.pop().unwrap();
        image.heap.set_slot(link, 0, lost);
        image.heap.set_slot(link, 1, image.heap.nil());
        image.heap.set_slot(link, 2, symbol);
        *image.roots.last_mut().unwrap() = link;
        for _ in 0..3 {
            image.collect();
            let counts = image.check();
            assert_eq!((counts.symbols, counts.tombstones), (CHAIN, 1), "{what}");
            for i in 0..CHAIN {
                assert!(image.find(&name(i)).is_some(), "{what}: link {i}");
            }
            assert_eq!(image.find(b"lost"), None, "{what}");
        }
        assert_eq!(
            last_symbol_pass().is_some(),
            least == 0 && what.contains("parallel"),
            "{what}: shared"
        );
    }
}

/// *The shared pass* is the helpers' too: over a table of many pieces a helper settles some, in a
/// copy and in a compaction.
#[test]
fn the_helpers_take_pieces_of_the_shared_pass() {
    let _sharing = Sharing;
    share_symbols_here(0, 64);
    for compaction in [Compaction::Never, Compaction::Always] {
        let mut image = Image::new(HeapConfig {
            compaction,
            ..config(4)
        });
        for i in 0..20_000 {
            image.hold(&name(i));
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut helped = 0;
        while helped == 0 {
            image.collect();
            helped = last_symbol_pass().expect("the pass was shared");
            assert!(
                std::time::Instant::now() < deadline,
                "{compaction:?}: no helper settled a piece in a minute"
            );
        }
        assert_eq!(image.check().symbols, 20_000);
    }
}

/// The table's entries and tombstones with their places, by spelling.
fn taken(image: &Image) -> Vec<(usize, Slot)> {
    let (_, slots) = image.table();
    let nil = image.heap.nil();
    (0..image.heap.len(slots))
        .filter_map(|at| match image.heap.slot(slots, at) {
            entry if entry == nil => None,
            TOMBSTONE => Some((at, Slot::Tombstone)),
            entry => Some((at, Slot::Symbol(image.heap.bytes(entry).to_vec()))),
        })
        .collect()
}

/// *The array's place reserved* (slice WS-S3b) for an array the copy lays out by another rule than a
/// young, short one: in an attempt's chunk, whose copy goes to the label's (ADR-032 A.4), and of
/// 2^24 slots, whose length is a word of its own behind the headers. Each collector leaves the
/// serial copy's table, shared or on the leader, twice: the second collection reads what the first
/// one stored, tombstones among it. The array keeps its hash, tag, ID and label.
#[test]
fn a_labelled_array_and_one_of_overflow_length_are_settled_from_their_reservation() {
    const NAMES: usize = 3000;
    const LABEL: AttemptId = AttemptId(7);
    let _sharing = Sharing;
    for (what, slots, labelled) in [
        ("labelled", slots_for(NAMES), true),
        ("overflow length", 1 << 24, false),
    ] {
        let mut serial = None;
        for (collector, config) in collectors() {
            // The long array, 128 MiB, is for the copies alone: the compaction reserves nothing.
            if !labelled && collector.contains("compaction") {
                continue;
            }
            for least in [0, usize::MAX / 64] {
                if least > 0 && !collector.contains("parallel") {
                    continue;
                }
                share_symbols_here(least, SYMBOL_PIECE / 8);
                let mut image = Image::new(config);
                let w = image.heap.worker();
                if labelled {
                    image.heap.begin_attempt(w, LABEL);
                }
                let request = AllocRequest::pointers(image.pointers, slots).with_tag(Tag(5));
                let array = image.heap.alloc(w, &mut image.roots, request).unwrap();
                let (table, _) = image.table();
                image.heap.set_slot(table, symbol_table::SYMBOLS, array);
                if labelled {
                    image.heap.end_attempt(w, LABEL).unwrap();
                }
                // What its headers and the serial steps carry: hash, tag, ID and label.
                let kept = |image: &mut Image| {
                    let array = image.table().1;
                    (
                        image.heap.ident_hash(array),
                        image.heap.tag(array),
                        image.heap.object_id(w, array).unwrap(),
                        image.heap.attempt_of(array),
                    )
                };
                let before = kept(&mut image);
                assert_eq!((before.1, before.3), (Tag(5), labelled.then_some(LABEL)));
                for i in 0..NAMES {
                    image.hold(&name(i));
                }
                let mut left = Vec::new();
                for held in [2 * NAMES / 3, NAMES / 3] {
                    image.roots.truncate(HELD + held);
                    image.collect();
                    let counts = image.check();
                    assert_eq!(
                        (counts.slots, counts.symbols, counts.tombstones),
                        (slots, held, NAMES - held),
                        "{what}, {collector}"
                    );
                    assert_eq!(kept(&mut image), before, "{what}, {collector}");
                    left.push(taken(&image));
                }
                assert_eq!(
                    last_symbol_pass().is_some(),
                    least == 0 && collector.contains("parallel"),
                    "{what}, {collector}: shared"
                );
                let serial = serial.get_or_insert_with(|| left.clone());
                assert!(left == *serial, "{what}, {collector}: a slot");
            }
        }
    }
}

/// *The leader's pass* begins before the helpers have left the copy's job (slice WS-S3c): at 12 to
/// 15 threads, where a small table is not shared, every helper that took a seat is held at its exit,
/// its lane still in its hands, until the leader has settled the table. The table, the counts and
/// the Symbols dropped are the serial copy's, a re-form's rebuild among them; a leader that waited
/// for the helpers first would wait for ever.
#[test]
fn the_leader_settles_while_the_helpers_leave() {
    /// Undoes [`hold_helpers_here`] when the test ends.
    struct Holding;
    impl Drop for Holding {
        fn drop(&mut self) {
            hold_helpers_here(false);
        }
    }
    const NAMES: usize = 3000;
    let (saved, classes) = saved_image(NAMES);
    let run = |threads: u32, frozen: bool| {
        let config = HeapConfig {
            frozen,
            ..config(threads)
        };
        let settled = settled(&saved, NAMES, config, classes);
        // And a re-form, whose copy rebuilds the table, after a collection that made the threads.
        let mut image = Image::load(
            &saved,
            HeapConfig {
                frozen: true,
                ..config
            },
            classes,
        );
        image.collect();
        image.roots.truncate(HELD + NAMES / 2);
        image.heap.collect_code_garbage(&mut [&mut image.roots]);
        (settled, image.check(), image.slots())
    };
    for frozen in [false, true] {
        let serial = run(0, frozen);
        let slots = serial.0[1].0.len();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        for threads in 12..=15 {
            assert!(slots < threads as usize * SYMBOL_PIECE, "not shared");
            let _holding = Holding;
            let mut held = Some(0);
            while held == Some(0) {
                hold_helpers_here(true);
                let what = format!("region {frozen}, {threads} threads");
                assert!(run(threads, frozen) == serial, "{what}");
                assert_eq!(last_symbol_pass(), None, "{what}: not shared");
                held = hold_helpers_here(false);
                assert!(
                    std::time::Instant::now() < deadline,
                    "{what}: no helper took a seat in a minute"
                );
            }
        }
    }
}

/// *A collection's threads* (ADR-032 D.4; slice WS-S3c) are counted without the table's array,
/// which no thread copies: a table 32 times as long plans what the short one plans, at the first
/// collection after the load, whose L is the image's, after a copy, after a compaction and after a
/// re-form, which shortens the table; the live words reported hold the array. A heap of an
/// application's size plans the knee with either.
#[test]
fn a_collections_threads_are_counted_without_the_tables_array() {
    const NAMES: usize = 1000;
    const V0: usize = 1 << 12;
    const KNEE: u32 = 15;
    let short = slots_for(NAMES);
    for (ballast, knee) in [(6 * V0, false), (40 * V0, true)] {
        for (compaction, frozen) in [
            (Compaction::Never, false),
            (Compaction::Always, false),
            (Compaction::Never, true),
        ] {
            let plans = [short, 32 * short].map(|slots| {
                let mut built = Image::new(config(1));
                let array = built.array(slots, Branch::Identity);
                let (table, _) = built.table();
                built.heap.set_slot(table, symbol_table::SYMBOLS, array);
                for i in 0..NAMES {
                    built.hold(&name(i));
                }
                let held = built.array(ballast, Branch::Identity);
                built.roots.push(held);
                let saved = built
                    .heap
                    .save(&mut [&mut built.roots], &ImageMeta::default())
                    .unwrap();
                let config = HeapConfig {
                    copy_break_even_words: V0,
                    compaction,
                    frozen,
                    ..config(KNEE)
                };
                let mut image = Image::load(&saved, config, [built.pointers, built.symbol]);
                assert_eq!(image.numbers().slots, slots, "the table's length kept");
                let mut plans = Vec::new();
                for round in 0..4 {
                    let array = image.numbers().slots + HEADER_WORDS;
                    let live = image.heap.shared.live.load(Ordering::Relaxed);
                    let copied = live - array;
                    let planned = image.heap.shared.collection_threads(Cause::Requested);
                    let what = format!("{compaction:?}, region {frozen}, {slots} slots: {round}");
                    assert_eq!(planned, (copied / V0).min(KNEE as usize), "{what}");
                    assert_eq!(knee, planned == KNEE as usize, "{what}: {planned}");
                    assert!(planned > 4, "{what}: {planned}");
                    if round > 0 {
                        let reported = image.heap.stats().last_live_words;
                        assert_eq!(reported, live as u64, "{what}: the array is live");
                    }
                    plans.push((planned, copied));
                    // The heap grows between the collections, so that a count that stayed the load's
                    // or an earlier collection's fails (the review's finding 1).
                    let more = image.array(V0, Branch::Identity);
                    image.roots.push(more);
                    if frozen && round == 1 {
                        image.heap.collect_code_garbage(&mut [&mut image.roots]);
                        assert_eq!(image.numbers().slots, short, "the re-form shortens it");
                    } else {
                        image.collect();
                    }
                }
                plans
            });
            assert_eq!(plans[0], plans[1], "{compaction:?}, region {frozen}");
        }
    }
}
