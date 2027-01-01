//! **The shadow slides** (ADR-034 A.4 as amended 2026-11-21; the administrator's decision D132;
//! slice WS-RC6) against their oracles and their seeded defects (E.4): the plan's cut — one
//! sweep whose waits and ranges are A.4's two sweeps', whose chains are a brute-force longest path
//! through the cut plan, every one within the cap and one where no large object's region stands
//! in the way —; the pool, the side tables' share; a heap that slides nearly whole, cut into
//! shadows, laid out by the layout oracle's layout word for word at every thread count, its
//! shadows taken in buffers and in place, the buffers taken again, an object past a piece among
//! them; the production cap's chain over a slide of 8 256 regions; and the two seeded defects of
//! the shadows, each caught.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mt_core::Oop;

use crate::compact::{
    Defect, Eager, PlanReadings, REGION_WORDS, Region, SHADOW_BUFFER_WORDS, SHADOW_CAP,
    SHADOW_POOL_SHARE, SlidePlan, SlideReadings, adversarial_here, eager_here, last_slide,
    plan_slides, shadow_buffers, shadow_buffers_here, shadow_cap_here, side_table_bytes,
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

/// How long a run-chain test slides its heap again, waiting for a slide that had its threads side
/// by side (slice WS-K84 and its review; [`held`]): a slide of its heap takes about a tenth of a
/// second, and the binary's other tests, which load the machine beside it, are over in two or
/// three.
const CHAIN_BUDGET: Duration = Duration::from_secs(10);

/// Held by each run-chain test while it runs, so that the three run one at a time even where the
/// binary's tests run side by side (`scripts/check.sh` runs the library's binary whole, alone):
/// each slides at 4 and 15 copy threads, and three at once put 45 threads on the release machine's
/// 16 processors, where a slide seldom has its threads side by side (slice WS-K84's review, the
/// second: 0 to 9 of 15 side by side in WS-K85's check, both tests at 15 failed as overloaded).
static RUN_CHAIN_ALONE: Mutex<()> = Mutex::new(());

/// [`RUN_CHAIN_ALONE`] taken, whatever a test that panicked holding it left.
fn run_chain_alone() -> MutexGuard<'static, ()> {
    RUN_CHAIN_ALONE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The seats of the threads at a slide side by side (slice WS-K84 and its reviews): those that
/// each took a step — a slide, a copy back, a turn of its idle wait — at least every k ÷ 2 regions
/// the others slid, from the slide's start to its end ([`SlideReadings::stalls`]; at most half a
/// slider's share, n ÷ S ÷ 2, where that is less, S the threads that can slide at once, T or the
/// plan's shadows where those are fewer).
fn seats_side_by_side(slide: &SlideReadings, regions: usize) -> Vec<usize> {
    let stall = (SHADOW_CAP / 2).min(regions / sliders(slide) / 2).max(1);
    slide
        .stalls
        .iter()
        .filter(|&&(_, g)| g <= stall)
        .map(|&(seat, _)| seat)
        .collect()
}

/// How many threads were at a slide side by side ([`seats_side_by_side`]), and the longest stall
/// among them.
fn side_by_side(slide: &SlideReadings, regions: usize) -> (usize, usize) {
    let seats = seats_side_by_side(slide, regions);
    let stall = slide
        .stalls
        .iter()
        .filter(|(seat, _)| seats.contains(seat))
        .map(|&(_, g)| g)
        .max()
        .unwrap_or(0);
    (seats.len(), stall)
}

/// How unalike the threads slid (slice WS-K84's re-review): the slowest thread's time a region
/// over the fastest's, among those that slid [`RATE_REGIONS`] regions or more (1.0 with fewer
/// than two such).
fn spread(slide: &SlideReadings) -> f64 {
    let per_region: Vec<f64> = slide
        .rates
        .iter()
        .filter(|&&(_, slid, _)| slid >= RATE_REGIONS)
        .map(|&(_, slid, nanos)| nanos as f64 / slid as f64)
        .collect();
    let fastest = per_region.iter().copied().fold(f64::INFINITY, f64::min);
    let slowest = per_region.iter().copied().fold(0.0, f64::max);
    if per_region.len() < 2 {
        1.0
    } else {
        slowest / fastest
    }
}

/// The regions a thread slides at least for its time a region to count in [`spread`] and
/// [`fastest_share`].
const RATE_REGIONS: usize = 16;

/// The regions of the slide the fastest thread would slide at the rates the threads slid at
/// (slice WS-K84's re-review): n × its rate ÷ the rates' sum, over the threads that slid
/// [`RATE_REGIONS`] or more; n where fewer than two did.
fn fastest_share(slide: &SlideReadings, regions: usize) -> usize {
    let rates: Vec<f64> = slide
        .rates
        .iter()
        .filter(|&&(_, slid, nanos)| slid >= RATE_REGIONS && nanos > 0)
        .map(|&(_, slid, nanos)| slid as f64 / nanos as f64)
        .collect();
    if rates.len() < 2 {
        return regions;
    }
    let fastest = rates.iter().copied().fold(0.0, f64::max);
    (regions as f64 * fastest / rates.iter().sum::<f64>()) as usize
}

/// Whether the threads slid alike enough for the bound (slice WS-K84's re-review): the fastest
/// one's share at their rates ([`fastest_share`]) at most n ÷ S + k ÷ 2, half the cap past an
/// even share.
fn alike(slide: &SlideReadings, regions: usize) -> bool {
    fastest_share(slide, regions) <= regions / sliders(slide) + SHADOW_CAP / 2
}

/// A slide's stalls in ascending order, for the readings.
fn gaps(slide: &SlideReadings) -> Vec<usize> {
    let mut gaps: Vec<usize> = slide.stalls.iter().map(|&(_, g)| g).collect();
    gaps.sort_unstable();
    gaps
}

/// S, the threads that can slide at once: T, or the plan's shadows where those are fewer — past
/// them a thread has no shadow of its own, and whether it came to the slide changes nothing.
fn sliders(slide: &SlideReadings) -> usize {
    slide.threads.min(slide.plan.shadows).max(1)
}

/// The bound on a slide's run chain of `regions` regions (D132; the integrator's ruling on the
/// independent review's M1): n ÷ T + k + 64 for T threads with a buffer each, the rule as before
/// slice WS-K84.
fn run_chain_bound(slide: &SlideReadings, regions: usize) -> usize {
    regions / slide.threads + SHADOW_CAP + 64
}

/// Whether a slide had S of its threads side by side ([`side_by_side`], [`sliders`]: all T at 4
/// and at 15 threads) and sliding alike ([`alike`]), the premise of [`run_chain_bound`] (slice
/// WS-K84 and its reviews).
///
/// The rule presumes the T threads side by side. At `opt-level` 0 a slide took long enough for a
/// thread the machine had stopped a while to catch up; at 1, the development profile's level since
/// the administrator's decision D187, it is over sooner, and on a machine whose processors are
/// busy a thread stopped for a moment misses part of the slide: under 45 % load the run at 15
/// threads read 770 to 773 against 597, under 97 % 1 283 to 3 842 (and 2 565 to 3 394 against
/// 1 360 at 4 threads). So the threads at the slide are measured, not assumed. A stall counts from
/// k ÷ 2 regions on: while one thread stalls the others take its shadows, and a stall of g regions
/// lengthened the chain by about one and a half g — at 4 of 4 threads stalls of 341 and of 472 to
/// 486 regions read 1 606, 1 543 and 1 797 against 1 360 (the review's evidence and its own;
/// n ÷ T ÷ 2 = 520 had counted them present) —, while the bound's slack over a slide side by side
/// is about 267 regions at 4 threads (1 093 quiet against 1 360). Side by side is not alike: in a
/// whole run of the library, its other tests beside, 4 threads with stalls of 22 regions at most
/// ran 1 541 against 1 360, and slides whose slowest thread took 1.4 to 2.2 times the fastest's
/// time a region ran 1 285 to 1 350, where alike they ran 1 093; so the threads' rates are measured
/// too. At 15 threads the slowest took 2.2 to 3 times the fastest's quiet, the machine's slower
/// processors among the 15, and the chain stayed 514: the fastest's share at the rates, not the
/// spread, is what lengthens it. A slide with fewer than S threads side by side is not held to
/// n ÷ P + k + 64 for the P that were: under 16 processes keeping the processors busy two threads
/// side by side, their stalls at most 52 regions, ran 2 631 against n ÷ 2 + k + 64 = 2 400, the
/// pool a buffer a thread.
fn held(slide: &SlideReadings, regions: usize) -> bool {
    side_by_side(slide, regions).0 >= sliders(slide) && alike(slide, regions)
}

/// Slides a heap again (`slide`, which answers its readings) until a slide had its threads side by
/// side ([`held`]) and every thread's seat has been side by side in some slide, for at most
/// [`CHAIN_BUDGET`] (slice WS-K84 and its reviews). A slide that had its threads side by side is
/// held to [`run_chain_bound`]; some slide's chain must be within it, the first or one in the
/// budget; and every seat must have been side by side at least once, so that a helper the slide
/// never wakes, or wakes always late, fails the test. One buffer for the threads never ran within
/// the bound (2 119 regions or more in 861 readings, quiet and under 16 busy processes), while a
/// pool of a buffer a thread at 15 threads, with two processes keeping two of the machine's 16
/// processors busy, ran within it at 1 307 of 1 308 slides, though at only 4 had its 15 threads
/// side by side — a machine's own background (a backup, an index) holds the second and seldom the
/// first.
///
/// **What this does not catch** (the re-review's, accepted by the integrator): a slide that looks
/// like a stall — a thread whose steps were k ÷ 2 regions apart or more, or threads sliding unalike
/// ([`alike`]) — is never held, whatever its chain, so a defect that lengthens the chain at some
/// slides only, and looks like a stall there, passes: a helper's wake-up lost or late at some slides, a thread waiting inside a step.
/// A whole run of the library once read 3 586, 2 120 and 1 542 against 1 360 at its first three
/// slides, all excused, before the fourth was held at 1 093. Such slides are counted, and the
/// tally — slides, held, excused past the bound — is printed at the end of every test, so that the
/// check's log shows them. Every slide's readings are printed.
///
/// **An overloaded machine is told from a missing helper, as far as the slides tell** (slice
/// WS-K88 and its review, S2): beside 128 busy processes on the administrator's Linux machine 5 runs
/// of 5 failed "the seats [3] were never side by side in 30 slides" at 8 threads (and 1 to 4 seats
/// at 63) with no slide held at 4 or 8, and on the release machine beside 16 busy processes the 15
/// threads' run failed so, while the bound itself held wherever it was held. A seat never side by
/// side is named a helper the slide does not wake, or wakes late every time, where the machine gave
/// the others their processors: where in at least half the slides the other seats were side by side
/// together — at least S of them, or all of them where fewer remain ([`others_together`]) —, which a
/// quiet machine gives at every slide but the odd one and a helper never woken does not change.
/// Otherwise the run fails as "overloaded, or helpers woken late", with the tally and each slide's
/// count, as the bound's own budget fails a run that no slide held. Neither is certain: past the
/// plan's shadows (63 and 127 threads) the bar is S = 16 of the other T − 1 seats, which a loaded
/// machine may still give, and a wake that loses a race and comes by a timeout looks like load on
/// a quiet machine; the test does not measure the machine's load. Either way the run fails; only
/// the diagnosis differs.
///
/// **The seats are asked for from T hardware threads on**, T the slide's copy threads: from 4 for
/// the runs at 4 threads, from 15 for those at 15 (decision D269). Fewer processors than threads
/// cannot have them side by side, whatever the slide wakes. There some slide's chain must be within
/// the bound of as many threads as the machine has, n ÷ P + k + 64 for P hardware threads: 1 360
/// for 15 threads on 4, where 48 slides ran 771 to 1 032. That still tells one buffer for all
/// threads, which never ran below 2 119, from a buffer a thread, and to tell the two apart is what
/// the test is for. What a run left out it says in a line of the form that `tools/test_binaries.py`
/// collects for the end of `scripts/check.sh`, on standard error itself: the test harness keeps
/// what a passing test prints by the macros.
fn within_the_chain_bound(what: &str, regions: usize, slide: impl FnMut() -> SlideReadings) {
    let hardware = std::thread::available_parallelism().map_or(1, usize::from);
    if let Some(left_out) = within_the_chain_bound_in(what, regions, CHAIN_BUDGET, hardware, slide)
    {
        use std::io::Write;
        let line = format!("not run on this system: {left_out}\n");
        let _ = std::io::stderr().write_all(line.as_bytes());
    }
}

/// [`within_the_chain_bound`] over `budget`, on a machine of `hardware` threads (the diagnosis's
/// own tests take a short budget and a number of their own): what it left out, and why.
fn within_the_chain_bound_in(
    what: &str,
    regions: usize,
    budget: Duration,
    hardware: usize,
    mut slide: impl FnMut() -> SlideReadings,
) -> Option<String> {
    let start = Instant::now();
    let mut within = None;
    let (mut held_at, mut held_slides, mut excused) = (None, 0, Vec::new());
    let mut seen: Vec<bool> = Vec::new();
    // Each slide's seats side by side, its S and its T, for the diagnosis of a seat never seen.
    let mut slides: Vec<(Vec<usize>, usize, usize)> = Vec::new();
    for attempt in 1.. {
        let reading = slide();
        let asks_for_the_seats = hardware >= reading.threads;
        // The threads that can be side by side at all, in the bound.
        let beside = reading.threads.min(hardware);
        let bound = regions / beside + SHADOW_CAP + 64;
        seen.resize(reading.threads, false);
        let seats = seats_side_by_side(&reading, regions);
        for &seat in &seats {
            seen[seat] = true;
        }
        let away: Vec<usize> = (0..reading.threads)
            .filter(|seat| !seats.contains(seat))
            .collect();
        slides.push((seats, sliders(&reading), reading.threads));
        eprintln!(
            "{what}, try {attempt}: run {} plan {} uncut {}, {} buffers, {} shadows ({} in a \
             buffer), gaps {:?}, the busiest slid {}: {}{}",
            reading.run_chain,
            reading.plan.chain,
            reading.plan.uncut,
            reading.buffers,
            reading.plan.shadows,
            reading.buffered,
            gaps(&reading),
            reading.busiest,
            describe(&reading, regions),
            if away.is_empty() || away.len() > 16 {
                String::new()
            } else {
                format!(", away {away:?}")
            }
        );
        if held(&reading, regions) {
            assert!(
                reading.run_chain <= bound,
                "{what}: the run's chain {} past n / {beside} + k + 64 = {bound} at a slide that \
                 had its threads side by side: {reading:?}",
                reading.run_chain
            );
            held_at.get_or_insert(attempt);
            held_slides += 1;
        } else if reading.run_chain > bound {
            excused.push(reading.run_chain);
        }
        if reading.run_chain <= bound {
            within.get_or_insert(attempt);
        }
        let every_seat = seen.iter().all(|&s| s);
        let done = if asks_for_the_seats {
            held_at.is_some() && every_seat
        } else {
            within.is_some()
        };
        let out = start.elapsed() >= budget;
        if !done && !out {
            continue;
        }
        eprintln!(
            "{what}: the tally: {attempt} slides, {} held (the first at try {}), {} excused past \
             the bound {bound} {excused:?}, the first within it at try {}{}",
            held_slides,
            held_at.map_or("none".to_string(), |a| a.to_string()),
            excused.len(),
            within.map_or("none".to_string(), |a| a.to_string()),
            if out {
                format!(", the budget of {} s spent", budget.as_secs())
            } else {
                String::new()
            }
        );
        assert!(
            within.is_some(),
            "{what}: no slide in {} s ({attempt} slides) ran its chain within n / {beside} + k + 64 \
             = {bound}, and none had its threads side by side — a pool short of buffers, or a \
             machine too busy for the test: {reading:?}",
            budget.as_secs()
        );
        if !asks_for_the_seats {
            return Some(format!(
                "{what}: whether each copy thread is woken for a slide: {} threads can't be side by \
                 side on {hardware} hardware threads",
                reading.threads
            ));
        }
        let never: Vec<usize> = (0..seen.len()).filter(|&seat| !seen[seat]).collect();
        let others = others_together(&slides, &never);
        assert!(
            never.is_empty() || 2 * others < attempt,
            "{what}: the seats {never:?} were never side by side in {attempt} slides over {} s, \
             while the other seats were side by side together in {others} of them — a helper the \
             slide does not wake, or wakes late every time",
            budget.as_secs()
        );
        assert!(
            never.is_empty(),
            "{what}: overloaded, or helpers woken late: the seats {never:?} were never side by \
             side in {attempt} slides over {} s, and the other seats were side by side together \
             in only {others} of them, fewer than half (seats side by side a slide: {:?}) — a \
             machine too busy for the test, or a wake that comes late (the tally above)",
            budget.as_secs(),
            slides
                .iter()
                .map(|(seats, ..)| seats.len())
                .collect::<Vec<_>>()
        );
        return None;
    }
    None
}

/// The slides whose seats outside `never` were side by side together (slice WS-K88): at least S of
/// them — the threads that can slide at once ([`sliders`]) —, or every one of them where fewer than
/// S remain. A slide so had the threads the bound presumes, `never`'s seats apart.
fn others_together(slides: &[(Vec<usize>, usize, usize)], never: &[usize]) -> usize {
    slides
        .iter()
        .filter(|(seats, s, threads)| {
            let others = seats.iter().filter(|seat| !never.contains(seat)).count();
            others >= (*s).min(threads.saturating_sub(never.len())).max(1)
        })
        .count()
}

/// A slide of `threads` threads made up for the diagnosis's tests (slice WS-K88): every seat
/// stepping every few regions but those of `away`, which miss the whole slide, the threads sliding
/// alike, a run's chain within any bound.
fn made_up(threads: usize, away: &[usize]) -> SlideReadings {
    SlideReadings {
        plan: PlanReadings {
            chain: 257,
            shadows: 16,
            ..PlanReadings::default()
        },
        run_chain: 300,
        buffers: threads,
        threads,
        stalls: (0..threads)
            .map(|seat| (seat, if away.contains(&seat) { 4096 } else { 5 }))
            .collect(),
        rates: (0..threads)
            .filter(|seat| !away.contains(seat))
            .map(|seat| (seat, 1024, 1_000_000))
            .collect(),
        ..SlideReadings::default()
    }
}

/// The panic message of `f`, which must panic.
fn panic_of<T: std::fmt::Debug>(f: impl FnOnce() -> T) -> String {
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("a failure");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

/// Slice WS-K88: a seat never side by side is named a helper the slide does not wake where the
/// other seats were side by side together in at least half the slides — a quiet machine and a
/// helper never woken, at 4 threads and at 63, where 16 of the others are enough —, and the run
/// fails as overloaded where they were not, as beside 128 busy processes on the administrator's
/// Linux machine; a seat away at some slides only passes. Slides made up, a short budget.
#[test]
fn a_seat_never_side_by_side_is_a_missing_helper_only_where_the_others_were_together() {
    let regions = 4096 + 64;
    let budget = Duration::from_millis(300);
    let pace = || std::thread::sleep(Duration::from_millis(25));
    for threads in [4, 63] {
        let what = panic_of(|| {
            within_the_chain_bound_in("absent", regions, budget, threads, || {
                pace();
                made_up(threads, &[3])
            })
        });
        assert!(
            what.contains("the seats [3] were never side by side")
                && what.contains("a helper the slide does not wake"),
            "{threads} threads: {what}"
        );
    }
    let mut slide = 0;
    let what = panic_of(|| {
        within_the_chain_bound_in("overloaded", regions, budget, 8, || {
            pace();
            slide += 1;
            made_up(8, &[3, slide % 3, 4 + slide % 4])
        })
    });
    assert!(
        what.contains("overloaded, or helpers woken late: the seats [3] were never side by side")
            && what.contains("a machine too busy for the test"),
        "{what}"
    );
    let mut slide = 0;
    let left_out = within_the_chain_bound_in("now and then", regions, budget, 4, || {
        pace();
        slide += 1;
        made_up(4, if slide % 2 == 0 { &[] } else { &[3] })
    });
    assert_eq!(left_out, None);
}

/// With fewer hardware threads than the slide has copy threads (decision D269) the seats are not
/// asked for: the first slide within the bound ends the run. A chain that never comes within the
/// bound fails it as elsewhere, and with one hardware thread more the seats are asked for.
#[test]
fn a_machine_with_fewer_processors_than_threads_is_asked_for_the_chain_alone() {
    let regions = 4096 + 64;
    let budget = Duration::from_millis(300);
    let away: Vec<usize> = (4..15).collect();
    let mut slides = 0;
    let left_out = within_the_chain_bound_in("run chain", regions, budget, 14, || {
        slides += 1;
        made_up(15, &away)
    });
    assert_eq!(slides, 1);
    assert_eq!(
        left_out.as_deref(),
        Some(
            "run chain: whether each copy thread is woken for a slide: 15 threads can't be side by \
             side on 14 hardware threads"
        )
    );
    let pace = || std::thread::sleep(Duration::from_millis(25));
    let what = panic_of(|| {
        within_the_chain_bound_in("one buffer", regions, budget, 14, || {
            pace();
            SlideReadings {
                run_chain: 2_119,
                ..made_up(15, &away)
            }
        })
    });
    assert!(what.contains("ran its chain within"), "{what}");
    let what = panic_of(|| {
        within_the_chain_bound_in("fifteen on fifteen", regions, budget, 15, || {
            pace();
            made_up(15, &away)
        })
    });
    assert!(what.contains("were never side by side"), "{what}");
}

/// A slide's threads side by side and its bound, for the readings.
fn describe(slide: &SlideReadings, regions: usize) -> String {
    let (present, stall) = side_by_side(slide, regions);
    let bound = run_chain_bound(slide, regions);
    format!(
        "{present} of {} side by side (stalls up to {stall} regions, spread {:.2}, the fastest's \
         share {}), bound n / {} + k + 64 = {bound}, {}{}",
        slide.threads,
        spread(slide),
        fastest_share(slide, regions),
        slide.threads,
        if slide.run_chain <= bound {
            "within"
        } else {
            "past"
        },
        if held(slide, regions) { " (held)" } else { "" }
    )
}

/// **The run's chain** (D132; the integrator's ruling on the independent review's M1): with a
/// buffer for each of its T copy threads a slide of n = 4 160 regions that A.4 would wait through
/// in one chain runs its chain of waits — the run's, a buffer's reuse a wait (`Run`) — within
/// about n ÷ T + k regions (a slack of 64), at 4 and 15 threads, or at the counts `MT_COPY_COUNTS`
/// lists past one (63 on the administrator's Linux machine), the layout the oracle's. A pool of
/// one buffer at the same threads is read beside it: about n ÷ 2, the review's finding. Since
/// slice WS-K84 the bound is held as [`within_the_chain_bound`] holds it: at a slide that had its
/// threads side by side, measured, and some slide in [`CHAIN_BUDGET`] within it.
///
/// **What the high counts check, and what they do not** (slice WS-K88, from both x86-64 machines'
/// readings): this slide's plan has 16 shadows, so at 63 and 127 threads S = min(T, shadows) = 16
/// threads slide at once and the run's chain is the plan's, 257 regions, against bounds of 386 and
/// 352 (n ÷ T + k + 64, which k + 64 = 320 floors). There they check that the run waits on nothing
/// the plan does not — no wait of a run or of a buffer's reuse beyond the plan's chain, with T
/// threads at the slide — and, by [`within_the_chain_bound`]'s every seat, that each of the T
/// helpers is woken and steps at least every k ÷ 2 regions through the slide, though at most 16 have
/// a shadow to slide. They do not check that threads past the plan's shadows shorten the chain:
/// n ÷ T is below the plan's chain there, so a defect that left every thread past the sixteenth
/// idle would pass the bound, though not the seats' check where the idle threads stop stepping.
#[test]
fn a_near_whole_slide_runs_its_chain_within_n_over_t_and_the_cap_with_a_buffer_a_thread() {
    let _alone = run_chain_alone();
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    let threads: Vec<u32> = if std::env::var_os("MT_COPY_COUNTS").is_some() {
        counts().into_iter().filter(|&t| t > 1).collect()
    } else {
        vec![4, 15]
    };
    let slide = |threads: u32, buffers: Option<usize>| {
        let _switches = Switches::set(SHADOW_CAP, buffers, Eager::Off, false);
        let (mut heap, mut roots) = near_whole(compacting(threads), regions, false);
        let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
            heap.collect(&mut [roots]);
        });
        if let Some(d) = rounds[1].difference(&expected[1]) {
            panic!("{threads} threads, {buffers:?}: {d}");
        }
        let slide = last_slide().expect("a compaction ran");
        assert!(
            slide.run_chain >= slide.plan.chain.min(regions),
            "{slide:?}"
        );
        slide
    };
    for threads in threads {
        within_the_chain_bound(&format!("run chain: {threads} threads"), regions, || {
            let reading = slide(threads, None);
            assert_eq!(
                reading.buffers,
                (threads as usize).min(reading.plan.shadows),
                "{reading:?}"
            );
            reading
        });
        let one = slide(threads, Some(1));
        eprintln!(
            "run chain: {threads} threads, a pool of one buffer (read, not held): run {}, gaps {:?}",
            one.run_chain,
            gaps(&one)
        );
    }
}

/// How many slides [`a_pool_of_one_buffer_fails_the_run_chain_bound`] takes at each thread count.
const M1_SLIDES: usize = 3;

/// M1's defect seeded (slice WS-K84 and its reviews; the integrator's ruling on the independent
/// review's M1): a pool of one buffer for 4 copy threads, and for 15, the slide of
/// [`run_chain_bound`]'s test, runs its chain past the bound at every slide, the threads side by
/// side or not — one buffer's chain is the pool's, the threads idling for it —, so the bound
/// catches the defect wherever it is held: in 861 readings, quiet and under 16 busy processes, one
/// buffer ran 2 119 regions or more, against 1 360 at 4 threads and 597 at 15. [`M1_SLIDES`]
/// slides at each count, each held to it, those whose threads were side by side marked `(held)`.
#[test]
fn a_pool_of_one_buffer_fails_the_run_chain_bound() {
    let _alone = run_chain_alone();
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    for threads in [4, 15] {
        for attempt in 1..=M1_SLIDES {
            let _switches = Switches::set(SHADOW_CAP, Some(1), Eager::Off, false);
            let (mut heap, mut roots) = near_whole(compacting(threads), regions, false);
            let rounds = two_rounds(&mut heap, &mut roots, |heap, roots| {
                heap.collect(&mut [roots]);
            });
            if let Some(d) = rounds[1].difference(&expected[1]) {
                panic!("one buffer, {threads} threads: {d}");
            }
            let slide = last_slide().expect("a compaction ran");
            eprintln!(
                "one buffer, {threads} threads, try {attempt}: run {}, gaps {:?}: {}",
                slide.run_chain,
                gaps(&slide),
                describe(&slide, regions)
            );
            assert_eq!(slide.buffers, 1, "{slide:?}");
            assert!(
                slide.run_chain > run_chain_bound(&slide, regions),
                "M1's defect, one buffer for {threads} threads, must fail the bound {}: {slide:?}",
                run_chain_bound(&slide, regions)
            );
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
/// count, and the heap is laid out as the oracle lays it. Since slice WS-K84 the bound is
/// [`run_chain_bound`]'s, held as [`within_the_chain_bound`] holds it.
#[test]
fn copy_threads_raised_at_run_time_find_their_buffers() {
    let _alone = run_chain_alone();
    let regions = 4096 + 64;
    let expected = oracle(regions, false);
    let raised = Heap::new(compacting(4)).copy_threads_maximum().min(15);
    within_the_chain_bound(&format!("raised to {raised}"), regions, || {
        let _switches = Switches::set(SHADOW_CAP, None, Eager::Off, false);
        let (mut heap, mut roots) = near_whole(compacting(4), regions, false);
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
        assert_eq!(
            heap.stats().last_planned_threads,
            raised,
            "the raised count"
        );
        assert_eq!(slide.threads, raised as usize, "{slide:?}");
        assert_eq!(
            slide.buffers,
            (raised as usize).min(slide.plan.shadows),
            "{slide:?}"
        );
        slide
    });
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
