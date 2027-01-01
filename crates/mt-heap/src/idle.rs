//! The heap's part in the idle trigger (ADR-032 E.10; slice WS-K92, round GC0's M1): what the
//! trigger reads of the heap between two collections ([`IdleReading`],
//! [`SharedHeap::idle_reading`]), and the collection it asks for ([`Heap::collect_idle`]).
//!
//! The trigger itself — when the image is quiet, whether a collection is worthwhile and fits, once
//! a gap — is the scheduler's (`mt_sched::quiet`) and the executor's (`mt_interp::executor`); the
//! heap answers numbers and runs an ordinary stop. Nothing here is on the allocation path: the
//! reading is a handful of loads, and the rule's lock for the idle semispace's pages, read only
//! when the trigger decides.
//!
//! **The collection** is a requested one (E.4: kept out of the rate, its pause in ĉ and in D92's
//! share; B moves only through L), led by the idle worker that decided it, with the other workers
//! held idle or parked as at any stop of ADR-032 A.3; the memory backstop's is a requested
//! compaction (ADR-034 B.4, `RuntimeDiagnostics collectGarbageCompacting`'s), which gives the idle
//! semispace's pages back. Under the measuring build `gc-log` the first is recorded under the
//! cause `idle` (a `gc_log::Label`), the second under `compacting`, as every requested compaction.
//! Inside the round, after the collection and before the release, the caller's `inside` runs with
//! the world still stopped: the trigger reads there whether a process became runnable or a timer
//! passed during the stop — a process that waited for it, as at any stop.

use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::compact::Compaction;
use crate::gc::{Cause, Trigger};
use crate::handshake::RoundKind;
use crate::{Heap, Roots, SharedHeap};

/// What the idle trigger reads of the heap (ADR-032 E.10; [`SharedHeap::idle_reading`]): E.1's
/// inputs as they stand between two collections, in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleReading {
    /// L: the live words of the last copy, a collection's or the load's (the frozen region's
    /// words are in no copy and not here).
    pub live_words: usize,
    /// A: the words mutators carved since the last collection (or the load): the active
    /// semispace's top less the last copy's top, chunk-granular as the threshold counts them — a
    /// worker's first allocation after a collection carves a whole TLAB.
    pub carved_words: usize,
    /// The words allocated in those chunks, exactly: their tops as the workers published them
    /// (every idle worker publishes its TLAB's top as it waits, `Heap::idle`). What the trigger's
    /// worthwhile test reads, so that one small allocation, which carves a TLAB, is not a tenth of
    /// a small heap grown. Under `--low-latency` both counts add the words escaped or frozen in
    /// the local space since the last collection, which the heap rule counts as global at the
    /// escape (ADR-037 build notes 3; slice WS-Y3b).
    pub allocated_words: usize,
    /// B: the budget the rule placed above the last copy's live words (the logical threshold less
    /// L).
    pub budget_words: usize,
    /// The idle semispace's touched or planned words (E.3's marks): the memory the backstop's
    /// compaction gives back.
    pub idle_touched_words: usize,
    /// Whether a requested compaction compacts and gives the idle semispace back: every
    /// `--gc-compact` setting but `never`, where it copies (ADR-034 B.4).
    pub compacts: bool,
    /// The collections so far.
    pub collections: u64,
    /// The last collection's pause, whatever its cause.
    pub last_pause: Duration,
    /// The last collection's live words (0 before the first).
    pub last_live_words: u64,
    /// The threads a requested collection would copy with now, the leader included (the count in
    /// force and V₀'s rule; ADR-032 D.4): what the prediction's idle-copy default divides by
    /// before the first idle collection measures its rate.
    pub copy_threads: usize,
}

/// What an idle collection that ran answers ([`Heap::collect_idle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleCollected<R> {
    /// Its pause, as `GcStats::last_pause` reads it.
    pub pause: Duration,
    /// The words it copied (or a compaction's live words).
    pub live_words: u64,
    /// What `inside` answered.
    pub inside: R,
}

impl SharedHeap {
    /// What the idle trigger reads now (ADR-032 E.10; slice WS-K92): a few loads, the rule's lock
    /// for the idle semispace's marks and the statistics' lock — read by the one worker that
    /// decides a quiet gap, never on the allocation path. Outside a stop the numbers are a
    /// snapshot: a worker that carves meanwhile is a worker that turned busy, which the trigger
    /// reads first.
    pub fn idle_reading(&self) -> IdleReading {
        let live = self.live.load(Ordering::Acquire);
        let capacity = self.capacity.load(Ordering::Acquire);
        let threshold = self.threshold.load(Ordering::Acquire);
        // C.3: threshold = capacity + the last copy's tails, capacity = L + B, so the copy's top
        // t = L + tails; A = the top less t.
        let tails = threshold.saturating_sub(capacity);
        let top = live.saturating_add(tails);
        // ADR-037 (slice WS-Y3b): under `--low-latency` the words escaped and frozen since the
        // last stop are global words the heap rule counts at the escape (its threshold lowered by
        // them) though no global chunk holds them: counted here too, so that a quiet gap collects
        // them rather than the threshold in a request (W1: no idle stop under the switch before).
        let debited = self.local_debited();
        let carved = self.used_words().saturating_sub(top) + debited;
        // The chunks mutators carved since: those at or above the copy's top.
        let allocated = mt_core::sync::lock(&self.chunks)
            .chunks
            .iter()
            .filter(|chunk| chunk.start >= top)
            .map(|chunk| chunk.top.saturating_sub(chunk.start))
            .sum::<usize>()
            + debited;
        let stats = self.stats();
        IdleReading {
            live_words: live,
            carved_words: carved,
            allocated_words: allocated,
            budget_words: capacity.saturating_sub(live),
            idle_touched_words: self.idle_touched_words(),
            compacts: self.compaction() != Compaction::Never,
            collections: self.collections(),
            last_pause: stats.last_pause,
            last_live_words: stats.last_live_words,
            copy_threads: self.collection_threads(Cause::Requested),
        }
    }
}

impl Heap {
    /// [`SharedHeap::idle_reading`] with this worker's TLAB published first, so that its own words
    /// are counted exactly as every idle worker's are.
    pub fn idle_reading(&self) -> IdleReading {
        self.publish_tlab();
        self.shared.idle_reading()
    }

    /// The idle trigger's collection (ADR-032 E.10; slice WS-K92), led by this worker as
    /// [`Heap::collect`] is — an ordinary stop of A.3, the other workers held idle or parked —:
    /// a requested collection, or with `compacting` a requested compaction that gives the idle
    /// semispace's pages back (the memory backstop; [`Heap::collect_compacting`]'s, which copies
    /// under `--gc-compact never`). `inside` runs inside the round once the collection is done,
    /// the world still stopped, with the heap's shared state, and answers whether a process waited
    /// for the stop; the measuring build `gc-log` records the collection under the cause `idle`
    /// with `predicted` and that answer. `None` when another worker's round came first (this worker
    /// parked through it, a collection or a quiescence): the trigger then gives up, the image
    /// having just stopped, rather than collect again at once (the review's nit 4). Waiting to
    /// lead is a GC point, as for every collection.
    pub fn collect_idle(
        &mut self,
        roots: &mut [&mut dyn Roots],
        compacting: bool,
        predicted: Duration,
        inside: impl FnOnce(&SharedHeap) -> bool,
    ) -> Option<IdleCollected<bool>> {
        // The measuring build `gc-log` records the collection under `idle` (ADR-031 I.1); a
        // requested compaction is recorded as `compacting` whatever the label.
        #[cfg(feature = "gc-log")]
        let _label = crate::gc_log::Label::set("idle");
        #[cfg(not(feature = "gc-log"))]
        let _ = predicted;
        // Slice WS-E11: counted under the idle trigger's own triggers, the backstop's apart.
        let (cause, trigger) = if compacting {
            (Cause::Compacting, Trigger::Backstop)
        } else {
            (Cause::Requested, Trigger::Idle)
        };
        let mut answer = None;
        let led = self.lead_as(roots, RoundKind::Collect, cause, trigger, 0, |heap, _| {
            let shared = &heap.shared;
            let waited = inside(shared);
            #[cfg(feature = "gc-log")]
            crate::gc_log::amend_idle(
                u64::try_from(predicted.as_nanos()).unwrap_or(u64::MAX),
                waited,
            );
            let stats = shared.stats();
            answer = Some(IdleCollected {
                pause: stats.last_pause,
                live_words: stats.last_live_words,
                inside: waited,
            });
        });
        if !led {
            self.needs_no_round();
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{Branch, ClassIndex, Format, Oop};

    use super::*;
    use crate::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    fn heap_of(config: HeapConfig) -> (Heap, ClassIndex) {
        let heap = Heap::new(config);
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        (heap, class)
    }

    fn alloc(heap: &mut Heap, class: ClassIndex, roots: &mut RootSet, slots: usize, keep: bool) {
        let w = heap.worker();
        let o = heap
            .alloc(w, roots, AllocRequest::pointers(class, slots))
            .unwrap();
        if keep {
            roots.push(o);
        }
    }

    /// The reading's A counts the words carved since the last collection and starts afresh after
    /// an idle collection, whose pause and live words `inside` reads from the statistics; B is
    /// the logical threshold less L; the collection is a requested one (E.4), counted.
    #[test]
    fn the_reading_counts_the_words_carved_since_the_last_collection() {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let first = heap.idle_reading();
        for i in 0..100 {
            alloc(&mut heap, class, &mut roots, 30, i % 4 == 0);
        }
        let after = heap.idle_reading();
        assert!(
            after.carved_words >= first.carved_words + 100 * 30,
            "{first:?} then {after:?}"
        );
        let words = heap.object_words(roots[0]);
        assert_eq!(
            after.allocated_words,
            first.allocated_words + 100 * words,
            "exactly the words allocated: {first:?} then {after:?}"
        );
        assert!(after.allocated_words <= after.carved_words);
        assert_eq!(
            after.budget_words,
            heap.shared()
                .capacity_words()
                .saturating_sub(after.live_words)
        );
        let ran = heap
            .collect_idle(
                &mut [&mut roots],
                false,
                Duration::from_micros(1),
                |shared| {
                    // Inside the round: this collection is the last the statistics hold.
                    shared.stats().collections == after.collections + 1
                },
            )
            .expect("no other round came first");
        assert!(ran.inside, "inside ran after the collection, in the round");
        let collected = heap.idle_reading();
        assert_eq!(collected.collections, after.collections + 1);
        assert_eq!(collected.carved_words, 0, "{collected:?}");
        assert_eq!(collected.allocated_words, 0, "{collected:?}");
        assert_eq!(collected.last_pause, ran.pause);
        assert_eq!(collected.last_live_words, ran.live_words);
        assert_eq!(collected.live_words as u64, ran.live_words);
        assert!(collected.copy_threads >= 1);
        // The measuring build `gc-log` records it under `idle`, with its prediction and whether a
        // process waited (the review's S2).
        #[cfg(feature = "gc-log")]
        assert!(
            crate::gc_log::records()
                .iter()
                .any(|r| r.cause == "idle" && r.idle == Some((1_000, true))),
            "the idle collection's record"
        );
        assert_eq!(heap.stats().compactions, 0, "a copy");
        // Slice WS-E11: counted under the idle trigger, not as a request.
        let counts = heap.collection_counts();
        assert_eq!(counts.by_trigger[Trigger::Idle as usize], 1);
        assert_eq!(counts.by_trigger[Trigger::Requested as usize], 0);
        for (i, &o) in roots.iter().enumerate() {
            assert_eq!(heap.len(o), 30, "survivor {i}");
        }
    }

    /// The backstop's compaction gives the idle semispace's pages back (ADR-034 B.4), which the
    /// reading sees; under `never` it copies, which the reading says first (`compacts`).
    #[test]
    fn the_backstops_compaction_gives_the_idle_semispace_back() {
        for compaction in [Compaction::Auto, Compaction::Never] {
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
            let reading = heap.idle_reading();
            assert_eq!(reading.compacts, compaction != Compaction::Never);
            let before = heap.stats();
            let counted = heap.collection_counts();
            assert!(
                heap.collect_idle(&mut [&mut roots], true, Duration::ZERO, |_| false)
                    .is_some()
            );
            let after = heap.stats();
            assert_eq!(after.collections, before.collections + 1);
            // Slice WS-E11: the backstop's own trigger, a copy under never too.
            let backstop = Trigger::Backstop as usize;
            assert_eq!(
                heap.collection_counts().by_trigger[backstop],
                counted.by_trigger[backstop] + 1
            );
            if compaction == Compaction::Never {
                assert_eq!(after.compactions, before.compactions, "a copy under never");
                continue;
            }
            assert_eq!(after.compactions, before.compactions + 1);
            assert!(reading.idle_touched_words > 0, "{reading:?}");
            assert_eq!(heap.idle_reading().idle_touched_words, 0);
            for (i, &o) in roots.iter().enumerate() {
                assert_eq!(heap.len(o), 30, "survivor {i}");
            }
        }
    }

    /// Slice WS-E11 (ADR-032 E, E.10; the counters' plan's group C): every collection counts once
    /// under what asked for it — the threshold, a request (a compacting one too), the idle
    /// trigger, its backstop, a save, the local space's stop — and once in its pause's bucket, at
    /// its end, so that both sum to the collections; a quiescence counts nothing.
    #[test]
    fn every_collection_counts_once_by_trigger_and_by_pause() {
        let (mut heap, class) = heap_of(HeapConfig {
            initial_words: 1 << 12,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        for i in 0..4_000 {
            alloc(&mut heap, class, &mut roots, 30, i % 64 == 0);
        }
        let full = heap.stats();
        let counted = heap.collection_counts();
        assert!(
            counted.by_trigger[Trigger::Threshold as usize] >= 1,
            "a full space collected: {counted:?}"
        );
        heap.collect(&mut [&mut roots]);
        heap.collect_compacting(&mut [&mut roots]);
        heap.collect_for_local_space(&mut [&mut roots]);
        assert!(
            heap.collect_idle(&mut [&mut roots], false, Duration::ZERO, |_| false)
                .is_some()
        );
        assert!(
            heap.collect_idle(&mut [&mut roots], true, Duration::ZERO, |_| false)
                .is_some()
        );
        heap.save(&mut [&mut roots], &crate::ImageMeta::default())
            .unwrap();
        heap.quiesce(&mut [&mut roots], |_, _| ());
        let after = heap.stats();
        let counts = heap.collection_counts();
        let by = |t: Trigger| counts.by_trigger[t as usize] - counted.by_trigger[t as usize];
        assert_eq!(by(Trigger::Requested), 2, "collect and collect_compacting");
        assert_eq!(by(Trigger::LocalSpaceFull), 1);
        assert_eq!(by(Trigger::Idle), 1);
        assert_eq!(by(Trigger::Backstop), 1);
        assert_eq!(by(Trigger::Save), 1);
        assert_eq!(counts.by_trigger.iter().sum::<u64>(), after.collections);
        assert_eq!(counts.pause_buckets.iter().sum::<u64>(), after.collections);
        assert_eq!(
            after.collections,
            full.collections + 6,
            "the quiescence collects nothing"
        );
        // The buckets' bounds: below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms and more.
        for (micros, bucket) in [
            (0, 0),
            (999, 0),
            (1_000, 1),
            (9_999, 1),
            (10_000, 2),
            (49_999, 2),
            (50_000, 3),
            (99_999, 3),
            (100_000, 4),
            (5_000_000, 4),
        ] {
            assert_eq!(
                Trigger::bucket(Duration::from_micros(micros)),
                bucket,
                "{micros} us"
            );
        }
    }
}
