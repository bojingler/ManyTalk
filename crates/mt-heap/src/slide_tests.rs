//! The layout oracle (ADR-034 E.4; slice WS-RC0), `crate::slide_oracle`, against the copy and
//! against its own seeded defects: the same heap built twice from one seed, compacted once by the
//! oracle and copied once by the serial `Copier`, keeps the same survivors up to isomorphism with
//! every H1 word for word (a deferred key's settled at its claim, A.2), the same words, IDs, weak
//! referents, ephemerons, Symbols and references into a discarded chunk cleared, the labels'
//! contents, and lays the survivors out in address order from the base with no gap (A.8); the
//! roots' two visits and their records run end to end, the lent roots of a stopped worker
//! included; collections fall at the same allocations whichever method runs (A.8); and each of
//! E.4's seeded defects this slice can catch is caught by its named check.

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{AttemptId, Branch, ClassIndex, ObjectId, Oop, WorkerId};

use crate::copy_tests::{
    Collection, KEPT, ORACLE, Rng, assert_partition, assert_walkable, build_into, classes, config,
    delta, fingerprint, workload_under,
};
use crate::slide_oracle::{
    BLOCK_WORDS, Bitmap, Defect, REGION_WORDS, Summary, compact_here, seed_defect,
};
use crate::symbols::SymbolCounts;
use crate::{AllocRequest, ClassRecord, GcStats, Heap, HeapConfig, RootSet, Roots, Visit};

#[test]
fn the_summary_answers_every_words_new_index_by_regions_and_blocks() {
    // A.3: new(A) = D(r) + offset(b) + popcount(bits of b below A) is the number of live words
    // below A, for every word up to the top, with runs of live words inside a block, across blocks
    // and across several regions.
    let mut rng = Rng(0x5DEE_CE66_D1CE_4E5B);
    for top in [
        0,
        1,
        BLOCK_WORDS - 1,
        BLOCK_WORDS,
        BLOCK_WORDS + 1,
        REGION_WORDS - 1,
        REGION_WORDS,
        3 * REGION_WORDS + 17,
        10 * REGION_WORDS,
    ] {
        let mut bits = Bitmap::new(top);
        let mut live = vec![false; top];
        let mut i = 0;
        while i < top {
            let longest = if rng.next(20) == 0 {
                3 * REGION_WORDS as u64
            } else {
                40
            };
            let run = 1 + rng.next(longest) as usize;
            if rng.next(3) != 0 {
                bits.set_range(i, (i + run).min(top));
                live[i..(i + run).min(top)].fill(true);
            }
            i += run;
        }
        let summary = Summary::new(&bits, top);
        let mut below = 0;
        for a in 0..=top {
            assert_eq!(summary.new_index(&bits, a), below, "word {a} of {top}");
            assert_eq!(
                bits.next_set(a, top),
                (a..top).find(|&j| live[j]),
                "the next live word from {a} of {top}"
            );
            if a < top && live[a] {
                below += 1;
            }
        }
        assert_eq!(summary.live(), below);
    }
}

/// The copy's test heap ([`build`]: sharing, cycles, wide objects, bytes, words, overflow lengths,
/// weak objects of three treatments, ephemerons, values, IDs, a kept and a discarded label,
/// garbage) with an image root whose symbol table holds seven Symbols — two rooted, one a literal
/// frame reaches, four only the table holds —, and a chain of fifty ephemerons each of whose value
/// is the next one's key, the first key rooted, in an array the oracle's marking stack pops last one
/// first: each later one is decided first and deferred, its key's header marked and threaded, and
/// released when the one before it reaches its key (ADR-023 D.1; the claim's settlement, ADR-034
/// A.2). The roots: the
/// heap's root array, the image root, the chain's array, two Symbols.
pub(crate) fn fixture(threads: u32) -> (Heap, RootSet, Vec<(usize, ObjectId)>) {
    fixture_with(crate::copy_tests::config(threads))
}

/// [`fixture`] on a heap made as `config` says (the compaction's tests: `--gc-compact always`).
pub(crate) fn fixture_with(config: HeapConfig) -> (Heap, RootSet, Vec<(usize, ObjectId)>) {
    let mut heap = Heap::new(config);
    let (mut roots, ids) = build_into(&mut heap, 40_000);
    let w = heap.worker();
    let small = |n: i64| Oop::small_integer(n).unwrap();
    let symbol_class = heap
        .classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: mt_core::Format::Bytes,
            branch: Branch::Value,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .unwrap();
    let pointers = classes(&heap).pointers;
    let names = [
        "alpha", "beta", "delta", "epsilon", "gamma", "kappa", "omega",
    ];
    let mut symbols = Vec::new();
    for name in names {
        let symbol = heap
            .alloc(
                w,
                &mut roots,
                AllocRequest::bytes(symbol_class, name.len()).in_branch(Branch::Value),
            )
            .unwrap();
        heap.set_bytes(symbol, name.as_bytes());
        heap.complete_value(symbol, heap.symbol_hash(name.as_bytes()))
            .unwrap();
        roots.push(symbol);
        symbols.push(symbol);
    }
    let object = |heap: &mut Heap, roots: &mut RootSet, len: usize| {
        let o = heap
            .alloc(w, roots, AllocRequest::pointers(pointers, len))
            .unwrap();
        roots.push(o);
        o
    };
    let c = classes(&heap);
    let mut keys = Vec::new();
    for _ in 0..51 {
        let key = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 1))
            .unwrap();
        roots.push(key);
        keys.push(roots.len() - 1);
    }
    let mut ephemerons = Vec::new();
    for _ in 0..50 {
        let e = heap
            .alloc(
                w,
                &mut roots,
                AllocRequest::new(c.ephemeron, mt_core::Format::Ephemeron, 2)
                    .with_tag(mt_core::Tag(5)),
            )
            .unwrap();
        roots.push(e);
        ephemerons.push(roots.len() - 1);
    }
    let links = object(&mut heap, &mut roots, 51);
    let array = object(&mut heap, &mut roots, 16);
    let table = object(&mut heap, &mut roots, symbol_table::SLOT_COUNT);
    let special = object(&mut heap, &mut roots, special_objects::COUNT);
    let literals = object(&mut heap, &mut roots, 1);
    // No allocation from here on: the oops stay where they are.
    for k in 0..50 {
        let e = roots[ephemerons[k]];
        heap.set_slot(e, 0, roots[keys[k]]);
        heap.set_slot(e, 1, roots[keys[k + 1]]);
        heap.set_slot(links, k, e);
    }
    heap.set_slot(links, 50, roots[keys[0]]);
    let symbols: Vec<Oop> = symbols
        .iter()
        .map(|&s| roots.oops[roots.iter().position(|&o| o == s).unwrap()])
        .collect();
    // Hashed, as the builder lays the table out (ADR-038 B), every free slot the current nil.
    let nil = heap.nil();
    for i in 0..16 {
        heap.set_slot(array, i, nil);
    }
    let hashes = names.map(|name| heap.symbol_hash(name.as_bytes()));
    for (&symbol, at) in symbols.iter().zip(crate::symbols::places(hashes, 16)) {
        heap.set_slot(array, at, symbol);
    }
    heap.set_slot(table, symbol_table::SYMBOLS, array);
    heap.set_slot(table, symbol_table::SIZE, small(names.len() as i64));
    heap.set_slot(table, symbol_table::TOMBSTONES, small(0));
    heap.set_slot(special, special_objects::SYMBOL_TABLE, table);
    heap.set_slot(special, special_objects::SPECIAL_SELECTORS, literals);
    heap.set_slot(literals, 0, symbols[2]);
    heap.set_image_root(special);
    let root = roots[0];
    roots.oops = vec![root, special, links, symbols[1], symbols[6]];
    (heap, roots, ids)
}

/// The spellings of the image's symbol table, in slot order, and its numbers, its invariants
/// checked (`SharedHeap::check_symbols`).
pub(crate) fn symbols_of(heap: &Heap) -> (Vec<String>, SymbolCounts) {
    let counts = heap
        .check_symbols()
        .unwrap_or_else(|fault| panic!("{fault}"));
    let spellings = heap
        .symbols()
        .into_iter()
        .map(|symbol| String::from_utf8(heap.bytes(symbol).to_vec()).unwrap())
        .collect();
    (spellings, counts)
}

/// The kept label's ranges, and whether every object of the label the root array holds lies in
/// them and no other object of it does (A.7: labelled objects slide within their chunks).
pub(crate) fn label_ranges(heap: &Heap, roots: &RootSet) -> (usize, bool) {
    let mut ranges = Vec::new();
    heap.attempt_chunk_ranges(KEPT, &mut ranges);
    let root = roots[0];
    let objects = heap.len(root) * 10;
    let inside = |o: Oop| ranges.iter().any(|&(s, e)| s <= o.raw() && o.raw() < e);
    let exact = (0..heap.len(root)).all(|i| {
        let o = heap.slot(root, i);
        let labelled = (objects / 3..objects / 2).contains(&(i * 10));
        !o.is_reference() || inside(o) == labelled
    });
    (ranges.len(), exact)
}

/// ADR-034 E.4 (the oracle `Copier` collecting the same heap) and A.8 (the layout): two rounds of
/// each method over the fixture.
#[test]
fn the_layout_oracle_keeps_what_the_copy_keeps_and_lays_it_out_in_address_order() {
    let (mut copied, mut croots, cids) = fixture(ORACLE);
    let (mut slid, mut sroots, sids) = fixture(1);
    assert_eq!(cids, sids, "one heap, built twice");
    // The survivors' order before the compaction, by their IDs: a slide keeps it (A.8).
    let w = slid.worker();
    let ordered = |heap: &mut Heap, roots: &RootSet| {
        let mut by_address: Vec<(u64, ObjectId)> = sids
            .iter()
            .map(|&(i, id)| (heap.slot(roots[0], i).raw(), id))
            .collect();
        by_address.sort_unstable();
        by_address.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    let before = ordered(&mut slid, &sroots);
    let (labels_before, _) = label_ranges(&slid, &sroots);
    for round in 1..=2 {
        let what = format!("round {round}");
        let b = copied.stats();
        copied.collect(&mut [&mut croots]);
        let copy: Collection = delta(&b, &copied.stats(), copied.capacity_words());
        let b = slid.stats();
        slid.collect_by_slide_oracle(&mut [&mut sroots]);
        let compaction = delta(&b, &slid.stats(), slid.capacity_words());
        assert_eq!(compaction, copy, "{what}: what the collections did");
        if round == 1 {
            assert!(copy.discarded_cleared > 0, "the discarded label matters");
            assert!(copy.weak_cleared > 0 && copy.weak_strong > 0);
            assert!(copy.ephemerons_cleared > 0);
            // The chain: forty-nine deferred and released, one at a time, every pair kept.
            assert!(slid.stats().ephemerons_deferred >= 49);
            let links = sroots[2];
            for k in 0..49 {
                let e = slid.slot(links, k);
                assert_eq!(
                    slid.slot(e, 1),
                    slid.slot(slid.slot(links, k + 1), 0),
                    "link {k}"
                );
            }
            assert!(
                slid.slot(slid.slot(links, 49), 1).is_reference(),
                "the last value kept"
            );
        }
        assert!(
            fingerprint(&slid, &sroots) == fingerprint(&copied, &croots),
            "{what}: the survivors differ from the copy's up to isomorphism, H1 word for word"
        );
        assert_eq!(
            symbols_of(&slid),
            symbols_of(&copied),
            "{what}: the Symbols"
        );
        let (mut spellings, counts) = symbols_of(&slid);
        spellings.sort();
        assert_eq!(spellings, ["beta", "delta", "omega"], "{what}");
        assert_eq!(
            counts,
            SymbolCounts {
                slots: 16,
                symbols: 3,
                tombstones: 4
            },
            "{what}: each dropped Symbol's slot a tombstone"
        );
        assert_eq!(slid.stats().symbols_dropped, 4, "{what}");
        for &(i, id) in &sids {
            assert_eq!(
                slid.object_id(w, slid.slot(sroots[0], i)).unwrap(),
                id,
                "{what}"
            );
        }
        assert_eq!(slid.id_count(), sids.len(), "{what}");
        assert_partition(&slid, &what);
        assert_walkable(&slid, &what);
        assert_eq!(
            slid.used_words() as u64,
            compaction.live,
            "{what}: the survivors from the base with no gap, the top the live words"
        );
        assert_eq!(
            ordered(&mut slid, &sroots),
            before,
            "{what}: address order kept"
        );
        let (labels, exact) = label_ranges(&slid, &sroots);
        assert!(exact, "{what}: the kept label holds exactly its objects");
        assert!(
            (1..=labels_before).contains(&labels),
            "{what}: {labels} ranges of the kept label, {labels_before} before"
        );
    }
    slid.shared()
        .verify_heap()
        .expect("the verifier after both rounds");
}

/// A copy after a compaction and a compaction after a copy (A.8: the method may change at every
/// full collection), with allocation between them: the graph is what it was.
#[test]
fn copies_and_compactions_alternate_over_one_heap() {
    let (mut heap, mut roots, ids) = fixture(1);
    let w = heap.worker();
    let pointers = classes(&heap).pointers;
    let graph = |heap: &Heap, roots: &RootSet| fingerprint(heap, roots);
    heap.collect(&mut [&mut roots]);
    let mut expected = graph(&heap, &roots);
    for round in 0..6 {
        // Garbage and a new survivor between collections.
        for k in 0..2000 {
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(pointers, 1 + k % 9))
                .unwrap();
            if k == 1999 {
                heap.set_slot(roots[0], round, o);
            }
        }
        expected = {
            let now = graph(&heap, &roots);
            assert_ne!(now, expected, "the new survivor changes the graph");
            now
        };
        if round % 2 == 0 {
            heap.collect_by_slide_oracle(&mut [&mut roots]);
        } else {
            heap.collect(&mut [&mut roots]);
        }
        assert_eq!(graph(&heap, &roots), expected, "round {round}");
        for &(i, id) in &ids {
            let o = heap.slot(roots[0], i);
            if o.is_reference() && i >= 6 {
                assert_eq!(heap.object_id(w, o).unwrap(), id, "round {round}");
            }
        }
    }
}

/// ADR-034 A.8: under the rule's counts the collections fall at the same allocations, and do the
/// same, whether they copy or compact.
#[test]
fn collections_fall_at_the_same_allocations_whichever_method_runs() {
    let base = HeapConfig {
        initial_words: 1 << 15,
        max_words: 1 << 26,
        ..HeapConfig::default()
    };
    let copies = workload_under(base, 1, 0);
    compact_here(true);
    let compactions = workload_under(base, 1, 0);
    compact_here(false);
    assert!(copies.len() > 5, "the workload collects");
    assert_eq!(compactions, copies);
}

/// A heap made as `config` says whose survivors fill its first two regions and more from the base,
/// then a dead object, then forty survivors that move: A.4's dense prefix two regions (slice
/// WS-K24).
fn dense_prefix_then_garbage(config: HeapConfig) -> (Heap, RootSet) {
    let mut heap = Heap::new(config);
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let mut roots = RootSet::new();
    let index = |heap: &Heap, o: Oop| heap.shared().locate(o).1;
    loop {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 5))
            .unwrap();
        roots.push(o);
        if index(&heap, o) > 2 * crate::compact::REGION_WORDS {
            break;
        }
    }
    let _garbage = heap
        .alloc(w, &mut roots, AllocRequest::pointers(pointers, 300))
        .unwrap();
    for _ in 0..40 {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 5))
            .unwrap();
        roots.push(o);
    }
    (heap, roots)
}

/// ADR-034 B.4, E.4 (slice WS-K24; the WS-RC2d review's n3): the layout oracle's compactions are
/// counted as the compaction's are, so that `RuntimeDiagnostics compactions` reads under
/// `MANYTALK_SLIDE_ORACLE=1` what it reads of the compaction's. One heap built twice, compacted
/// twice by the oracle and twice by the compaction at one thread — the fixture, whose survivors
/// move, and a heap whose first two regions are all live —: each round the same count, live words,
/// words moved and dense prefix (A.4, question 5); the oracle's one thread, its pauses the
/// collections', no side tables of its own.
#[test]
fn the_layout_oracles_compactions_are_counted_as_the_compactions_are() {
    let always = HeapConfig {
        compaction: crate::Compaction::Always,
        ..config(1)
    };
    type Built = (Heap, RootSet);
    let counted = |what: &str, (mut oracle, mut oroots): Built, (mut heap, mut roots): Built| {
        let mut rounds: Vec<GcStats> = Vec::new();
        for round in 1..=2 {
            let what = format!("{what}, round {round}");
            let before = oracle.stats();
            oracle.collect_by_slide_oracle(&mut [&mut oroots]);
            let o = oracle.stats();
            heap.collect(&mut [&mut roots]);
            let c = heap.stats();
            assert_eq!(
                o.compactions,
                before.compactions + 1,
                "{what}: the oracle's compaction counted"
            );
            assert_eq!(o.collections, before.collections + 1, "{what}");
            assert_eq!(
                o.compactions, c.compactions,
                "{what}: the compaction's count"
            );
            assert_eq!(
                (
                    o.last_compaction_live_words,
                    o.last_words_moved,
                    o.words_moved,
                    o.last_dense_prefix_words
                ),
                (
                    c.last_compaction_live_words,
                    c.last_words_moved,
                    c.words_moved,
                    c.last_dense_prefix_words
                ),
                "{what}: the live words, the words moved, the dense prefix"
            );
            assert_eq!(o.last_compaction_live_words, o.last_live_words, "{what}");
            assert_eq!(o.last_compaction_threads, 1, "{what}: the oracle is serial");
            assert_eq!(o.last_compaction_pause, o.last_pause, "{what}");
            assert!(o.max_compaction_pause >= o.last_compaction_pause, "{what}");
            assert!(o.max_compaction_pause <= o.max_pause, "{what}");
            assert_eq!(o.side_table_words, 0, "{what}: no side tables of its own");
            rounds.push(o);
        }
        rounds
    };
    let strip = |(heap, roots, _): (Heap, RootSet, Vec<(usize, ObjectId)>)| (heap, roots);
    let moving = counted(
        "the fixture",
        strip(fixture(1)),
        strip(fixture_with(always)),
    );
    assert!(
        moving[0].last_words_moved > 0,
        "the fixture's survivors move"
    );
    let dense = counted(
        "a dense prefix",
        dense_prefix_then_garbage(config(1)),
        dense_prefix_then_garbage(always),
    );
    assert!(dense[0].last_dense_prefix_words >= 2 * crate::compact::REGION_WORDS as u64);
    assert!(
        dense[0].last_words_moved > 0,
        "the survivors after the dead object move"
    );
    assert_eq!(dense[1].last_words_moved, 0, "nothing moves a second time");
}

/// ADR-034 B.2 under the layout oracle (slice WS-K24): the full collection a request past the
/// copying bound leads hands the rule step that request, as the copy and the compaction do, so that
/// `auto` switches by the request — counted, the idle semispace's pages given back in the pause —
/// and the request is served. Before it the oracle's rule step read no request: since D116 (C′
/// from the start) the request is served without the switch; before D116 the bound stayed the
/// copying bound and the request was out of memory, the image suite's errors under
/// `MANYTALK_SLIDE_ORACLE=1` at `--heap-limit 48M`, which varied with what the workers held live.
#[test]
fn under_the_oracle_a_request_past_the_copying_bound_switches_auto_and_is_served() {
    let ceiling = 1 << 22;
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 14,
        clock: crate::RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let mut roots = RootSet::new();
    for _ in 0..16 {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 100))
            .unwrap();
        roots.push(o);
    }
    let copying = heap.shared.copying_bound(0, 0);
    let big = copying + 8192;
    assert!(big < heap.shared.compacting_bound(), "within C′");
    compact_here(true);
    let before = heap.stats();
    let result = heap.alloc(w, &mut roots, AllocRequest::pointers(pointers, big));
    compact_here(false);
    let after = heap.stats();
    assert!(
        result.is_ok(),
        "{result:?}: a request within C′ out of memory"
    );
    assert_eq!(
        after.compactions,
        before.compactions + 1,
        "the oracle's round"
    );
    assert_eq!(
        after.compaction_switches,
        before.compaction_switches + 1,
        "auto switched in it: {after:?}"
    );
}

/// The integrator's ruling (2026-11-19; slice WS-K24): oracle mode replaces compactions and creates
/// none the setting forbids. With oracle mode on its thread, a heap under `never` copies a full
/// collection, a requested one and a requested compaction (`collectGarbageCompacting`) as the
/// shipped build does, and counts no compaction; under `auto` the same three compact by the
/// oracle. [`Heap::collect_by_slide_oracle`], the tests' own ask, compacts under `never` too.
/// Before the ruling oracle mode compacted all three under `never`, and B.4's corpus test failed
/// there.
#[test]
fn oracle_mode_copies_under_never_as_the_shipped_build_does() {
    for (setting, compacts) in [
        (crate::Compaction::Never, false),
        (crate::Compaction::Auto, true),
    ] {
        let (mut heap, survivors) = moving_heap_with(32, setting);
        let mut roots = Plain(survivors);
        let pointers = classes(&heap).pointers;
        let w = heap.worker();
        compact_here(true);
        let start = heap.stats();
        let mut garbage = 0;
        while heap.stats().collections == start.collections {
            heap.alloc(w, &mut roots, AllocRequest::pointers(pointers, 100))
                .unwrap();
            garbage += 1;
            assert!(garbage < 100_000, "{setting:?}: no full collection");
        }
        let full = heap.stats();
        heap.collect(&mut [&mut roots]);
        let requested = heap.stats();
        heap.collect_compacting(&mut [&mut roots]);
        let compacting = heap.stats();
        compact_here(false);
        for (what, before, after) in [
            ("a full collection", &start, &full),
            ("a requested collection", &full, &requested),
            ("a requested compaction", &requested, &compacting),
        ] {
            assert_eq!(
                after.collections,
                before.collections + 1,
                "{setting:?}: {what}"
            );
            assert_eq!(
                after.compactions,
                before.compactions + u64::from(compacts),
                "{setting:?}: {what}"
            );
        }
        assert_eq!(
            chain(&heap, roots.0[0]),
            (0..32).collect::<Vec<i64>>(),
            "{setting:?}: the survivors kept"
        );
        heap.collect_by_slide_oracle(&mut [&mut roots]);
        assert_eq!(
            heap.stats().compactions,
            compacting.compactions + 1,
            "{setting:?}: the tests' own ask"
        );
    }
}

/// A holder of plain roots, handed in order (the tests' holders below vary it).
pub(crate) struct Plain(pub(crate) Vec<Oop>);

impl Roots for Plain {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.iter_mut().for_each(visitor);
    }
}

/// A small heap whose survivors move: garbage below them, `live` objects of two slots each
/// referencing the next, the last a large garbage object's neighbour. Answers the heap and the
/// survivors, the first of which reaches the others.
fn moving_heap(live: usize) -> (Heap, Vec<Oop>) {
    moving_heap_with(live, crate::Compaction::Never)
}

/// [`moving_heap`] whose collections compact as `compaction` says.
pub(crate) fn moving_heap_with(live: usize, compaction: crate::Compaction) -> (Heap, Vec<Oop>) {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 16,
        max_words: 1 << 18,
        compaction,
        ..HeapConfig::default()
    });
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let mut roots = RootSet::new();
    let mut survivors = Vec::new();
    for k in 0..live {
        let garbage = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 3 + k % 5))
            .unwrap();
        let _ = garbage;
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 2))
            .unwrap();
        roots.push(o);
        survivors.push(o);
    }
    for k in 0..live {
        let next = survivors.get(k + 1).copied().unwrap_or(heap.nil());
        heap.set_slot(survivors[k], 0, next);
        heap.set_slot(survivors[k], 1, Oop::small_integer(k as i64).unwrap());
    }
    (heap, survivors)
}

/// The chain's markers from `first`, which it reaches through slot 0.
pub(crate) fn chain(heap: &Heap, first: Oop) -> Vec<i64> {
    let mut out = Vec::new();
    let mut o = first;
    while o != heap.nil() {
        out.push(heap.slot(o, 1).small_integer_value().unwrap());
        o = heap.slot(o, 0);
    }
    out
}

/// ADR-034 A.5 end to end: the leader's holders and a stopped worker's lent roots — a parked one
/// and an idle one — visited twice in the stop and rewritten once; the records equal, the third
/// visit the rewrite's mapping.
#[test]
fn a_stopped_workers_lent_roots_are_visited_twice_and_rewritten_once() {
    for idle in [false, true] {
        let (heap, survivors) = moving_heap(64);
        let shared = Arc::clone(heap.shared());
        shared.ensure_workers(2);
        let mut other = Arc::clone(&shared).attach(WorkerId(1));
        let mut lent = Plain(vec![
            survivors[0],
            survivors[40],
            Oop::small_integer(9).unwrap(),
        ]);
        let mut mine = Plain(vec![survivors[0], survivors[63]]);
        let done = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                if idle {
                    other.idle(&mut [&mut lent], || {
                        tx.send(()).unwrap();
                        while !done.load(Ordering::Acquire) {
                            std::thread::yield_now();
                        }
                    });
                } else {
                    tx.send(()).unwrap();
                    while other.attention() & crate::ATTN_SAFEPOINT == 0 {
                        std::hint::spin_loop();
                    }
                    other.safepoint(&mut [&mut lent]);
                }
                (other, lent)
            })
        };
        rx.recv().unwrap();
        let mut heap = heap;
        let before = heap.stats().collections;
        heap.collect_by_slide_oracle(&mut [&mut mine]);
        done.store(true, Ordering::Release);
        let (other, lent) = worker.join().unwrap();
        assert_eq!(heap.stats().collections, before + 1);
        assert_eq!(heap.used_words(), 64 * 4, "the garbage is gone");
        assert_eq!(chain(&heap, mine.0[0]), (0..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, lent.0[0]), (0..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, lent.0[1]), (40..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, mine.0[1]), vec![63]);
        assert_eq!(lent.0[2], Oop::small_integer(9).unwrap());
        assert_eq!(
            heap.stats().last_roots,
            2 + 2 * 5 + 2 + 3,
            "nil, the image root, two per class of the class table, five roots"
        );
        drop(other);
    }
}

/// A holder that breaks A.5's contract in a chosen way.
pub(crate) struct Faulty {
    pub(crate) oops: Vec<Oop>,
    pub(crate) fault: Fault,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Visits its second root twice in the rewrite visit.
    TwiceInRewrite,
    /// Skips its second root in the rewrite visit.
    SkippedInRewrite,
}

impl Roots for Faulty {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for (k, o) in self.oops.iter_mut().enumerate() {
            let rewrite = visit == Visit::Rewrite && k == 1;
            if rewrite && self.fault == Fault::SkippedInRewrite {
                continue;
            }
            visitor(o);
            if rewrite && self.fault == Fault::TwiceInRewrite {
                visitor(o);
            }
        }
    }
}

/// A holder of a table keyed by oops — the sizes of `World`'s resized objects before slice
/// WS-PF6, say — handed in an order it keeps across its rebuild: the keys and, beside them, a
/// length per key.
pub(crate) struct Keyed {
    pub(crate) order: Vec<u64>,
    pub(crate) lens: HashMap<u64, u32>,
    /// Skips the rebuild in the rewrite visit (`World`'s seeded defect).
    pub(crate) skip_rebuild: bool,
}

impl Roots for Keyed {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        let rebuild = visit.rewrites() && !self.skip_rebuild;
        let mut lens = HashMap::new();
        for key in &mut self.order {
            let mut o = Oop::from_raw(*key);
            visitor(&mut o);
            if rebuild {
                lens.insert(o.raw(), self.lens[key]);
                *key = o.raw();
            }
        }
        if rebuild {
            self.lens = lens;
        }
    }
}

/// A holder of a hash table keyed by oops rebuilt in every visit, the mark visit included, into a
/// fresh table of its own random seed: the order it hands its keys in does not survive a visit.
pub(crate) struct Rehashed(pub(crate) HashMap<u64, u32>);

impl Roots for Rehashed {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        let mut rebuilt = HashMap::new();
        for (raw, len) in self.0.drain() {
            let mut o = Oop::from_raw(raw);
            visitor(&mut o);
            rebuilt.insert(o.raw(), len);
        }
        self.0 = rebuilt;
    }
}

/// A holder of a hash table keyed by oops rebuilt in every visit by draining and refilling the same
/// table — as `World` rebuilt its resized objects' table before slice WS-RC0 —: the mark visit's
/// rebuild, from the same keys, may keep the order, the rewrite's, from the moved keys, does not.
pub(crate) struct Refilled(
    pub(crate) HashMap<u64, u32, BuildHasherDefault<std::collections::hash_map::DefaultHasher>>,
);

impl Roots for Refilled {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        let moved: Vec<(u64, u32)> = self
            .0
            .drain()
            .map(|(raw, len)| {
                let mut o = Oop::from_raw(raw);
                visitor(&mut o);
                (o.raw(), len)
            })
            .collect();
        self.0.extend(moved);
    }
}

#[test]
fn a_sound_holder_of_an_oop_keyed_table_rebuilds_it_in_the_rewrite_visit_alone() {
    let (mut heap, survivors) = moving_heap(64);
    let mut keyed = Keyed {
        order: survivors.iter().rev().map(|o| o.raw()).collect(),
        lens: survivors
            .iter()
            .enumerate()
            .map(|(k, o)| (o.raw(), k as u32))
            .collect(),
        skip_rebuild: false,
    };
    heap.collect_by_slide_oracle(&mut [&mut keyed]);
    for (&key, k) in keyed.order.iter().zip((0..64).rev()) {
        let o = Oop::from_raw(key);
        assert_eq!(heap.slot(o, 1), Oop::small_integer(k).unwrap());
        assert_eq!(keyed.lens[&key], k as u32);
    }
}

#[test]
#[should_panic(expected = "new()'s guard")]
fn a_root_rewritten_twice_is_caught_by_new_s_guard() {
    // E.4: its second mapping finds new(x) unmarked, before the records are compared.
    let (mut heap, survivors) = moving_heap(32);
    let mut holder = Faulty {
        oops: vec![survivors[0], survivors[20], survivors[31]],
        fault: Fault::TwiceInRewrite,
    };
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

/// A heap of `live` surviving pairs and no garbage: nothing moves (A.4's dense prefix is the whole
/// heap), so new(x) is x for every root.
fn dense_heap(live: usize) -> (Heap, Vec<Oop>) {
    dense_heap_with(live, crate::Compaction::Never)
}

/// [`dense_heap`] whose collections compact as `compaction` says.
pub(crate) fn dense_heap_with(live: usize, compaction: crate::Compaction) -> (Heap, Vec<Oop>) {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 16,
        max_words: 1 << 18,
        compaction,
        ..HeapConfig::default()
    });
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let mut roots = Plain(Vec::new());
    for _ in 0..live {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 2))
            .unwrap();
        roots.0.push(o);
    }
    (heap, roots.0)
}

#[test]
#[should_panic(expected = "the roots' records differ between the mark and the rewrite visit")]
fn a_root_rewritten_twice_where_nothing_moves_is_caught_by_the_records() {
    // E.4: where new()'s guard cannot see it — new(x) is x — the records do.
    let (mut heap, survivors) = dense_heap(8);
    let mut holder = Faulty {
        oops: survivors,
        fault: Fault::TwiceInRewrite,
    };
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

#[test]
#[should_panic(expected = "the roots' records differ between the mark and the rewrite visit")]
fn a_root_skipped_in_the_rewrite_visit_is_caught_by_the_records() {
    let (mut heap, survivors) = moving_heap(32);
    let mut holder = Faulty {
        oops: vec![survivors[0], survivors[20], survivors[31]],
        fault: Fault::SkippedInRewrite,
    };
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

#[test]
#[should_panic(expected = "the roots' records differ between the mark and the rewrite visit")]
fn a_holder_rebuilding_its_oop_keyed_table_in_the_mark_visit_is_caught_by_the_records() {
    // E.4: the mark visit's rebuild hands the rewrite visit the keys in another order.
    let (mut heap, survivors) = moving_heap(64);
    let mut holder = Rehashed(
        survivors
            .iter()
            .enumerate()
            .map(|(k, o)| (o.raw(), k as u32))
            .collect(),
    );
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

#[test]
#[should_panic(expected = "the third visit differs from the rewrite's mapping of the first")]
fn a_table_refilled_in_every_visit_as_world_did_is_caught_by_the_third_visit() {
    // `World` before slice WS-RC0: the mark visit's refill from the same keys kept the order, so
    // the records agree; the rewrite's refill from the moved keys changes it.
    let (mut heap, survivors) = moving_heap(64);
    let mut holder = Refilled(
        survivors
            .iter()
            .enumerate()
            .map(|(k, o)| (o.raw(), k as u32))
            .collect(),
    );
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

#[test]
#[should_panic(expected = "the third visit differs from the rewrite's mapping of the first")]
fn a_rebuild_skipped_in_the_rewrite_visit_is_caught_by_the_third_visit() {
    // E.4: `World`'s rebuild skipped, here a holder of its form.
    let (mut heap, survivors) = moving_heap(16);
    let mut holder = Keyed {
        order: survivors.iter().map(|o| o.raw()).collect(),
        lens: survivors.iter().map(|o| (o.raw(), 1)).collect(),
        skip_rebuild: true,
    };
    heap.collect_by_slide_oracle(&mut [&mut holder]);
}

/// A heap of `live` surviving pairs and, allocated after them in an attempt that is then discarded,
/// one object a root still refers to: the root into a discarded chunk (§28.4).
fn heap_with_a_discarded_root() -> (Heap, Plain) {
    heap_with_a_discarded_root_with(crate::Compaction::Never)
}

/// [`heap_with_a_discarded_root`] whose collections compact as `compaction` says.
pub(crate) fn heap_with_a_discarded_root_with(compaction: crate::Compaction) -> (Heap, Plain) {
    let (mut heap, survivors) = moving_heap_with(16, compaction);
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let attempt = AttemptId(77);
    heap.begin_attempt(w, attempt);
    let mut roots = Plain(survivors.clone());
    let doomed = heap
        .alloc(w, &mut roots, AllocRequest::pointers(pointers, 2))
        .unwrap();
    heap.end_attempt(w, attempt).unwrap();
    heap.discard_attempt(attempt).unwrap();
    roots.0.push(doomed);
    (heap, roots)
}

#[test]
fn a_root_into_a_discarded_chunk_is_cleared_in_the_rewrite_visit() {
    // A.5: the mark visit leaves it, the rewrite visit maps it to `nil`, counted as the copy counts
    // it.
    let (mut heap, mut roots) = heap_with_a_discarded_root();
    let before = heap.stats().discarded_refs_cleared;
    heap.collect_by_slide_oracle(&mut [&mut roots]);
    assert_eq!(*roots.0.last().unwrap(), heap.nil());
    assert_eq!(heap.stats().discarded_refs_cleared, before + 1);
    assert_eq!(chain(&heap, roots.0[0]), (0..16).collect::<Vec<_>>());
}

#[test]
#[should_panic(expected = "the roots' records differ between the mark and the rewrite visit")]
fn a_discarded_root_cleared_in_the_mark_visit_is_caught_by_the_records() {
    let (mut heap, mut roots) = heap_with_a_discarded_root();
    seed_defect(Some(Defect::MarkClearsDiscardedRoot));
    heap.collect_by_slide_oracle(&mut [&mut roots]);
}

#[test]
#[should_panic(expected = "no live object's first word")]
fn a_discarded_root_left_as_it_was_is_caught_by_the_third_visit() {
    // E.4 names the records and the oracle's discarded references; the third visit sees the root
    // above the compacted top before the comparison of counts would.
    let (mut heap, mut roots) = heap_with_a_discarded_root();
    seed_defect(Some(Defect::RewriteKeepsDiscardedRoot));
    heap.collect_by_slide_oracle(&mut [&mut roots]);
}

#[test]
#[should_panic(expected = "heap-verify (ADR-034 E.4) after the layout oracle's compaction")]
fn a_reference_slot_not_rewritten_is_caught_by_the_verifier() {
    // E.4: the slide leaves one slot at its old target, above the compacted top.
    let (mut heap, survivors) = moving_heap(16);
    let mut roots = Plain(vec![survivors[0]]);
    seed_defect(Some(Defect::SlotNotRewritten));
    heap.collect_by_slide_oracle(&mut [&mut roots]);
}

/// The review of slice WS-K87 (D187: the same first fault): the heap verifier's slot walk runs in
/// parts (`SharedHeap::in_parts`); with a bad reference in an object of its first part and one in
/// an object of its last, it names the lower object's, as the walk in order did.
#[test]
fn of_two_bad_references_in_two_parts_the_verifier_names_the_lower() {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 18,
        max_words: 1 << 19,
        ..HeapConfig::default()
    });
    let pointers = classes(&heap).pointers;
    let w = heap.worker();
    let mut roots = RootSet::new();
    for _ in 0..9000 {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(pointers, 8))
            .unwrap();
        roots.push(o);
    }
    heap.collect(&mut [&mut roots]);
    let shared = Arc::clone(heap.shared());
    shared.verify_heap().expect("a copy leaves a whole heap");
    let parts = crate::verify::PART_WORDS;
    let (low, high) = (
        *roots.oops.iter().min_by_key(|o| shared.index(**o)).unwrap(),
        *roots.oops.iter().max_by_key(|o| shared.index(**o)).unwrap(),
    );
    assert!(
        shared.index(low) / parts + 1 < shared.index(high) / parts,
        "{} {}",
        shared.index(low),
        shared.index(high)
    );
    heap.set_slot(high, 3, Oop::from_address(low.raw() + 8));
    heap.set_slot(low, 3, Oop::from_address(high.raw() + 8));
    match shared.verify_heap().unwrap_err() {
        crate::verify::HeapFault::Reference {
            holder: Some(holder),
            ..
        } => assert_eq!(holder, shared.index(low)),
        other => panic!("{other}"),
    }
}

#[test]
fn the_verifier_names_a_reference_into_an_object_and_a_header_with_a_gc_bit() {
    // E.4, ADR-033 D.4: the faults a collection must never leave, made by hand.
    let (mut heap, survivors) = moving_heap(4);
    let mut roots = Plain(survivors.clone());
    heap.collect(&mut [&mut roots]);
    let shared = Arc::clone(heap.shared());
    let verified = shared.verify_heap().expect("a copy leaves a whole heap");
    assert_eq!(verified.objects, 4);
    assert_eq!(verified.references, 3, "three of the chain's links");
    let o = roots.0[1];
    let inside = Oop::from_address(o.raw() + 8);
    heap.set_slot(roots.0[0], 1, inside);
    let fault = shared.verify_heap().unwrap_err();
    assert!(
        fault.to_string().contains("not an object's first word"),
        "{fault}"
    );
    heap.set_slot(roots.0[0], 1, Oop::small_integer(0).unwrap());
    let i = shared.index(o);
    let h0 = shared.active_space().load(i);
    shared
        .active_space()
        .store(i, h0 | mt_core::Header0::GC_MARK);
    let fault = shared.verify_heap().unwrap_err();
    assert!(fault.to_string().contains("carries a GC bit"), "{fault}");
    shared.active_space().store(i, h0);
    shared.verify_heap().expect("whole again");
    let _ = ClassIndex::new(1);
}
