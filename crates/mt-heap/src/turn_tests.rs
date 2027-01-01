//! Whose turn it is to lead a round (`handshake`'s "Whose turn it is"), as on a machine that has one
//! processor to give, whatever the machine of the test has: one thread runs at a time, until it would yield,
//! and then another one does.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use mt_core::WorkerId;

use crate::handshake::YIELDS_TO;
use crate::{Heap, HeapConfig, RootSet};

/// The one processor.
struct Processor {
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    runs: usize,
    alive: Vec<bool>,
    coin: u64,
}

impl Processor {
    fn new(threads: usize, seed: u64) -> Arc<Processor> {
        Arc::new(Processor {
            state: Mutex::new(State {
                runs: 0,
                alive: vec![true; threads],
                coin: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            }),
            changed: Condvar::new(),
        })
    }

    /// Waits until the processor is given to the thread `me`.
    fn wait_for(&self, me: usize) {
        let state = self.state.lock().unwrap();
        drop(self.changed.wait_while(state, |s| s.runs != me).unwrap());
    }

    /// Gives the processor to one of the others, whichever, if there is one.
    fn give_up(&self, me: usize) {
        let mut state = self.state.lock().unwrap();
        let others: Vec<usize> = (0..state.alive.len())
            .filter(|&t| t != me && state.alive[t])
            .collect();
        if others.is_empty() {
            return;
        }
        state.coin ^= state.coin << 13;
        state.coin ^= state.coin >> 7;
        state.coin ^= state.coin << 17;
        state.runs = others[(state.coin % others.len() as u64) as usize];
        self.changed.notify_all();
    }

    /// Runs `body` as the thread `me`, which gives the processor up where it would yield.
    fn run(self: &Arc<Self>, me: usize, body: impl FnOnce()) {
        self.wait_for(me);
        let yields = Arc::clone(self);
        YIELDS_TO.set(Some(Box::new(move || {
            yields.give_up(me);
            yields.wait_for(me);
        })));
        body();
        YIELDS_TO.set(None);
        self.state.lock().unwrap().alive[me] = false;
        self.give_up(me);
    }
}

/// Who leads a round.
#[derive(Clone, Copy, Debug)]
enum Round {
    /// A diagnostic, a transfer's question, a borrow: [`Heap::stop_world`].
    Stop,
    /// The collector.
    Collection,
    /// A changed layout: [`Heap::stop_world_clean`].
    Clean,
    /// The checks of the local space: [`Heap::stop_for_the_checks`].
    Checks,
}

const ROUNDS: [Round; 4] = [Round::Stop, Round::Collection, Round::Clean, Round::Checks];

fn lead(heap: &mut Heap, roots: &mut RootSet, round: Round) {
    match round {
        Round::Stop => drop(heap.stop_world(&mut [roots])),
        Round::Collection => heap.collect(&mut [roots]),
        Round::Clean => drop(heap.stop_world_clean(&mut [roots])),
        Round::Checks => drop(heap.stop_for_the_checks(&mut [roots])),
    }
}

/// How many rounds `busy` workers, which ask for one after another, lead at most while another worker
/// waits for one, over some orders in which the threads get the processor.
fn others_rounds_beside(asked: Round, busy: &[Round]) -> u32 {
    /// So many each without an end of the wait.
    const ENOUGH: u32 = 50;
    (1..=40)
        .map(|seed| {
            let mut heap = Heap::new(HeapConfig {
                workers: busy.len() as u32 + 1,
                copy_threads: 1,
                initial_words: 1 << 12,
                max_words: 1 << 16,
                ..HeapConfig::default()
            });
            let shared = Arc::clone(heap.shared());
            let processor = Processor::new(busy.len() + 1, seed);
            let (led, over) = (AtomicU32::new(0), AtomicU32::new(0));
            std::thread::scope(|scope| {
                for (i, &round) in busy.iter().enumerate() {
                    let mut heap = shared.attach(WorkerId(i as u32 + 1));
                    let (processor, led, over) = (&processor, &led, &over);
                    scope.spawn(move || {
                        processor.run(i + 1, move || {
                            heap.register_idle_thread();
                            let mut roots = RootSet::new();
                            for _ in 0..ENOUGH {
                                heap.safepoint_between(&mut [&mut roots]);
                                lead(&mut heap, &mut roots, round);
                                led.fetch_add(1, Ordering::SeqCst);
                                if over.load(Ordering::SeqCst) > 0 {
                                    break;
                                }
                            }
                        });
                    });
                }
                let (led, over) = (&led, &over);
                let waited = scope.spawn(|| {
                    let mut waited = 0;
                    processor.run(0, || {
                        heap.register_idle_thread();
                        let mut roots = RootSet::new();
                        // The others are at it.
                        while led.load(Ordering::SeqCst) < 3 {
                            heap.safepoint_between(&mut [&mut roots]);
                            YIELDS_TO.with(|to| to.borrow().as_ref().expect("one at a time")());
                        }
                        let before = led.load(Ordering::SeqCst);
                        lead(&mut heap, &mut roots, asked);
                        waited = led.load(Ordering::SeqCst) - before;
                        over.store(1, Ordering::SeqCst);
                        drop(heap);
                    });
                    waited
                });
                waited.join().unwrap()
            })
        })
        .max()
        .unwrap()
}

/// On one processor a worker that asked for round after round was ahead of one that waited for a single
/// one again and again: the lead was free only while the other one ran. Each of them leads one more.
#[test]
fn a_worker_that_waits_to_lead_has_its_turn() {
    for asked in ROUNDS {
        for busy in ROUNDS {
            let passed = others_rounds_beside(asked, &[busy]);
            assert!(passed <= 1, "{asked:?} beside {busy:?}: {passed}");
        }
    }
}

/// Beside several that ask for one after another, of every kind, each of them leads once more, and no
/// two take turns past the one that waits.
#[test]
fn a_worker_that_waits_to_lead_has_its_turn_beside_several() {
    for asked in ROUNDS {
        let passed = others_rounds_beside(asked, &ROUNDS);
        assert!(passed <= 4, "{asked:?}: {passed}");
    }
}
