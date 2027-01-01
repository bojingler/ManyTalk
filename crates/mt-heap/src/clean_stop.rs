//! **A stop of the world in which no worker is inside an operation** (§28.3; slice WS-LY1; ADR-011
//! A.2 as amended). A worker may park inside one, where it waits to lead a collection for an
//! allocation, say, with a length, a slot number or the place of a word in a local of Rust's. A stop
//! that moves objects doesn't mind, for what moves is traced; one that gives instances another shape
//! (`crate::reshape`) would leave such a number wrong, and nothing would notice. So every park says
//! where it stands (`handshake::Place`), and [`Heap::stop_world_clean`] takes only a stop in which
//! all others stand between two instructions.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::handshake::{Backoff, Place, WorkerSlot};
use crate::{ATTN_GATE, ATTN_STOP, Heap, Roots, SharedHeap, WorldStop};

/// How long a worker stays at the gate without a round: no stop may depend on it, should the asker
/// wait for something that a worker at the gate has yet to do.
const GATE: Duration = Duration::from_millis(10);

/// A worker that waits for a clean stop after a round in vain, until this is dropped.
struct Asking(Arc<SharedHeap>);

impl Asking {
    fn of(shared: &Arc<SharedHeap>) -> Asking {
        shared.handshake.asks();
        Asking(Arc::clone(shared))
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.handshake.has_got();
    }
}

impl Heap {
    /// The executor's safepoint (ADR-011 A.2): [`safepoint`](Self::safepoint) for a worker that
    /// stands between two instructions of the process it runs, with nothing of an operation left
    /// in a local. The one park that a clean stop accepts; a primitive's own safepoint is no such
    /// place. While a worker asks for a clean stop ([`ATTN_GATE`]) this one stays here.
    pub fn safepoint_between(&mut self, roots: &mut [&mut dyn Roots]) {
        self.may_stop();
        self.park_if_requested(roots, Place::Between);
        if self.attention() & ATTN_GATE != 0 {
            self.stay_at_the_gate(roots);
        }
    }

    /// Stays between two instructions, parking through the rounds that come, until nobody asks for a
    /// clean stop any more.
    #[cold]
    fn stay_at_the_gate(&mut self, roots: &mut [&mut dyn Roots]) {
        let mut until = Instant::now() + GATE;
        let mut backoff = Backoff::new();
        while self.shared.handshake.is_asked()
            && self.attention() & ATTN_STOP == 0
            && Instant::now() < until
        {
            if self.park_if_requested(roots, Place::Between) {
                until = Instant::now() + GATE;
                backoff.reset();
            } else {
                backoff.snooze();
            }
        }
        self.slot.leave_the_gate();
    }

    /// [`stop_world`](Self::stop_world) with every other worker between two instructions, in a
    /// managed wait ([`idle`](Self::idle)) or itself waiting here (§28.3; ADR-011 A.2 as amended):
    /// no length, slot number or place of a word lies in a local of theirs.
    ///
    /// A round that finds a worker inside an operation — it waits to lead a collection for an
    /// allocation, say — is released and another one opened. Meanwhile that worker goes on to the end
    /// of its operation, and every other stays where it is, or stops at its next place between two
    /// instructions ([`ATTN_GATE`]): so each does one more operation at most, however many there
    /// are.
    ///
    /// Whoever waits here counts as clean, or each asker would cost the other ones rounds. So what
    /// the caller prepared before the stop may be out of date in it, and has to be checked
    /// ([`ReshapePlan::still_holds`](mt_core::reshape::ReshapePlan::still_holds)). A GC point.
    pub fn stop_world_clean(&mut self, roots: &mut [&mut dyn Roots]) -> WorldStop<'_> {
        self.may_stop();
        let mut rounds = 0;
        let mut asking = None;
        let (epoch, slots, others) = loop {
            self.take_lead(roots, Place::Between);
            // ADR-032 E.3 (M2): a collection may follow, and the room's test commits and gives back
            // pages. What this leaves undone, the next copy touches by itself.
            self.shared.copiers.background().cancel_and_join();
            let (epoch, slots, others) = self.open_stop();
            rounds += 1;
            let stopped = stopped(&slots, &others);
            if stopped.iter().all(|slot| slot.is_between()) {
                drop(stopped);
                break (epoch, slots, others);
            }
            asking.get_or_insert_with(|| Asking::of(&self.shared));
            stopped.iter().for_each(|slot| slot.send_to_the_gate());
            self.shared.handshake.close(epoch, &stopped);
            self.let_others_on(roots, rounds);
        };
        drop(asking);
        WorldStop::new(self, epoch, slots, others, rounds)
    }

    /// After the release of a stop that wasn't clean, the `rounds`-th: gives the workers that stood
    /// inside an operation the time to lead what they wait for or to finish. Until a round of
    /// another worker has passed, or for 50 µs, doubled with each round up to 1.6 ms.
    fn let_others_on(&mut self, roots: &mut [&mut dyn Roots], rounds: u32) {
        let until = Instant::now() + Duration::from_micros(50 << (rounds - 1).min(5));
        let mut backoff = Backoff::new();
        while Instant::now() < until {
            if self.park_if_requested(roots, Place::Between) {
                return;
            }
            backoff.snooze();
        }
    }
}

/// The slots of the workers `others`.
pub(crate) fn stopped<'s>(slots: &'s [Arc<WorkerSlot>], others: &[u32]) -> Vec<&'s WorkerSlot> {
    slots
        .iter()
        .map(|slot| &**slot)
        .filter(|slot| others.contains(&slot.id()))
        .collect()
}

impl WorldStop<'_> {
    /// How many rounds [`Heap::stop_world_clean`] opened for this stop, 0 for a stop that didn't
    /// ask for a clean one.
    pub fn rounds(&self) -> u32 {
        self.clean
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use mt_core::WorkerId;

    use super::*;
    use crate::{HeapConfig, RootSet};

    /// A second worker that parks where `inside` says until a stop begins that it may not hold up.
    fn other_worker(
        heap: &Heap,
        inside: impl Fn(u32) -> bool + Send + 'static,
        done: &Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<u32> {
        let mut other = heap.shared().attach(WorkerId(1));
        let done = Arc::clone(done);
        std::thread::spawn(move || {
            let (mut roots, mut stops) = (RootSet::new(), 0);
            while !done.load(Ordering::Acquire) {
                if other.attention() & crate::ATTN_SAFEPOINT != 0 {
                    if inside(stops) {
                        other.safepoint(&mut [&mut roots]);
                    } else {
                        other.safepoint_between(&mut [&mut roots]);
                    }
                    stops += 1;
                }
                std::hint::spin_loop();
            }
            stops
        })
    }

    /// A clean stop does not begin while a worker stands inside an operation: it lets it go on, as
    /// often as it takes. An ordinary stop takes it as it is.
    #[test]
    fn a_clean_stop_waits_until_no_worker_is_inside_an_operation() {
        for inside in [0, 1, 5] {
            let mut heap = Heap::new(HeapConfig {
                workers: 2,
                ..HeapConfig::default()
            });
            let done = Arc::new(AtomicBool::new(false));
            let other = other_worker(&heap, move |stops| stops < inside, &done);
            let mut roots = RootSet::new();
            assert_eq!(
                heap.stop_world_clean(&mut [&mut roots]).rounds(),
                inside + 1
            );
            assert_eq!(heap.stop_world(&mut [&mut roots]).rounds(), 0);
            done.store(true, Ordering::Release);
            assert_eq!(other.join().unwrap(), inside + 2);
            assert_eq!(heap.epoch(), u64::from(inside + 2));
        }
    }

    /// A worker that waits to lead a collection for an allocation is inside an operation.
    #[test]
    fn a_worker_that_waits_to_collect_is_let_collect_first() {
        let mut heap = Heap::new(HeapConfig {
            workers: 2,
            ..HeapConfig::default()
        });
        let mut other = heap.shared().attach(WorkerId(1));
        let (leads, waits) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let worker = {
            let (leads, waits) = (Arc::clone(&leads), Arc::clone(&waits));
            std::thread::spawn(move || {
                while !leads.load(Ordering::Acquire) {
                    std::hint::spin_loop();
                }
                waits.store(true, Ordering::Release);
                other.collect(&mut [&mut RootSet::new()]);
                other.idle(&mut [], || {});
            })
        };
        let mut roots = RootSet::new();
        // This worker has the lead while the other begins to wait for it, and then asks for a clean
        // stop through the front door: the collection comes first.
        heap.take_lead(&mut [&mut roots], Place::Between);
        leads.store(true, Ordering::Release);
        while !waits.load(Ordering::Acquire) {
            std::hint::spin_loop();
        }
        let (epoch, slots, others) = heap.open_stop();
        let slot = slots.iter().find(|s| others.contains(&s.id())).unwrap();
        assert!(!slot.is_between(), "it parked in its wait to lead");
        heap.shared.handshake.close(epoch, &[&**slot]);
        let stop = heap.stop_world_clean(&mut [&mut roots]);
        assert_eq!(stop.stats().collections, 1, "{} rounds", stop.rounds());
        drop(stop);
        worker.join().unwrap();
    }

    /// A worker that waits for a clean stop sends no other asker's away, though it waits for the lead
    /// as a collecting one does.
    #[test]
    fn a_worker_that_waits_for_a_clean_stop_counts_as_between() {
        let mut heap = Heap::new(HeapConfig {
            workers: 2,
            ..HeapConfig::default()
        });
        let mut other = heap.shared().attach(WorkerId(1));
        let mut roots = RootSet::new();
        heap.take_lead(&mut [&mut roots], Place::Between);
        // The lead is taken, so this one's first place to park is its wait for it.
        let worker = std::thread::spawn(move || {
            drop(other.stop_world_clean(&mut [&mut RootSet::new()]));
            other.idle(&mut [], || {});
        });
        let (epoch, slots, others) = heap.open_stop();
        let slot = slots.iter().find(|s| others.contains(&s.id())).unwrap();
        let between = slot.is_between();
        heap.shared.handshake.close(epoch, &[&**slot]);
        heap.idle(&mut [&mut roots], || worker.join().unwrap());
        assert!(between, "an asker sends another one's stop away");
    }

    /// Two workers that ask for clean stops at once, a thousand each, beside one that collects all the
    /// time: each gets them all, in a few rounds each. That one is inside an operation nearly always:
    /// without the gate a stop found it outside by chance, after thousands of rounds.
    #[test]
    fn two_askers_of_a_clean_stop_do_not_send_each_other_away() {
        const STOPS: u32 = 1_000;
        let heap = Heap::new(HeapConfig {
            workers: 3,
            ..HeapConfig::default()
        });
        let asking = Arc::new(AtomicU32::new(2));
        let rounds = Arc::new(AtomicU32::new(0));
        let collector = {
            let (mut other, asking) = (heap.shared().attach(WorkerId(2)), Arc::clone(&asking));
            std::thread::spawn(move || {
                while asking.load(Ordering::Acquire) > 0 {
                    other.collect(&mut [&mut RootSet::new()]);
                    other.safepoint_between(&mut [&mut RootSet::new()]);
                }
            })
        };
        let second = heap.shared().attach(WorkerId(1));
        let askers = [heap, second].map(|mut heap| {
            let (asking, rounds) = (Arc::clone(&asking), Arc::clone(&rounds));
            std::thread::spawn(move || {
                for _ in 0..STOPS {
                    let stop = heap.stop_world_clean(&mut [&mut RootSet::new()]);
                    rounds.fetch_add(stop.rounds(), Ordering::Relaxed);
                }
                // Gone before the join: a stop waits for every worker that is there.
                drop(heap);
                asking.fetch_sub(1, Ordering::AcqRel);
            })
        });
        for asker in askers {
            asker.join().unwrap();
        }
        collector.join().unwrap();
        let rounds = rounds.load(Ordering::Relaxed);
        assert!(rounds >= 2 * STOPS);
        assert!(
            rounds < 5 * 2 * STOPS,
            "{rounds} rounds for {} stops",
            2 * STOPS
        );
    }
}
