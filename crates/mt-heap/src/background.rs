//! **The work between rounds** (ADR-032 E.3, F item 3; slice WS-R1P.3; the review's finding M2):
//! the idle semispace's pages touched ahead of the copy that will fill them, and given back to the
//! system after the heap shrank — both outside every pause, by one copy thread, never across a
//! round.
//!
//! - *Touched ahead* (F item 3). After a collection whose next copy is expected to reach past what
//!   the idle semispace has had touched, the copy thread touches it up to that bound (the live
//!   words, grown as the last collections read them grow, and the copy's tails), so that the next
//!   pause does not pay the first touch of its to-space (50.5, 178.2 and 207.3 µs per MiB on the
//!   three machines, ADR-025 S4, against a copy's 330 or so). A page is touched by a
//!   compare-and-swap of one of its words with its own value, which faults the page in for writing
//!   and changes no value. **Not an add of zero**, F item 3's wording: LLVM lowers an idempotent
//!   read-modify-write (`fetch_add(0)`, `fetch_or(0)`) to a fenced load on x86-64, which would
//!   fault the page in for reading only, and the zero page a read maps would still fault on the
//!   copy's first store. On Windows' reservation arm the slice is committed first
//!   (`Reservation::commit_to`, through `Space::touch`).
//! - *Given back* (E.3). When a shrink lowers the threshold's high-water mark by at least a quarter
//!   and 64 MiB, the idle semispace's pages above the new threshold and its tails are given back
//!   (`mt_platform::give_back`: `madvise` on macOS and Linux; on Windows' reservation arm
//!   `Reservation::decommit_from`), and the active one's after the next flip. Where no function
//!   answers (D.8's fallback) nothing is given back: the threshold shrinks, the pages stay.
//! - *Never across a round* (M2). A page given back under a running copy would lose what the copy
//!   wrote into it, and a touch is a store. So the work is posted by a collection's leader before
//!   its round closes and runs after the release, in slices — 256 KiB to touch, 2 MiB to give
//!   back —, and a leader, once it holds the lead and before it opens a collection's round,
//!   cancels it and waits until it stops at its slice's end ([`Background::cancel_and_join`]): the
//!   workers still run meanwhile, no pause pays it. Nothing else writes the idle semispace: the
//!   mutators carve and store into the active one alone, and only a collection's copy fills the
//!   idle one. The heap's drop cancels and joins it before its spaces are freed.
//! - *The side tables touched ahead* (ADR-034 C.5; slice WS-RC2): while the heap compacts, the
//!   compaction's side tables (`crate::compact::SideTables`) are touched ahead between rounds as
//!   the threshold grows, their share of the heap's words, as a semispace's are; the idle
//!   semispace is not touched ahead then. The tables change only inside a compaction's pause, and
//!   are given back — their pages, the tables kept, on macOS and Linux (slice WS-RC2c) and on
//!   Windows' reservation arm (slice WS-RC3); the tables freed elsewhere or where the system
//!   refuses that — only inside a collection's pause, or freed
//!   by the heap's drop, after the task was cancelled and joined. A touch ahead takes back first
//!   what a give-back gave back of its share (`SideTables::touch`); on Windows' reservation arm,
//!   where each table is a reservation of its own and a give-back decommits it, it commits first
//!   (slice WS-RC3).
//! - *Who runs it*: copy thread 0 of the heap's `CopyThreads` (ADR-032 B.4), created after the
//!   round when none exists — also when the collection copies at one thread (`--gc-threads 1`, or
//!   a count-up whose knee is 1): such a thread takes no seat of a copy, since a round wakes only
//!   the copy threads its seats need.

use std::io::Write;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::compact::SideTables;
use crate::handshake::Backoff;
use crate::space::Space;

/// The words a touch covers between two looks at the cancel flag: 256 KiB (F item 3).
pub(crate) const TOUCH_SLICE_WORDS: usize = (256 << 10) / 8;

/// The words given back between two looks at the cancel flag: 2 MiB (E.3).
pub(crate) const GIVE_BACK_SLICE_WORDS: usize = (2 << 20) / 8;

/// The smallest growth of the idle semispace's expected extent worth a touch ahead: 1 MiB, about
/// 50 µs of first touch on the release machine (a judgement).
pub(crate) const MIN_TOUCH_WORDS: usize = (1 << 20) / 8;

/// The least a shrink must lower the threshold's high-water mark for the pages above it to be
/// given back (E.3): 64 MiB, and a quarter of the mark ([`GIVE_BACK_SHARE`]).
pub(crate) const MIN_GIVE_BACK_WORDS: usize = (64 << 20) / 8;

/// The share of the threshold's high-water mark a shrink must lower it by for its pages to be
/// given back (E.3): a quarter.
pub(crate) const GIVE_BACK_SHARE: usize = 4;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a step does to its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chore {
    /// Touches the words ahead of the next copy (F item 3), from the bottom up.
    Touch,
    /// Gives their pages back to the system (E.3), from the top down.
    GiveBack,
    /// Takes back pages given back before they are used again (`mt_platform::take_back`: macOS
    /// counts them in the footprint again; nothing elsewhere), from the bottom up.
    TakeBack,
    /// Touches the side tables' share of the heap words ahead of the next compaction (ADR-034
    /// C.5), from the bottom up; `index` is unused.
    TouchSide,
    /// Panics: the abort policy's test (`run_posted`).
    #[cfg(test)]
    Panic,
}

/// What a step works on.
enum Target {
    /// A semispace of a heap.
    Space(NonNull<Space>),
    /// A heap's side tables (ADR-034 C.5).
    Side(NonNull<SideTables>),
}

/// One step of a task: `chore` over the words `from..to` of the semispace `index` of a heap, or of
/// its side tables' share of those heap words.
pub(crate) struct Step {
    pub(crate) chore: Chore,
    target: Target,
    pub(crate) index: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

// SAFETY: a step names a semispace of a `SharedHeap`, which lives behind an `Arc` and never moves,
// or its side tables, which live in the heap's boxed rule cell and are replaced or freed only
// inside a collection's pause or by the heap's drop; it is read on the copy thread through `&Space`
// or `&SideTables` alone (atomics and the platform's calls), and the heap's drop and every
// collection's leader cancel and join the task before the semispace or the tables can go
// (`SharedHeap`'s `Drop`, `Heap::lead`).
unsafe impl Send for Step {}

impl Step {
    /// `chore` over the words `from..to` of `space`, the heap's semispace `index`. The heap that
    /// owns `space` cancels and joins every task before it frees its spaces (`SharedHeap`'s
    /// `Drop`), and before each collection's round (`Heap::lead`): what lets
    /// [`Background::run_posted`] read through the pointer.
    pub(crate) fn new(chore: Chore, space: &Space, index: usize, from: usize, to: usize) -> Step {
        Step {
            chore,
            target: Target::Space(NonNull::from(space)),
            index,
            from,
            to,
        }
    }

    /// A touch ahead of `side`'s share of the heap words `from..to` (ADR-034 C.5). The heap that
    /// owns the tables cancels and joins every task before every collection's round — the only
    /// place they are replaced, freed or their pages given back (slice WS-RC2c) — and before its
    /// drop.
    pub(crate) fn side(side: &SideTables, from: usize, to: usize) -> Step {
        Step {
            chore: Chore::TouchSide,
            target: Target::Side(NonNull::from(side)),
            index: 0,
            from,
            to,
        }
    }
}

/// One piece of work between rounds: its steps, run in order until one is cancelled.
pub(crate) type Task = Vec<Step>;

/// What a step did, recorded as it ends, done or cancelled at a slice's end (the review's m2 of
/// slice WS-R1P.3): the next collection's leader reads it ([`Background::take_done`]) and keeps
/// its marks of what each semispace has had touched and given back by what was done, not by what
/// was planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Done {
    pub(crate) chore: Chore,
    pub(crate) index: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// How far it got: a touch or a take-back the words `from..reached`, a give-back the words
    /// `reached..to`.
    pub(crate) reached: usize,
}

/// The task slot: at most one task posted or running, and what the steps run since the last
/// [`Background::take_done`] did.
struct State {
    task: Option<Task>,
    running: bool,
    done: Vec<Done>,
}

/// The heap's work between rounds (module documentation): a task posted by a collection's
/// leader, run by copy thread 0 after the round, cancelled and joined before the next round.
pub(crate) struct Background {
    state: Mutex<State>,
    cancel: AtomicBool,
    /// Tasks begun, and words touched and given back, for the tests and the diagnostics.
    begun: AtomicU64,
    touched: AtomicU64,
    given_back: AtomicU64,
}

/// Runs `f`, a task between rounds, and **aborts the process when it panics** (ADR-032 A.3's
/// policy, the review's m1 of slice WS-R1P.3): a task left running would keep the next
/// collection's leader, whose `cancel_and_join` waits for it, and the heap's drop waiting for ever.
/// The message names the panic, written by a write that cannot panic (as `gc_par::or_abort`'s,
/// whose message speaks of a copy's forwarded from-space and so does not fit here).
fn or_abort<R>(f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("a panic without a message");
            let _ = writeln!(
                std::io::stderr(),
                "mt-heap: the heap's work between rounds panicked: {message}; the next \
                 collection's leader would wait for it, so the process aborts (ADR-032 E.3)"
            );
            std::process::abort();
        }
    }
}

impl Background {
    pub(crate) fn new() -> Background {
        let background = Background {
            state: Mutex::new(State {
                task: None,
                running: false,
                done: Vec::new(),
            }),
            cancel: AtomicBool::new(false),
            begun: AtomicU64::new(0),
            touched: AtomicU64::new(0),
            given_back: AtomicU64::new(0),
        };
        drop(lock(&background.state));
        background
    }

    /// Posts `task`, replacing one posted and not begun. Called by a collection's leader before
    /// its round closes, so that the next leader's [`cancel_and_join`](Self::cancel_and_join),
    /// which follows the close, sees it.
    pub(crate) fn post(&self, task: Task) {
        lock(&self.state).task = Some(task);
    }

    /// Runs the posted task, if any, step by step to its end or until it is cancelled, each step's
    /// outcome recorded as it ends; `true` when there was one. Called by copy thread 0 between
    /// rounds. A panic aborts the process ([`or_abort`]).
    pub(crate) fn run_posted(&self) -> bool {
        let task = {
            let mut state = lock(&self.state);
            let Some(task) = state.task.take() else {
                return false;
            };
            state.running = true;
            task
        };
        self.begun.fetch_add(1, Ordering::Relaxed);
        or_abort(|| {
            for step in &task {
                if self.cancelled() {
                    break;
                }
                let reached = match step.target {
                    Target::Space(space) => {
                        // SAFETY: the space outlives this run — its heap cancels and joins the
                        // task (it waits while `running`) before it frees its spaces —, and is
                        // read through `&Space` alone.
                        let space = unsafe { space.as_ref() };
                        match step.chore {
                            Chore::Touch => self.touch(space, step),
                            Chore::GiveBack => self.give_back(space, step),
                            Chore::TakeBack => Self::take_back(space, step, || self.cancelled()),
                            Chore::TouchSide => step.from,
                            #[cfg(test)]
                            Chore::Panic => panic!("the abort policy's test"),
                        }
                    }
                    Target::Side(side) => {
                        // SAFETY: the tables outlive this run — their heap replaces or frees them
                        // only inside a collection's pause, whose leader cancels and joins the
                        // task first, or in its drop, which does too —, and are read through
                        // `&SideTables` alone.
                        let side = unsafe { side.as_ref() };
                        self.touch_side(side, step)
                    }
                };
                lock(&self.state).done.push(Done {
                    chore: step.chore,
                    index: step.index,
                    from: step.from,
                    to: step.to,
                    reached,
                });
            }
        });
        lock(&self.state).running = false;
        true
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    /// Touches `step`'s words a slice at a time from the bottom up; answers how far.
    fn touch(&self, space: &Space, step: &Step) -> usize {
        let mut at = step.from;
        while at < step.to && !self.cancelled() {
            let end = (at + TOUCH_SLICE_WORDS).min(step.to);
            if !space.touch(at, end) {
                break;
            }
            self.touched.fetch_add((end - at) as u64, Ordering::Relaxed);
            at = end;
        }
        at
    }

    /// Touches `step`'s share of the side tables a slice of heap words at a time from the bottom
    /// up (ADR-034 C.5); answers how far. On Windows' reservation arm each slice is committed
    /// first, and a commit the system refuses ends the step there (slice WS-RC3).
    fn touch_side(&self, side: &SideTables, step: &Step) -> usize {
        // A slice of the heap's words whose tables' share is about a touch slice's bytes.
        const SLICE: usize = TOUCH_SLICE_WORDS * 45;
        let mut at = step.from;
        while at < step.to && !self.cancelled() {
            let end = (at + SLICE).min(step.to);
            if !side.touch(at, end) {
                break;
            }
            at = end;
        }
        at
    }

    /// Takes `step`'s words back a slice at a time from the bottom up; answers how far.
    fn take_back(space: &Space, step: &Step, cancelled: impl Fn() -> bool) -> usize {
        let mut at = step.from;
        while at < step.to && !cancelled() {
            let end = (at + GIVE_BACK_SLICE_WORDS).min(step.to);
            space.take_back(at, end);
            at = end;
        }
        at
    }

    /// Gives `step`'s words back a slice at a time, from the top down (on Windows' reservation
    /// arm each slice lowers the committed prefix to its start); answers how far down.
    fn give_back(&self, space: &Space, step: &Step) -> usize {
        let mut at = step.to;
        while at > step.from && !self.cancelled() {
            let start = at.saturating_sub(GIVE_BACK_SLICE_WORDS).max(step.from);
            // SAFETY: the words `start..` of the idle semispace, above the threshold its next
            // copy reaches and its tails: no view of them is used, and nothing stores into,
            // carves or commits them, until a copy carves them again — the mutators carve and
            // store into the active semispace alone, only a collection's copy fills the idle
            // one, and a collection's leader cancels and joins this task before it opens its
            // round (`Heap::lead`; ADR-032 E.3, the review's finding M2). The heap's drop joins
            // it before the space is freed.
            let words = unsafe { space.give_back(start, at) };
            self.given_back.fetch_add(words as u64, Ordering::Relaxed);
            at = start;
        }
        at
    }

    /// Cancels the task posted or running and waits until it stopped at its slice's end; the
    /// leader of a collection's round calls it once it holds the lead, before it opens the round
    /// (M2), and the heap's drop before it frees its spaces.
    pub(crate) fn cancel_and_join(&self) {
        self.cancel.store(true, Ordering::Release);
        let mut backoff = Backoff::new();
        loop {
            {
                let mut state = lock(&self.state);
                state.task = None;
                if !state.running {
                    break;
                }
            }
            backoff.snooze();
        }
        self.cancel.store(false, Ordering::Release);
    }

    /// What the steps run since the last call did, in their order (the leader's, after
    /// [`cancel_and_join`](Self::cancel_and_join)).
    pub(crate) fn take_done(&self) -> Vec<Done> {
        std::mem::take(&mut lock(&self.state).done)
    }

    /// Counts `words` given back inside a collection's pause (ADR-034 B.2's switch, B.4, C.5),
    /// beside those the work between rounds gave back.
    pub(crate) fn note_given_back(&self, words: usize) {
        self.given_back.fetch_add(words as u64, Ordering::Relaxed);
    }

    /// Tasks begun, words touched and words given back so far.
    pub(crate) fn counts(&self) -> (u64, u64, u64) {
        (
            self.begun.load(Ordering::Relaxed),
            self.touched.load(Ordering::Relaxed),
            self.given_back.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn touch_all(space: &Space, words: usize) -> Task {
        vec![Step::new(Chore::Touch, space, 0, 0, words)]
    }

    /// ADR-032 E.3, F item 3, the review's M2: a cancelled task stops at its slice's end — here
    /// before its first step, which then records nothing —, a posted one not begun is dropped by
    /// the cancellation, and nothing of a running one runs after `cancel_and_join` returns: what a
    /// leader calls before it opens a collection's round. A step records how far it got, which is
    /// what it did (the review's m2 of slice WS-R1P.3).
    #[test]
    fn the_work_between_rounds_is_cancelled_and_joined() {
        let words = 1 << 22;
        let space = Space::new(0x1000, words);
        let background = Arc::new(Background::new());
        // Cancelled before it begins its first step: it touches nothing and records nothing.
        background.post(touch_all(&space, words));
        background.cancel.store(true, Ordering::Release);
        assert!(background.run_posted());
        background.cancel.store(false, Ordering::Release);
        assert_eq!(background.counts(), (1, 0, 0));
        assert!(background.take_done().is_empty());
        // A task posted and cancelled before it begins is gone.
        background.post(touch_all(&space, words));
        background.cancel_and_join();
        assert!(!background.run_posted(), "the task is gone");
        // A running task: nothing of it after the join, the runner returns, and its record says
        // how far it got.
        background.post(touch_all(&space, words));
        std::thread::scope(|scope| {
            let runner = Arc::clone(&background);
            let ran = scope.spawn(move || runner.run_posted());
            while background.counts().0 < 2 && !ran.is_finished() {
                std::thread::yield_now();
            }
            background.cancel_and_join();
            let touched = background.counts().1;
            assert!(ran.join().unwrap());
            assert_eq!(background.counts().1, touched, "nothing after the join");
            let done = background.take_done();
            assert_eq!(done.first().map_or(0, |d| d.reached as u64), touched);
        });
        assert!(!background.run_posted());
        // Run to its end: a touch, then a take-back, each recorded whole, in order.
        background.post(vec![
            Step::new(Chore::Touch, &space, 1, 100, 1 << 20),
            Step::new(Chore::TakeBack, &space, 1, 0, 1 << 20),
        ]);
        assert!(background.run_posted());
        let done = background.take_done();
        assert_eq!(done.len(), 2);
        assert_eq!(
            (done[0].chore, done[0].index, done[0].reached),
            (Chore::Touch, 1, 1 << 20)
        );
        assert_eq!((done[1].chore, done[1].reached), (Chore::TakeBack, 1 << 20));
    }

    const PANIC_PROBE: &str = "MT_HEAP_BACKGROUND_PANIC_PROBE";

    /// The review's m1 of slice WS-R1P.3 (ADR-032 A.3's policy): a panic in the work between rounds
    /// aborts the process with a message naming it, instead of leaving the task running for the
    /// next collection's leader to wait on for ever — in a child process, which must end by the
    /// abort's signal.
    #[test]
    fn a_panic_in_the_work_between_rounds_aborts_the_process() {
        if std::env::var_os(PANIC_PROBE).is_some() {
            let space = Space::new(0x1000, 1 << 12);
            let background = Background::new();
            background.post(vec![Step::new(Chore::Panic, &space, 0, 0, 1)]);
            background.run_posted();
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "background::tests::a_panic_in_the_work_between_rounds_aborts_the_process",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(PANIC_PROBE, "1")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{stderr}");
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&output.status),
            Some(6),
            "aborted (SIGABRT)\n{stderr}"
        );
        assert!(
            stderr.contains("the heap's work between rounds panicked: the abort policy's test")
                && stderr.contains("the process aborts"),
            "{stderr}"
        );
    }
}
