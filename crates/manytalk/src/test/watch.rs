//! The watch over the workers that run the tests (ADR-011 A.2's `--timeout` as amended).
//!
//! The thread of `manytalk test` is worker 0 of its session: it runs Smalltalk code, and looks between two
//! quanta whether the test's time is up. Where it doesn't come back from an operation — a primitive that
//! takes hours, a wait inside the runtime for what never comes — it never looks, and the limit would end
//! nothing. Where another worker doesn't come back, worker 0 ends the test and waits for that worker then,
//! to replace the session or at the end of the run. So another thread watches, from the beginning of a test
//! until the next one can begin. It needs nothing that a worker may hold: no heap, no lock of the session's,
//! and not the world, which the test may have stopped. It can't end one test, since a thread of the system
//! isn't ended from outside without what it holds: it says which test it was and ends the process, later than
//! every way in which the worker ends a test itself.
//!
//! It counts the time in which the process runs, a second at a time: a second for which it waited and that
//! came back late counts as one. So a process that was stopped for an hour, or a laptop that slept, has no
//! hour less. The clock alone would not do. `Instant` goes on while a process is stopped, on every system. On
//! Windows (`QueryPerformanceCounter`) it goes on while the machine sleeps, too; on macOS
//! (`CLOCK_UPTIME_RAW`) and on Linux (`CLOCK_MONOTONIC`) it doesn't.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use mt_heap::SharedHeap;
use mt_sched::Scheduler;

use super::live_processes;

/// How long the workers may take beyond a test's `limit`, which they do where the test's processes don't end
/// when they are cancelled, or where the machine is busy: nine times the limit, 20 s to 10 minutes. And
/// never less than four times the limit: the cancelled processes have one, the Transcript another.
fn patience(limit: Duration) -> Duration {
    (limit * 9)
        .clamp(Duration::from_secs(20), Duration::from_secs(600))
        .max(limit * 4)
}

/// The most that counts at a time.
const SLICE: Duration = Duration::from_secs(1);

/// What is left of `left` after a wait for `slice` that took `waited`.
fn after_a_wait(left: Duration, slice: Duration, waited: Duration) -> Duration {
    left.saturating_sub(waited.min(slice))
}

/// How long the reading of what the session is doing may take, which a worker may be in the way of.
const TELLING: Duration = Duration::from_secs(5);

/// What the watch is over.
pub(super) enum Of<'a> {
    /// The test of this name, until the next one can begin.
    Test(&'a str),
    /// The end of the run.
    TheEnd,
}

/// What goes on.
struct Running {
    /// Which call of [`Watch::over`] it is.
    number: u64,
    what: String,
    left: Duration,
    sched: Arc<Scheduler>,
    heap: Arc<SharedHeap>,
}

#[derive(Default)]
struct Shared {
    running: Mutex<Option<Running>>,
    changed: Condvar,
}

/// The watch of one process, whose thread begins with the first test that has a limit.
#[derive(Default)]
pub(super) struct Watch {
    /// The results file that the run is to write.
    results: Option<PathBuf>,
    shared: Option<Arc<Shared>>,
    number: u64,
}

/// What was given to [`Watch::over`] goes on until this is dropped, or until something else is given.
pub(super) struct Watched(Option<(Arc<Shared>, u64)>);

impl Drop for Watched {
    fn drop(&mut self) {
        if let Some((shared, number)) = &self.0 {
            let mut running = lock(&shared.running);
            if running.as_ref().is_some_and(|r| r.number == *number) {
                *running = None;
                shared.changed.notify_one();
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watch {
    /// A watch over a run that is to write `results`.
    pub(super) fn new(results: Option<PathBuf>) -> Watch {
        Watch {
            results,
            ..Watch::default()
        }
    }

    /// Watches over `of`, where a test has the limit `limit`, until the answer is dropped; nothing without a
    /// limit.
    pub(super) fn over(
        &mut self,
        of: Of<'_>,
        limit: Option<Duration>,
        sched: &Arc<Scheduler>,
        heap: &Arc<SharedHeap>,
    ) -> Watched {
        let Some(limit) = limit else {
            return Watched(None);
        };
        let (what, left) = match of {
            Of::Test(name) => {
                let left = limit + patience(limit);
                let (left_s, limit_s) = (left.as_secs_f64(), limit.as_secs_f64());
                let what = format!(
                    "{name}, with a limit of {limit_s} s, is not over {left_s} s after it began"
                );
                (what, left)
            }
            Of::TheEnd => {
                let left = patience(limit);
                let what = format!(
                    "the run is not over {} s after its last test",
                    left.as_secs_f64()
                );
                (what, left)
            }
        };
        self.number += 1;
        let results = self.results.clone();
        let shared = self.shared.get_or_insert_with(|| {
            let shared = Arc::new(Shared::default());
            let looks = Arc::clone(&shared);
            std::thread::Builder::new()
                .name("mt-test-watch".to_string())
                .spawn(move || watch(&looks, results))
                .expect("a thread for the watch over the tests");
            shared
        });
        *lock(&shared.running) = Some(Running {
            number: self.number,
            what,
            left,
            sched: Arc::clone(sched),
            heap: Arc::clone(heap),
        });
        shared.changed.notify_one();
        Watched(Some((Arc::clone(shared), self.number)))
    }
}

/// The watch's thread, which ends with the process.
fn watch(shared: &Shared, results: Option<PathBuf>) {
    let mut running = lock(&shared.running);
    loop {
        let Some(now) = running.as_mut() else {
            running = shared
                .changed
                .wait(running)
                .unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        if now.left.is_zero() {
            break;
        }
        let (number, slice, began) = (now.number, now.left.min(SLICE), Instant::now());
        running = shared
            .changed
            .wait_timeout(running, slice)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
        if let Some(still) = running.as_mut().filter(|r| r.number == number) {
            still.left = after_a_wait(still.left, slice, began.elapsed());
        }
    }
    let ended = running.take().expect("something goes on");
    drop(running);
    end(ended, results)
}

/// Does `what` on a thread of its own and waits for its answer, for [`TELLING`] at most: a worker may hold what
/// it needs.
fn beside<T: Send + 'static>(what: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, told) = mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            let _ = tell.send(what());
        })
        .ok()?;
    told.recv_timeout(TELLING).ok()
}

/// Says what has not come to its end, removes what the command removes at its own, and ends the process with
/// the status of a run that failed.
fn end(running: Running, results: Option<PathBuf>) -> ! {
    let Running {
        what, sched, heap, ..
    } = running;
    let doing = beside(move || {
        let stop = heap.world_stop().map(|stop| format!("; {stop}"));
        live_processes(&sched) + &stop.unwrap_or_default()
    })
    .unwrap_or_else(|| "what it is doing could not be read".to_string());
    beside(move || {
        let results = results.map_or_else(String::new, |path| {
            format!(", and {} is not written", path.display())
        });
        errln!(
            "manytalk test: {what}: a worker has not come back from an operation of a test. The run ends \
             here, without the tests after it{results} ({doing})"
        );
    });
    beside(crate::output::run_before_exit);
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watch_waits_longer_than_a_worker_takes_to_end_a_test() {
        let patience = |seconds| patience(Duration::from_secs_f64(seconds)).as_secs();
        assert_eq!(patience(0.2), 20);
        assert_eq!(patience(10.0), 90);
        assert_eq!(patience(100.0), 600);
        assert_eq!(patience(600.0), 2_400);
    }

    /// A process that was stopped, or whose machine slept, finds its wait hours late.
    #[test]
    fn a_wait_that_comes_back_late_counts_as_long_as_it_was_to_be() {
        let seconds = Duration::from_secs;
        assert_eq!(after_a_wait(seconds(20), SLICE, SLICE), seconds(19));
        assert_eq!(after_a_wait(seconds(20), SLICE, seconds(7200)), seconds(19));
        // Woken for nothing.
        let little = Duration::from_millis(1);
        assert_eq!(
            after_a_wait(seconds(20), SLICE, little),
            seconds(20) - little
        );
        assert_eq!(after_a_wait(little, little, SLICE), Duration::ZERO);
    }

    /// What is given later takes the place of what goes on, whose end is no end of it.
    #[test]
    fn the_end_of_an_earlier_watch_ends_no_later_one() {
        let (sched, heap) = (
            Arc::new(Scheduler::new(mt_sched::Mode::Reference { seed: 1 })),
            SharedHeap::new(mt_heap::HeapConfig::default()),
        );
        let limit = Some(Duration::from_secs(60));
        let mut watch = Watch::default();
        let first = watch.over(Of::Test("first"), limit, &sched, &heap);
        let second = watch.over(Of::Test("second"), limit, &sched, &heap);
        let shared = Arc::clone(watch.shared.as_ref().unwrap());
        let goes_on = || lock(&shared.running).as_ref().map(|r| r.number);
        drop(first);
        assert_eq!(goes_on(), Some(2));
        drop(second);
        assert_eq!(goes_on(), None);
        drop(watch.over(Of::TheEnd, None, &sched, &heap));
        assert_eq!(goes_on(), None, "without a limit");
    }
}
