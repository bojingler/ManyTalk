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
    Defect, Eager, PlanReadings, REGION_WORDS, Region, SHADOW_BUFFER_WORDS, SHADOW_CAP, SlidePlan,
    adversarial_here, eager_here, last_slide, plan_slides, pool_share, shadow_buffers_here,
    shadow_cap_here, side_table_bytes,
};
use crate::compact_tests::{OVERWRITTEN, Snapshot, by_one_of, compacting, seeded};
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

/// A.3 as amended (D132): the region record gave the shadow pool its 8 bytes, so the side tables
/// stay 360 bytes per region — 256 of bitmap, 64 of block offsets, 32 of record, 8 of pool —, and
/// C′ is unchanged from 4 096 regions up; a compaction's buffers are the share of its carved
/// regions, one per 4 096, and below 4 096 regions one buffer, 32 KiB beside the tables (the
/// integrator's ruling, 2026-11-21).
#[test]
fn the_pool_is_the_side_tables_share_within_360_bytes_a_region_and_a_buffer_below_it() {
    assert_eq!(size_of::<Region>(), 32);
    let words = 1 << 27;
    let regions = words / REGION_WORDS;
    assert!(side_table_bytes(words) - 360 * regions < 400);
    assert_eq!(SHADOW_BUFFER_WORDS, 2 * REGION_WORDS);
    // One word of pool per region, a buffer two regions' words: one buffer per 4 096 regions.
    assert_eq!(pool_share(words) / SHADOW_BUFFER_WORDS, 16);
    assert_eq!(pool_share((1 << 27) + 1), regions + 1);
    // Up to the cap's regions no buffer (no chain can pass the cap), from 257 to 4 096 regions one.
    assert_eq!(pool_share(0), 0);
    assert_eq!(pool_share(1), 1);
    assert_eq!(pool_share(SHADOW_CAP * REGION_WORDS), SHADOW_CAP);
    for words in [
        SHADOW_CAP * REGION_WORDS + 1,
        1000 * REGION_WORDS,
        4096 * REGION_WORDS,
    ] {
        assert_eq!(pool_share(words), SHADOW_BUFFER_WORDS, "{words}");
    }
    assert_eq!(pool_share(4096 * REGION_WORDS + 1), SHADOW_BUFFER_WORDS + 1);
    // The tables of a small heap: 360 bytes per region; of 1 000 regions, 352 and the buffer's
    // 32 KiB.
    let small = 1 << 18;
    assert_eq!(
        side_table_bytes(small),
        (small / 64 + 1) * 10 + (small / REGION_WORDS + 1) * 40
    );
    let middle = 1000 * REGION_WORDS - 1;
    assert_eq!(
        side_table_bytes(middle),
        (middle / 64 + 1) * 10 + 1000 * 32 + SHADOW_BUFFER_WORDS * 8
    );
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
/// order with one buffer; objects past a piece among the shadowed words. The plan's chain is within the cap and two where A.4's runs through
/// the slide; every shadow was copied back or slid in place (the install asserts each copied back
/// once and every buffer returned).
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
/// pool, one buffer (one per 4 096 regions) taken again and again, and lays the heap out as the
/// layout oracle does.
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
        assert_eq!(slide.buffers, 1, "{slide:?}");
        if eager == Eager::Behind {
            assert!(slide.buffered > 1, "the buffer taken again: {slide:?}");
        }
    }
}

/// The integrator's ruling of 2026-11-21 (D132: every chain bounded at the cap): a compaction under
/// 64 MiB carved has the pool's one buffer. A heap whose semispace reserves 4 Mi words (32 MiB, so
/// that the side tables' pool is that buffer alone) slides 1 040 regions nearly whole: with
/// [`SHADOW_CAP`] its plan's chain is at most the cap and two where A.4's runs through all of it,
/// the buffer taken again at one thread in the eager order, and the heap laid out as the layout
/// oracle does, at 1 and 4 threads.
#[test]
fn a_near_whole_slide_under_64_mib_has_its_one_buffer_and_a_chain_within_the_cap_and_two() {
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
            side_table_bytes(4 << 20),
            "the tables over the reservation, the pool one buffer"
        );
        let slide = last_slide().expect("a compaction ran");
        assert_eq!(slide.buffers, 1, "{slide:?}");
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

/// The near-whole heap compacted twice at one thread, the eager order that slides a shadow at once
/// and the adversarial order, a cap of 4 and one buffer, with `defect` seeded into the second compaction, against the layout oracle:
/// what caught it.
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
/// or the copy back's walk of its objects past a piece.
fn shadow_checks() -> Vec<&'static str> {
    let mut checks = OVERWRITTEN.to_vec();
    checks.push("a shadow copies whole objects back");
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
