//! The sliding compaction on Windows' reservation arm (ADR-034 A.9, B.2, C.4, C.5; slice WS-RC3):
//! the side tables' reservation, committed ahead of the mark and decommitted when the heap gives
//! them back; a refusal of that commit, which copies (C.4) and gives the tables' pages and marks
//! back (WS-RC2's review n2); a refusal of the copy's commit ahead, which compacts (B.2's test,
//! F.1's "a refused copy commit compacting"); what stays the process's out-of-memory report; and
//! `--zeroed-semispaces`' side tables, zeroed allocations committed whole (C.4), with its threshold
//! past half its ceiling. Compiled where the arm is: `cfg(all(windows, not(feature =
//! "zeroed-semispaces")))`; run on the administrator's Windows machine.

use mt_core::{Branch, ClassIndex, Format, Oop};

use crate::compact::{
    REGION_WORDS, side_commit_limit_here, side_table_bytes, side_table_commit_limits_here,
};
use crate::space::{SPACE_STRIDE, limit_commits_here};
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
/// share of whole regions up to the one that holds the top (`SideTables::take_up`).
fn committed_for(top: usize) -> usize {
    let regions = (top + 1).div_ceil(REGION_WORDS);
    let blocks = regions * (REGION_WORDS / 64);
    blocks * 8 + blocks * 2 + regions * size_of::<crate::compact::Region>()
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
        side_table_bytes(ceiling),
        "reserved over the semispace's reservation's share"
    );
    assert_eq!(
        compactor.side_table_committed(),
        committed_for(top),
        "committed ahead of the mark: whole regions up to the top's, no more"
    );
    assert_eq!(compactor.side_table_marks().0, top + 1, "the share in use");
    // B.4: a requested compaction gives the tables back after it, decommitted, kept.
    let given_before = heap.shared.pages_counts().2;
    heap.collect_compacting(&mut [&mut roots]);
    let compactor = &heap.shared.rule.compactor;
    assert_eq!(compactor.side_tables_made(), 1, "kept");
    assert_eq!(compactor.side_table_bytes(), side_table_bytes(ceiling));
    assert_eq!(
        compactor.side_table_committed(),
        0,
        "every page decommitted"
    );
    let (used, given, bytes) = compactor.side_table_marks();
    assert_eq!(used, 0);
    assert!(given > 0 && bytes >= committed_for(1), "{given} {bytes}");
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
    assert_eq!(compactor.side_table_committed(), committed_for(top));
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
    side_table_commit_limits_here([None, None, Some(1)]);
    heap.collect(&mut [&mut roots]);
    side_table_commit_limits_here([None; 3]);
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
/// next compaction makes them again. Under `auto` and a ceiling a live set past half the ceiling
/// runs, the threshold up to C′ (C.4: about 1.96 GiB of the switch's 2 GiB ceiling, here of 32
/// MiB), and the request past it is out of memory.
#[test]
fn under_zeroed_semispaces_the_side_tables_are_allocations_and_the_threshold_reaches_c_prime() {
    let ceiling = 1 << 22;
    let (mut heap, class) = heap_of(HeapConfig {
        zeroed_semispaces: true,
        initial_words: 1 << 14,
        clock: RuleClock::Steps,
        ..HeapConfig::with_ceiling(ceiling)
    });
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
    let c_prime = crate::compact::compacting_bound_words(ceiling);
    // At C′, and the tails of the copy that placed the bound, if a copy did (WS-RC2's notes).
    let tails = 2 * crate::space::copy_chunk_words_for(ceiling);
    assert!(
        live > ceiling / 2 && live <= c_prime + tails,
        "{live} words live, C/2 {}, C′ {c_prime}",
        ceiling / 2
    );
    let compactor = &heap.shared.rule.compactor;
    assert!(heap.stats().compactions > 0);
    assert_eq!(
        compactor.side_table_committed(),
        compactor.side_table_bytes(),
        "committed whole"
    );
    assert_eq!(compactor.side_table_bytes(), side_table_bytes(ceiling));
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
