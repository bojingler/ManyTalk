//! **The shadow slides** (ADR-034 A.4 as amended 2026-11-21; the administrator's decision D132;
//! slice WS-RC6) against their oracles and their seeded defects (E.4): the plan's cut — one
//! sweep whose waits and ranges are A.4's two sweeps', whose chains are a brute-force longest path
//! through the cut plan, every one within the cap and one where no large object's region stands
//! in the way —; the pool, the side tables' share; a heap that slides nearly whole, cut into
//! shadows, laid out by the layout oracle's layout word for word at every thread count, its
//! shadows taken in buffers and in place, the buffers taken again, an object past a piece among
//! them; the production cap's chain over a slide of 8 256 regions; and the two seeded defects of
//! the shadows, each caught.

use mt_core::Oop;

use crate::compact::{
    Defect, Eager, PlanReadings, REGION_WORDS, Region, SHADOW_BUFFER_WORDS, SHADOW_CAP,
    SHADOW_POOL_SHARE, SlidePlan, adversarial_here, eager_here, last_slide, plan_slides,
    shadow_buffers, shadow_buffers_here, shadow_cap_here, side_table_bytes,
};
use crate::compact_tests::{OVERWRITTEN, Snapshot, THIRD_VISIT, by_one_of, compacting, seeded};
use crate::copy_tests::{Rng, classes, counts};
use crate::{AllocRequest, Heap, HeapConfig, RootSet};

// -------------------------------------------------------------------------------------------
// The cut in the plan.

/// A plan over vectors: each region's first object and where it goes, and what the sweep wrote.
struct Layout {
    first: Vec<usize>,
    new_first: Vec<usize>,
    live: usize,
    waits: Vec<(u32, u32, u32)>,
    unblock: Vec<(Option<u32>, Option<u32>)>,
    chain: Vec<Option<u32>>,
    shadow: Vec<bool>,
}

impl Layout {
    fn new(first: Vec<usize>, new_first: Vec<usize>, live: usize) -> Layout {
        let n = first.len();
        Layout {
            first,
            new_first,
            live,
            waits: vec![(0, 0, 0); n],
            unblock: vec![(None, None); n],
            chain: vec![None; n],
            shadow: vec![false; n],
        }
    }

    /// `n` regions of `span` words each, its first object at its start, every region's write
    /// range `delta` words below its read range: with `delta` under a region each region waits
    /// for the one below it, under two for the two below (WS-RC5's finding).
    fn run(n: usize, span: usize, delta: usize) -> Layout {
        let first: Vec<usize> = (0..n).map(|j| delta + j * span).collect();
        let new_first: Vec<usize> = (0..n).map(|j| j * span).collect();
        Layout::new(first, new_first, n * span)
    }

    /// A layout from a seed: regions of random spans holding random live words, some dead words
    /// below the first, write ranges up to `widest` words.
    fn random(rng: &mut Rng, n: usize, widest: usize) -> Layout {
        let mut first = Vec::with_capacity(n);
        let mut new_first = Vec::with_capacity(n);
        let mut at = rng.next(3 * REGION_WORDS as u64) as usize;
        let mut new = rng.next(at as u64 + 1) as usize;
        for _ in 0..n {
            first.push(at);
            new_first.push(new);
            let span = 2 + rng.next(widest as u64) as usize;
            // Mostly dense, some regions with dead words, a few nearly empty.
            let live = match rng.next(8) {
                0 => rng.next(span as u64 / 4 + 1) as usize,
                1 | 2 => span - rng.next(span as u64 / 2 + 1) as usize,
                _ => span - rng.next(64.min(span as u64)) as usize,
            }
            .max(2);
            at += span;
            new += live;
        }
        Layout::new(first, new_first, new)
    }

    fn plan(&mut self, cap: usize) -> PlanReadings {
        let live = self.live;
        let readings = plan_slides(self, live, cap);
        for (j, &(from, to)) in self.unblock.iter().enumerate() {
            assert!(
                from.is_some() && to.is_some(),
                "region {j}'s range set: {from:?}..{to:?}"
            );
        }
        readings
    }

    fn window(&self, j: usize) -> std::ops::Range<usize> {
        let (_, from, to) = self.waits[j];
        from as usize..to as usize
    }

    /// The longest path through the plan by brute force (E.4's ground truth for the deque): a
    /// region's slide waits for its window's slides unless it is a shadow, whose slide waits for
    /// none and whose copy back waits for its window's slides; with `cut` false every region
    /// slides in place.
    fn longest_path(&self, cut: bool) -> usize {
        let n = self.first.len();
        let mut slide = vec![0usize; n];
        let mut longest = 0;
        for j in 0..n {
            let before = self.window(j).map(|i| slide[i]).max().unwrap_or(0);
            if cut && self.shadow[j] {
                slide[j] = 1;
                longest = longest.max(before.max(1) + 1);
            } else {
                slide[j] = before + 1;
            }
            longest = longest.max(slide[j]);
        }
        longest
    }
}

impl SlidePlan for Layout {
    fn regions(&self) -> usize {
        self.first.len()
    }

    fn first(&self, j: usize) -> usize {
        self.first[j]
    }

    fn new_first(&self, j: usize) -> usize {
        self.new_first[j]
    }

    fn set_waits(&mut self, j: usize, waits: u32, from: u32, to: u32) {
        self.waits[j] = (waits, from, to);
    }

    fn set_unblock_from(&mut self, i: usize, from: u32) {
        assert!(
            self.unblock[i].0.is_none(),
            "region {i}'s range begins once"
        );
        self.unblock[i].0 = Some(from);
    }

    fn set_unblock_to(&mut self, i: usize, to: u32) {
        assert!(
            self.unblock[i].0.is_some(),
            "region {i}'s range begins first"
        );
        assert!(self.unblock[i].1.is_none(), "region {i}'s range ends once");
        self.unblock[i].1 = Some(to);
        // The contract: the sweep reads no chain after its range's end.
        self.chain[i] = None;
    }

    fn set_chain(&mut self, j: usize, chain: u32) {
        assert!(self.chain[j].is_none(), "region {j}'s chain kept once");
        self.chain[j] = Some(chain);
    }

    fn chain(&self, j: usize) -> u32 {
        self.chain[j].unwrap_or_else(|| panic!("region {j}'s chain read after its range's end"))
    }

    fn set_shadow(&mut self, j: usize) {
        assert!(!self.shadow[j], "region {j} made a shadow once");
        self.shadow[j] = true;
    }
}

/// A.4's two sweeps as built before D132 (slice WS-RC1's `plan_slides`): each region's waits and
/// the range it unblocks.
fn two_sweeps(first: &[usize], new_first: &[usize], live: usize) -> Vec<(u32, u32, u32, u32)> {
    let n = first.len();
    let (mut cp, mut cq) = (0, 0);
    let mut waits = vec![(0, 0); n];
    for j in 0..n {
        let w_start = new_first[j];
        let w_end = if j + 1 < n { new_first[j + 1] } else { live };
        while cp < n && first[cp] <= w_start {
            cp += 1;
        }
        while cq < n && first[cq] < w_end {
            cq += 1;
        }
        let from = cp.saturating_sub(1);
        waits[j] = (from, cq.min(j).max(from));
    }
    let (mut a, mut b) = (0, 0);
    (0..n)
        .map(|i| {
            while a < n && waits[a].1 <= i {
                a += 1;
            }
            while b < n && waits[b].0 <= i {
                b += 1;
            }
            let (from, to) = waits[i];
            (from as u32, to as u32, a as u32, b.max(a) as u32)
        })
        .collect()
}

/// D132's cut (A.4 as amended): a chain through every region, or through every two, cut at the
/// cap; a write range past two regions, a large object's, never shadowed; regions that wait for
/// none; two independent runs.
#[test]
fn the_plan_cuts_every_long_chain_at_the_cap() {
    let r = REGION_WORDS;
    // Each region waits for the one below it: one chain through all without shadows.
    let mut run = Layout::run(1000, r, 100);
    let uncut = run.plan(usize::MAX);
    assert_eq!((uncut.chain, uncut.uncut, uncut.shadows), (1000, 1000, 0));
    // Cut at 64: a shadow every 64 regions, the chain 65 (the copy back after 64), each shadow's
    // write range a region's words (WS-RC5's prototype read the same: 65, 15, 1 500 of 100).
    let mut run = Layout::run(1000, r, 100);
    let cut = run.plan(64);
    assert_eq!(
        cut,
        PlanReadings {
            chain: 65,
            uncut: 1000,
            shadows: 15,
            shadow_words: 15 * r,
        }
    );
    assert_eq!(run.longest_path(true), 65);
    assert_eq!(run.longest_path(false), 1000);
    // Each waits for the two below it: shadows come in pairs, the chain still 65.
    let mut pairs = Layout::run(1000, r, r + r / 2);
    let cut = pairs.plan(64);
    assert_eq!(cut.uncut, 1000);
    assert_eq!(cut.chain, 65);
    assert!(
        pairs.shadow.windows(2).filter(|w| w[0] && w[1]).count() >= 14,
        "{cut:?}"
    );
    // A write range of two regions and a word (a large object's region) is never shadowed.
    let mut wide = Layout::run(100, SHADOW_BUFFER_WORDS + 1, 100);
    assert_eq!(wide.plan(8).shadows, 0);
    assert_eq!(wide.plan_chain(), 100);
    // Two regions' words fit a buffer.
    let mut fits = Layout::run(100, SHADOW_BUFFER_WORDS, 100);
    assert!(fits.plan(8).shadows > 0);
    // None waits: chains of one; and an empty plan.
    let mut dense = Layout::run(10, r, 0);
    assert_eq!(dense.plan(1).chain, 1);
    assert_eq!(
        Layout::new(vec![], vec![], 0).plan(1),
        PlanReadings::default()
    );
    // Ten regions' dead words and a half below: each region waits for those ten and eleven below
    // it, so ten chains interleave, each a tenth of the slide.
    let mut apart = Layout::run(100, r, 10 * r + r / 2);
    let chain = apart.plan(usize::MAX).chain;
    assert_eq!(chain, apart.longest_path(false));
    assert!((9..=12).contains(&chain), "{chain}");
}

impl Layout {
    /// The chain of a layout already planned, by brute force.
    fn plan_chain(&self) -> usize {
        self.longest_path(true)
    }
}

/// A.4 as amended (D132): the one sweep's waits and ranges are A.4's two sweeps', its chains the
/// cut plan's longest path and, uncut, A.4's; with every write range within a buffer the chain is
/// at most the cap and one; every region the cut made a shadow waits, and its chain passed the
/// cap. Over 400 seeded layouts of 1 to 300 regions at caps of 1 to 40.
#[test]
fn the_sweep_waits_and_unblocks_as_a4_s_two_sweeps_did_and_its_chains_are_the_longest_paths() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for k in 0..400 {
        let n = 1 + rng.next(300) as usize;
        let widest = if k % 2 == 0 {
            SHADOW_BUFFER_WORDS / 2
        } else {
            3 * REGION_WORDS
        };
        let cap = 1 + rng.next(40) as usize;
        let mut layout = Layout::random(&mut rng, n, widest);
        let readings = layout.plan(cap);
        let expected = two_sweeps(&layout.first, &layout.new_first, layout.live);
        for (j, &(from, to, a, b)) in expected.iter().enumerate() {
            let (waits, f, t) = layout.waits[j];
            assert_eq!(
                (f, t, waits),
                (from, to, to - from),
                "layout {k}, region {j}"
            );
            assert_eq!(
                layout.unblock[j],
                (Some(a), Some(b)),
                "layout {k}, region {j}'s range"
            );
        }
        assert_eq!(readings.chain, layout.longest_path(true), "layout {k}");
        assert_eq!(readings.uncut, layout.longest_path(false), "layout {k}");
        assert_eq!(
            readings.shadows,
            layout.shadow.iter().filter(|&&s| s).count()
        );
        for j in (0..n).filter(|&j| layout.shadow[j]) {
            assert!(!layout.window(j).is_empty(), "layout {k}: shadow {j} waits");
        }
        if widest <= SHADOW_BUFFER_WORDS {
            assert!(
                readings.chain <= cap + 1,
                "layout {k}: {readings:?} at a cap of {cap}"
            );
        }
        assert!(readings.chain <= readings.uncut);
    }
}

/// A.3 and A.4 as amended (D132; the integrator's ruling on the review's M1): the side tables are
/// 352 bytes per region — 256 of bitmap, 64 of block offsets, 32 of record — and the shadow pool a
/// table beside them, a buffer of two regions' words for each copy thread the heap may run with —
/// the start's count or the machine's most, whichever is more (the re-check's m1) —, at most one
/// 128th of its memory; none for a heap under 4 MiB, whose compactions cannot have a
/// chain past the cap; the pool counted with the tables.
#[test]
fn the_pool_holds_a_buffer_for_each_copy_thread_at_most_a_128th_of_the_heap() {
    assert_eq!(size_of::<Region>(), 32);
    let words = 1 << 27;
    let regions = words / REGION_WORDS;
    assert!(side_table_bytes(words) - 352 * regions < 400);
    assert_eq!(SHADOW_BUFFER_WORDS, 2 * REGION_WORDS);
    assert_eq!(shadow_buffers(15, words), 15);
    assert_eq!(shadow_buffers(4096, words), 256, "a 128th of 1 GiB");
    assert_eq!(shadow_buffers(15, SHADOW_CAP * REGION_WORDS - 1), 0);
    // A heap below a 128th's buffer holds at most the cap's regions: its chains cannot pass it.
    const { assert!(SHADOW_CAP * REGION_WORDS <= SHADOW_POOL_SHARE * SHADOW_BUFFER_WORDS) };
    // The heap's configuration: its start's copy threads, its ceiling, fixed size or reservation.
    let config = |threads: u32, max_words: usize, ceiling: Option<usize>| HeapConfig {
        copy_threads: threads,
        max_words,
        ceiling_words: ceiling,
        ..HeapConfig::default()
    };
    // The start's count or the machine's maximum, whichever is more (the re-check's m1).
    let most = crate::gc::copy_threads_maximum() as usize;
    assert_eq!(
        config(15, 1 << 28, None).shadow_pool_words(),
        15.max(most).min(512) * SHADOW_BUFFER_WORDS
    );
    assert_eq!(
        config(1, 1 << 28, None).shadow_pool_words(),
        most.min(512) * SHADOW_BUFFER_WORDS,
        "the machine's maximum at a start of one"
    );
    assert_eq!(
        config(63, 1 << 28, Some(8 << 20)).shadow_pool_words(),
        16 * SHADOW_BUFFER_WORDS,
        "a 128th of a 64 MiB ceiling"
    );
    assert_eq!(config(15, 1 << 18, None).shadow_pool_words(), 0);
    // Counted with the tables wherever they are counted.
    let heap = config(4, 1 << 22, None);
    assert_eq!(
        crate::gc::side_table_words(&heap, 1 << 20),
        side_table_bytes(1 << 20) / 8 + heap.shadow_pool_words()
    );
    assert_eq!(crate::gc::side_table_words(&heap, 0), 0);
}

// -------------------------------------------------------------------------------------------
// The compaction with shadows.

/// A heap whose second compaction slides nearly whole: survivors of 32 words over `regions`
/// regions — each referring to the next and, with `large`, every 64th one of 600 slots referring
/// to the survivors before it —, above a garbage object of 100 words, a root that the first
/// compaction keeps and the second does not: in the second every region's dead words below are
/// that object's alone, under one region's, so each waits for the one below it (WS-RC5's
/// finding). Answers the heap and its roots, the garbage first.
fn near_whole(config: HeapConfig, regions: usize, large: bool) -> (Heap, RootSet) {
    let mut heap = Heap::new(config);
    let c = classes(&heap);
    let w = heap.worker();
    let mut roots = RootSet::new();
    let garbage = heap
        .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, 98))
        .unwrap();
    roots.push(garbage);
    let mut words = 0;
    let mut k = 0usize;
    while words < regions * REGION_WORDS {
        let slots = if large && k % 64 == 63 { 600 } else { 30 };
        let o = heap
            .alloc(w, &mut roots, AllocRequest::pointers(c.pointers, slots))
            .unwrap();
        heap.set_slot(o, 1, Oop::small_integer(k as i64).unwrap());
        if let Some(&before) = roots.oops.last()
            && k > 0
        {
            heap.set_slot(before, 0, o);
        }
        if slots > 30 {
            for s in 2..slots {
                let target = roots.oops[1 + (s * 7) % roots.oops.len().max(2).saturating_sub(1)];
                heap.set_slot(o, s, target);
            }
        }
        roots.push(o);
        words += slots + 2;
        k += 1;
    }
    (heap, roots)
}

/// Two compactions of a [`near_whole`] heap by `collect`, the garbage's root dropped before the
/// second: what each left.
fn two_rounds(
    heap: &mut Heap,
    roots: &mut RootSet,
    collect: impl Fn(&mut Heap, &mut RootSet),
) -> Vec<Snapshot> {
    (0..2)
        .map(|round| {
            if round == 1 {
                roots.oops.remove(0);
            }
            let before = heap.stats();
            collect(heap, roots);
            Snapshot::of(heap, roots, &before)
        })
        .collect()
}

/// The layout oracle's two compactions of a [`near_whole`] heap.
fn oracle(regions: usize, large: bool) -> Vec<Snapshot> {
    oracle_with(compacting(1), regions, large)
}

/// [`oracle`] over a heap made as `config` says.
fn oracle_with(config: HeapConfig, regions: usize, large: bool) -> Vec<Snapshot> {
    let (mut heap, mut roots) = near_whole(config, regions, large);
    two_rounds(&mut heap, &mut roots, |heap, roots| {
        heap.collect_by_slide_oracle(&mut [roots]);
    })
}

/// Resets this thread's shadow switches when a test ends, passed or not.
struct Switches;

impl Switches {
    fn set(cap: usize, buffers: Option<usize>, eager: Eager, adversarial: bool) -> Switches {
        shadow_cap_here(cap);
        shadow_buffers_here(buffers);
        eager_here(eager);
        adversarial_here(adversarial);
        Switches
    }
}

impl Drop for Switches {
    fn drop(&mut self) {
        shadow_cap_here(SHADOW_CAP);
        shadow_buffers_here(None);
        eager_here(Eager::Off);
        adversarial_here(false);
    }
}

/// ADR-034 A.4 as amended and A.8 (D132): a heap of 40 regions that slides nearly whole, cut into
/// shadows at a cap of 4 with a pool of 3 buffers, equals the layout oracle's two compactions word
/// for word — the words, the chunk table, the `IdTable`, the roots, the counts — at every thread
/// count, the shadows taken in the job's order and in both eager ones (each thread takes every
/// shadow it can first, so that one thread slides shadows into buffers too; behind its other work,
/// so that one thread's buffers come back and are taken again), and in the eager and adversarial
/// order with one buffer; objects past a piece among the shadowed words. The plan's chain is within
/// the cap and two where A.4's runs through the slide; every shadow was copied back or slid in
/// place (the install asserts each copied back once and every buffer returned).
#[test]
fn a_near_whole_slide_cut_into_shadows_equals_the_layout_oracle_at_every_thread_count() {
    let expected = oracle(40, true);
    let mut runs: Vec<(u32, usize, Eager, bool)> = Vec::new();
    for threads in counts() {
        for eager in [Eager::Off, Eager::First, Eager::Behind] {
            runs.push((threads, 3, eager, false));
        }
    }
    runs.push((1, 1, Eager::Behind, true));
    runs.push((1, 1, Eager::First, true));
    for (threads, buffers, eager, adversarial) in runs {
        let _switches = Switches::set(4, Some(buffers), eager, adversarial);
        let (mut heap, mut roots) = near_whole(compacting(threads), 40, true);
        let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
            heap.collect(&mut [roots]);
        });
        let what = format!("{threads} threads, {buffers} buffers, eager {eager:?}");
        for (round, (got, want)) in rounds.iter().zip(&expected).enumerate() {
            if let Some(d) = got.difference(want) {
                panic!("{what}, round {}: {d}", round + 1);
            }
        }
        let slide = last_slide().expect("a compaction ran");
        assert!(slide.plan.uncut >= 38, "{what}: {slide:?}");
        assert!(slide.plan.chain <= 4 + 2, "{what}: {slide:?}");
        assert!(slide.plan.shadows >= 6, "{what}: {slide:?}");
        assert_eq!(slide.buffers, buffers, "{what}");
        assert_eq!(
            slide.buffered + slide.in_place,
            slide.plan.shadows,
            "{what}: {slide:?}"
        );
        match (eager, threads) {
            (Eager::Behind, 1) => {
                assert!(
                    slide.buffered > buffers,
                    "{what}: buffers taken again: {slide:?}"
                );
            }
            (Eager::First, 1) => assert!(slide.buffered >= buffers, "{what}: {slide:?}"),
            (Eager::Off, 1) => {
                assert_eq!(
                    slide.buffered, 0,
                    "{what}: one thread slides in place: {slide:?}"
                );
            }
            _ => {}
        }
    }
}

/// D132's bound with its own cap and pool: a slide of 4 160 regions that A.4 would wait through in
/// one chain plans every chain within [`SHADOW_CAP`] and two, its shadows taking the side tables'
/// pool — a buffer for each copy thread, taken again and again at one thread in the eager order —,
/// and lays the heap out as the layout oracle does.
#[test]
fn a_near_whole_slide_s_longest_chain_is_at_most_the_cap_and_two() {
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    for (threads, eager) in [(1, Eager::Behind), (4, Eager::Off)] {
        let _switches = Switches::set(SHADOW_CAP, None, eager, false);
        let (mut heap, mut roots) = near_whole(compacting(threads), regions, false);
        let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
            heap.collect(&mut [roots]);
        });
        if let Some(d) = rounds[1].difference(&expected[1]) {
            panic!("{threads} threads: {d}");
        }
        let slide = last_slide().expect("a compaction ran");
        assert!(slide.plan.uncut > regions - 64, "{slide:?}");
        assert!(slide.plan.chain <= SHADOW_CAP + 2, "{slide:?}");
        assert!(slide.plan.shadows >= regions / SHADOW_CAP - 1, "{slide:?}");
        assert_eq!(slide.buffers, threads as usize, "{slide:?}");
        if eager == Eager::Behind {
            assert!(slide.buffered > 1, "the buffer taken again: {slide:?}");
        }
    }
}

/// **The run's chain** (D132; the integrator's ruling on the independent review's M1): with a
/// buffer for each of its T copy threads a slide of n = 4 160 regions that A.4 would wait through
/// in one chain runs its chain of waits — the run's, a buffer's reuse a wait (`Run`) — within
/// about n ÷ T + k regions (a slack of 64), at 4 and 15 threads, or at the counts `MT_COPY_COUNTS`
/// lists past one (63 on the administrator's Linux machine), the layout the oracle's. A pool of
/// one buffer at the same threads is read beside it: about n ÷ 2, the review's finding.
#[test]
fn a_near_whole_slide_runs_its_chain_within_n_over_t_and_the_cap_with_a_buffer_a_thread() {
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    let threads: Vec<u32> = if std::env::var_os("MT_COPY_COUNTS").is_some() {
        counts().into_iter().filter(|&t| t > 1).collect()
    } else {
        vec![4, 15]
    };
    for threads in threads {
        for buffers in [None, Some(1)] {
            let _switches = Switches::set(SHADOW_CAP, buffers, Eager::Off, false);
            let (mut heap, mut roots) = near_whole(compacting(threads), regions, false);
            let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
                heap.collect(&mut [roots]);
            });
            if let Some(d) = rounds[1].difference(&expected[1]) {
                panic!("{threads} threads, {buffers:?}: {d}");
            }
            let slide = last_slide().expect("a compaction ran");
            let bound = regions / threads as usize + SHADOW_CAP + 64;
            eprintln!(
                "run chain: {threads} threads, pool {buffers:?}: run {} plan {} uncut {}, \
                 {} buffers, {} shadows ({} in a buffer), bound {bound}",
                slide.run_chain,
                slide.plan.chain,
                slide.plan.uncut,
                slide.buffers,
                slide.plan.shadows,
                slide.buffered
            );
            assert!(
                slide.run_chain >= slide.plan.chain.min(regions),
                "{slide:?}"
            );
            if buffers.is_none() {
                assert_eq!(slide.buffers, (threads as usize).min(slide.plan.shadows));
                assert!(
                    slide.run_chain <= bound,
                    "{threads} threads: the run's chain {} past n / T + k + 64 = {bound}: \
                     {slide:?}",
                    slide.run_chain
                );
            }
        }
    }
}

/// A small heap's slide (D132; the integrator's rulings of 2026-11-21): a heap whose semispace
/// reserves 4 Mi words (32 MiB) slides 1 040 regions nearly whole. Its pool holds a buffer for
/// each copy thread, at most a 128th of the reservation (8 buffers): with [`SHADOW_CAP`] its plan's
/// chain is at most the cap and two where A.4's runs through all of it, the buffer taken again at
/// one thread in the eager order, the tables and the pool made at the first compaction, and the
/// heap laid out as the layout oracle does, at 1 and 4 threads.
#[test]
fn a_small_heaps_near_whole_slide_has_its_threads_buffers_and_a_chain_within_the_cap_and_two() {
    let regions = 1040;
    let config = |threads: u32| HeapConfig {
        initial_words: 3 << 20,
        max_words: 4 << 20,
        ..compacting(threads)
    };
    let expected = oracle_with(config(1), regions, true);
    for (threads, eager) in [(1, Eager::Behind), (1, Eager::Off), (4, Eager::Off)] {
        let _switches = Switches::set(SHADOW_CAP, None, eager, false);
        let (mut heap, mut roots) = near_whole(config(threads), regions, true);
        assert_eq!(
            heap.shared.rule.compactor.side_table_bytes(),
            0,
            "no tables before the first compaction"
        );
        let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
            heap.collect(&mut [roots]);
        });
        for (round, (got, want)) in rounds.iter().zip(&expected).enumerate() {
            if let Some(d) = got.difference(want) {
                panic!(
                    "{threads} threads, eager {eager:?}, round {}: {d}",
                    round + 1
                );
            }
        }
        assert_eq!(
            heap.shared.rule.compactor.side_table_bytes(),
            side_table_bytes(4 << 20) + config(threads).shadow_pool_words() * 8,
            "the tables over the reservation, the pool a buffer a thread at most a 128th"
        );
        let slide = last_slide().expect("a compaction ran");
        assert_eq!(slide.buffers, threads as usize, "{slide:?}");
        assert!(slide.plan.uncut > regions - 16, "{slide:?}");
        assert!(slide.plan.chain <= SHADOW_CAP + 2, "{slide:?}");
        assert!(slide.plan.shadows >= regions / SHADOW_CAP - 1, "{slide:?}");
        assert_eq!(
            slide.buffered + slide.in_place,
            slide.plan.shadows,
            "{slide:?}"
        );
        match (threads, eager) {
            (1, Eager::Behind) => assert!(slide.buffered > 1, "taken again: {slide:?}"),
            (1, _) => assert_eq!(slide.buffered, 0, "one thread slides in place: {slide:?}"),
            _ => {}
        }
    }
}

/// The re-check's m1 (the integrator's ruling, 2026-11-21): copy threads raised at run time find
/// their buffers. A heap that starts at four copy threads, raised to 15 (or the machine's most)
/// before its second compaction (`RuntimeDiagnostics copyThreads:`'s setting), slides 4 160
/// regions with a buffer for each: the pool is sized by the start's count or the machine's
/// maximum, whichever is more, so its run's chain stays within n ÷ T + k + 64 at the raised
/// count, and the heap is laid out as the oracle lays it.
#[test]
fn copy_threads_raised_at_run_time_find_their_buffers() {
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    let _switches = Switches::set(SHADOW_CAP, None, Eager::Off, false);
    let (mut heap, mut roots) = near_whole(compacting(4), regions, false);
    let raised = heap.copy_threads_maximum().min(15);
    let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
        if heap.stats().compactions == 1 {
            // As `RuntimeDiagnostics copyThreads:` does: the setting under the stop, the copy
            // threads it needs made after it.
            heap.stop_world(&mut [roots])
                .set_copy_threads(raised)
                .unwrap();
            heap.prepare_copy_threads();
        }
        heap.collect(&mut [roots]);
    });
    if let Some(d) = rounds[1].difference(&expected[1]) {
        panic!("raised to {raised}: {d}");
    }
    let slide = last_slide().expect("a compaction ran");
    let bound = regions / raised as usize + SHADOW_CAP + 64;
    eprintln!(
        "raised to {raised}: {slide:?}, bound {bound}; planned {} threads",
        heap.stats().last_planned_threads
    );
    assert_eq!(
        heap.stats().last_planned_threads,
        raised,
        "the raised count"
    );
    assert_eq!(
        slide.buffers,
        (raised as usize).min(slide.plan.shadows),
        "{slide:?}"
    );
    assert!(
        slide.run_chain <= bound,
        "the run's chain {} past {bound}",
        slide.run_chain
    );
}

/// The near-whole heap compacted twice at one thread, the eager order that slides a shadow at once
/// and the adversarial order, a cap of 4 and one buffer, with `defect` seeded into the second
/// compaction, against the layout oracle: what caught it.
fn caught(defect: Defect) -> String {
    let expected = oracle(40, true);
    let _switches = Switches::set(4, Some(1), Eager::First, true);
    let (mut heap, mut roots) = near_whole(compacting(1), 40, true);
    let before = heap.stats();
    heap.collect(&mut [&mut roots]);
    if let Some(d) = Snapshot::of(&heap, &roots, &before).difference(&expected[0]) {
        panic!("round 1, unseeded: {d}");
    }
    roots.oops.remove(0);
    let before = heap.stats();
    let panic = seeded(defect, || heap.collect(&mut [&mut roots]));
    let what = panic
        .or_else(|| Snapshot::of(&heap, &roots, &before).difference(&expected[1]))
        .unwrap_or_else(|| panic!("{defect:?} was not caught"));
    eprintln!("seeded {defect:?}: caught: {what}");
    what
}

/// What catches a shadow's words overwritten or copied back wrong: a slide's overwrite's checks,
/// the copy back's walk of its objects past a piece, or the third visit (the review's n2: with the
/// cut a region higher or lower, a root lands among the words copied back wrong).
fn shadow_checks() -> Vec<&'static str> {
    let mut checks = OVERWRITTEN.to_vec();
    checks.push("a shadow copies whole objects back");
    checks.push(THIRD_VISIT);
    checks
}

#[test]
fn a_shadow_copied_back_before_its_waits_are_done_is_caught() {
    let what = caught(Defect::ShadowNotJoined);
    assert!(by_one_of(&what, &shadow_checks()), "{what}");
}

#[test]
fn a_shadow_s_buffer_returned_before_its_copy_back_is_caught() {
    let what = caught(Defect::BufferReleasedEarly);
    assert!(by_one_of(&what, &shadow_checks()), "{what}");
}
