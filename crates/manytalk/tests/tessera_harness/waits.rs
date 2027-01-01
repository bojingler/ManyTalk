//! What the machine made a case wait for: the longest write with a flush beside the files of the case,
//! and the longest time that a thread of the test slept beyond what it asked for.
//!
//! A node writes what it vouches for with a flush before it says so, and its loop waits for that
//! (§2.1): where a disk stands still for longer than an election timeout, the others elect another
//! leader, and a case may fail over it that finds nothing wrong on another day. From the files of such
//! a run one sees that nothing was written and not why. So every case says both times at its end, by the
//! clock of its processes' lines (`<name>.out`).

use std::io::{Seek, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the watch sleeps between two writes.
const EVERY: Duration = Duration::from_millis(250);

/// The longest of several waits, and when it began.
#[derive(Clone, Copy, Default)]
struct Longest {
    took: Duration,
    began: Option<Instant>,
}

impl Longest {
    fn take(&mut self, took: Duration, began: Instant) {
        if took >= self.took {
            *self = Longest {
                took,
                began: Some(began),
            };
        }
    }
}

#[derive(Default)]
struct Seen {
    writes: u64,
    written: Longest,
    /// When the write began that has not ended.
    writing: Option<Instant>,
    overslept: Longest,
    failed: Option<String>,
}

/// Writes and sleeps in turns until it is dropped.
pub struct Waits {
    seen: Arc<Mutex<Seen>>,
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Waits {
    /// A watch that writes one byte to the file `path` and flushes it, again and again. The file goes
    /// with it.
    pub fn at(path: &Path) -> Waits {
        let path = path.to_path_buf();
        let mut file = None;
        let its = path.clone();
        let write = move || {
            if file.is_none() {
                file = Some(std::fs::File::create(&its)?);
            }
            let file = file.as_mut().expect("the file");
            file.rewind()?;
            file.write_all(b".")?;
            file.sync_all()
        };
        Waits::of(write, move || drop(std::fs::remove_file(&path)))
    }

    /// A watch over how long `write` takes, which does `last` at its end.
    pub fn of(
        mut write: impl FnMut() -> std::io::Result<()> + Send + 'static,
        last: impl FnOnce() + Send + 'static,
    ) -> Waits {
        let (seen, over) = (Arc::new(Mutex::new(Seen::default())), Arc::default());
        let (its, ends) = (Arc::clone(&seen), Arc::clone(&over));
        let thread = std::thread::spawn(move || {
            let lock = || its.lock().unwrap_or_else(PoisonError::into_inner);
            while !AtomicBool::load(&ends, SeqCst) {
                let began = Instant::now();
                lock().writing = Some(began);
                let wrote = write();
                let mut seen = lock();
                seen.writing = None;
                seen.writes += 1;
                seen.written.take(began.elapsed(), began);
                if let Err(why) = wrote {
                    seen.failed.get_or_insert(why.to_string());
                }
                drop(seen);
                let began = Instant::now();
                std::thread::park_timeout(EVERY);
                lock()
                    .overslept
                    .take(began.elapsed().saturating_sub(EVERY), began);
            }
            drop(write);
            last();
        });
        Waits {
            seen,
            over,
            thread: Some(thread),
        }
    }

    /// Both times so far, a write that has not ended among them, by a clock that began at `zero`.
    pub fn told(&self, zero: Instant) -> String {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let mut written = seen.written;
        if let Some(began) = seen.writing {
            written.take(began.elapsed(), began);
        }
        let at = |longest: Longest| {
            let began = longest.began.unwrap_or(zero);
            began.saturating_duration_since(zero).as_secs_f64()
        };
        let mut told = format!(
            "the machine: of {} writes with a flush the longest took {:.3} s, from {:.3} s on; a \
             thread slept at most {:.3} s too long, from {:.3} s on",
            seen.writes,
            written.took.as_secs_f64(),
            at(written),
            seen.overslept.took.as_secs_f64(),
            at(seen.overslept),
        );
        if let Some(why) = &seen.failed {
            told = format!("{told}; a write failed: {why}");
        }
        told
    }
}

impl Drop for Waits {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}
