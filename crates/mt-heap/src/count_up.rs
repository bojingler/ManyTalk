//! **The count-up prelude** (ADR-032 D.4, D.5, D.6; the owner's decision D94; slice WS-R1P.4): at
//! every start of a session the copy threads' count is counted up on a scratch heap of the
//! session's own, within a few milliseconds, and nothing of it is kept between starts.
//!
//! The owner, 2026-11-11 23:47: "Tune-in should be a simple count-up of cores, eventually pinned
//! to chiplets. This should not take more than some ms and prelude is not critical." And 23:51:
//! "Tune-up should also determine the minimum memory size needed to improve with parallel copy
//! (overhead break-even). This should avoid the cache problem."
//!
//! - **The scratch heap**: two small semispaces apart from the program's, at a base of their own,
//!   holding a synthetic graph built here — trees of about 320 small pointer objects of 2 to 8
//!   slots, every fourth holding a page of 1 000 slots that refers to the trees before it (the mix
//!   a judgement, D.4), the trees' roots the heap's roots —, grown as the steps need, at most
//!   [`SCRATCH_WORDS`] (2 MiB) live. Its copies are the shipped copy's, the job of `gc_par`, at
//!   the thread count asked; their time is the collection's pause as `GcStats` reads it, their
//!   words the words copied.
//! - **The break-even V₀** (the doubling sweep): sizes from [`SWEEP_FIRST_WORDS`] (64 KiB)
//!   doubling up to the scratch size, each copied once untimed (its to-space's pages touched),
//!   then at one and at two threads; the first size where two beat one by more than
//!   [`BREAK_EVEN_GAIN`] (10 %) is V₀. A sweep that reaches the scratch size without a winner sets
//!   V₀ to it and the knee to 1.
//! - **The knee** (the count-up): the scratch size copied once untimed (both semispaces touched),
//!   then at 1 thread and at each step of the plan ([`CountUpPlan::for_machine`]: 2, 4, 8, then a
//!   slice's cores or 4 more a step, the performance cores and the cap among them); a step gains
//!   when its rate (words copied per ms) passes the knee's so far by at least [`KNEE_GAIN`] (5 %),
//!   and the count-up stops after two steps in a row that do not, at the cap, or at the budget.
//!   A step creates its copy threads when the count-up reaches it (placed as the pool says, D.3);
//!   those of the count chosen stay as the session's copy threads (B.4), the others end.
//! - **The budget** ([`BUDGET`], 5 ms of wall time from the heap's creation, threads included):
//!   the count-up takes the last step reached. One run a step, no repetition (D.4).
//! - **The floor and cap** (D.6): the knee is held between them — until the grids of WS-P9.1 and
//!   WS-P9.2 set them per kind of machine, the floor 1 and the cap the cores available less one.
//!
//! **Each collection's count** then follows the volume it expects to copy, the previous copy's
//! live words L: one thread below V₀, min(knee, ⌊L ÷ V₀⌋) above it (`HeapConfig::copy_threads` the
//! knee, `HeapConfig::copy_break_even_words` V₀; `SharedHeap::collection_threads`).
//!
//! **Online, observation only** (D.5): every full collection over [`OBSERVED_LIVE_WORDS`] (64 MiB)
//! live is compared with the count-up's rate at the threads that copied it, its slowdown —
//! observed nanoseconds per live word over the count-up's — recorded in `GcStats` and reported by
//! `RuntimeDiagnostics copyThreads` and `gc-log`. Nothing changes during the run and nothing
//! persists. The mismatch flag waits for its factor ([`OBSERVER_FACTOR`], `None`): WS-P9.1 sets
//! it from its readings, the scratch heap's cached rate understating every larger heap's.

use std::time::{Duration, Instant};

use mt_core::{Branch, ClassIndex, Format, Oop, WorkerId};

use crate::gc::Cause;
use crate::gc_par::CopyPool;
use crate::{AllocRequest, ClassRecord, GcStats, Heap, HeapConfig, RootSet, SPACE_STRIDE};

/// The count-up's budget of wall time (ADR-032 D.4: "some ms"; 5 ms a judgement).
pub const BUDGET: Duration = Duration::from_millis(5);

/// The scratch heap's live words at most, and the count-up's copy size: 2 MiB, within D.4's "at
/// most 4 MiB" — at 4 MiB the release machine's count-up spent its 5 ms by the step of two threads
/// (building the graph 1.5 ms, the untimed copy 1.2 ms, one thread 1.5 ms; slice WS-R1P.4's notes).
pub const SCRATCH_WORDS: usize = (2 << 20) / 8;

/// The sweep's first size: 64 KiB (D.4).
pub const SWEEP_FIRST_WORDS: usize = (64 << 10) / 8;

/// How much faster two threads must copy a size than one for it to be the break-even: more than
/// 10 % (D.4, a judgement).
pub const BREAK_EVEN_GAIN: f64 = 0.10;

/// How much a step's rate must pass the knee's so far for the step to gain: 5 % (D.4, a
/// judgement).
pub const KNEE_GAIN: f64 = 0.05;

/// The live words above which a full collection is observed (D.5: below 64 MiB the serial steps
/// dominate, A.5).
pub const OBSERVED_LIVE_WORDS: usize = (64 << 20) / 8;

/// The slowdown, in per mille of the count-up's time per live word, past which an observed
/// collection counts against the count-up (D.5): `None` until WS-P9.1 sets it from its readings
/// (the integrator's ruling of 2026-11-12: no guessed factor). With it, at least 4 of the last 8
/// observed collections past it is the mismatch `RuntimeDiagnostics copyThreads` and `gc-log`
/// report; nothing changes during a run either way.
pub const OBSERVER_FACTOR: Option<u32> = None;

/// Each collection's copying threads (ADR-032 D.4): with no break-even volume (`break_even` 0:
/// `--gc-threads`, the library's default) the knee `k`; else one thread while the last copy's live
/// words `live` lie below V₀, and min(k, ⌊L ÷ V₀⌋) above it, so that every thread has at least a
/// break-even's worth of copying (the rule a judgement).
pub fn per_collection_threads(k: usize, break_even: usize, live: usize) -> usize {
    match break_even {
        0 => k.max(1),
        v0 => (live / v0).clamp(1, k.max(1)),
    }
}

/// One copy of the scratch heap: the threads asked and those that copied, the words copied and the
/// pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The threads the copy was offered, the leader included.
    pub threads: usize,
    /// The threads that copied an object (a seat taken late copies nothing).
    pub joined: usize,
    /// The words copied.
    pub words: u64,
    /// The copy's pause in nanoseconds.
    pub nanos: u64,
}

impl Reading {
    /// Nanoseconds per word copied.
    pub fn ns_per_word(&self) -> f64 {
        self.nanos.max(1) as f64 / self.words.max(1) as f64
    }

    /// Words copied per millisecond.
    pub fn words_per_ms(&self) -> f64 {
        1e6 / self.ns_per_word()
    }
}

/// Why the count-up ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Two steps in a row gained less than [`KNEE_GAIN`].
    Knee,
    /// It reached the cap, the cores available less one.
    Cores,
    /// It reached its budget; the last step that gained is the knee.
    Budget,
    /// The sweep found no size where two threads beat one: the knee 1, V₀ the scratch size.
    NoBreakEven,
    /// Nothing to count: one core (the cap below 2).
    OneCore,
    /// The scratch heap refused an allocation (D.6's fallback applies).
    Refused,
}

impl Ended {
    /// The reason's name, for the diagnostics.
    pub fn name(self) -> &'static str {
        match self {
            Ended::Knee => "knee",
            Ended::Cores => "cores",
            Ended::Budget => "budget",
            Ended::NoBreakEven => "noBreakEven",
            Ended::OneCore => "oneCore",
            Ended::Refused => "refused",
        }
    }
}

/// What the count-up is to try on this machine (D.4, D.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountUpPlan {
    /// The thread counts after one, ascending, the last the cap.
    pub steps: Vec<usize>,
    /// The scratch heap's copy size in words, at most [`SCRATCH_WORDS`].
    pub scratch_words: usize,
    /// The wall time it may take.
    pub budget: Duration,
    /// The fewest threads its knee may say (D.6).
    pub floor: usize,
    /// The most threads it counts to (D.6: the cores available less one).
    pub cap: usize,
}

impl CountUpPlan {
    /// D.4's steps for a machine whose count is capped at `cap`: 2, 4 and 8, then `stride` more a
    /// step — a slice's cores on the Threadripper machines, 4 on the release machine —, the
    /// performance cores among them where the machine has some, and the cap last; the floor 1
    /// and the full budget and scratch size (D.6: the grids set the floor and cap later).
    pub fn for_machine(cap: usize, stride: usize, performance: Option<usize>) -> CountUpPlan {
        let stride = stride.max(1);
        let mut steps: Vec<usize> = [2, 4, 8].into_iter().filter(|&k| k < cap).collect();
        let mut k = 8 + stride;
        while k < cap {
            steps.push(k);
            k += stride;
        }
        if let Some(p) = performance.filter(|&p| p > 1 && p < cap) {
            steps.push(p);
        }
        if cap >= 2 {
            steps.push(cap);
        }
        steps.sort_unstable();
        steps.dedup();
        CountUpPlan {
            steps,
            scratch_words: SCRATCH_WORDS,
            budget: BUDGET,
            floor: 1,
            cap: cap.max(1),
        }
    }
}

/// The count-up's result (D.4): the knee and V₀ it chose, every reading, why it ended, its time
/// and the copy threads it kept.
#[derive(Clone, Debug, PartialEq)]
pub struct CountUp {
    /// The threads each collection copies with at most, the leader included: the last step that
    /// gained, held between the floor and the cap.
    pub knee: usize,
    /// V₀ in words: the smallest copy two threads did faster than one.
    pub break_even_words: usize,
    /// The sweep: each size's copy at one thread and at two.
    pub sweep: Vec<(Reading, Reading)>,
    /// The count-up's copies of the scratch size, one thread first.
    pub steps: Vec<Reading>,
    /// Why it ended.
    pub ended: Ended,
    /// Its wall time, the scratch heap's creation and the threads' included.
    pub elapsed: Duration,
    /// The copy threads it kept (`knee − 1`).
    pub threads: usize,
    /// The floor and cap it counted within (D.6).
    pub floor: usize,
    /// The cap.
    pub cap: usize,
}

impl CountUp {
    /// The count-up's time per word at `threads`: the reading of the most threads not above it,
    /// the one-thread step at least; `None` without a step.
    pub fn ns_per_word(&self, threads: usize) -> Option<f64> {
        self.steps
            .iter()
            .filter(|r| r.threads <= threads.max(1))
            .max_by_key(|r| r.threads)
            .or_else(|| self.steps.first())
            .map(Reading::ns_per_word)
    }
}

/// What the decision reads (a scratch heap, or the tests' synthetic timings).
pub(crate) trait Probe {
    /// Grows the scratch graph to at least `words` live words and copies it at `threads`;
    /// [`Ended::Refused`] when the scratch heap refuses an allocation, [`Ended::Budget`] when the
    /// budget runs out while the graph grows.
    fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended>;
    /// The wall time since the count-up began.
    fn elapsed(&self) -> Duration;
}

/// The count-up's decision over `probe` (D.4): the sweep for V₀, then the count-up for the knee,
/// within the budget, the knee held between the floor and the cap.
pub(crate) fn decide(plan: &CountUpPlan, probe: &mut impl Probe) -> CountUp {
    let mut result = CountUp::nothing(plan);
    let ended = if plan.cap < 2 {
        Ended::OneCore
    } else {
        match count(plan, probe, &mut result) {
            Ok(ended) | Err(ended) => ended,
        }
    };
    result.finished(ended, probe.elapsed())
}

/// The sweep and the count-up into `result`; why they ended — an error before the count-up's
/// first step, which leaves the knee 1.
fn count(plan: &CountUpPlan, probe: &mut impl Probe, result: &mut CountUp) -> Result<Ended, Ended> {
    let scratch = plan.scratch_words.max(SWEEP_FIRST_WORDS);
    // The doubling sweep for V₀.
    let mut words = SWEEP_FIRST_WORDS.min(scratch);
    let break_even = loop {
        if probe.elapsed() >= plan.budget {
            return Err(Ended::Budget);
        }
        // An untimed copy first touches the to-space's pages at this size, so that neither timed
        // copy pays first touch (the one-thread copy would, being the first into them).
        probe.copy(words, 2)?;
        let one = probe.copy(words, 1)?;
        let two = probe.copy(words, 2)?;
        result.sweep.push((one, two));
        if two.ns_per_word() < one.ns_per_word() * (1.0 - BREAK_EVEN_GAIN) {
            break words;
        }
        if words >= scratch {
            return Err(Ended::NoBreakEven);
        }
        words = (words * 2).min(scratch);
    };
    result.break_even_words = break_even;
    // The count-up for the knee: one untimed copy of the scratch size at two threads touches both
    // semispaces, then one thread and every step.
    if probe.elapsed() >= plan.budget {
        return Err(Ended::Budget);
    }
    probe.copy(scratch, 2)?;
    let base = probe.copy(scratch, 1)?;
    result.steps.push(base);
    let mut best = base.words_per_ms();
    let mut misses = 0;
    for &k in &plan.steps {
        if probe.elapsed() >= plan.budget {
            return Ok(Ended::Budget);
        }
        let reading = match probe.copy(scratch, k) {
            Ok(reading) => reading,
            Err(ended) => return Ok(ended),
        };
        result.steps.push(reading);
        if reading.words_per_ms() >= best * (1.0 + KNEE_GAIN) {
            result.knee = k;
            best = reading.words_per_ms();
            misses = 0;
        } else {
            misses += 1;
            if misses == 2 {
                return Ok(Ended::Knee);
            }
        }
    }
    Ok(Ended::Cores)
}

impl CountUp {
    /// No count yet: the knee 1, V₀ the scratch size, the plan's floor and cap.
    fn nothing(plan: &CountUpPlan) -> CountUp {
        CountUp {
            knee: 1,
            break_even_words: plan.scratch_words.max(SWEEP_FIRST_WORDS),
            sweep: Vec::new(),
            steps: Vec::new(),
            ended: Ended::NoBreakEven,
            elapsed: Duration::ZERO,
            threads: 0,
            floor: plan.floor.max(1),
            cap: plan.cap.max(1),
        }
    }

    /// Ended so after `elapsed`: the knee held between the floor and the cap (D.6), the knee's
    /// copy threads kept.
    fn finished(mut self, ended: Ended, elapsed: Duration) -> CountUp {
        self.ended = ended;
        self.knee = self.knee.clamp(self.floor, self.cap.max(self.floor));
        self.threads = self.knee - 1;
        self.elapsed = elapsed;
        self
    }
}

/// A pointer class of the scratch heap's own.
fn scratch_class(heap: &Heap) -> Option<ClassIndex> {
    heap.classes_mut()
        .define(ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 0,
            superclass: None,
            descriptor: None,
        })
        .ok()
}

/// The scratch heap and its graph (D.4).
struct Scratch {
    heap: Heap,
    roots: RootSet,
    class: ClassIndex,
    /// The live words allocated so far.
    live: usize,
    /// The objects allocated so far.
    objects: u64,
    /// The trees allocated so far.
    trees: u64,
    rng: u64,
    began: Instant,
    /// The count-up's budget, looked at while the graph grows.
    budget: Duration,
}

impl Scratch {
    fn next(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng % n
    }

    /// Allocates one object of `slots` slots, its first slots the `children`; the object is
    /// pushed onto the roots.
    fn object(&mut self, slots: usize) -> Result<Oop, Ended> {
        let worker = self.heap.worker();
        let object = self
            .heap
            .alloc(
                worker,
                &mut self.roots,
                AllocRequest::pointers(self.class, slots),
            )
            .map_err(|_| Ended::Refused)?;
        self.live += crate::space::HEADER_WORDS + slots;
        self.objects += 1;
        self.roots.push(object);
        Ok(object)
    }

    /// Allocates trees until the graph holds `words` live words (D.4's mix, a judgement): each
    /// tree [`TREE_LEAVES`] leaves of 2 to 8 slots, then level by level parents of 2 to 8 slots
    /// over them, up to one root; every fourth tree also holds, among its leaves, a page of 1 000
    /// slots referring to the trees made before (sharing). The trees' roots are the scratch
    /// heap's roots, so nothing allocated is garbage and the roots stay few and small; a node is
    /// linked only once allocated, its children read back from the roots, so a collection
    /// meanwhile would move nothing out from under it. The budget is looked at once a tree.
    fn grow(&mut self, words: usize) -> Result<(), Ended> {
        while self.live < words {
            if self.began.elapsed() >= self.budget {
                return Err(Ended::Budget);
            }
            let base = self.roots.len();
            self.trees += 1;
            if self.trees.is_multiple_of(4) && base > 0 {
                let page = self.object(PAGE_SLOTS)?;
                for i in 0..PAGE_SLOTS {
                    let at = self.next(base as u64) as usize;
                    self.heap.set_slot(page, i, self.roots[at]);
                }
            }
            for _ in 0..TREE_LEAVES {
                let slots = 2 + self.next(7) as usize;
                self.object(slots)?;
            }
            // Parents over the level `roots[base..]`, until one node is left.
            while self.roots.len() - base > 1 {
                let level = self.roots.len() - base;
                let mut at = 0;
                while at < level {
                    let slots = 2 + self.next(7) as usize;
                    let take = slots.min(level - at);
                    let parent = self.object(slots)?;
                    for i in 0..take {
                        self.heap.set_slot(parent, i, self.roots[base + at + i]);
                    }
                    at += take;
                }
                self.roots.drain(base..base + level);
            }
        }
        Ok(())
    }
}

/// The leaves of one tree of the scratch graph (D.4's mix, a judgement): with 2 to 8 slots a node,
/// a tree of about 320 objects and 17 KiB, so that 2 MiB holds about 120 trees, roots enough for
/// every thread to find work.
const TREE_LEAVES: usize = 256;

/// The slots of a page of the scratch graph (D.4: "a few pages of 1 000 slots").
const PAGE_SLOTS: usize = 1000;

impl Probe for Scratch {
    fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended> {
        self.grow(words)?;
        // ADR-032 B.4, D.4: a step's threads are created when the count-up reaches it, placed as
        // the pool says, after a round and never inside one.
        self.heap.shared().copiers.ensure(threads.saturating_sub(1));
        let mut roots = std::mem::take(&mut self.roots);
        self.heap.collect_at(&mut roots, threads);
        self.roots = roots;
        let stats: GcStats = self.heap.stats();
        Ok(Reading {
            threads,
            joined: stats.last_copy_threads as usize,
            words: stats.last_live_words,
            nanos: u64::try_from(stats.last_pause.as_nanos()).unwrap_or(u64::MAX),
        })
    }

    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }
}

/// The scratch heap's configuration: two semispaces of twice the scratch size, the threshold at
/// the reservation (its graph collects only when the count-up asks), a base of its own past the
/// default heap's two semispaces, and no copy thread but those the count-up creates.
fn scratch_config(plan: &CountUpPlan) -> HeapConfig {
    let words = 2 * plan.scratch_words.max(SWEEP_FIRST_WORDS) + (1 << 16);
    let default = HeapConfig::default();
    HeapConfig {
        base: default.base + 2 * SPACE_STRIDE,
        initial_words: words,
        max_words: words,
        copy_threads: plan.cap.max(1) as u32,
        copy_threads_at_live_words: usize::MAX,
        copy_break_even_words: 0,
        ..default
    }
}

/// Runs the count-up on a scratch heap whose copy threads are `pool`'s (ADR-032 D.4): creates
/// them step by step, placed as the pool says, keeps those of the knee and ends the others, and
/// records the result in the pool, where the session's heap reads it (D.5). The scratch heap is
/// dropped before this returns, so the session's heap can take the pool over
/// ([`CopyPool::lend`]).
pub fn count_up(pool: &CopyPool, plan: &CountUpPlan) -> CountUp {
    let began = Instant::now();
    let shared = crate::SharedHeap::try_with_copiers(scratch_config(plan), pool.shared().clone());
    let result = match shared.map(|shared| shared.attach(WorkerId(0))) {
        Ok(heap) => match scratch_class(&heap) {
            Some(class) => decide(
                plan,
                &mut Scratch {
                    heap,
                    roots: RootSet::new(),
                    class,
                    live: 0,
                    objects: 0,
                    trees: 0,
                    rng: 0x9E37_79B9_7F4A_7C15,
                    began,
                    budget: plan.budget,
                },
            ),
            None => CountUp::nothing(plan).finished(Ended::Refused, began.elapsed()),
        },
        Err(_) => CountUp::nothing(plan).finished(Ended::Refused, began.elapsed()),
    };
    pool.shared().retire_from(result.threads);
    let result = CountUp {
        elapsed: began.elapsed(),
        ..result
    };
    pool.shared().set_count_up(result.clone());
    result
}

/// What the observer found about one collection (D.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    /// Observed nanoseconds per live word over the count-up's at the threads that copied, per
    /// mille.
    pub(crate) slowdown_permille: u32,
    /// Whether at least 4 of the last 8 observed collections passed [`OBSERVER_FACTOR`] (never
    /// while it is `None`).
    pub(crate) mismatch: bool,
}

/// Observes one collection (D.5): a full collection over [`OBSERVED_LIVE_WORDS`] live, with a
/// count-up to compare with, is recorded in `stats` — its slowdown, the window of the last eight
/// — and answered; any other is not. Observation only: nothing it finds changes a setting.
pub(crate) fn observe(
    stats: &mut GcStats,
    count_up: Option<&CountUp>,
    cause: Cause,
    live_words: usize,
    pause: Duration,
    threads: usize,
) -> Option<Observation> {
    if cause != Cause::Full || live_words < OBSERVED_LIVE_WORDS {
        return None;
    }
    let predicted = count_up?.ns_per_word(threads)?;
    let observed = pause.as_nanos() as f64 / live_words as f64;
    let slowdown_permille = (observed / predicted * 1000.0).round().min(u32::MAX as f64) as u32;
    let over = OBSERVER_FACTOR.is_some_and(|factor| slowdown_permille > factor);
    stats.observed += 1;
    stats.last_slowdown_permille = slowdown_permille;
    stats.observed_window = stats.observed_window << 1 | u8::from(over);
    let mismatch = OBSERVER_FACTOR.is_some() && stats.observed_window.count_ones() >= 4;
    stats.copy_mismatch = mismatch;
    Some(Observation {
        slowdown_permille,
        mismatch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic timings: a fixed cost per copy, a cost per word shared by the threads up to a
    /// knee of `knee` threads, and a clock that advances by each copy's time and `overhead_ns`.
    struct Synthetic {
        fixed_ns: f64,
        ns_per_word: f64,
        knee: usize,
        overhead_ns: u64,
        clock_ns: u64,
        copies: Vec<(usize, usize)>,
        refuse_after: Option<usize>,
    }

    impl Synthetic {
        fn new(fixed_ns: f64, ns_per_word: f64, knee: usize) -> Synthetic {
            Synthetic {
                fixed_ns,
                ns_per_word,
                knee,
                overhead_ns: 0,
                clock_ns: 0,
                copies: Vec::new(),
                refuse_after: None,
            }
        }
    }

    impl Probe for Synthetic {
        fn copy(&mut self, words: usize, threads: usize) -> Result<Reading, Ended> {
            if self.refuse_after.is_some_and(|n| self.copies.len() >= n) {
                return Err(Ended::Refused);
            }
            self.copies.push((words, threads));
            let parallel = threads.min(self.knee) as f64;
            // Past the knee more threads cost a little.
            let past = threads.saturating_sub(self.knee) as f64 * 0.01;
            let nanos = (self.fixed_ns * threads as f64
                + words as f64 * self.ns_per_word / parallel * (1.0 + past))
                as u64;
            self.clock_ns += nanos + self.overhead_ns;
            Ok(Reading {
                threads,
                joined: threads,
                words: words as u64,
                nanos,
            })
        }

        fn elapsed(&self) -> Duration {
            Duration::from_nanos(self.clock_ns)
        }
    }

    fn plan(cap: usize) -> CountUpPlan {
        CountUpPlan::for_machine(cap, 4, Some(12))
    }

    #[test]
    fn each_collection_counts_from_the_live_words() {
        let v0 = SWEEP_FIRST_WORDS * 4;
        assert_eq!(
            per_collection_threads(15, 0, 1),
            15,
            "no break-even: the knee"
        );
        assert_eq!(
            per_collection_threads(15, v0, v0 - 1),
            1,
            "below V0: one thread"
        );
        assert_eq!(per_collection_threads(15, v0, v0), 1);
        assert_eq!(per_collection_threads(15, v0, 2 * v0 + 1), 2);
        assert_eq!(per_collection_threads(15, v0, 7 * v0), 7);
        assert_eq!(
            per_collection_threads(15, v0, 1000 * v0),
            15,
            "the knee at most"
        );
        assert_eq!(per_collection_threads(0, v0, 1000 * v0), 1);
    }

    #[test]
    fn the_release_machines_steps() {
        assert_eq!(plan(15).steps, vec![2, 4, 8, 12, 15]);
        // A Threadripper: 64 cores, eight slices of eight, no core types.
        let threadripper = CountUpPlan::for_machine(63, 8, None);
        assert_eq!(
            threadripper.steps,
            vec![2, 4, 8, 16, 24, 32, 40, 48, 56, 63]
        );
        assert_eq!(CountUpPlan::for_machine(3, 4, None).steps, vec![2, 3]);
        assert_eq!(
            CountUpPlan::for_machine(1, 4, None).steps,
            Vec::<usize>::new()
        );
    }

    #[test]
    fn the_knee_and_the_break_even_on_synthetic_timings() {
        // 2 µs a thread of fixed cost, 2.5 ns a word, linear to 8 threads.
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&plan(15), &mut probe);
        // 64 KiB: 8 192 words, one thread 22.5 µs, two 14.2 µs: two win by more than 10 %.
        assert_eq!(result.break_even_words, SWEEP_FIRST_WORDS);
        assert_eq!(result.sweep.len(), 1);
        // 1, 2, 4, 8 gain; 12 and 15 do not: the knee 8, ended by two steps without gain.
        assert_eq!(result.knee, 8);
        assert_eq!(result.ended, Ended::Knee);
        assert_eq!(result.threads, 7);
        let counted: Vec<usize> = result.steps.iter().map(|r| r.threads).collect();
        assert_eq!(counted, vec![1, 2, 4, 8, 12, 15]);
        assert!(result.ns_per_word(10).unwrap() < result.ns_per_word(1).unwrap() / 6.0);
    }

    #[test]
    fn a_larger_fixed_cost_moves_the_break_even_up() {
        // 60 µs a thread: two threads win only once a copy is long enough.
        let mut probe = Synthetic::new(60_000.0, 2.5, 16);
        let result = decide(&plan(15), &mut probe);
        let sizes: Vec<u64> = result.sweep.iter().map(|(one, _)| one.words).collect();
        assert!(sizes.len() > 1, "{sizes:?}");
        assert!(result.break_even_words > SWEEP_FIRST_WORDS);
        assert_eq!(result.break_even_words as u64, *sizes.last().unwrap());
    }

    #[test]
    fn no_break_even_counts_one_thread() {
        // A fixed cost so large that two threads never win at the scratch size.
        let mut probe = Synthetic::new(10_000_000.0, 2.5, 16);
        let result = decide(
            &CountUpPlan {
                budget: Duration::from_secs(3600),
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!(result.ended, Ended::NoBreakEven);
        assert_eq!((result.knee, result.threads), (1, 0));
        assert_eq!(result.break_even_words, SCRATCH_WORDS);
        assert_eq!(result.sweep.len(), 6, "64 KiB to 2 MiB");
        assert!(result.steps.is_empty());
    }

    #[test]
    fn the_budget_takes_the_last_step_reached() {
        // Every copy costs 0.7 ms more on the clock: the budget ends the count-up after the step
        // of two threads.
        let mut probe = Synthetic::new(2_000.0, 2.5, 16);
        probe.overhead_ns = 700_000;
        let result = decide(&plan(15), &mut probe);
        assert_eq!(result.ended, Ended::Budget);
        assert_eq!(result.knee, 2);
        assert!(result.elapsed >= BUDGET);
    }

    #[test]
    fn the_floor_and_the_cap_hold_the_knee() {
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        let held = decide(
            &CountUpPlan {
                floor: 15,
                ..plan(15)
            },
            &mut probe,
        );
        assert_eq!(
            held.knee, 15,
            "the floor (D.6: the grid's reading on the release machine)"
        );
        let mut probe = Synthetic::new(2_000.0, 2.5, 64);
        let capped = decide(&CountUpPlan::for_machine(6, 4, None), &mut probe);
        assert_eq!((capped.knee, capped.ended), (6, Ended::Cores));
    }

    #[test]
    fn one_core_and_a_refused_heap_count_nothing() {
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        let one = decide(&CountUpPlan::for_machine(1, 4, None), &mut probe);
        assert_eq!((one.knee, one.ended), (1, Ended::OneCore));
        assert!(probe.copies.is_empty());
        let mut probe = Synthetic::new(2_000.0, 2.5, 4);
        probe.refuse_after = Some(3);
        let refused = decide(&plan(15), &mut probe);
        assert_eq!((refused.knee, refused.ended), (1, Ended::Refused));
    }

    #[test]
    fn the_observer_compares_and_changes_nothing() {
        let mut probe = Synthetic::new(2_000.0, 2.5, 8);
        let result = decide(&plan(15), &mut probe);
        let mut stats = GcStats::default();
        let live = OBSERVED_LIVE_WORDS;
        let at8 = result.ns_per_word(8).unwrap();
        let pause = Duration::from_nanos((at8 * 3.0 * live as f64) as u64);
        let seen = observe(&mut stats, Some(&result), Cause::Full, live, pause, 8).unwrap();
        assert!((2990..=3010).contains(&seen.slowdown_permille), "{seen:?}");
        assert!(!seen.mismatch, "no factor yet (WS-P9.1 sets it)");
        assert_eq!((stats.observed, stats.copy_mismatch), (1, false));
        // Not observed: requested, below 64 MiB, or without a count-up.
        assert_eq!(
            observe(&mut stats, Some(&result), Cause::Requested, live, pause, 8),
            None
        );
        assert_eq!(
            observe(&mut stats, Some(&result), Cause::Full, live - 1, pause, 8),
            None
        );
        assert_eq!(observe(&mut stats, None, Cause::Full, live, pause, 8), None);
        assert_eq!(stats.observed, 1);
    }

    /// The real count-up on this machine (untimed: its bounds only): the knee within the floor
    /// and the cap, V₀ within the sweep's sizes, the copy threads kept those of the knee and placed
    /// as the pool says, the result in the pool.
    #[test]
    fn the_count_up_runs_on_a_scratch_heap() {
        let topology = mt_platform::topology();
        let cap = topology.cores().saturating_sub(1).max(1);
        let plan = CountUpPlan::for_machine(cap, 4, topology.performance_cores);
        let pool = CopyPool::new(Some(mt_platform::ThreadPlacement::new(
            &topology,
            mt_platform::Placement::Compact,
        )));
        let result = count_up(&pool, &plan);
        assert!((1..=cap).contains(&result.knee), "{result:?}");
        assert!((SWEEP_FIRST_WORDS..=SCRATCH_WORDS).contains(&result.break_even_words));
        assert_eq!(pool.threads(), result.knee - 1);
        assert_eq!(pool.count_up(), Some(&result));
        if let Some(first) = result.steps.first() {
            assert!(first.words >= SCRATCH_WORDS as u64 / 2, "{first:?}");
        }
        // The session's heap takes the pool's threads over.
        let heap = pool.lend(|| Heap::new(HeapConfig::default()));
        assert_eq!(heap.copy_threads_created(), result.knee - 1);
        drop(heap);
    }
}
