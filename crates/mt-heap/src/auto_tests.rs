//! When the compaction runs and its memory (ADR-034 B, C; slices WS-RC2, WS-RC2d): `auto`'s test,
//! its bound C′ from the start (B.3, the administrator's decision D116), its switch and return,
//! the requested compaction and what it gives back, `--heap-fixed` under `always`, ĉ per
//! method's effect on the bound, and the longest chain of waits. `auto`'s run past half the
//! ceiling and its load already switched are `lib.rs`' tests
//! (`under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime`,
//! `a_loaded_heap_takes_its_ceiling_or_fixed_heap_and_is_refused_below_its_image`).

use std::sync::atomic::Ordering;

use mt_core::{Branch, ClassIndex, Format, Oop};

use crate::compact::longest_chain;
use crate::gc::{copy_unfit_once_here, give_back_min_here, side_table_words};
use crate::rule::Method;
use crate::{
    AllocError, AllocRequest, ClassRecord, Compaction, Heap, HeapConfig, RootSet, RuleClock,
};

fn record() -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format: Format::Pointers,
        branch: Branch::Identity,
        instance_size: 0,
        superclass: None,
        descriptor: None,
    }
}

fn heap_of(config: HeapConfig) -> (Heap, ClassIndex) {
    let heap = Heap::new(config);
    let class = heap.classes_mut().define(record()).unwrap();
    (heap, class)
}

/// Allocates an object of `slots` slots, kept in `roots` when `keep`.
fn alloc(heap: &mut Heap, class: ClassIndex, roots: &mut RootSet, slots: usize, keep: bool) {
    let w = heap.worker();
    let o = heap
        .alloc(w, roots, AllocRequest::pointers(class, slots))
        .unwrap();
    if keep {
        roots.push(o);
    }
}

/// The idle semispace's and the active one's touched words, and the side tables' touched words.
fn memory(heap: &Heap) -> (usize, usize, usize) {
    let ([a, b], side) = heap.shared.rule.touched();
    let active = heap.shared.active.load(Ordering::Acquire);
    let (active, idle) = if active == 0 { (a, b) } else { (b, a) };
    (idle, active, side_table_words(side))
}

/// ADR-034 B.2 (the switch and the return, each tested; E.2's `switch` row's shape): a heap
/// under a 32 MiB ceiling and `auto` grows past the copying bound and **switches** once — since
/// slice WS-RC2d (D116) in the pause that places E's threshold, under C′ from the start, past the
/// copying bound: the idle semispace given back in that pause, its collections compacting by the
/// test —; its live set then drops, quiet intervals shrink E's budget (counts, E.7), the shrink
/// gives both semispaces' pages above the new threshold and its tails back inside the pause
/// (C.5; the test's least lowering in place of E.3's 64 MiB, which a 32 MiB heap cannot reach),
/// the test passes, a full collection copies with E's threshold within the copying bound and the
/// heap **returns**: the side tables given back, the copies from then on.
#[test]
fn auto_switches_past_the_copying_bound_and_returns_after_the_shrink() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    give_back_min_here(Some(0));
    let copying = heap.shared.copying_bound(0, 0);
    // C/2 less a TLAB's tail and half the next copy's tails: two copy chunks of 64 Ki words here.
    assert_eq!(copying, ceiling / 2 - 2 * (1 << 16));
    let mut roots = RootSet::new();
    // The growth: retained objects past the copying bound.
    while roots.len() * 102 <= copying + (1 << 16) {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    let grown = heap.stats();
    assert_eq!(grown.compaction_switches, 1, "{grown:?}");
    assert!(heap.shared.rule.switched());
    assert!(
        grown.collections > grown.compactions,
        "it copied before the switch"
    );
    let (idle, _, _) = memory(&heap);
    assert_eq!(idle, 0, "the idle semispace given back at the switch");
    // The drop: a few survivors, then garbage over quiet intervals until the heap returns.
    roots.truncate(16);
    let mut garbage = 0;
    while heap.shared.rule.switched() {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(100_000);
        garbage += 1;
        assert!(garbage < 2_000_000, "no return: {:?}", heap.stats());
    }
    let returned = heap.stats();
    assert_eq!(returned.compaction_returns, 1, "{returned:?}");
    assert!(
        returned.compactions > grown.compactions,
        "it compacted while switched"
    );
    assert_eq!(returned.side_table_words, 0, "the side tables given back");
    assert_eq!(heap.shared.rule.compactor.side_table_marks().0, 0);
    assert!(heap.capacity_words() <= heap.shared.copying_bound(0, 0));
    // From the return on the heap copies.
    for _ in 0..200_000 {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(100_000);
    }
    let after = heap.stats();
    assert!(after.collections > returned.collections);
    assert_eq!(
        after.compactions, returned.compactions,
        "copies after the return"
    );
    assert_eq!(after.compaction_switches, 1);
    give_back_min_here(None);
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 100, "survivor {i}");
    }
}

/// ADR-034 B.4, C.5 (`RuntimeDiagnostics collectGarbageCompacting`): a requested compaction
/// under `auto` compacts whatever B.2's test says, gives the idle semispace's pages back before
/// the side tables are touched, the active one's above the threshold and its tails and the side
/// tables' after it, and plans no touch ahead; the next collection copies. Under `never` it is a
/// requested copy. A heap without a ceiling compacts on request too: its reservation is its
/// bound.
#[test]
fn a_requested_compaction_gives_memory_back() {
    for compaction in [Compaction::Auto, Compaction::Always, Compaction::Never] {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 14,
            compaction,
            pages: true,
            ..HeapConfig::with_ceiling(1 << 22)
        });
        let mut roots = RootSet::new();
        for i in 0..40_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 8 == 0);
        }
        heap.collect(&mut [&mut roots]);
        let before = heap.stats();
        assert!(before.collections > 2);
        heap.collect_compacting(&mut [&mut roots]);
        let after = heap.stats();
        assert_eq!(after.collections, before.collections + 1);
        if compaction == Compaction::Never {
            assert_eq!(after.compactions, before.compactions, "a copy under never");
            continue;
        }
        assert_eq!(after.compactions, before.compactions + 1, "{compaction:?}");
        let (idle, active, side) = memory(&heap);
        assert_eq!(idle, 0, "{compaction:?}: the idle semispace given back");
        assert_eq!(side, 0, "{compaction:?}: the side tables given back");
        assert_eq!(after.side_table_words, 0);
        assert_eq!(heap.shared.rule.compactor.side_table_marks().0, 0);
        let keep = heap.shared.threshold_words() + 2 * crate::space::copy_chunk_words_for(1 << 22);
        assert!(
            active <= keep,
            "{compaction:?}: {active} touched above {keep}"
        );
        // The next collection: a copy under `auto` (B.2's test passes), a compaction under
        // `always`, which makes its side tables again.
        heap.collect(&mut [&mut roots]);
        let next = heap.stats();
        match compaction {
            Compaction::Auto => assert_eq!(next.compactions, after.compactions),
            _ => {
                assert_eq!(next.compactions, after.compactions + 1);
                assert!(next.side_table_words > 0);
            }
        }
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 30, "{compaction:?}: survivor {i}");
        }
    }
    // No ceiling: `auto` never compacts on its own, but a request does.
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        ..HeapConfig::default()
    });
    let mut roots = RootSet::new();
    for i in 0..40_000 {
        alloc(&mut heap, class, &mut roots, 30, i % 8 == 0);
    }
    assert_eq!(heap.stats().compactions, 0, "auto without a ceiling copies");
    assert_eq!(
        heap.shared.method_for(crate::gc::Cause::Full, 1),
        Method::Copy
    );
    heap.collect_compacting(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, 1);
}

/// ADR-034 C.5, B.4 (slice WS-RC2c; WS-P10.1's finding): a give-back of the side tables keeps
/// them, and the next compaction pays the first touch of the share it uses, not a pass over the
/// reservation's. WS-P10.1's reproduction in a unit test, under `always` (a requested compaction,
/// then a full collection, which compacts) and `auto` (two requested compactions), over a ceiling
/// of 1 GiB whose tables are about 22.5 MiB, against a heap of about 12 MiB, every object kept, so
/// that the bitmap's share of its carved words holds whole granules to give back. It checks:
///
/// - after the requested compaction, the tables are still the ones made at the first, over the
///   reservation; their touched share is 0 in the rule's marks and in B.4's `sideTableWords`;
///   they report the pages of the share the compaction used given back (`given` past its carved
///   words, nothing in use); and on macOS, Linux and Windows' reservation arm the system took at
///   least a granule of their pages back, which the heap's count of words given back shows too
///   (the review's m2: the marks alone are bookkeeping);
/// - the next compaction makes no tables again, takes the share of its carved words into use —
///   the share in use is at least its carved words and at most the threshold, up to which the
///   work between rounds touches ahead, never the reservation's —, and its touched mark is its
///   carved words;
/// - the survivors are whole.
///
/// Before the slice the give-back freed the tables and the next compaction made them again with
/// the allocator's zeroed path, which zero-fills the freed, dirty region whole on macOS: about
/// 30 ms more and 0.7 GiB of footprint at the default ceiling (the test failed on main 2951134e:
/// no tables held after the give-back). On Windows' reservation arm they are kept too, their
/// pages decommitted (slice WS-RC3); elsewhere they are still freed (`give_back_side_tables`).
#[test]
fn a_give_back_keeps_the_side_tables_and_the_next_compaction_makes_none() {
    /// Whether a give-back keeps the tables: on macOS, Linux and Windows' reservation arm
    /// (`give_back_side_tables`).
    const KEPT: bool = cfg!(any(
        target_os = "macos",
        target_os = "linux",
        all(windows, not(feature = "zeroed-semispaces"))
    ));
    let ceiling = 1 << 27;
    for compaction in [Compaction::Always, Compaction::Auto] {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 14,
            compaction,
            pages: true,
            ..HeapConfig::with_ceiling(ceiling)
        });
        let mut roots = RootSet::new();
        for _ in 0..48_000 {
            alloc(&mut heap, class, &mut roots, 30, true);
        }
        let requested_top = heap.shared.active_space().top();
        let given_before = heap.shared.pages_counts().2;
        heap.collect_compacting(&mut [&mut roots]);
        let given_words = heap.shared.pages_counts().2 - given_before;
        let compactor = &heap.shared.rule.compactor;
        assert_eq!(compactor.side_tables_made(), 1, "{compaction:?}");
        // B.4: given back after the requested compaction.
        let (_, side) = heap.shared.rule.touched();
        assert_eq!(side, 0, "{compaction:?}: the side tables' pages given back");
        assert_eq!(heap.stats().side_table_words, 0);
        if KEPT {
            assert_eq!(
                compactor.side_table_bytes(),
                crate::compact::side_table_bytes(ceiling),
                "{compaction:?}: the side tables kept over the reservation"
            );
            let (used, given, bytes) = compactor.side_table_marks();
            assert_eq!(used, 0, "{compaction:?}: no share in use");
            assert!(given > requested_top, "{compaction:?}: {given} given back");
            // The review's m2: the system took the tables' pages back, a granule at least, and
            // the heap's count of the words given back in its pauses grew by them.
            assert!(
                bytes >= mt_platform::GRANULE,
                "{compaction:?}: {bytes} bytes of the tables given back, {requested_top} carved"
            );
            assert!(
                given_words >= (bytes / 8) as u64,
                "{compaction:?}: {given_words} words given back in the pause, {bytes} bytes"
            );
        } else {
            assert_eq!(compactor.side_table_bytes(), 0, "{compaction:?}: freed");
        }
        // The next compaction: a full collection under `always`, a request under `auto`.
        alloc(&mut heap, class, &mut roots, 30, true);
        let carved = heap.shared.active_space().top();
        let before = heap.stats();
        if compaction == Compaction::Always {
            heap.collect(&mut [&mut roots]);
        } else {
            heap.collect_compacting(&mut [&mut roots]);
        }
        let after = heap.stats();
        assert_eq!(after.compactions, before.compactions + 1, "{compaction:?}");
        let compactor = &heap.shared.rule.compactor;
        if KEPT {
            assert_eq!(
                compactor.side_tables_made(),
                1,
                "{compaction:?}: the next compaction made no side tables again"
            );
        } else {
            assert_eq!(compactor.side_tables_made(), 2, "{compaction:?}");
        }
        if compaction == Compaction::Always {
            // C.5: the compaction's own share touched, the carved range's; the work between
            // rounds touches ahead, up to the threshold.
            let (_, side) = heap.shared.rule.touched();
            assert_eq!(side, carved, "{compaction:?}");
            let (used, _, _) = compactor.side_table_marks();
            let threshold = heap.shared.threshold_words();
            assert!(
                used > carved && used <= threshold.max(carved + 1) && used < ceiling / 8,
                "{compaction:?}: {used} in use, {carved} carved, threshold {threshold}"
            );
        }
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 30, "{compaction:?}: survivor {i}");
        }
    }
}

/// ADR-034 C.3 (E.1's check of `--heap-fixed` under `always`): a fixed heap of SIZE words under
/// `always` holds SIZE and its side tables, about 1.02 SIZE — the idle semispace never touched,
/// the side tables over the carved words alone —, where a copy holds about twice SIZE, at the same
/// collection points; out of memory still falls at SIZE. Under `auto` the fixed heap copies (B.2:
/// its out of memory at SIZE is the hold's meaning).
#[test]
fn a_fixed_heap_under_always_holds_about_1_02_times_its_size() {
    let size = 1 << 20;
    let run = |compaction| {
        let (mut heap, class) = heap_of(HeapConfig {
            compaction,
            ..HeapConfig::fixed(size)
        });
        let mut roots = RootSet::new();
        for i in 0..200_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 16 == 0);
        }
        let stats = heap.stats();
        let (idle, active, side) = memory(&heap);
        (stats, idle, active, side)
    };
    let (copied, copy_idle, copy_active, _) = run(Compaction::Auto);
    let (compacted, idle, active, side) = run(Compaction::Always);
    assert_eq!(copied.compactions, 0, "auto copies a fixed heap");
    assert_eq!(compacted.compactions, compacted.collections);
    assert_eq!(
        compacted.collections, copied.collections,
        "the same collection points"
    );
    assert_eq!(idle, 0, "the idle semispace never touched");
    let chunk = crate::space::copy_chunk_words_for(2 * size);
    assert!(active <= size + chunk, "{active} against {size}");
    let held = (active + side) as f64 / size as f64;
    assert!(held <= 1.03, "{held} times the fixed heap under always");
    let copy_held = (copy_idle + copy_active) as f64 / size as f64;
    assert!(
        copy_held > 1.5,
        "{copy_held} times the fixed heap under the copy"
    );
    println!(
        "--heap-fixed of {size} words: always holds {held:.4} times it (active {active}, side \
         tables {side} words), the copy {copy_held:.4} times"
    );
    // Out of memory at SIZE either way.
    for compaction in [Compaction::Auto, Compaction::Always] {
        let (mut heap, class) = heap_of(HeapConfig {
            compaction,
            ..HeapConfig::fixed(1 << 16)
        });
        let mut roots = RootSet::new();
        let w = heap.worker();
        let error = loop {
            match heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
                Ok(o) => roots.push(o),
                Err(e) => break e,
            }
        };
        assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
        let live = roots.len() * 102;
        assert!(
            live <= 1 << 16 && live + 102 > 1 << 16,
            "{compaction:?}: {live}"
        );
    }
}

/// The heap of [`squeezed_run`]: under a ceiling of 4 Mi words, E's floor alone, `compaction`.
fn squeezed_heap(compaction: Compaction) -> (Heap, ClassIndex) {
    heap_of(HeapConfig {
        initial_words: 1 << 14,
        compaction,
        ..HeapConfig::with_ceiling(1 << 22)
    })
}

/// A live set of 0.35 of the ceiling — between C/4 and C/2, below the copying bound — then
/// 6 Mi words of garbage: the collections and compactions the garbage took, and whether the heap
/// ended switched.
fn squeezed_run(compaction: Compaction) -> (u64, u64, bool) {
    let (mut heap, class) = squeezed_heap(compaction);
    let ceiling = 1 << 22;
    let mut roots = RootSet::new();
    while roots.len() * 102 < ceiling * 35 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let grown = heap.stats();
    for _ in 0..60_000 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    let after = heap.stats();
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 100, "{compaction:?}: survivor {i}");
    }
    (
        after.collections - grown.collections,
        after.compactions - grown.compactions,
        heap.shared.rule.switched(),
    )
}

/// ADR-034 B.3 (the administrator's decision D116; slice WS-RC2d): under a ceiling, with live
/// words between C/4 and C/2, `auto`'s threshold is bounded by C′ from the start, so E's rule
/// places it at its floor, twice the live words, past C/2: each full collection compacts, B.2's
/// test failing, and the heap collects as often as `always` — whose bound is C′ from the start, as
/// the retired `budget` was built, at the same collection points —, the heap switched (its pages a
/// compacting heap's). Before D116 the copying bound capped the threshold: the budget squeezed to
/// the copying bound less the live words, about a third of the floor here, and the heap copied
/// three times as often (the test failed on main 559614bd: 13 copies and no compaction, where
/// `budget`, in its measuring build, and `always` read 4 compactions).
#[test]
fn between_a_quarter_and_half_the_ceiling_auto_compacts_at_the_floor() {
    let (collections, compactions, switched) = squeezed_run(Compaction::Auto);
    let (always, _, _) = squeezed_run(Compaction::Always);
    assert_eq!(
        compactions, collections,
        "auto: {compactions} of {collections} collections compacted"
    );
    assert!(switched, "auto: the heap compacts");
    assert!(
        collections <= always,
        "auto: {collections} collections against always's {always}"
    );
    // E's floor: about one collection per live set of garbage.
    assert!((3..=5).contains(&collections), "{collections} collections");
}

/// The review of WS-RC2d's M1 (B.2's return, C.3): a return by an early copy — a requested
/// collection right after a compaction, the live words dropped — leaves the old active semispace,
/// carved up to a threshold past the copying bound, as the idle one. Before the fix ADR-032's
/// pages kept it touched above the new threshold, every later full collection failed B.2's test and
/// compacted with no switch, and the heap held 1.071 C at each of them (main 559614bd 1.073 C,
/// reached by a switch by a large request); the pause that returns now gives both semispaces'
/// pages above the threshold and its tails back. A switched heap at E's floor, 0.31 C live,
/// dropped to 0.14 C, then `collect`: one return, and the heap within the ceiling and two copy
/// chunks at every collection after it, which copy.
fn return_by_an_early_copy(ceiling: usize, pages: bool) {
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        pages,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let limit = ceiling + 2 * crate::space::copy_chunk_words_for(ceiling);
    let mut roots = RootSet::new();
    while roots.len() * 102 < ceiling * 31 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let c0 = heap.stats().collections;
    while heap.stats().collections < c0 + 3 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    assert!(heap.shared.rule.switched(), "{ceiling}: {:?}", heap.stats());
    roots.truncate(ceiling * 14 / 100 / 102);
    heap.collect(&mut [&mut roots]);
    let returned = heap.stats();
    assert_eq!(returned.compaction_returns, 1, "{ceiling}: {returned:?}");
    let (idle, active, side) = memory(&heap);
    assert!(
        idle + active + side <= limit,
        "{ceiling} pages {pages}: {idle} + {active} + {side} after the return"
    );
    let mut last = returned.collections;
    while heap.stats().collections < returned.collections + 8 {
        alloc(&mut heap, class, &mut roots, 100, false);
        if heap.stats().collections != last {
            last = heap.stats().collections;
            let (idle, active, side) = memory(&heap);
            assert!(
                idle + active + side <= limit,
                "{ceiling} pages {pages}, collection {last}: {idle} + {active} + {side} against \
                 {limit}"
            );
        }
    }
    let after = heap.stats();
    assert_eq!(
        after.compactions, returned.compactions,
        "{ceiling} pages {pages}: copies after the return"
    );
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 100, "survivor {i}");
    }
}

#[test]
fn a_return_by_an_early_copy_gives_the_old_from_space_back() {
    for pages in [false, true] {
        return_by_an_early_copy(1 << 22, pages);
    }
}

#[test]
fn a_return_by_an_early_copy_gives_the_old_from_space_back_at_512_mib() {
    for pages in [false, true] {
        return_by_an_early_copy(1 << 26, pages);
    }
}

/// The review of WS-RC2b's n8 (C.5), kept exercised after WS-RC2d's M1 fix, which leaves the
/// m7 test's switching pauses nothing to give back: a switched heap at E's floor, its active
/// semispace carved to about 0.62 C, its live words dropped to 0.14 C, garbage carved to 0.40 C, and
/// then one request of 0.40 C, past the room the threshold leaves. That round compacts (B.2's test
/// fails on the active semispace's touched pages), its threshold falls within the copying bound
/// and D113's give-back
/// runs in its pause, from the larger of the threshold's index with its tails and the top with the
/// request, which the leader carves in the same round: the active semispace keeps the request's
/// words touched (from the index alone, it would give them back and touch them again at once).
#[test]
fn a_give_back_keeps_the_words_of_the_request_that_led_its_round() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let mut roots = RootSet::new();
    while roots.len() * 102 < ceiling * 31 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let c0 = heap.stats().collections;
    while heap.stats().collections < c0 + 3 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    assert!(heap.shared.rule.switched());
    roots.truncate(ceiling * 14 / 100 / 102);
    while heap.shared.active_space().top() < ceiling * 40 / 100 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    let before = heap.stats();
    let request = ceiling * 40 / 100;
    assert!(heap.shared.active_space().top() + request > heap.shared.threshold_words());
    let w = heap.worker();
    heap.alloc(w, &mut roots, AllocRequest::pointers(class, request))
        .unwrap();
    let led = heap.stats();
    assert_eq!(led.collections, before.collections + 1, "{led:?}");
    assert_eq!(led.compactions, before.compactions + 1, "a compaction");
    assert!(
        heap.shared.rule.switched(),
        "no return in a compaction's pause"
    );
    let (touched, top) = active_touched_and_top(&heap);
    assert!(
        top > heap.shared.capacity_words() + 2 * crate::space::copy_chunk_words_for(ceiling),
        "the request reaches past the threshold's index and tails ({top})"
    );
    assert!(
        touched >= top,
        "the request's words given back ({touched} < {top})"
    );
}

/// The review's M4 (C.5) in the one form left after WS-RC2d's M1 fix, a compaction B.2's test
/// chose that leaves the heap copying, its threshold within the copying bound (the test made to
/// fail once by its hook): the pause makes no switch and gives the side tables back, the heap stays
/// within the ceiling and two copy chunks, and the next collections copy, nothing held. Late
/// labels, the case the review read, now switch the heap in the compaction's pause
/// (`a_compaction_by_late_labels_returns_and_gives_its_side_tables_back`), and no other test reaches
/// this state.
#[test]
fn an_unswitched_compaction_gives_its_side_tables_back() {
    let ceiling = 1 << 22;
    let (mut heap, class) = floor_heap(ceiling);
    let limit = ceiling + 2 * crate::space::copy_chunk_words_for(ceiling);
    let mut roots = RootSet::new();
    while roots.len() * 102 < ceiling / 5 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let grown = heap.stats();
    assert_eq!((grown.compactions, grown.compaction_switches), (0, 0));
    copy_unfit_once_here();
    while heap.stats().compactions == 0 {
        alloc(&mut heap, class, &mut roots, 100, false);
        assert!(
            heap.stats().collections < grown.collections + 2,
            "no compaction"
        );
    }
    let compacted = heap.stats();
    assert_eq!(compacted.compaction_switches, 0, "no switch");
    assert!(!heap.shared.rule.switched());
    assert!(heap.capacity_words() <= heap.shared.copying_bound(0, 0));
    assert_eq!(compacted.side_table_words, 0, "the side tables given back");
    assert_eq!(heap.shared.rule.compactor.side_table_marks().0, 0);
    let (idle, active, side) = memory(&heap);
    assert!(idle + active + side <= limit, "{idle} + {active} + {side}");
    while heap.stats().collections < compacted.collections + 4 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    let after = heap.stats();
    assert_eq!(
        (after.compactions, after.compaction_switches),
        (1, 0),
        "copies after it"
    );
    assert_eq!(after.side_table_words, 0);
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 100, "survivor {i}");
    }
}

/// ADR-034 C.2: ĉ is read per method and the rule takes the method the heap is in — a heap in
/// the copy reads the copies' pauses even after a slow compaction, and without a reading of its
/// method the other's.
#[test]
fn the_rule_reads_the_pause_per_method() {
    use crate::rule::{Kind, Reading, Rule};
    let live = 1 << 20;
    let reading = |method, pause| Reading {
        kind: Kind::Full,
        method,
        live,
        carved: 100_000_000,
        pause,
        mutator: 1.0,
    };
    let mut copy_only = Rule::new(RuleClock::Wall, 1 << 10, 1 << 10, 0);
    let mut mixed = Rule::new(RuleClock::Wall, 1 << 10, 1 << 10, 0);
    for _ in 0..3 {
        copy_only.after_in(reading(Method::Copy, 1e-3), usize::MAX, Method::Copy);
        mixed.after_in(reading(Method::Copy, 1e-3), usize::MAX, Method::Copy);
    }
    // A compaction ten times slower: a heap still in the copy keeps the copies' ĉ.
    let a = copy_only.after_in(reading(Method::Copy, 1e-3), usize::MAX, Method::Copy);
    let b = mixed.after_in(reading(Method::Compact, 1e-2), usize::MAX, Method::Copy);
    assert_eq!(a.budget, b.budget, "the copies' ĉ");
    // In the compaction, the compaction's ĉ: a larger budget at once.
    let c = mixed.after_in(reading(Method::Compact, 1e-2), usize::MAX, Method::Compact);
    assert!(c.grew && c.budget > b.budget, "{c:?} against {b:?}");
    // No compaction read yet: the copies' ĉ stands in.
    let mut fresh = Rule::new(RuleClock::Wall, 1 << 10, 1 << 10, 0);
    let d = fresh.after_in(reading(Method::Copy, 1e-3), usize::MAX, Method::Compact);
    let mut copy = Rule::new(RuleClock::Wall, 1 << 10, 1 << 10, 0);
    let e = copy.after_in(reading(Method::Copy, 1e-3), usize::MAX, Method::Copy);
    assert_eq!(d, e);
    assert_eq!(Method::Compact.name(), "compact");
}

/// B.4's longest chain of waits (`gc-log`): one more than the longest of the regions waited for,
/// over windows whose bounds rise.
#[test]
fn the_longest_chain_of_waits() {
    let ne = [0u32; 6];
    // None waits: chains of one.
    assert_eq!(longest_chain(&ne, |_| (0, 0)), 1);
    // Each waits for the one before it: a chain through all six.
    assert_eq!(longest_chain(&ne, |j| (j.saturating_sub(1), j)), 6);
    // Each waits for the two before it.
    assert_eq!(longest_chain(&ne, |j| (j.saturating_sub(2), j)), 6);
    // Two independent runs of three: 0←1←2, 3←4←5.
    let waits = [(0, 0), (0, 1), (1, 2), (3, 3), (3, 4), (4, 5)];
    assert_eq!(longest_chain(&ne, |j| waits[j]), 3);
    assert_eq!(longest_chain(&[], |_| (0, 0)), 0);
    // Slice WS-RC5's prototype: shadow slides cut a chain through all at the cap.
    let all = |j: usize| (j.saturating_sub(1), j);
    assert_eq!(
        crate::compact::cut_chain(1000, all, |_| 100, 64),
        (65, 15, 1500)
    );
    // A region whose write range passes two regions (a large object) is never shadowed.
    assert_eq!(
        crate::compact::cut_chain(1000, all, |_| 4097, 64),
        (1000, 0, 0)
    );
}

// ---- The independent review's findings (2026-11-18), their demonstrations as checks ----

/// A heap under a 32 MiB ceiling, `auto`, counts for time, the initial threshold small.
fn review_heap(ceiling: usize) -> (Heap, ClassIndex) {
    heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    })
}

/// The review's M1 (ADR-034 B.2, C.5): while the heap is switched, a collection whose copy B.2's
/// test let run but whose threshold stays above the copying bound (no return) leaves the bound
/// at C′: its from-space, the idle semispace now, is given back in that pause, so that the heap's
/// memory — both semispaces' touched words and the side tables' — stays within the ceiling and
/// the tails of the copy that placed the bound (two copy chunks here). The review read 1.50 C.
#[test]
fn a_copy_that_leaves_the_bound_at_c_prime_gives_its_from_space_back() {
    let ceiling = 1 << 22;
    let (mut heap, class) = review_heap(ceiling);
    let copying = heap.shared.copying_bound(0, 0);
    let chunk = crate::space::copy_chunk_words_for(ceiling);
    let mut roots = RootSet::new();
    for _ in 0..16 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    // One retained request past the copying bound: the round it leads switches (B.2).
    alloc(&mut heap, class, &mut roots, copying + 4096, true);
    heap.add_steps(10);
    let switched = heap.stats();
    assert_eq!(switched.compaction_switches, 1, "{switched:?}");
    let mut last = switched.collections;
    let mut seen = 0;
    for _ in 0..400_000 {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(10);
        let st = heap.stats();
        if st.collections != last {
            last = st.collections;
            seen += 1;
            let (idle, active, side) = memory(&heap);
            if heap.shared.rule.switched() {
                assert_eq!(idle, 0, "collection {last}: the idle semispace held at C'");
            }
            assert!(
                idle + active + side <= ceiling + 2 * chunk,
                "collection {last}: {} words (idle {idle}, active {active}, side {side}) against \
                 the ceiling {ceiling}",
                idle + active + side
            );
        }
        if seen >= 4 {
            break;
        }
    }
    assert!(seen >= 3, "{:?}", heap.stats());
    for (i, &o) in roots.iter().enumerate().take(16) {
        assert_eq!(heap.len(o), 100, "survivor {i}");
    }
}

/// A heap under a ceiling of `ceiling` words, `auto`, E's floor alone (the library's clock), so
/// that its threshold is twice its live words: placed at about 0.98 of the copying bound by a live
/// set of 0.49 of it (slice WS-RC2d: the threshold's bound is C′ since D116, and a threshold under
/// a clock's B* would pass the copying bound and switch the heap).
fn floor_heap(ceiling: usize) -> (Heap, ClassIndex) {
    heap_of(HeapConfig {
        initial_words: 1 << 14,
        ..HeapConfig::with_ceiling(ceiling)
    })
}

/// The review's M3 (B.2): open attempt labels add a copy chunk each to the tails B.2's test counts;
/// the copying bound reserves them as the test counts them, so that a heap whose threshold stays
/// within it copies — six labels as none —, and never compacts without a switch. Since slice
/// WS-RC2d E's threshold is placed under C′ (D116), the floor holding it at twice the live words,
/// and the copying bound divides the heap's pages: so the live words sweep 0.40 to 0.56 of the
/// copying bound the labels' chunks lower, and every heap whose threshold stayed within it — no
/// switch — copied at every collection; the sweep's upper part switches. Without the labels in the
/// copying bound, a threshold above the copying bound the test reads would stay a copying heap's
/// and compact.
#[test]
fn open_labels_within_the_copying_bound_leave_the_heap_copying() {
    use mt_core::AttemptId;
    for labels in [0u64, 6] {
        let mut kept = 0;
        let mut switched = 0;
        for share in (40..=56).step_by(2) {
            let (mut heap, class) = floor_heap(1 << 22);
            let w = heap.worker();
            let mut roots = RootSet::new();
            for i in 0..labels {
                heap.begin_attempt(w, AttemptId(100 + i));
                alloc(&mut heap, class, &mut roots, 4, true);
                heap.end_attempt(w, AttemptId(100 + i)).unwrap();
            }
            // The copying bound after a copy of the labels' chunks, whose tails it subtracts.
            heap.collect(&mut [&mut roots]);
            let live = heap.stats().last_live_words as usize;
            let tails = heap.shared.active_space().top() - live;
            let copying = heap.shared.copying_bound(tails, live);
            while roots.len() * 102 < copying * share / 100 {
                alloc(&mut heap, class, &mut roots, 100, true);
            }
            for _ in 0..40_000 {
                alloc(&mut heap, class, &mut roots, 100, false);
            }
            let open = heap.stats();
            assert!(open.collections > 4, "labels {labels}, {share} %: {open:?}");
            if open.compaction_switches == 0 {
                kept += 1;
                assert_eq!(
                    open.compactions, 0,
                    "labels {labels}, {share} %: compacted within the bound"
                );
            } else {
                switched += 1;
            }
            for i in 0..labels {
                heap.commit_attempt(AttemptId(100 + i), None).unwrap();
            }
        }
        assert!(
            kept >= 3 && switched >= 3,
            "labels {labels}: {kept} kept, {switched} switched"
        );
    }
}

/// The review's M4 (C.5): 64 labels opened after the threshold was placed, their chunks more than
/// the copying bound reserved, make B.2's test fail: that collection compacts. Its side tables are
/// held while the heap compacts alone: since slice WS-RC2d the same pause also switches the heap —
/// the labels lower the copying bound below E's threshold, which the bound no longer caps (D116) —,
/// so they are kept while it compacts, and once the labels are committed the copying bound rises,
/// the heap returns, the side tables are given back and it copies at every collection, nothing
/// held. (Before D116 the compaction left the heap at the copying bound with no switch, and the
/// review read a compaction at every collection after it.)
#[test]
fn a_compaction_by_late_labels_returns_and_gives_its_side_tables_back() {
    use mt_core::AttemptId;
    let (mut heap, class) = floor_heap(1 << 25);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let copying = heap.shared.copying_bound(0, 0);
    while roots.len() * 102 < copying * 49 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let grown = heap.stats();
    assert_eq!(grown.compactions, 0);
    for i in 0..64u64 {
        heap.begin_attempt(w, AttemptId(100 + i));
        alloc(&mut heap, class, &mut roots, 4, true);
        heap.end_attempt(w, AttemptId(100 + i)).unwrap();
    }
    let collections = heap.stats().collections;
    while heap.stats().compactions == grown.compactions {
        alloc(&mut heap, class, &mut roots, 100, false);
        assert!(heap.stats().collections < collections + 5, "no compaction");
    }
    let compacted = heap.stats();
    assert_eq!(compacted.compaction_switches, 1, "{compacted:?}");
    assert!(heap.shared.rule.switched());
    assert!(compacted.side_table_words > 0, "held while it compacts");
    for i in 0..64u64 {
        heap.commit_attempt(AttemptId(100 + i), None).unwrap();
    }
    let labelled = heap.stats();
    while heap.stats().compaction_returns == 0 {
        alloc(&mut heap, class, &mut roots, 100, false);
        assert!(
            heap.stats().collections < labelled.collections + 6,
            "no return: {:?}",
            heap.stats()
        );
    }
    let returned = heap.stats();
    assert_eq!(returned.side_table_words, 0, "given back on the return");
    assert_eq!(heap.shared.rule.compactor.side_table_marks().0, 0);
    while heap.stats().collections < returned.collections + 4 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    let after = heap.stats();
    assert_eq!(
        (after.compaction_switches, after.compactions),
        (1, returned.compactions),
        "copies once the labels closed"
    );
    assert_eq!(after.side_table_words, 0);
}

/// The review's control of M4: the same heap without labels copies at every collection.
#[test]
fn without_labels_the_heap_copies_at_the_copying_bound() {
    let (mut heap, class) = floor_heap(1 << 25);
    let mut roots = RootSet::new();
    let copying = heap.shared.copying_bound(0, 0);
    while roots.len() * 102 < copying * 49 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    let collections = heap.stats().collections;
    while heap.stats().collections < collections + 5 {
        alloc(&mut heap, class, &mut roots, 100, false);
    }
    let after = heap.stats();
    assert_eq!(after.compactions, 0, "{after:?}");
    assert!(heap.capacity_words() <= heap.shared.copying_bound(0, 0));
}

/// The review's M2 (B.2): while switched, the collection led by a request past the copying bound
/// that fits under C′ may copy with E's threshold within the copying bound; the return then waits
/// — the round ends with room for its request, the bound C′ — and the request is served. The
/// review read `OutOfMemory` for a request of 1 974 274 words with 1 632 live under C′ 4 104 125.
#[test]
fn a_request_within_c_prime_is_served_in_the_pause_that_could_return() {
    let ceiling = 1 << 22;
    let (mut heap, class) = review_heap(ceiling);
    give_back_min_here(Some(0));
    let copying = heap.shared.copying_bound(0, 0);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= copying + (1 << 16) {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    assert!(heap.shared.rule.switched());
    roots.truncate(16);
    let big = copying + 8192;
    let w = heap.worker();
    let mut tries = 0;
    loop {
        assert!(heap.shared.rule.switched(), "returned before the probe");
        if heap.capacity_words() + (1 << 17) <= copying && heap.shared.copy_fits(1) {
            let before = heap.stats();
            let result = heap.alloc(w, &mut roots, AllocRequest::pointers(class, big));
            let after = heap.stats();
            assert!(
                result.is_ok(),
                "{result:?}: a request within C' out of memory"
            );
            assert!(after.collections > before.collections);
            assert_eq!(
                after.compaction_returns, before.compaction_returns,
                "no return"
            );
            assert!(heap.shared.rule.switched());
            break;
        }
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(100_000);
        tries += 1;
        assert!(tries < 2_000_000, "no probe: {:?}", heap.stats());
    }
    give_back_min_here(None);
}

/// C.4 (the integrator's ruling on the review's m1): side tables the system refuses leave a
/// collection to copy within its reservation under every setting; for that round the bound is the
/// copying bound and no switch is made, so that the request that led it past the copying bound is
/// out of memory; the next full collection asks for the tables again, compacts, and serves it.
/// Since slice WS-RC2d the heap under `auto` holds its threshold at C′ (D116), so the refused
/// round is the full collection its garbage leads there, B.2's test failing, as under `always`.
#[test]
fn refused_side_tables_copy_under_the_copying_bound_and_are_asked_for_again() {
    use crate::compact::refuse_side_tables_here;
    for compaction in [Compaction::Auto, Compaction::Always] {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 14,
            clock: RuleClock::Steps,
            compaction,
            ..HeapConfig::with_ceiling(1 << 22)
        });
        let copying = heap.shared.copying_bound(0, 0);
        let mut roots = RootSet::new();
        while roots.len() * 102 <= copying + (1 << 16) {
            alloc(&mut heap, class, &mut roots, 100, true);
            heap.add_steps(10);
        }
        // Past the copying bound: `auto` switched, `always` compacting; the full collection the
        // garbage leads next compacts by B.2's test or the setting.
        let grown = heap.stats();
        assert!(compaction == Compaction::Always || heap.shared.rule.switched());
        refuse_side_tables_here(true);
        let w = heap.worker();
        let error = loop {
            if let Err(e) = heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
                break e;
            }
            heap.add_steps(10);
            assert!(
                heap.stats().collections < grown.collections + 3,
                "{compaction:?}: no refused round: {:?}",
                heap.stats()
            );
        };
        assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
        let refused = heap.stats();
        assert_eq!(refused.collections, grown.collections + 1);
        assert_eq!(
            refused.compactions, grown.compactions,
            "{compaction:?}: a copy"
        );
        assert!(!heap.shared.rule.switched());
        assert_eq!(refused.side_table_words, 0);
        assert!(heap.capacity_words() <= copying + (1 << 17));
        refuse_side_tables_here(false);
        // The request served once the next round needs no tables or gets them; the next
        // compaction asks for the tables again (under `auto` the refused copy may leave B.2's test
        // passing for a collection, whose pause places E's threshold under C′ and switches again).
        alloc(&mut heap, class, &mut roots, 100, true);
        while heap.stats().compactions == refused.compactions {
            alloc(&mut heap, class, &mut roots, 100, false);
            heap.add_steps(10);
            assert!(
                heap.stats().collections < refused.collections + 4,
                "{compaction:?}: no compaction: {:?}",
                heap.stats()
            );
        }
        let again = heap.stats();
        assert!(again.side_table_words > 0, "{compaction:?}: {again:?}");
        if compaction == Compaction::Auto {
            assert!(heap.shared.rule.switched(), "switched again");
        }
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 100, "{compaction:?}: survivor {i}");
        }
    }
}

/// The re-check's race (`reserve_after_collecting`; ADR-032 C.3, E.8; ADR-034 B.2): a worker whose
/// request fits after the collection it leads gets it, whatever the other workers do once they are
/// released. A fixed heap holds about 300 Ki words live; worker 0 asks again and again for an
/// object that fits after a collection with 2 Ki words to spare, while four workers allocate small
/// garbage, their TLAB refills (about 13 Ki words) taking whatever room they find. Before the fix
/// the leader carved its request after the round's release and a refill could take the room
/// first: out of memory though the collection left it room.
#[test]
fn a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    let fixed = 1 << 20;
    let mut heap = Heap::new(HeapConfig {
        workers: 5,
        ..HeapConfig::fixed(fixed)
    });
    let class = heap.classes_mut().define(record()).unwrap();
    let w = heap.worker();
    let mut roots = RootSet::new();
    for _ in 0..300 {
        alloc(&mut heap, class, &mut roots, 1000, true);
    }
    let live = roots.len() * 1002;
    let request = fixed - live - 2048 - 2;
    let stop = Arc::new(AtomicBool::new(false));
    let worker_errors = Arc::new(AtomicU64::new(0));
    let workers: Vec<_> = (1..5u32)
        .map(|i| {
            let mut other = Arc::clone(heap.shared()).attach(mt_core::WorkerId(i));
            let stop = Arc::clone(&stop);
            let errors = Arc::clone(&worker_errors);
            std::thread::spawn(move || {
                let mut garbage = RootSet::new();
                let w = other.worker();
                while !stop.load(Ordering::Acquire) {
                    other.safepoint(&mut [&mut garbage]);
                    if other
                        .alloc(w, &mut garbage, AllocRequest::pointers(class, 50))
                        .is_err()
                    {
                        errors.fetch_add(1, Ordering::Relaxed);
                    }
                }
                other
            })
        })
        .collect();
    let (mut served, mut refused) = (0, 0);
    let started = std::time::Instant::now();
    while served + refused < 150 && started.elapsed().as_secs() < 20 {
        heap.safepoint(&mut [&mut roots]);
        match heap.alloc(w, &mut roots, AllocRequest::pointers(class, request)) {
            Ok(_) => served += 1,
            Err(AllocError::OutOfMemory { .. }) => refused += 1,
            Err(e) => panic!("{e}"),
        }
    }
    stop.store(true, Ordering::Release);
    let others = heap.idle(&mut [&mut roots], || {
        workers
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    drop(others);
    assert!(
        heap.stats().collections > 20 && served > 0,
        "{:?}",
        heap.stats()
    );
    assert_eq!(
        (refused, worker_errors.load(Ordering::Relaxed)),
        (0, 0),
        "requests refused after the collection their worker led ({served} served)"
    );
}

/// The re-check's m5 (C.4 as ruled): a refusal of the side tables while the heap is switched
/// copies within the reservation; the old active semispace, touched near C′, is the idle one
/// after that copy and is given back in the refused round's pause, so that the heap's memory is
/// within the ceiling after the copy and at every collection after it, which copy again. The
/// re-check read 1.46 C, every collection after the refusal compacting.
#[test]
fn a_refused_round_gives_its_from_space_back() {
    use crate::compact::refuse_side_tables_here;
    let ceiling = 1 << 22;
    let limit = ceiling + 2 * crate::space::copy_chunk_words_for(ceiling);
    let (mut heap, class) = review_heap(ceiling);
    let copying = heap.shared.copying_bound(0, 0);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= copying + (1 << 16) {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    assert!(heap.shared.rule.switched());
    // The active semispace filled towards C′ with garbage, compacting.
    let c0 = heap.stats().compactions;
    while heap.stats().compactions < c0 + 2 {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(10);
    }
    roots.truncate(16);
    refuse_side_tables_here(true);
    heap.collect(&mut [&mut roots]);
    refuse_side_tables_here(false);
    let refused = heap.stats();
    let (idle, active, side) = memory(&heap);
    assert_eq!(
        idle, 0,
        "the from-space given back in the refused round's pause"
    );
    assert!(
        idle + active + side <= limit,
        "{} words after the refused copy",
        active + side
    );
    let mut last = refused.collections;
    while heap.stats().collections < refused.collections + 6 {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(10);
        let st = heap.stats();
        if st.collections != last {
            last = st.collections;
            let (idle, active, side) = memory(&heap);
            assert!(
                idle + active + side <= limit,
                "collection {last}: {} words (idle {idle}, active {active}, side {side})",
                idle + active + side
            );
        }
    }
    assert_eq!(
        heap.stats().compactions,
        refused.compactions,
        "copies after it"
    );
}

// ---- D113 (slice WS-RC2b): the return no longer waits for a shrink of E's budget ----

/// Grows a live set of `slots`-slot objects past `words` words, all kept.
fn grow_to(heap: &mut Heap, class: ClassIndex, roots: &mut RootSet, slots: usize, words: usize) {
    while roots.len() * (slots + 2) <= words {
        alloc(heap, class, roots, slots, true);
    }
}

/// Allocates garbage until the heap returns to the copying bound, at most `collections`
/// collections; answers the collections it took.
fn garbage_until_return(
    heap: &mut Heap,
    class: ClassIndex,
    roots: &mut RootSet,
    collections: u64,
) -> u64 {
    let from = heap.stats().collections;
    while heap.shared.rule.switched() {
        alloc(heap, class, roots, 10_000, false);
        assert!(
            heap.stats().collections < from + collections,
            "no return after the drop: {:?}, marks {:?}",
            heap.stats(),
            heap.shared.rule.touched()
        );
    }
    heap.stats().collections - from
}

/// D113 (WS-P10.1's smoke at `--heap-limit 768M`, at its proportions under a 384 MiB ceiling, every
/// shipped number as shipped): a live set of about 0.72 of the ceiling, grown past the copying
/// bound, switches; dropped to four objects, E's budget held at C′ less the held live words never
/// shrinks (the library's clock reads no time; at 768M none was due, the held budget already E's
/// target), yet the threshold it places lies within the copying bound, so that pause gives the
/// pages above it back, B.2's test passes, the next collection copies and the heap returns —
/// before D113 it compacted to its end. Then ten copies, no second switch.
#[test]
fn after_a_drop_at_768ms_proportions_the_heap_returns() {
    let ceiling = 384 << 17;
    let (mut heap, class) = heap_of(HeapConfig::with_ceiling(ceiling));
    let mut roots = RootSet::new();
    grow_to(&mut heap, class, &mut roots, 10_000, ceiling * 72 / 100);
    heap.collect(&mut [&mut roots]);
    let held = heap.stats();
    assert_eq!(held.compaction_switches, 1, "{held:?}");
    assert!(heap.shared.rule.switched());
    roots.truncate(4);
    let took = garbage_until_return(&mut heap, class, &mut roots, 6);
    let returned = heap.stats();
    assert_eq!(returned.compaction_returns, 1, "{returned:?}");
    assert_eq!(returned.side_table_words, 0);
    // The drop's collection compacts and gives back, the next copies and returns.
    assert_eq!(took, 2, "collections to the return");
    while heap.stats().collections < returned.collections + 10 {
        alloc(&mut heap, class, &mut roots, 10_000, false);
    }
    let after = heap.stats();
    assert_eq!(
        after.compactions, returned.compactions,
        "copies after the return"
    );
    assert_eq!(
        (after.compaction_switches, after.compaction_returns),
        (1, 1)
    );
    let (idle, active, side) = memory(&heap);
    assert!(
        idle + active + side <= ceiling,
        "{idle} + {active} + {side}"
    );
}

/// D113 under a small ceiling, 48 MiB, where the threshold can never fall by E.3's 64 MiB (WS-RC2's
/// finding: below about 256 MiB a switched heap never returned): after the drop the threshold lies
/// within the copying bound and the heap returns.
#[test]
fn under_a_small_ceiling_the_heap_returns_after_a_drop() {
    let ceiling = 48 << 17;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let mut roots = RootSet::new();
    grow_to(&mut heap, class, &mut roots, 1_000, ceiling * 72 / 100);
    heap.collect(&mut [&mut roots]);
    assert!(heap.shared.rule.switched(), "{:?}", heap.stats());
    roots.truncate(4);
    let took = garbage_until_return(&mut heap, class, &mut roots, 6);
    let returned = heap.stats();
    assert_eq!(
        (returned.compaction_switches, returned.compaction_returns),
        (1, 1)
    );
    // The drop's collection compacts and gives back, the next copies and returns.
    assert_eq!(took, 2, "collections to the return");
    let (idle, active, side) = memory(&heap);
    assert!(
        idle + active + side <= ceiling,
        "{idle} + {active} + {side}"
    );
}

/// D113, no oscillation: a live set held near the copying bound less E's budget and wiggled by 2 %
/// at every collection, up at one and down at the next, E's rule on counts. Phase one, 0.495 to
/// 0.505 of the copying bound: E's threshold, at its floor of twice the live words once the held
/// budget shrank, straddles the bound — the pauses within it give back, yet B.2's test, which
/// counts the side tables a compacting heap holds (about 2 % of C′) beside a copy's worst case of
/// the threshold's carved words, still fails, so the heap stays compacting: no switch, no return.
/// Phase two, 0.45: the threshold lies within the bound by more than that, the pause gives back,
/// the heap returns once, then copies. Phase three, wiggled across the copying bound itself: one
/// switch more, no return. Bounded by the rule's own hysteresis, no number of D113's: since slice
/// WS-RC2d (D116) a switch needs E's threshold — at least twice the live words — past the copying
/// bound (or the live words and the round's leading request), a return that threshold within it
/// and B.2's test passing, whose margin is the side tables and the copy's chunks; a wiggle of 2 %
/// around half the copying bound stays inside that margin once switched, so at most one switch and
/// one return a phase, exactly as asserted. A large request switches the heap from any live set,
/// and the next collection returns it (the review's m7,
/// `a_recurring_large_temporary_switches_and_returns_each_time`). Every give-back stayed above the
/// bump pointer — `give_back_now`'s own assertion, live in the test builds, on each of them; the
/// pauses gave pages back — and at every collection the heap stayed within the ceiling and two copy
/// chunks.
#[test]
fn near_the_copying_bound_the_switch_and_the_return_do_not_oscillate() {
    let ceiling = 64 << 17;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let copying = heap.shared.copying_bound(0, 0);
    let limit = ceiling + 2 * crate::space::copy_chunk_words_for(ceiling);
    let mut roots = RootSet::new();
    while roots.len() * 1_002 <= copying + 200_000 {
        alloc(&mut heap, class, &mut roots, 1_000, true);
        heap.add_steps(1_000);
    }
    heap.collect(&mut [&mut roots]);
    assert!(heap.shared.rule.switched());
    let wiggle = |heap: &mut Heap, roots: &mut RootSet, share: usize, collections: u64| {
        let base = copying * share / 1_000 / 1_002;
        let from = heap.stats().collections;
        let mut last = from;
        while heap.stats().collections < from + collections {
            alloc(heap, class, roots, 1_000, false);
            heap.add_steps(100_000);
            if heap.stats().collections != last {
                last = heap.stats().collections;
                let target = if last.is_multiple_of(2) {
                    base + base / 50
                } else {
                    base
                };
                while roots.len() < target {
                    alloc(heap, class, roots, 1_000, true);
                }
                roots.truncate(target);
                let (idle, active, side) = memory(heap);
                assert!(idle + active + side <= limit, "collection {last}");
            }
        }
        let st = heap.stats();
        (st.compaction_switches, st.compaction_returns)
    };
    let before = heap_given(&heap);
    assert_eq!(
        wiggle(&mut heap, &mut roots, 495, 60),
        (1, 0),
        "at the edge"
    );
    assert!(heap.shared.rule.switched());
    assert!(heap_given(&heap) > before, "no give-back at the edge");
    assert_eq!(wiggle(&mut heap, &mut roots, 450, 30), (1, 1), "within");
    assert!(!heap.shared.rule.switched());
    let copied = heap.stats().compactions;
    assert_eq!(
        wiggle(&mut heap, &mut roots, 450, 10),
        (1, 1),
        "after the return"
    );
    assert_eq!(heap.stats().compactions, copied, "copies after the return");
    assert_eq!(
        wiggle(&mut heap, &mut roots, 990, 40),
        (2, 1),
        "across the bound"
    );
}

/// The words given back so far, inside the pauses and between rounds.
fn heap_given(heap: &Heap) -> u64 {
    heap.shared.copiers.background().counts().2
}

/// The active semispace's touched words and its bump pointer.
fn active_touched_and_top(heap: &Heap) -> (usize, usize) {
    let ([a, b], _) = heap.shared.rule.touched();
    let touched = if heap.shared.active.load(Ordering::Acquire) == 0 {
        a
    } else {
        b
    };
    (touched, heap.shared.active_space().top())
}

/// The review's m7, a documented behaviour (pre-existing since WS-RC2; the integrator: no change):
/// a live set steady at about 0.35 of the copying bound and, now and then, one large temporary that
/// takes the live words and the request past the copying bound. The request cannot be copied, so
/// each temporary switches the heap in the pause its request leads, and the next collection, the
/// temporary dead, copies and returns: as many switches and returns as temporaries, no compaction
/// (the switch's collection itself copies), the heap within the ceiling. Each cycle gives a
/// semispace back at the switch and first-touches the live set again at the return: 1 409 024 words
/// given back a cycle here, the live set 688 194 (ADR-034's notes of WS-RC2b, m7); since the review
/// of WS-RC2d's M1 the returning pause gives the old from-space back above the threshold too. And
/// the review's n8: the switching pause keeps the words its request is carved onto in the same
/// round (1 859 584 words given back a cycle before, the request's re-touched at once): no
/// give-back starts below them.
#[test]
fn a_recurring_large_temporary_switches_and_returns_each_time() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let copying = heap.shared.copying_bound(0, 0);
    let mut roots = RootSet::new();
    while roots.len() * 102 < copying * 35 / 100 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(100_000);
    }
    let live = roots.len() * 102;
    let w = heap.worker();
    let start = heap.stats();
    for cycle in 0..6 {
        heap.add_steps(100_000_000);
        let before = heap_given(&heap);
        // The semispace the switching collection copies into, and how far it was touched.
        let (idle_before, _, _) = memory(&heap);
        heap.alloc(
            w,
            &mut roots,
            AllocRequest::pointers(class, copying - live + 4096),
        )
        .unwrap();
        let (touched, top) = active_touched_and_top(&heap);
        let switched = heap_given(&heap);
        assert!(heap.shared.rule.switched(), "cycle {cycle}: no switch");
        assert!(
            switched > before,
            "cycle {cycle}: nothing given back at the switch"
        );
        // n8: the switching pause gives the active semispace back above the threshold and its
        // tails and keeps the request's words: no give-back starts below the request's end, so
        // the active semispace's touched mark is at least that end or what the copy's to-space
        // had touched before (before n8's fix a give-back lowered it to the threshold's tails,
        // below both). Where the to-space was touched below the request's end — the first cycle,
        // and since M1's fix every cycle, the return having given it back above its threshold —
        // nothing is given back and the request's carve is recorded at the next collection.
        assert!(
            touched >= top.min(idle_before),
            "cycle {cycle}: the request's words given back ({touched} < {top}, the to-space \
             touched to {idle_before} before)"
        );
        let c = heap.stats().collections;
        while heap.stats().collections < c + 3 {
            alloc(&mut heap, class, &mut roots, 100, false);
            heap.add_steps(100_000);
        }
        assert!(!heap.shared.rule.switched(), "cycle {cycle}: no return");
        let (idle, active, side) = memory(&heap);
        assert!(
            idle + active + side <= ceiling,
            "cycle {cycle}: {idle} + {active} + {side}"
        );
    }
    let end = heap.stats();
    assert_eq!(end.compaction_switches - start.compaction_switches, 6);
    assert_eq!(end.compaction_returns - start.compaction_returns, 6);
    assert_eq!(end.compactions, start.compactions, "a compaction");
}
