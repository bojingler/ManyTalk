//! The take-over of writing (ADR-035 K.7, K6 (b); the administrator's decision D140; slice
//! WS-MV10): a process that serves a project read-only — another process held the project's lock,
//! WS-MV5's marker, when it started — takes writing over when that writer ends, killed or not.
//!
//! # Noticing the end
//!
//! The operating system releases a lock with its process, so the writer's end is the marker
//! coming free. The process that holds the floor — the supervisor's parent under `manytalk mcp`
//! and `serve --project --mcp` (it holds the marker across its child's restarts, slice WS-RJ2), a
//! browser-only `serve --project` itself — tries the marker every [`POLL`], K.8's poll period, in
//! the loop it runs anyway ([`FloorWatch::poll`]): a non-blocking `try_lock` ([`ProjectLock`]'s
//! `flock` on POSIX, `LockFileEx` on `mcp.held` on Windows, WS-K35's arm), no new loop and no
//! file watcher. A writer that stops and one that crashes look the same here.
//!
//! # Taking writing over, all or nothing
//!
//! When the try succeeds the process holds the marker ([`FloorChange::Took`]) — of two read-only
//! processes trying at once the system's lock lets exactly one win; the other's try fails, and it
//! stays read-only, naming the new writer from `mcp.lock` and `mcp.writer`
//! ([`FloorChange::Writer`]), as a third process started later does. The winner then does what a
//! writer's start does, in order ([`FloorWatch::took`]): it says what it is in `mcp.writer`,
//! removes the temporaries an interrupted write left and the images of read-only processes that are
//! gone, and — under a supervisor, through the control line `{"floor": …}` to its child
//! ([`floor_line`], [`FloorFeed`]) — its body opens the project's change journal as WS-RJ1's
//! start does ([`crate::journal::open_taking_over`]; `serve --project` without `--mcp` keeps none,
//! as at its start) and only then opens the host's floor ([`apply`],
//! [`crate::sources::Sources::take_over`]). Until the image has started that journal the host's
//! floor goes on naming the writer before — the poll's answer says `takingOver` until the image
//! read the journal's start record — so that the host and the image's tools refuse every write
//! (`readOnly`, as before) until the image has read the floor again (`SourcesWriter`,
//! `McpEndpoint`).
//!
//! # What the writer wrote
//!
//! The take-over writes no file. The files the writer changed since this process read them differ
//! from their bases, as the poll has listed them all along (`diverged`, K.8), and every write of
//! such a file is refused by the compare until the file is taken in — `adopt_changes` over MCP,
//! after the user's approval, or **Load from disk…** in the browser — or the process restarts
//! from the files; the notice of the take-over says so. A session the writer left in the change
//! journal without its `stop` — it was killed — is set aside as `build/journal/previous/1` and
//! never recovered, neither under this image, which was never its, nor by a later start, which
//! would restore files over what this process took in (`journal::Start::TakeOver`; a browser-only
//! server, which keeps no journal, `Journal::set_aside`): what the writer installed by evaluation
//! and never wrote is lost with it, which the notices say.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::host::HostSettings;
use crate::journal::{Journal, Value};
use crate::mcp::{Floor, ProjectLock};
use crate::sources::Sources;

/// How often a read-only process tries the project's marker: K.8's poll period, two seconds.
pub const POLL: Duration = Duration::from_secs(2);

/// A read-only process's watch on the project's marker (the module documentation).
#[derive(Debug)]
pub struct FloorWatch {
    /// The project's build directory, where the marker lives.
    build: PathBuf,
    /// The project's sources root, whose leftover temporaries the new writer removes.
    sources_root: PathBuf,
    /// The command, `mcp` or `serve`, which standard error's notes name.
    command: &'static str,
    /// The writer as this process names it now.
    words: String,
    /// What this process says it is in `mcp.writer` once it writes.
    describe: String,
    /// When the marker is tried next.
    next: Instant,
}

/// What a try of the marker found.
#[derive(Debug)]
pub enum FloorChange {
    /// The writer ended and this process holds the marker now: it writes.
    Took(ProjectLock),
    /// The writer is named by other words: another process writes now — a reader that took the
    /// marker first, a new start — when the `bool` says the holder changed ([`holder_of`]), else
    /// the same writer describes itself anew (a server that names its port once it serves).
    Writer(String, bool),
}

/// The holder a writer's words name — `process <pid>`, or `another process` —, the part before
/// the description ([`ProjectLock`]'s `<holder> — <what>`): the writer's identity, which a new
/// description of the same writer leaves as it was (the review of slice WS-MV10).
pub fn holder_of(words: &str) -> &str {
    words.split_once(" — ").map_or(words, |(holder, _)| holder)
}

impl FloorWatch {
    /// The watch of a process that serves the project read-only under `build`, `words` naming the
    /// writer, `describe` what it will say of itself as the writer.
    pub fn new(
        build: PathBuf,
        sources_root: PathBuf,
        command: &'static str,
        words: String,
        describe: String,
    ) -> FloorWatch {
        FloorWatch {
            build,
            sources_root,
            command,
            words,
            describe,
            next: Instant::now() + POLL,
        }
    }

    /// The marker tried, at most every [`POLL`]: [`FloorChange::Took`] when this process took it,
    /// [`FloorChange::Writer`] when another process writes under other words than before, `None`
    /// otherwise — and when the marker could not be tried, said on standard error.
    pub fn poll(&mut self, now: Instant) -> Option<FloorChange> {
        if now < self.next {
            return None;
        }
        self.next = now + POLL;
        match ProjectLock::take_or_mark(&self.build, self.command) {
            Ok(Floor::Writer(lock)) => Some(FloorChange::Took(lock)),
            Ok(Floor::ReadOnly(words)) if words != self.words => {
                let changed = holder_of(&words) != holder_of(&self.words);
                self.words.clone_from(&words);
                Some(FloorChange::Writer(words, changed))
            }
            Ok(Floor::ReadOnly(_)) => None,
            Err(message) => {
                errln!(
                    "manytalk {}: cannot try the project's lock ({message}); this process stays read-only",
                    self.command
                );
                None
            }
        }
    }

    /// What a writer's start does, done by the new writer (the module documentation): `lock`
    /// describes it in `mcp.writer`, and the temporaries an interrupted write left and the images
    /// of read-only processes that are gone are removed, each named on standard error.
    pub fn took(&self, lock: &ProjectLock) {
        lock.describe(&self.describe);
        errln!(
            // ADR-035 K.7.
            "manytalk {}: {} ended; this process took writing the project over",
            self.command,
            self.words
        );
        for removed in crate::mcp::remove_leftover_temporaries(&self.sources_root) {
            errln!(
                "manytalk {}: removed {}, a temporary file an interrupted write left",
                self.command,
                removed.display()
            );
        }
        crate::mcp::remove_readonly_leftovers(&self.build, self.command);
    }
}

/// The parent's word on the floor for its supervised child (slice WS-MV10): `None` until a word
/// came, then the latest — `None` inside for "this process writes now", the writer's words for
/// "another process writes, named so". The child's demultiplexer puts it; the body takes it
/// between two slices ([`apply`]).
#[derive(Clone, Debug, Default)]
pub struct FloorFeed(Arc<Mutex<Option<Option<String>>>>);

impl FloorFeed {
    /// The parent's word `read_only`: `None` when the child writes now.
    pub fn put(&self, read_only: Option<String>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(read_only);
    }

    /// The latest word not taken yet.
    pub fn take(&self) -> Option<Option<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The control line that tells a supervised child its floor: `{"floor": {"writes": true}}`, or
/// `{"floor": {"writes": false, "readOnly": …}}` — the start line's floor fields
/// ([`crate::supervisor::floor_fields`]), read as fail-safe as the start line
/// ([`crate::supervisor::read_only_word`]).
pub fn floor_line(read_only: Option<&str>) -> Value {
    Value::object([(
        "floor",
        Value::Object(crate::supervisor::floor_fields(read_only)),
    )])
}

/// A body's application of its parent's word (between two slices, on the host loop's thread):
/// `None` — this process writes now — opens the project's change journal through `open_journal`
/// — for a command that keeps none, sets aside the session a killed writer left
/// ([`crate::journal::Journal::set_aside`]) —, which answers the journal and whether a session
/// was set aside; grants the journal to every worker's host, and only then opens the host's
/// floor, which keeps naming the writer before and says `takingOver` until the image read the
/// journal's start; answers the journal. A writer's words keep the floor read-only and name the
/// new writer; answers `None`.
pub fn apply(
    word: Option<String>,
    sources: Option<&Arc<Sources>>,
    settings: &HostSettings,
    open_journal: impl FnOnce() -> (Option<Arc<Journal>>, bool),
) -> Option<Arc<Journal>> {
    match word {
        None => {
            let (journal, set_aside) = open_journal();
            *settings.journal.borrow_mut() = journal.clone();
            if let Some(sources) = sources {
                sources.take_over(
                    journal.is_some(),
                    set_aside.then(|| crate::journal::SET_ASIDE.to_string()),
                );
            }
            journal
        }
        Some(words) => {
            if let Some(sources) = sources {
                sources.set_writer(words);
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("manytalk-takeover-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("build")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        dir
    }

    /// The watch tries the marker no sooner than its period, takes it once the writer released
    /// it, and of two readers that try at once exactly one wins, the other naming it.
    #[test]
    fn a_reader_takes_the_marker_once_the_writer_ended_and_one_of_two_wins() {
        let dir = scratch("watch");
        let build = dir.join("build");
        let Floor::Writer(writer) = ProjectLock::take_or_mark(&build, "mcp").unwrap() else {
            panic!("the first process writes");
        };
        writer.describe("the first writer");
        let words = |floor| match floor {
            Floor::ReadOnly(words) => words,
            Floor::Writer(_) => panic!("a second process reads"),
        };
        let first = words(ProjectLock::take_or_mark(&build, "mcp").unwrap());
        let watch = |name: &str| {
            FloorWatch::new(
                build.clone(),
                dir.join("src"),
                "mcp",
                first.clone(),
                format!("reader {name}"),
            )
        };
        let (mut one, mut two) = (watch("one"), watch("two"));
        let now = Instant::now();
        assert!(one.poll(now).is_none(), "not before its period");
        assert!(one.poll(now + POLL).is_none(), "the writer still holds it");
        writer.release();
        let mut later = now + POLL * 2;
        let won = match one.poll(later) {
            Some(FloorChange::Took(lock)) => lock,
            other => panic!("the first reader takes it: {other:?}"),
        };
        one.took(&won);
        later += POLL;
        match two.poll(later) {
            Some(FloorChange::Writer(words, changed)) => {
                assert!(words.contains(&std::process::id().to_string()), "{words}");
                assert!(words.contains("reader one"), "{words}");
                // One test process is both writers: the same holder, a new description.
                assert!(!changed, "{words}");
            }
            other => panic!("the second reader names the new writer: {other:?}"),
        }
        assert!(
            two.poll(later + POLL).is_none(),
            "the same words are no change"
        );
        assert_eq!(holder_of("process 7 — manytalk mcp"), "process 7");
        assert_eq!(holder_of("another process"), "another process");
        won.release();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The parent's word reaches the body once; a journal opened first, the floor opened after.
    #[test]
    fn the_word_opens_the_journal_before_the_floor() {
        let dir = scratch("apply");
        let sources =
            Arc::new(Sources::take(&dir.join("src"), Some("process 7".to_string())).unwrap());
        let settings = HostSettings::default();
        let feed = FloorFeed::default();
        assert!(feed.take().is_none());
        feed.put(Some("process 8".to_string()));
        let word = feed.take().unwrap();
        assert!(feed.take().is_none(), "a word is taken once");
        assert!(apply(word, Some(&sources), &settings, || unreachable!()).is_none());
        assert_eq!(sources.read_only().as_deref(), Some("process 8"));
        feed.put(None);
        let journal = Journal::open(&dir.join("build"), &dir.join("src"))
            .unwrap()
            .journal;
        let opened = apply(feed.take().unwrap(), Some(&sources), &settings, || {
            assert!(
                sources.read_only().is_some(),
                "the floor opens after the journal"
            );
            (Some(Arc::clone(&journal)), false)
        });
        assert!(opened.is_some());
        assert!(settings.journal.borrow().is_some());
        // The writer before stays named until the image read the journal's start record.
        assert_eq!(sources.read_only().as_deref(), Some("process 8"));
        sources.journal_started();
        assert!(sources.read_only().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
