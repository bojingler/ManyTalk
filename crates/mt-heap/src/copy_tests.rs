//! The collector's copy against its oracle (ADR-032 A.2, C.3, G.4; slice WS-R1P.1): the same heap
//! built twice from one seed, collected once by the serial `Copier` (`HeapConfig::copy_threads` 0,
//! compiled for the tests) and once by the parallel copy at 1, 4, 8 and 15 threads — or the counts
//! the test knob `MT_COPY_COUNTS` lists (slice WS-R1P.2) —, its copy threads created with the
//! heap; every collection copies the same objects and words, keeps the graph up to isomorphism,
//! every ID, clears the same weak referents, ephemerons and references into a discarded chunk, and
//! places the next collection at the same word. A workload that collects when its space fills
//! falls at the same allocations at every count (C.3), and the stopped workers take the seats the
//! copy offers (B.1). Since slice WS-R1P.2 on every platform, Windows' reservation arm included,
//! where each copying thread keeps its own view of the to-space (F item 4).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_core::{AttemptId, Branch, ClassIndex, Format, Oop, Tag, WorkerId};

use crate::{AllocRequest, ClassRecord, GcStats, Heap, HeapConfig, RootSet};

/// The test knob that sets the thread counts (test code's own variable; the library reads none,
/// ADR-032 A.6): a comma-separated list, such as G.4's `1,4,8,15,63,127` on the owner's machines.
const COUNTS_KNOB: &str = "MT_COPY_COUNTS";

/// The thread counts the tests copy at: G.4's for the release machine, 1, 4, 8 and 15, or the
/// counts [`COUNTS_KNOB`] lists (slice WS-R1P.2: 63 and 127 on the owner's machines, G.4).
pub(crate) fn counts() -> Vec<u32> {
    let Ok(list) = std::env::var(COUNTS_KNOB) else {
        return vec![1, 4, 8, 15];
    };
    let counts: Vec<u32> = list
        .split(',')
        .map(|n| match n.trim().parse() {
            Ok(n) if (1..=crate::MAX_COPY_THREADS).contains(&n) => n,
            _ => panic!("{COUNTS_KNOB}: {n:?} is not a thread count from 1 to 4096"),
        })
        .collect();
    assert!(!counts.is_empty(), "{COUNTS_KNOB} lists no count");
    counts
}

/// The oracle's setting: the serial copy for every copy of the heap.
pub(crate) const ORACLE: u32 = 0;

pub(crate) fn config(threads: u32) -> HeapConfig {
    HeapConfig {
        initial_words: 64 << 20,
        max_words: 256 << 20,
        copy_threads: threads,
        copy_threads_at_live_words: 0,
        ..HeapConfig::default()
    }
}

/// A small deterministic generator.
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

pub(crate) struct Classes {
    pub(crate) pointers: ClassIndex,
    pub(crate) bytes: ClassIndex,
    pub(crate) words: ClassIndex,
    pub(crate) weak: ClassIndex,
    pub(crate) ephemeron: ClassIndex,
}

pub(crate) fn classes(heap: &Heap) -> Classes {
    let define = |format, branch| {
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
            .unwrap()
    };
    Classes {
        pointers: define(Format::Pointers, Branch::Identity),
        bytes: define(Format::Bytes, Branch::Identity),
        words: define(Format::Words, Branch::Identity),
        weak: define(Format::Weak, Branch::Identity),
        ephemeron: define(Format::Ephemeron, Branch::Identity),
    }
}

/// The attempt whose chunks keep their label through the collections (closed, neither committed
/// nor discarded), and the one discarded before the first collection.
pub(crate) const KEPT: AttemptId = AttemptId(7);
pub(crate) const DISCARDED: AttemptId = AttemptId(9);

/// A wide heap: sharing (many references to a few objects, so that claims contend), cycles, wide
/// objects (past a scan piece, past a thread's chunk at 15 threads, past the serial copy chunk),
/// byte, word and overflow-length objects, weak objects of the runtime's tag (allocation-weak),
/// of a private region's (application-weak) and of region 0's (strong), ephemerons whose keys are
/// reached, reached only through ephemerons' value parts, or not at all, values among the weak
/// referents, IDs, objects of an attempt label kept through the collections and of one discarded
/// (references into it cleared), and garbage. Answers the heap, its roots and the IDs asked for,
/// by the object's position in the first root.
pub(crate) fn build(
    threads: u32,
    objects: usize,
) -> (Heap, RootSet, Vec<(usize, mt_core::ObjectId)>) {
    let mut heap = Heap::new(config(threads));
    let (roots, ids) = build_into(&mut heap, objects);
    (heap, roots, ids)
}

/// [`build`] on a fresh `heap` of any configuration.
pub(crate) fn build_into(
    heap: &mut Heap,
    objects: usize,
) -> (RootSet, Vec<(usize, mt_core::ObjectId)>) {
    let c = classes(heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut all: Vec<Oop> = Vec::with_capacity(objects);
    let alloc = |heap: &mut Heap, roots: &mut RootSet, request: AllocRequest| {
        let o = heap.alloc(w, roots, request).unwrap();
        roots.push(o);
        o
    };
    for k in 0..objects {
        // A stretch of the objects belongs to the kept label, another to the discarded one.
        if k == objects / 3 {
            heap.begin_attempt(w, KEPT);
        }
        if k == objects / 2 {
            heap.end_attempt(w, KEPT).unwrap();
            heap.begin_attempt(w, DISCARDED);
        }
        if k == objects / 2 + objects / 20 {
            heap.end_attempt(w, DISCARDED).unwrap();
        }
        let request = match rng.next(20) {
            0..=10 => AllocRequest::pointers(c.pointers, 1 + rng.next(24) as usize),
            11 => AllocRequest::bytes(c.bytes, rng.next(300) as usize),
            12 => AllocRequest::words(c.words, rng.next(40) as usize),
            13 => AllocRequest::new(c.weak, Format::Weak, 1 + rng.next(6) as usize)
                .with_tag(Tag([0, 5, 2][rng.next(3) as usize])),
            14 => AllocRequest::new(c.ephemeron, Format::Ephemeron, 1 + rng.next(3) as usize)
                .with_tag(Tag(5)),
            15 => AllocRequest::pointers(c.pointers, 2).in_branch(Branch::Value),
            _ => AllocRequest::pointers(
                c.pointers,
                match k {
                    _ if k % 4999 == 0 => 70_000,
                    _ if k % 997 == 0 => 9000,
                    _ if k % 101 == 0 => 600,
                    _ => 3,
                },
            ),
        };
        all.push(alloc(heap, &mut roots, request));
    }
    // No allocation from here on: the oops stay where they are.
    for &o in &all {
        match heap.format(o) {
            Format::Bytes => {
                for i in 0..heap.len(o) {
                    heap.set_byte(o, i, rng.next(256) as u8);
                }
            }
            Format::Words => {
                for i in 0..heap.len(o) {
                    heap.set_word(o, i, rng.next(u64::MAX));
                }
            }
            Format::Pointers | Format::Weak | Format::Ephemeron => {
                for i in 0..heap.len(o) {
                    let v = match rng.next(8) {
                        0 => Oop::small_integer(rng.next(1000) as i64).unwrap(),
                        1 => heap.nil(),
                        2 => all[rng.next(64) as usize],
                        _ => all[rng.next(all.len() as u64) as usize],
                    };
                    heap.set_slot(o, i, v);
                }
            }
            _ => {}
        }
    }
    heap.discard_attempt(DISCARDED).unwrap();
    // The root: an array of every tenth object; the rest reachable or garbage.
    let root = heap
        .alloc(
            w,
            &mut roots,
            AllocRequest::pointers(c.pointers, objects / 10),
        )
        .unwrap();
    for i in 0..objects / 10 {
        heap.set_slot(root, i, all[i * 10]);
    }
    roots.clear();
    roots.push(root);
    let mut ids = Vec::new();
    let discarded = objects / 2..objects / 2 + objects / 20;
    for i in (0..objects / 10).step_by(37) {
        let o = heap.slot(root, i);
        if o.is_reference() && heap.branch(o) == Branch::Identity && !discarded.contains(&(i * 10))
        {
            ids.push((i, heap.object_id(w, o).unwrap()));
        }
    }
    (roots, ids)
}

/// The reachable graph up to isomorphism: the objects numbered by their first visit in a
/// depth-first walk from the roots, each as its format, class, branch, length, H1 (hash and tag),
/// contents and its slots' targets by number.
pub(crate) fn fingerprint(heap: &Heap, roots: &RootSet) -> Vec<u64> {
    let mut number: HashMap<u64, u64> = HashMap::new();
    let mut order = Vec::new();
    let mut stack: Vec<Oop> = roots.iter().rev().copied().collect();
    let holds_oops = |f| matches!(f, Format::Pointers | Format::Weak | Format::Ephemeron);
    while let Some(o) = stack.pop() {
        if !o.is_reference() || number.contains_key(&o.raw()) {
            continue;
        }
        number.insert(o.raw(), order.len() as u64);
        order.push(o);
        if holds_oops(heap.format(o)) {
            stack.extend((0..heap.len(o)).rev().map(|i| heap.slot(o, i)));
        }
    }
    let mut out = Vec::new();
    for &o in &order {
        let format = heap.format(o);
        out.extend([
            format as u64,
            u64::from(heap.class_index(o).get()),
            heap.branch(o) as u64,
            heap.len(o) as u64,
            heap.header1(o).raw(),
            u64::from(heap.has_id(o)),
        ]);
        match format {
            f if holds_oops(f) => {
                for i in 0..heap.len(o) {
                    let v = heap.slot(o, i);
                    out.push(if v.is_reference() {
                        u64::MAX - number[&v.raw()]
                    } else {
                        v.raw()
                    });
                }
            }
            Format::Bytes => out.extend(heap.bytes(o).iter().map(|&b| u64::from(b))),
            Format::Words => out.extend((0..heap.len(o)).map(|i| heap.word(o, i))),
            _ => {}
        }
    }
    out
}

/// What one collection did, as the statistics count it, and where it placed the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Collection {
    pub(crate) objects: u64,
    pub(crate) words: u64,
    pub(crate) weak_cleared: u64,
    pub(crate) weak_strong: u64,
    pub(crate) weak_values: u64,
    pub(crate) ephemerons_cleared: u64,
    pub(crate) discarded_cleared: u64,
    pub(crate) live: u64,
    pub(crate) capacity: usize,
}

pub(crate) fn delta(before: &GcStats, after: &GcStats, capacity: usize) -> Collection {
    Collection {
        objects: after.objects_copied - before.objects_copied,
        words: after.words_copied - before.words_copied,
        weak_cleared: after.weak_refs_cleared - before.weak_refs_cleared,
        weak_strong: after.weak_held_strongly - before.weak_held_strongly,
        weak_values: after.weak_values_kept - before.weak_values_kept,
        ephemerons_cleared: after.ephemerons_cleared - before.ephemerons_cleared,
        discarded_cleared: after.discarded_refs_cleared - before.discarded_refs_cleared,
        live: after.last_live_words,
        capacity,
    }
}

/// The chunk table is a partition of the active space's carved words, sorted by start.
pub(crate) fn assert_partition(heap: &Heap, what: &str) {
    let chunks = heap.chunks();
    assert_eq!(chunks.first().map(|c| c.start), Some(0), "{what}");
    assert!(
        chunks.windows(2).all(|w| w[0].end == w[1].start),
        "{what}: a sorted partition"
    );
    assert_eq!(
        chunks.last().map(|c| c.end),
        Some(heap.used_words()),
        "{what}: up to the top"
    );
    assert!(chunks.iter().all(|c| c.start <= c.top && c.top <= c.end));
}

/// Every chunk's words below its top are whole objects back to back (ADR-032 A.4: a label's chunk
/// shared by the threads, placed in blocks since slice WS-R1P.10, leaves no hole).
pub(crate) fn assert_walkable(heap: &Heap, what: &str) {
    let space = heap.shared.active_space();
    for c in heap.chunks() {
        let mut i = c.start;
        while i < c.top {
            let shape = space
                .shape_at(i)
                .unwrap_or_else(|| panic!("{what}: no object at word {i} of {c:?}"));
            i += shape.total_words();
        }
        assert_eq!(i, c.top, "{what}: the objects of {c:?} end at its top");
    }
}

/// Two collections of one heap, the second copying a heap the first laid out: what each did, the
/// graph after each, and the kept label's ranges after each.
fn collect_twice(threads: u32) -> (Vec<Collection>, Vec<Vec<u64>>, Vec<usize>) {
    let (mut heap, mut roots, ids) = build(threads, 40_000);
    let (mut done, mut graphs, mut ranges) = (Vec::new(), Vec::new(), Vec::new());
    for round in 1..=2 {
        let before = heap.stats();
        heap.collect(&mut [&mut roots]);
        let after = heap.stats();
        done.push(delta(&before, &after, heap.capacity_words()));
        graphs.push(fingerprint(&heap, &roots));
        let what = format!("{threads} threads, round {round}");
        assert_partition(&heap, &what);
        assert_walkable(&heap, &what);
        let root = roots[0];
        let w = heap.worker();
        for &(i, id) in &ids {
            assert_eq!(heap.object_id(w, heap.slot(root, i)).unwrap(), id, "{what}");
        }
        assert_eq!(heap.id_count(), ids.len(), "{what}");
        let mut out = Vec::new();
        heap.attempt_chunk_ranges(KEPT, &mut out);
        ranges.push(out.len());
        if threads != ORACLE {
            assert!(after.last_copy_threads <= threads, "{what}");
        }
    }
    (done, graphs, ranges)
}

/// ADR-032 A.2, G.4: the parallel copy at 1, 4, 8 and 15 threads against the serial copy, the
/// oracle, on the same heap: the same objects and words copied, the same weak referents, values,
/// ephemerons and references into a discarded chunk cleared or kept, the graph equal up to
/// isomorphism with every ID, the next collection placed at the same logical threshold, and the
/// kept label's chunks as few as the oracle's (A.4: a label's chunk shared by the threads).
#[test]
fn the_parallel_copy_copies_what_the_oracle_copies_at_every_thread_count() {
    let (oracle, graphs, ranges) = collect_twice(ORACLE);
    assert!(
        oracle[0].discarded_cleared > 0,
        "the discarded label matters"
    );
    assert!(oracle[0].weak_cleared > 0, "weak referents are cleared");
    assert!(oracle[0].weak_strong > 0, "region 0's weak objects hold");
    assert!(oracle[0].ephemerons_cleared > 0, "ephemerons are cleared");
    assert_eq!(graphs[0], graphs[1], "the oracle's copy is stable");
    assert!(ranges[0] > 0, "the kept label has chunks");
    for threads in counts() {
        let (done, par_graphs, par_ranges) = collect_twice(threads);
        assert_eq!(done, oracle, "{threads} threads: what the collections did");
        assert!(
            par_graphs == graphs,
            "{threads} threads: the graph differs from the oracle's"
        );
        for (round, (&par, &serial)) in par_ranges.iter().zip(&ranges).enumerate() {
            assert!(
                par <= serial + 1,
                "{threads} threads, round {}: the kept label has {par} ranges, the oracle {serial}",
                round + 1
            );
        }
    }
}

/// One label's large graph (ADR-032 A.4, G.2's `shapes` row in small; slice WS-R1P.10): pages of
/// objects of varied size inside the kept label — pointer objects, bytes, words, weak objects,
/// objects past a scan piece and one past the label's chunk —, a share of each page's slots
/// referencing other pages' objects (so that claims contend and a batch's slot waits for another
/// thread's claim), labelled objects referencing committed ones and committed ones referencing
/// labelled ones, IDs on a share of them. Answers the heap's roots and the IDs asked for, by the
/// object's position in the first root.
fn build_label_graph(heap: &mut Heap) -> (RootSet, Vec<(usize, mt_core::ObjectId)>) {
    const PAGES: usize = 96;
    const PER_PAGE: usize = 500;
    let c = classes(heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let mut alloc = |heap: &mut Heap, request: AllocRequest| {
        let o = heap.alloc(w, &mut roots, request).unwrap();
        roots.push(o);
        o
    };
    let committed: Vec<Oop> = (0..2000)
        .map(|_| alloc(heap, AllocRequest::pointers(c.pointers, 4)))
        .collect();
    heap.begin_attempt(w, KEPT);
    let mut pages = Vec::with_capacity(PAGES);
    let mut leaves = Vec::with_capacity(PAGES * PER_PAGE);
    for p in 0..PAGES {
        pages.push(alloc(heap, AllocRequest::pointers(c.pointers, PER_PAGE)));
        for j in 0..PER_PAGE {
            let request = match (p * PER_PAGE + j, rng.next(16)) {
                (7_777, _) => AllocRequest::pointers(c.pointers, 70_000),
                (_, 0) => AllocRequest::bytes(c.bytes, rng.next(300) as usize),
                (_, 1) => AllocRequest::words(c.words, rng.next(40) as usize),
                (_, 2) => AllocRequest::new(c.weak, Format::Weak, 3)
                    .with_tag(Tag([0, 5, 2][rng.next(3) as usize])),
                (k, 3) if k % 7 == 0 => AllocRequest::pointers(c.pointers, 600),
                _ => AllocRequest::pointers(c.pointers, 1 + rng.next(24) as usize),
            };
            leaves.push(alloc(heap, request));
        }
    }
    let top = alloc(heap, AllocRequest::pointers(c.pointers, PAGES));
    heap.end_attempt(w, KEPT).unwrap();
    let holder = alloc(
        heap,
        AllocRequest::pointers(c.pointers, 2 + committed.len()),
    );
    // No allocation from here on: the oops stay where they are.
    let any_leaf = |rng: &mut Rng| leaves[rng.next(leaves.len() as u64) as usize];
    for (p, &page) in pages.iter().enumerate() {
        heap.set_slot(top, p, page);
        for j in 0..PER_PAGE {
            let v = match rng.next(16) {
                0 | 1 => any_leaf(&mut rng),
                2 => committed[rng.next(committed.len() as u64) as usize],
                _ => leaves[p * PER_PAGE + j],
            };
            heap.set_slot(page, j, v);
        }
    }
    for &o in &leaves {
        match heap.format(o) {
            Format::Bytes => {
                for i in 0..heap.len(o) {
                    heap.set_byte(o, i, rng.next(256) as u8);
                }
            }
            Format::Words => {
                for i in 0..heap.len(o) {
                    heap.set_word(o, i, rng.next(u64::MAX));
                }
            }
            Format::Pointers | Format::Weak => {
                for i in 0..heap.len(o) {
                    let v = match rng.next(8) {
                        0 => Oop::small_integer(rng.next(1000) as i64).unwrap(),
                        1 => heap.nil(),
                        2 => committed[rng.next(committed.len() as u64) as usize],
                        3 | 4 => any_leaf(&mut rng),
                        _ => heap.slot(o, i),
                    };
                    heap.set_slot(o, i, v);
                }
            }
            _ => {}
        }
    }
    for (k, &o) in committed.iter().enumerate() {
        heap.set_slot(holder, 2 + k, o);
        if k % 3 == 0 {
            heap.set_slot(o, 0, any_leaf(&mut rng));
        }
    }
    heap.set_slot(holder, 0, top);
    heap.set_slot(holder, 1, leaves[7_777]);
    let mut ids = Vec::new();
    for k in (0..committed.len()).step_by(41) {
        let o = heap.slot(committed[k], 0);
        if o.is_reference() && heap.branch(o) == Branch::Identity {
            ids.push((2 + k, heap.object_id(w, committed[k]).unwrap()));
            heap.object_id(w, o).unwrap();
        }
    }
    roots.clear();
    roots.push(holder);
    (roots, ids)
}

/// ADR-032 A.4 as amended by slice WS-R1P.10 (batch claims), G.4: one label's large graph
/// ([`build_label_graph`]) collected twice by the oracle and by the parallel copy at every count
/// copies the same objects and words, keeps the graph up to isomorphism with every ID, leaves every
/// chunk whole objects below its top, and gives the label at most one range more than the
/// oracle's.
#[test]
fn a_labels_large_graph_is_copied_in_batches_as_the_oracle_copies_it() {
    let run = |threads: u32| {
        let mut heap = Heap::new(config(threads));
        let (mut roots, ids) = build_label_graph(&mut heap);
        let (mut done, mut graphs, mut ranges) = (Vec::new(), Vec::new(), Vec::new());
        for round in 1..=2 {
            let before = heap.stats();
            heap.collect(&mut [&mut roots]);
            let after = heap.stats();
            done.push(delta(&before, &after, heap.capacity_words()));
            graphs.push(fingerprint(&heap, &roots));
            let what = format!("{threads} threads, round {round}");
            assert_partition(&heap, &what);
            assert_walkable(&heap, &what);
            let w = heap.worker();
            for &(i, id) in &ids {
                assert_eq!(
                    heap.object_id(w, heap.slot(roots[0], i)).unwrap(),
                    id,
                    "{what}"
                );
            }
            let mut out = Vec::new();
            heap.attempt_chunk_ranges(KEPT, &mut out);
            ranges.push(out.len());
        }
        (done, graphs, ranges)
    };
    let (oracle, graphs, ranges) = run(ORACLE);
    assert!(ranges[0] > 4, "the label holds several chunks: {ranges:?}");
    assert_eq!(graphs[0], graphs[1], "the oracle's copy is stable");
    for threads in counts() {
        let (done, par_graphs, par_ranges) = run(threads);
        assert_eq!(done, oracle, "{threads} threads: what the collections did");
        assert!(
            par_graphs == graphs,
            "{threads} threads: the graph differs from the oracle's"
        );
        for (round, (&par, &serial)) in par_ranges.iter().zip(&ranges).enumerate() {
            assert!(
                par <= serial + 1,
                "{threads} threads, round {}: the label has {par} ranges, the oracle {serial}",
                round + 1
            );
        }
    }
}

/// A workload that collects when its space fills (C.3): a rolling live set in one root array,
/// objects of varied size, weak objects and an attempt label part of the time; answers, per
/// collection, the allocation it fell at and what it did.
fn workload(threads: u32) -> Vec<(usize, Collection)> {
    workload_under(
        HeapConfig {
            initial_words: 1 << 15,
            max_words: 1 << 26,
            ..HeapConfig::default()
        },
        threads,
        0,
    )
}

/// [`workload`] on a heap made as `base` says, copied by `threads` threads, `steps` interpreter
/// steps added to the rule's clock before each allocation (ADR-032 E.7: what the reference
/// executor adds at its quanta's ends).
pub(crate) fn workload_under(
    base: HeapConfig,
    threads: u32,
    steps: u64,
) -> Vec<(usize, Collection)> {
    let mut heap = Heap::new(HeapConfig {
        copy_threads: threads,
        copy_threads_at_live_words: 0,
        ..base
    });
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let live = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 512))
        .unwrap();
    roots.push(live);
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut out = Vec::new();
    let mut before = heap.stats();
    for k in 0..120_000usize {
        if k % 20_000 == 5000 {
            heap.begin_attempt(w, AttemptId(100 + k as u64));
        }
        if k % 20_000 == 9000 {
            heap.end_attempt(w, AttemptId(100 + (k - 4000) as u64))
                .unwrap();
        }
        heap.add_steps(steps);
        let request = match rng.next(10) {
            0 => AllocRequest::new(c.weak, Format::Weak, 2).with_tag(Tag(0)),
            1 => AllocRequest::bytes(c.bytes, rng.next(2000) as usize),
            _ => AllocRequest::pointers(c.pointers, 1 + rng.next(12) as usize),
        };
        let o = heap.alloc(w, &mut roots, request).unwrap();
        let after = heap.stats();
        if after.collections != before.collections {
            out.push((k, delta(&before, &after, heap.capacity_words())));
            before = after;
        }
        if matches!(heap.format(o), Format::Weak | Format::Pointers) {
            heap.set_slot(o, 0, heap.slot(roots[0], rng.next(512) as usize));
        }
        if rng.next(4) == 0 {
            heap.set_slot(roots[0], rng.next(512) as usize, o);
        }
    }
    out
}

/// ADR-032 C.3: collections fall at the same allocation at every thread count — the threshold, the
/// TLAB size and the diagnostics read the copy's exact counts, not the to-space's top with the
/// chunks' tails — and do the same at each, as under the oracle.
#[test]
fn collections_fall_at_the_same_allocations_at_every_thread_count() {
    let oracle = workload(ORACLE);
    assert!(oracle.len() >= 8, "the workload collects: {}", oracle.len());
    for threads in counts() {
        assert_eq!(workload(threads), oracle, "{threads} threads");
    }
}

/// ADR-032 C.3, E.7, E.8 (slice WS-R1P.3; G.4's determinism under the rule and under
/// `--heap-fixed`): under the heap rule on counts — steps for time, κ for the pause — and under a
/// fixed heap counted from the copy's top, collections fall at the same allocations at every
/// thread count and under the oracle, and do the same at each; the rule's budget there passes the
/// floor (an allocation-heavy loop on a small live heap, E.6), so B* itself is compared.
#[test]
fn collections_fall_at_the_same_allocations_under_the_rule_and_the_fixed_heap() {
    let rule = HeapConfig {
        clock: crate::RuleClock::Steps,
        initial_words: 1 << 13,
        ..HeapConfig::with_ceiling(1 << 22)
    };
    let fixed = HeapConfig::fixed(1 << 17);
    for (what, base, steps) in [("the rule", rule, 30), ("the fixed heap", fixed, 0)] {
        let oracle = workload_under(base, ORACLE, steps);
        assert!(oracle.len() >= 8, "{what} collects: {}", oracle.len());
        if what == "the rule" {
            // E.2: B* passes the floor (twice the live words) on this allocation-heavy loop.
            let (_, last) = oracle.last().unwrap();
            assert!(
                last.capacity as u64 > 3 * last.live,
                "{what}: {} against {} live",
                last.capacity,
                last.live
            );
        }
        for threads in counts() {
            assert_eq!(
                workload_under(base, threads, steps),
                oracle,
                "{what}, {threads} threads"
            );
        }
    }
}

/// A stopped worker's loop: reaches a safepoint whenever one is asked, until `done`.
fn parks(mut heap: Heap, done: Arc<AtomicBool>) -> Heap {
    let mut roots = RootSet::new();
    while !done.load(Ordering::Acquire) {
        if heap.attention() != 0 {
            heap.safepoint(&mut [&mut roots]);
        }
        std::hint::spin_loop();
    }
    heap
}

/// An idle worker's loop: a managed wait of up to 50 ms at a time, its thread registered after
/// the handle moved to it (A.1), a safepoint between two waits.
fn idles(mut heap: Heap, done: Arc<AtomicBool>) -> Heap {
    heap.register_idle_thread();
    let mut roots = RootSet::new();
    while !done.load(Ordering::Acquire) {
        heap.safepoint(&mut [&mut roots]);
        heap.idle(&mut [&mut roots], || {
            std::thread::park_timeout(std::time::Duration::from_millis(50));
        });
    }
    heap
}

/// ADR-032 B.1: the stopped workers take the copy's seats — a parked one from its safepoint's
/// spin, a held idle one from its managed wait, whose thread the leader unparks — with no copy
/// thread created; the graph is the same after every collection.
#[test]
fn the_stopped_workers_take_the_copys_seats() {
    // The graph after a first collection, which clears what nothing reaches; later ones keep it.
    let reference = {
        let (mut heap, mut roots, _) = build(1, 20_000);
        heap.collect(&mut [&mut roots]);
        fingerprint(&heap, &roots)
    };
    let mut heap = Heap::new(HeapConfig {
        workers: 3,
        copy_threads_at_live_words: usize::MAX,
        ..config(3)
    });
    let (mut roots, _) = build_into(&mut heap, 20_000);
    let shared = Arc::clone(heap.shared());
    let done = Arc::new(AtomicBool::new(false));
    let parked = {
        let (worker, done) = (shared.attach(WorkerId(1)), Arc::clone(&done));
        std::thread::spawn(move || parks(worker, done))
    };
    let idle = {
        let (worker, done) = (shared.attach(WorkerId(2)), Arc::clone(&done));
        std::thread::spawn(move || idles(worker, done))
    };
    let mut most = 0;
    for _ in 0..12 {
        heap.collect(&mut [&mut roots]);
        most = most.max(heap.stats().last_copy_threads);
        assert!(fingerprint(&heap, &roots) == reference, "the graph differs");
    }
    done.store(true, Ordering::Release);
    drop(parked.join().unwrap());
    drop(idle.join().unwrap());
    assert_eq!(heap.copy_threads_created(), 0, "no copy thread");
    assert!(most >= 2, "a stopped worker joined the copy: {most}");
    // Slice WS-PF7: a stopped worker that slept was woken by the release or a seat offer.
    assert_eq!(shared.stop_sleeps().timeout_wakes, 0, "no wake was lost");
}

/// A worker's loop for the sleep tests (slice WS-PF7): managed waits of a millisecond, its thread
/// registered, a safepoint between two waits, so that a stop finds it held or parked and its wait
/// outlasts its spins and yields.
fn idles_briefly(mut heap: Heap, done: Arc<AtomicBool>) -> Heap {
    heap.register_idle_thread();
    let mut roots = RootSet::new();
    while !done.load(Ordering::Acquire) {
        heap.safepoint(&mut [&mut roots]);
        heap.idle(&mut [&mut roots], || {
            std::thread::sleep(std::time::Duration::from_millis(1));
        });
    }
    heap
}

/// Four world stops, each held until both stopped workers slept in it — one parked at its
/// safepoint (its handle moved to its thread unregistered, so its sleep registers it), one held or
/// parked by turns —, with the release's wakes left out when `skip` (the seeded lost wake).
/// Answers the heap's sleeps and timeout wakes, and whether every stop saw both sleep.
fn sleep_through_stops(skip: bool) -> (crate::StopSleeps, bool) {
    let mut heap = Heap::new(HeapConfig {
        workers: 3,
        copy_threads_at_live_words: usize::MAX,
        ..config(3)
    });
    let (mut roots, _) = build_into(&mut heap, 2_000);
    let shared = Arc::clone(heap.shared());
    shared.handshake.skip_wakes.store(skip, Ordering::Relaxed);
    let done = Arc::new(AtomicBool::new(false));
    let parked = {
        let (worker, done) = (shared.attach(WorkerId(1)), Arc::clone(&done));
        std::thread::spawn(move || parks(worker, done))
    };
    let idle = {
        let (worker, done) = (shared.attach(WorkerId(2)), Arc::clone(&done));
        std::thread::spawn(move || idles_briefly(worker, done))
    };
    let slots = shared.slots();
    let mut every = true;
    for _ in 0..4 {
        let before: Vec<u64> = slots[1..3].iter().map(|s| s.sleep_counts().0).collect();
        let stop = heap.stop_world(&mut [&mut roots]);
        // No assertion while the others are stopped: a panic there aborts the process (WS-K88).
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let slept = loop {
            let both = slots[1..3]
                .iter()
                .zip(&before)
                .all(|(s, b)| s.sleep_counts().0 > *b);
            if both || std::time::Instant::now() > deadline {
                break both;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        every &= slept;
        drop(stop);
    }
    done.store(true, Ordering::Release);
    drop(parked.join().unwrap());
    drop(idle.join().unwrap());
    (shared.stop_sleeps(), every)
}

/// Slice WS-PF7 (ADR-011 A.2, ADR-032 B.1 as amended): the stopped workers sleep through a long
/// stop, and its release wakes every one of them — the backstop's timeout ends none. Worker 1's
/// handle moved to its thread unregistered, so a sleep that did not register its thread would get
/// the release's unpark sent to the attaching thread, a lost wake its waker counts (RV-PF7).
#[test]
fn the_release_wakes_every_stopped_worker_that_sleeps() {
    let (sleeps, every) = sleep_through_stops(false);
    assert!(
        every,
        "both stopped workers slept in every stop: {sleeps:?}"
    );
    assert!(sleeps.sleeps >= 8, "{sleeps:?}");
    assert_eq!(sleeps.timeout_wakes, 0, "a wake was lost: {sleeps:?}");
}

/// Slice WS-PF7, the seeded lost wake: a release that wakes nobody leaves its sleepers to the
/// backstop's timeout, and each such wake is counted.
#[test]
fn a_lost_wake_is_counted_by_the_backstop() {
    let (sleeps, every) = sleep_through_stops(true);
    assert!(
        every,
        "both stopped workers slept in every stop: {sleeps:?}"
    );
    assert!(sleeps.timeout_wakes >= 4, "{sleeps:?}");
}

/// A job that counts the helpers that took part in it (slice WS-PF7's offer test).
struct Seats(std::sync::atomic::AtomicUsize);

impl crate::gc_par::Helpable for Seats {
    fn participate(&self) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
}

/// Slice WS-PF7 (ADR-032 B.1 as amended; RV-PF7): a seat offered while a parked worker sleeps
/// wakes it, and it takes the seat before the release. The sleeper's backstop is an hour, so only
/// the offer's wake (`WorkerSlot::wake_for_seats`) can end its sleep before the stop ends; a lost
/// offer wake, which `timeout_wakes` does not count, fails here.
#[test]
fn a_seat_offer_wakes_a_parked_worker_that_sleeps() {
    let mut heap = Heap::new(HeapConfig {
        workers: 2,
        copy_threads_at_live_words: usize::MAX,
        ..config(2)
    });
    let mut roots = RootSet::new();
    let shared = Arc::clone(heap.shared());
    let slot = Arc::clone(&shared.slots()[1]);
    slot.backstop_ms.store(3_600_000, Ordering::Relaxed);
    let done = Arc::new(AtomicBool::new(false));
    let parked = {
        let (worker, done) = (shared.attach(WorkerId(1)), Arc::clone(&done));
        std::thread::spawn(move || parks(worker, done))
    };
    let wait_for = |what: &dyn Fn() -> bool, secs: u64| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        loop {
            if what() {
                break true;
            }
            if std::time::Instant::now() > deadline {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    let before = slot.sleep_counts().0;
    let stop = heap.stop_world(&mut [&mut roots]);
    // No assertion while the worker is stopped: a panic there aborts the process (WS-K88).
    let slept = wait_for(&|| slot.sleep_counts().0 > before, 20);
    let job = Seats(std::sync::atomic::AtomicUsize::new(0));
    let job_slot = shared.copiers.slot();
    // SAFETY: `job` lives on this frame until the `retract` below, which waits until no helper is
    // inside it.
    let published = unsafe { job_slot.publish(&job, 1) };
    if published {
        slot.wake_for_seats();
    }
    let joined = wait_for(&|| job.0.load(Ordering::SeqCst) > 0, 5);
    if published {
        job_slot.retract();
    }
    drop(stop);
    done.store(true, Ordering::Release);
    drop(parked.join().unwrap());
    assert!(
        slept && published,
        "the parked worker slept ({slept}), the job was published"
    );
    assert!(
        joined,
        "the sleeping parked worker took the seat offered before the release"
    );
}

/// ADR-032 B.4: the copy threads are created after the round of the first collection whose live
/// words pass the mark, never before it, as many as the seats beyond the stopped workers; with
/// the mark at 0 they are created with the heap; they are joined when the heap is dropped.
#[test]
fn the_copy_threads_are_created_lazily_past_the_mark() {
    let mut heap = Heap::new(HeapConfig {
        copy_threads_at_live_words: 1 << 16,
        ..config(4)
    });
    assert_eq!(heap.copy_threads_created(), 0, "none with the heap");
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let small = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 1000))
        .unwrap();
    roots.push(small);
    heap.collect(&mut [&mut roots]);
    assert_eq!(heap.copy_threads_created(), 0, "below the mark");
    assert_eq!(heap.stats().last_copy_threads, 1, "the leader alone");
    for _ in 0..80 {
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 1000))
            .unwrap();
        roots.push(o);
    }
    heap.collect(&mut [&mut roots]);
    assert_eq!(
        heap.copy_threads_created(),
        3,
        "past the mark, after the round"
    );
    let eager = Heap::new(config(15));
    assert_eq!(
        eager.copy_threads_created(),
        14,
        "with the heap at the mark 0"
    );
    drop(eager);
    // A save copies at one thread whatever the setting (A.2).
    heap.collect(&mut [&mut roots]);
    let _ = heap
        .save(&mut [&mut roots], &crate::ImageMeta::default())
        .unwrap();
    assert_eq!(heap.stats().last_copy_threads, 1, "the save's copy");
}

/// The child's switch of [`a_panic_inside_a_parallel_copy_aborts_the_process`]: the thread count
/// its probe copies with (test code's own variable; the library reads none).
const PANIC_PROBE: &str = "MT_HEAP_COPY_PANIC_PROBE";

/// The review's probe (its finding M1): a heap of 20 000 objects one of whose slots, deep in the
/// graph, refers above the space's allocated part — a corrupt heap, which `Space::index` asserts
/// against inside a scan phase — collected at `threads` threads.
fn panic_probe(threads: u32) -> Result<(), Box<dyn std::any::Any + Send>> {
    let mut heap = Heap::new(HeapConfig {
        initial_words: 1 << 22,
        max_words: 1 << 24,
        copy_threads: threads,
        copy_threads_at_live_words: 0,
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
    // Stored past `set_slot`, whose debug check refuses such a word.
    let bogus = Oop::from_address(HeapConfig::default().base + 8 * (1u64 << 23));
    let (space, i) = heap.shared().locate(roots[n / 2]);
    space.store(i + crate::HEADER_WORDS + 3, bogus.raw());
    let root = roots[0];
    roots.clear();
    roots.push(root);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.collect(&mut [&mut roots]);
    }));
    // The heap is corrupt and half copied: never touched again.
    std::mem::forget(heap);
    outcome
}

/// ADR-032 A.3's policy (the review's finding M1): a panic inside a copy with helpers aborts the
/// process with a message naming the panic, at 4 and 15 threads — a child process each, which
/// must end by the abort's signal well within a minute instead of hanging —, and a panic of the
/// copy at one thread unwinds out of the collection as the serial copy's always did.
#[test]
fn a_panic_inside_a_parallel_copy_aborts_the_process() {
    if let Ok(threads) = std::env::var(PANIC_PROBE) {
        let _ = panic_probe(threads.parse().unwrap());
        return;
    }
    assert!(panic_probe(1).is_err(), "at one thread the panic unwinds");
    for threads in [4, 15] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "copy_tests::a_panic_inside_a_parallel_copy_aborts_the_process",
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
                panic!("{threads} threads: the collection hung instead of aborting");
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
            stderr.contains("a parallel copy's")
                && stderr.contains("lies above the allocated part")
                && stderr.contains("the process aborts"),
            "{threads} threads: the message names the panic\n{stderr}"
        );
    }
    // The re-check's m8: with the child's standard error closed — its pipe's reading end dropped
    // before the child writes —, the abort's message fails to write and the process still aborts.
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "copy_tests::a_panic_inside_a_parallel_copy_aborts_the_process",
            "--exact",
            "--test-threads=1",
        ])
        .env(PANIC_PROBE, "4")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stderr.take());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("with standard error closed the collection hung instead of aborting");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(!status.success(), "with standard error closed: {status:?}");
    #[cfg(unix)]
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&status),
        Some(6),
        "with standard error closed: aborted (SIGABRT)"
    );
}
