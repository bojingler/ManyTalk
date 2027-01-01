//! The directories that ManyTalk's own tests work in. A dependency of tests alone
//! (`[dev-dependencies]`): nothing of it is in the program.
//!
//! A test asks for [`directory`] and gets a fresh one in the system's temporary directory. When the
//! test has passed, the directory goes; when it has failed, it stays, for whoever looks for the
//! cause. Before, every test left its directory, most of them with a kernel image in it: 72 000
//! directories on four machines in two months.
//!
//! **How it knows.** The test harness runs each test on a thread of its own. What a test asks for is
//! written down for its thread, and removed when the thread ends, unless the thread has panicked. So
//! a helper can answer a path inside the directory and keep nothing alive for it, and a test needs
//! no guard. Three things follow:
//!
//! - Ask on the test's own thread. What another thread asks for goes when that thread ends.
//! - What every test of a file shares, kept in a `static`, outlives the test that made it: ask for
//!   [`shared`].
//! - A test that catches a panic of its own on purpose leaves its directory.
//!
//! A test process that is killed leaves the directories of the tests that were running.
//! `scripts/check.sh` gives its tests a temporary directory of the run's own, so nothing of them
//! stays there either.

use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, PoisonError};

/// A fresh, empty directory for the calling test, `<name>-<process id>` in the system's temporary
/// directory. It is removed when the test has passed.
///
/// # Panics
///
/// Where it cannot be made.
pub fn directory(name: &str) -> PathBuf {
    let path = path(name);
    fs::create_dir_all(&path)
        .unwrap_or_else(|error| panic!("cannot make {}: {error}", path.display()));
    path
}

/// The path that [`directory`] would answer, with nothing there: for a file, or for a directory that
/// the test makes itself or expects to be made. What is there is removed when the test has passed.
pub fn path(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    notice_panics();
    // What an earlier process with this id left.
    remove(&path);
    ASKED.with_borrow_mut(|asked| {
        if !asked.0.contains(&path) {
            asked.0.push(path.clone());
        }
    });
    path
}

/// A fresh directory for all tests of a process, in `target`, which is Cargo's scratch directory of
/// the build (`env!("CARGO_TARGET_TMPDIR")` in an integration test): for what a file's tests make
/// once and share.
///
/// Nothing tells a process's last test from the others, so the directory stays when the process ends,
/// and the next call, of whichever test binary of this build, removes those whose process has ended.
/// A lock that the operating system drops with its process tells which these are.
///
/// # Panics
///
/// Where it cannot be made, or the process has one of this name already.
pub fn shared(target: &Path, name: &str) -> PathBuf {
    /// The locks, held until the process ends.
    static HELD: Mutex<Vec<File>> = Mutex::new(Vec::new());
    let make = || -> io::Result<(PathBuf, File)> {
        let all = target.join("shared");
        fs::create_dir_all(&all)?;
        // One process at a time, so that none takes another's between its making and its lock.
        let gate = File::create(all.join("gate"))?;
        gate.lock()?;
        for entry in fs::read_dir(&all)? {
            let lock = entry?.path();
            if lock
                .extension()
                .is_some_and(|extension| extension == "lock")
                && File::open(&lock).is_ok_and(|file| file.try_lock().is_ok())
            {
                remove(&lock.with_extension(""));
                remove(&lock);
            }
        }
        let path = all.join(format!("{name}-{}", std::process::id()));
        let lock = File::create_new(path.with_extension("lock"))?;
        lock.lock()?;
        fs::create_dir(&path)?;
        Ok((path, lock))
    };
    let (path, lock) =
        make().unwrap_or_else(|error| panic!("no shared directory {name} in {target:?}: {error}"));
    HELD.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(lock);
    path
}

/// The paths that this thread asked for, removed when it ends.
struct Asked(Vec<PathBuf>);

thread_local! {
    static ASKED: RefCell<Asked> = const { RefCell::new(Asked(Vec::new())) };
    /// Whether this thread has panicked. The harness catches a test's panic, so at the thread's end
    /// `std::thread::panicking` no longer says so.
    static PANICKED: Cell<bool> = const { Cell::new(false) };
}

impl Drop for Asked {
    fn drop(&mut self) {
        if !PANICKED.get() {
            self.0.iter().for_each(|path| remove(path));
        }
    }
}

/// Has every panic from here on noted for its thread, before the hook that prints it.
fn notice_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PANICKED.set(true);
            before(info);
        }));
    });
}

/// Removes the file or the directory at `path`; a link itself, never what it leads to. What cannot be
/// removed is said on standard error and fails nothing.
fn remove(path: &Path) {
    // Windows refuses while a process that has just been stopped still has a file there open.
    let tries = if cfg!(windows) { 50 } else { 1 };
    for left in (0..tries).rev() {
        let removed = match fs::symlink_metadata(path) {
            Ok(what) if what.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
            Err(error) => Err(error),
        };
        match removed {
            Ok(()) => return,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(_) if left > 0 => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(error) => {
                let _ = writeln!(io::stderr(), "{} stays there: {error}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `work` answers on a thread of its own, as the harness runs a test: a panic is caught on
    /// the thread, which then ends as any other.
    fn as_a_test(work: impl FnOnce() -> PathBuf + Send + 'static) -> PathBuf {
        let answered = std::sync::Arc::new(Mutex::new(PathBuf::new()));
        let answer = std::sync::Arc::clone(&answered);
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let path = work();
                let fails = path.ends_with("fails");
                *answer.lock().unwrap() = path;
                assert!(!fails, "on purpose");
            }));
        })
        .join()
        .unwrap();
        let path = answered.lock().unwrap().clone();
        assert!(!path.as_os_str().is_empty(), "the work answered");
        path
    }

    #[test]
    fn a_test_that_passes_leaves_nothing() {
        let directory = as_a_test(|| {
            let inside = directory("mt-scratch-passes").join("a/b");
            fs::create_dir_all(&inside).unwrap();
            fs::write(inside.join("file"), "text").unwrap();
            inside
        });
        assert!(!directory.parent().unwrap().parent().unwrap().exists());
        let file = as_a_test(|| {
            let file = path("mt-scratch-file");
            assert!(!file.exists(), "nothing is there yet");
            fs::write(&file, "text").unwrap();
            file
        });
        assert!(!file.exists());
    }

    #[test]
    fn a_test_that_fails_keeps_its_directory() {
        let inside = as_a_test(|| {
            let inside = directory("mt-scratch-failing").join("fails");
            fs::write(&inside, "text").unwrap();
            inside
        });
        assert_eq!(fs::read_to_string(&inside).unwrap(), "text");
        fs::remove_dir_all(inside.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_directory_is_fresh_each_time() {
        let directory = || directory("mt-scratch-fresh");
        fs::write(directory().join("file"), "text").unwrap();
        assert_eq!(fs::read_dir(directory()).unwrap().count(), 0);
    }

    #[test]
    fn the_next_shared_directory_takes_those_of_ended_processes_alone() {
        let target = directory("mt-scratch-target");
        let all = target.join("shared");
        for (name, text) in [("ended-1", "old"), ("running-2", "in use")] {
            fs::create_dir_all(all.join(name)).unwrap();
            fs::write(all.join(name).join("file"), text).unwrap();
            fs::write(all.join(name).with_extension("lock"), "").unwrap();
        }
        // Without a lock beside it: nothing of ours.
        fs::create_dir(all.join("another")).unwrap();
        let running = File::open(all.join("running-2.lock")).unwrap();
        running.lock().unwrap();
        let mine = shared(&target, "mine");
        assert!(mine.is_dir() && mine.starts_with(&all));
        assert!(!all.join("ended-1").exists() && !all.join("ended-1.lock").exists());
        assert!(all.join("running-2/file").exists() && all.join("another").exists());
        let second = shared(&target, "second");
        assert!(mine.is_dir() && second.is_dir(), "this process's own stay");
    }
}
