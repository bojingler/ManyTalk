//! The collector's two settings at run time (ADR-032 B, D.4 and ADR-034 B.1 as amended by slice
//! WS-E10.2; `RuntimeDiagnostics copyThreads:` and `compactionSetting:`): each set inside a world
//! stop and read by the next collection from its start; the copy threads with `--gc-threads N`'s
//! meaning, V₀'s rule off (the start's count bringing the start's V₀ back), a higher count's
//! threads made after the stop and a lower count's left parked, refused where a seed must repeat,
//! outside 1 to 4 096 and for the oracle's serial copy; the compaction setting `auto` and `always`
//! both ways, `auto`'s switch kept consistent, `never` refused while `auto` has switched, with the
//! ceiling below twice the live words and with the threshold past the copying bound, before any
//! change.

use std::sync::atomic::Ordering;

use mt_core::{Branch, ClassIndex, Format, Oop};

use crate::{
    AllocRequest, ClassRecord, Compaction, Heap, HeapConfig, RootSet, RuleClock, SettingRefused,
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

fn set_threads(heap: &mut Heap, roots: &mut RootSet, threads: u32) -> Result<u32, SettingRefused> {
    let result = heap.stop_world(&mut [roots]).set_copy_threads(threads);
    heap.prepare_copy_threads();
    result
}

fn set_compaction(
    heap: &mut Heap,
    roots: &mut RootSet,
    setting: Compaction,
) -> Result<Compaction, SettingRefused> {
    heap.stop_world(&mut [roots]).set_compaction(setting)
}

/// ADR-032 B, D.4 as amended: a count set at a stop is the next collection's, V₀'s rule off; the
/// threads a higher count needs are made after the stop (`prepare_copy_threads`, B.4); a lower
/// count makes and stops nothing, the threads beyond it parked, and the next collection is offered
/// the lower count; the start's count again brings the start's V₀ back.
#[test]
fn copy_threads_set_at_a_stop_apply_from_the_next_collection() {
    let (mut heap, class) = heap_of(HeapConfig {
        copy_threads: 1,
        copy_break_even_words: 1 << 20,
        copy_threads_at_live_words: 0,
        ..HeapConfig::default()
    });
    let mut roots = RootSet::new();
    for _ in 0..64 {
        alloc(&mut heap, class, &mut roots, 8, true);
    }
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().last_planned_threads, 1);
    assert_eq!(heap.copy_threads_created(), 0);
    assert_eq!(set_threads(&mut heap, &mut roots, 3), Ok(1));
    assert_eq!(heap.copy_threads(), 3);
    assert_eq!(heap.copy_break_even_words(), 0, "V₀'s rule off");
    assert_eq!(heap.config().copy_threads, 1, "the start's count stays");
    assert_eq!(heap.copy_threads_created(), 2, "made after the stop");
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().last_planned_threads, 3);
    assert_eq!(set_threads(&mut heap, &mut roots, 2), Ok(3));
    assert_eq!(
        heap.copy_threads_created(),
        2,
        "the threads beyond it stay parked"
    );
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().last_planned_threads, 2);
    // The start's count again: the start's V₀ with it, the small heap copied by one thread.
    assert_eq!(set_threads(&mut heap, &mut roots, 1), Ok(2));
    assert_eq!(heap.copy_break_even_words(), 1 << 20);
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().last_planned_threads, 1);
    assert_eq!(roots.len(), 64);
}

/// The refusals, before any change: the reference executor with a Level 0 form keeps every copy
/// at one thread (ADR-032 question 2's scope, `serial_copies`), a count outside 1 to 4 096, the
/// oracle's serial copy (a start's count 0).
#[test]
fn copy_threads_are_refused_where_a_seed_must_repeat_and_outside_their_range() {
    let (mut heap, _) = heap_of(HeapConfig {
        copy_threads: 1,
        serial_copies: true,
        ..HeapConfig::default()
    });
    let mut roots = RootSet::new();
    // Four, or the most that this machine allows: a count beyond that is refused for itself, first.
    let threads = heap.copy_threads_maximum().min(4);
    assert_eq!(
        set_threads(&mut heap, &mut roots, threads),
        Err(SettingRefused::SerialCopies)
    );
    assert_eq!(heap.copy_threads(), 1);
    let (mut heap, _) = heap_of(HeapConfig {
        copy_threads: 2,
        ..HeapConfig::default()
    });
    let most = heap.copy_threads_maximum();
    for threads in [0, most + 1, crate::MAX_COPY_THREADS + 1] {
        assert_eq!(
            set_threads(&mut heap, &mut roots, threads),
            Err(SettingRefused::CopyThreadsOutOfRange { threads, most })
        );
    }
    assert_eq!(heap.copy_threads(), 2);
    let (mut heap, _) = heap_of(HeapConfig {
        copy_threads: 0,
        ..HeapConfig::default()
    });
    assert_eq!(
        set_threads(&mut heap, &mut roots, 2),
        Err(SettingRefused::SerialOracle)
    );
    assert!(SettingRefused::SerialCopies.to_string().contains("seed"));
}

/// ADR-034 B.1 as amended: `always` and `auto` both ways and `never` on a small heap, each the next
/// collection's from its start — a requested collection compacts under `always` and copies under
/// `auto` while the copy fits, and a requested compaction copies under `never` (B.4).
#[test]
fn the_compaction_setting_changes_at_a_stop_for_the_next_collection() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let mut roots = RootSet::new();
    for _ in 0..64 {
        alloc(&mut heap, class, &mut roots, 8, true);
    }
    heap.collect(&mut [&mut roots]);
    let start = heap.stats();
    assert_eq!(start.compactions, 0);
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Always),
        Ok(Compaction::Auto)
    );
    assert_eq!(heap.compaction(), Compaction::Always);
    assert_eq!(
        heap.config().compaction,
        Compaction::Auto,
        "the start's stays"
    );
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, 1, "compacted under always");
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Auto),
        Ok(Compaction::Always)
    );
    assert!(!heap.is_switched(), "a small heap copies under auto");
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, 1, "copied under auto");
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Never),
        Ok(Compaction::Auto)
    );
    heap.collect_compacting(&mut [&mut roots]);
    assert_eq!(
        heap.stats().compactions,
        1,
        "a requested compaction copies under never"
    );
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Always),
        Ok(Compaction::Never)
    );
    heap.collect_compacting(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, 2);
    assert_eq!(heap.stats().compaction_switches, 0);
    assert_eq!(roots.len(), 64);
}

/// `never` only where the copy fits, and `auto`'s switch consistent: a heap that grew past the
/// copying bound under `auto` has switched and refuses `never`; `always` clears the switch and
/// still refuses `never`, the threshold past the copying bound; `auto` again switches it, counted
/// as a load's switch; and a live set past half the ceiling under `always` refuses `never` by C.3.
/// Each refusal changes nothing.
#[test]
fn never_is_refused_while_the_copy_would_not_fit() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let copying = heap.shared.copying_bound(0, 0);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= copying + (1 << 16) {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    assert!(heap.is_switched());
    let switches = heap.stats().compaction_switches;
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Never),
        Err(SettingRefused::Switched)
    );
    assert_eq!(heap.compaction(), Compaction::Auto);
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Always),
        Ok(Compaction::Auto)
    );
    assert!(!heap.is_switched(), "always clears auto's switch");
    let refused = set_compaction(&mut heap, &mut roots, Compaction::Never);
    assert!(
        matches!(
            refused,
            Err(SettingRefused::PastNeverBound { .. } | SettingRefused::TouchedPages { .. })
        ),
        "{refused:?}"
    );
    assert_eq!(heap.compaction(), Compaction::Always);
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Auto),
        Ok(Compaction::Always)
    );
    assert!(
        heap.is_switched(),
        "auto switches a heap past the copying bound"
    );
    assert_eq!(heap.stats().compaction_switches, switches + 1);
    // Under `always` a live set past half the ceiling: C.3's rule refuses `never`.
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Always),
        Ok(Compaction::Auto)
    );
    while roots.len() * 102 <= ceiling / 2 + (1 << 16) {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    heap.collect(&mut [&mut roots]);
    let refused = set_compaction(&mut heap, &mut roots, Compaction::Never);
    assert!(
        matches!(refused, Err(SettingRefused::CeilingBelowTwiceLive { .. })),
        "{refused:?}"
    );
    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("below twice the live words")
    );
    assert_eq!(heap.compaction(), Compaction::Always);
}

/// The heap's pages in B.2's unit (the review of slice WS-E10.2): each semispace's touched or
/// planned words — the active one's at least its carved words — and the side tables'.
fn pages_of(heap: &Heap) -> usize {
    let (touched, side) = heap.shared.rule.touched();
    let planned = heap.shared.rule.planned();
    let a = heap.shared.active.load(Ordering::Acquire);
    touched[a].max(planned[a]).max(heap.shared.spaces[a].top())
        + touched[1 - a].max(planned[1 - a])
        + crate::gc::side_table_words(&heap.shared.config, side)
}

/// Garbage of `rounds` collections, quiet ones (counts, E.7), so that E's threshold may shrink.
fn collect_rounds(heap: &mut Heap, class: ClassIndex, roots: &mut RootSet, rounds: u64) {
    let start = heap.stats().collections;
    while heap.stats().collections < start + rounds {
        alloc(heap, class, roots, 100, false);
        heap.add_steps(100_000);
    }
}

/// A 32 MiB ceiling's heap with the setting `compaction`, its work between rounds on.
fn ceiling_heap(compaction: Compaction) -> (Heap, ClassIndex, usize) {
    let ceiling = 1 << 22;
    let (heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        compaction,
        pages: true,
        ..HeapConfig::with_ceiling(ceiling)
    });
    (heap, class, ceiling)
}

/// The review's M1, its probe made a regression test: under `always` a live set past half the
/// ceiling drops; once E's threshold and the carved words lie within the copying bound, `auto` is
/// set. The active semispace is still touched where `always` carved, past the copying bound, so
/// the heap enters `auto` switched (the one rule, `redecide_switch`) and its pages come back
/// within the ceiling by B.2's return and D113's give-back; unswitched it stayed at 1.107 C,
/// every collection compacting with the idle semispace touched ahead.
#[test]
fn always_to_auto_after_a_drop_enters_switched_and_comes_back_within_the_ceiling() {
    let (mut heap, class, ceiling) = ceiling_heap(Compaction::Always);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= ceiling * 6 / 10 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    heap.collect(&mut [&mut roots]);
    roots.truncate(4000);
    let mut n = 0;
    loop {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(100_000);
        n += 1;
        let cap = heap.capacity_words();
        let index = heap.shared.threshold_words();
        let live = heap.shared.live.load(Ordering::Acquire);
        let a = heap.shared.active.load(Ordering::Acquire);
        let copying = heap.shared.copying_bound(index - cap, live);
        if cap < copying / 2 && heap.shared.spaces[a].top() < copying {
            break;
        }
        assert!(n < 3_000_000, "no shrink");
    }
    let switches = heap.stats().compaction_switches;
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Auto),
        Ok(Compaction::Always)
    );
    assert!(
        heap.is_switched(),
        "the active semispace touched past the copying bound"
    );
    assert_eq!(heap.stats().compaction_switches, switches + 1);
    collect_rounds(&mut heap, class, &mut roots, 10);
    assert!(!heap.is_switched(), "returned");
    assert!(
        pages_of(&heap) <= ceiling,
        "pages {:.4} C",
        pages_of(&heap) as f64 / ceiling as f64
    );
    assert_eq!(roots.len(), 4000);
}

/// The review's m3: a heap that ran under `never` takes `never` back after `always` and `auto`
/// with no collection between, and after a collection under `auto`: its threshold lies within
/// `never`'s own bound, C/2, and its pages within what `never` holds. `never → auto` counts a
/// switch only where the heap switches by the one rule, and a small heap does not.
#[test]
fn a_heap_that_ran_under_never_takes_never_back() {
    let (mut heap, class, ceiling) = ceiling_heap(Compaction::Never);
    let mut roots = RootSet::new();
    for _ in 0..1000 {
        alloc(&mut heap, class, &mut roots, 100, true);
    }
    heap.collect(&mut [&mut roots]);
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Auto),
        Ok(Compaction::Never)
    );
    assert!(!heap.is_switched(), "a small heap copies");
    assert_eq!(heap.stats().compaction_switches, 0);
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Never),
        Ok(Compaction::Auto)
    );
    while roots.len() * 102 <= ceiling * 3 / 10 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    heap.collect(&mut [&mut roots]);
    for setting in [Compaction::Always, Compaction::Never, Compaction::Auto] {
        let previous = heap.compaction();
        assert_eq!(set_compaction(&mut heap, &mut roots, setting), Ok(previous));
    }
    collect_rounds(&mut heap, class, &mut roots, 3);
    let back = set_compaction(&mut heap, &mut roots, Compaction::Never);
    if heap.is_switched() {
        assert_eq!(back, Err(SettingRefused::Switched));
    } else {
        assert_eq!(back, Ok(Compaction::Auto));
    }
    assert!(pages_of(&heap) <= ceiling + ceiling / 32);
}

/// The review's m4: `never`'s refusal of pages a compaction touched (TouchedPages) — under
/// `always` a live set past half the ceiling dropped, its threshold back within C/2 while its
/// active semispace stays touched where `always` carved —, its text naming why; nothing changes.
#[test]
fn never_refuses_pages_a_compaction_touched() {
    let (mut heap, class, ceiling) = ceiling_heap(Compaction::Always);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= ceiling * 7 / 10 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    heap.collect(&mut [&mut roots]);
    roots.truncate(4000);
    let mut n = 0;
    while heap.capacity_words() > ceiling / 4 {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(100_000);
        n += 1;
        assert!(n < 3_000_000, "no shrink");
    }
    let refused = set_compaction(&mut heap, &mut roots, Compaction::Never);
    assert!(
        matches!(refused, Err(SettingRefused::TouchedPages { .. })),
        "{refused:?}"
    );
    assert!(refused.unwrap_err().to_string().contains("never holds"));
    assert_eq!(heap.compaction(), Compaction::Always);
}

/// The review's m4: a fixed heap and a heap without a ceiling take `never` at once and back.
#[test]
fn a_fixed_heap_and_a_heap_without_a_ceiling_take_never() {
    for config in [HeapConfig::fixed(1 << 20), HeapConfig::default()] {
        let (mut heap, class) = heap_of(config);
        let mut roots = RootSet::new();
        for _ in 0..1000 {
            alloc(&mut heap, class, &mut roots, 100, true);
        }
        heap.collect(&mut [&mut roots]);
        for setting in [Compaction::Never, Compaction::Always, Compaction::Never] {
            let previous = heap.compaction();
            assert_eq!(set_compaction(&mut heap, &mut roots, setting), Ok(previous));
            heap.collect(&mut [&mut roots]);
            assert!(!heap.is_switched());
        }
        assert_eq!(roots.len(), 1000);
    }
}

/// The review's m4: with more than one worker the threads a higher count needs beside the
/// stopped workers (`prepare_copy_threads`: every other worker takes a seat first), and below
/// 32 MiB live none at all (B.4), the next collection offered the count the threads that exist
/// allow.
#[test]
fn prepare_counts_the_stopped_workers_and_waits_for_32_mib() {
    let (mut heap, _) = heap_of(HeapConfig {
        workers: 2,
        copy_threads: 1,
        copy_threads_at_live_words: 0,
        ..HeapConfig::default()
    });
    let mut roots = RootSet::new();
    let most = heap.copy_threads_maximum();
    let count = most.min(4);
    assert_eq!(set_threads(&mut heap, &mut roots, count), Ok(1));
    assert_eq!(
        heap.copy_threads_created(),
        (count as usize).saturating_sub(2),
        "seats beside the leader and the other worker"
    );
    let (mut heap, class) = heap_of(HeapConfig {
        copy_threads: 1,
        ..HeapConfig::default()
    });
    for _ in 0..64 {
        alloc(&mut heap, class, &mut roots, 8, true);
    }
    heap.collect(&mut [&mut roots]);
    assert_eq!(set_threads(&mut heap, &mut roots, count), Ok(1));
    assert_eq!(heap.copy_threads_created(), 0, "below 32 MiB live: none");
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().last_planned_threads, 1, "the leader alone");
}

/// The review's m4 and n1: the pages after every setting change, a few collections later, within
/// the ceiling as `auto` from the start holds it — the copy threads raised and lowered (the copying
/// bound moves with them, and the switch is decided again), `always`, `auto` and `never` in turn on
/// a heap past a quarter of the ceiling.
#[test]
fn the_pages_stay_within_the_ceiling_after_every_setting_change() {
    let (mut heap, class, ceiling) = ceiling_heap(Compaction::Auto);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= ceiling * 3 / 10 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    // Four threads: at a 32 MiB ceiling a copy chunk a thread is a share of the ceiling of its own
    // (the review's m2; fifteen threads from the start hold 1.27 C under `never` there too).
    let count = heap.copy_threads_maximum().min(4);
    let steps: [(Option<u32>, Option<Compaction>); 7] = [
        (Some(count), None),
        (None, Some(Compaction::Always)),
        (Some(1), None),
        (None, Some(Compaction::Auto)),
        (None, Some(Compaction::Never)),
        (Some(count), None),
        (None, Some(Compaction::Auto)),
    ];
    for (threads, compaction) in steps {
        if let Some(threads) = threads {
            set_threads(&mut heap, &mut roots, threads).unwrap();
        }
        if let Some(compaction) = compaction {
            let result = set_compaction(&mut heap, &mut roots, compaction);
            assert!(
                result.is_ok() || compaction == Compaction::Never,
                "{compaction:?}: {result:?}"
            );
        }
        // n1: an unswitched `auto` heap's threshold lies within the copying bound.
        if heap.compaction() == Compaction::Auto && !heap.is_switched() {
            let cap = heap.capacity_words();
            let index = heap.shared.threshold_words();
            let live = heap.shared.live.load(Ordering::Acquire);
            assert!(cap <= heap.shared.copying_bound(index - cap, live));
        }
        collect_rounds(&mut heap, class, &mut roots, 4);
        // Within the ceiling as `auto` from the start holds it in B.2's unit, plans and side
        // tables counted: 1.013 C for this heap, switched, with no setting changed (the M1 heap
        // held 1.107 C).
        assert!(
            pages_of(&heap) <= ceiling + ceiling / 32,
            "{threads:?} {compaction:?}: pages {:.4} C",
            pages_of(&heap) as f64 / ceiling as f64
        );
    }
}

/// The re-check of slice WS-E10.2 (WS-E10.2b): the copy-thread setter decides `auto`'s switch
/// again (the review's n1). A heap that started with 64 copy threads, set to one at run time,
/// grows unswitched; at each collection the start's 64 are set again, which lowers the copying
/// bound by 63 lane chunks, and set back. The first time an unswitched heap's threshold, carved
/// words or touched pages lie past the lowered bound, the setter switches it, with no collection
/// between, and counts the switch; without `redecide_switch` in the setter the heap grows until a
/// pause switches it and the test fails.
#[test]
fn raising_the_copy_threads_switches_a_heap_the_lowered_bound_leaves_past() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        copy_threads: 64,
        copy_threads_at_live_words: usize::MAX,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let mut roots = RootSet::new();
    assert_eq!(set_threads(&mut heap, &mut roots, 1), Ok(64));
    let mut collections = heap.stats().collections;
    let mut found = false;
    while !heap.is_switched() {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
        if heap.stats().collections == collections {
            continue;
        }
        collections = heap.stats().collections;
        if heap.is_switched() {
            break;
        }
        let switches = heap.stats().compaction_switches;
        assert_eq!(set_threads(&mut heap, &mut roots, 64), Ok(1));
        if heap.is_switched() {
            assert_eq!(
                heap.stats().collections,
                collections,
                "switched by the setter"
            );
            assert_eq!(heap.stats().compaction_switches, switches + 1);
            found = true;
            break;
        }
        assert_eq!(set_threads(&mut heap, &mut roots, 1), Ok(64));
    }
    assert!(
        found,
        "a pause switched the heap first: the setter decided nothing"
    );
}

/// The re-check of slice WS-E10.2: the start's count is taken above the run-time cap (the
/// processors less one), so that `--gc-threads` keeps its range of 1 to 4 096; any other count
/// above the cap is refused.
#[test]
fn the_starts_count_is_taken_above_the_cap() {
    let most = crate::Heap::new(HeapConfig::default()).copy_threads_maximum();
    let start = (most + 5).min(crate::MAX_COPY_THREADS);
    let (mut heap, _) = heap_of(HeapConfig {
        copy_threads: start,
        copy_threads_at_live_words: usize::MAX,
        ..HeapConfig::default()
    });
    let mut roots = RootSet::new();
    assert_eq!(set_threads(&mut heap, &mut roots, 1), Ok(start));
    assert_eq!(
        set_threads(&mut heap, &mut roots, most + 1),
        Err(SettingRefused::CopyThreadsOutOfRange {
            threads: most + 1,
            most
        })
    );
    assert_eq!(set_threads(&mut heap, &mut roots, start), Ok(1));
    assert_eq!(heap.copy_threads(), start);
}

/// The re-check of slice WS-E10.2: every compaction under `always` gives the idle semispace's
/// pages back before it begins (B.4's order; the review's n2). A copying heap (`never`) with its
/// work between rounds on has its idle semispace touched; `always` is set, and the next full
/// collection compacts with the idle semispace's marks at 0 as it begins. Without the give-back
/// first they are given back only in the rule step after the compaction, and the test fails.
#[test]
fn a_compaction_under_always_begins_with_the_idle_semispace_given_back() {
    let (mut heap, class, ceiling) = ceiling_heap(Compaction::Never);
    let mut roots = RootSet::new();
    while roots.len() * 102 <= ceiling / 5 {
        alloc(&mut heap, class, &mut roots, 100, true);
        heap.add_steps(10);
    }
    collect_rounds(&mut heap, class, &mut roots, 2);
    let idle = 1 - heap.shared.active.load(Ordering::Acquire);
    let (touched, _) = heap.shared.rule.touched();
    let planned = heap.shared.rule.planned();
    assert!(
        touched[idle].max(planned[idle]) > 0,
        "a copying heap's idle semispace touched"
    );
    assert_eq!(
        set_compaction(&mut heap, &mut roots, Compaction::Always),
        Ok(Compaction::Never)
    );
    let _ = crate::gc::idle_at_compaction_here();
    let compactions = heap.stats().compactions;
    while heap.stats().compactions == compactions {
        alloc(&mut heap, class, &mut roots, 100, false);
        heap.add_steps(10);
    }
    assert_eq!(crate::gc::idle_at_compaction_here(), Some(0));
}

/// The re-check of slice WS-E10.2: `touched_words` counts the plans as B.2's test does (the
/// review's n5): each semispace's touched or planned words, the active one's at least its carved
/// words. Read over marks set for the test.
#[test]
fn touched_words_counts_the_plans() {
    let (heap, _) = heap_of(HeapConfig::default());
    let a = heap.shared.active.load(Ordering::Acquire);
    let top = heap.shared.spaces[a].top();
    let mut touched = [0; 2];
    let mut planned = [0; 2];
    touched[a] = top + 100;
    planned[a] = top + 300;
    touched[1 - a] = 1000;
    planned[1 - a] = 5000;
    heap.shared.rule.set_marks(touched, planned);
    assert_eq!(heap.touched_words(), top + 300 + 5000);
    planned = [0; 2];
    heap.shared.rule.set_marks(touched, planned);
    assert_eq!(heap.touched_words(), top + 100 + 1000);
}
