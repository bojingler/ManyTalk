//! The sliding compaction on Windows' reservation arm (ADR-034 A.9, B.2, C.4, C.5; slice WS-RC3):
//! the side tables' reservation, committed ahead of the mark and decommitted when the heap gives
//! them back; a refusal of that commit, which copies (C.4) and gives the tables' pages and marks
//! back (WS-RC2's review n2); a refusal of the copy's commit ahead, which compacts (B.2's test,
//! F.1's "a refused copy commit compacting"); what stays the process's out-of-memory report; and
//! `--zeroed-semispaces`' side tables, zeroed allocations committed whole (C.4), and since the
//! administrator's decision D125 its semispaces half the ceiling, its threshold within half of it.
//! Since slice WS-RC4 (ADR-034 C.6; D124, D125) also the commit charge held within the ceiling:
//! m6's shape under each setting, a heap within its ceiling that makes no give-back call, the
//! copy's commit ahead capped at the room, and a refusal past the room, which ends the process
//! inside the copy. Since slice WS-K35 a heap without a shadow pool, whose tables reserve none.
//! Compiled where the arm is: `cfg(all(windows, not(feature = "zeroed-semispaces")))`; run on the
//! administrator's Windows machine.

use mt_core::{AttemptId, Branch, ClassIndex, Format, Oop};

use crate::compact::{
    REGION_WORDS, side_commit_limit_here, side_table_bytes, side_table_commit_limits_here,
};
use crate::space::{SPACE_STRIDE, committed_ahead_here, limit_commits_here};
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

/// The side tables' bytes committed for a compaction whose carved top is `top`: every table's
/// share of whole regions up to the one that holds the top (`SideTables::take_up`), and the shadow
/// pool of `pool` words whole (slice WS-RC6).
fn committed_for(top: usize, pool: usize) -> usize {
    let regions = (top + 1).div_ceil(REGION_WORDS);
    let blocks = regions * (REGION_WORDS / 64);
    blocks * 8 + blocks * 2 + regions * size_of::<crate::compact::Region>() + pool * 8
}

/// ADR-034 A.9, C.4, C.5 (slice WS-RC3): on the arm the side tables are reservations of their own
/// over the semispace's reservation's share, made at the first compaction with nothing committed;
/// the compaction commits ahead of its mark the share of whole regions up to its top's — no more;
/// a requested compaction gives them back after it by a decommit, the reservations kept (B.4); the
/// next compaction commits again, zeroed (its check before the mark reads the bitmap zero), makes
/// no tables, and the survivors are whole.
#[test]
fn the_side_tables_are_reserved_committed_ahead_of_the_mark_and_decommitted() {
    let ceiling = 1 << 24;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 22,
        compaction: Compaction::Always,
        ..HeapConfig::with_ceiling(ceiling)
    });
    let pool = heap.shared.config.shadow_pool_words();
    assert!(pool > 0, "a buffer for the copy thread");
    let mut roots = RootSet::new();
    for i in 0..48_000 {
        alloc(&mut heap, class, &mut roots, 30, i % 2 == 0);
    }
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(
        compactor.side_table_bytes(),
        0,
        "made at the first compaction"
    );
    let top = heap.shared.active_space().top();
    let before = heap.stats();
    heap.collect(&mut [&mut roots]);
    let after = heap.stats();
    assert_eq!(after.compactions, before.compactions + 1);
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1);
    assert_eq!(
        compactor.side_table_bytes(),
        side_table_bytes(ceiling) + pool * 8,
        "reserved over the semispace's reservation's share, the pool beside them"
    );
    assert_eq!(
        compactor.side_table_committed(),
        committed_for(top, pool),
        "committed ahead of the mark: whole regions up to the top's, no more"
    );
    assert_eq!(compactor.side_table_marks().0, top + 1, "the share in use");
    // B.4: a requested compaction gives the tables back after it, decommitted, kept.
    let given_before = heap.shared.pages_counts().2;
    heap.collect_compacting(&mut [&mut roots]);
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "kept");
    assert_eq!(
        compactor.side_table_bytes(),
        side_table_bytes(ceiling) + pool * 8
    );
    assert_eq!(
        compactor.side_table_committed(),
        0,
        "every page decommitted"
    );
    let (used, given, bytes) = compactor.side_table_marks();
    assert_eq!(used, 0);
    assert!(
        given > 0 && bytes >= committed_for(1, pool),
        "{given} {bytes}"
    );
    assert!(heap.shared.pages_counts().2 - given_before >= (bytes / 8) as u64);
    assert_eq!(heap.stats().side_table_words, 0);
    assert_eq!(heap.shared.rule.touched().1, 0);
    // The next compaction commits again, zeroed; no tables made.
    for _ in 0..1000 {
        alloc(&mut heap, class, &mut roots, 30, false);
    }
    let top = heap.shared.active_space().top();
    heap.collect(&mut [&mut roots]);
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1);
    assert_eq!(compactor.side_table_committed(), committed_for(top, pool));
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 30, "survivor {i}");
    }
}

/// A heap without a shadow pool on the arm (slice WS-K35, found by slice WS-W1 on the
/// administrator's Windows machine): below 128 buffers' words — a ceiling, fixed size or
/// reservation under 4 MiB — the heap has no pool ([`crate::compact::shadow_buffers`]), and its
/// side tables reserve nothing for one. Before the fix the pool's table of no elements was a
/// reservation of no bytes, which the system refuses (`mt_platform::ReservedTable::new`), so no
/// tables were made and every collection under `always` copied (C.4). Now the tables are made at
/// the first compaction over the semispace's share alone, committed ahead of the mark as any
/// heap's, decommitted and kept when a requested compaction gives them back (B.4), and the next
/// compaction compacts again with no tables made.
#[test]
fn a_heap_without_a_shadow_pool_makes_its_tables_and_compacts() {
    let words = 1 << 18;
    let (mut heap, class) = heap_of(HeapConfig {
        initial_words: 1 << 16,
        max_words: words,
        compaction: Compaction::Always,
        ..HeapConfig::default()
    });
    assert_eq!(
        heap.shared.config.shadow_pool_words(),
        0,
        "no pool below 128 buffers' words"
    );
    let mut roots = RootSet::new();
    for i in 0..1_000 {
        alloc(&mut heap, class, &mut roots, 30, i % 2 == 0);
    }
    let before = heap.stats();
    let top = heap.shared.active_space().top();
    heap.collect(&mut [&mut roots]);
    let after = heap.stats();
    assert_eq!(
        (after.collections, after.compactions),
        (before.collections + 1, before.compactions + 1),
        "compacted: {after:?}"
    );
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1);
    assert_eq!(
        compactor.side_table_bytes(),
        side_table_bytes(words),
        "the semispace's share, no pool"
    );
    if before.compactions == 0 {
        assert_eq!(compactor.side_table_committed(), committed_for(top, 0));
    }
    heap.collect_compacting(&mut [&mut roots]);
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "kept");
    assert_eq!(compactor.side_table_committed(), 0, "decommitted");
    for _ in 0..500 {
        alloc(&mut heap, class, &mut roots, 30, false);
    }
    let before = heap.stats();
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.stats().compactions, before.compactions + 1);
    assert_eq!(heap.shared.rule.compactor.side_tables_made(), 1);
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 30, "survivor {i}");
    }
}

/// ADR-034 C.4, A.9 and WS-RC2's review n2 (slice WS-RC3): the system refuses the commit of the
/// side tables' share — here past the share of 2²⁰ heap words (`side_commit_limit_here`) —, so
/// the compaction is impossible: the collection copies (C.4's path under `always`), the tables'
/// committed pages are given back with what the refused commit took, the rule's marks of them are
/// reset in that pause, and the tables are kept. The next compaction, whose share the system
/// grants, compacts again. Held at 4 Mi words (`--heap-fixed`), so that no collection falls
/// between the explicit ones.
#[test]
fn a_refused_commit_of_the_side_tables_copies_and_gives_them_back() {
    let (mut heap, class) = heap_of(HeapConfig {
        compaction: Compaction::Always,
        ..HeapConfig::fixed(1 << 22)
    });
    let mut roots = RootSet::new();
    for _ in 0..6000 {
        alloc(&mut heap, class, &mut roots, 30, true);
    }
    // The tables read the limit when they are made, at the first compaction (its leader is this
    // thread), and keep it.
    side_commit_limit_here(Some(1 << 20));
    heap.collect(&mut [&mut roots]);
    side_commit_limit_here(None);
    let first = heap.stats();
    assert_eq!((first.collections, first.compactions), (1, 1), "{first:?}");
    let compactor = &heap.shared.rule.compactor;
    assert!(compactor.side_table_committed() > 0);
    assert!(
        heap.shared.rule.touched().1 > 0,
        "the tables' share counted"
    );
    // Past the share the system grants: 1.4 Mi words carved.
    while heap.shared.active_space().top() < 1_400_000 {
        alloc(&mut heap, class, &mut roots, 30, false);
    }
    assert_eq!(heap.stats().collections, 1, "no collection between");
    heap.collect(&mut [&mut roots]);
    let refused = heap.stats();
    assert_eq!(refused.collections, 2);
    assert_eq!(refused.compactions, 1, "a copy (C.4)");
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "the tables kept");
    assert_eq!(
        compactor.side_table_committed(),
        0,
        "their pages given back"
    );
    assert_eq!(compactor.side_table_marks().0, 0);
    assert_eq!(
        heap.shared.rule.touched().1,
        0,
        "the rule's marks reset (n2)"
    );
    assert_eq!(refused.side_table_words, 0);
    // The copy dropped the garbage: the next compaction's share is granted.
    heap.collect(&mut [&mut roots]);
    let again = heap.stats();
    assert_eq!(again.compactions, 2, "asked for again, compacted");
    assert!(heap.shared.rule.compactor.side_table_committed() > 0);
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 30, "survivor {i}");
    }
}

/// WS-RC2's review n2 as WS-RC3's review m3 pins it (ADR-034 C.4, A.9): at the heap's first
/// compaction the bitmap's and the block offsets' commit ahead is granted and the region records'
/// refused — past the share of one region (`side_table_commit_limits_here`). The tables' marks are
/// 0 then, so the refused round's copy gives nothing of theirs back in its rule step: the
/// compaction itself gives back what the refused call committed, counted with the pages the
/// pauses give back (the review's n2), and keeps the tables. Without that give-back the bitmap's
/// and the offsets' pages would stay committed with no mark counting them.
#[test]
fn a_later_tables_refused_commit_gives_back_what_the_earlier_ones_committed() {
    let (mut heap, class) = heap_of(HeapConfig {
        compaction: Compaction::Always,
        ..HeapConfig::fixed(1 << 22)
    });
    let mut roots = RootSet::new();
    for _ in 0..6000 {
        alloc(&mut heap, class, &mut roots, 30, true);
    }
    let top = heap.shared.active_space().top();
    let regions = (top + 1).div_ceil(REGION_WORDS);
    assert!(regions > 1);
    let given_before = heap.shared.pages_counts().2;
    // The tables are made at this collection, its leader this thread, and keep the limits.
    side_table_commit_limits_here([None, None, Some(1), None]);
    heap.collect(&mut [&mut roots]);
    side_table_commit_limits_here([None; 4]);
    let st = heap.stats();
    assert_eq!(
        (st.collections, st.compactions),
        (1, 0),
        "a copy (C.4): {st:?}"
    );
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "the tables kept");
    assert_eq!(
        compactor.side_table_committed(),
        0,
        "the bitmap's and the offsets' pages given back"
    );
    assert_eq!(compactor.side_table_marks().0, 0);
    assert_eq!(heap.shared.rule.touched().1, 0, "no mark counts them");
    assert_eq!(st.side_table_words, 0);
    // The bitmap's and the offsets' share of the carved words, counted when given back.
    let blocks = regions * (REGION_WORDS / 64);
    let committed = blocks * 8 + blocks * 2;
    assert!(
        heap.shared.pages_counts().2 - given_before >= (committed / 8) as u64,
        "counted with the pauses' pages: {} words, {committed} bytes committed",
        heap.shared.pages_counts().2 - given_before
    );
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 30, "survivor {i}");
    }
}

/// The review's n4 (slice WS-RC6): the shadow pool, the side tables' fourth reservation, is
/// committed ahead of the mark after the other three; where the system refuses its commit — here no
/// word of it (`side_table_commit_limits_here`) — the compaction is impossible as for any of the
/// tables: the collection copies (C.4), the tables kept, and what the three committed is given
/// back, counted with the pauses' pages.
#[test]
fn the_pools_refused_commit_gives_back_what_the_tables_committed() {
    let (mut heap, class) = heap_of(HeapConfig {
        compaction: Compaction::Always,
        ..HeapConfig::fixed(1 << 22)
    });
    assert!(
        heap.shared.config.shadow_pool_words() > 0,
        "a pool to commit"
    );
    let mut roots = RootSet::new();
    for _ in 0..6000 {
        alloc(&mut heap, class, &mut roots, 30, true);
    }
    let top = heap.shared.active_space().top();
    let regions = (top + 1).div_ceil(REGION_WORDS);
    let given_before = heap.shared.pages_counts().2;
    side_table_commit_limits_here([None, None, None, Some(0)]);
    heap.collect(&mut [&mut roots]);
    side_table_commit_limits_here([None; 4]);
    let st = heap.stats();
    assert_eq!(
        (st.collections, st.compactions),
        (1, 0),
        "a copy (C.4): {st:?}"
    );
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "the tables kept");
    assert_eq!(
        compactor.side_table_committed(),
        0,
        "the tables' pages given back"
    );
    assert_eq!(st.side_table_words, 0);
    let blocks = regions * (REGION_WORDS / 64);
    let committed = blocks * 8 + blocks * 2 + regions * size_of::<crate::compact::Region>();
    assert!(
        heap.shared.pages_counts().2 - given_before >= (committed / 8) as u64,
        "counted with the pauses' pages"
    );
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 30, "survivor {i}");
    }
}

/// ADR-034 B.2 on the arm (F.1's "a refused copy commit compacting"; slice WS-RC3): where B.2's
/// counts let the copy run but the system refuses its commit ahead of the to-space — here the
/// semispace at the second base refuses commits past 4 096 words (`limit_commits_here`) —, the
/// collection compacts instead of reporting the process out of memory; the heap never flips, so
/// every collection compacts. The same workload without the limit copies. `auto` under a ceiling
/// of 128 MiB, a few MiB live.
#[test]
fn a_refused_commit_of_the_copy_compacts() {
    let config = HeapConfig {
        initial_words: 1 << 16,
        clock: RuleClock::Off,
        ..HeapConfig::with_ceiling(1 << 24)
    };
    assert_eq!(config.compaction, Compaction::Auto);
    let run = |limited: bool| {
        if limited {
            limit_commits_here(Some((config.base + SPACE_STRIDE, 4096)));
        }
        let (mut heap, class) = heap_of(config);
        limit_commits_here(None);
        let mut roots = RootSet::new();
        for i in 0..200_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 16 == 0);
        }
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 30, "survivor {i}");
        }
        heap.stats()
    };
    let limited = run(true);
    assert!(limited.collections > 2, "{limited:?}");
    assert_eq!(
        limited.compactions, limited.collections,
        "every collection compacts: {limited:?}"
    );
    let free = run(false);
    assert!(free.collections > 2, "{free:?}");
    assert_eq!(free.compactions, 0, "without the limit it copies: {free:?}");
}

/// The probe of [`what_stays_an_abort`]: the case to run in a child process.
const ABORT_PROBE: &str = "MT_ARM_ABORT_PROBE";

/// One case of [`what_stays_an_abort`], in the child: a heap whose second semispace refuses
/// commits past 4 096 words, then collections until the copy's commit is refused.
fn abort_probe(case: &str) {
    let base = HeapConfig::default().base;
    limit_commits_here(Some((base + SPACE_STRIDE, 4096)));
    let config = match case {
        // Under `never` the copy runs, and its commit ahead refused is the process's report.
        "never" => HeapConfig {
            compaction: Compaction::Never,
            ..HeapConfig::with_ceiling(1 << 24)
        },
        // Under `always` with the side tables refused too (C.4's path: the copy), the same.
        _ => {
            side_commit_limit_here(Some(64));
            HeapConfig {
                compaction: Compaction::Always,
                ..HeapConfig::with_ceiling(1 << 24)
            }
        }
    };
    let (mut heap, class) = heap_of(config);
    let mut roots = RootSet::new();
    for i in 0..200_000 {
        alloc(&mut heap, class, &mut roots, 30, i % 16 == 0);
    }
    heap.collect(&mut [&mut roots]);
    panic!("{case}: no out-of-memory report: {:?}", heap.stats());
}

/// ADR-034 A.9, C.4 and ADR-024 B.6 (slice WS-RC3): what stays the process's out-of-memory report
/// on the arm. A copy whose commit ahead the system refuses where no compaction can stand in —
/// under `never`, and under `always` when the side tables' commit is refused too (C.4's path, the
/// copy) — reports it before anything moves (`Space::commit_for_copy`'s `handle_alloc_error`), as
/// before the slice. Each case in a child process.
#[test]
fn what_stays_an_abort() {
    if let Ok(case) = std::env::var(ABORT_PROBE) {
        abort_probe(&case);
        return;
    }
    for case in ["never", "always"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "arm_tests::what_stays_an_abort",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(ABORT_PROBE, case)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "{case}: {:?}\n{stderr}",
            output.status
        );
        assert!(
            stderr.contains("memory allocation of") && !stderr.contains("no out-of-memory report"),
            "{case}: the process's out-of-memory report\n{stderr}"
        );
    }
}

/// ADR-034 C.4, ADR-027 B.2 (slice WS-RC3): under `--zeroed-semispaces`
/// (`HeapConfig::zeroed_semispaces`) the side tables are zeroed allocations over the
/// reservation's share, committed whole at the first compaction; a give-back frees them and the
/// next compaction makes them again. Since the administrator's decision D125 (ADR-034 C.6; slice
/// WS-RC4: "Halve its semispaces") each semispace is half the ceiling, as `manytalk`'s session
/// makes it, so both, committed whole from the start, are the ceiling's commit; the threshold's
/// bound is half the ceiling under every setting, without C′ (C′ capped by the reservation), so
/// under `auto` a live set up to about half the ceiling runs, compacting in place, and the
/// request past it is out of memory — where WS-RC3's heap, reserving the ceiling a semispace,
/// reached C′ at twice the ceiling's commit.
#[test]
fn under_zeroed_semispaces_the_side_tables_are_allocations_and_the_threshold_stays_within_half() {
    let ceiling = 1 << 22;
    let config = HeapConfig {
        zeroed_semispaces: true,
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        max_words: ceiling / 2,
        ..HeapConfig::with_ceiling(ceiling)
    };
    assert_eq!(config.compacting_bound_words(), ceiling / 2, "without C′");
    let (mut heap, class) = heap_of(config);
    assert_eq!(
        heap.shared.spaces[0].committed_words() + heap.shared.spaces[1].committed_words(),
        ceiling,
        "both semispaces committed whole: the ceiling"
    );
    let mut roots = RootSet::new();
    let w = heap.worker();
    let error = loop {
        match heap.alloc(w, &mut roots, AllocRequest::pointers(class, 100)) {
            Ok(o) => roots.push(o),
            Err(error) => break error,
        }
        heap.add_steps(10);
    };
    assert!(matches!(error, AllocError::OutOfMemory { .. }), "{error}");
    let live = roots.len() * 102;
    // Within half the ceiling, past three eighths of it: the compaction holds a live set the
    // copy's floor of twice it would not.
    assert!(
        live > ceiling * 3 / 8 && live <= ceiling / 2,
        "{live} words live, C/2 {}",
        ceiling / 2
    );
    let compactor = &heap.shared.rule.compactor;
    assert!(heap.stats().compactions > 0);
    assert_eq!(
        compactor.side_table_committed(),
        compactor.side_table_bytes(),
        "committed whole"
    );
    assert_eq!(
        compactor.side_table_bytes(),
        side_table_bytes(ceiling / 2) + heap.shared.config.shadow_pool_words() * 8
    );
    let made = compactor.side_tables_made();
    heap.collect_compacting(&mut [&mut roots]);
    assert_eq!(
        heap.shared.rule.compactor.side_table_bytes(),
        0,
        "freed when given back"
    );
    heap.collect_compacting(&mut [&mut roots]);
    assert_eq!(heap.shared.rule.compactor.side_tables_made(), made + 1);
    for (i, &o) in roots.iter().enumerate() {
        assert_eq!(heap.len(o), 100, "survivor {i}");
    }
}

/// m6's ceiling, scaled (ADR-034 C.6; D118's m6 and WS-P10.2 Part C's finding): 2²⁵ words, 256
/// MiB, whose copy chunk is 64 Ki words (512 KiB), as at m6's 1 GiB.
const M6_CEILING: usize = 1 << 25;

/// m6's open labels, scaled: 256, whose copy chunks are half the ceiling, as m6's 1 000 are at 1
/// GiB.
const M6_LABELS: u64 = 256;

/// m6's shape under `compaction` (ADR-034 C.6; slice WS-RC4): a heap under [`M6_CEILING`], a small
/// live set, and [`M6_LABELS`] attempt labels opened and left open, each holding a small object,
/// so that every copy carves a copy chunk for each (ADR-032 A.4) and commits ahead for them
/// (`gc_par`'s `copy_bound`). Deterministic: one worker, one copy thread, no clock.
fn m6_heap(compaction: Compaction) -> (Heap, ClassIndex, RootSet) {
    let (mut heap, class) = heap_of(HeapConfig {
        compaction,
        clock: RuleClock::Off,
        ..HeapConfig::with_ceiling(M6_CEILING)
    });
    let w = heap.worker();
    let mut roots = RootSet::new();
    for i in 0..20_000 {
        alloc(&mut heap, class, &mut roots, 30, i % 4 == 0);
    }
    for i in 0..M6_LABELS {
        heap.begin_attempt(w, AttemptId(100 + i));
        alloc(&mut heap, class, &mut roots, 4, true);
        heap.end_attempt(w, AttemptId(100 + i)).unwrap();
    }
    (heap, class, roots)
}

/// One of m6's rounds: some garbage, then a requested collection (m6's five).
fn m6_round(heap: &mut Heap, class: ClassIndex, roots: &mut RootSet) {
    for _ in 0..2000 {
        alloc(heap, class, roots, 30, false);
    }
    heap.collect(&mut [roots]);
}

/// ADR-034 C.6 (the administrator's decisions D124 and D125; slice WS-RC4): m6's shape, whose
/// charge on the administrator's Windows machine reached twice the ceiling under `never` (both
/// semispaces committed to their reservations by the labels' commit ahead), keeps the charge
/// within the ceiling after every collection under each setting; inside a copy it passes the
/// ceiling by at most the live words it copies, a copy chunk and one commit step (C.6's bound).
/// Under `never` the give-backs fire, as they must for the bound; the survivors are whole.
#[test]
fn m6s_open_labels_keep_the_charge_within_the_ceiling() {
    let step = crate::space::COMMIT_STEP_WORDS;
    let chunk = crate::space::copy_chunk_words_for(M6_CEILING);
    for compaction in [Compaction::Never, Compaction::Auto, Compaction::Always] {
        let (mut heap, class, mut roots) = m6_heap(compaction);
        let mut live = 0;
        for round in 0..6 {
            m6_round(&mut heap, class, &mut roots);
            let st = heap.stats();
            live = live.max(st.last_live_words as usize);
            assert!(
                heap.shared.charge_words() <= M6_CEILING,
                "{compaction:?}, round {round}: {} words committed: {st:?}",
                heap.shared.charge_words()
            );
            assert_eq!(st.last_charge_words as usize, heap.shared.charge_words());
        }
        let st = heap.stats();
        assert!(
            st.peak_charge_words as usize <= M6_CEILING + live + chunk + step,
            "{compaction:?}: the transient past the ceiling: {st:?}"
        );
        if compaction == Compaction::Never {
            assert!(
                st.charge_give_backs > 0 && st.charge_given_back_words > 0,
                "under `never` the charge passed the ceiling and was given back: {st:?}"
            );
            assert!(
                st.peak_charge_words as usize > M6_CEILING,
                "a copy past the room: {st:?}"
            );
        }
        for (i, &o) in roots.iter().enumerate() {
            let len = heap.len(o);
            assert!(len == 30 || len == 4, "{compaction:?}, survivor {i}: {len}");
        }
        for i in 0..M6_LABELS {
            heap.commit_attempt(AttemptId(100 + i), None).unwrap();
        }
    }
}

/// ADR-034 C.6 (D124: "so that a pause below it pays nothing extra"): a heap whose charge stays
/// within its ceiling makes no give-back call for it — allocation-led collections, a few labels,
/// a requested compaction — under each setting, while its charge is read after every pause.
#[test]
fn below_the_ceiling_the_heap_makes_no_give_back_call() {
    for compaction in [Compaction::Never, Compaction::Auto, Compaction::Always] {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 16,
            compaction,
            clock: RuleClock::Off,
            ..HeapConfig::with_ceiling(1 << 24)
        });
        let w = heap.worker();
        let mut roots = RootSet::new();
        for i in 0..6 {
            heap.begin_attempt(w, AttemptId(100 + i));
            alloc(&mut heap, class, &mut roots, 4, true);
            heap.end_attempt(w, AttemptId(100 + i)).unwrap();
        }
        for i in 0..200_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 16 == 0);
        }
        heap.collect_compacting(&mut [&mut roots]);
        heap.collect(&mut [&mut roots]);
        let st = heap.stats();
        assert!(st.collections > 3, "{compaction:?}: {st:?}");
        assert_eq!(
            (st.charge_give_backs, st.charge_given_back_words),
            (0, 0),
            "{compaction:?}: no give-back call: {st:?}"
        );
        assert!(
            st.last_charge_words > 0 && st.peak_charge_words as usize <= 1 << 24,
            "{compaction:?}: the charge read and within the ceiling: {st:?}"
        );
        assert_eq!(
            heap.shared.rule.copy_cap(),
            usize::MAX,
            "{compaction:?}: no cap"
        );
    }
}

/// m6's first two collections under `never`, in a heap made as `limit` says (`None`, or the
/// words past which its first semispace refuses commits, as the system at its commit limit):
/// the second collection's copy finds the charge past the ceiling and commits ahead within the
/// room. Answers the room that copy was capped at, the words its to-space held committed right
/// after its commit ahead, and the words it carved.
fn m6_second_copy(limit: Option<usize>) -> (usize, usize, usize) {
    if let Some(limit) = limit {
        limit_commits_here(Some((HeapConfig::default().base, limit)));
    }
    let (mut heap, class, mut roots) = m6_heap(Compaction::Never);
    limit_commits_here(None);
    m6_round(&mut heap, class, &mut roots);
    assert_eq!(
        heap.shared.rule.copy_cap(),
        usize::MAX,
        "the first copy within the ceiling"
    );
    m6_round(&mut heap, class, &mut roots);
    let cap = heap.shared.rule.copy_cap();
    let ahead = committed_ahead_here().expect("a commit ahead");
    let top = heap.shared.active_space().top();
    for (i, &o) in roots.iter().enumerate() {
        let len = heap.len(o);
        assert!(len == 30 || len == 4, "survivor {i}: {len}");
    }
    (cap, ahead, top)
}

/// ADR-034 C.6 and ADR-024 B.6 as amended (the administrator's decision D125, "Cap it"; slice
/// WS-RC4): where the charge would pass the ceiling, the copy's commit ahead stops at the room
/// left, below the copy's bound, and the copy carves past it, committing on demand: m6's second
/// copy, whose labels' chunks need more than the room.
#[test]
fn a_copys_commit_ahead_stays_within_the_room() {
    let (cap, ahead, top) = m6_second_copy(None);
    assert!(cap < M6_CEILING, "the commit ahead capped: {cap}");
    // The to-space committed ahead up to the room, not to the copy's bound (WS-RC4's review, m2:
    // without the cap it would hold the bound, about the whole reservation here).
    assert!(
        ahead <= cap,
        "committed ahead {ahead} within the room {cap}"
    );
    assert!(
        top > cap,
        "carved past the room, committed on demand: {top} > {cap}"
    );
}

/// The probe of [`a_refused_commit_past_the_room_ends_the_process_inside_the_copy`].
const ROOM_PROBE: &str = "MT_ARM_ROOM_PROBE";

/// ADR-024 B.6 as amended, ADR-034 C.6 (the administrator's decision D125, "Cap it"; slice
/// WS-RC4): the case where the system's refusal now ends the process **inside a copy**, not
/// before anything moves. m6's second copy commits its to-space ahead only within the room the
/// ceiling leaves, which the system grants; past it the copy commits on demand, and there the
/// system refuses — here the to-space refuses every commit past the room itself
/// (`limit_commits_here`, the room read from a run without the limit, the heap being
/// deterministic) —: the copy's carve reports the process out of memory (`Space::carve_for_copy`,
/// `handle_alloc_error`), the copy half done. In a child process. (The copy carves past the room
/// by little — on the administrator's Windows machine 42 words: its tails' budget is the
/// reservation less the from-space's top, the room the ceiling less the from-space's commit, a
/// page above the top after the cut, and the side tables' —, so the limit is the room, not a
/// point between it and the carve.)
#[test]
fn a_refused_commit_past_the_room_ends_the_process_inside_the_copy() {
    if let Ok(limit) = std::env::var(ROOM_PROBE) {
        let limit = limit.parse().unwrap();
        let _ = m6_second_copy(Some(limit));
        panic!("no out-of-memory report past the room at {limit} words");
    }
    let (cap, _, top) = m6_second_copy(None);
    assert!(
        top > cap,
        "room {cap}, carved {top}: the copy passes the room"
    );
    let limit = cap;
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "arm_tests::a_refused_commit_past_the_room_ends_the_process_inside_the_copy",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(ROOM_PROBE, limit.to_string())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{:?}\n{stderr}", output.status);
    assert!(
        stderr.contains("memory allocation of") && !stderr.contains("no out-of-memory report"),
        "the process's out-of-memory report inside the copy\n{stderr}"
    );
    // A carve's report — a copy chunk's bytes at most —, not the commit ahead's, which would ask
    // for the bound less what was committed, millions of words here (WS-RC4's review, m2: without
    // the cap the commit ahead is refused first, before anything moves).
    let bytes: usize = stderr
        .split("memory allocation of ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("the report's bytes");
    let chunk = crate::space::copy_chunk_words_for(M6_CEILING) * 8;
    assert!(
        bytes <= chunk,
        "the carve's report, {bytes} bytes, at most a copy chunk's {chunk}\n{stderr}"
    );
}

/// ADR-034 C.6 (WS-RC4's review, m6): with the work between rounds on (`HeapConfig::pages`, as
/// `manytalk`'s session runs) and collections led by allocations, so that each round carries its
/// request — the touch ahead of the idle semispace planned and clipped where the ladder cuts
/// below it, the side tables touched ahead while the heap compacts (`TouchSide`), the request's
/// carve and its step (`request_end`) — m6's shape keeps the charge within the ceiling after each
/// collection and between them, under `never` and `always`.
#[test]
fn with_the_work_between_rounds_the_charge_stays_within_the_ceiling() {
    for compaction in [Compaction::Never, Compaction::Always] {
        let (mut heap, class) = heap_of(HeapConfig {
            compaction,
            clock: RuleClock::Off,
            pages: true,
            ..HeapConfig::with_ceiling(M6_CEILING)
        });
        let w = heap.worker();
        let mut roots = RootSet::new();
        for i in 0..20_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 4 == 0);
        }
        for i in 0..M6_LABELS {
            heap.begin_attempt(w, AttemptId(100 + i));
            alloc(&mut heap, class, &mut roots, 4, true);
            heap.end_attempt(w, AttemptId(100 + i)).unwrap();
        }
        let start = heap.stats().collections;
        let mut allocated = 0u64;
        while heap.stats().collections < start + 6 {
            alloc(&mut heap, class, &mut roots, 30, false);
            allocated += 1;
            if allocated.is_multiple_of(8192) {
                assert!(
                    heap.shared.charge_words() <= M6_CEILING,
                    "{compaction:?}: between collections, {} words committed: {:?}",
                    heap.shared.charge_words(),
                    heap.stats()
                );
            }
            assert!(allocated < 50_000_000, "{compaction:?}: no collections");
        }
        let st = heap.stats();
        assert!(
            st.last_charge_words as usize <= M6_CEILING,
            "{compaction:?}: {st:?}"
        );
        if compaction == Compaction::Never {
            assert!(st.charge_give_backs > 0, "{compaction:?}: {st:?}");
        }
        for (i, &o) in roots.iter().enumerate() {
            let len = heap.len(o);
            assert!(len == 30 || len == 4, "{compaction:?}, survivor {i}: {len}");
        }
        for i in 0..M6_LABELS {
            heap.commit_attempt(AttemptId(100 + i), None).unwrap();
        }
    }
}
