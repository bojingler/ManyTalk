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
//! - *Who runs it*: copy thread 0 of the heap's `CopyThreads` (ADR-032 B.4), created after the
//!   round when none exists — also when the collection copies at one thread (`--gc-threads 1`, or
//!   a count-up whose knee is 1): such a thread takes no seat of a copy, since a round wakes only
//!   the copy threads its seats need.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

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

/// What a task does to its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chore {
    /// Touches the words ahead of the next copy (F item 3).
    Touch,
    /// Gives their pages back to the system (E.3).
    GiveBack,
}

/// One piece of work between rounds: `chore` over the words `from..to` of one semispace, and the
/// words of it given back earlier to take back first (`mt_platform::take_back`: macOS counts them
/// in the footprint again).
pub(crate) struct Task {
    pub(crate) chore: Chore,
    space: NonNull<Space>,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) take_back: Option<(usize, usize)>,
}

// SAFETY: a task names a semispace of a `SharedHeap`, which lives behind an `Arc` and never moves;
// it is read on the copy thread through `&Space` alone (atomics and the platform's calls), and the
// heap's drop cancels and joins the task before the semispace is freed (`SharedHeap`'s `Drop`).
unsafe impl Send for Task {}

impl Task {
    /// `chore` over `space`'s words `from..to`. The heap that owns `space` cancels and joins every
    /// task before it frees its spaces (`SharedHeap`'s `Drop`), and before each collection's round
    /// (`Heap::lead`): what lets [`Background::run_posted`] read through the pointer.
    pub(crate) fn new(
        chore: Chore,
        space: &Space,
        from: usize,
        to: usize,
        take_back: Option<(usize, usize)>,
    ) -> Task {
        Task {
            chore,
            space: NonNull::from(space),
            from,
            to,
            take_back,
        }
    }
}

/// The task slot: at most one task posted or running.
struct State {
    task: Option<Task>,
    running: bool,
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

impl Background {
    pub(crate) fn new() -> Background {
        let background = Background {
            state: Mutex::new(State {
                task: None,
                running: false,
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

    /// Runs the posted task, if any, to its end or until it is cancelled; `true` when there was
    /// one. Called by copy thread 0 between rounds.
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
        // SAFETY: the space outlives this run — its heap cancels and joins the task (it waits
        // while `running`) before it frees its spaces —, and is read through `&Space` alone.
        let space = unsafe { task.space.as_ref() };
        match task.chore {
            Chore::Touch => self.touch(space, &task),
            Chore::GiveBack => self.give_back(space, &task),
        }
        lock(&self.state).running = false;
        true
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    /// Touches `task`'s words a slice at a time, its earlier given-back part taken back first.
    fn touch(&self, space: &Space, task: &Task) {
        if let Some((from, to)) = task.take_back {
            space.take_back(from, to);
        }
        let mut at = task.from;
        while at < task.to && !self.cancelled() {
            let end = (at + TOUCH_SLICE_WORDS).min(task.to);
            if !space.touch(at, end) {
                return;
            }
            self.touched.fetch_add((end - at) as u64, Ordering::Relaxed);
            at = end;
        }
    }

    /// Gives `task`'s words back a slice at a time, from the top down (on Windows' reservation
    /// arm each slice lowers the committed prefix to its start).
    fn give_back(&self, space: &Space, task: &Task) {
        let mut at = task.to;
        while at > task.from && !self.cancelled() {
            let start = at.saturating_sub(GIVE_BACK_SLICE_WORDS).max(task.from);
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

    /// ADR-032 E.3, F item 3, the review's M2: a cancelled task stops at its slice's end — here
    /// before its first slice —, a posted one not begun is dropped by the cancellation, and nothing
    /// of a running one runs after `cancel_and_join` returns: what a leader calls before it opens
    /// a collection's round.
    #[test]
    fn the_work_between_rounds_is_cancelled_and_joined() {
        let words = 1 << 22;
        let space = Space::new(0x1000, words);
        let background = Arc::new(Background::new());
        // Cancelled before it begins its first slice: it touches nothing.
        background.post(Task::new(Chore::Touch, &space, 0, words, None));
        background.cancel.store(true, Ordering::Release);
        assert!(background.run_posted());
        background.cancel.store(false, Ordering::Release);
        assert_eq!(background.counts(), (1, 0, 0));
        // A task posted and cancelled before it begins is gone.
        background.post(Task::new(Chore::Touch, &space, 0, words, None));
        background.cancel_and_join();
        assert!(!background.run_posted(), "the task is gone");
        // A running task: nothing of it after the join, and the runner returns.
        background.post(Task::new(Chore::Touch, &space, 0, words, None));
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
            assert!(touched <= words as u64);
        });
        assert!(!background.run_posted());
    }
}
