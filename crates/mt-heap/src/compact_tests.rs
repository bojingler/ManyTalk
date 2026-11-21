//! The sliding compaction (ADR-034 A; slice WS-RC1) against its oracles and its seeded defects
//! (E.4): the layout oracle (`crate::slide_oracle`), which the compaction must equal word for word
//! at 1, 4, 8 and 15 threads — or the counts `MT_COPY_COUNTS` lists —, and the copy's oracle
//! `Copier`, whose survivors, IDs, weak referents, ephemerons, Symbols and discarded references it
//! must keep; collection points that do not depend on the method (A.8); the marking stack's
//! overflow and its rescans (A.2); the roots' two visits and their records (A.5); the abort
//! policy (A.9); and every seeded defect of E.4's table this slice can seed, each caught by its
//! named check.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_core::{Oop, WorkerId};

use crate::compact::{
    Defect, adversarial_here, quiet_here, seed_defect, side_table_bytes, stack_bound_here,
    unwind_here,
};
use crate::copy_tests::{
    Collection, KEPT, ORACLE, classes, config, counts, delta, fingerprint, workload_under,
};
use crate::slide_tests::{
    Fault, Faulty, Keyed, Plain, Rehashed, chain, dense_heap_with, fixture, fixture_with,
    heap_with_a_discarded_root_with, label_ranges, moving_heap_with, symbols_of,
};
use crate::space::Chunk;
use crate::{AllocRequest, Compaction, Heap, HeapConfig, RootSet};

/// The configuration of [`config`] whose full and requested collections compact.
pub(crate) fn compacting(threads: u32) -> HeapConfig {
    HeapConfig {
        compaction: Compaction::Always,
        ..config(threads)
    }
}

/// Everything a collection left that the layout is: the active semispace's words below its top,
/// the chunk table, the `IdTable`, the roots, and what the statistics say it did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    words: Vec<u64>,
    chunks: Vec<Chunk>,
    ids: Vec<(u64, u64)>,
    roots: Vec<Oop>,
    done: Collection,
}

impl Snapshot {
    pub(crate) fn of(heap: &Heap, roots: &RootSet, before: &crate::GcStats) -> Snapshot {
        let space = heap.shared.active_space();
        let words = (0..space.top()).map(|i| space.load(i)).collect();
        let mut ids: Vec<(u64, u64)> = crate::lock(&heap.shared.ids)
            .iter()
            .map(|(oop, id)| (oop.raw(), id.raw()))
            .collect();
        ids.sort_unstable();
        Snapshot {
            words,
            chunks: heap.chunks(),
            ids,
            roots: roots.oops.clone(),
            done: delta(before, &heap.stats(), heap.capacity_words()),
        }
    }

    /// Where `self` differs from `other`, the oracle's: the first word, or the first part.
    pub(crate) fn difference(&self, other: &Snapshot) -> Option<String> {
        if self.words != other.words {
            let at = self
                .words
                .iter()
                .zip(&other.words)
                .position(|(a, b)| a != b);
            return Some(format!(
                "the words differ from the layout oracle's: {} against {} carved, first at {at:?}",
                self.words.len(),
                other.words.len()
            ));
        }
        if self.chunks != other.chunks {
            return Some("the chunk table differs from the layout oracle's".into());
        }
        if self.ids != other.ids {
            return Some("the IdTable differs from the layout oracle's".into());
        }
        if self.roots != other.roots {
            return Some("the roots differ from the layout oracle's".into());
        }
        if self.done != other.done {
            return Some(format!(
                "what the collection did differs from the layout oracle's: {:?} against {:?}",
                self.done, other.done
            ));
        }
        None
    }
}

/// The layout oracle's two collections of the fixture.
fn oracle_rounds() -> Vec<Snapshot> {
    let (mut heap, mut roots, _) = fixture(1);
    (0..2)
        .map(|_| {
            let before = heap.stats();
            heap.collect_by_slide_oracle(&mut [&mut roots]);
            Snapshot::of(&heap, &roots, &before)
        })
        .collect()
}

/// ADR-034 E.4's layout oracle: two compactions of the fixture — sharing, cycles, wide objects
/// (past a piece, over several regions), bytes, words, weak objects of three treatments,
/// ephemerons, a chain of fifty deferred and released one at a time, a symbol table, IDs, a kept
/// and a discarded label — at every thread count, each equal word for word to the layout oracle's,
/// with the same chunk table, `IdTable`, roots and counts (A.8: one layout at any thread count).
#[test]
fn the_compaction_equals_the_layout_oracle_word_for_word_at_every_thread_count() {
    let oracle = oracle_rounds();
    for threads in counts() {
        let (mut heap, mut roots, _) = fixture_with(compacting(threads));
        for (round, expected) in oracle.iter().enumerate() {
            let before = heap.stats();
            heap.collect(&mut [&mut roots]);
            let after = heap.stats();
            assert_eq!(after.compactions, before.compactions + 1, "it compacted");
            assert!(after.last_copy_threads as usize <= threads as usize);
            let snapshot = Snapshot::of(&heap, &roots, &before);
            if let Some(d) = snapshot.difference(expected) {
                panic!("{threads} threads, round {}: {d}", round + 1);
            }
            if round == 0 {
                assert!(after.words_moved > 0, "the fixture's survivors move");
            }
        }
    }
}

/// ADR-034 E.4's oracle, `Copier` collecting the same heap: the same survivors up to isomorphism
/// with every H1 word for word (a deferred key's settled at its claim), the same live words, IDs,
/// weak referents, ephemerons and Symbols cleared, discarded references cleared, and the kept
/// label's contents, over two collections at every thread count.
#[test]
fn the_compaction_keeps_what_the_copy_keeps_at_every_thread_count() {
    let (mut copied, mut croots, cids) = fixture(ORACLE);
    let mut expected = Vec::new();
    for _ in 0..2 {
        let before = copied.stats();
        copied.collect(&mut [&mut croots]);
        expected.push((
            delta(&before, &copied.stats(), copied.capacity_words()),
            fingerprint(&copied, &croots),
            symbols_of(&copied),
        ));
    }
    assert!(expected[0].0.discarded_cleared > 0 && expected[0].0.ephemerons_cleared > 0);
    for threads in counts() {
        let (mut heap, mut roots, ids) = fixture_with(compacting(threads));
        assert_eq!(ids, cids, "one heap, built twice");
        let w = heap.worker();
        for (round, (done, graph, symbols)) in expected.iter().enumerate() {
            let what = format!("{threads} threads, round {}", round + 1);
            let before = heap.stats();
            heap.collect(&mut [&mut roots]);
            assert_eq!(
                &delta(&before, &heap.stats(), heap.capacity_words()),
                done,
                "{what}: what the collection did"
            );
            assert!(
                &fingerprint(&heap, &roots) == graph,
                "{what}: the graph differs from the copy's"
            );
            assert_eq!(&symbols_of(&heap), symbols, "{what}: the Symbols");
            for &(i, id) in &ids {
                assert_eq!(
                    heap.object_id(w, heap.slot(roots[0], i)).unwrap(),
                    id,
                    "{what}"
                );
            }
            assert_eq!(heap.id_count(), ids.len(), "{what}");
            let (_, exact) = label_ranges(&heap, &roots);
            assert!(exact, "{what}: the kept label holds exactly its objects");
            assert_eq!(
                heap.used_words() as u64,
                done.live,
                "{what}: no gap, the top the live words"
            );
        }
    }
}

/// ADR-034 A.8 and E.4's determinism: collections fall at the same allocations and do the same
/// whether they copy or compact, at every thread count — under the floor's rule, under the rule
/// on counts (E.7) and under a fixed heap (E.8).
#[test]
fn compactions_fall_where_copies_fall_at_every_thread_count() {
    let plain = HeapConfig {
        initial_words: 1 << 15,
        max_words: 1 << 26,
        ..HeapConfig::default()
    };
    let rule = HeapConfig {
        clock: crate::RuleClock::Steps,
        initial_words: 1 << 13,
        ..HeapConfig::with_ceiling(1 << 22)
    };
    let fixed = HeapConfig::fixed(1 << 17);
    for (what, base, steps) in [
        ("the floor", plain, 0),
        ("the rule", rule, 30),
        ("the fixed heap", fixed, 0),
    ] {
        let copies = workload_under(base, 1, steps);
        assert!(copies.len() >= 8, "{what} collects: {}", copies.len());
        let always = HeapConfig {
            compaction: Compaction::Always,
            ..base
        };
        for threads in counts() {
            assert_eq!(
                workload_under(always, threads, steps),
                copies,
                "{what}, {threads} threads"
            );
        }
    }
}

/// ADR-034 A.2: a marking stack of four items overflows over and over; each phase that overflowed
/// is followed by a rescan, and the compaction still equals the layout oracle at every count.
#[test]
fn a_tiny_marking_stack_overflows_into_rescans_that_mark_everything() {
    let oracle = oracle_rounds();
    stack_bound_here(4);
    for threads in counts() {
        let (mut heap, mut roots, _) = fixture_with(compacting(threads));
        for (round, expected) in oracle.iter().enumerate() {
            let before = heap.stats();
            heap.collect(&mut [&mut roots]);
            assert!(
                heap.stats().mark_rescans > before.mark_rescans,
                "{threads} threads, round {}: rescans",
                round + 1
            );
            if let Some(d) = Snapshot::of(&heap, &roots, &before).difference(expected) {
                stack_bound_here(crate::compact::MARK_STACK_ITEMS);
                panic!("{threads} threads, round {}: {d}", round + 1);
            }
        }
    }
    stack_bound_here(crate::compact::MARK_STACK_ITEMS);
}

/// A heap made as `config` says: three regions of survivors from the base, one garbage object,
/// with `large` a large survivor over five regions whose slots refer to the others, small survivors
/// after it. Answers the heap, its roots, the survivors before the garbage and the garbage's first
/// word, the first dead word.
fn dense_then_garbage(config: HeapConfig, large: bool) -> (Heap, RootSet, Vec<Oop>, usize) {
    let mut heap = Heap::new(config);
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    {
        let index = |heap: &Heap, o: Oop| heap.shared().locate(o).1;
        let mut survivors = Vec::new();
        loop {
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 5))
                .unwrap();
            roots.push(o);
            survivors.push(o);
            if index(&heap, o) > 3 * crate::compact::REGION_WORDS {
                break;
            }
        }
        assert_eq!(index(&heap, survivors[0]), 0, "the survivors from the base");
        let garbage = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 300))
            .unwrap();
        let dead_at = index(&heap, garbage);
        let large = large.then(|| {
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 10_000))
                .unwrap();
            roots.push(o);
            o
        });
        for k in 0..40 {
            let o = heap
                .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 2))
                .unwrap();
            heap.set_slot(o, 0, Oop::small_integer(k).unwrap());
            roots.push(o);
        }
        let n = roots.len();
        if let Some(large) = large {
            for i in 0..10_000 {
                let target = roots[(i * 7) % n];
                heap.set_slot(large, i, target);
            }
        }
        (heap, roots, survivors, dead_at)
    }
}

/// ADR-034 A.4 and question 5: the dense prefix is exact — the regions below the first dead word,
/// whose objects do not move —, and a large object over several regions slides whole, its slots
/// rewritten in pieces, its regions' first objects found past it.
#[test]
fn the_dense_prefix_is_exact_and_a_large_object_slides_whole() {
    for threads in counts() {
        let (mut heap, mut roots, survivors, dead_at) =
            dense_then_garbage(compacting(threads), true);
        let before = heap.stats();
        let graph = fingerprint(&heap, &roots);
        heap.collect(&mut [&mut roots]);
        let after = heap.stats();
        assert_eq!(after.compactions, before.compactions + 1);
        assert_eq!(
            after.last_dense_prefix_words as usize,
            dead_at / crate::compact::REGION_WORDS * crate::compact::REGION_WORDS,
            "{threads} threads: the regions below the first dead word"
        );
        assert!(
            after.words_moved > 10_000,
            "{threads} threads: the large object moved"
        );
        assert!(
            fingerprint(&heap, &roots) == graph,
            "{threads} threads: the graph"
        );
        assert_eq!(
            roots[..survivors.len()],
            survivors[..],
            "the dense prefix stays"
        );
    }
}

/// ADR-034 A.1 (the review's m2): a compaction at 4 and at 15 threads, its copy threads with the
/// heap, is shared: over a few compactions of the fixture at least two threads did its work, as
/// the copy's stopped workers are shown to take its seats.
#[test]
fn a_compaction_at_4_and_15_threads_is_shared_by_its_helpers() {
    for threads in [4u32, 15] {
        let (mut heap, mut roots, _) = fixture_with(compacting(threads));
        let mut most = 0;
        for _ in 0..8 {
            heap.collect(&mut [&mut roots]);
            most = most.max(heap.stats().last_copy_threads);
        }
        assert_eq!(heap.stats().compactions, 8);
        assert!(
            most >= 2,
            "{threads} threads: a helper joined a compaction ({most} at most)"
        );
    }
}

/// ADR-034 A.5 end to end, the compaction's: the leader's holders and a stopped worker's lent roots
/// — a parked one and an idle one — visited twice in the stop and rewritten once.
#[test]
fn a_stopped_workers_lent_roots_are_visited_twice_and_rewritten_once_by_the_compaction() {
    for idle in [false, true] {
        let (heap, survivors) = moving_heap_with(64, Compaction::Always);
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
        let before = heap.stats();
        heap.collect(&mut [&mut mine]);
        done.store(true, Ordering::Release);
        let (other, lent) = worker.join().unwrap();
        assert_eq!(heap.stats().compactions, before.compactions + 1);
        assert_eq!(heap.used_words(), 64 * 4, "the garbage is gone");
        assert_eq!(chain(&heap, mine.0[0]), (0..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, lent.0[0]), (0..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, lent.0[1]), (40..64).collect::<Vec<_>>());
        assert_eq!(chain(&heap, mine.0[1]), vec![63]);
        assert_eq!(lent.0[2], Oop::small_integer(9).unwrap());
        drop(other);
    }
}

/// ADR-034 A.5: a root into a discarded chunk is cleared in the rewrite visit and counted.
#[test]
fn a_root_into_a_discarded_chunk_is_cleared_by_the_compaction() {
    let (mut heap, mut roots) = heap_with_a_discarded_root_with(Compaction::Always);
    let before = heap.stats();
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, before.compactions + 1);
    assert_eq!(*roots.0.last().unwrap(), heap.nil());
    assert_eq!(
        heap.stats().discarded_refs_cleared,
        before.discarded_refs_cleared + 1
    );
    assert_eq!(chain(&heap, roots.0[0]), (0..16).collect::<Vec<_>>());
}

/// ADR-034 A.8: under `always` an image's save still copies, at one thread, and the image's load
/// relocates it as the copy laid it out.
#[test]
fn a_save_copies_under_always() {
    let (mut heap, survivors) = moving_heap_with(32, Compaction::Always);
    let mut roots = Plain(survivors);
    heap.collect(&mut [&mut roots]);
    let compactions = heap.stats().compactions;
    assert_eq!(compactions, 1);
    let root = roots.0[0];
    heap.set_image_root(root);
    let mut set = RootSet::new();
    let _ = heap
        .save(&mut [&mut set], &crate::ImageMeta::default())
        .unwrap();
    assert_eq!(heap.stats().compactions, compactions, "the save copied");
    assert_eq!(heap.stats().last_copy_threads, 1);
}

/// ADR-034 A.4, E.4: the slides taken highest ready region first (the adversarial order) lay the
/// heap out as the layout oracle does: the waits suffice.
#[test]
fn the_adversarial_order_lays_the_heap_out_as_the_oracle() {
    let oracle = oracle_rounds();
    adversarial_here(true);
    let (mut heap, mut roots, _) = fixture_with(compacting(1));
    let mut result = Ok(());
    for (round, expected) in oracle.iter().enumerate() {
        let before = heap.stats();
        heap.collect(&mut [&mut roots]);
        if let Some(d) = Snapshot::of(&heap, &roots, &before).difference(expected) {
            result = Err(format!("round {}: {d}", round + 1));
            break;
        }
    }
    adversarial_here(false);
    result.unwrap();
}

/// A.3: the side tables are 352 bytes per region of 16 KiB since slice WS-RC6 (D132) — 256 of
/// bitmap, 64 of block offsets, 32 of record —, about 2.15 % of the words they cover; C.1 as
/// amended: C′ = (C − P) × 16 384 ÷ 16 736, P the shadow pool, a buffer of 4 096 words for each
/// copy thread the heap may run with (the start's count or the machine's most), at most one 128th
/// of the ceiling.
#[test]
fn the_side_tables_are_352_bytes_a_region_and_c_prime_reserves_the_pool() {
    assert_eq!(size_of::<crate::compact::Region>(), 32);
    let words = 1 << 27;
    let bytes = side_table_bytes(words);
    let regions = words / crate::compact::REGION_WORDS;
    assert!(
        (bytes - 352 * regions) < 400,
        "{bytes} for {regions} regions"
    );
    let share = bytes as f64 / (words * 8) as f64;
    assert!((0.0214..0.0215).contains(&share), "{share}");
    assert_eq!(Compaction::parse("always"), Some(Compaction::Always));
    assert_eq!(Compaction::parse(" never"), Some(Compaction::Never));
    // Slice WS-RC2 (B.1): `auto`, the default; slice WS-RC2d (B.3, D116): `budget` retired.
    assert_eq!(Compaction::parse("auto"), Some(Compaction::Auto));
    assert_eq!(Compaction::default(), Compaction::Auto);
    assert_eq!(crate::HeapConfig::default().compaction, Compaction::Auto);
    assert_eq!(Compaction::parse("budget"), None);
    assert_eq!(Compaction::Always.name(), "always");
    assert_eq!(Compaction::Auto.name(), "auto");
    // The pool: a buffer for each copy thread, at most a 128th of the memory.
    let buffers = crate::compact::shadow_buffers;
    let buffer = crate::compact::SHADOW_BUFFER_WORDS;
    let gib = 1usize << 27;
    assert_eq!(buffers(15, 32 * gib), 15);
    assert_eq!(buffers(63, 32 * gib), 63);
    assert_eq!(buffers(127, 32 * gib), 127);
    assert_eq!(buffers(0, 32 * gib), 1, "at least one thread");
    assert_eq!(
        buffers(15, 8 << 20),
        15,
        "15 of the 16 a 64 MiB ceiling allows"
    );
    assert_eq!(buffers(63, 8 << 20), 16, "a 128th of 64 MiB: 16 buffers");
    assert_eq!(buffers(15, (1 << 19) - 1), 0, "none below 4 MiB");
    assert_eq!(buffers(15, 1 << 19), 1);
    for (threads, ceiling) in [
        (15, 32 * gib),
        (63, 32 * gib),
        (127, 32 * gib),
        (15, 8 << 20),
    ] {
        let pool = buffers(threads, ceiling) * buffer;
        assert!(pool * 128 <= ceiling, "{threads} threads: at most a 128th");
        let c_prime = crate::compact::compacting_bound_words(ceiling, pool);
        let plain =
            (ceiling - pool) / 16_736 * 16_384 + (ceiling - pool) % 16_736 * 16_384 / 16_736;
        assert_eq!(c_prime, plain, "{threads} threads, {ceiling} words");
        // The threshold, its tables and the pool within the ceiling but for the tables' one block
        // and one region more (`side_table_bytes`).
        assert!(
            (c_prime + side_table_bytes(c_prime) / 8 + pool).abs_diff(ceiling) < 64,
            "{threads} threads"
        );
    }
    // The release machine's default 32 GiB ceiling at 15 threads: the pool 480 KiB, the threshold
    // about 31.3 GiB, as before.
    let c_prime = crate::compact::compacting_bound_words(32 * gib, 15 * buffer);
    let threshold = c_prime as f64 * 8.0 / f64::from(1 << 30);
    assert!((31.3..31.33).contains(&threshold), "{threshold} GiB");
    // Made at the first compaction over the reservation (C.4).
    let (mut heap, survivors) = moving_heap_with(8, Compaction::Always);
    assert_eq!(heap.shared.rule.compactor.side_table_bytes(), 0);
    heap.collect(&mut [&mut Plain(survivors)]);
    assert_eq!(
        heap.shared.rule.compactor.side_table_bytes(),
        side_table_bytes(1 << 18)
    );
}

// -------------------------------------------------------------------------------------------
// The seeded defects (E.4's table).

/// The message of a panic's payload.
pub(crate) fn message(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".into())
}

/// Runs `f` with `defect` seeded into the one-thread compactions this thread leads, which unwind on
/// a panic: the panic's message, or `None`.
pub(crate) fn seeded(defect: Defect, f: impl FnOnce()) -> Option<String> {
    seed_defect(Some(defect));
    unwind_here(true);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    seed_defect(None);
    unwind_here(false);
    outcome.err().map(message)
}

/// The fixture compacted twice at one thread with `defect` seeded into the first `rounds_seeded`
/// compactions, against the layout oracle's: what caught it — a check's panic, or the comparison.
fn caught_against_the_oracle(defect: Defect, rounds_seeded: usize) -> String {
    let oracle = oracle_rounds();
    let (mut heap, mut roots, _) = fixture_with(compacting(1));
    for (round, expected) in oracle.iter().enumerate() {
        let before = heap.stats();
        let panic = if round < rounds_seeded {
            seeded(defect, || heap.collect(&mut [&mut roots]))
        } else {
            unwind_here(true);
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                heap.collect(&mut [&mut roots]);
            }));
            unwind_here(false);
            outcome.err().map(message)
        };
        let found = panic.or_else(|| Snapshot::of(&heap, &roots, &before).difference(expected));
        if let Some(found) = found {
            let what = format!("round {}: {found}", round + 1);
            eprintln!("seeded {defect:?}: caught in {what}");
            return what;
        }
    }
    panic!("{defect:?} was not caught")
}

/// Whether `what` names one of the checks E.4 names for a defect.
pub(crate) fn by_one_of(what: &str, checks: &[&str]) -> bool {
    checks.iter().any(|c| what.contains(c))
}

const LAYOUT_ORACLE: &str = "from the layout oracle's";
const VERIFIER: &str = "heap-verify (ADR-034";
const RECORDS: &str = "the roots' records differ between the mark and the rewrite visit";
pub(crate) const THIRD_VISIT: &str = "the third visit";

/// What catches a slide that overwrote words another slide had not read: the layout oracle or the
/// verifier when the heap comes out whole, or, when the overwritten words are read again inside the
/// slide — a large object's slots rewritten in pieces after another region's slide overwrote them,
/// a header read where an object lay —, `Space::index`'s assertion or the shape's.
pub(crate) const OVERWRITTEN: &[&str] = &[
    LAYOUT_ORACLE,
    VERIFIER,
    "valid header",
    "is not a reference into the space",
    "lies above the allocated part",
];

#[test]
fn a_regions_count_one_short_is_caught_by_the_layout_oracle_under_the_adversarial_order() {
    adversarial_here(true);
    let what = caught_against_the_oracle(Defect::WaitsOneShort, 1);
    adversarial_here(false);
    assert!(by_one_of(&what, OVERWRITTEN), "{what}");
}

#[test]
fn a_reference_slot_not_rewritten_is_caught_by_the_verifier() {
    let (mut heap, survivors) = moving_heap_with(16, Compaction::Always);
    let mut roots = Plain(vec![survivors[0]]);
    let what =
        seeded(Defect::SlotNotRewritten, || heap.collect(&mut [&mut roots])).expect("caught");
    assert!(
        what.contains("heap-verify (ADR-034 E.4) after a compaction"),
        "{what}"
    );
}

#[test]
fn a_root_rewritten_twice_is_caught_by_new_s_guard_and_by_the_records() {
    let (mut heap, survivors) = moving_heap_with(32, Compaction::Always);
    let mut holder = Faulty {
        oops: vec![survivors[0], survivors[20], survivors[31]],
        fault: Fault::TwiceInRewrite,
    };
    unwind_here(true);
    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut holder]);
    }))
    .map_err(message)
    .unwrap_err();
    assert!(what.contains("new()'s guard"), "{what}");
    // Where nothing moves new(x) is x: the records see it.
    let (mut heap, survivors) = dense_heap_with(8, Compaction::Always);
    let mut holder = Faulty {
        oops: survivors,
        fault: Fault::TwiceInRewrite,
    };
    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut holder]);
    }))
    .map_err(message)
    .unwrap_err();
    unwind_here(false);
    assert!(what.contains(RECORDS), "{what}");
}

#[test]
fn a_root_skipped_and_a_rebuild_in_the_mark_visit_are_caught_by_the_records() {
    unwind_here(true);
    let (mut heap, survivors) = moving_heap_with(32, Compaction::Always);
    let mut skipped = Faulty {
        oops: vec![survivors[0], survivors[20], survivors[31]],
        fault: Fault::SkippedInRewrite,
    };
    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut skipped]);
    }))
    .map_err(message)
    .unwrap_err();
    assert!(what.contains(RECORDS), "{what}");
    let (mut heap, survivors) = moving_heap_with(64, Compaction::Always);
    let mut rehashed = Rehashed(
        survivors
            .iter()
            .enumerate()
            .map(|(k, o)| (o.raw(), k as u32))
            .collect(),
    );
    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut rehashed]);
    }))
    .map_err(message)
    .unwrap_err();
    unwind_here(false);
    assert!(what.contains(RECORDS), "{what}");
}

#[test]
fn a_rebuild_skipped_in_the_rewrite_visit_is_caught_by_the_third_visit() {
    let (mut heap, survivors) = moving_heap_with(16, Compaction::Always);
    let mut holder = Keyed {
        order: survivors.iter().map(|o| o.raw()).collect(),
        lens: survivors.iter().map(|o| (o.raw(), 1)).collect(),
        skip_rebuild: true,
    };
    unwind_here(true);
    let what = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut holder]);
    }))
    .map_err(message)
    .unwrap_err();
    unwind_here(false);
    assert!(what.contains(THIRD_VISIT), "{what}");
}

#[test]
fn a_discarded_root_cleared_in_the_mark_visit_or_left_is_caught() {
    let (mut heap, mut roots) = heap_with_a_discarded_root_with(Compaction::Always);
    let what = seeded(Defect::MarkClearsDiscardedRoot, || {
        heap.collect(&mut [&mut roots]);
    })
    .expect("caught");
    assert!(what.contains(RECORDS), "{what}");
    let (mut heap, mut roots) = heap_with_a_discarded_root_with(Compaction::Always);
    let what = seeded(Defect::RewriteKeepsDiscardedRoot, || {
        heap.collect(&mut [&mut roots]);
    })
    .expect("caught");
    assert!(what.contains("no live object's first word"), "{what}");
}

#[test]
fn a_deferred_keys_h1_not_restored_is_caught_by_the_oracle() {
    let what = caught_against_the_oracle(Defect::KeyH1NotRestored, 2);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE]), "{what}");
}

#[test]
fn a_deferred_keys_gc_mark_not_cleared_is_caught_by_the_verifier() {
    let what = caught_against_the_oracle(Defect::KeyMarkNotCleared, 1);
    assert!(by_one_of(&what, &[VERIFIER, LAYOUT_ORACLE]), "{what}");
}

#[test]
fn a_large_objects_piece_dropped_by_a_full_stack_is_caught() {
    stack_bound_here(4);
    let what = caught_against_the_oracle(Defect::PieceDropped, 2);
    stack_bound_here(crate::compact::MARK_STACK_ITEMS);
    assert!(by_one_of(&what, &[VERIFIER, LAYOUT_ORACLE]), "{what}");
}

#[test]
fn the_dense_prefix_one_region_too_high_is_caught_by_the_layout_oracle() {
    // E.4's named check (the review's m1): small survivors after the first dead word in its
    // region, which must move and do not; the test build's own checks after the compaction quiet,
    // so that the heap reaches the layout oracle's comparison.
    let caught = |large: bool, quiet: bool| {
        let (mut oracle, mut oroots, _, _) = dense_then_garbage(config(1), large);
        let before = oracle.stats();
        oracle.collect_by_slide_oracle(&mut [&mut oroots]);
        let expected = Snapshot::of(&oracle, &oroots, &before);
        let (mut heap, mut roots, _, _) = dense_then_garbage(compacting(1), large);
        let before = heap.stats();
        quiet_here(quiet);
        let what = seeded(Defect::DensePrefixTooHigh, || {
            heap.collect(&mut [&mut roots])
        })
        .or_else(|| Snapshot::of(&heap, &roots, &before).difference(&expected));
        quiet_here(false);
        what.expect("caught")
    };
    let what = caught(false, true);
    assert!(what.contains(LAYOUT_ORACLE), "{what}");
    // Beside it, the incidental catch: with a large object after the dead word, its rewrite
    // pieces read words a later region's slide overwrote, inside the slide.
    let what = caught(true, false);
    assert!(by_one_of(&what, OVERWRITTEN), "{what}");
}

#[test]
fn a_regions_first_object_missed_is_caught() {
    // E.4's named check (the review's m1): the verifier before the slide compares every region's
    // first-object record with a walk of the marked objects, before the slide could read a header
    // inside the large object (the incidental catch the notes report).
    let what = caught_against_the_oracle(Defect::FirstObjectMissed, 2);
    assert!(
        what.contains("heap-verify (ADR-034 A.2, E.4) before the slide: region"),
        "{what}"
    );
}

#[test]
fn a_discarded_chunks_object_marked_is_caught_by_the_oracle() {
    let what = caught_against_the_oracle(Defect::DiscardedMarked, 2);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE, VERIFIER]), "{what}");
}

#[test]
fn a_dead_weak_referent_kept_and_an_ephemeron_not_released_are_caught() {
    let what = caught_against_the_oracle(Defect::DeadWeakKept, 2);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE, VERIFIER]), "{what}");
    let what = caught_against_the_oracle(Defect::EphemeronNotReleased, 2);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE, VERIFIER]), "{what}");
}

/// What catches a stale word of the side tables before the next compaction's mark (ADR-034 C.5,
/// slice WS-RC2c): the test builds' check that the share the mark uses reads zero in the bitmap
/// and the regions' first-object records — whatever left the word, a missed clear or a give-back
/// that kept it (`SideTables::verify_zero`).
const STALE: &str = "heap-verify (ADR-034 C.5) before the mark";

#[test]
fn the_bitmap_not_cleared_is_caught_at_the_next_compaction() {
    let what = caught_against_the_oracle(Defect::BitmapNotCleared, 1);
    assert!(what.starts_with("round 2"), "{what}");
    // Since slice WS-RC2c the check before the mark meets the stale bits first (before it, in a
    // debug build the symbol array's claim asserted, in a release build the oracle or the
    // verifier saw the objects untraced).
    assert!(what.contains(STALE), "{what}");
    assert!(what.contains("the bitmap's word"), "{what}");
}

/// Slice WS-RC2c (ADR-034 C.5): first-object records the clear left as they were are caught before
/// the next compaction's mark, which needs every record zero. The check finds any record that is
/// not zero, whether or not its value would mislead the count: here region 1's, 2 050, the end of
/// the object that covered the region's start, which misleads the count only where the next
/// compaction's first object of that region starts below it and no object covers the region's
/// start again — the harm the record's staleness can do, a slide that starts past the region's
/// first object. The test shows the check, not that harm (the review's n7).
#[test]
fn a_region_start_not_cleared_is_caught_at_the_next_compaction() {
    let what = caught_against_the_oracle(Defect::StartNotCleared, 1);
    assert!(what.starts_with("round 2"), "{what}");
    assert!(what.contains(STALE), "{what}");
    assert!(what.contains("first-object record reads"), "{what}");
}

#[test]
fn an_overflows_rescan_skipped_is_caught() {
    stack_bound_here(4);
    let what = caught_against_the_oracle(Defect::RescanSkipped, 2);
    stack_bound_here(crate::compact::MARK_STACK_ITEMS);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE, VERIFIER]), "{what}");
}

#[test]
fn an_id_table_entry_dropped_is_caught() {
    let what = caught_against_the_oracle(Defect::IdDropped, 2);
    assert!(by_one_of(&what, &[VERIFIER, LAYOUT_ORACLE]), "{what}");
}

#[test]
fn a_label_lost_in_the_chunk_tables_rebuild_is_caught_by_the_oracle_and_the_attempt_ranges() {
    let what = caught_against_the_oracle(Defect::LabelLost, 2);
    assert!(by_one_of(&what, &[LAYOUT_ORACLE]), "{what}");
    let (mut heap, mut roots, _) = fixture_with(compacting(1));
    let _ = seeded(Defect::LabelLost, || heap.collect(&mut [&mut roots]));
    let (ranges, exact) = label_ranges(&heap, &roots);
    assert!(ranges == 0 || !exact, "the kept label lost its objects");
    let mut out = Vec::new();
    heap.attempt_chunk_ranges(KEPT, &mut out);
    assert!(out.is_empty(), "no range of the kept label");
}

#[test]
fn a_large_objects_pieces_not_all_rewritten_are_caught_by_the_verifier() {
    let (mut heap, survivors) = moving_heap_with(16, Compaction::Always);
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = Plain(survivors.clone());
    let large = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 1000))
        .unwrap();
    for i in 0..1000 {
        heap.set_slot(large, i, roots.0[i % 16]);
    }
    roots.0.push(large);
    let what = seeded(Defect::PiecesNotRewritten, || {
        heap.collect(&mut [&mut roots])
    })
    .expect("caught");
    assert!(
        what.contains("heap-verify (ADR-034 E.4) after a compaction"),
        "{what}"
    );
}

// -------------------------------------------------------------------------------------------
// The abort (A.9).

/// The child's switch of [`a_panic_inside_a_compaction_aborts_the_process`]: the thread count its
/// probe compacts with.
const PANIC_PROBE: &str = "MT_HEAP_COMPACT_PANIC_PROBE";

/// A heap of 20 000 objects one of whose slots refers above the space's allocated part — a
/// corrupt heap, which `Space::index` asserts against while marking — compacted at `threads`.
fn panic_probe(threads: u32) {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 22,
        max_words: 1 << 24,
        copy_threads: threads,
        copy_threads_at_live_words: 0,
        compaction: Compaction::Always,
        ..HeapConfig::default()
    });
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    for _ in 0..20_000 {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 4))
            .unwrap();
        roots.push(o);
    }
    let n = roots.len();
    for k in 0..n {
        for i in 0..4 {
            heap.set_slot(roots[k], i, roots[(k * 7 + i * 13 + 1) % n]);
        }
    }
    let bogus = Oop::from_address(HeapConfig::default().base + 8 * (1u64 << 23));
    let (space, i) = heap.shared().locate(roots[n / 2]);
    space.store(i + crate::HEADER_WORDS + 3, bogus.raw());
    let root = roots[0];
    roots.clear();
    roots.push(root);
    heap.collect(&mut [&mut roots]);
}

/// ADR-034 A.9: a panic inside a compaction aborts the process with a message naming it, at one
/// thread and at four — a child process each, which must end by the abort's signal within a
/// minute instead of unwinding or hanging.
#[test]
fn a_panic_inside_a_compaction_aborts_the_process() {
    if let Ok(threads) = std::env::var(PANIC_PROBE) {
        panic_probe(threads.parse().unwrap());
        return;
    }
    for threads in [1, 4] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "compact_tests::a_panic_inside_a_compaction_aborts_the_process",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(PANIC_PROBE, threads.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                panic!("{threads} threads: the compaction hung instead of aborting");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
        assert!(!status.success(), "{threads} threads: {status:?}\n{stderr}");
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(6),
            "{threads} threads: aborted (SIGABRT)\n{stderr}"
        );
        assert!(
            stderr.contains("a compaction's")
                && stderr.contains("lies above the allocated part")
                && stderr.contains("the process aborts (ADR-034 A.9)"),
            "{threads} threads: the message names the panic\n{stderr}"
        );
    }
}
