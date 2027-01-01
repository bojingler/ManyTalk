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

/// How long an asker waits until all others stand at the gate before it opens the gate for a step, for
/// an operation may wait for something that a worker there has yet to do: at first, and at the
/// longest after that, unless an [`OF_ALL`]th of all its waiting is more.
const PATIENCE: [Duration; 2] = [Duration::from_millis(10), Duration::from_millis(80)];
const OF_ALL: u32 = 8;

/// The waiting of an asker until all others stand at the gate, without the time of their rounds.
///
/// **It has an end**, provided that every operation has one. After an opening each worker does one more
/// operation. If the patience had a longest value, workers whose operations take longer could take
/// turns for ever: one begins its next at an opening while the other is still inside its own. But the
/// patience grows with the waiting. Once it is longer than the longest operation, all of them
/// come to the gate before the next opening: after eight to ten times that length for one asker.
/// Where several ask at once, the openings of each let everybody go on, so it takes longer with each
/// asker more: about 20 operations for two, and some 39 for eight by a simulation. An operation that
/// waits for many steps of a worker at the gate gets one step at each opening.
struct Patience {
    step: Duration,
    left: Duration,
    waited: Duration,
}

impl Patience {
    fn new() -> Patience {
        Patience {
            step: PATIENCE[0],
            left: PATIENCE[0],
            waited: Duration::ZERO,
        }
    }

    /// `time` more was waited. Whether the gate is to be opened.
    fn ends_after(&mut self, time: Duration) -> bool {
        self.waited += time;
        self.left = self.left.saturating_sub(time);
        if !self.left.is_zero() {
            return false;
        }
        self.step = (self.step * 2).min(PATIENCE[1]);
        self.left = self.step.max(self.waited / OF_ALL);
        true
    }
}

/// A worker that waits for a clean stop and didn't get the first round, or got it in vain, until this is dropped. It counts as one
/// at the gate: two of them don't wait for each other.
struct Asking(Arc<SharedHeap>, Arc<WorkerSlot>);

impl Asking {
    fn of(heap: &Heap) -> Asking {
        heap.slot.asks_at_the_gate();
        heap.shared.handshake.asks();
        Asking(Arc::clone(&heap.shared), Arc::clone(&heap.slot))
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.handshake.has_got();
        self.1.leave_the_gate();
    }
}

/// The gate asked for beyond one stop ([`Heap::hold_the_gate`]), until this is dropped.
pub struct HeldGate {
    shared: Arc<SharedHeap>,
    /// How often the gate had been opened when this was asked for.
    openings: u64,
}

impl HeldGate {
    /// How many operations the other workers can have begun or ended, at most, since this was asked for: each of
    /// them the one on its way to the gate, and one more for each opening.
    pub fn operations_of_others(&self, heap: &Heap) -> u64 {
        let others = self.shared.slots().len().saturating_sub(1) as u64;
        let opened = self.shared.handshake.openings() - self.openings;
        debug_assert!(heap.worker.0 as usize <= others as usize);
        others * (1 + opened)
    }

    /// Sends every worker but `heap`'s to the gate, once more before each preparation: one that was
    /// leaving it while the gate was asked for has cleared its own bit and runs on.
    pub fn send_the_others(&self, heap: &Heap) {
        let slots = self.shared.slots();
        let others = slots.iter().filter(|slot| slot.id() != heap.worker.0);
        others.for_each(|slot| slot.send_to_the_gate());
    }
}

impl Drop for HeldGate {
    fn drop(&mut self) {
        self.shared.handshake.has_got();
    }
}

impl Heap {
    /// Sends every other worker to the gate, where it stays until the answer is dropped, also between two
    /// clean stops of this one's: for an asker that found in its stop that what it had prepared is out of
    /// date, and prepares it again. Otherwise the others could change as much meanwhile as before,
    /// and it would be a matter of luck when this ends. Until then this worker must wait for nobody but by
    /// a stop: nothing opens the gate for it.
    pub fn hold_the_gate(&self) -> HeldGate {
        self.shared.handshake.asks();
        let gate = HeldGate {
            shared: Arc::clone(&self.shared),
            openings: self.shared.handshake.openings(),
        };
        gate.send_the_others(self);
        gate
    }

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
    /// clean stop any more, or until an asker opens the gate for a step
    /// ([`lead_from_the_gate`](Self::lead_from_the_gate)). A stay has no clock of its own: a worker that left
    /// after so many milliseconds would be inside its next operation when the last of the others came,
    /// and where their operations take longer than that, a clean stop would never come.
    #[cold]
    fn stay_at_the_gate(&mut self, roots: &mut [&mut dyn Roots]) {
        let openings = self.shared.handshake.openings();
        self.slot.come_to_the_gate(openings);
        let mut backoff = Backoff::new();
        while self.shared.handshake.is_asked()
            && self.attention() & ATTN_STOP == 0
            && self.shared.handshake.openings() == openings
        {
            if self.park_if_requested(roots, Place::Between) {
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
    /// Where no other worker leads, the first round is opened at once. If it finds a worker inside an
    /// operation — one waits to lead a collection for an allocation, say —, it is released. That worker goes
    /// on to the end of its operation, every other stays where it is or stops at its next place between
    /// two instructions ([`ATTN_GATE`]), and once all stand there, the next round is opened. So each does one
    /// more operation at most, however many they are and however long it takes, and a stop seldom needs a
    /// third round: where a worker came out of a managed wait meanwhile, or another asker opened
    /// the gate.
    ///
    /// Where another worker leads, nobody is waited for but at the gate either. A worker that collects without pause has
    /// its next round before one that slept through the last is awake, and would be ahead of it again and
    /// again.
    ///
    /// Whoever waits here counts as clean, or each asker would cost the other ones rounds. So what
    /// the caller prepared before the stop may be out of date in it, and has to be checked
    /// ([`ReshapePlan::still_holds`](mt_core::reshape::ReshapePlan::still_holds)). A GC point.
    pub fn stop_world_clean(&mut self, roots: &mut [&mut dyn Roots]) -> WorldStop<'_> {
        self.may_stop();
        let mut rounds = 0;
        let mut asking = None;
        let mut patience = Patience::new();
        let mut leads = self.try_lead();
        let (epoch, slots, others) = loop {
            if !leads {
                asking.get_or_insert_with(|| Asking::of(self));
                self.lead_from_the_gate(roots, &mut patience);
            }
            leads = false;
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
            asking.get_or_insert_with(|| Asking::of(self));
            stopped.iter().for_each(|slot| slot.send_to_the_gate());
            self.shared.handshake.close(epoch, &stopped);
        };
        drop(asking);
        WorldStop::new(self, epoch, slots, others, rounds)
    }

    /// Waits until every other worker stands at the gate, parking through their rounds, and takes the lead
    /// then. An operation that isn't over after `patience` may wait for something that a worker at the
    /// gate has yet to do, so the gate is opened for a step.
    fn lead_from_the_gate(&mut self, roots: &mut [&mut dyn Roots], patience: &mut Patience) {
        let slots = self.shared.slots();
        let me = self.worker.0;
        let mut since = Instant::now();
        let mut backoff = Backoff::new();
        loop {
            let openings = self.shared.handshake.openings();
            let mut all = true;
            for slot in slots.iter().filter(|slot| slot.id() != me) {
                // Not only the workers that a round stopped: one that has come out of a managed
                // wait since is sent there as well.
                if !slot.is_at_the_gate(openings) {
                    slot.send_to_the_gate();
                    all = false;
                }
            }
            // Another asker may lead.
            if all && self.try_lead() {
                return;
            }
            if self.park_if_requested(roots, Place::Between) {
                backoff.reset();
                since = Instant::now();
                continue;
            }
            backoff.snooze();
            let now = Instant::now();
            let waited = now - since;
            // Where a test lets one thread run at a time, none of them is late.
            #[cfg(test)]
            let waited = if crate::handshake::lets_one_run_at_a_time() {
                std::time::Duration::ZERO
            } else {
                waited
            };
            if patience.ends_after(waited) {
                self.shared.handshake.open_the_gate();
            }
            since = now;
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

    /// A second worker that stands inside an operation for the first `inside` times that somebody asks
    /// for its attention, and between two from then on.
    fn other_worker(
        heap: &Heap,
        inside: u32,
        done: &Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<()> {
        let mut other = heap.shared().attach(WorkerId(1));
        let done = Arc::clone(done);
        std::thread::spawn(move || {
            let (mut roots, mut asked) = (RootSet::new(), 0);
            while !done.load(Ordering::Acquire) {
                if other.attention() != 0 {
                    if asked < inside {
                        other.safepoint(&mut [&mut roots]);
                    } else {
                        other.safepoint_between(&mut [&mut roots]);
                    }
                    asked += 1;
                }
                std::hint::spin_loop();
            }
        })
    }

    /// A clean stop does not begin while a worker stands inside an operation: it lets it go on, and
    /// opens its second round when the operation is over, however long it takes. An ordinary stop takes
    /// it as it is.
    #[test]
    fn a_clean_stop_waits_until_no_worker_is_inside_an_operation() {
        for (inside, rounds) in [(0, 1), (1, 2), (5, 2), (5_000, 2)] {
            let mut heap = Heap::new(HeapConfig {
                workers: 2,
                ..HeapConfig::default()
            });
            let done = Arc::new(AtomicBool::new(false));
            let other = other_worker(&heap, inside, &done);
            let mut roots = RootSet::new();
            assert_eq!(heap.stop_world_clean(&mut [&mut roots]).rounds(), rounds);
            assert_eq!(heap.stop_world(&mut [&mut roots]).rounds(), 0);
            assert_eq!(heap.epoch(), u64::from(rounds + 1));
            done.store(true, Ordering::Release);
            other.join().unwrap();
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

    /// A worker inside an operation waits for one that the gate keeps: that one comes on all the same, a
    /// step at a time, and the stop after them. Where each round made the stay longer, neither did.
    #[test]
    fn an_operation_that_waits_for_a_worker_at_the_gate_ends() {
        const STEPS: u32 = 20;
        let mut heap = Heap::new(HeapConfig {
            workers: 3,
            ..HeapConfig::default()
        });
        let steps = Arc::new(AtomicU32::new(0));
        let waits = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let inside = {
            let mut heap = heap.shared().attach(WorkerId(1));
            let (steps, waits, done) = (Arc::clone(&steps), Arc::clone(&waits), Arc::clone(&done));
            std::thread::spawn(move || {
                let end = steps.load(Ordering::Acquire) + STEPS;
                waits.store(true, Ordering::Release);
                while steps.load(Ordering::Acquire) < end {
                    heap.safepoint(&mut [&mut RootSet::new()]);
                    std::thread::yield_now();
                }
                while !done.load(Ordering::Acquire) {
                    heap.safepoint_between(&mut [&mut RootSet::new()]);
                    std::thread::yield_now();
                }
            })
        };
        let waited_for = {
            let mut heap = heap.shared().attach(WorkerId(2));
            let (waits, done) = (Arc::clone(&waits), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(Ordering::Acquire) {
                    heap.safepoint_between(&mut [&mut RootSet::new()]);
                    // Not before this one has met a round, so that the gate has its say.
                    if waits.load(Ordering::Acquire) && heap.epoch() > 0 {
                        steps.fetch_add(1, Ordering::AcqRel);
                    }
                    std::thread::yield_now();
                }
            })
        };
        while !waits.load(Ordering::Acquire) {
            heap.safepoint(&mut [&mut RootSet::new()]);
            std::thread::yield_now();
        }
        let rounds = heap.stop_world_clean(&mut [&mut RootSet::new()]).rounds();
        assert!(rounds > 1, "the first round found the operation");
        done.store(true, Ordering::Release);
        heap.idle(&mut [&mut RootSet::new()], || {
            inside.join().unwrap();
            waited_for.join().unwrap();
        });
    }

    /// Operations that take longer than an asker's patience, each in a round of its own, by workers that
    /// do nothing else: the stop comes after one more of each, in its second round. Where a stay at the
    /// gate was over after 10 ms, whatever passed meanwhile, the first had left it before the last came.
    #[test]
    fn a_clean_stop_comes_beside_operations_longer_than_the_patience() {
        const WORKERS: u32 = 4;
        let mut heap = Heap::new(HeapConfig {
            workers: 1 + WORKERS,
            ..HeapConfig::default()
        });
        let (done, led) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU32::new(0)),
        );
        // All of them before the first one leads a stop, which waits for this thread.
        let handles: Vec<Heap> = (1..=WORKERS)
            .map(|worker| heap.shared().attach(WorkerId(worker)))
            .collect();
        let others: Vec<_> = handles
            .into_iter()
            .map(|mut heap| {
                let (done, led) = (Arc::clone(&done), Arc::clone(&led));
                std::thread::spawn(move || {
                    while !done.load(Ordering::Acquire) {
                        let stop = heap.stop_world(&mut [&mut RootSet::new()]);
                        std::thread::sleep(PATIENCE[0] + Duration::from_millis(5));
                        led.fetch_add(1, Ordering::AcqRel);
                        drop(stop);
                        heap.safepoint_between(&mut [&mut RootSet::new()]);
                    }
                    heap.idle(&mut [], || {});
                })
            })
            .collect();
        for _ in 0..3 {
            let before = led.load(Ordering::Acquire);
            while led.load(Ordering::Acquire) < before + 2 {
                heap.safepoint(&mut [&mut RootSet::new()]);
                std::thread::yield_now();
            }
            let stop = heap.stop_world_clean(&mut [&mut RootSet::new()]);
            assert!(stop.rounds() <= 2, "{} rounds", stop.rounds());
        }
        done.store(true, Ordering::Release);
        heap.idle(&mut [&mut RootSet::new()], || {
            others.into_iter().for_each(|other| other.join().unwrap());
        });
    }

    /// Workers that do nothing but collect, each of which has its next round before the asker has seen the
    /// end of the last: it comes after one more of each. Where it ran against them for the lead,
    /// they won for as long as the scheduler of the operating system liked.
    #[test]
    fn a_clean_stop_comes_beside_collections_without_pause() {
        const COLLECTORS: u32 = 2;
        let mut heap = Heap::new(HeapConfig {
            workers: 1 + COLLECTORS,
            ..HeapConfig::default()
        });
        let done = Arc::new(AtomicBool::new(false));
        let handles: Vec<Heap> = (1..=COLLECTORS)
            .map(|worker| heap.shared().attach(WorkerId(worker)))
            .collect();
        let others: Vec<_> = handles
            .into_iter()
            .map(|mut other| {
                let done = Arc::clone(&done);
                std::thread::spawn(move || {
                    while !done.load(Ordering::Acquire) {
                        other.collect(&mut [&mut RootSet::new()]);
                        other.safepoint_between(&mut [&mut RootSet::new()]);
                    }
                    other.idle(&mut [], || {});
                })
            })
            .collect();
        let mut beyond = Vec::new();
        for _ in 0..200 {
            let (before, openings) = (heap.stats().collections, heap.shared.handshake.openings());
            let stop = heap.stop_world_clean(&mut [&mut RootSet::new()]);
            let collections = stop.stats().collections - before;
            // The one that each was inside of, and one that it began before it was sent to the gate; and
            // one more of each where the gate was opened, which happens where the machine is so busy that one of them
            // doesn't come to it in time.
            let opened = stop.heap.shared.handshake.openings() - openings;
            if collections > (2 + opened) * u64::from(COLLECTORS) {
                beyond.push((collections, opened));
            }
        }
        done.store(true, Ordering::Release);
        heap.idle(&mut [&mut RootSet::new()], || {
            others.into_iter().for_each(|other| other.join().unwrap());
        });
        // This thread may lie asleep between the count and its asking, but not often.
        assert!(beyond.len() <= 2, "collections and openings: {beyond:?}");
    }

    /// Two workers whose operations take longer than the longest patience, and that begin their next at
    /// an opening while the other is inside its own: a stop comes all the same, when the patience has
    /// grown with the waiting.
    #[test]
    fn a_clean_stop_comes_beside_operations_longer_than_the_longest_patience() {
        let operation = PATIENCE[1] + PATIENCE[1] / 4;
        let mut heap = Heap::new(HeapConfig {
            workers: 3,
            ..HeapConfig::default()
        });
        let done = Arc::new(AtomicBool::new(false));
        let begun = Arc::new(AtomicU32::new(0));
        let others = [1, 2].map(|worker| {
            let mut other = heap.shared().attach(WorkerId(worker));
            let (done, begun) = (Arc::clone(&done), Arc::clone(&begun));
            std::thread::spawn(move || {
                std::thread::sleep(operation / 2 * (worker - 1));
                while !done.load(Ordering::Acquire) {
                    begun.fetch_add(1, Ordering::AcqRel);
                    // A round finds it inside; where it didn't look, each round would wait for its end.
                    let at = Instant::now();
                    while at.elapsed() < operation {
                        other.safepoint(&mut [&mut RootSet::new()]);
                        std::thread::yield_now();
                    }
                    other.safepoint_between(&mut [&mut RootSet::new()]);
                }
                other.idle(&mut [], || {});
            })
        });
        while begun.load(Ordering::Acquire) < 2 {
            std::thread::yield_now();
        }
        let asked = Instant::now();
        drop(heap.stop_world_clean(&mut [&mut RootSet::new()]));
        let waited = asked.elapsed();
        done.store(true, Ordering::Release);
        heap.idle(&mut [&mut RootSet::new()], || {
            others.into_iter().for_each(|other| other.join().unwrap());
        });
        assert!(waited < operation * 20, "{waited:?}");
    }

    /// Who holds the gate finds in its next stop what it left in the last: the others go no step on, and go
    /// on when it is given back.
    #[test]
    fn a_held_gate_keeps_the_others_between_two_stops() {
        let mut heap = Heap::new(HeapConfig {
            workers: 2,
            ..HeapConfig::default()
        });
        let steps = Arc::new(AtomicU32::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let other = {
            let mut heap = heap.shared().attach(WorkerId(1));
            let (steps, done) = (Arc::clone(&steps), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(Ordering::Acquire) {
                    steps.fetch_add(1, Ordering::AcqRel);
                    heap.safepoint_between(&mut [&mut RootSet::new()]);
                }
                heap.idle(&mut [], || {});
            })
        };
        let now = || steps.load(Ordering::Acquire);
        for _ in 0..100 {
            let gate = heap.hold_the_gate();
            drop(heap.stop_world_clean(&mut [&mut RootSet::new()]));
            // It was stopped at its first place after that, and comes to the gate from there.
            let held = now();
            for _ in 0..50 {
                std::thread::yield_now();
            }
            drop(heap.stop_world_clean(&mut [&mut RootSet::new()]));
            assert_eq!(now(), held);
            drop(gate);
            while now() == held {
                std::thread::yield_now();
            }
        }
        done.store(true, Ordering::Release);
        heap.idle(&mut [&mut RootSet::new()], || other.join().unwrap());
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
        // Both before the first round, whose leader waits for this thread's handle.
        let [second, mut other] = [1, 2].map(|worker| heap.shared().attach(WorkerId(worker)));
        let collector = {
            let asking = Arc::clone(&asking);
            std::thread::spawn(move || {
                while asking.load(Ordering::Acquire) > 0 {
                    other.collect(&mut [&mut RootSet::new()]);
                    other.safepoint_between(&mut [&mut RootSet::new()]);
                }
            })
        };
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
