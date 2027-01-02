//! The host's half of recovery (ADR-035 J.3 to J.8; the administrator's decision D122; slice
//! WS-RJ1): a project's change journal and its snapshots under `<project>/build/journal/`, the
//! journal's primitives, and recovery's file work — reading the journal as untrusted data,
//! restoring the sources root to a unit's snapshot — before the image is built afresh.
//!
//! # The layout (J.3, J.8)
//!
//! | Path under `build/journal/` | What |
//! |---|---|
//! | `journal.jsonl` | the session's journal: JSON Lines, appended through `fileAppend`, never rewritten |
//! | `units/<n>.json` | unit *n*'s manifest: every Tonel file of the sources root with its SHA-256 |
//! | `store/` | the files' contents, each once however many units share it: in a file of its own, or many in one pack ([`store`]) |
//! | `writes` | the hash and the path of every source file that the image began to write after the last unit, noted before the write, and with a `-` if it failed |
//! | `previous/1/` to `previous/4/` | the four sessions before this one, each a `journal.jsonl` and its `units/` |
//!
//! Every directory is created owner-only (0700 on POSIX) and every file 0600; a symbolic link on
//! the journal's path, or where a directory or the journal is expected, is refused. On Windows
//! `build/journal/` is checked and repaired at every start ([`mt_platform::make_owner_only_dir`];
//! slice WS-W2): exactly the ACL a directory under the user's profile inherits — the user, `SYSTEM`
//! and the Administrators, protected from its parent's —, the user the owner of it and of all it
//! holds, and everything inside inheriting the three entries alone; a project elsewhere inherited
//! its drive's, which on the administrator's Windows machine let every authenticated user modify
//! the journal and every member of `Users` read it (read by WS-W2). A failure leaves the session
//! without a journal; a file system without ACLs (FAT, exFAT) keeps one, every user's to read, and
//! says so on standard error and in the start's record (`notes`).
//!
//! # Sessions
//!
//! A session's journal ends with a `stop` line when the endpoint stopped cleanly. A start that
//! finds such a journal, or none, begins a new session: the old one moves to `previous/1` (the
//! older ones shift, the fifth is removed: five sessions kept, J.8), the store keeps only what a
//! kept manifest or recovery names, and the units and sequence numbers start afresh. A start that
//! finds a journal **without** its `stop` — the image's process crashed, was killed or did not
//! finish its stop — continues that session: it recovers to the last closed unit (J.4) and goes on
//! appending, its units and sequence numbers going on, so that what follows the unit stays offered
//! by the numbers the agent saw. A rewind (`rewind_image`, J.7) is a recovery within the session
//! too. A file that somebody edited stays as it is, and with it the files of the same change
//! ([`Journal::hands`]). A torn last line is dropped before anything is appended; a line that fails validation
//! stops the reading at it, and the journal from it on is moved aside (`journal.rest-<ms>`) and
//! reported: on standard error, and in the start's record (`setAside`), from which `image_info` tells
//! how many lines lie there and where.
//!
//! # The primitives (`corpus/Web-Server/PRIMITIVES.md`)
//!
//! | Name | Arguments | Answer |
//! |---|---|---|
//! | `fileAppend` | the journal's path, one line ending in a line feed, `sync` (0 or 1) | the journal's size after it |
//! | `sourcesSnapshot` | the unit | the snapshot's JSON: `unit`, `manifest`, `files`, `bytes`, `stored` |
//! | `sourcesCompare` | — | JSON: `matches`, and when not the files `changed`, `added`, `removed` and the `unit` they match |
//! | `sourcesWritten` | a path relative to the sources root | the SHA-256 of the bytes this process last wrote there, or `nil` |
//! | `journalRecovery` | — | the start's record (JSON): the journal's path and cap, the next sequence number and unit, the recovery's report |
//! | `journalEntry` | a sequence number | the offered entry's lines (JSON), read and validated again, or `nil` |
//!
//! `fileAppend` is confined to one file, the journal, opened once at the start (a link put on its
//! path later reaches nothing), and capped at [`CAP`]: an append past it is refused, and the
//! image's recorder closes the journal before, with a last line saying so (J.3).
//!
//! # The rewind's detection (J.7)
//!
//! The host follows every `fileWrite` into the sources root — its new hash noted before the write
//! starts, kept once it succeeded —, so that `sourcesCompare` knows what the root should hold: the
//! last snapshot and the writer's writes since. Sizes and modification times first; a file whose
//! differ is hashed, and so is one whose expected stamp was read within
//! `crate::sources::SETTLED_AFTER` of the file's last write (slice WS-W2, git's "racily clean"
//! rule). A root that no longer matches is compared with every unit's manifest, the
//! latest first, to name the unit the files are.
//!
//! # What relies on the lock
//!
//! The project's lock (ADR-035 C.3; `crate::mcp::ProjectLock`) makes one process the writer of a
//! project, and this module relies on it here alone — the list ADR-035 K (the administrator's
//! decision D139: several writers, no lock; proposed) replaces:
//!
//! 1. *One journal per project* ([`Layout::session_dir`]): one process appends, so sequence
//!    numbers and units are one session's.
//! 2. *A journal without its `stop` was a crash* ([`Journal::open`]): no other process can be
//!    appending to it; K.6 would tell a live session by a lock held on its journal. A read-only
//!    process that takes writing over (K.7; slice WS-MV10) holds the lock its writer left, so the
//!    writer is gone: it ends such a session rather than recovering it ([`Start::TakeOver`]).
//! 3. *The rotation* moves the last session's journal at a start: no live process owns it.
//! 4. *Recovery restores and removes files* ([`Journal::rewind`], the start's recovery): no other
//!    process writes the sources root meanwhile, and a hash this process did not write is a hand
//!    edit, kept — K.6 would ask every kept journal whose write it was.
//! 5. *The rewind's detection* ([`Journal::compare`]): the host knows this process's writes alone,
//!    so another writer's write looks like a hand edit. Since the review (ADR-035 K.6, D140) a
//!    difference refuses only a call whose target's file differs (the endpoint's
//!    `refusesForFiles:`), each file attributed to the unit that holds it as it is; telling another
//!    session's write from a hand edit (K.4's attribution) needs K.6's journals.
//! 6. *Unit numbers and manifests* (`units/<n>.json`, refused when it exists) are one session's.
//! 7. *The shared store's collection and `previous/`* (`rotate`, `collect_store`): a start
//!    renumbers `previous/` and removes the store's files no kept manifest or recovery names,
//!    while no other session stores a file or rotates — K.6's sessions would each keep their own
//!    directory and collect only what no live session names.
//!
//! Every line carries the session's id and its writer (a workspace, a browser session, an
//! evaluation, the recovery) so that whose change is whose stays readable when K.6 lets several
//! sessions share a project.

pub(crate) mod json;
mod read;
mod store;

pub(crate) use read::is_listed_path;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use mt_boot::sha256::{hex, sha256};

use crate::sources::{path_under, walk};

pub use json::Value;
use read::{Kind, MethodState, Reading};
use store::{PACK_BYTES, Store};

/// The journal's directory under a project's `build/`.
pub const JOURNAL_DIR: &str = "journal";
/// The session's journal file.
pub const JOURNAL_FILE: &str = "journal.jsonl";
/// The size cap of a journal (J.3): 256 MiB.
pub const CAP: u64 = 256 << 20;
/// How many sessions are kept, this one included (J.8).
pub const SESSIONS_KEPT: usize = 5;
/// The largest source file a snapshot copies (as `fileRead`'s limit).
pub const MAX_FILE: u64 = 16 << 20;
/// How many offered entries the start's record lists (the rest counted).
pub const OFFERED_LISTED: usize = 2000;

/// How many of the session's closed units a recovery's record lists, newest first (slice WS-MC5):
/// `image_info`'s journal names them with their labels and times, so that the unit a rewind goes
/// back to is chosen by what it holds, not by its number alone.
pub const UNITS_LISTED: usize = 8;
/// How many differing files a comparison attributes to a unit.
const LISTED_FILES: usize = 200;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The paths of a project's journal directory.
#[derive(Clone, Debug)]
pub struct Layout {
    dir: PathBuf,
}

impl Layout {
    /// The layout under `build`, a project's build directory.
    pub fn under(build: &Path) -> Layout {
        Layout {
            dir: build.join(JOURNAL_DIR),
        }
    }

    /// `build/journal/`.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The directory of the session's journal and units — the one function that names it, so
    /// that ADR-035 K.6's journal per session (`build/journal/<session>/`, proposed for several
    /// writers, D139) is a change here alone. Today the project's one session at a time lives at
    /// the top, which relies on the lock (the module documentation, "What relies on the lock").
    pub fn session_dir(&self) -> PathBuf {
        self.dir.clone()
    }

    /// `journal.jsonl`.
    pub fn journal(&self) -> PathBuf {
        self.session_dir().join(JOURNAL_FILE)
    }

    /// `units/`.
    pub fn units(&self) -> PathBuf {
        self.session_dir().join("units")
    }

    /// Unit `n`'s manifest.
    pub fn unit(&self, n: u64) -> PathBuf {
        self.units().join(format!("{n}.json"))
    }

    /// `store/`.
    pub fn store(&self) -> PathBuf {
        self.dir.join("store")
    }

    /// The stored contents of `hash`, where they have a file of their own.
    #[cfg(test)]
    pub fn stored(&self, hash: &str) -> PathBuf {
        self.store().join(hash)
    }

    /// `writes`: the writes begun after the last unit ([`Journal::note_write`]).
    pub fn writes(&self) -> PathBuf {
        self.dir.join("writes")
    }

    /// `previous/`.
    pub fn previous(&self) -> PathBuf {
        self.dir.join("previous")
    }
}

/// A directory that must be a real one: created owner-only when missing, made owner-only when it
/// exists, refused when a link or something else is there.
fn private_dir(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_dir() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|error| {
                    format!("cannot make {} owner-only: {error}", path.display())
                })?;
            }
            Ok(())
        }
        Ok(_) => Err(format!(
            "{} is not a directory (a link or a file is there); the change journal refuses it",
            path.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // On Windows the directory inherits its parent's ACL: under `build/journal/`, which
            // `Journal::open` makes its user's alone first, that one's (J.8; slice WS-W2).
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder
                .create(path)
                .map_err(|error| format!("cannot create {}: {error}", path.display()))
        }
        Err(error) => Err(format!("cannot use {}: {error}", path.display())),
    }
}

/// Opens `path` for writing as a new owner-only file.
fn create_private(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

static WRITES: AtomicU64 = AtomicU64::new(0);

/// The temporary file a write of `path` goes through: `.<name>.writing-<pid>-<n>` beside it, the
/// name `manytalk mcp`'s start removes when its writer is gone.
fn temporary_beside(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.writing-{}-{n}", std::process::id()))
}

/// What a second name of a source file begins with, behind the file's own: what the file held while a unit is put
/// back ([`Step`]). It is none of the names that a start clears away unseen.
const BEFORE: &str = ".before-";

/// A second name of the source file `path`: `.<name>.before-<pid>-<n>` beside it.
fn second_name(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}{BEFORE}{}-{n}", std::process::id()))
}

/// Clears the second names away that a process left which ended while it put a unit back. What one holds is in
/// the store, or in the file itself. Where it is in neither, somebody has edited the file in that moment: it is
/// kept under a name that a person finds, and the answer has a sentence for each.
fn clear_second_names(sources: &Path, store: &Store) -> Vec<String> {
    let mut kept = Vec::new();
    for dir in fs::read_dir(sources).into_iter().flatten().flatten() {
        if !dir.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some((own, _)) = (name.strip_prefix('.')).and_then(|rest| rest.split_once(BEFORE))
            else {
                continue;
            };
            let Ok(bytes) = fs::read(file.path()) else {
                continue;
            };
            let hash = hex(&sha256(&bytes));
            let target = file.path().with_file_name(own);
            if store.holds(&hash) || holds(&target, Some(&hash)) {
                let _ = fs::remove_file(file.path());
            } else {
                let path = keep_beside(&target, &file.path());
                kept.push(format!(
                    "{}/{own} was being put back when the process ended, and somebody had changed it: what was written then is in {}",
                    dir.file_name().to_string_lossy(),
                    path.display()
                ));
            }
        }
    }
    kept
}

/// Gives `old`, which holds what somebody wrote into the source file `target`, a name that a person finds and no
/// build reads. Answers it, or `old` where that fails.
fn keep_beside(target: &Path, old: &Path) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    (1..1_000)
        .map(|k| target.with_file_name(format!("{name}.edited-{k}")))
        .find(|path| fs::symlink_metadata(path).is_err())
        .filter(|path| fs::rename(old, path).is_ok())
        .unwrap_or_else(|| old.to_path_buf())
}

/// Forces what was written to `file` to the device. Every forced write of the journal is made here, which the
/// tests count: each takes some milliseconds, and the image waits for it.
fn force(file: &File) -> std::io::Result<()> {
    #[cfg(test)]
    tests::FORCED.with(|count| count.set(count.get() + 1));
    file.sync_all()
}

/// Writes `bytes` to `path` owner-only and atomically: a temporary file beside it, synced and
/// renamed over it.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temporary = temporary_beside(path);
    let written = (|| -> std::io::Result<()> {
        let mut file = create_private(&temporary)?;
        file.write_all(bytes)?;
        force(&file)?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    Ok(())
}

pub(crate) fn read_limited(path: &Path) -> Result<Vec<u8>, String> {
    #[cfg(test)]
    tests::READ.with(|count| count.set(count.get() + 1));
    let meta = fs::symlink_metadata(path).map_err(|error| format!("cannot read: {error}"))?;
    if !meta.file_type().is_file() {
        return Err("not a regular file".to_string());
    }
    if meta.len() > MAX_FILE {
        return Err(format!("larger than {MAX_FILE} bytes"));
    }
    fs::read(path).map_err(|error| format!("cannot read: {error}"))
}

/// A unit's manifest: every file's path and SHA-256.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The files, by relative path.
    pub files: BTreeMap<String, String>,
}

impl Manifest {
    fn render(&self, unit: u64, sizes: &BTreeMap<String, u64>) -> String {
        let files = self
            .files
            .iter()
            .map(|(path, hash)| {
                Value::object([
                    ("path", Value::str(path)),
                    ("sha256", Value::str(hash)),
                    ("size", Value::count(sizes.get(path).copied().unwrap_or(0))),
                ])
            })
            .collect();
        json::render(&Value::object([
            ("format", Value::Int(1)),
            ("unit", Value::count(unit)),
            ("files", Value::Array(files)),
        ]))
    }

    /// Reads a manifest as untrusted data: its format, its unit, every path a Tonel file of a
    /// package and every hash one, no path twice.
    fn parse(bytes: &[u8], unit: u64) -> Result<Manifest, String> {
        let value = json::parse(bytes).map_err(|error| format!("not JSON: {error}"))?;
        if value.get("format") != Some(&Value::Int(1)) {
            return Err("not a manifest of format 1".to_string());
        }
        if value.get("unit").and_then(Value::as_int) != i64::try_from(unit).ok() {
            return Err(format!("not unit {unit}'s manifest"));
        }
        let files = value
            .get("files")
            .and_then(Value::as_array)
            .ok_or("no files")?;
        let mut manifest = Manifest::default();
        for file in files {
            let path = file
                .get("path")
                .and_then(Value::as_str)
                .ok_or("a file without a path")?;
            let hash = file
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or("a file without a hash")?;
            if !read::is_listed_path(path) || !read::is_hash(hash) {
                return Err(format!(
                    "{path:?} is no Tonel file of a package, or its hash none"
                ));
            }
            if manifest
                .files
                .insert(path.to_string(), hash.to_string())
                .is_some()
            {
                return Err(format!("{path} is named twice"));
            }
        }
        Ok(manifest)
    }
}

/// What the host expects a file of the sources root to be.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Expected {
    size: u64,
    modified: Option<SystemTime>,
    hash: String,
    /// When `size` and `modified` were read (the moment before the metadata was): whether they
    /// stand for `hash` is `crate::sources::settled_at` that time (slice WS-W2).
    checked: SystemTime,
}

/// A `fileWrite` into the sources root in progress.
#[derive(Clone, Debug)]
struct PendingWrite {
    rel: String,
    hash: String,
    /// When the write started: the time its stamp counts as read at its end, since the bytes are
    /// not read again then (the review of slice WS-W2, n1) — a write that ends late is no proof
    /// that nothing else wrote within its tick.
    started: SystemTime,
}

/// What the host keeps of an open journal, behind one lock.
#[derive(Default)]
struct State {
    expected: BTreeMap<String, Expected>,
    pending: BTreeMap<u64, PendingWrite>,
    operations: BTreeMap<u64, u64>,
    written: BTreeMap<String, String>,
    record: String,
    offsets: BTreeMap<u64, Vec<(u64, usize)>>,
    /// The journal of the session before, when its reading stopped and it was not continued: the lines
    /// that were not read, and where it lies.
    unread: Option<(usize, String)>,
}

/// Why a recovery runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A start that found the session's journal without its `stop`.
    Crash,
    /// `rewind_image`, in the running session.
    Rewind,
}

impl Reason {
    fn name(self) -> &'static str {
        match self {
            Reason::Crash => "crash",
            Reason::Rewind => "rewind",
        }
    }
}

/// A project's open change journal, shared by the hosts of every worker
/// ([`crate::host::HostSettings::journal`]) and kept across the restarts of a rewind.
pub struct Journal {
    layout: Layout,
    store: Store,
    session: String,
    sources: PathBuf,
    path_text: String,
    file: Mutex<File>,
    state: Mutex<State>,
    tokens: AtomicU64,
    /// The last poll's walk, and the writes before it ([`Journal::leave`]).
    left: Mutex<Option<(u64, walk::Walk)>>,
    writes: AtomicU64,
}

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Journal")
            .field("dir", &self.layout.dir)
            .field("sources", &self.sources)
            .finish_non_exhaustive()
    }
}

/// Which start opens the journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// A process's own start, or a restart: a session a crash left is continued and recovered.
    Fresh,
    /// A read-only process that took writing over (ADR-035 K.7; slice WS-MV10): its image runs
    /// already, so a session a crash left is ended, never recovered under it.
    TakeOver,
}

/// What a start found and did, for standard error.
#[derive(Debug)]
pub struct Opened {
    /// The journal.
    pub journal: Arc<Journal>,
    /// One sentence per thing worth telling: a session rotated, a recovery, a journal unreadable.
    pub notes: Vec<String>,
    /// A take-over (slice WS-MV10) set aside a session the writer before left without its `stop`,
    /// as `previous/1` ([`SET_ASIDE`]).
    pub set_aside: bool,
}

/// Where a take-over sets aside the session a killed writer left (slice WS-MV10; the review's 3):
/// the newest kept session, relative to the project's directory — a later start shifts it on.
pub const SET_ASIDE: &str = "build/journal/previous/1";

impl Journal {
    /// Opens the journal of the project whose build directory is `build` and whose sources root
    /// is `sources` (the module documentation): a new session, or the crashed one continued after
    /// its recovery to the last closed unit, the sources root restored as J.4 says.
    pub fn open(build: &Path, sources: &Path) -> Result<Opened, String> {
        Self::open_as(build, sources, Start::Fresh)
    }

    /// Opens the journal as [`open`](Self::open) does, for `start`: at a take-over (ADR-035 K.7;
    /// slice WS-MV10) a journal without its `stop` is the session of the writer that ended —
    /// killed or crashed —, whose recovery would restore files under this process's live image,
    /// which was never that session's: it is kept as the previous session, and a new one begins.
    pub fn open_as(build: &Path, sources: &Path, start: Start) -> Result<Opened, String> {
        match fs::symlink_metadata(build) {
            Ok(meta) if meta.file_type().is_dir() => {}
            _ => {
                return Err(format!(
                    "{} is not a directory; the change journal needs it",
                    build.display()
                ));
            }
        }
        let sources = sources
            .canonicalize()
            .map_err(|error| format!("cannot use the sources root: {error}"))?;
        let layout = Layout::under(build);
        private_dir(layout.dir())?;
        let mut notes = Vec::new();
        // J.8 (slice WS-W2): on Windows the top directory checked and repaired before anything is
        // made inside it, which inherits its ACL; what an earlier start or anyone else made there
        // is the user's and inherits it alone. On POSIX `private_dir` set 0700.
        #[cfg(windows)]
        if let mt_platform::Access::Unprotected(file_system) =
            mt_platform::make_owner_only_dir(layout.dir())?
        {
            notes.push(format!(
                "the change journal's directory {} is on a file system without access control \
                 ({file_system}): every user of this machine can read and change it, the \
                 sources of evaluations and their print strings among it",
                layout.dir().display()
            ));
        }
        for dir in [layout.units(), layout.store(), layout.previous()] {
            private_dir(&dir)?;
        }
        let store = Store::new(layout.store());
        let path = layout.journal();
        let existing = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_file() => Some(
                fs::read(&path)
                    .map_err(|error| format!("cannot read {}: {error}", path.display()))?,
            ),
            Ok(_) => {
                return Err(format!(
                    "{} is not a regular file (a link or a directory is there); the change journal refuses it",
                    path.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        let mut set_aside = false;
        let mut unfinished = None;
        let mut unread = None;
        let continued = match &existing {
            None => None,
            Some(bytes) => {
                let reading = read::read(bytes);
                if let Some((line, reason)) = &reading.stopped {
                    notes.push(format!(
                        "the journal's line {line} did not read ({reason}): the reading stopped there"
                    ));
                    let lines = whole_lines(bytes) - reading.lines.len();
                    unread = Some((lines, format!("{SET_ASIDE}/{JOURNAL_FILE}")));
                }
                let ended_by_take_over = start == Start::TakeOver
                    && !reading.ended_cleanly()
                    && !reading.closed_units().is_empty();
                if ended_by_take_over {
                    notes.push(format!(
                        // ADR-035 K.7.
                        "{TAKEN_OVER_NOTE}: it is kept as the previous one, {SET_ASIDE}"
                    ));
                }
                set_aside = ended_by_take_over;
                unfinished = manifests_without_a_line(&reading, &layout.units());
                if ended_by_take_over
                    || reading.ended_cleanly()
                    || reading.closed_units().is_empty()
                {
                    if reading.lines.is_empty() && reading.stopped.is_some() {
                        notes.push(
                            "the journal could not be read: it is kept as the previous session's and a new session begins".to_string(),
                        );
                    }
                    None
                } else {
                    // What follows the line is set aside beside the journal, which goes on.
                    unread = None;
                    Some(reading)
                }
            }
        };
        if continued.is_none() {
            if unfinished == Some(0) {
                // A start that was ended before its first unit has nothing that anybody could go back to, and
                // five of them would have pushed out every session that has.
                let unknown = drop_session(&layout, &store)?;
                notes.extend(unknown);
                notes.push(
                    "the start before this one ended before its first unit: there is nothing of it to keep, and the sessions before it stay".to_string(),
                );
            } else if existing.is_some() {
                if let Some(count) = unfinished {
                    notes.push(format!(
                        "the change journal names no unit, and {} has {count}: the session is kept as the previous one",
                        layout.units().display()
                    ));
                }
                // One manifest may be that of a start that was ended before the unit's line. Of such starts one is
                // kept, the last.
                let before = layout.previous().join("1");
                let replaces = unfinished == Some(1)
                    && fs::read(before.join(JOURNAL_FILE)).is_ok_and(|bytes| {
                        let reading = read::read(&bytes);
                        manifests_without_a_line(&reading, &before.join("units")) == Some(1)
                    });
                let unknown = rotate(&layout, &store, replaces)?;
                notes.extend(unknown);
                notes.push(format!(
                    "a new session of the change journal begins; the {} sessions before it are kept under {}",
                    SESSIONS_KEPT - 1,
                    layout.previous().display()
                ));
            }
            create_private(&path)
                .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
        }
        store.refresh();
        notes.extend(clear_second_names(&sources, &store));
        if continued.is_none() {
            notes.extend(store.unread());
        }
        if let Some(reading) = &continued
            && (reading.torn || reading.stopped.is_some())
        {
            set_aside_rest(&path, reading.valid_bytes, &mut notes)?;
        }
        let file = File::options()
            .append(true)
            .open(&path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_file() => {}
            _ => return Err(format!("{} is no regular file", path.display())),
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("cannot make {} owner-only: {error}", path.display()))?;
        }
        let path_text = path
            .to_str()
            .ok_or_else(|| format!("{} is not valid UTF-8", path.display()))?
            .to_string();
        // The session's id (ADR-035 K.6, proposed): 16 hexadecimal digits of operating-system
        // entropy at a new session's start, kept by a session a crash left and its recovery
        // continues; every line carries it, so that whose change is whose stays readable when
        // several sessions share a project.
        let session = match continued.as_ref().and_then(Reading::session) {
            Some(session) => session,
            None => {
                mt_net::entropy::hex_token(8).map_err(|error| format!("no session id: {error}"))?
            }
        };
        let journal = Arc::new(Journal {
            layout,
            store,
            session,
            sources,
            path_text,
            file: Mutex::new(file),
            state: Mutex::new(State {
                unread,
                ..State::default()
            }),
            tokens: AtomicU64::new(1),
            left: Mutex::new(None),
            writes: AtomicU64::new(0),
        });
        match continued {
            None => {
                // A new session: the writers of the session before (`previous/1`), if any —
                // carried into this session's journal as its first line (slice WS-MV7, its
                // review's m1), so that a session that changes nothing does not erase them.
                let before = journal.session_before();
                let writers = read::last_writers(&before, before.lines.len());
                let next_seq = journal.carry_writers(&writers)?;
                let record =
                    journal.record_of(next_seq, 0, "new", None, Value::Null, &notes, writers);
                lock(&journal.state).record = record;
            }
            Some(reading) => {
                let unit = reading.recovery_target().expect("a closed unit");
                let report = journal.recover(&reading, unit, Reason::Crash, false, Value::Null)?;
                notes.push(report);
            }
        }
        Ok(Opened {
            journal,
            notes,
            set_aside,
        })
    }

    /// At a take-over that keeps no journal — a browser-only `serve --project` (slice WS-MV10;
    /// the review's 2) —: a session the writer before left without its `stop` is set aside as the
    /// previous one ([`SET_ASIDE`]), as [`Start::TakeOver`] sets it aside, so that no later start
    /// recovers it and restores, over what this process took in and built on, the files the
    /// writer wrote in its open unit. Answers whether a session was set aside.
    pub fn set_aside(build: &Path) -> Result<bool, String> {
        let layout = Layout::under(build);
        let path = layout.journal();
        let bytes = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_file() => fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?,
            _ => return Ok(false),
        };
        let reading = read::read(&bytes);
        if reading.ended_cleanly() || reading.closed_units().is_empty() {
            return Ok(false);
        }
        let store = Store::new(layout.store());
        for unknown in rotate(&layout, &store, false)? {
            errln!("manytalk: {unknown}");
        }
        Ok(true)
    }

    /// The journal's directory.
    #[cfg(test)]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Recovers to `unit` — the last closed one when `None` — within the running session
    /// (`rewind_image`, J.7): the journal read again, the sources root restored (J.4 item 1),
    /// and the record the next image reads made, carrying `pending`, the call the image that
    /// asked left for the next one to answer. Answers a sentence for standard error.
    pub fn rewind(&self, unit: Option<u64>, force: bool, pending: Value) -> Result<String, String> {
        let path = self.layout.journal();
        let bytes =
            fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let reading = read::read(&bytes);
        let unit = match unit {
            Some(unit) => unit,
            None => *reading
                .closed_units()
                .last()
                .ok_or("no unit is closed: there is nothing to rewind to")?,
        };
        if reading.unit_line(unit).is_none() {
            return Err(format!(
                "no unit {unit} is closed in this session's journal"
            ));
        }
        self.recover(&reading, unit, Reason::Rewind, force, pending)
    }

    /// A new session's first line, `writers` (slice WS-MV7, its review's m1): the latest writers
    /// it starts from, the session before's, at seq 1 in unit 0 — as many as fit a line, the
    /// rest left out (a writer of a target left out is no longer known: its next write asks no
    /// one, as before the record existed) —, synced. Nothing when there are none. Answers the
    /// next seq, the image's first.
    fn carry_writers(&self, writers: &[Value]) -> Result<u64, String> {
        if writers.is_empty() {
            return Ok(1);
        }
        let budget = read::MAX_LINE / 2;
        let mut kept = Vec::new();
        let mut size = 0;
        for writer in writers {
            let length = json::render(writer).len() + 1;
            if size + length > budget {
                break;
            }
            size += length;
            kept.push(writer.clone());
        }
        let line = json::render(&Value::object([
            ("seq", Value::count(1)),
            ("session", Value::str(&self.session)),
            ("time", Value::Int(now_millis())),
            ("unit", Value::count(0)),
            ("kind", Value::str("writers")),
            ("writers", Value::Array(kept)),
        ]));
        self.append(&self.path_text, format!("{line}\n").as_bytes(), true)?;
        Ok(2)
    }

    /// The session before's journal (`previous/1`) as read, empty when there is none or it does
    /// not read: the writers its lines name are where this session's record of latest writers
    /// starts (`read::last_writers`, `read::last_writers_after`).
    fn session_before(&self) -> Reading {
        fs::read(self.layout.previous().join("1").join("journal.jsonl"))
            .map(|bytes| read::read(&bytes))
            .unwrap_or_default()
    }

    /// After a rewind that could not recover (`reason`): the record the next image reads says so,
    /// carrying `pending`, with the next numbers read from the journal, so that the session goes
    /// on over the files as they are.
    pub fn rewind_failed(&self, reason: &str, pending: Value) {
        let reading = fs::read(self.layout.journal())
            .map(|bytes| read::read(&bytes))
            .unwrap_or_default();
        let next_seq = reading.last_seq() + 1;
        let next_unit = self.next_unit(&reading);
        let writers =
            read::last_writers_after(&self.session_before(), &reading, reading.lines.len());
        let mut record = self.record_of(
            next_seq,
            next_unit,
            "continued",
            None,
            pending,
            &[],
            writers,
        );
        // `failed`, read by the next image's endpoint: the rewind's call answered with it.
        if let Ok(Value::Object(mut members)) = json::parse(record.as_bytes()) {
            members.push(("failed".to_string(), Value::str(reason)));
            record = json::render(&Value::Object(members));
        }
        let mut state = lock(&self.state);
        state.record = record;
        state.expected.clear();
    }

    /// The next unit's number: above every unit a line names and every manifest the session's
    /// `units/` holds (a reading stopped early, or a unit whose line a crash cut, leaves one).
    fn next_unit(&self, reading: &Reading) -> u64 {
        let lines = reading.last_unit().map_or(0, |u| u + 1);
        let manifests = fs::read_dir(self.layout.units())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .parse::<u64>()
                    .ok()
            })
            .map(|u| u + 1)
            .max()
            .unwrap_or(0);
        lines.max(manifests)
    }

    /// J.4 to `unit` over `reading`: the files restored, the record made.
    fn recover(
        &self,
        reading: &Reading,
        unit: u64,
        reason: Reason,
        force: bool,
        pending: Value,
    ) -> Result<String, String> {
        let walk =
            read::walk(reading, unit).ok_or_else(|| format!("no unit {unit} to recover to"))?;
        let unit_line = reading.unit_line(unit).expect("the walk found it");
        let manifest_hash = unit_line
            .value
            .get("manifest")
            .and_then(Value::as_str)
            .unwrap_or("");
        let manifest = fs::read(self.layout.unit(unit))
            .map_err(|error| format!("unit {unit}'s manifest cannot be read: {error}"))
            .and_then(|bytes| {
                if hex(&sha256(&bytes)) == manifest_hash {
                    Manifest::parse(&bytes, unit)
                } else {
                    Err(format!(
                        "unit {unit}'s manifest is not the one its unit closed with"
                    ))
                }
            });
        let (files, hands) = match &manifest {
            Ok(manifest) => self.restore(manifest, &walk, force),
            Err(reason) => {
                let report = Value::object([("unavailable", Value::str(reason))]);
                (report, Hands::default())
            }
        };
        let mut told = hands.tell(reading, &walk);
        self.tell_what_failed(&files, &hands, &mut told);
        let mut reinstall = Vec::new();
        for ((class, side, selector), state) in &walk.state.methods {
            let item = match state {
                MethodState::Installed {
                    seq,
                    kind,
                    source,
                    category,
                } => Value::object([
                    ("seq", Value::count(*seq)),
                    ("kind", Value::str(kind)),
                    ("className", Value::str(class)),
                    ("side", Value::str(side)),
                    ("selector", Value::str(selector)),
                    (
                        "category",
                        category.as_ref().map_or(Value::Null, Value::str),
                    ),
                    ("source", Value::str(source)),
                ]),
                MethodState::Removed { seq } => Value::object([
                    ("seq", Value::count(*seq)),
                    ("kind", Value::str("methodRemoved")),
                    ("className", Value::str(class)),
                    ("side", Value::str(side)),
                    ("selector", Value::str(selector)),
                ]),
                MethodState::Tools => continue,
            };
            reinstall.push(item);
        }
        let not_recovered = walk
            .state
            .others
            .iter()
            .map(|(seq, change)| {
                Value::object([
                    ("seq", Value::count(*seq)),
                    ("kind", change.get("kind").cloned().unwrap_or(Value::Null)),
                    (
                        "className",
                        change.get("className").cloned().unwrap_or(Value::Null),
                    ),
                ])
            })
            .collect();
        let mut offered = Vec::new();
        let mut offsets: BTreeMap<u64, Vec<(u64, usize)>> = BTreeMap::new();
        for index in &walk.offered {
            let line = &reading.lines[*index];
            for part in reading.lines_of(line.seq) {
                offsets
                    .entry(line.seq)
                    .or_default()
                    .push((part.offset, part.len));
            }
            if offered.len() < OFFERED_LISTED {
                let mut offer = offer_of(reading, line, walk.untracked.contains(&line.seq));
                if told.stayed.contains(&line.seq)
                    && let Value::Object(members) = &mut offer
                {
                    members.push(("filesStayed".to_string(), Value::Bool(true)));
                }
                offered.push(offer);
            }
        }
        let offered_more = walk.offered.len().saturating_sub(offered.len());
        let reading_report = Value::object([
            ("lines", Value::count(reading.lines.len())),
            (
                "stoppedAt",
                reading.stopped.as_ref().map_or(Value::Null, |(line, why)| {
                    Value::object([("line", Value::count(*line)), ("reason", Value::str(why))])
                }),
            ),
            ("torn", Value::Bool(reading.torn)),
        ]);
        let restored_count = count_of(&files, "restored");
        let kept_count = count_of(&files, "kept");
        let recovered = Value::object([
            ("unit", Value::count(unit)),
            ("reason", Value::str(reason.name())),
            ("force", Value::Bool(force)),
            ("files", files),
            ("told", told.words.as_ref().map_or(Value::Null, Value::str)),
            ("reinstall", Value::Array(reinstall.clone())),
            ("notRecovered", Value::Array(not_recovered)),
            ("offered", Value::Array(offered)),
            ("offeredMore", Value::count(offered_more)),
            ("units", units_listed(reading)),
            (
                "untracked",
                Value::Array(walk.untracked.iter().map(|s| Value::count(*s)).collect()),
            ),
            ("reading", reading_report),
        ]);
        let next_seq = reading.last_seq() + 1;
        let next_unit = self.next_unit(reading);
        // The writers as of the unit recovered to (its line and those before it).
        let upto = reading
            .lines
            .iter()
            .position(|line| line.kind == Kind::UnitClosed && line.unit == unit)
            .map_or(reading.lines.len(), |index| index + 1);
        // Over the session before's (slice WS-MV7): a continued session's journal does not repeat
        // them.
        let writers = read::last_writers_after(&self.session_before(), reading, upto);
        let record = self.record_of(
            next_seq,
            next_unit,
            "continued",
            Some(recovered),
            pending,
            &[],
            writers,
        );
        {
            let mut state = lock(&self.state);
            state.record = record;
            state.offsets = offsets;
            state.expected.clear();
        }
        Ok(format!(
            "recovered to unit {unit} ({}): {restored_count} files restored, {kept_count} kept as they were, {} methods to install again, {} entries offered{}",
            reason.name(),
            reinstall.len(),
            walk.offered.len(),
            told.words
                .map_or(String::new(), |words| format!(". {words}"))
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn record_of(
        &self,
        next_seq: u64,
        next_unit: u64,
        session: &str,
        recovered: Option<Value>,
        pending: Value,
        notes: &[String],
        writers: Vec<Value>,
    ) -> String {
        let size = lock(&self.file).metadata().map_or(0, |m| m.len());
        json::render(&Value::object([
            ("format", Value::Int(1)),
            ("path", Value::str(&self.path_text)),
            ("cap", Value::count(CAP)),
            ("size", Value::count(size)),
            ("nextSeq", Value::count(next_seq)),
            ("nextUnit", Value::count(next_unit)),
            ("state", Value::str(session)),
            ("session", Value::str(&self.session)),
            (
                "notes",
                Value::Array(notes.iter().map(Value::str).collect()),
            ),
            ("setAside", self.lines_set_aside()),
            ("recovered", recovered.unwrap_or(Value::Null)),
            ("pending", pending),
            // The latest writer of each target (`read::last_writers`; the review of slice
            // WS-MV3, m5), which the endpoint's record of latest writers starts from.
            ("writers", Value::Array(writers)),
        ]))
    }

    /// The lines of this session's journal, or of the one before it, that no reading took, and the
    /// files that they lie in, relative to the project's directory: `{ lines, files }`. They are what a
    /// rewind and a replay do not offer, so every start says so as long as the files are there. A last
    /// line that a crash cut is none of them.
    fn lines_set_aside(&self) -> Value {
        let unread = lock(&self.state).unread.clone();
        let mut lines = unread.as_ref().map_or(0, |(lines, _)| *lines);
        let mut files: Vec<String> = unread.into_iter().map(|(_, file)| file).collect();
        let mut rests: Vec<PathBuf> = fs::read_dir(self.layout.dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(REST))
            .map(|entry| entry.path())
            .collect();
        rests.sort();
        for rest in rests {
            let whole = fs::read(&rest).map_or(0, |bytes| whole_lines(&bytes));
            if whole > 0 {
                lines += whole;
                let name = rest.file_name().unwrap_or_default().to_string_lossy();
                files.push(format!("build/journal/{name}"));
            }
        }
        Value::object([
            ("lines", Value::count(lines)),
            (
                "files",
                Value::Array(files.iter().map(Value::str).collect()),
            ),
        ])
    }

    /// Adds to `told` which files could not be put back, and what of the store could not be read.
    fn tell_what_failed(&self, files: &Value, hands: &Hands, told: &mut Told) {
        let mut words: Vec<String> = told.words.take().into_iter().collect();
        let text = |value: &Value, key: &str| -> String {
            (value.get(key).and_then(Value::as_str))
                .unwrap_or("?")
                .to_string()
        };
        let failed: Vec<String> = (files.get("failed").and_then(Value::as_array).unwrap_or(&[]))
            .iter()
            .map(|file| format!("{} ({})", text(file, "path"), text(file, "reason")))
            .collect();
        match hands.outcome {
            Outcome::Nothing => words.push(format!(
                "Nothing was put back, and all files stay as they are: {}",
                some_of(&failed)
            )),
            Outcome::Part => words.push(format!(
                "Only a part was put back, and it could not be taken back either, so a method may be in two files or in none: {}",
                some_of(&failed)
            )),
            Outcome::All if failed.is_empty() => {}
            Outcome::All => words.push(format!("Could not be read: {}", some_of(&failed))),
        }
        words.extend(hands.edited.iter().cloned());
        words.extend(self.store.unread());
        told.words = (!words.is_empty()).then(|| words.join(". "));
    }

    /// What of the sources root somebody has changed by hand, and what stays with it. The files of one
    /// change belong together: a method that is saved in another category goes from one file to another,
    /// and with one of them put back to the unit and the other left as a person edited it, it would be in
    /// both or in none. So where one file of a change is as somebody left it, all of them stay as they are.
    ///
    /// So do the files of one class. A change's line names only what was written: a method that could not be
    /// taken out of its old file is in both, and the person was told to delete it there. And no line names
    /// the files of a change that was interrupted; those are the ones that the image had begun to write
    /// (`noted`).
    fn hands(
        manifest: &Manifest,
        walk: &read::Walk,
        noted: &BTreeSet<(String, String)>,
        present: &BTreeMap<String, (String, Vec<u8>)>,
    ) -> Hands {
        let is_journaled = |path: &str, hash: &str| {
            walk.written_after
                .get(path)
                .is_some_and(|hashes| hashes.contains(hash))
        };
        let mut by_hand = BTreeSet::new();
        for (path, (hash, _)) in present {
            if manifest.files.get(path) != Some(hash)
                && !is_journaled(path, hash)
                && !noted.contains(&(hash.clone(), path.clone()))
            {
                by_hand.insert(path.clone());
            }
        }
        for path in manifest.files.keys() {
            if !present.contains_key(path) && !walk.removed_after.contains(path) {
                by_hand.insert(path.clone());
            }
        }
        let begun: BTreeSet<String> = (noted.iter())
            .filter(|(hash, path)| !is_journaled(path, hash))
            .map(|(_, path)| path.clone())
            .collect();
        let mut groups: Vec<BTreeSet<String>> = vec![begun.clone()];
        let changes = walk.changes.iter().map(|(_, files)| files);
        groups.extend(changes.map(|files| files.iter().cloned().collect()));
        let mut classes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for path in present.keys().chain(manifest.files.keys()) {
            if let Some(class) = class_of_file(path) {
                let files = classes.entry(class.to_string()).or_default();
                files.insert(path.clone());
            }
        }
        groups.extend(classes.into_values());
        groups.retain(|files| files.len() > 1);
        let mut stays = by_hand.clone();
        loop {
            let before = stays.len();
            for files in &groups {
                if files.iter().any(|path| stays.contains(path)) {
                    stays.extend(files.iter().cloned());
                }
            }
            if stays.len() == before {
                break;
            }
        }
        // What the image wrote, and is left for somebody's sake: of these the start tells.
        let with: BTreeSet<String> = (present.iter())
            .filter(|(path, (hash, _))| {
                stays.contains(*path)
                    && !by_hand.contains(*path)
                    && manifest.files.get(*path) != Some(hash)
            })
            .map(|(path, _)| path.clone())
            .collect();
        Hands {
            by_hand,
            stays,
            with,
            groups,
            begun,
            outcome: Outcome::All,
            edited: Vec::new(),
        }
    }

    /// J.4 item 1 over the sources root against `manifest`: a file that differs is restored when
    /// the image wrote its present contents after the unit (or `force`), else kept as found —
    /// copied into the store — and listed; a file the manifest lacks is removed (into the store)
    /// when the image made it after the unit, else listed as found; a file the root lacks is
    /// restored when a recovery after the unit removed it, else listed as missing. A file that belongs to
    /// one that somebody changed is left as it is too ([`Journal::hands`]), and its entry says `with`.
    fn restore(&self, manifest: &Manifest, walk: &read::Walk, force: bool) -> (Value, Hands) {
        let mut restored = Vec::new();
        let mut kept = Vec::new();
        let mut missing = Vec::new();
        let mut found = Vec::new();
        let mut removed = Vec::new();
        let mut failed = Vec::new();
        let fail = |failed: &mut Vec<Value>, path: &str, reason: String| {
            failed.push(Value::object([
                ("path", Value::str(path)),
                ("reason", Value::str(reason)),
            ]));
        };
        let listed = match crate::sources::walk::walk(&self.sources) {
            Ok(walk) => walk.files,
            Err(reason) => {
                let report = Value::object([("unavailable", Value::str(reason))]);
                return (report, Hands::default());
            }
        };
        let mut present: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
        let mut unread = BTreeSet::new();
        for file in &listed {
            crate::supervisor::host_step();
            match read_limited(&path_under(&self.sources, &file.rel)) {
                Ok(bytes) => {
                    present.insert(file.rel.clone(), (hex(&sha256(&bytes)), bytes));
                }
                Err(reason) => {
                    unread.insert(file.rel.clone());
                    fail(&mut failed, &file.rel, reason);
                }
            }
        }
        let noted = self.noted_writes();
        let written_after = |path: &str, hash: &str| {
            walk.written_after
                .get(path)
                .is_some_and(|hashes| hashes.contains(hash))
                || noted.contains(&(hash.to_string(), path.to_string()))
        };
        let hands = if force {
            Hands {
                begun: Journal::hands(manifest, walk, &noted, &present).begun,
                ..Hands::default()
            }
        } else {
            Journal::hands(manifest, walk, &noted, &present)
        };
        let is_ours =
            |path: &str, hash: &str| written_after(path, hash) && !hands.stays.contains(path);
        // One that somebody changed, or one that stays with it.
        let left = |path: &str, hash: &str| {
            let mut members = vec![
                ("path".to_string(), Value::str(path)),
                ("sha256".to_string(), Value::str(hash)),
            ];
            if hands.with.contains(path) {
                members.push(("with".to_string(), Value::Bool(true)));
            }
            Value::Object(members)
        };
        // All of it or nothing: with one of two files put back a method that had moved between them would be
        // in both, or in none.
        let mut puts = Vec::new();
        for (path, hash) in &manifest.files {
            let is_put_back = match present.get(path) {
                Some((current, _)) => current != hash && (force || is_ours(path, current)),
                None => force || walk.removed_after.contains(path) && !hands.stays.contains(path),
            };
            if is_put_back {
                puts.push((path, hash));
            }
        }
        let removes: Vec<&String> = (present.iter())
            .filter(|(path, (current, _))| {
                !manifest.files.contains_key(*path) && (force || is_ours(path, current))
            })
            .map(|(path, _)| path)
            .collect();
        // One that is there and can't be read isn't written over: what it holds could not be kept.
        let is_hidden = puts.iter().any(|(path, _)| unread.contains(*path));
        let outcome = if is_hidden {
            Err(Undone {
                why: Vec::new(),
                stuck: Vec::new(),
            })
        } else {
            self.keep(manifest, &present, &removes)
                .and_then(|()| self.put_back(&puts, &removes, &present))
        };
        let mut edited = Vec::new();
        let outcome = match outcome {
            Ok(names) => {
                edited = names;
                Outcome::All
            }
            Err(undone) => {
                let outcome = if undone.stuck.is_empty() {
                    Outcome::Nothing
                } else {
                    Outcome::Part
                };
                for (path, reason) in undone.why.into_iter().chain(undone.stuck) {
                    fail(&mut failed, &path, reason);
                }
                outcome
            }
        };
        for (path, (current, _)) in &present {
            match manifest.files.get(path) {
                Some(hash) if current == hash => {}
                Some(_) => kept.push(left(path, current)),
                None => found.push(left(path, current)),
            }
        }
        for path in manifest.files.keys() {
            if !present.contains_key(path) && !unread.contains(path) {
                missing.push(Value::object([("path", Value::str(path))]));
            }
        }
        if outcome == Outcome::All {
            let done: BTreeSet<&str> = (puts.iter().map(|(path, _)| path.as_str()))
                .chain(removes.iter().map(|path| path.as_str()))
                .collect();
            for list in [&mut kept, &mut found, &mut missing] {
                list.retain(|file| {
                    !(file.get("path").and_then(Value::as_str))
                        .is_some_and(|path| done.contains(path))
                });
            }
            for (path, hash) in &puts {
                let mut entry = vec![
                    ("path".to_string(), Value::str(path.as_str())),
                    ("sha256".to_string(), Value::str(hash.as_str())),
                ];
                if let Some((current, _)) = present.get(*path) {
                    entry.push(("replaced".to_string(), Value::str(current)));
                }
                restored.push(Value::Object(entry));
            }
            for path in &removes {
                removed.push(left(path, &present[*path].0));
            }
        }
        // What was begun after the unit is undone, unless a file could not be put back.
        if failed.is_empty() {
            self.forget_writes();
        }
        let report = Value::object([
            ("restored", Value::Array(restored)),
            ("kept", Value::Array(kept)),
            ("missing", Value::Array(missing)),
            ("found", Value::Array(found)),
            ("removed", Value::Array(removed)),
            ("failed", Value::Array(failed)),
        ]);
        let mut hands = match outcome {
            Outcome::All => hands,
            outcome => hands.all_stay(walk, outcome),
        };
        hands.edited = edited;
        (report, hands)
    }

    /// Puts what the files hold now into the store, before any of them is written over or removed, and what stays
    /// though it is not the unit's: the image's own (the review's m3) and a person's. The report names them,
    /// which keeps them from the store's collection while the session is kept (m2).
    fn keep(
        &self,
        manifest: &Manifest,
        present: &BTreeMap<String, (String, Vec<u8>)>,
        removes: &[&String],
    ) -> Result<(), Undone> {
        self.store.refresh();
        let mut new = BTreeMap::new();
        for (path, (hash, bytes)) in present {
            let is_other = match manifest.files.get(path) {
                Some(unit) => unit != hash,
                None => removes.contains(&path),
            };
            if is_other && !self.store.holds(hash) {
                new.insert(hash.clone(), bytes.clone());
            }
        }
        let new: Vec<_> = new.into_iter().collect();
        self.store
            .put(&new)
            .map_err(|reason| Undone::before("build/journal/store", reason))
    }

    /// Puts the files `puts` back, each to the content with its hash, and removes `removes`: all of it or
    /// nothing. Every new content is written beside its file first, where a full disk or a missing
    /// permission shows, and only then the names change. What was there stays under a second name until the
    /// last one has, and takes its place again if one fails, or if it isn't what was read at the beginning,
    /// `present`: then somebody has changed the file meanwhile. Answers a sentence for each edit that came later still
    /// and is kept beside its file.
    fn put_back(
        &self,
        puts: &[(&String, &String)],
        removes: &[&String],
        present: &BTreeMap<String, (String, Vec<u8>)>,
    ) -> Result<Vec<String>, Undone> {
        self.writes.fetch_add(1, Ordering::AcqRel);
        let mut steps: Vec<Step> = Vec::new();
        let mut why = Vec::new();
        for (path, hash) in puts {
            crate::supervisor::host_step();
            let step = self.store.get(hash).and_then(|bytes| {
                let file = self.source_path(path)?;
                let was = present.get(*path).map(|(hash, _)| hash.clone());
                Step::write(path, file, was, (*hash).clone(), &bytes)
            });
            match step {
                Ok(step) => steps.push(step),
                Err(reason) => why.push(((*path).clone(), reason)),
            }
        }
        for path in removes {
            match self.source_path(path) {
                Ok(file) => {
                    let was = present.get(*path).map(|(hash, _)| hash.clone());
                    steps.push(Step::remove(path, file, was));
                }
                Err(reason) => why.push(((*path).clone(), reason)),
            }
        }
        if why.is_empty() {
            for step in &mut steps {
                crate::supervisor::host_step();
                if let Err(reason) = step.take() {
                    why.push((step.path.clone(), reason));
                    break;
                }
            }
        }
        if why.is_empty() {
            return Ok(steps.into_iter().filter_map(Step::finish).collect());
        }
        let stuck = (steps.into_iter().rev()).filter_map(Step::undo).collect();
        Err(Undone { why, stuck })
    }

    /// The sources root's file `rel` under `mt_net::sources`' rules.
    fn source_path(&self, rel: &str) -> Result<mt_net::SourceFile, String> {
        let mut relative = PathBuf::new();
        for part in rel.split('/') {
            relative.push(part);
        }
        mt_net::source_file(&self.sources, &relative).map_err(|error| error.to_string())
    }

    // The primitives.

    /// `fileAppend`: one line, ending in a line feed, appended to the journal — synced to its
    /// device when `sync` — and the journal's size after it.
    pub fn append(&self, path: &str, bytes: &[u8], sync: bool) -> Result<u64, String> {
        if path != self.path_text {
            return Err("fileAppend appends to the change journal alone".to_string());
        }
        let Some((last, body)) = bytes.split_last() else {
            return Err("fileAppend appends one line".to_string());
        };
        if *last != b'\n' || body.contains(&b'\n') {
            return Err("fileAppend appends one line, ending in a line feed".to_string());
        }
        let mut file = lock(&self.file);
        let size = file.metadata().map_err(|error| error.to_string())?.len();
        if size + bytes.len() as u64 > CAP {
            return Err(format!("the change journal is full ({CAP} bytes)"));
        }
        file.write_all(bytes).map_err(|error| error.to_string())?;
        if sync {
            force(&file).map_err(|error| error.to_string())?;
        }
        Ok(size + bytes.len() as u64)
    }

    /// `sourcesSnapshot`: unit `unit`'s snapshot (J.3) — every Tonel file hashed, each the store
    /// does not hold copied into it, all of them with one forced write, and then the manifest written
    /// atomically —, after which the files are what the host expects. Answers the snapshot as JSON.
    pub fn snapshot(&self, unit: u64) -> Result<String, String> {
        let target = self.layout.unit(unit);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(format!("unit {unit} has a manifest already"));
        }
        let checked = SystemTime::now();
        let listed = walk::walk(&self.sources)?.files;
        let mut manifest = Manifest::default();
        let mut sizes = BTreeMap::new();
        let mut expected = BTreeMap::new();
        let mut bytes_total = 0u64;
        let mut stored = 0u64;
        let mut new = BTreeMap::new();
        let mut new_bytes = 0;
        self.store.refresh();
        for file in &listed {
            crate::supervisor::host_step();
            let bytes = read_limited(&path_under(&self.sources, &file.rel))
                .map_err(|reason| format!("{}: {reason}", file.rel))?;
            let hash = hex(&sha256(&bytes));
            bytes_total += bytes.len() as u64;
            sizes.insert(file.rel.clone(), bytes.len() as u64);
            if !new.contains_key(&hash) && !self.store.holds(&hash) {
                stored += 1;
                new_bytes += bytes.len();
                new.insert(hash.clone(), bytes);
                if new_bytes >= PACK_BYTES {
                    self.store
                        .put(&std::mem::take(&mut new).into_iter().collect::<Vec<_>>())?;
                    new_bytes = 0;
                }
            }
            expected.insert(
                file.rel.clone(),
                Expected {
                    size: file.size(),
                    modified: file.modified(),
                    hash: hash.clone(),
                    checked,
                },
            );
            manifest.files.insert(file.rel.clone(), hash);
        }
        self.store.put(&new.into_iter().collect::<Vec<_>>())?;
        let text = manifest.render(unit, &sizes);
        write_private(&target, text.as_bytes())?;
        // The unit holds them.
        self.forget_writes();
        lock(&self.state).expected = expected;
        Ok(json::render(&Value::object([
            ("unit", Value::count(unit)),
            ("manifest", Value::str(hex(&sha256(text.as_bytes())))),
            ("files", Value::count(listed.len())),
            ("bytes", Value::count(bytes_total)),
            ("stored", Value::count(stored)),
        ])))
    }

    /// How many writes of source files this process has begun and ended.
    pub fn writes(&self) -> u64 {
        self.writes.load(Ordering::Acquire)
    }

    /// Leaves the walk that a poll made for the comparison of the same call, which takes it once. Before the poll
    /// began there had been `writes` ([`writes`](Self::writes)); with any more it holds no longer. One is enough: after
    /// another poll in between, the comparison walks by itself.
    pub(crate) fn leave(&self, walk: walk::Walk, writes: u64) {
        *lock(&self.left) = Some((writes, walk));
    }

    /// `sourcesCompare`: the sources root against the last snapshot and the writes since (J.7), by the walk
    /// `number` that the poll of the same call made, or by one of its own ([`crate::sources::walk`]).
    pub fn compare(&self, number: Option<u64>) -> Result<String, String> {
        let left = number.and_then(|number| {
            let (writes, walk) = lock(&self.left).take_if(|(_, walk)| walk.number == number)?;
            (writes == self.writes()).then_some(walk)
        });
        let walk = match left {
            Some(walk) => walk,
            None => walk::walk(&self.sources)?,
        };
        let (checked, listed) = (walk.started, walk.files);
        let mut changed = Vec::new();
        let mut added = Vec::new();
        let mut current: BTreeMap<String, String> = BTreeMap::new();
        let mut state = lock(&self.state);
        let pending: BTreeMap<String, Vec<String>> =
            state
                .pending
                .values()
                .fold(BTreeMap::new(), |mut map, write| {
                    map.entry(write.rel.clone())
                        .or_insert_with(Vec::new)
                        .push(write.hash.clone());
                    map
                });
        let mut seen = BTreeSet::new();
        for file in &listed {
            crate::supervisor::host_step();
            seen.insert(file.rel.clone());
            let known = state.expected.get(&file.rel).cloned();
            // A file whose stamp was read within moments of its last write is read whatever its
            // stamp (slice WS-MC4: `crate::sources::SETTLED_AFTER`; since slice WS-W2 measured
            // against when the expected stamp was read, not against now).
            if let Some(known) = &known
                && known.size == file.size()
                && known.modified.is_some()
                && known.modified == file.modified()
                && crate::sources::settled_at(known.modified, known.checked)
            {
                current.insert(file.rel.clone(), known.hash.clone());
                continue;
            }
            let Ok(bytes) = read_limited(&path_under(&self.sources, &file.rel)) else {
                changed.push(file.rel.clone());
                continue;
            };
            let hash = hex(&sha256(&bytes));
            current.insert(file.rel.clone(), hash.clone());
            let in_flight = pending.get(&file.rel).is_some_and(|h| h.contains(&hash));
            match known {
                Some(known) if known.hash == hash => {
                    state.expected.insert(
                        file.rel.clone(),
                        Expected {
                            size: file.size(),
                            modified: file.modified(),
                            hash,
                            checked,
                        },
                    );
                }
                _ if in_flight => {}
                Some(_) => changed.push(file.rel.clone()),
                None => added.push(file.rel.clone()),
            }
        }
        let mut removed: Vec<String> = state
            .expected
            .keys()
            .filter(|rel| !seen.contains(*rel))
            .cloned()
            .collect();
        // A directory that had no `package.st` and has none: no build reads it, so that whoever deletes, moves or
        // edits files there changes nothing of the project. They are expected from now on as they are.
        let manifest = |rel: &String| format!("{}/package.st", walk::directory(rel));
        let (left, expected) = (&seen, &mut state.expected);
        let unread: BTreeSet<String> = (changed.iter().chain(&added).chain(&removed))
            .filter(|rel| !left.contains(&manifest(rel)) && !expected.contains_key(&manifest(rel)))
            .cloned()
            .collect();
        for file in listed.iter().filter(|file| unread.contains(&file.rel)) {
            if let Some(hash) = current.get(&file.rel) {
                expected.insert(
                    file.rel.clone(),
                    Expected {
                        size: file.size(),
                        modified: file.modified(),
                        hash: hash.clone(),
                        checked,
                    },
                );
            }
        }
        for rel in removed.iter().filter(|rel| unread.contains(*rel)) {
            expected.remove(rel);
        }
        for files in [&mut changed, &mut added, &mut removed] {
            files.retain(|rel| !unread.contains(rel));
        }
        drop(state);
        if changed.is_empty() && added.is_empty() && removed.is_empty() {
            return Ok(json::render(&Value::object([(
                "matches",
                Value::Bool(true),
            )])));
        }
        let manifests = self.manifests_latest_first();
        let unit = manifests
            .iter()
            .find(|(_, manifest)| manifest.files == current)
            .map(|(unit, _)| *unit);
        // Per file (ADR-035 K.4, K.6, proposed for several writers): the latest unit whose
        // manifest holds the file as it is now — this session's rewind of that file —, or none:
        // a hand edit, a checkout, another writer.
        let attributed = |path: &String| {
            let now = current.get(path);
            let unit = manifests
                .iter()
                .find(|(_, manifest)| manifest.files.get(path) == now)
                .map(|(unit, _)| *unit);
            Value::object([
                ("path", Value::str(path)),
                ("unit", unit.map_or(Value::Null, Value::count)),
            ])
        };
        let files: Vec<Value> = changed
            .iter()
            .chain(&added)
            .chain(&removed)
            .take(LISTED_FILES)
            .map(attributed)
            .collect();
        // Every path (the endpoint refuses a call by its target's file and cuts its text); the
        // attribution of the first LISTED_FILES.
        let listed_of = |paths: &[String]| Value::Array(paths.iter().map(Value::str).collect());
        let more = 0usize;
        Ok(json::render(&Value::object([
            ("matches", Value::Bool(false)),
            ("changed", listed_of(&changed)),
            ("added", listed_of(&added)),
            ("removed", listed_of(&removed)),
            ("more", Value::count(more)),
            ("unit", unit.map_or(Value::Null, Value::count)),
            ("files", Value::Array(files)),
            // The contents of every file that differs, one digest (the review of slice WS-MV3,
            // m2): `checkpoint`'s accept is bound to the files as the user's dialog showed them.
            (
                "digest",
                Value::str(digest_of(&changed, &added, &removed, &current)),
            ),
        ])))
    }

    /// The session's manifests that read, the latest unit first.
    fn manifests_latest_first(&self) -> Vec<(u64, Manifest)> {
        let Ok(entries) = fs::read_dir(self.layout.units()) else {
            return Vec::new();
        };
        let mut units: Vec<u64> = entries
            .flatten()
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .parse()
                    .ok()
            })
            .collect();
        units.sort_unstable_by(|a, b| b.cmp(a));
        units
            .into_iter()
            .filter_map(|unit| {
                let bytes = fs::read(self.layout.unit(unit)).ok()?;
                Manifest::parse(&bytes, unit)
                    .ok()
                    .map(|manifest| (unit, manifest))
            })
            .collect()
    }

    /// The image took in the file `rel` as it holds the bytes of `hash` (`adopt_changes`, the
    /// browser's **Load from disk…**; ADR-035 K.8, slice WS-MV5): when the file holds them still
    /// it is what the host expects, so that the rewind's detection (J.7) no longer reports it; a
    /// file gone, taken in as gone (`absent`), is expected gone.
    pub fn rebase(&self, rel: &str, hash: &str) {
        let mut path = self.sources.clone();
        for part in rel.split('/') {
            path.push(part);
        }
        let mut state = lock(&self.state);
        if hash == crate::sources::ABSENT {
            if fs::symlink_metadata(&path).is_err() {
                state.expected.remove(rel);
            }
            return;
        }
        let checked = SystemTime::now();
        let (Ok(meta), Ok(bytes)) = (fs::symlink_metadata(&path), read_limited(&path)) else {
            return;
        };
        if hex(&sha256(&bytes)) == hash {
            state.expected.insert(
                rel.to_string(),
                Expected {
                    size: meta.len(),
                    modified: meta.modified().ok(),
                    hash: hash.to_string(),
                    checked,
                },
            );
        }
    }

    /// `sourcesWritten`: the SHA-256 of what this process last wrote to `rel`.
    pub fn written(&self, rel: &str) -> Option<String> {
        lock(&self.state).written.get(rel).cloned()
    }

    /// `journalRecovery`: the start's record.
    pub fn recovery(&self) -> String {
        lock(&self.state).record.clone()
    }

    /// The unit the start's record says the session recovered to, if it recovered (slice WS-RJ2:
    /// what a supervised child's `ready` line names, and so the answers to the calls a crash
    /// left in flight).
    pub fn recovered_unit(&self) -> Option<u64> {
        let record = self.recovery();
        json::parse(record.as_bytes())
            .ok()?
            .get("recovered")?
            .get("unit")?
            .as_int()
            .and_then(|unit| u64::try_from(unit).ok())
    }

    /// `journalEntry`: the lines of the offered entry `seq`, read from the journal and validated
    /// again, as `{ seq, lines }`; `None` for a sequence number that was not offered.
    pub fn entry(&self, seq: u64) -> Result<Option<String>, String> {
        let Some(parts) = lock(&self.state).offsets.get(&seq).cloned() else {
            return Ok(None);
        };
        let mut file = File::open(self.layout.journal()).map_err(|error| error.to_string())?;
        let mut lines = Vec::new();
        for (offset, len) in parts {
            let mut bytes = vec![0u8; len];
            file.seek(SeekFrom::Start(offset))
                .and_then(|_| file.read_exact(&mut bytes))
                .map_err(|error| error.to_string())?;
            lines.push(read::check_alone(&bytes)?);
        }
        Ok(Some(json::render(&Value::object([
            ("seq", Value::count(seq)),
            ("lines", Value::Array(lines)),
        ]))))
    }

    // `fileWrite` into the sources root, followed.

    /// A token for a write about to start.
    pub fn write_token(&self) -> u64 {
        self.tokens.fetch_add(1, Ordering::Relaxed)
    }

    /// A `fileWrite` of `bytes` to `path` is about to start under `token`: its hash is noted,
    /// so that a comparison meanwhile takes the new contents for the image's.
    pub fn write_starting(&self, token: u64, path: &Path, bytes: &[u8]) {
        self.writes.fetch_add(1, Ordering::AcqRel);
        let Ok(rel) = path.strip_prefix(&self.sources) else {
            return;
        };
        let rel = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let hash = hex(&sha256(bytes));
        self.note_write("", &hash, &rel);
        lock(&self.state).pending.insert(
            token,
            PendingWrite {
                rel,
                hash,
                started: SystemTime::now(),
            },
        );
    }

    /// Notes on disk that the image is about to write the contents `hash` to the source file `rel`. The
    /// journal names a file only once the whole change is made, and a process that ends before that leaves
    /// files that a recovery would take for somebody's hand edit, and keep. Not synced to the device, which
    /// holds for a process that ends, not for a machine that does. Without the note the recovery knows less,
    /// so a failure to write it stops nothing. With `-` as its `sign` a note takes an earlier one back: that
    /// write failed, and who finds these contents in the file has them from a person.
    fn note_write(&self, sign: &str, hash: &str, rel: &str) {
        let path = self.layout.writes();
        let is_file = match fs::symlink_metadata(&path) {
            Ok(meta) => meta.file_type().is_file(),
            Err(_) => create_private(&path).is_ok(),
        };
        if is_file && let Ok(mut file) = File::options().append(true).open(&path) {
            let _ = file.write_all(format!("{sign}{hash} {rel}\n").as_bytes());
        }
    }

    /// The hash and the path of each noted write that did not fail; a line that is none, a torn last one, is
    /// passed over.
    fn noted_writes(&self) -> BTreeSet<(String, String)> {
        let path = self.layout.writes();
        if !fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_file()) {
            return BTreeSet::new();
        }
        let text = fs::read(&path).unwrap_or_default();
        let mut writes: BTreeMap<(String, String), i64> = BTreeMap::new();
        for line in String::from_utf8_lossy(&text).split_inclusive('\n') {
            let Some((hash, rel)) = line.strip_suffix('\n').and_then(|l| l.split_once(' ')) else {
                continue;
            };
            let (hash, count) = hash.strip_prefix('-').map_or((hash, 1), |hash| (hash, -1));
            if hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && is_listed_path(rel)
            {
                *writes
                    .entry((hash.to_string(), rel.to_string()))
                    .or_default() += count;
            }
        }
        writes.retain(|_, count| *count > 0);
        writes.into_keys().collect()
    }

    fn forget_writes(&self) {
        let _ = fs::remove_file(self.layout.writes());
    }

    /// The write of `token` was submitted as the pool's operation `operation`.
    pub fn write_submitted(&self, token: u64, operation: u64) {
        let mut state = lock(&self.state);
        if state.pending.contains_key(&token) {
            state.operations.insert(operation, token);
        }
    }

    /// The pool's operation `operation` completed, `ok` or not.
    pub fn operation_ended(&self, operation: u64, ok: bool) {
        let token = lock(&self.state).operations.remove(&operation);
        if let Some(token) = token {
            self.write_ended(token, ok);
        }
    }

    /// The write of `token` ended: when it succeeded, the file is what the host expects.
    pub fn write_ended(&self, token: u64, ok: bool) {
        self.writes.fetch_add(1, Ordering::AcqRel);
        let mut state = lock(&self.state);
        let Some(write) = state.pending.remove(&token) else {
            return;
        };
        if !ok {
            self.note_write("-", &write.hash, &write.rel);
            return;
        }
        let mut path = self.sources.clone();
        for part in write.rel.split('/') {
            path.push(part);
        }
        // The stamp counts as read at the write's start (the review of slice WS-W2, n1): the
        // bytes are taken for the written ones unread, so the next compare reads them.
        if let Ok(meta) = fs::symlink_metadata(&path) {
            state.expected.insert(
                write.rel.clone(),
                Expected {
                    size: meta.len(),
                    modified: meta.modified().ok(),
                    hash: write.hash.clone(),
                    checked: write.started,
                },
            );
        }
        state.written.insert(write.rel, write.hash);
    }
}

/// The project's change journal for `command` (`mcp`, or `serve --mcp`), opened before the build:
/// a new session, or the one a crash left recovered to its last unit, its files restored (J.4),
/// each note on standard error. A journal that cannot be opened leaves the session without one,
/// said on standard error, as a capped journal does (J.3).
pub fn open_for(project: &crate::project::ResolvedProject, command: &str) -> Option<Arc<Journal>> {
    let build = project.project.dir.join("build");
    match Journal::open(&build, &project.project.sources_root()) {
        Ok(opened) => {
            for note in &opened.notes {
                errln!("manytalk {command}: {note}");
            }
            Some(opened.journal)
        }
        Err(message) => {
            errln!(
                "manytalk {command}: the change journal is not kept this session ({message}); recovery has nothing to go on"
            );
            None
        }
    }
}

/// What a take-over says of the session a killed writer left (slice WS-MV10).
const TAKEN_OVER_NOTE: &str = "the session of the writer before ended without its stop (it was killed or crashed); this process took writing over with an image of its own, which that session's recovery would not fit, so the session is not recovered — what the writer installed by evaluation and did not write is not installed again";

/// [`Journal::set_aside`] for a browser-only take-over under `command`, its note on standard
/// error; answers whether a session was set aside.
pub fn set_aside_for(project: &crate::project::ResolvedProject, command: &str) -> bool {
    match Journal::set_aside(&project.project.dir.join("build")) {
        Ok(true) => {
            errln!(
                // ADR-035 K.7.
                "manytalk {command}: {TAKEN_OVER_NOTE}: it is kept as the previous one, {SET_ASIDE}"
            );
            true
        }
        Ok(false) => false,
        Err(message) => {
            errln!(
                "manytalk {command}: the change journal the writer before left could not be set aside ({message}); a later start may recover it"
            );
            false
        }
    }
}

/// The project's change journal for `command` at a take-over (ADR-035 K.7; slice WS-MV10): opened
/// as [`open_for`] opens it at a start, but a session the writer before left without its `stop` is
/// ended rather than recovered ([`Start::TakeOver`]), so that no file is restored under the running
/// image; each note on standard error. A journal that cannot be opened leaves the process writing
/// without one, said on standard error, as at a start.
pub fn open_taking_over(
    project: &crate::project::ResolvedProject,
    command: &str,
) -> (Option<Arc<Journal>>, bool) {
    let build = project.project.dir.join("build");
    match Journal::open_as(&build, &project.project.sources_root(), Start::TakeOver) {
        Ok(opened) => {
            for note in &opened.notes {
                errln!("manytalk {command}: {note}");
            }
            (Some(opened.journal), opened.set_aside)
        }
        Err(message) => {
            errln!(
                "manytalk {command}: the change journal is not kept after the take-over ({message}); recovery has nothing to go on"
            );
            (None, false)
        }
    }
}

/// The last [`UNITS_LISTED`] units the session closed, newest first (slice WS-MC5): each its number,
/// the wall-clock milliseconds of its close, its label and its end intents, as its `unitClosed`
/// line has them, for `image_info`'s journal.
fn units_listed(reading: &Reading) -> Value {
    Value::Array(
        reading
            .lines
            .iter()
            .rev()
            .filter(|line| line.kind == Kind::UnitClosed)
            .take(UNITS_LISTED)
            .map(|line| {
                let field = |key: &str| line.value.get(key).cloned().unwrap_or(Value::Null);
                Value::object([
                    ("unit", Value::count(line.unit)),
                    ("time", field("time")),
                    ("label", field("label")),
                    ("intents", field("intents")),
                ])
            })
            .collect(),
    )
}

/// A restart request of the image's (`McpEndpoint >> restartRequest`, ADR-035 J.7):
/// `{ "restart": "rewind", "unit": n or null, "force": bool, "pending": … }`, read as untrusted
/// as any text of the image's. Answers the unit, whether forced, and the pending call.
pub fn parse_restart(text: &str) -> Result<(Option<u64>, bool, Value), String> {
    let value = json::parse(text.as_bytes()).map_err(|error| error.to_string())?;
    if value.get("restart").and_then(Value::as_str) != Some("rewind") {
        return Err("not a rewind's request".to_string());
    }
    let unit = match value.get("unit") {
        None | Some(Value::Null) => None,
        Some(Value::Int(n)) if *n >= 0 => Some(*n as u64),
        Some(_) => return Err("the unit is no count".to_string()),
    };
    let force = matches!(value.get("force"), Some(Value::Bool(true)));
    let pending = value.get("pending").cloned().unwrap_or(Value::Null);
    Ok((unit, force, pending))
}

fn count_of(files: &Value, key: &str) -> usize {
    files
        .get(key)
        .and_then(Value::as_array)
        .map_or(0, <[Value]>::len)
}

/// The class whose file `path` is, its own or a package's extension of it.
fn class_of_file(path: &str) -> Option<&str> {
    let (_, file) = path.split_once('/')?;
    file.strip_suffix(".class.st")
        .or_else(|| file.strip_suffix(".extension.st"))
}

/// What came of putting a unit's files back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Outcome {
    /// All of them are, but for what is left for somebody's sake.
    #[default]
    All,
    /// None is, and all files are as they were.
    Nothing,
    /// Some are, and could not be taken back when another one failed.
    Part,
}

/// Why a unit's files were not put back.
#[derive(Debug)]
struct Undone {
    /// The files that failed, each with the reason.
    why: Vec<(String, String)>,
    /// Those that had their new content already and could not get the old one back.
    stuck: Vec<(String, String)>,
}

impl Undone {
    /// Nothing was touched yet.
    fn before(path: &str, reason: String) -> Undone {
        Undone {
            why: vec![(path.to_string(), reason)],
            stuck: Vec::new(),
        }
    }
}

/// One file of [`Journal::put_back`].
struct Step {
    path: String,
    target: PathBuf,
    /// The hash of what the file held when the recovery read it, `None` for a file that wasn't there.
    was: Option<String>,
    /// The hash of its new content, `None` for a file that goes.
    becomes: Option<String>,
    /// The new content beside it, until it has its name; `None` for a file that goes.
    new: Option<PathBuf>,
    /// What was there, under another name.
    old: Option<PathBuf>,
    /// The directory that was made for it.
    made: Option<PathBuf>,
    is_taken: bool,
}

/// Whether the file `path` holds the content with this hash, or isn't there for `None`.
fn holds(path: &Path, hash: Option<&String>) -> bool {
    match (fs::read(path), hash) {
        (Ok(bytes), Some(hash)) => hex(&sha256(&bytes)) == *hash,
        (Err(error), None) => error.kind() == std::io::ErrorKind::NotFound,
        _ => false,
    }
}

/// Writes `bytes` to the new file `path`, on the device when this returns.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut out = File::options().write(true).create_new(true).open(path)?;
    out.write_all(bytes)?;
    force(&out)
}

/// Whether the file `path` can be renamed or written over now: on Windows another program that has it open may
/// forbid that, and forbids then also that a second name of it is removed.
#[cfg(windows)]
fn is_free(path: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 7;
    let mut options = File::options();
    options.access_mode(DELETE).share_mode(SHARE_ALL);
    options.open(path).map(|_| ())
}

impl Step {
    /// Writes `bytes`, whose hash is `hash`, beside `file`.
    fn write(
        path: &str,
        file: mt_net::SourceFile,
        was: Option<String>,
        hash: String,
        bytes: &[u8],
    ) -> Result<Step, String> {
        let mut step = Step::remove(path, file.clone(), was);
        step.becomes = Some(hash);
        if !file.directory_exists
            && let Some(dir) = file.path.parent()
            && !dir.is_dir()
        {
            fs::create_dir(dir).map_err(|error| format!("cannot create its package: {error}"))?;
            step.made = Some(dir.to_path_buf());
        }
        let new = temporary_beside(&step.target);
        step.new = Some(new.clone());
        match write_new(&new, bytes) {
            Ok(()) => Ok(step),
            Err(error) => {
                step.undo();
                Err(format!("cannot write it: {error}"))
            }
        }
    }

    fn remove(path: &str, file: mt_net::SourceFile, was: Option<String>) -> Step {
        Step {
            path: path.to_string(),
            target: file.path,
            was,
            becomes: None,
            new: None,
            old: None,
            made: None,
            is_taken: false,
        }
    }

    /// Gives the file its new content, or takes it away. What was there keeps a second name. Of a file that is
    /// written over it is made first, so that the file has its name at every moment: a process that ended
    /// in between would leave a file missing that the next start takes for removed by a person.
    ///
    /// Fails where the file isn't what it was when the recovery read it. That is looked at after the rename, in the
    /// second name, which an editor's write into the file reaches as well.
    fn take(&mut self) -> Result<(), String> {
        #[cfg(test)]
        tests::fails_now("a test ends it here")?;
        #[cfg(test)]
        tests::meanwhile(tests::Moment::Before, &self.target);
        let is_there = fs::symlink_metadata(&self.target).is_ok();
        if !is_there && self.was.is_some() {
            return Err("somebody has taken it away meanwhile".to_string());
        }
        #[cfg(windows)]
        if is_there {
            is_free(&self.target).map_err(|error| format!("cannot write it: {error}"))?;
        }
        let old = second_name(&self.target);
        if let Some(new) = &self.new {
            if is_there {
                self.old = Some(old.clone());
                // A file system without hard links gets a copy, and not one with the file's flags: the copy of a
                // locked file would be locked, and stay.
                fs::hard_link(&self.target, &old)
                    .or_else(|_| fs::read(&self.target).and_then(|bytes| write_new(&old, &bytes)))
                    .map_err(|error| format!("cannot keep what it holds: {error}"))?;
            }
            #[cfg(test)]
            tests::meanwhile(tests::Moment::Within, &self.target);
            fs::rename(new, &self.target).map_err(|error| format!("cannot write it: {error}"))?;
            self.new = None;
        } else {
            fs::rename(&self.target, &old).map_err(|error| format!("cannot remove it: {error}"))?;
            self.old = Some(old);
        }
        self.is_taken = true;
        if (self.old.as_ref()).is_some_and(|old| !holds(old, self.was.as_ref())) {
            return Err("somebody has changed it meanwhile".to_string());
        }
        Ok(())
    }

    /// Makes it as it was. Answers the path and the reason where that fails, or where somebody has changed the
    /// file since it was taken.
    fn undo(self) -> Option<(String, String)> {
        if let Some(new) = &self.new {
            let _ = fs::remove_file(new);
        }
        #[cfg(test)]
        tests::meanwhile(tests::Moment::Undoing, &self.target);
        if self.is_taken && !holds(&self.target, self.becomes.as_ref()) {
            let kept = self.let_go().unwrap_or_default();
            let why = format!("somebody has changed it since, and it stays so{kept}");
            return Some((self.path, why));
        }
        let undone = match &self.old {
            #[cfg(test)]
            Some(_) if self.is_taken && tests::UNDO_FAILS.get() => {
                Err(std::io::Error::other("a test keeps it from going back"))
            }
            Some(old) if self.is_taken => fs::rename(old, &self.target),
            Some(old) => {
                let _ = fs::remove_file(old);
                Ok(())
            }
            None if self.is_taken => fs::remove_file(&self.target),
            None => Ok(()),
        };
        if let Some(made) = &self.made {
            let _ = fs::remove_dir(made);
        }
        undone
            .err()
            .map(|error| (self.path, format!("has its new content, and {error}")))
    }

    /// Lets go of what was there, and of a directory that is empty now. Answers a sentence where what was there is
    /// kept.
    fn finish(self) -> Option<String> {
        #[cfg(test)]
        tests::meanwhile(
            tests::Moment::After,
            self.old.as_ref().unwrap_or(&self.target),
        );
        let kept = self.let_go();
        if let Some(dir) = self.target.parent()
            && fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
        {
            let _ = fs::remove_dir(dir);
        }
        kept.map(|kept| {
            format!(
                "Somebody has changed {} while it was put back{kept}",
                self.path
            )
        })
    }

    /// Removes what was there, whose content is in the store, unless an editor that had the file open has written
    /// into it since. That gets a name that a person finds and no build reads, and the answer says which.
    fn let_go(&self) -> Option<String> {
        let old = self.old.as_ref()?;
        if holds(old, self.was.as_ref()) {
            let _ = fs::remove_file(old);
            return None;
        }
        let kept = keep_beside(&self.target, old);
        Some(format!(": what was written then is in {}", kept.display()))
    }
}

/// What a recovery leaves for somebody's sake ([`Journal::hands`]).
#[derive(Debug, Default)]
struct Hands {
    /// The files that somebody changed or removed.
    by_hand: BTreeSet<String>,
    /// Those, and the ones that belong to them.
    stays: BTreeSet<String>,
    /// Of `stays` what the image wrote.
    with: BTreeSet<String>,
    /// The files that belong together.
    groups: Vec<BTreeSet<String>>,
    /// The files of changes that were interrupted.
    begun: BTreeSet<String>,
    /// What came of it.
    outcome: Outcome,
    /// What somebody wrote while the files were put back, a sentence for each.
    edited: Vec<String>,
}

/// What a recovery says of the changes that it left in the files, or took back half done.
struct Told {
    /// The changes whose files stay, by their sequence numbers. They are offered all the same, for a part of
    /// one may not have been written.
    stayed: BTreeSet<u64>,
    words: Option<String>,
}

impl Hands {
    /// The same where not all could be put back.
    fn all_stay(mut self, walk: &read::Walk, outcome: Outcome) -> Hands {
        let changes = walk.changes.iter().flat_map(|(_, files)| files);
        self.stays.extend(changes.chain(&self.begun).cloned());
        self.with = BTreeSet::new();
        self.outcome = outcome;
        self
    }

    fn tell(&self, reading: &Reading, walk: &read::Walk) -> Told {
        let change = |seq: u64| {
            let lines = reading.lines_of(seq);
            let line = lines.iter().find(|line| line.kind == Kind::CodeChange)?;
            line.value.get("change").map(words_of_change)
        };
        let whole: Vec<u64> = (walk.changes.iter())
            .filter(|(_, files)| files.iter().any(|path| self.stays.contains(path)))
            .map(|(seq, _)| *seq)
            .collect();
        let mut words = Vec::new();
        if !self.with.is_empty() {
            let edited: Vec<String> = (self.by_hand.iter())
                .filter(|path| self.groups.iter().any(|files| files.contains(*path)))
                .cloned()
                .collect();
            let changes: Vec<String> = (walk.changes.iter())
                .filter(|(_, files)| files.iter().any(|path| self.with.contains(path)))
                .filter_map(|(seq, _)| change(*seq))
                .collect();
            words.push(format!(
                "{} {} changed by hand, so what belongs to {} stays as it is too: {}{}",
                some_of(&edited),
                if edited.len() == 1 { "was" } else { "were" },
                if edited.len() == 1 { "it" } else { "them" },
                some_of(&self.with.iter().cloned().collect::<Vec<_>>()),
                if changes.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", some_of(&changes))
                }
            ));
        }
        // A change without a line for its files, to a class or a package of the files begun.
        let mut halves = Vec::new();
        for index in &walk.offered {
            let line = &reading.lines[*index];
            let Some(value) = line.value.get("change") else {
                continue;
            };
            let class = value.get("className").and_then(Value::as_str);
            let is_begun = (self.begun.iter()).any(|path| class_of_file(path) == class);
            if line.kind == Kind::CodeChange
                && class.is_some()
                && is_begun
                && !walk.changes.iter().any(|(seq, _)| *seq == line.seq)
            {
                halves.push(words_of_change(value));
            }
        }
        if !halves.is_empty() {
            let halves = some_of(&halves);
            words.push(if self.begun.iter().any(|path| self.stays.contains(path)) {
                format!(
                    "Interrupted was: {halves}. Look whether the files have it once"
                )
            } else {
                format!(
                    "Interrupted was: {halves}. Its files are as they were before. To make it again, take it from what is offered; to take a method out, remove it in the image, not in the file"
                )
            });
        }
        Told {
            stayed: whole.into_iter().collect(),
            words: (!words.is_empty()).then(|| words.join(". ")),
        }
    }
}

/// The first of `words`, and how many more there are. They come from files that anybody may have written, and go to
/// a terminal: no control character, and nothing endless.
fn some_of(words: &[String]) -> String {
    const SOME: usize = 5;
    let mut some: Vec<String> = (words.iter().take(SOME))
        .map(|word| {
            let plain = |c: char| if c.is_control() { '?' } else { c };
            let mut short: String = word.chars().take(200).map(plain).collect();
            if word.chars().nth(200).is_some() {
                short.push('…');
            }
            short
        })
        .collect();
    if words.len() > SOME {
        some.push(format!("{} more", words.len() - SOME));
    }
    some.join(", ")
}

/// A journal's code change in a few words: `Order >> total saved in accessing`.
fn words_of_change(change: &Value) -> String {
    let text = |key: &str| change.get(key).and_then(Value::as_str);
    let class = text("className").or(text("name")).unwrap_or("?");
    let side = match text("side") {
        Some("class") => " class",
        _ => "",
    };
    match text("kind") {
        Some("methodSave") => {
            let selector = text("source").and_then(read::selector_of);
            format!(
                "{class}{side} >> {} saved {}",
                selector.as_deref().unwrap_or("?"),
                text("category").map_or("without a category".to_string(), |category| format!(
                    "in {category}"
                ))
            )
        }
        Some("methodRemoval") => {
            format!(
                "{class}{side} >> {} removed",
                text("selector").unwrap_or("?")
            )
        }
        Some("classRemoval") => format!("the class {class} removed"),
        Some("packageDefinition") => format!("the package {class} defined"),
        Some("packageRemoval") => format!("the package {class} removed"),
        // A definition has the name in its header.
        Some("classSave") => "a class defined".to_string(),
        _ => format!("the class {class} changed"),
    }
}

/// An offered entry as the record lists it: enough for the agent to choose, the whole through
/// `journalEntry`.
fn offer_of(reading: &Reading, line: &read::Line, untracked: bool) -> Value {
    let cut = |text: &str, max: usize| {
        if text.chars().count() <= max {
            text.to_string()
        } else {
            let mut cut: String = text.chars().take(max).collect();
            cut.push('…');
            cut
        }
    };
    let mut members = vec![
        ("seq".to_string(), Value::count(line.seq)),
        ("unit".to_string(), Value::count(line.unit)),
        ("kind".to_string(), Value::str(line.kind.name())),
        ("line".to_string(), Value::count(line.number)),
        (
            "workspace".to_string(),
            line.value.get("workspace").cloned().unwrap_or(Value::Null),
        ),
    ];
    match line.kind {
        Kind::CodeChange => {
            let change = line.value.get("change").cloned().unwrap_or(Value::Null);
            let mut summary = Vec::new();
            for key in ["kind", "className", "side", "selector", "name", "package"] {
                if let Some(value) = change.get(key) {
                    summary.push((key.to_string(), value.clone()));
                }
            }
            if let Some(source) = change.get("source").and_then(Value::as_str)
                && let Some(selector) = read::selector_of(source)
            {
                summary.push(("selector".to_string(), Value::str(selector)));
            }
            members.push(("change".to_string(), Value::Object(summary)));
            let files: Vec<Value> = reading
                .lines_of(line.seq)
                .iter()
                .filter(|l| l.kind == Kind::FilesWritten)
                .flat_map(|l| {
                    l.value
                        .get("files")
                        .and_then(Value::as_array)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|f| f.get("path").cloned())
                        .collect::<Vec<_>>()
                })
                .collect();
            members.push(("files".to_string(), Value::Array(files)));
        }
        Kind::Evaluation => {
            let source = line
                .value
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or("");
            members.push(("source".to_string(), Value::str(cut(source, 2000))));
            members.push((
                "outcome".to_string(),
                line.value.get("outcome").cloned().unwrap_or(Value::Null),
            ));
            members.push(("untracked".to_string(), Value::Bool(untracked)));
        }
        Kind::Installed => {
            let change = line.value.get("change").cloned().unwrap_or(Value::Null);
            let mut summary = Vec::new();
            for key in ["kind", "className", "side", "selector"] {
                if let Some(value) = change.get(key) {
                    summary.push((key.to_string(), value.clone()));
                }
            }
            members.push(("change".to_string(), Value::Object(summary)));
        }
        _ => {}
    }
    Value::Object(members)
}

/// What the name of a file begins with that holds what was cut from a journal.
const REST: &str = "journal.rest-";

/// How many lines of `bytes` end in a line feed.
fn whole_lines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|byte| **byte == b'\n').count()
}

/// Moves the bytes of `path` after `valid` — a torn line, or the lines from one that failed — to
/// `journal.rest-<ms>` beside it and cuts the journal there, so that nothing is appended after
/// them (J.3).
fn set_aside_rest(path: &Path, valid: u64, notes: &mut Vec<String>) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let start = usize::try_from(valid)
        .unwrap_or(bytes.len())
        .min(bytes.len());
    if start == bytes.len() {
        return Ok(());
    }
    let aside = path.with_file_name(format!("{REST}{}", now_millis()));
    write_private(&aside, &bytes[start..])?;
    let file = File::options()
        .write(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.set_len(valid).map_err(|error| error.to_string())?;
    force(&file).map_err(|error| error.to_string())?;
    notes.push(format!(
        "{} bytes after the journal's last whole line were set aside in {}",
        bytes.len() - start,
        aside.display()
    ));
    Ok(())
}

/// One digest of the files that differ and their contents (`compare`): every changed and added
/// path with its SHA-256 now, every removed path marked, in path order.
fn digest_of(
    changed: &[String],
    added: &[String],
    removed: &[String],
    current: &BTreeMap<String, String>,
) -> String {
    let mut lines: Vec<String> = changed
        .iter()
        .chain(added)
        .map(|path| {
            format!(
                "{path}\t{}",
                current.get(path).map_or("unreadable", String::as_str)
            )
        })
        .chain(removed.iter().map(|path| format!("{path}\t-")))
        .collect();
    lines.sort();
    hex(&sha256(lines.join("\n").as_bytes()))
}

/// Moves this session's journal and units to `previous/1`, the older sessions one further, the
/// oldest beyond [`SESSIONS_KEPT`] removed; then the store keeps what the kept sessions name.
///
/// With `replaces` it takes the place of `previous/1`, and the older ones keep theirs.
///
/// Relies on the lock (the module documentation, items 3 and 7): no live process owns the
/// journal moved, and `previous/` is renumbered by one process at a time.
fn rotate(layout: &Layout, store: &Store, replaces: bool) -> Result<Vec<String>, String> {
    let previous = layout.previous();
    private_dir(&previous)?;
    let slot = |k: usize| previous.join(k.to_string());
    let oldest = slot(if replaces { 1 } else { SESSIONS_KEPT - 1 });
    if fs::symlink_metadata(&oldest).is_ok() {
        fs::remove_dir_all(&oldest)
            .map_err(|error| format!("cannot remove {}: {error}", oldest.display()))?;
    }
    for k in (1..SESSIONS_KEPT - 1).rev() {
        if !replaces && fs::symlink_metadata(slot(k)).is_ok() {
            fs::rename(slot(k), slot(k + 1)).map_err(|error| error.to_string())?;
        }
    }
    let first = slot(1);
    private_dir(&first)?;
    for name in [JOURNAL_FILE, "units"] {
        let from = layout.dir().join(name);
        if fs::symlink_metadata(&from).is_ok() {
            fs::rename(&from, first.join(name)).map_err(|error| error.to_string())?;
        }
    }
    for entry in fs::read_dir(layout.dir()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(REST) {
            let _ = fs::rename(entry.path(), first.join(name));
        }
    }
    // Of the session before; its files are as it left them.
    let _ = fs::remove_file(layout.writes());
    private_dir(&layout.units())?;
    Ok(collect_store(layout, store))
}

/// Where the journal that was read names no unit: how many manifests `units` has all the same. There are more than
/// none where a start was ended between a unit's manifest and its line, and where the journal was cut to
/// nothing, as a power cut may leave it. `None` for a journal with a unit or an unread line, and a great number for a
/// directory that can't be listed.
fn manifests_without_a_line(reading: &Reading, units: &Path) -> Option<usize> {
    let names_none = reading.stopped.is_none()
        && (reading.lines.iter()).all(|line| matches!(line.kind, Kind::Writers | Kind::Stop));
    if !names_none {
        return None;
    }
    match fs::read_dir(units).and_then(Iterator::collect::<Result<Vec<_>, _>>) {
        Ok(entries) => Some(
            (entries.iter())
                .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                .count(),
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(0),
        Err(_) => Some(usize::MAX),
    }
}

/// Removes the journal of a session that has no unit, and what it may have left of its first one.
///
/// Relies on the lock, as [`rotate`] does.
fn drop_session(layout: &Layout, store: &Store) -> Result<Vec<String>, String> {
    fs::remove_file(layout.journal())
        .map_err(|error| format!("cannot remove {}: {error}", layout.journal().display()))?;
    for entry in fs::read_dir(layout.units()).into_iter().flatten().flatten() {
        let _ = fs::remove_file(entry.path());
    }
    let _ = fs::remove_file(layout.writes());
    Ok(collect_store(layout, store))
}

/// Removes the store's contents that no kept manifest and no kept recovery names.
///
/// Relies on the lock (the module documentation, item 7): no other session stores a file
/// meanwhile, whose manifest or recovery this reading would not see.
///
/// Where it can't be known what a kept session names, its manifests or its journal not being readable or not
/// theirs, nothing is removed: a content may be named there alone. Answers a sentence for each such file.
fn collect_store(layout: &Layout, store: &Store) -> Vec<String> {
    let mut named = BTreeSet::new();
    let mut unknown: Vec<(PathBuf, String)> = Vec::new();
    let mut sessions = vec![layout.dir().to_path_buf()];
    for k in 1..SESSIONS_KEPT {
        sessions.push(layout.previous().join(k.to_string()));
    }
    // What is not there names nothing; anything else that keeps a file from being read hides what it names.
    let is_gone = |error: &std::io::Error| error.kind() == std::io::ErrorKind::NotFound;
    for session in &sessions {
        let units = session.join("units");
        let listed = fs::read_dir(&units).and_then(Iterator::collect::<Result<Vec<_>, _>>);
        let entries = listed.unwrap_or_else(|error| {
            if !is_gone(&error) {
                unknown.push((units, error.to_string()));
            }
            Vec::new()
        });
        for entry in entries {
            // A manifest has its name once it is whole.
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let read = (fs::read(entry.path()).map_err(|error| error.to_string()))
                .and_then(|bytes| json::parse(&bytes).map_err(|error| error.to_string()));
            let files = match &read {
                Ok(value) => (value.get("files").and_then(Value::as_array))
                    .ok_or_else(|| "it is no manifest".to_string()),
                Err(reason) => Err(reason.clone()),
            };
            match files {
                Ok(files) => named.extend(
                    (files.iter())
                        .filter_map(|file| file.get("sha256").and_then(Value::as_str))
                        .map(str::to_string),
                ),
                Err(reason) => unknown.push((entry.path(), reason)),
            }
        }
        let journal = session.join(JOURNAL_FILE);
        let bytes = fs::read(&journal).unwrap_or_else(|error| {
            if !is_gone(&error) {
                unknown.push((journal.clone(), error.to_string()));
            }
            Vec::new()
        });
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            if !line.windows(11).any(|w| w == b"\"recovered\"") {
                continue;
            }
            let value = match json::parse(line.strip_suffix(b"\n").unwrap_or(line)) {
                Ok(value) => value,
                // The last line of a process that ended while it wrote it.
                Err(_) if line.last() != Some(&b'\n') => continue,
                Err(error) => {
                    unknown.push((journal.clone(), error.to_string()));
                    continue;
                }
            };
            let files = value.get("report").and_then(|r| r.get("files"));
            for key in ["kept", "removed", "found", "restored"] {
                for file in files
                    .and_then(|f| f.get(key))
                    .and_then(Value::as_array)
                    .unwrap_or(&[])
                {
                    for field in ["sha256", "replaced"] {
                        if let Some(hash) = file.get(field).and_then(Value::as_str) {
                            named.insert(hash.to_string());
                        }
                    }
                }
            }
        }
    }
    if unknown.is_empty() {
        store.collect(&named);
    }
    (unknown.iter())
        .map(|(path, why)| {
            format!(
                "{} could not be read ({why}): it is not known what it names, so nothing of the change journal's store is removed",
                path.display()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::read::tests::{H, line};
    use super::*;

    thread_local! {
        /// The forced writes of this thread ([`force`]), and the files that it read ([`read_limited`]).
        pub(super) static FORCED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        pub(super) static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        /// After how many files the putting back of a unit fails on this thread, and whether it can't be undone.
        static FAILS_AFTER: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
        pub(super) static UNDO_FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// When somebody writes into a file that is being put back.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Moment {
        /// Before it is touched.
        Before,
        /// When it has its second name and not yet its new content.
        Within,
        /// When all files have their new contents; the path is the second name's.
        After,
        /// When it is about to be taken back.
        Undoing,
    }

    type Meanwhile = Box<dyn Fn(Moment, &Path)>;

    thread_local! {
        static MEANWHILE: std::cell::RefCell<Option<Meanwhile>> = const { std::cell::RefCell::new(None) };
    }

    pub(super) fn meanwhile(moment: Moment, path: &Path) {
        MEANWHILE.with_borrow(|edit| {
            if let Some(edit) = edit {
                edit(moment, path);
            }
        });
    }

    pub(super) fn fails_now(why: &str) -> Result<(), String> {
        match FAILS_AFTER.get() {
            Some(0) => Err(why.to_string()),
            left => {
                FAILS_AFTER.set(left.map(|left| left - 1));
                Ok(())
            }
        }
    }

    /// A scratch project: `build/` and a sources root with one package.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = mt_scratch::path(&format!(
                "manytalk-journal-{name}-{:?}",
                std::thread::current().id()
            ));
            fs::create_dir_all(dir.join("build")).unwrap();
            fs::create_dir_all(dir.join("src/Shapes")).unwrap();
            fs::write(
                dir.join("src/Shapes/package.st"),
                "Package { #name : #Shapes }\n",
            )
            .unwrap();
            fs::write(dir.join("src/Shapes/Square.class.st"), "square v1\n").unwrap();
            Scratch(dir.canonicalize().unwrap())
        }

        fn build(&self) -> PathBuf {
            self.0.join("build")
        }

        fn src(&self) -> PathBuf {
            self.0.join("src")
        }

        fn file(&self, rel: &str) -> PathBuf {
            self.src().join(rel)
        }
    }

    fn record(journal: &Journal) -> Value {
        json::parse(journal.recovery().as_bytes()).unwrap()
    }

    fn append(journal: &Journal, text: &str, sync: bool) {
        let path = journal.path_text.clone();
        journal
            .append(&path, format!("{text}\n").as_bytes(), sync)
            .unwrap();
    }

    fn snapshot_line(journal: &Journal, seq: u64, unit: u64, intent: &str) -> String {
        let snapshot = json::parse(journal.snapshot(unit).unwrap().as_bytes()).unwrap();
        let manifest = snapshot
            .get("manifest")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        line(
            seq,
            unit,
            "unitClosed",
            &format!(r#""manifest":"{manifest}","files":2,"intents":["{intent}"]"#),
        )
    }

    /// The image's write of a file through `fileWrite`, followed as the host follows it.
    fn image_writes(journal: &Journal, scratch: &Scratch, rel: &str, text: &str) -> String {
        let token = journal.write_token();
        let path = scratch.file(rel);
        journal.write_starting(token, &path, text.as_bytes());
        fs::write(&path, text).unwrap();
        journal.write_ended(token, true);
        journal.written(rel).unwrap()
    }

    #[test]
    fn a_new_session_is_owner_only_and_its_primitives_are_confined() {
        let scratch = Scratch::new("new");
        let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        let journal = opened.journal;
        let rec = record(&journal);
        assert_eq!(rec.get("state").and_then(Value::as_str), Some("new"));
        assert_eq!(rec.get("nextSeq"), Some(&Value::Int(1)));
        assert_eq!(rec.get("nextUnit"), Some(&Value::Int(0)));
        assert_eq!(rec.get("recovered"), Some(&Value::Null));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(journal.layout().dir()), 0o700);
            assert_eq!(mode(&journal.layout().units()), 0o700);
            assert_eq!(mode(&journal.layout().store()), 0o700);
            assert_eq!(mode(&journal.layout().journal()), 0o600);
        }
        // fileAppend: the journal alone, one line at a time.
        let elsewhere = scratch.0.join("elsewhere.jsonl");
        assert!(
            journal
                .append(elsewhere.to_str().unwrap(), b"{}\n", false)
                .is_err()
        );
        let path = journal.path_text.clone();
        assert!(journal.append(&path, b"{}", false).is_err());
        assert!(journal.append(&path, b"{}\n{}\n", false).is_err());
        assert_eq!(journal.append(&path, b"{}\n", true).unwrap(), 3);
        // A snapshot stores each file once and refuses to write a unit twice.
        let snapshot = json::parse(journal.snapshot(0).unwrap().as_bytes()).unwrap();
        assert_eq!(snapshot.get("files"), Some(&Value::Int(2)));
        assert_eq!(snapshot.get("stored"), Some(&Value::Int(2)));
        assert!(journal.snapshot(0).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let stored = fs::read_dir(journal.layout().store())
                .unwrap()
                .next()
                .unwrap()
                .unwrap();
            assert_eq!(
                fs::metadata(stored.path()).unwrap().permissions().mode() & 0o777,
                0o600
            );
            let unit = journal.layout().unit(0);
            assert_eq!(
                fs::metadata(unit).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let again = json::parse(journal.snapshot(1).unwrap().as_bytes()).unwrap();
        assert_eq!(again.get("stored"), Some(&Value::Int(0)));
    }

    /// The whole security descriptor's owner and DACL of `path` (slice WS-W2's tests).
    #[cfg(windows)]
    fn owner_and_dacl(path: &Path) -> (String, mt_platform::Dacl) {
        let sddl = mt_platform::security_of(path).unwrap();
        let owner = mt_platform::owner_of_sddl(&sddl).unwrap().to_string();
        (owner, mt_platform::Dacl::parse(&sddl).unwrap())
    }

    /// ADR-035 J.8 (slice WS-W2): a project whose directory lets `Users` (`BU`) read and
    /// `Everyone` (`WD`) change what is made in it — a second drive's root lets every authenticated
    /// user do so — keeps both out of its journal: out of a new session's files, and out of what an
    /// earlier start, before the fix, left there with its parent's ACL and an entry of its own.
    /// Afterwards the directory is the user's, protected, with exactly the three entries, and every
    /// entry inside is the user's, `SYSTEM`'s or the Administrators' and inherits the three alone.
    #[cfg(windows)]
    #[test]
    fn on_windows_the_journal_outside_the_profile_is_its_users_alone() {
        let scratch = Scratch::new("acl");
        let root = scratch.0.to_string_lossy().into_owned();
        let icacls = |args: &[&str]| {
            let status = std::process::Command::new("icacls.exe")
                .args(args)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "icacls {args:?}: {status}");
        };
        icacls(&[
            &root,
            "/grant",
            "*S-1-5-32-545:(OI)(CI)RX",
            "*S-1-1-0:(OI)(CI)M",
            "/q",
        ]);
        let earlier = scratch.build().join(JOURNAL_DIR).join("store");
        fs::create_dir_all(&earlier).unwrap();
        let stored = earlier.join("0".repeat(64));
        fs::write(&stored, "an earlier session's file\n").unwrap();
        icacls(&[&stored.to_string_lossy(), "/grant", "*S-1-1-0:R", "/q"]);
        let left = mt_platform::dacl_of(&stored).unwrap();
        assert!(left.contains(";;;BU)") && left.contains(";;;WD)"), "{left}");

        let open = || {
            Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal
        };
        let user = mt_platform::user_sid().unwrap();
        // Everything under the journal's directory is the user's alone. Who made a file is its owner until the
        // next start: the user, or the Administrators where the process is one of theirs.
        let everything = |layout: &Layout| {
            let (owner, top) = owner_and_dacl(layout.dir());
            assert_eq!(owner, user);
            assert!(top.is_owner_only_top(&user), "{top:?}");
            assert_eq!(top.aces.len(), 3, "{top:?}");
            let mut paths = Vec::new();
            let mut dirs = vec![layout.dir().to_path_buf()];
            while let Some(dir) = dirs.pop() {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        dirs.push(path.clone());
                    }
                    paths.push(path);
                }
            }
            for path in &paths {
                let (owner, dacl) = owner_and_dacl(path);
                assert!(
                    [user.as_str(), "SY", "BA"].contains(&owner.as_str()),
                    "{}: {owner}",
                    path.display()
                );
                assert!(
                    dacl.is_inherited_owner_only(&user),
                    "{}: {dacl:?}",
                    path.display()
                );
                assert_eq!(dacl.aces.len(), 3, "{}: {dacl:?}", path.display());
            }
            paths
        };
        let packs = |layout: &Layout| -> BTreeSet<PathBuf> {
            (fs::read_dir(layout.store()).unwrap())
                .map(|entry| entry.unwrap().path())
                .filter(|path| {
                    let name = path.file_name().unwrap().to_string_lossy();
                    name.starts_with("pack-")
                })
                .collect()
        };
        let content = |text: &str| (hex(&sha256(text.as_bytes())), text.as_bytes().to_vec());

        // A session with a unit, and two packs: of one the unit names a part, of the other all.
        let journal = open();
        let layout = journal.layout().clone();
        let part = ["square v1\n", "circle v1\n", "no unit names it\n"].map(content);
        journal.store.put(&part).unwrap();
        let part = packs(&layout);
        fs::write(scratch.file("Shapes/Circle.class.st"), "circle v1\n").unwrap();
        fs::write(scratch.file("Shapes/Oval.class.st"), "oval v1\n").unwrap();
        fs::write(scratch.file("Shapes/Line.class.st"), "line v1\n").unwrap();
        append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
        append(&journal, &line(2, 1, "stop", ""), true);
        let first = packs(&layout);
        let whole: BTreeSet<_> = first.difference(&part).cloned().collect();
        assert_eq!((part.len(), whole.len()), (1, 1));
        let made = everything(&layout);
        for path in [
            layout.journal(),
            layout.units(),
            layout.unit(0),
            layout.store(),
            stored.clone(),
            layout.previous(),
        ] {
            assert!(made.contains(&path), "{}", path.display());
        }

        // The next start makes the user the owner of what the last one made: the store and the pack that it
        // keeps, the journal and the manifest that it moves to `previous/1/`. The pack of which it keeps a part is
        // written anew, and the earlier session's file, which no manifest names, is collected.
        drop(journal);
        let journal = open();
        everything(&layout);
        let second = packs(&layout);
        assert!(second.is_superset(&whole) && second.is_disjoint(&part));
        assert_eq!(second.len(), 2);
        assert!(!stored.exists());
        let kept = layout.previous().join("1");
        let moved = [
            layout.store(),
            kept.join(JOURNAL_FILE),
            kept.join("units").join("0.json"),
        ];
        for path in moved.iter().chain(&whole) {
            assert_eq!(owner_and_dacl(path).0, user, "{}", path.display());
        }

        // A session that a writer without a journal sets aside, and what the start after that finds.
        append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
        drop(journal);
        assert!(Journal::set_aside(&scratch.build()).unwrap());
        everything(&layout);
        let journal = open();
        everything(&layout);
        assert_eq!(packs(&layout), second);
        let moved = [1, 2].map(|k| {
            let previous = layout.previous().join(k.to_string());
            previous.join("units").join("0.json")
        });
        for path in moved.iter().chain(&second) {
            assert_eq!(owner_and_dacl(path).0, user, "{}", path.display());
        }
        drop(journal);
    }

    /// ADR-035 J.8 (slice WS-W2): a junction where the journal's directory should be is refused,
    /// and what it points to is left as it was.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_junction_where_the_journal_lives_is_refused() {
        let scratch = Scratch::new("junction");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        let before = mt_platform::dacl_of(&elsewhere).unwrap();
        let status = std::process::Command::new("cmd.exe")
            .args(["/c", "mklink", "/J"])
            .arg(scratch.build().join(JOURNAL_DIR))
            .arg(&elsewhere)
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "mklink /J: {status}");
        let error = Journal::open(&scratch.build(), &scratch.src()).unwrap_err();
        assert!(error.contains("not a directory"), "{error}");
        assert_eq!(mt_platform::dacl_of(&elsewhere).unwrap(), before);
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        fs::remove_dir(scratch.build().join(JOURNAL_DIR)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused_where_the_journal_lives() {
        let scratch = Scratch::new("links");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, scratch.build().join(JOURNAL_DIR)).unwrap();
        let error = Journal::open(&scratch.build(), &scratch.src()).unwrap_err();
        assert!(error.contains("not a directory"), "{error}");
        fs::remove_file(scratch.build().join(JOURNAL_DIR)).unwrap();
        fs::create_dir(scratch.build().join(JOURNAL_DIR)).unwrap();
        std::os::unix::fs::symlink(
            elsewhere.join("j"),
            scratch.build().join(JOURNAL_DIR).join(JOURNAL_FILE),
        )
        .unwrap();
        let error = Journal::open(&scratch.build(), &scratch.src()).unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
        assert!(!elsewhere.join("j").exists());
    }

    /// No build reads a directory without a `package.st`: whoever deletes, writes or edits a file there changes
    /// nothing of the project, and no change is refused for it, then or once the directory has one.
    #[test]
    fn what_changes_where_no_build_reads_is_no_change_of_the_project() {
        let scratch = Scratch::new("unread");
        let file = |name: &str| scratch.src().join("Lost").join(name);
        fs::create_dir_all(scratch.src().join("Lost")).unwrap();
        for name in ["Bill.class.st", "Order.class.st"] {
            fs::write(file(name), "one\n").unwrap();
        }
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        journal.snapshot(0).unwrap();
        let compare = || json::parse(journal.compare(None).unwrap().as_bytes()).unwrap();
        fs::remove_file(file("Bill.class.st")).unwrap();
        fs::write(file("Order.class.st"), "another\n").unwrap();
        fs::write(file("New.class.st"), "new\n").unwrap();
        assert_eq!(compare().get("matches"), Some(&Value::Bool(true)));
        // Written by somebody else, the manifest is a change, and alone.
        fs::write(file("package.st"), "Package { #name : #Lost }\n").unwrap();
        let answer = compare();
        assert_eq!(answer.get("matches"), Some(&Value::Bool(false)));
        let text = json::render(&answer);
        assert!(text.contains("Lost/package.st"), "{text}");
        assert!(
            !text.contains("Lost/Bill") && !text.contains("Lost/New"),
            "{text}"
        );
    }

    /// Slice WS-W2 (WS-MC4's m2): a same-size rewrite within one tick of the expected stamp's own
    /// write — the same size and time, which is all the journal's stamp holds — is noticed however
    /// long after it the comparison runs, since that stamp was read too soon after its write to
    /// stand for the bytes; a comparison that finds the same bytes later renews it, and from then
    /// on the stamp stands for them. The tick is made here on every system: the file's time set
    /// back ten seconds, the expected stamp read a millisecond after it.
    #[test]
    fn a_same_size_rewrite_within_a_tick_of_the_snapshot_is_noticed_later_too() {
        let scratch = Scratch::new("tick");
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        let compare =
            |journal: &Journal| json::parse(journal.compare(None).unwrap().as_bytes()).unwrap();
        let rel = "Shapes/Square.class.st";
        let path = scratch.file(rel);
        let written = SystemTime::now() - std::time::Duration::from_secs(10);
        let set_back = |path: &Path| {
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(written).unwrap();
        };
        set_back(&path);
        journal.snapshot(0).unwrap();
        lock(&journal.state).expected.get_mut(rel).unwrap().checked =
            written + std::time::Duration::from_millis(1);
        // The rewrite of the same size within the tick: the same stamp.
        fs::write(&path, "square v2\n").unwrap();
        set_back(&path);
        let answer = compare(&journal);
        assert_eq!(
            answer.get("matches"),
            Some(&Value::Bool(false)),
            "{answer:?}"
        );
        assert_eq!(
            answer
                .get("changed")
                .and_then(Value::as_array)
                .map(<[Value]>::len),
            Some(1),
            "{answer:?}"
        );
        // The file put back, a comparison reads it now and renews the stamp, which is settled
        // from then on: the comparison trusts it without a read.
        fs::write(&path, "square v1\n").unwrap();
        set_back(&path);
        assert_eq!(compare(&journal).get("matches"), Some(&Value::Bool(true)));
        let renewed = lock(&journal.state).expected.get(rel).unwrap().clone();
        assert!(crate::sources::settled_at(
            renewed.modified,
            renewed.checked
        ));
        lock(&journal.state).expected.get_mut(rel).unwrap().hash = "0".repeat(64);
        assert_eq!(
            compare(&journal).get("matches"),
            Some(&Value::Bool(true)),
            "a settled stamp stands for its bytes"
        );
    }

    /// The review of slice WS-W2, n1: a write of the image's whose end is reported long after it
    /// ran — its stamp counted as read at its start, not at its end — leaves a same-size rewrite
    /// another process made within the write's tick to the next compare, which reads it. The
    /// delay is made here: the write's start and the file's time set back ten seconds.
    #[test]
    fn a_write_that_ends_late_leaves_a_rewrite_within_its_tick_to_the_compare() {
        let scratch = Scratch::new("late");
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        journal.snapshot(0).unwrap();
        let rel = "Shapes/Square.class.st";
        let path = scratch.file(rel);
        let started = SystemTime::now() - std::time::Duration::from_secs(10);
        let token = journal.write_token();
        journal.write_starting(token, &path, b"square v2\n");
        lock(&journal.state)
            .pending
            .get_mut(&token)
            .unwrap()
            .started = started;
        // The image's write, then another process's of the same size within its tick.
        fs::write(&path, "square v2\n").unwrap();
        fs::write(&path, "square vX\n").unwrap();
        let file = File::options().write(true).open(&path).unwrap();
        file.set_modified(started + std::time::Duration::from_millis(1))
            .unwrap();
        drop(file);
        journal.write_ended(token, true);
        let expected = lock(&journal.state).expected.get(rel).unwrap().clone();
        assert_eq!(expected.checked, started);
        assert!(!crate::sources::settled_at(
            expected.modified,
            expected.checked
        ));
        let answer = json::parse(journal.compare(None).unwrap().as_bytes()).unwrap();
        assert_eq!(
            answer.get("matches"),
            Some(&Value::Bool(false)),
            "{answer:?}"
        );
    }

    #[test]
    fn the_comparison_follows_the_image_s_writes_and_names_the_unit_the_files_match() {
        let scratch = Scratch::new("compare");
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        let matches =
            |journal: &Journal| json::parse(journal.compare(None).unwrap().as_bytes()).unwrap();
        journal.snapshot(0).unwrap();
        assert_eq!(matches(&journal).get("matches"), Some(&Value::Bool(true)));
        // The image's own write matches; so does a write in flight.
        image_writes(&journal, &scratch, "Shapes/Square.class.st", "square v2\n");
        assert_eq!(matches(&journal).get("matches"), Some(&Value::Bool(true)));
        let token = journal.write_token();
        let path = scratch.file("Shapes/Square.class.st");
        journal.write_starting(token, &path, b"square v3\n");
        fs::write(&path, "square v3\n").unwrap();
        assert_eq!(matches(&journal).get("matches"), Some(&Value::Bool(true)));
        journal.write_ended(token, true);
        journal.snapshot(1).unwrap();
        // A hand edit back to unit 0's contents: the files are unit 0's.
        fs::write(&path, "square v1\n").unwrap();
        let answer = matches(&journal);
        assert_eq!(answer.get("matches"), Some(&Value::Bool(false)));
        assert_eq!(
            answer.get("changed"),
            Some(&Value::Array(vec![Value::str("Shapes/Square.class.st")]))
        );
        assert_eq!(answer.get("unit"), Some(&Value::Int(0)));
        assert_eq!(
            answer.get("files"),
            Some(&Value::Array(vec![Value::object([
                ("path", Value::str("Shapes/Square.class.st")),
                ("unit", Value::Int(0)),
            ])]))
        );
        // A file no unit has: changed, added, no unit.
        fs::write(scratch.file("Shapes/Circle.class.st"), "circle\n").unwrap();
        let answer = matches(&journal);
        assert_eq!(
            answer.get("added"),
            Some(&Value::Array(vec![Value::str("Shapes/Circle.class.st")]))
        );
        assert_eq!(answer.get("unit"), Some(&Value::Null));
        fs::remove_file(scratch.file("Shapes/Circle.class.st")).unwrap();
        fs::remove_file(&path).unwrap();
        let answer = matches(&journal);
        assert_eq!(
            answer.get("removed"),
            Some(&Value::Array(vec![Value::str("Shapes/Square.class.st")]))
        );
    }

    #[test]
    fn a_crash_continues_the_session_and_recovers_to_the_last_unit() {
        let scratch = Scratch::new("crash");
        let square = "Shapes/Square.class.st";
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            // Unit 1: a method installed by evaluation, a code change written by the image.
            append(
                &journal,
                &line(
                    2,
                    1,
                    "installed",
                    r#""change":{"kind":"methodAdded","className":"Integer","side":"instance","selector":"double","category":"*Shapes","source":"double ^ self * 2"}"#,
                ),
                false,
            );
            let hash = image_writes(&journal, &scratch, square, "square v2\n");
            append(
                &journal,
                &line(
                    3,
                    1,
                    "codeChange",
                    r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"area ^ 4","category":"accessing"},"prior":"absent","sequence":1,"files":"follow""#,
                ),
                false,
            );
            append(
                &journal,
                &line(
                    3,
                    1,
                    "filesWritten",
                    &format!(r#""sequence":1,"files":[{{"path":"{square}","sha256":"{hash}"}}]"#),
                ),
                false,
            );
            append(&journal, &snapshot_line(&journal, 4, 1, "checkpoint"), true);
            // Unit 2, never closed: another write of the image, a new class file, a hand edit,
            // an evaluation; then the crash, mid-line.
            let hash = image_writes(&journal, &scratch, square, "square v3\n");
            let circle = image_writes(&journal, &scratch, "Shapes/Circle.class.st", "circle\n");
            append(
                &journal,
                &line(
                    5,
                    2,
                    "codeChange",
                    r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"area ^ 9","category":"accessing"},"prior":"source:area ^ 4","sequence":2,"files":"follow""#,
                ),
                false,
            );
            append(
                &journal,
                &line(
                    5,
                    2,
                    "filesWritten",
                    &format!(
                        r#""sequence":2,"files":[{{"path":"{square}","sha256":"{hash}"}},{{"path":"Shapes/Circle.class.st","sha256":"{circle}"}}]"#
                    ),
                ),
                false,
            );
            fs::write(
                scratch.file("Shapes/package.st"),
                "Package { #name : #Shapes } \"edited\"\n",
            )
            .unwrap();
            append(
                &journal,
                &line(
                    6,
                    2,
                    "evaluation",
                    r#""source":"Square new area","handles":0,"outcome":"succeeded","printed":"9","since":5"#,
                ),
                false,
            );
            let path = journal.path_text.clone();
            journal
                .append(&path, b"{\"seq\":7,\"tor", false)
                .unwrap_err();
            let mut raw = File::options().append(true).open(&path).unwrap();
            raw.write_all(b"{\"seq\":7,\"tor").unwrap();
        }
        let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        let rec = record(&opened.journal);
        assert_eq!(rec.get("state").and_then(Value::as_str), Some("continued"));
        assert_eq!(rec.get("nextSeq"), Some(&Value::Int(7)));
        assert_eq!(rec.get("nextUnit"), Some(&Value::Int(3)));
        let recovered = rec.get("recovered").unwrap();
        assert_eq!(recovered.get("unit"), Some(&Value::Int(1)));
        assert_eq!(
            recovered.get("reason").and_then(Value::as_str),
            Some("crash")
        );
        // The image's own write after unit 1 restored, its new file removed, the hand edit kept.
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v2\n"
        );
        assert!(!scratch.file("Shapes/Circle.class.st").exists());
        assert!(
            fs::read_to_string(scratch.file("Shapes/package.st"))
                .unwrap()
                .contains("edited")
        );
        let files = recovered.get("files").unwrap();
        assert_eq!(count_of(files, "restored"), 1);
        assert_eq!(count_of(files, "removed"), 1);
        assert_eq!(count_of(files, "kept"), 1);
        // The method installed by evaluation in unit 1 is installed again; unit 2's code change and
        // evaluation are offered, by their numbers.
        let reinstall = recovered
            .get("reinstall")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(reinstall.len(), 1);
        assert_eq!(
            reinstall[0].get("selector").and_then(Value::as_str),
            Some("double")
        );
        let offered: Vec<i64> = recovered
            .get("offered")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(|o| o.get("seq").and_then(Value::as_int))
            .collect();
        assert_eq!(offered, vec![5, 6]);
        // The torn line was set aside; the journal ends with its last whole line.
        assert!(
            fs::read(opened.journal.layout().journal())
                .unwrap()
                .ends_with(b"\n")
        );
        assert!(
            opened.notes.iter().any(|n| n.contains("set aside")),
            "{:?}",
            opened.notes
        );
        // An offered entry is served whole, its files entry with it; another is not.
        let entry = json::parse(opened.journal.entry(5).unwrap().unwrap().as_bytes()).unwrap();
        assert_eq!(
            entry
                .get("lines")
                .and_then(Value::as_array)
                .map(<[Value]>::len),
            Some(2)
        );
        assert!(opened.journal.entry(3).unwrap().is_none());
    }

    /// Slice WS-MV10 (ADR-035 K.7): a read-only process that took writing over opens the journal
    /// a killed writer left without its `stop`; that session is kept as the previous one, never
    /// recovered — no file is restored under the running image, the writer's last write stays
    /// —, and a new session begins, carrying the writers of the session before.
    /// A save that moves `Square >> mv` from the class's file to an extension file of Core, as far as the image
    /// came with it, then what somebody did by hand, and then the next start: its note, the two files, and how many
    /// changes it offers. The unit before has `mv` in the class's file alone.
    fn started_after_a_move(
        name: &str,
        begun: &[bool],
        named: bool,
        by_hand: impl Fn(&Scratch),
    ) -> (String, Option<String>, Option<String>, usize) {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.src().join("Core")).unwrap();
        fs::write(scratch.file(OLD), WITH).unwrap();
        fs::write(scratch.file("Shapes/Circle.class.st"), "circle\n").unwrap();
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            append(
                &journal,
                &line(
                    2,
                    1,
                    "codeChange",
                    r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"mv ^ 1","category":"*Core"},"prior":"absent","sequence":1,"files":"follow""#,
                ),
                false,
            );
            let mut files = Vec::new();
            for ((rel, text), is_written) in [(NEW, MOVED), (OLD, WITHOUT)].into_iter().zip(begun) {
                if *is_written {
                    let hash = image_writes(&journal, &scratch, rel, text);
                    files.push(format!(r#"{{"path":"{rel}","sha256":"{hash}"}}"#));
                } else {
                    // It ended before the rename, or the write failed and the process went on.
                    let token = journal.write_token();
                    journal.write_starting(token, &scratch.file(rel), text.as_bytes());
                    if named {
                        journal.write_ended(token, false);
                    }
                }
            }
            if named {
                let files = files.join(",");
                append(
                    &journal,
                    &line(
                        2,
                        1,
                        "filesWritten",
                        &format!(r#""sequence":1,"files":[{files}]"#),
                    ),
                    false,
                );
                // A change of another class.
                let circle =
                    image_writes(&journal, &scratch, "Shapes/Circle.class.st", "circle 2\n");
                append(
                    &journal,
                    &line(
                        3,
                        1,
                        "codeChange",
                        r#""change":{"kind":"methodRemoval","className":"Circle","side":"class","selector":"new"},"prior":"absent","sequence":2,"files":"follow""#,
                    ),
                    false,
                );
                append(
                    &journal,
                    &line(
                        3,
                        1,
                        "filesWritten",
                        &format!(
                            r#""sequence":2,"files":[{{"path":"Shapes/Circle.class.st","sha256":"{circle}"}}]"#
                        ),
                    ),
                    false,
                );
            }
        }
        by_hand(&scratch);
        let read = |rel: &str| fs::read_to_string(scratch.file(rel)).ok();
        let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        let (old, new) = (read(OLD), read(NEW));
        let record = record(&opened.journal);
        let offered = (record.get("recovered"))
            .and_then(|r| r.get("offered"))
            .and_then(Value::as_array)
            .unwrap()
            .len();
        drop(opened.journal);
        // And once more, as where the first start doesn't get on: the same files.
        drop(Journal::open(&scratch.build(), &scratch.src()).unwrap());
        assert_eq!((read(OLD), read(NEW)), (old.clone(), new.clone()), "{name}");
        (opened.notes.join("\n"), old, new, offered)
    }

    const OLD: &str = "Shapes/Square.class.st";
    const NEW: &str = "Core/Square.extension.st";
    const WITH: &str = "square mv\n";
    const WITHOUT: &str = "square\n";
    const MOVED: &str = "extension mv\n";

    /// The files of one change belong together (ADR-035 J.4): if one stays as somebody left it, the others
    /// stay as the image wrote them, so that a method which the change moved is in one file, never in both or
    /// in none.
    #[test]
    fn a_changes_files_stay_together_where_somebody_edited_one() {
        let text = |text: &str| Some(text.to_string());
        let write = |rel: &'static str, text: &'static str| {
            move |scratch: &Scratch| fs::write(scratch.file(rel), text).unwrap()
        };
        let whole = [true, true];
        // Nobody: back to the unit, and both changes offered.
        let (note, old, new, offered) = started_after_a_move("nobody", &whole, true, |_| {});
        assert_eq!((old, new, offered), (text(WITH), None, 2), "{note}");
        assert!(!note.contains("by hand"), "{note}");
        // The new file, the old one, and one of another change alone.
        let hand = write(NEW, "extension mv edited\n");
        let (note, old, new, offered) = started_after_a_move("new", &whole, true, hand);
        assert_eq!(
            (old, new, offered),
            (text(WITHOUT), text("extension mv edited\n"), 2),
            "{note}"
        );
        assert!(
            note.contains("Core/Square.extension.st was changed by hand, so what belongs to it stays as it is too: Shapes/Square.class.st (Square >> mv saved in *Core)"),
            "{note}"
        );
        let hand = write(OLD, "square edited\n");
        let (note, old, new, offered) = started_after_a_move("old", &whole, true, hand);
        assert_eq!(
            (old, new, offered),
            (text("square edited\n"), text(MOVED), 2),
            "{note}"
        );
        assert!(
            note.contains("Shapes/Square.class.st was changed by hand"),
            "{note}"
        );
        let hand = write("Shapes/Circle.class.st", "circle edited\n");
        let (note, old, new, offered) = started_after_a_move("other", &whole, true, hand);
        assert_eq!((old, new, offered), (text(WITH), None, 2), "{note}");
        // The image could not take the method out of the old file, so the change's line names the new one alone.
        // The warning said to delete it there, and the person did, with the image's own bytes even.
        for by_hand in [WITHOUT, "square\n\n"] {
            let hand = write(OLD, by_hand);
            let (note, old, new, offered) =
                started_after_a_move("half", &[true, false], true, hand);
            assert_eq!(
                (old, new, offered),
                (text(by_hand), text(MOVED), 2),
                "{note}"
            );
        }
        // Removed by hand.
        let hand = |scratch: &Scratch| fs::remove_file(scratch.file(OLD)).unwrap();
        let (note, old, new, _) = started_after_a_move("removed", &whole, true, hand);
        assert_eq!((old, new), (None, text(MOVED)), "{note}");
    }

    /// The names in a start's sentence come from files that anybody may have written.
    #[test]
    fn a_sentence_names_a_few_and_no_control_characters() {
        let words: Vec<String> = (1..=7).map(|n| format!("a{n}\u{1b}[2J\n")).collect();
        assert_eq!(some_of(&words[..2]), "a1?[2J?, a2?[2J?");
        assert!(some_of(&words).ends_with("a5?[2J?, 2 more"));
        assert_eq!(some_of(&["x".repeat(300)]).chars().count(), 201);
    }

    /// The same of a change that was interrupted, whose files no line of the journal names.
    #[test]
    fn an_interrupted_changes_files_stay_together_too() {
        let text = |text: &str| Some(text.to_string());
        let nobody = |_: &Scratch| {};
        // At each point the image's own work is taken back.
        for (name, begun) in [
            ("before-the-first", &[false][..]),
            ("after-the-first", &[true]),
            ("before-the-second", &[true, false]),
            ("after-the-second", &[true, true]),
        ] {
            let (note, old, new, offered) = started_after_a_move(name, begun, false, nobody);
            assert_eq!((old, new, offered), (text(WITH), None, 1), "{name}: {note}");
            assert!(
                note.contains("Interrupted was: Square >> mv saved in *Core. Its files are as they were before. To make it again, take it from what is offered; to take a method out, remove it in the image, not in the file"),
                "{name}: {note}"
            );
        }
        // The method taken out of the old file by hand, which the image had not come to: it stays in the new one.
        let hand = |scratch: &Scratch| fs::write(scratch.file(OLD), "square\n\n").unwrap();
        for (name, begun) in [("edit-1", &[true][..]), ("edit-2", &[true, false])] {
            let (note, old, new, offered) = started_after_a_move(name, begun, false, hand);
            assert_eq!(
                (old, new, offered),
                (text("square\n\n"), text(MOVED), 1),
                "{note}"
            );
            assert!(
                note.contains("Shapes/Square.class.st was changed by hand, so what belongs to it stays as it is too: Core/Square.extension.st. Interrupted was: Square >> mv saved in *Core. Look whether the files have it once"),
                "{note}"
            );
        }
        // Known: by hand, with the very bytes that the image had begun to write. Nobody can tell the two
        // apart, so both files go back, and the note says how to take the method out.
        let hand = |scratch: &Scratch| fs::write(scratch.file(OLD), WITHOUT).unwrap();
        let (note, old, new, offered) = started_after_a_move("same", &[true, false], false, hand);
        assert_eq!((old, new, offered), (text(WITH), None, 1), "{note}");
        assert!(
            note.contains("remove it in the image, not in the file"),
            "{note}"
        );
    }

    /// What a unit asks of the disk does not grow with the project: a store that took a forced write for each
    /// source file kept a project of 20,000 waiting for two minutes at its first start.
    #[test]
    fn a_snapshot_forces_a_few_writes_however_many_files_there_are() {
        let scratch = Scratch::new("forced");
        for n in 0..300 {
            let name = format!("Shapes/Made{n}.class.st");
            fs::write(scratch.file(&name), format!("made {n}\n")).unwrap();
        }
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        let unit = |journal: &Journal, unit: u64| {
            FORCED.set(0);
            READ.set(0);
            let snapshot = json::parse(journal.snapshot(unit).unwrap().as_bytes()).unwrap();
            let stored = snapshot.get("stored").and_then(Value::as_int).unwrap();
            let counted = (stored, FORCED.get(), READ.get());
            let manifest = snapshot.get("manifest").and_then(Value::as_str).unwrap();
            let rest = format!(r#""manifest":"{manifest}","files":302,"intents":["start"]"#);
            append(journal, &line(unit + 1, unit, "unitClosed", &rest), true);
            counted
        };
        // The pack, its directory, and the manifest.
        let most = if cfg!(unix) { 3 } else { 2 };
        assert_eq!(unit(&journal, 0), (302, most, 302));
        assert_eq!(unit(&journal, 1), (0, 1, 302), "nothing new");
        image_writes(&journal, &scratch, "Shapes/Made7.class.st", "changed\n");
        assert_eq!(unit(&journal, 2), (1, 2, 302), "one content");
        // Another process: each content is checked once, those of the pack with one reading.
        append(&journal, &line(4, 3, "stop", ""), true);
        drop(journal);
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        assert_eq!(unit(&journal, 0), (0, 1, 303));
    }

    /// A project whose store an earlier version made, a file for each content: it is read as it is, and a rewind and a
    /// crash restore from it. So they do from a pack.
    #[test]
    fn units_of_an_earlier_version_and_of_a_pack_are_restored() {
        for packed in [false, true] {
            let scratch = Scratch::new(if packed { "packed" } else { "apart" });
            let square = "Shapes/Square.class.st";
            {
                let journal = Journal::open(&scratch.build(), &scratch.src())
                    .unwrap()
                    .journal;
                if !packed {
                    for rel in [square, "Shapes/package.st"] {
                        let bytes = fs::read(scratch.file(rel)).unwrap();
                        write_private(&journal.layout.stored(&hex(&sha256(&bytes))), &bytes)
                            .unwrap();
                    }
                }
                append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
                let stored: Vec<String> = fs::read_dir(journal.layout.store())
                    .unwrap()
                    .flatten()
                    .map(|entry| entry.file_name().into_string().unwrap())
                    .collect();
                assert_eq!(stored.len(), if packed { 1 } else { 2 }, "{stored:?}");
                image_writes(&journal, &scratch, square, "square v2\n");
            }
            // The process ended, and the next one goes back to unit 0.
            let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
            assert_eq!(
                fs::read_to_string(scratch.file(square)).unwrap(),
                "square v1\n",
                "{:?}",
                opened.notes
            );
        }
    }

    /// A unit is put back whole or not at all: where the store lacks one of two files between which a method
    /// moved, all files stay, and the start says so and why.
    #[test]
    fn a_unit_of_which_the_store_lacks_a_part_is_not_restored() {
        for hurt in [false, true] {
            let scratch = Scratch::new(if hurt { "lacks" } else { "has" });
            let other = "Shapes/Circle.class.st";
            let square = "Shapes/Square.class.st";
            fs::write(scratch.file(other), "circle v1\n").unwrap();
            let pack = {
                let journal = Journal::open(&scratch.build(), &scratch.src())
                    .unwrap()
                    .journal;
                append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
                image_writes(&journal, &scratch, other, "circle v2\n");
                image_writes(&journal, &scratch, square, "square v2\n");
                let mut names = fs::read_dir(journal.layout.store()).unwrap().flatten();
                names.next().unwrap().path()
            };
            if hurt {
                let text = fs::read_to_string(&pack).unwrap();
                fs::write(&pack, text.replace("circle v1", "circle v9")).unwrap();
            }
            let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
            let notes = opened.notes.join("\n");
            let read = |rel: &str| fs::read_to_string(scratch.file(rel)).unwrap();
            let version = if hurt { "v2" } else { "v1" };
            assert_eq!(read(other), format!("circle {version}\n"), "{notes}");
            assert_eq!(read(square), format!("square {version}\n"), "{notes}");
            assert_eq!(
                notes.contains("Nothing was put back, and all files stay as they are: Shapes/Circle.class.st (the store's copy "),
                hurt,
                "{notes}"
            );
            assert!(pack.is_file());
        }
    }

    /// A write that fails in the middle of it is taken back with all before it, and only if that fails too are the
    /// files in between, which the start says.
    #[test]
    fn a_unit_that_is_half_put_back_is_taken_back() {
        let (square, circle, made, gone) = (
            "Shapes/Square.class.st",
            "Shapes/Circle.class.st",
            "Made/Oval.class.st",
            "Gone/Line.class.st",
        );
        let all = [square, circle, made, gone];
        for (after, undo_fails) in [
            (0, false),
            (1, false),
            (2, false),
            (3, false),
            (2, true),
            (9, false),
        ] {
            let scratch = Scratch::new("half");
            let read = || all.map(|rel| fs::read_to_string(scratch.file(rel)).ok());
            fs::write(scratch.file(circle), "circle v1\n").unwrap();
            fs::create_dir(scratch.src().join("Gone")).unwrap();
            fs::write(scratch.file(gone), "line v1\n").unwrap();
            let unit = read();
            {
                let journal = Journal::open(&scratch.build(), &scratch.src())
                    .unwrap()
                    .journal;
                append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
                image_writes(&journal, &scratch, square, "square v2\n");
                image_writes(&journal, &scratch, circle, "circle v2\n");
                fs::create_dir(scratch.src().join("Made")).unwrap();
                image_writes(&journal, &scratch, made, "oval v2\n");
                image_writes(&journal, &scratch, gone, "line v2\n");
            }
            let before = read();
            FAILS_AFTER.set(Some(after));
            UNDO_FAILS.set(undo_fails);
            let notes = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .notes;
            FAILS_AFTER.set(None);
            UNDO_FAILS.set(false);
            let notes = notes.join("\n");
            if after == 9 {
                assert_eq!(read(), unit, "{notes}");
                assert!(!scratch.src().join("Made").exists());
            } else if undo_fails {
                assert!(notes.contains("Only a part was put back"), "{notes}");
                assert!(notes.contains("has its new content, and"), "{notes}");
            } else {
                assert_eq!(read(), before, "{after}: {notes}");
                assert!(
                    notes.contains("Nothing was put back, and all files stay as they are: "),
                    "{notes}"
                );
                assert!(notes.contains("a test ends it here"), "{notes}");
                // The next start can.
                Journal::open(&scratch.build(), &scratch.src()).unwrap();
                assert_eq!(read(), unit, "{after}");
            }
            if !undo_fails {
                let left: Vec<_> = (fs::read_dir(scratch.src()).unwrap().flatten())
                    .flat_map(|dir| fs::read_dir(dir.path()).unwrap().flatten())
                    .map(|file| file.file_name().into_string().unwrap())
                    .filter(|name| name.contains(".writing-") || name.contains(BEFORE))
                    .collect();
                assert!(left.is_empty(), "{left:?}");
            }
        }
    }

    /// One call goes over the files once for both of its questions, and what it answers is as if it had asked
    /// each by itself: a comparison takes the walk of its own call's poll, once, and no other.
    #[test]
    fn a_calls_poll_and_comparison_go_over_the_files_once() {
        let scratch = Scratch::new("once");
        let square = "Shapes/Square.class.st";
        let sources = crate::sources::Sources::take(&scratch.src(), None).unwrap();
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
        // As the host does it for `sourcesDiverged`.
        let poll = || {
            let writes = journal.writes();
            let (text, walk) = sources.diverged(None, false).unwrap();
            let number = walk.as_ref().unwrap().number;
            journal.leave(walk.unwrap(), writes);
            (text, number)
        };
        let walks = |block: &mut dyn FnMut()| {
            let before = walk::MADE.get();
            block();
            walk::MADE.get() - before
        };
        let matches = |number: u64| journal.compare(Some(number)).unwrap() == r#"{"matches":true}"#;
        let made = walks(&mut || {
            let (text, number) = poll();
            assert!(text.contains(&format!(r#""walk":{number}"#)), "{text}");
            assert!(matches(number));
        });
        assert_eq!(made, 1);
        // Taken once: the next comparison, and one without a number, go over the files themselves.
        let (_, number) = poll();
        assert!(matches(number));
        assert_eq!(walks(&mut || assert!(matches(number))), 1);
        assert_eq!(walks(&mut || assert!(journal.compare(None).is_ok())), 1);
        // Another poll came in between.
        let (_, number) = poll();
        poll();
        assert_eq!(walks(&mut || assert!(matches(number))), 1);
        // The image wrote a new file in between, which the walk can't have.
        let (_, number) = poll();
        image_writes(&journal, &scratch, "Shapes/Circle.class.st", "circle v1\n");
        assert_eq!(walks(&mut || assert!(matches(number))), 1);
        // What somebody changes right before a call is in both of its answers, and so is a file that goes.
        for (text, kind) in [(Some("square v9\n"), "changed"), (None, "removed")] {
            match text {
                Some(text) => fs::write(scratch.file(square), text).unwrap(),
                None => fs::remove_file(scratch.file(square)).unwrap(),
            }
            let made = walks(&mut || {
                let (text, number) = poll();
                assert!(text.contains(square), "{text}");
                let answer =
                    json::parse(journal.compare(Some(number)).unwrap().as_bytes()).unwrap();
                let named = answer.get(kind).and_then(Value::as_array).unwrap();
                assert!(named.iter().any(|path| path.as_str() == Some(square)));
            });
            assert_eq!(made, 1);
        }
    }

    /// A source file that is there and can't be read is not written over, not even where the unit is forced: what it
    /// holds could not be kept. The others stay with it.
    #[cfg(unix)]
    #[test]
    fn a_source_file_that_cannot_be_read_is_not_written_over() {
        use std::os::unix::fs::PermissionsExt;
        for force in [false, true] {
            let scratch = Scratch::new("hidden");
            let (square, circle) = ("Shapes/Square.class.st", "Shapes/Circle.class.st");
            let mode = |mode: u32| {
                let path = scratch.file(square);
                fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            };
            fs::write(scratch.file(circle), "circle v1\n").unwrap();
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            // Unforced it stays as one that somebody took away; forced it would be put back.
            image_writes(&journal, &scratch, square, "square v2\n");
            if force {
                image_writes(&journal, &scratch, circle, "circle v2\n");
            }
            let before = fs::read_to_string(scratch.file(circle)).unwrap();
            mode(0o000);
            if File::open(scratch.file(square)).is_ok() {
                return; // Nothing is closed to this user.
            }
            let told = journal.rewind(Some(0), force, Value::Null).unwrap();
            mode(0o644);
            let read = |rel: &str| fs::read_to_string(scratch.file(rel)).unwrap();
            assert_eq!(read(square), "square v2\n", "{told}");
            assert_eq!(read(circle), before, "{told}");
            assert!(told.contains(square), "{told}");
            if force {
                assert!(told.contains("Nothing was put back"), "{told}");
            }
        }
    }

    /// What a kept session names has to be known before anything is removed for not being named.
    #[test]
    fn nothing_is_removed_while_a_manifest_cannot_be_read() {
        let scratch = Scratch::new("unknown");
        let hash = hex(&sha256(b"square v1\n"));
        // A session from its start to its stop: whether the store still has the first one's content, and what
        // the start said. It has ended before the next begins, which can't move its open journal on Windows.
        let session = |text: &str| {
            fs::write(scratch.file("Shapes/Square.class.st"), text).unwrap();
            let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
            let journal = opened.journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            append(&journal, &line(2, 1, "stop", ""), true);
            (journal.store.get(&hash).is_ok(), opened.notes.join("\n"))
        };
        session("square v1\n");
        session("square v2\n");
        let manifest = Layout::under(&scratch.build())
            .previous()
            .join("1/units/0.json");
        let text = fs::read(&manifest).unwrap();
        // It moves on with its session, and has to be looked for there.
        let at = |k: u32| {
            let previous = Layout::under(&scratch.build()).previous();
            previous.join(k.to_string()).join("units/0.json")
        };
        fs::write(&manifest, "{\"files\":").unwrap();
        let (has_it, notes) = session("square v3\n");
        assert!(has_it, "{notes}");
        assert!(
            notes.contains(
                "it is not known what it names, so nothing of the change journal's store is removed"
            ),
            "{notes}"
        );
        // A directory in its place, as one that can't be read.
        fs::remove_dir_all(at(2).parent().unwrap()).unwrap();
        fs::write(at(2).parent().unwrap(), "no directory").unwrap();
        let (has_it, notes) = session("square v4\n");
        assert!(has_it, "{notes}");
        // Readable again, and named: it stays, and nothing is said. Named no more: it goes.
        fs::remove_file(at(3).parent().unwrap()).unwrap();
        fs::create_dir(at(3).parent().unwrap()).unwrap();
        fs::write(at(3), &text).unwrap();
        let (has_it, notes) = session("square v5\n");
        assert!(has_it, "{notes}");
        assert!(!notes.contains("could not be read"), "{notes}");
        let (has_it, _) = session("square v6\n");
        assert!(!has_it);
    }

    /// A start that is ended before its first unit, again and again, pushes no session out that has one.
    #[test]
    fn starts_without_a_unit_push_out_no_session() {
        let scratch = Scratch::new("no-unit");
        let open = || {
            Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal
        };
        {
            let journal = open();
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            append(&journal, &line(2, 1, "stop", ""), true);
        }
        let first = |k: u32| {
            let previous = Layout::under(&scratch.build()).previous();
            previous.join(k.to_string()).join("units/0.json").is_file()
        };
        let previous = |k: u32| {
            Layout::under(&scratch.build())
                .previous()
                .join(k.to_string())
        };
        let count = |dir: PathBuf| fs::read_dir(dir).unwrap().count();
        fs::write(scratch.file("Shapes/Square.class.st"), "square v2\n").unwrap();
        fs::write(scratch.file("Shapes/Circle.class.st"), "circle v1\n").unwrap();
        // Ended while the first unit's contents went into the store: nothing of those starts is left.
        for _ in 0..7 {
            let content = |text: &str| (hex(&sha256(text.as_bytes())), text.as_bytes().to_vec());
            let some = [content("square v2\n"), content("circle v1\n")];
            open().store.put(&some).unwrap();
        }
        let journal = open();
        assert_eq!(count(journal.layout.units()), 0);
        assert_eq!(count(journal.layout.store()), 1);
        assert!(first(1) && !previous(2).exists());
        drop(journal);
        // Ended between the unit's manifest and its line, which looks as a journal does that was cut to nothing. One
        // of them is kept, the last, and the session stays behind it.
        for _ in 0..7 {
            open().snapshot(0).unwrap();
        }
        let journal = open();
        assert!(first(1) && first(2) && !previous(3).exists());
        // What the session had is there still.
        let hash = hex(&sha256(b"square v1\n"));
        assert_eq!(journal.store.get(&hash).unwrap(), b"square v1\n");
    }

    /// A journal that was cut to nothing says of no unit, and units/ has them all the same: nothing is dropped.
    #[test]
    fn a_session_whose_journal_was_cut_is_kept() {
        for units in [1, 3] {
            let scratch = Scratch::new("cut");
            let open = || Journal::open(&scratch.build(), &scratch.src()).unwrap();
            {
                let journal = open().journal;
                for unit in 0..units {
                    let text = format!("square v{unit}\n");
                    image_writes(&journal, &scratch, "Shapes/Square.class.st", &text);
                    append(
                        &journal,
                        &snapshot_line(&journal, unit + 1, unit, "start"),
                        true,
                    );
                }
            }
            let layout = Layout::under(&scratch.build());
            fs::write(layout.journal(), "").unwrap();
            for _ in 0..3 {
                let opened = open();
                let kept = layout.previous().join("1").join("units");
                if units > 1 {
                    assert_eq!(fs::read_dir(&kept).unwrap().count(), units as usize);
                }
                let text = format!("square v{}\n", units - 1);
                let hash = hex(&sha256(text.as_bytes()));
                assert_eq!(opened.journal.store.get(&hash).unwrap(), text.as_bytes());
                let said = opened.notes.join("\n");
                if said.contains("names no unit") {
                    assert!(said.contains(&format!(" has {units}: ")), "{said}");
                }
                if units > 1 {
                    break;
                }
            }
        }
    }

    /// Who edits a file while a unit is put back keeps the edit: in the file where everything can still be taken back,
    /// else beside it under a name that the start says.
    #[test]
    fn an_edit_during_a_restore_is_not_lost() {
        let (square, circle) = ("Shapes/Square.class.st", "Shapes/Circle.class.st");
        for moment in [
            Moment::Before,
            Moment::Within,
            Moment::After,
            Moment::Undoing,
        ] {
            for edited in [circle, square] {
                let scratch = Scratch::new("edit");
                fs::write(scratch.file(circle), "circle v1\n").unwrap();
                {
                    let journal = Journal::open(&scratch.build(), &scratch.src())
                        .unwrap()
                        .journal;
                    append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
                    image_writes(&journal, &scratch, square, "square v2\n");
                    image_writes(&journal, &scratch, circle, "circle v2\n");
                }
                // An editor writes into the file that it has open, once.
                let is_done = std::cell::Cell::new(false);
                let name = edited.rsplit('/').next().unwrap().to_string();
                let edit: Meanwhile = Box::new(move |now, path| {
                    let is_it = path.file_name().unwrap().to_string_lossy().contains(&name);
                    if now == moment && is_it && !is_done.replace(true) {
                        fs::write(path, "by hand\n").unwrap();
                    }
                });
                MEANWHILE.set(Some(edit));
                if moment == Moment::Undoing {
                    // The second of the two files fails, and the first is taken back.
                    FAILS_AFTER.set(Some(1));
                }
                let notes = Journal::open(&scratch.build(), &scratch.src())
                    .unwrap()
                    .notes;
                MEANWHILE.set(None);
                FAILS_AFTER.set(None);
                let notes = notes.join("\n");
                let read = |rel: &str| fs::read_to_string(scratch.file(rel)).unwrap();
                let beside = format!("{edited}.edited-1");
                let other = if edited == square { circle } else { square };
                let other_version = |k: u32| {
                    format!(
                        "{} v{k}\n",
                        if other == square { "square" } else { "circle" }
                    )
                };
                match moment {
                    Moment::Before | Moment::Within => {
                        assert_eq!(read(edited), "by hand\n", "{notes}");
                        assert_eq!(read(other), other_version(2), "{notes}");
                        assert!(notes.contains("Nothing was put back"), "{notes}");
                        assert!(
                            notes.contains("somebody has changed it meanwhile"),
                            "{notes}"
                        );
                    }
                    Moment::After => {
                        assert_eq!(read(other), other_version(1), "{notes}");
                        assert_eq!(read(&beside), "by hand\n", "{notes}");
                        assert!(
                            notes.contains(&format!(
                                "Somebody has changed {edited} while it was put back"
                            )),
                            "{notes}"
                        );
                        assert!(notes.contains(".edited-1"), "{notes}");
                    }
                    // Circle was taken, by the order of the names; square never was, and an edit of it is its own.
                    Moment::Undoing => {
                        assert_eq!(read(edited), "by hand\n", "{moment:?} {edited} {notes}");
                        assert_eq!(read(other), other_version(2), "{notes}");
                        if edited == circle {
                            assert!(
                                notes.contains("somebody has changed it since, and it stays so"),
                                "{notes}"
                            );
                        }
                    }
                }
                let left = (fs::read_dir(scratch.src().join("Shapes"))
                    .unwrap()
                    .flatten())
                .map(|file| file.file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains(".writing-") || name.contains(BEFORE))
                .count();
                assert_eq!(left, 0, "{moment:?} {edited}");
            }
        }
    }

    /// A process that ends while it puts a unit back leaves second names. The next start clears those whose content is
    /// known, and keeps the one into which somebody had written meanwhile.
    #[test]
    fn a_second_name_with_an_edit_survives_the_process() {
        let square = "Shapes/Square.class.st";
        for (held, is_known) in [
            ("square v2\n", true),
            ("square v1\n", true),
            ("by hand\n", false),
        ] {
            let scratch = Scratch::new("second");
            {
                let journal = Journal::open(&scratch.build(), &scratch.src())
                    .unwrap()
                    .journal;
                append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
                image_writes(&journal, &scratch, square, "square v2\n");
            }
            let second = second_name(&scratch.file(square));
            fs::write(&second, held).unwrap();
            let notes = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .notes
                .join("\n");
            assert!(!second.exists(), "{notes}");
            let kept = scratch.file("Shapes/Square.class.st.edited-1");
            assert_eq!(kept.exists(), !is_known, "{notes}");
            assert_eq!(
                notes.contains("was being put back when the process ended"),
                !is_known,
                "{notes}"
            );
            if !is_known {
                assert_eq!(fs::read_to_string(&kept).unwrap(), held);
            }
        }
    }

    /// A file that can't be written over, as the system locks it or another program has it open, leaves no second
    /// name beside it, and all files as they are.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_locked_file_gets_no_second_name() {
        let scratch = Scratch::new("locked");
        let (square, circle) = ("Shapes/Square.class.st", "Shapes/Circle.class.st");
        fs::write(scratch.file(circle), "circle v1\n").unwrap();
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            image_writes(&journal, &scratch, square, "square v2\n");
            image_writes(&journal, &scratch, circle, "circle v2\n");
        }
        #[cfg(target_os = "macos")]
        let lock = |flag: &str| {
            let mut chflags = std::process::Command::new("/usr/bin/chflags");
            let status = chflags.arg(flag).arg(scratch.file(square)).status();
            assert!(status.unwrap().success());
        };
        #[cfg(target_os = "macos")]
        lock("uchg");
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            // Others may read and write it, and not rename or remove it.
            let mut options = File::options();
            options.read(true).share_mode(3);
            options.open(scratch.file(square)).unwrap()
        };
        let notes = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .notes;
        #[cfg(target_os = "macos")]
        lock("nouchg");
        #[cfg(windows)]
        drop(held);
        let notes = notes.join("\n");
        assert!(notes.contains("Nothing was put back"), "{notes}");
        let mut names: Vec<_> = (fs::read_dir(scratch.src().join("Shapes"))
            .unwrap()
            .flatten())
        .map(|file| file.file_name().into_string().unwrap())
        .collect();
        names.sort();
        assert_eq!(names, ["Circle.class.st", "Square.class.st", "package.st"]);
        for (rel, text) in [(square, "square v2\n"), (circle, "circle v2\n")] {
            assert_eq!(fs::read_to_string(scratch.file(rel)).unwrap(), text);
        }
    }

    #[test]
    fn a_take_over_ends_a_killed_writers_session_and_restores_no_file() {
        let scratch = Scratch::new("takeover");
        let square = "Shapes/Square.class.st";
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            // After unit 0, never closed: the writer's write, then its kill.
            let hash = image_writes(&journal, &scratch, square, "square v2\n");
            append(
                &journal,
                &line(
                    2,
                    1,
                    "codeChange",
                    r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"area ^ 4","category":"accessing"},"prior":"absent","sequence":1,"files":"follow""#,
                ),
                false,
            );
            append(
                &journal,
                &line(
                    2,
                    1,
                    "filesWritten",
                    &format!(r#""sequence":1,"files":[{{"path":"{square}","sha256":"{hash}"}}]"#),
                ),
                false,
            );
        }
        let opened = Journal::open_as(&scratch.build(), &scratch.src(), Start::TakeOver).unwrap();
        let rec = record(&opened.journal);
        assert_eq!(rec.get("state").and_then(Value::as_str), Some("new"));
        assert_eq!(rec.get("nextUnit"), Some(&Value::Int(0)));
        assert_eq!(rec.get("recovered"), Some(&Value::Null));
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v2\n"
        );
        assert!(
            opened.notes.iter().any(|n| n.contains("not recovered")),
            "{:?}",
            opened.notes
        );
        let before = fs::read_to_string(
            opened
                .journal
                .layout()
                .previous()
                .join("1")
                .join(JOURNAL_FILE),
        )
        .unwrap();
        assert!(before.contains("filesWritten"), "{before}");
        // A take-over after a clean stop begins a new session as any start does.
        drop(opened);
        let clean = Journal::open_as(&scratch.build(), &scratch.src(), Start::TakeOver).unwrap();
        assert_eq!(
            record(&clean.journal).get("state").and_then(Value::as_str),
            Some("new")
        );
    }

    /// Slice WS-MV10, the review's 2: a browser-only take-over keeps no journal but sets the killed
    /// writer's session aside, so that the next start begins a new session and restores nothing;
    /// a session that ended with its `stop`, or none, is left as it is.
    #[test]
    fn a_browser_only_take_over_sets_a_killed_writers_session_aside() {
        let scratch = Scratch::new("aside");
        let square = "Shapes/Square.class.st";
        assert!(!Journal::set_aside(&scratch.build()).unwrap(), "no journal");
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            image_writes(&journal, &scratch, square, "square v2\n");
        }
        assert!(Journal::set_aside(&scratch.build()).unwrap());
        let layout = Layout::under(&scratch.build());
        assert!(!layout.journal().exists());
        assert!(layout.previous().join("1").join(JOURNAL_FILE).is_file());
        let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        assert_eq!(
            record(&opened.journal).get("state").and_then(Value::as_str),
            Some("new")
        );
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v2\n",
            "nothing restored"
        );
        drop(opened);
        assert!(
            !Journal::set_aside(&scratch.build()).unwrap(),
            "a session with no closed unit is left"
        );
    }

    #[test]
    fn a_rewind_restores_a_unit_and_a_forced_one_overwrites_a_hand_edit() {
        let scratch = Scratch::new("rewind");
        let square = "Shapes/Square.class.st";
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
        let hash = image_writes(&journal, &scratch, square, "square v2\n");
        append(
            &journal,
            &line(
                2,
                1,
                "codeChange",
                r#""change":{"kind":"methodSave","className":"Square","side":"instance","source":"area ^ 4","category":"accessing"},"prior":"absent","sequence":1,"files":"follow""#,
            ),
            false,
        );
        append(
            &journal,
            &line(
                2,
                1,
                "filesWritten",
                &format!(r#""sequence":1,"files":[{{"path":"{square}","sha256":"{hash}"}}]"#),
            ),
            false,
        );
        append(&journal, &snapshot_line(&journal, 3, 1, "checkpoint"), true);
        // Rewind to unit 0: the image's write of unit 1 is taken back, and offered.
        let pending = Value::object([("id", Value::Int(41))]);
        journal.rewind(Some(0), false, pending.clone()).unwrap();
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v1\n"
        );
        let rec = record(&journal);
        assert_eq!(rec.get("pending"), Some(&pending));
        assert_eq!(rec.get("nextUnit"), Some(&Value::Int(2)));
        let recovered = rec.get("recovered").unwrap();
        assert_eq!(
            recovered.get("reason").and_then(Value::as_str),
            Some("rewind")
        );
        assert_eq!(
            recovered
                .get("offered")
                .and_then(Value::as_array)
                .map(<[Value]>::len),
            Some(1)
        );
        // The rewound session goes on: its recovery and start unit; then back to unit 1.
        let report = json::render(recovered);
        append(
            &journal,
            &line(
                4,
                2,
                "recovered",
                &format!(r#""to":0,"reason":"rewind","report":{report}"#),
            ),
            false,
        );
        append(&journal, &snapshot_line(&journal, 5, 2, "recovered"), true);
        journal.rewind(Some(1), false, Value::Null).unwrap();
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v2\n"
        );
        // A hand edit is kept by a rewind, overwritten by a forced one — and kept in the store.
        fs::write(scratch.file(square), "by hand\n").unwrap();
        journal.rewind(Some(0), false, Value::Null).unwrap();
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "by hand\n"
        );
        journal.rewind(Some(0), true, Value::Null).unwrap();
        assert_eq!(
            fs::read_to_string(scratch.file(square)).unwrap(),
            "square v1\n"
        );
        let by_hand = hex(&sha256(b"by hand\n"));
        assert!(journal.layout().stored(&by_hand).is_file());
        // The review's m2: the report names the copy it replaced, and a rotation keeps it while
        // the session that recorded the recovery is kept.
        let forced = record(&journal);
        let restored = forced
            .get("recovered")
            .and_then(|r| r.get("files"))
            .and_then(|f| f.get("restored"))
            .and_then(Value::as_array)
            .unwrap()
            .to_vec();
        assert_eq!(
            restored[0].get("replaced").and_then(Value::as_str),
            Some(by_hand.as_str())
        );
        assert!(journal.rewind(Some(9), false, Value::Null).is_err());
        let report = json::render(forced.get("recovered").unwrap());
        append(
            &journal,
            &line(
                6,
                3,
                "recovered",
                &format!(r#""to":0,"reason":"rewind","report":{report}"#),
            ),
            false,
        );
        append(&journal, &line(7, 3, "stop", ""), true);
        drop(journal);
        let reopened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        assert!(Layout::under(&scratch.build()).stored(&by_hand).is_file());
        drop(reopened);
    }

    #[test]
    fn a_directory_of_any_name_is_listed_and_its_manifest_reads() {
        // The review's m1: what a snapshot lists, a manifest takes.
        let scratch = Scratch::new("odd");
        fs::create_dir_all(scratch.src().join("My.Pkg")).unwrap();
        fs::write(
            scratch.src().join("My.Pkg/package.st"),
            "Package { #name : 'My.Pkg' }\n",
        )
        .unwrap();
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        journal.snapshot(0).unwrap();
        let bytes = fs::read(journal.layout().unit(0)).unwrap();
        let manifest = Manifest::parse(&bytes, 0).unwrap();
        assert!(manifest.files.contains_key("My.Pkg/package.st"));
        fs::write(scratch.src().join("My.Pkg/package.st"), "changed\n").unwrap();
        journal.snapshot(1).unwrap();
        fs::write(
            scratch.src().join("My.Pkg/package.st"),
            "Package { #name : 'My.Pkg' }\n",
        )
        .unwrap();
        let answer = json::parse(journal.compare(None).unwrap().as_bytes()).unwrap();
        assert_eq!(answer.get("unit"), Some(&Value::Int(0)));
    }

    /// Slice WS-MV7, its review's m1: a new session carries the latest writers of the session
    /// before into its journal's first line (`writers`), so that the record outlives sessions that
    /// change nothing — two of them here, and a tab's save before them is still the browser's
    /// (and a session's still its own, its client kept); the reader takes the line.
    #[test]
    fn the_latest_writers_outlive_sessions_that_change_nothing() {
        let scratch = Scratch::new("writers");
        let key = "method Square instance area";
        let mine = "method Square instance side";
        let client = "8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10";
        let save = |seq: u64, selector: &str, writer: &str| {
            line(
                seq,
                1,
                "codeChange",
                &format!(
                    r#""change":{{"kind":"methodSave","className":"Square","side":"instance","source":"{selector} ^ 1","category":"accessing"}},"prior":"absent","sequence":{seq},"files":[],{writer}"#
                ),
            )
        };
        {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            append(
                &journal,
                &save(2, "area", r#""writer":"browser session 3""#),
                true,
            );
            append(
                &journal,
                &save(
                    3,
                    "side",
                    &format!(r#""writer":"workspace {H}","client":"{client}""#),
                ),
                true,
            );
            append(&journal, &line(4, 1, "stop", ""), true);
        }
        for _ in 0..2 {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            let next = record(&journal)
                .get("nextSeq")
                .and_then(Value::as_int)
                .unwrap();
            assert_eq!(next, 2, "the writers line is seq 1");
            let next = next as u64;
            append(&journal, &snapshot_line(&journal, next, 0, "start"), true);
            append(&journal, &line(next + 1, 1, "stop", ""), true);
            let reading = read::read(&fs::read(journal.layout().journal()).unwrap());
            assert!(reading.stopped.is_none(), "{:?}", reading.stopped);
            assert_eq!(
                reading.lines.first().map(|l| l.kind),
                Some(read::Kind::Writers)
            );
        }
        let journal = Journal::open(&scratch.build(), &scratch.src())
            .unwrap()
            .journal;
        let writers = record(&journal);
        let writers = writers.get("writers").and_then(Value::as_array).unwrap();
        let of = |key: &str| {
            writers
                .iter()
                .find(|each| each.get("key").and_then(Value::as_str) == Some(key))
                .cloned()
                .unwrap_or_else(|| panic!("no writer of {key}: {writers:?}"))
        };
        assert_eq!(
            of(key).get("writer").and_then(Value::as_str),
            Some("browser session 3")
        );
        assert_eq!(of(mine).get("client").and_then(Value::as_str), Some(client));
    }

    #[test]
    fn a_clean_stop_begins_a_new_session_and_five_are_kept() {
        let scratch = Scratch::new("sessions");
        for round in 0..7 {
            let journal = Journal::open(&scratch.build(), &scratch.src())
                .unwrap()
                .journal;
            assert_eq!(
                record(&journal).get("state").and_then(Value::as_str),
                Some("new")
            );
            append(&journal, &snapshot_line(&journal, 1, 0, "start"), true);
            fs::write(
                scratch.file("Shapes/Square.class.st"),
                format!("square {round}\n"),
            )
            .unwrap();
            append(&journal, &line(2, 1, "stop", ""), true);
        }
        let previous = Layout::under(&scratch.build()).previous();
        let kept: BTreeSet<String> = fs::read_dir(&previous)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(kept, BTreeSet::from(["1", "2", "3", "4"].map(String::from)));
        // The store keeps what the kept manifests name: package.st and the five squares of the
        // kept sessions (each session snapshotted the square the round before it wrote).
        let stored = fs::read_dir(Layout::under(&scratch.build()).store())
            .unwrap()
            .count();
        assert_eq!(stored, 1 + SESSIONS_KEPT);
        // A journal that does not read from its first line begins a new session, kept as the
        // previous one.
        let path = Layout::under(&scratch.build()).journal();
        fs::write(&path, b"garbage\n").unwrap();
        let opened = Journal::open(&scratch.build(), &scratch.src()).unwrap();
        assert!(
            opened.notes.iter().any(|n| n.contains("could not be read")),
            "{:?}",
            opened.notes
        );
        assert_eq!(
            fs::read(previous.join("1").join(JOURNAL_FILE)).unwrap(),
            b"garbage\n"
        );
        let _ = H;
    }
}
