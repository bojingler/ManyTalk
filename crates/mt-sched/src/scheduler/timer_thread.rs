//! Windows' timer thread for the sleeps of the monotonic clock (ADR-026 B.4; the owner's decision
//! D62).
//!
//! On Windows the standard library's `park_timeout` and `Condvar::wait_timeout` end on the
//! system's timer tick, 15.6 ms by default, so a sleep's deadline was noticed only when a worker
//! next woke — the parallel executor's idle workers parked for 2 ms, and look every 2 ms still
//! before they sleep (`Scheduler::wait_for_work`),
//! the reference executor waits on its condition variable up to the deadline
//! (`Scheduler::wait_for_runnable`), and both ended on the tick: `SystemClock sleepMillis: 1`
//! lasted about 15.8 ms (ADR-024 B.8, the notes of slice N2.1). Asking Windows for a 1 ms tick
//! (`timeBeginPeriod`, ADR-025 V3) ends every timed wait on time, the idle workers' parks among
//! them, and cost the suite at 63 workers 6 %. So one thread per scheduler waits on a
//! high-resolution waitable timer (`mt_platform::HighResolutionTimer`) for the earliest pending
//! deadline and fires the due timers itself; nobody else wakes more often than before.
//!
//! - **Start.** At the first `Sleep` deadline a park registers on the monotonic clock (`manytalk
//!   run`, `serve`, the parallel executor; never under the virtual clock of `manytalk test` and the
//!   boot phase, whose sleeps end without a wait), on a scheduler shared through
//!   [`Scheduler::shared`]: the thread reaches the scheduler through a weak reference, so it never
//!   keeps it alive. Where the system refuses the timer or the thread, none starts and the waits
//!   stay as they were, ended on the tick.
//! - **The loop.** Fire what is due, arm the timer for the earliest deadline left
//!   ([`Scheduler::until_next_timer`]), or wait for a signal alone when none is pending; at the
//!   timer or a signal, again. A deadline before every pending one signals the thread from its park
//!   (after the deadline is counted, so the thread's next look sees it), and an auto-reset event
//!   remembers a signal that comes before the wait.
//! - **The wake.** A due timer is fired through a wake that leaves `wake_pending`, as a
//!   completion's from the blocking-service pool does (ADR-011 notes "WS-K5"): the thread can meet
//!   a process between its park's publication of `Waiting` and the park's look at the flag. And it
//!   counts as pending until the wake has queued its process ([`Scheduler::pending_timers`]), read
//!   before the run queues by the deadlock report, as a completion stays registered until then
//!   (WS-K4): between the wake's transition and its push the reference executor would otherwise see
//!   the process neither waiting, nor queued, nor behind a timer.
//! - **The end.** The scheduler's drop sets the stop flag, signals the thread and joins it — unless
//!   the drop runs on the thread itself, whose firing held the last reference; the thread then ends
//!   at its next look.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::thread::JoinHandle;

use mt_platform::HighResolutionTimer;

use super::{Scheduler, WokenBy};

/// What a scheduler keeps of its timer thread (the module documentation).
pub(super) struct TimerThread {
    /// The scheduler itself, set by [`Scheduler::shared`]; empty for a scheduler shared another
    /// way, which then starts no thread.
    pub(super) me: Weak<Scheduler>,
    /// Timers the thread has taken from the heap and not yet handed to their processes: they
    /// count as pending until the wake has queued the process ([`Scheduler::pending_timers`]).
    /// Raised under the heap's lock with the pop, lowered after the wake.
    pub(super) in_hand: AtomicUsize,
    /// The thread's timer, made at the first deadline on the monotonic clock: `Some(None)` once
    /// the scheduler was not shared, or the system refused the timer or the thread.
    timer: OnceLock<Option<Arc<HighResolutionTimer>>>,
    /// What the scheduler and the thread share besides the timer.
    pub(super) control: Arc<Control>,
    /// The thread, joined when the scheduler is dropped.
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// What the scheduler and its timer thread share besides the timer.
pub(super) struct Control {
    /// Set when the scheduler is dropped: the thread ends at its next look.
    stop: AtomicBool,
    /// Set when the thread has ended, for whatever reason: the deadlines are the workers' again.
    pub(super) ended: AtomicBool,
    /// The waits the thread has begun (this crate's tests: the thread waits for the deadline it
    /// armed), and of them those for a signal alone, no deadline pending.
    #[cfg(test)]
    pub(super) waits: AtomicUsize,
    #[cfg(test)]
    pub(super) idle_waits: AtomicUsize,
}

impl TimerThread {
    /// No thread yet; the scheduler unknown until it is shared.
    pub(super) fn new() -> TimerThread {
        TimerThread {
            me: Weak::new(),
            in_hand: AtomicUsize::new(0),
            timer: OnceLock::new(),
            control: Arc::new(Control {
                stop: AtomicBool::new(false),
                ended: AtomicBool::new(false),
                #[cfg(test)]
                waits: AtomicUsize::new(0),
                #[cfg(test)]
                idle_waits: AtomicUsize::new(0),
            }),
            thread: Mutex::new(None),
        }
    }

    /// A park has registered a deadline on the monotonic clock and counted it: the first starts
    /// the thread, one before every deadline pending until then (`earliest`) signals it, so that
    /// it arms its timer anew.
    pub(super) fn registered(&self, earliest: bool) {
        let timer = self.timer.get_or_init(|| self.start());
        if earliest && let Some(timer) = timer {
            // A refusal is impossible with the timer's own handle; the thread would then fire
            // the deadline at the timer it waits for, and the executors at their next look.
            let _ = timer.signal();
        }
    }

    /// Whether the thread runs, which fires every sleep's deadline: no worker wakes for one then.
    pub(super) fn fires(&self) -> bool {
        self.timer.get().is_some_and(Option::is_some) && !self.control.ended.load(Ordering::SeqCst)
    }

    /// Starts the thread over a new timer; `None` when the scheduler was not shared through
    /// [`Scheduler::shared`] or the system refuses the timer or the thread.
    fn start(&self) -> Option<Arc<HighResolutionTimer>> {
        if self.me.strong_count() == 0 {
            return None;
        }
        let timer = Arc::new(HighResolutionTimer::new().ok()?);
        let me = self.me.clone();
        let waiting = Arc::clone(&timer);
        let control = Arc::clone(&self.control);
        let thread = std::thread::Builder::new()
            .name("mt-timer".to_owned())
            .spawn(move || run(&me, &waiting, &control))
            .ok()?;
        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) = Some(thread);
        Some(timer)
    }

    /// The thread's timer, held weakly (this crate's tests: it is gone once the thread has ended
    /// and the scheduler dropped it); `None` before the first deadline and without a thread.
    #[cfg(test)]
    pub(super) fn timer(&self) -> Option<Weak<HighResolutionTimer>> {
        self.timer.get()?.as_ref().map(Arc::downgrade)
    }
}

/// The thread's loop (the module documentation): fire, arm for the earliest deadline left or
/// wait for a signal, until the scheduler is gone or stops the thread. A failed wait — impossible
/// with the timer's own handles — ends the thread, and the waits are as without one.
fn run(me: &Weak<Scheduler>, timer: &HighResolutionTimer, control: &Control) {
    /// However the thread ends, by a panic too: a sleeping worker is woken to read the deadlines.
    struct Ends<'a>(&'a Weak<Scheduler>, &'a Control);
    impl Drop for Ends<'_> {
        fn drop(&mut self) {
            self.1.ended.store(true, Ordering::SeqCst);
            if let Some(sched) = self.0.upgrade() {
                sched.look_again();
            }
        }
    }
    let _ends = Ends(me, control);
    while !control.stop.load(Ordering::Acquire) {
        let due = {
            let Some(sched) = me.upgrade() else {
                return;
            };
            sched.fire_timers_by(WokenBy::TimerThread);
            sched.until_next_timer()
            // Should this have been the last reference, the scheduler is dropped here, on this
            // thread: its drop sets the stop flag and signals, so the wait below returns at once.
        };
        #[cfg(test)]
        {
            control.waits.fetch_add(1, Ordering::SeqCst);
            if due.is_none() {
                control.idle_waits.fetch_add(1, Ordering::SeqCst);
            }
        }
        if timer.wait(due).is_err() {
            return;
        }
    }
}

impl Drop for TimerThread {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Release);
        // The signal ends the thread's wait — a wait for a signal alone, with no deadline
        // pending, ends by nothing else, and the join below would then wait for ever.
        if let Some(Some(timer)) = self.timer.get() {
            let _ = timer.signal();
        }
        let thread = self
            .thread
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}
