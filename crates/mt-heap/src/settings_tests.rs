//! The collector's two settings at run time (ADR-032 B, D.4 and ADR-034 B.1 as amended by slice
//! WS-E10.2; `RuntimeDiagnostics copyThreads:` and `compactionSetting:`): each set inside a world
//! stop and read by the next collection from its start; the copy threads with `--gc-threads N`'s
//! meaning, V₀'s rule off (the start's count bringing the start's V₀ back), a higher count's
//! threads made after the stop and a lower count's left parked, refused where a seed must repeat,
//! outside 1 to 4 096 and for the oracle's serial copy; the compaction setting `auto` and `always`
//! both ways, `auto`'s switch kept consistent, `never` refused while `auto` has switched, with the
//! ceiling below twice the live words and with the threshold past the copying bound, before any
//! change.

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
    assert_eq!(
        set_threads(&mut heap, &mut roots, 4),
        Err(SettingRefused::SerialCopies)
    );
    assert_eq!(heap.copy_threads(), 1);
    let (mut heap, _) = heap_of(HeapConfig {
        copy_threads: 2,
        ..HeapConfig::default()
    });
    for threads in [0, crate::MAX_COPY_THREADS + 1] {
        assert_eq!(
            set_threads(&mut heap, &mut roots, threads),
            Err(SettingRefused::CopyThreadsOutOfRange { threads })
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
        matches!(refused, Err(SettingRefused::PastCopyingBound { .. })),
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
    assert!(refused.unwrap_err().to_string().contains("C.3"));
    assert_eq!(heap.compaction(), Compaction::Always);
}
