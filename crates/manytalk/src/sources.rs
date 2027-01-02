//! The sources root's bases, the checked write, the poll's host half and the read-only floor
//! (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a); slice WS-MV5).
//!
//! # The base and the checked write (K.7)
//!
//! Wherever a command grants the image a sources root (`--project`, `--sources-dir`), the host
//! keeps, for every Tonel file of it, its **base**: the bytes the image last took in or wrote
//! there — every file as it was when the grant was made, right before the image was built from
//! the files; afterwards each write of the image's and each file the image took in from disk
//! ([`Sources::rebase`], `adopt_changes` and the browser's **Load from disk…**). Every `fileWrite`
//! into the root is the host's own here ([`Sources::write_checked`]; `crate::host` sends it no
//! further): the file compared with its base, the new bytes written to a temporary file beside it
//! and synced, the file compared **again right before the rename**, the replaced file kept open,
//! and after the rename its bytes read through that handle once more. A file that changed since —
//! a hand edit, a checkout, Claude Code's own `Edit`, another process — is refused with a
//! conflict, never overwritten; one changed in place during the rename itself is put back and the
//! write refused. What remains: a file another process replaces by its own rename in the moment
//! between the last compare — a read of the file — and this rename is overwritten (std has no
//! rename that refuses a changed target).
//!
//! # The poll's host half (K.8)
//!
//! `sourcesDiverged` ([`Sources::diverged`]) answers the files whose bytes differ from their
//! bases: a listing of the root and of each package directory, a stamp per file — its size, its
//! modification time and, on POSIX, its inode and its change time, which `cp -p`, `rsync -t` and
//! `touch -r` cannot set back —, a file whose stamp differs read and hashed. On Windows std gives
//! the size and the modification time alone: a file rewritten to the same size with its time set
//! back is not seen there until its next change. A stamp stands for its base's bytes only when it
//! was read [`SETTLED_AFTER`] or more after the file's last write ([`settled_at`]; slice WS-W2):
//! a write within one tick of the file system's clock of the base's own shares its stamp on
//! Windows, so a base read sooner is read and hashed at every poll until one finds the same bytes
//! late enough. Asked without texts it answers each differing
//! file's hash and its base's; asked with them, at most [`POLL_TEXT_FILES`] files and
//! [`POLL_TEXT_LIMIT`] bytes of texts a poll — the first file whole, whatever its size up to the
//! read limit —, the rest `deferred` to a later poll, so that a poll's work is bounded: the image
//! asks for texts only for files it has not compared at those hashes (`SourcesWriter`). Std alone:
//! no file watcher (FSEvents, inotify, `ReadDirectoryChangesW` would be foreign functions for
//! ADR-007's list). The bases hold the root's bytes in memory. On a file system that ignores case
//! (macOS's and Windows' defaults, probed at the grant) a path is the base's whatever its case, so
//! that a case-only rename is no new file.
//!
//! # The floor (K6 (b))
//!
//! A process that found the project's lock held by another (`crate::mcp::ProjectLock`, a marker
//! that refuses no start) serves read-only: every write into the root is refused with the words of
//! the process that writes — the image's own refusals come before any effect; this one is the
//! host's, the last line.
//!
//! Since slice WS-MV10 (K.7's take-over) the floor changes while the process runs
//! ([`crate::takeover`]): when the writer ends and this process takes the lock over, the floor
//! opens ([`Sources::take_over`]) — under a change journal, which the take-over opens first, the
//! floor keeps naming the writer before and the poll's answer says `takingOver` until the image
//! has read the journal's start record ([`Sources::journal_started`]): every write, the image's
//! and the host's, is refused until then (the review of slice WS-MV10) —; when another reader
//! took it first, the floor names the new writer ([`Sources::set_writer`]). The poll's answer
//! says `setAside` once a take-over set aside the session the writer before left without its
//! `stop`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use mt_boot::sha256::{hex, sha256};

use crate::journal::json::{self, Value};
use crate::journal::{MAX_FILE, is_listed_path, read_limited};

pub(crate) mod walk;

/// How many bytes of texts — bases and files on disk — one poll hands to the image, beyond its
/// first file; a differing file past it is answered `deferred`, its texts left to a later poll.
pub const POLL_TEXT_LIMIT: usize = 2 << 20;

/// How many files' texts one poll hands to the image at most; the others are `deferred`.
pub const POLL_TEXT_FILES: usize = 16;

/// The word a hash of a file that is not there takes, in the image's requests.
pub const ABSENT: &str = "absent";

/// The serial of this process's temporary files (`.<name>.writing-<pid>-<n>`, as `mt_net`'s).
static WRITE_SERIAL: AtomicU64 = AtomicU64::new(0);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a file's metadata says of it without reading it: equal stamps are taken for equal bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
    /// The inode and the change time on POSIX (`(0, 0, 0)` elsewhere): a rename replaces the
    /// inode, a write moves the change time, and neither can be set back.
    identity: (u64, i64, i64),
}

impl Stamp {
    fn of(meta: &fs::Metadata) -> Stamp {
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (meta.ino(), meta.ctime(), meta.ctime_nsec())
        };
        #[cfg(not(unix))]
        let identity = (0, 0, 0);
        Stamp {
            size: meta.len(),
            modified: meta.modified().ok(),
            identity,
        }
    }

    /// Whether this stamp may stand for its bytes: a file system that tells no time cannot.
    fn trusted(&self) -> bool {
        self.modified.is_some()
    }
}

/// How long a file must have been left alone, when its stamp is read, before an equal stamp later
/// is taken for equal bytes (slice WS-MC4; since slice WS-W2 measured against that read, WS-MC4's
/// m2): Windows gives a stamp no identity, and NTFS takes its time from a clock that ticks every
/// few milliseconds — FAT's every two seconds —, so two writes of the same size within one tick
/// share a stamp there. Git's "racily clean" rule, its index's time the base's own.
pub(crate) const SETTLED_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether a stamp whose modification time is `modified`, read at `checked` — the moment before
/// its metadata was read, and its bytes after it —, may stand for those bytes from now on: the
/// file had been left alone [`SETTLED_AFTER`] by then, so that any later write, even of the same
/// size, gives it a later time. A stamp read within that time of its file's last write is no
/// proof: the file is read and hashed at every look until a look that finds the same bytes reads
/// its stamp late enough (slice WS-W2, WS-MC4's m2: measured against now, a same-size rewrite
/// within one tick of the base's own write was missed for good once two seconds had passed
/// without a look).
pub(crate) fn settled_at(modified: Option<SystemTime>, checked: SystemTime) -> bool {
    modified
        .and_then(|time| checked.duration_since(time).ok())
        .is_some_and(|age| age >= SETTLED_AFTER)
}

/// A file as the image last took it in or wrote it.
#[derive(Clone, Debug)]
struct Base {
    hash: String,
    bytes: Arc<Vec<u8>>,
    stamp: Stamp,
    /// When `stamp` was read (the moment before its metadata was): whether it may stand for
    /// `bytes` is [`settled_at`] that time.
    checked: SystemTime,
}

/// Who writes the project, as this process's host has it (K6 (b); slices WS-MV5 and WS-MV10).
#[derive(Clone, Debug, Default)]
struct FloorState {
    /// The process that writes the project, in words, while this one serves it read-only — and
    /// while a take-over's journal waits for the image (`taking_over`), the writer before.
    read_only: Option<String>,
    /// This process took writing over and opened the project's change journal, which the image
    /// has not started yet (slice WS-MV10): every write is refused until it has.
    taking_over: bool,
    /// Where the take-over set aside the session the writer before left without its `stop`
    /// (slice WS-MV10, the review's 3), for the notices; `None` when it set aside none.
    set_aside: Option<String>,
}

/// The bases by their paths, and the paths by what they are whatever the case of their letters.
///
/// Where a file system ignores case, a path that no base has is asked for so, and nearly every save asks for
/// hundreds: a class's file and its extension's in each package's directory. Looking through all bases for
/// each took 30 ms of a save with 20,000 files.
#[derive(Debug, Default)]
struct Bases {
    paths: BTreeMap<String, Base>,
    folded: BTreeMap<String, String>,
}

impl Bases {
    fn insert(&mut self, path: String, base: Base) {
        self.folded.insert(path.to_ascii_lowercase(), path.clone());
        self.paths.insert(path, base);
    }

    fn remove(&mut self, path: &str) {
        self.folded.remove(&path.to_ascii_lowercase());
        self.paths.remove(path);
    }

    /// The path that is `path`, or that differs from it in case alone.
    fn whatever_case(&self, path: &str) -> Option<&String> {
        self.folded.get(&path.to_ascii_lowercase())
    }
}

impl std::ops::Deref for Bases {
    type Target = BTreeMap<String, Base>;

    fn deref(&self) -> &Self::Target {
        &self.paths
    }
}

#[derive(Default)]
struct State {
    bases: Bases,
    /// The writes in progress: a path and the hash of the bytes being written there.
    writing: BTreeMap<String, String>,
}

/// A granted sources root's bases (the module documentation), shared by the hosts of every worker
/// ([`crate::host::HostSettings::sources`]).
pub struct Sources {
    root: PathBuf,
    floor: Mutex<FloorState>,
    case_insensitive: bool,
    state: Mutex<State>,
    /// The class and extension files that lay at the start in directories without a `package.st`.
    unread: Vec<String>,
}

impl std::fmt::Debug for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sources")
            .field("root", &self.root)
            .field("floor", &*lock(&self.floor))
            .finish_non_exhaustive()
    }
}

/// A file's state now: its bytes, hash and stamp, or none when it is not there, and when the
/// stamp was read.
struct Now {
    bytes: Option<Vec<u8>>,
    hash: Option<String>,
    stamp: Option<Stamp>,
    checked: SystemTime,
}

/// Whether the file system of `root` ignores case: the root under its name with every ASCII
/// letter's case flipped is the same directory. A name without a letter falls back to the
/// platform's default (macOS and Windows ignore case).
fn ignores_case(root: &Path) -> bool {
    let Some(name) = root.file_name().and_then(|name| name.to_str()) else {
        return cfg!(any(target_os = "macos", windows));
    };
    let flipped: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    if flipped == name {
        return cfg!(any(target_os = "macos", windows));
    }
    let (Ok(own), Ok(other)) = (
        fs::metadata(root),
        fs::metadata(root.with_file_name(&flipped)),
    ) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        own.dev() == other.dev() && own.ino() == other.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = (own, other);
        true
    }
}

/// A test knob of the debug builds (`serve`'s and `mcp`'s own tests): with `MANYTALK_TEST_STOP_AT_WRITE=n` the process ends at once at
/// the n-th point that a write of a source file passes, three for each: before the temporary file, before its rename
/// and after it. What is on disk then is what a crash leaves there. It says so, so that a value inherited from
/// the environment is never silent.
fn stop_at_write(point: &str, file: &str) {
    if !cfg!(debug_assertions) {
        return;
    }
    static PASSED: AtomicU64 = AtomicU64::new(0);
    let Some(at) = std::env::var("MANYTALK_TEST_STOP_AT_WRITE")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
    else {
        return;
    };
    if PASSED.fetch_add(1, Ordering::Relaxed) + 1 == at {
        // Straight to the stream: under `mcp` another thread writes what `errln!` is given, and the exit
        // does not wait for it.
        let _ = writeln!(
            std::io::stderr(),
            "MANYTALK_TEST_STOP_AT_WRITE={at}: the process ends {point} {file} (a test knob)"
        );
        std::process::exit(86);
    }
}

/// Why nothing may be written where the directory `dir` holds the package `name`, and what to do.
fn misnamed(dir: &Path, name: &str) -> String {
    let folder = dir.file_name().unwrap_or_default().to_string_lossy();
    let right = dir.with_file_name(name);
    // On a file system that ignores case the directory itself is found under the package's name.
    let other = right.is_dir() && !right.join("package.st").is_file();
    let what_to_do = if other {
        format!(
            "The folder {name} is there already, without a package.st: it has what was saved there and was missing after the next start. Take that over into the files of {folder}, remove the folder {name}, then rename {folder} to {name}, and start again"
        )
    } else {
        format!("Rename the folder {folder} to {name}, and start again")
    };
    format!(
        "{}/package.st names the package {name}, and what is saved in the browser or by Claude goes into the folder of that name, {}, where no build would find a package.st. {what_to_do}",
        dir.display(),
        right.display(),
    )
}

impl Sources {
    /// The bases of the root at `root` — every Tonel file read now (the grant, before the image's
    /// build) —, read-only when `read_only` names the process that writes the project.
    ///
    /// A writer doesn't start where a package's directory has another name than the package: the image
    /// writes `<package>/<class>.class.st`, which would lie in a directory without a `package.st`, and the
    /// next build would pass over it. A name that the image can't write (`is_package_name`), `Läden` or
    /// `Shop X`, is no reason: nothing of such a package is written, and each save says so. So a name that
    /// a file system spells in another way, with its marks apart from their letters, is none either.
    ///
    /// The files of a directory without a `package.st` get no base: no build reads them, so the image has nothing
    /// of them. Once the directory has one, they are new on disk, and are taken in like all that is.
    pub fn take(root: &Path, read_only: Option<String>) -> Result<Sources, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("cannot use the sources root: {error}"))?;
        if read_only.is_none()
            && let Some((dir, name)) =
                mt_syntax::tonel::misnamed_package_dir(&root, mt_net::sources::is_package_name)
                    .map_err(|error| error.to_string())?
        {
            return Err(misnamed(&dir, &name));
        }
        let mut bases = Bases::default();
        let walk = walk::walk(&root)?;
        let checked = walk.started;
        let unread = walk.unread();
        let packages = walk.packages();
        for file in &walk.files {
            if !packages.contains(walk::directory(&file.rel)) {
                continue;
            }
            let path = path_under(&root, &file.rel);
            let bytes = read_limited(&path).map_err(|reason| format!("{}: {reason}", file.rel))?;
            bases.insert(
                file.rel.clone(),
                Base {
                    hash: hex(&sha256(&bytes)),
                    bytes: Arc::new(bytes),
                    stamp: file.stamp.clone(),
                    checked,
                },
            );
        }
        Ok(Sources {
            unread,
            case_insensitive: ignores_case(&root),
            root,
            floor: Mutex::new(FloorState {
                read_only,
                ..FloorState::default()
            }),
            state: Mutex::new(State {
                bases,
                ..State::default()
            }),
        })
    }

    /// `path`, a file under the root, relative to it with `/` between its parts.
    fn rel_of(&self, path: &Path) -> Option<String> {
        let rel = path.strip_prefix(&self.root).ok()?;
        Some(
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/"),
        )
    }

    /// The name a path goes by among the bases: itself, or on a file system that ignores case the
    /// base's that differs from it in case alone (the review of slice WS-MV5, n1).
    fn key(&self, state: &State, rel: &str) -> String {
        if !self.case_insensitive || state.bases.contains_key(rel) {
            return rel.to_string();
        }
        (state.bases.whatever_case(rel)).map_or_else(|| rel.to_string(), String::clone)
    }

    /// The file `rel` as it is now.
    fn now(&self, rel: &str) -> Result<Now, String> {
        let path = path_under(&self.root, rel);
        let checked = SystemTime::now();
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                let bytes = read_limited(&path)?;
                let stamp = Stamp::of(&meta);
                // The stamp read again after the bytes (the review of slice WS-W2, n2): one that
                // moved meanwhile stands for no bytes read, so whatever it renews stays distrusted
                // (`checked` before every time a file can have) until a look reads it unmoved.
                let after = fs::symlink_metadata(&path).map(|meta| Stamp::of(&meta));
                let (stamp, checked) = match after {
                    Ok(after) if after == stamp => (stamp, checked),
                    Ok(after) => (after, SystemTime::UNIX_EPOCH),
                    Err(_) => (stamp, SystemTime::UNIX_EPOCH),
                };
                Ok(Now {
                    hash: Some(hex(&sha256(&bytes))),
                    bytes: Some(bytes),
                    stamp: Some(stamp),
                    checked,
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Now {
                bytes: None,
                hash: None,
                stamp: None,
                checked,
            }),
            Err(error) => Err(format!("cannot read: {error}")),
        }
    }

    /// The refusal of a write of `key`, whose bytes now hash to `now`, unless they are its base's.
    fn conflict(&self, key: &str, now: Option<&String>) -> Result<(), String> {
        let state = lock(&self.state);
        let base = state.bases.get(key).map(|base| &base.hash);
        if now == base {
            return Ok(());
        }
        let what = match (base, now) {
            (None, _) => "appeared on disk, which the image never read",
            (Some(_), None) => "was removed on disk",
            (Some(_), Some(_)) => "changed on disk",
        };
        Err(format!(
            // ADR-035 K.7.
            "conflict: {key} {what} since the image read or wrote it (a hand edit, a checkout, another process); not overwritten — take the file's version in first (Load from disk… in the browser, adopt_changes over MCP)"
        ))
    }

    /// A `fileWrite` of `bytes` to `path`, a Tonel file under the root (the module
    /// documentation): refused in a read-only process; refused with a conflict when the file
    /// differs from its base, compared before the write and again right before the rename; put
    /// back and refused when it changed in place during the rename; else written — a temporary
    /// file beside it, synced and renamed over it — and its bytes the file's base. Answers the
    /// count written.
    pub fn write_checked(&self, path: &Path, bytes: &[u8]) -> Result<usize, String> {
        if let Some(writer) = self.read_only() {
            return Err(format!(
                // ADR-035 K.7.
                "readOnly: this process reads the project only — {writer} — and writes no file"
            ));
        }
        let rel = self
            .rel_of(path)
            .ok_or_else(|| "the file is outside the sources root".to_string())?;
        let key = self.key(&lock(&self.state), &rel);
        let now = self.now(&key).map_err(|reason| {
            format!("conflict: {key} cannot be compared with its base ({reason}); not written")
        })?;
        self.conflict(&key, now.hash.as_ref())?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(format!(
                "the contents are larger than the {MAX_FILE}-byte limit of fileWrite"
            ));
        }
        let target = path_under(&self.root, &key);
        let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
            return Err("fileWrite needs the path of a file".to_string());
        };
        if name != "package.st" && !parent.join("package.st").is_file() {
            return Err(format!(
                "the folder {} has no package.st, so that no build would read the file; not written",
                parent.display()
            ));
        }
        if !parent.is_dir() {
            match fs::create_dir(parent) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        let hash = hex(&sha256(bytes));
        lock(&self.state).writing.insert(key.clone(), hash.clone());
        stop_at_write("before it writes", &key);
        let written = self.write_and_rename(&key, &target, parent, name, bytes);
        stop_at_write("once it has written", &key);
        let mut state = lock(&self.state);
        state.writing.remove(&key);
        let (stamp, checked) = written?;
        state.bases.insert(
            key,
            Base {
                hash,
                bytes: Arc::new(bytes.to_vec()),
                stamp,
                checked,
            },
        );
        Ok(bytes.len())
    }

    /// The write itself (write_checked): the temporary written and synced, the target compared
    /// again with its base and kept open, the rename, the replaced bytes read again through the
    /// kept handle — put back over the file when they changed meanwhile. Answers the new file's
    /// stamp, read through the temporary's own handle, and when it was read: right after the
    /// write, so that the base is hashed at every look until a later one renews it (slice WS-W2).
    fn write_and_rename(
        &self,
        key: &str,
        target: &Path,
        parent: &Path,
        name: &std::ffi::OsStr,
        bytes: &[u8],
    ) -> Result<(Stamp, SystemTime), String> {
        let temporary = temporary_beside(parent, name);
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        let removed = |error: String| {
            let _ = fs::remove_file(&temporary);
            error
        };
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|error| removed(error.to_string()))?;
        // Again, right before the rename (the review of slice WS-MV5, m1): what a hand edit made
        // during the write and the sync is seen here, and the replaced file is kept open.
        let mut replaced = match File::open(target) {
            Ok(old) => Some(old),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(removed(error.to_string())),
        };
        let before = match &mut replaced {
            Some(old) => {
                let mut seen = Vec::new();
                old.read_to_end(&mut seen)
                    .map_err(|error| removed(error.to_string()))?;
                Some(seen)
            }
            None => None,
        };
        self.conflict(key, before.as_ref().map(|seen| hex(&sha256(seen))).as_ref())
            .map_err(removed)?;
        stop_at_write("with the new text beside", key);
        fs::rename(&temporary, target).map_err(|error| removed(error.to_string()))?;
        let checked = SystemTime::now();
        let stamp = file
            .metadata()
            .map(|meta| Stamp::of(&meta))
            .map_err(|error| error.to_string())?;
        // The replaced bytes once more: a change made in place between the compare and the rename
        // is put back, and the write refused.
        if let (Some(mut old), Some(before)) = (replaced, before) {
            let mut after = Vec::new();
            let read = old
                .seek(SeekFrom::Start(0))
                .and_then(|_| old.read_to_end(&mut after));
            if read.is_ok() && after != before {
                let back = temporary_beside(parent, name);
                let restored = File::options()
                    .write(true)
                    .create_new(true)
                    .open(&back)
                    .and_then(|mut file| file.write_all(&after).and_then(|()| file.sync_all()))
                    .and_then(|()| fs::rename(&back, target));
                if restored.is_err() {
                    let _ = fs::remove_file(&back);
                }
                return Err(format!(
                    // ADR-035 K.7.
                    "conflict: {key} changed on disk while it was being written; its version is put back and the image's not written"
                ));
            }
        }
        Ok((stamp, checked))
    }

    /// Whether a build reads the directory of the file `rel`, or would if the file were there.
    fn is_read(&self, rel: &str) -> bool {
        let directory = self.root.join(walk::directory(rel));
        directory.join("package.st").is_file()
    }

    /// A sentence for each directory that had class or extension files and no `package.st` at the start, ten of them
    /// at most: what was saved there is in no image, and nothing else says so.
    pub fn words_of_unread(&self) -> Vec<String> {
        const DIRECTORIES: usize = 10;
        const FILES: usize = 5;
        let mut directories: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for rel in &self.unread {
            if let Some((directory, file)) = rel.split_once('/') {
                directories.entry(directory).or_default().push(file);
            }
        }
        let more = directories.len().saturating_sub(DIRECTORIES);
        let mut words: Vec<String> = (directories.iter().take(DIRECTORIES))
            .map(|(directory, files)| {
                let mut named = files[..files.len().min(FILES)].join(", ");
                if files.len() > FILES {
                    named.push_str(&format!(" and {} more", files.len() - FILES));
                }
                let take_in = if mt_net::sources::is_package_name(directory) {
                    format!("define the package {directory}, in the browser or with define_package, and take its files in, with Load from disk or adopt_changes")
                } else {
                    "write its package.st, and start again".to_string()
                };
                format!(
                    "the folder {} has no package.st, so that no build reads it: {named}. If you want what is in it, {take_in}. If not, delete the folder",
                    self.root.join(directory).display()
                )
            })
            .collect();
        if more > 0 {
            words.push(format!("and {more} more folders without a package.st"));
        }
        words
    }

    /// The files called one of `names` in those directories of the root that a build reads, but that are links or
    /// have a name that no tool writes, `Café`: the image reads and writes none of them, and has to know all the
    /// same what is in them. Read from the disk, after one listing of the root.
    fn foreign(&self, names: &[&str]) -> Vec<Value> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let directory = entry.file_name().to_string_lossy().into_owned();
            let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            if !is_link && mt_net::sources::is_package_name(&directory)
                || !entry.path().join("package.st").is_file()
            {
                continue;
            }
            for name in names {
                let Ok(bytes) = read_limited(&entry.path().join(name)) else {
                    continue;
                };
                if let Ok(text) = String::from_utf8(bytes) {
                    files.push(Value::object([
                        ("path", Value::str(format!("{directory}/{name}"))),
                        ("text", Value::str(text)),
                    ]));
                }
            }
        }
        files
    }

    /// `sourcesDiverged` (K.8): the files that differ from their bases — every file of the root
    /// and every base whose file is gone, or the files `paths` names — as JSON: `readOnly` (the
    /// writing process, or null), `files` and `more`. Each file is `{ path, hash, baseHash }` —
    /// the SHA-256 of its bytes now and of its base, null for no file —; with `texts`, also
    /// `base` and `disk`, the two texts (null for no file), for at most [`POLL_TEXT_FILES`] files
    /// and [`POLL_TEXT_LIMIT`] bytes beyond the first file — the others `deferred` true, counted
    /// in `more` —, and `unread` true for a file that is no UTF-8 text or cannot be read. A write
    /// in progress whose bytes the file holds already is no difference. A poll of every file also answers
    /// `walk`, its walk's number, and gives the walk, for the comparison of the same call ([`walk`]).
    ///
    /// A path of `paths` whose directory is `*` asks another question, which touches no disk: `there`
    /// names the files of that name in whatever directory, as the image last read or wrote them, so that
    /// a class's files are found without a look into each of 2,000 packages. Capitals don't count: what
    /// differs in them alone is one file on some systems. Likewise `Shop/*` asks for the files in `Shop`.
    /// With a file `*` also comes `unread`, the class and extension files in that directory if it has no
    /// `package.st`, and with `*/*` those in all such directories: no build reads them, and they are in no other
    /// answer. With a directory `*` comes `foreign`, each `{ path, text }`: the files of the names that a build reads and
    /// the image can't, in directories that are links or have names that the tools don't write ([`Self::foreign`]).
    pub fn diverged(
        &self,
        paths: Option<&[String]>,
        texts: bool,
    ) -> Result<(String, Option<walk::Walk>), String> {
        let asked: Vec<(&str, &str)> = (paths.unwrap_or_default().iter())
            .filter_map(|path| path.split_once('/'))
            .filter(|(directory, file)| *directory == "*" || *file == "*")
            .collect();
        let there: Vec<Value> = if asked.is_empty() {
            Vec::new()
        } else {
            // Of a hundred files taken in at once each class's is asked for, and there may be 30,000.
            let (mut directories, mut files) = (HashSet::new(), HashSet::new());
            for (directory, name) in &asked {
                if *directory == "*" {
                    files.insert(name.to_ascii_lowercase());
                } else {
                    directories.insert(*directory);
                }
            }
            (lock(&self.state).bases.keys())
                .filter(|key| {
                    key.split_once('/').is_some_and(|(directory, file)| {
                        directories.contains(directory)
                            || !files.is_empty() && files.contains(&file.to_ascii_lowercase())
                    })
                })
                .map(Value::str)
                .collect()
        };
        let names: Vec<&str> = (asked.iter())
            .filter(|(directory, name)| *directory == "*" && *name != "*")
            .map(|(_, name)| *name)
            .collect();
        let mut unread = Vec::new();
        for (directory, name) in &asked {
            if *name == "*" {
                unread.extend(if *directory == "*" {
                    walk::walk(&self.root)?.unread()
                } else {
                    walk::unread_in(&self.root, directory)
                });
            }
        }
        let foreign = if names.is_empty() {
            Vec::new()
        } else {
            self.foreign(&names)
        };
        let mut made = None;
        let mut candidates: Vec<String> = match paths {
            Some(paths) => {
                let state = lock(&self.state);
                paths
                    .iter()
                    .filter(|rel| {
                        is_listed_path(rel) && !rel.starts_with("*/") && !rel.ends_with("/*")
                    })
                    .map(|rel| self.key(&state, rel))
                    .collect()
            }
            None => {
                let walk = walk::walk(&self.root)?;
                let state = lock(&self.state);
                let mut present = BTreeSet::new();
                let mut all = Vec::new();
                for file in &walk.files {
                    crate::supervisor::host_step();
                    let key = self.key(&state, &file.rel);
                    // Slice WS-W2: the stamp stands for the base's bytes only when it was read
                    // long enough after the file's last write (`settled_at`).
                    let same = state.bases.get(&key).is_some_and(|base| {
                        base.stamp.trusted()
                            && base.stamp == file.stamp
                            && settled_at(base.stamp.modified, base.checked)
                    });
                    if !same {
                        all.push(key.clone());
                    }
                    present.insert(key);
                }
                all.extend(
                    state
                        .bases
                        .keys()
                        .filter(|key| !present.contains(key.as_str()))
                        .cloned(),
                );
                made = Some(walk);
                all
            }
        };
        candidates.sort();
        candidates.dedup();
        let mut files = Vec::new();
        let (mut budget, mut handed, mut more) = (POLL_TEXT_LIMIT, 0usize, 0usize);
        for key in candidates {
            crate::supervisor::host_step();
            let has_base = lock(&self.state).bases.contains_key(&key);
            if !has_base && !self.is_read(&key) {
                continue;
            }
            let now = match self.now(&key) {
                Ok(now) => now,
                Err(_) => {
                    files.push(Value::object([
                        ("path", Value::str(&key)),
                        ("hash", Value::Null),
                        ("unread", Value::Bool(true)),
                    ]));
                    continue;
                }
            };
            let mut state = lock(&self.state);
            if state
                .writing
                .get(&key)
                .is_some_and(|hash| Some(hash) == now.hash.as_ref())
            {
                continue;
            }
            let base = state.bases.get(&key).cloned();
            if base.as_ref().map(|base| &base.hash) == now.hash.as_ref() {
                // The same bytes, under a new stamp or one not yet settled: the fast path's stamp
                // and the time it was read are renewed (slice WS-W2).
                if let (Some(base), Some(stamp)) = (state.bases.paths.get_mut(&key), now.stamp) {
                    base.stamp = stamp;
                    base.checked = now.checked;
                }
                continue;
            }
            drop(state);
            let hash = now.hash.clone().map_or(Value::Null, Value::Str);
            let base_hash = base
                .as_ref()
                .map_or(Value::Null, |base| Value::str(&base.hash));
            let mut members = vec![
                ("path".to_string(), Value::str(&key)),
                ("hash".to_string(), hash),
                ("baseHash".to_string(), base_hash),
            ];
            if texts {
                let size = base.as_ref().map_or(0, |base| base.bytes.len())
                    + now.bytes.as_ref().map_or(0, Vec::len);
                // A leading byte-order mark is no part of the text, as the build reads it (an
                // editor on Windows may save one; slice WS-MC4): the image compares the texts.
                let text = |bytes: Option<&[u8]>| match bytes {
                    None => Some(Value::Null),
                    Some(bytes) => std::str::from_utf8(bytes)
                        .ok()
                        .map(|text| Value::str(text.strip_prefix('\u{feff}').unwrap_or(text))),
                };
                if handed > 0 && (handed >= POLL_TEXT_FILES || size > budget) {
                    more += 1;
                    members.push(("deferred".to_string(), Value::Bool(true)));
                } else {
                    match (
                        text(base.as_ref().map(|base| base.bytes.as_slice())),
                        text(now.bytes.as_deref()),
                    ) {
                        (Some(base_text), Some(disk_text)) => {
                            handed += 1;
                            budget = budget.saturating_sub(size);
                            // The image says what differs, and only a build's reader says whether a
                            // build would take the file at all.
                            if let Value::Str(text) = &disk_text
                                && let Err(error) =
                                    mt_syntax::tonel::check_file(Path::new(&key), text)
                            {
                                members
                                    .push(("problem".to_string(), Value::str(&error.to_string())));
                            }
                            members.push(("base".to_string(), base_text));
                            members.push(("disk".to_string(), disk_text));
                        }
                        _ => members.push(("unread".to_string(), Value::Bool(true))),
                    }
                }
            }
            files.push(Value::Object(members));
        }
        let floor = lock(&self.floor).clone();
        let text = json::render(&Value::object([
            (
                "walk",
                (made.as_ref()).map_or(Value::Null, |walk| Value::count(walk.number)),
            ),
            (
                "readOnly",
                floor.read_only.as_deref().map_or(Value::Null, Value::str),
            ),
            // Slice WS-MV10: the take-over's journal opened, the image not yet told; the session
            // the writer before left, set aside.
            ("takingOver", Value::Bool(floor.taking_over)),
            (
                "setAside",
                floor.set_aside.as_deref().map_or(Value::Null, Value::str),
            ),
            ("files", Value::Array(files)),
            ("there", Value::Array(there)),
            ("foreign", Value::Array(foreign)),
            (
                "unread",
                Value::Array(unread.into_iter().map(Value::Str).collect()),
            ),
            ("more", Value::count(more)),
        ]));
        Ok((text, made))
    }

    /// The process that writes the project, in words, while this one serves it read-only; `None`
    /// when this one writes.
    pub fn read_only(&self) -> Option<String> {
        lock(&self.floor).read_only.clone()
    }

    /// This process writes the project from now on (K.7's take-over; slice WS-MV10): every write
    /// is the compare's alone again. With `journal` — the take-over opened the project's change
    /// journal — the floor keeps naming the writer before, and the poll says `takingOver`, until
    /// the image reads the journal's start record ([`journal_started`](Self::journal_started)), so
    /// that nothing is written before its journal records. `set_aside` names where the session the
    /// writer before left without its `stop` went, for the notices.
    pub fn take_over(&self, journal: bool, set_aside: Option<String>) {
        let mut floor = lock(&self.floor);
        if journal {
            floor.taking_over = true;
        } else {
            floor.read_only = None;
        }
        floor.set_aside = set_aside;
    }

    /// Another process writes the project, named by `words` (slice WS-MV10: a reader that took the
    /// lock first, or a new start): this one stays read-only and names it.
    pub fn set_writer(&self, words: String) {
        let mut floor = lock(&self.floor);
        floor.read_only = Some(words);
        floor.taking_over = false;
    }

    /// The image read the change journal's start record (`journalRecovery`): a take-over's journal
    /// records, the floor opens and the poll says `takingOver` no more (slice WS-MV10).
    pub fn journal_started(&self) {
        let mut floor = lock(&self.floor);
        if floor.taking_over {
            floor.taking_over = false;
            floor.read_only = None;
        }
    }

    /// `sourcesRebase` (K.8): the image took in the file `rel` as it holds the bytes of `hash`
    /// (`absent` for no file): when the file holds them still, they are its base — and `true` is
    /// answered —; when it changed again meanwhile nothing is done and `false` answered, so that
    /// the next poll shows it.
    pub fn rebase(&self, rel: &str, hash: &str) -> Result<bool, String> {
        if !is_listed_path(rel) {
            return Err(format!("{rel:?} is no Tonel file of a package"));
        }
        let key = self.key(&lock(&self.state), rel);
        let now = self.now(&key)?;
        let mut state = lock(&self.state);
        let checked = now.checked;
        match (now.bytes, now.hash, now.stamp) {
            (None, None, _) if hash == ABSENT => {
                state.bases.remove(&key);
                Ok(true)
            }
            (Some(bytes), Some(now_hash), Some(stamp)) if now_hash == hash => {
                state.bases.insert(
                    key,
                    Base {
                        hash: now_hash,
                        bytes: Arc::new(bytes),
                        stamp,
                        checked,
                    },
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// The file `rel` names under `root`.
pub(crate) fn path_under(root: &Path, rel: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for part in rel.split('/') {
        path.push(part);
    }
    path
}

/// A fresh temporary file's path beside `name` in `parent`: `.<name>.writing-<pid>-<n>`, as
/// `mt_net`'s writes name theirs, so that a start removes it once this process is gone.
fn temporary_beside(parent: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let serial = WRITE_SERIAL.fetch_add(1, Ordering::Relaxed);
    let mut temporary = std::ffi::OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".writing-{}-{serial}", std::process::id()));
    parent.join(temporary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = mt_scratch::path(&format!("manytalk-sources-{name}"));
            fs::create_dir_all(dir.join("Shapes")).unwrap();
            fs::write(dir.join("Shapes/package.st"), "Package { #name : #Shapes }").unwrap();
            Scratch(dir)
        }

        fn file(&self, rel: &str) -> PathBuf {
            self.0.canonicalize().unwrap().join(rel)
        }
    }

    fn write(sources: &Sources, path: &Path, text: &str) -> Result<usize, String> {
        sources.write_checked(path, text.as_bytes())
    }

    /// What the image writes goes into the directory of the package's name, so a writer starts only where
    /// that is the one with the `package.st`; who reads alone, or has no package yet, starts as before.
    #[test]
    fn a_writer_starts_where_each_directory_has_its_packages_name() {
        let scratch = Scratch::new("names");
        let writer = || Sources::take(&scratch.0, None).map(|_| ());
        let record = |folder: &str, name: &str, requires: &str| {
            fs::create_dir_all(scratch.0.join(folder)).unwrap();
            let text = format!("Package {{ #name : #'{name}', #requires : [ {requires} ] }}");
            fs::write(scratch.0.join(folder).join("package.st"), text).unwrap();
        };
        // A package of another root, which this one requires, is none of its directories.
        record("Shapes", "Shapes", "#'Elsewhere-Core'");
        // No package, and one whose record the build will refuse.
        fs::create_dir_all(scratch.0.join("drafts")).unwrap();
        fs::create_dir_all(scratch.0.join("Broken")).unwrap();
        fs::write(scratch.0.join("Broken/package.st"), "Package {").unwrap();
        assert_eq!(writer(), Ok(()));
        record("Laden", "Shop", "");
        let error = writer().unwrap_err();
        assert!(
            error.contains("Laden/package.st names the package Shop, and"),
            "{error}"
        );
        assert!(
            error.ends_with("Rename the folder Laden to Shop, and start again"),
            "{error}"
        );
        assert!(Sources::take(&scratch.0, Some("another".to_string())).is_ok());
        // What was saved there before is still there.
        fs::create_dir_all(scratch.0.join("Shop")).unwrap();
        let error = writer().unwrap_err();
        assert!(
            error.contains("The folder Shop is there already, without a package.st"),
            "{error}"
        );
        fs::remove_dir_all(scratch.0.join("Shop")).unwrap();
        fs::rename(scratch.0.join("Laden"), scratch.0.join("Shop")).unwrap();
        assert_eq!(writer(), Ok(()));
        // A name that is not written at all, its mark in one piece with the letter or apart; and a folder
        // that differs from a written one in the mark alone.
        record("La\u{308}den", "L\u{e4}den", "");
        record("Shop X", "Shop X", "");
        assert_eq!(writer(), Ok(()));
        record("Laden", "Laden", "");
        assert_eq!(writer(), Ok(()));
        fs::remove_dir_all(scratch.0.join("Laden")).unwrap();
        record("La\u{308}den", "Laden", "");
        let error = writer().unwrap_err();
        assert!(error.ends_with("den to Laden, and start again"), "{error}");
        fs::remove_dir_all(scratch.0.join("La\u{308}den")).unwrap();
        // Capitals alone, on a file system that ignores them too.
        record("circles", "Circles", "");
        let error = writer().unwrap_err();
        assert!(
            error.ends_with("Rename the folder circles to Circles, and start again"),
            "{error}"
        );
    }

    /// A directory that lost its `package.st`, or never had one, takes no class's file: no build reads it.
    #[test]
    fn nothing_is_written_beside_a_missing_package_file() {
        let scratch = Scratch::new("record");
        let sources = Sources::take(&scratch.0, None).unwrap();
        fs::remove_file(scratch.file("Shapes/package.st")).unwrap();
        for path in ["Shapes/Circle.class.st", "New/Circle.class.st"] {
            let error = write(&sources, &scratch.file(path), "x").unwrap_err();
            assert!(error.contains("has no package.st"), "{error}");
            assert!(!scratch.file(path).exists());
        }
        assert!(!scratch.file("New").exists());
        write(
            &sources,
            &scratch.file("New/package.st"),
            "Package { #name : #New }",
        )
        .unwrap();
        write(&sources, &scratch.file("New/Circle.class.st"), "x").unwrap();
    }

    fn parse(text: &str) -> Value {
        json::parse(text.as_bytes()).unwrap()
    }

    fn files_of(answer: &Value) -> Vec<Value> {
        answer
            .get("files")
            .and_then(Value::as_array)
            .unwrap()
            .to_vec()
    }

    #[test]
    fn a_write_over_a_file_changed_on_disk_is_refused_and_its_own_writes_go_on() {
        let scratch = Scratch::new("compare");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "Class { #name : #Shape }\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        // The image's own writes: the base follows them, and no temporary stays.
        write(
            &sources,
            &shape,
            "Class { #name : #Shape }\n\nShape >> a [ ^ 1 ]\n",
        )
        .unwrap();
        write(
            &sources,
            &shape,
            "Class { #name : #Shape }\n\nShape >> a [ ^ 2 ]\n",
        )
        .unwrap();
        assert!(fs::read_to_string(&shape).unwrap().contains("^ 2"));
        // The class's file and package.st.
        assert_eq!(fs::read_dir(scratch.file("Shapes")).unwrap().count(), 2);
        // A hand edit: the next write is refused, the file kept.
        fs::write(&shape, "Class { #name : #Shape }\n\nShape >> a [ ^ 3 ]\n").unwrap();
        let error = write(&sources, &shape, "x").unwrap_err();
        assert!(
            error.starts_with("conflict: Shapes/Shape.class.st changed on disk"),
            "{error}"
        );
        assert!(fs::read_to_string(&shape).unwrap().contains("^ 3"));
        // A file that appeared, and one removed, are conflicts too.
        let circle = scratch.file("Shapes/Circle.class.st");
        fs::write(&circle, "Class { #name : #Circle }\n").unwrap();
        let error = write(&sources, &circle, "y").unwrap_err();
        assert!(error.contains("appeared on disk"), "{error}");
        let new = scratch.file("Shapes/Square.class.st");
        write(&sources, &new, "Class { #name : #Square }\n").unwrap();
        fs::remove_file(&new).unwrap();
        let error = write(&sources, &new, "z").unwrap_err();
        assert!(error.contains("was removed on disk"), "{error}");
        // A new package directory is made, one level deep.
        let other = scratch
            .file("Shapes")
            .parent()
            .unwrap()
            .join("Other/Thing.class.st");
        let record = other.with_file_name("package.st");
        write(&sources, &record, "Package { #name : #Other }\n").unwrap();
        write(&sources, &other, "Class { #name : #Thing }\n").unwrap();
        assert!(other.is_file());
    }

    /// Slice WS-MC4: a rewrite of the same size right after the base was read — within one tick of
    /// the file system's clock on Windows, where a stamp has no identity — is noticed: a file
    /// modified within `SETTLED_AFTER` is hashed whatever its stamp.
    #[test]
    fn a_same_size_rewrite_at_once_is_noticed() {
        let scratch = Scratch::new("racy");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "one\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        fs::write(&shape, "two\n").unwrap();
        let files = files_of(&parse(&sources.diverged(None, false).unwrap().0));
        assert_eq!(files.len(), 1, "the rewrite is seen");
        let now = SystemTime::now();
        assert!(!settled_at(Some(now), now));
        assert!(settled_at(Some(now - SETTLED_AFTER), now));
        assert!(!settled_at(
            Some(now - SETTLED_AFTER),
            now - Duration::from_millis(1)
        ));
        assert!(!settled_at(Some(now + Duration::from_secs(1)), now));
        assert!(!settled_at(None, now));
    }

    /// Slice WS-W2 (WS-MC4's m2): a same-size rewrite within one tick of the base's own write —
    /// which on Windows shares the base's stamp, no identity telling them apart — is noticed
    /// however long after it the poll looks, since the base's stamp was read too soon after that
    /// write to stand for its bytes; once a look has read the file late enough, its stamp does.
    /// Windows' stamp is made here on every system: the file's time set back to the base's, two
    /// seconds and more ago, and the base's stamp made equal to the file's.
    #[test]
    fn a_same_size_rewrite_within_a_tick_of_the_bases_write_is_noticed_later_too() {
        let scratch = Scratch::new("tick");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "one\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        write(&sources, &shape, "uno\n").unwrap();
        // The base's own write ten seconds ago, its stamp read a millisecond after it; then a
        // rewrite of the same size within the same tick.
        let written = SystemTime::now() - Duration::from_secs(10);
        fs::write(&shape, "dos\n").unwrap();
        let file = File::options().write(true).open(&shape).unwrap();
        file.set_modified(written).unwrap();
        drop(file);
        let stamp = Stamp::of(&fs::metadata(&shape).unwrap());
        let key = "Shapes/Shape.class.st";
        {
            let mut state = lock(&sources.state);
            let base = state.bases.paths.get_mut(key).unwrap();
            base.stamp = stamp.clone();
            base.checked = written + Duration::from_millis(1);
        }
        let files = files_of(&parse(&sources.diverged(None, false).unwrap().0));
        assert_eq!(
            files.len(),
            1,
            "the rewrite within the tick is seen ten seconds on"
        );
        // Taken in, read now: its stamp stands for its bytes from now on, so a look reads it no
        // more — a change that keeps the stamp, which no write after this read can, goes unread.
        let hash = files[0]
            .get("hash")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        assert!(sources.rebase(key, &hash).unwrap());
        assert!(files_of(&parse(&sources.diverged(None, false).unwrap().0)).is_empty());
        {
            let mut state = lock(&sources.state);
            let base = state.bases.paths.get_mut(key).unwrap();
            assert!(settled_at(base.stamp.modified, base.checked));
            base.bytes = Arc::new(b"tres\n".to_vec());
            base.hash = hex(&sha256(b"tres\n"));
            base.stamp = stamp;
        }
        assert!(
            files_of(&parse(&sources.diverged(None, false).unwrap().0)).is_empty(),
            "a settled stamp is trusted without a read"
        );
    }

    /// Slice WS-MC4: a file saved again with a UTF-8 byte-order mark differs on disk, and its text
    /// reaches the image without the mark, as the build reads it, so that the image's compare
    /// finds the change it holds and nothing more.
    #[test]
    fn a_byte_order_mark_is_no_part_of_a_texts_poll() {
        let scratch = Scratch::new("bom");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "one\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        fs::write(&shape, "\u{feff}one\n").unwrap();
        let files = files_of(&parse(&sources.diverged(None, true).unwrap().0));
        assert_eq!(files.len(), 1, "the bytes differ");
        assert_eq!(files[0].get("base").and_then(Value::as_str), Some("one\n"));
        assert_eq!(files[0].get("disk").and_then(Value::as_str), Some("one\n"));
    }

    #[test]
    fn the_poll_hands_texts_within_its_bounds_and_a_rebase_takes_the_file_in() {
        let scratch = Scratch::new("poll");
        let shape = scratch.file("Shapes/Shape.class.st");
        let package = scratch.file("Shapes/package.st");
        fs::write(&shape, "one\n").unwrap();
        fs::write(&package, "Package { #name : #Shapes }\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        let quiet = parse(&sources.diverged(None, true).unwrap().0);
        assert!(files_of(&quiet).is_empty());
        assert_eq!(quiet.get("readOnly"), Some(&Value::Null));
        fs::write(&shape, "two\n").unwrap();
        let circle = scratch.file("Shapes/Circle.class.st");
        fs::write(&circle, "circle\n").unwrap();
        // Without texts: the hashes alone.
        let light = files_of(&parse(&sources.diverged(None, false).unwrap().0));
        assert_eq!(light.len(), 2);
        assert!(
            light
                .iter()
                .all(|file| file.get("disk").is_none() && file.get("hash").is_some())
        );
        let answer = parse(&sources.diverged(None, true).unwrap().0);
        let files = files_of(&answer);
        let by_path = |path: &str| {
            files
                .iter()
                .find(|file| file.get("path").and_then(Value::as_str) == Some(path))
                .unwrap()
                .clone()
        };
        let changed = by_path("Shapes/Shape.class.st");
        assert_eq!(changed.get("base").and_then(Value::as_str), Some("one\n"));
        assert_eq!(changed.get("disk").and_then(Value::as_str), Some("two\n"));
        assert!(changed.get("baseHash").and_then(Value::as_str).is_some());
        let added = by_path("Shapes/Circle.class.st");
        assert_eq!(added.get("base"), Some(&Value::Null));
        assert_eq!(added.get("baseHash"), Some(&Value::Null));
        // A rebase to the hash the image read takes the file in; a stale hash does nothing.
        let hash = changed
            .get("hash")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        assert!(!sources.rebase("Shapes/Shape.class.st", ABSENT).unwrap());
        assert!(sources.rebase("Shapes/Shape.class.st", &hash).unwrap());
        write(&sources, &shape, "three\n").unwrap();
        // The named files alone; a gone file listed with no hash.
        fs::remove_file(&package).unwrap();
        let named = files_of(&parse(
            &sources
                .diverged(Some(&["Shapes/package.st".to_string()]), true)
                .unwrap()
                .0,
        ));
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].get("hash"), Some(&Value::Null));
        assert_eq!(named[0].get("disk"), Some(&Value::Null));
        assert!(sources.rebase("Shapes/package.st", ABSENT).unwrap());
        assert!(sources.rebase("../x.st", ABSENT).is_err());
        // The bound: past POLL_TEXT_FILES files a poll defers the texts, the first file always
        // handed over. They are files of the project, in a directory with a manifest.
        fs::write(&package, "Package { #name : #Shapes }\n").unwrap();
        for i in 0..POLL_TEXT_FILES + 3 {
            fs::write(scratch.file(&format!("Shapes/C{i}.class.st")), "c\n").unwrap();
        }
        let bounded = parse(&sources.diverged(None, true).unwrap().0);
        let files = files_of(&bounded);
        let deferred = files
            .iter()
            .filter(|file| file.get("deferred") == Some(&Value::Bool(true)))
            .count();
        assert_eq!(files.len() - deferred, POLL_TEXT_FILES);
        assert_eq!(
            bounded.get("more").and_then(Value::as_int),
            Some(deferred as i64)
        );
    }

    #[test]
    fn the_stamp_sees_a_rewrite_whose_time_is_set_back() {
        let scratch = Scratch::new("stamp");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "Shape >> a [ ^ 1 ]\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        let modified = fs::metadata(&shape).unwrap().modified().unwrap();
        fs::write(&shape, "Shape >> a [ ^ 2 ]\n").unwrap();
        File::options()
            .write(true)
            .open(&shape)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let files = files_of(&parse(&sources.diverged(None, false).unwrap().0));
        if cfg!(unix) {
            assert_eq!(files.len(), 1, "the change time tells it (the review's n2)");
        }
    }

    /// A class's files, wherever they are, without a look at the disk.
    #[test]
    fn the_files_of_a_name_are_answered_from_what_was_read() {
        let scratch = Scratch::new("there");
        for file in [
            "Extra/package.st",
            "More/package.st",
            "More/Order.extension.st",
            "More/Ordering.extension.st",
            "Shop/package.st",
            "Shop/Order.class.st",
            "Shop/Order.extension.st",
        ] {
            let file = scratch.file(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "one\n").unwrap();
        }
        let sources = Sources::take(&scratch.0, None).unwrap();
        write(&sources, &scratch.file("Extra/ORDER.extension.st"), "two\n").unwrap();
        fs::remove_dir_all(scratch.0.join("Shop")).unwrap();
        let there = |names: &[&str]| {
            let names: Vec<_> = names.iter().map(|name| name.to_string()).collect();
            let answer = parse(&sources.diverged(Some(&names), false).unwrap().0);
            assert!(files_of(&answer).is_empty(), "no file is compared");
            json::render(answer.get("there").unwrap())
        };
        assert_eq!(
            there(&["*/Order.class.st", "*/Order.extension.st"]),
            r#"["Extra/ORDER.extension.st","More/Order.extension.st","Shop/Order.class.st","Shop/Order.extension.st"]"#
        );
        assert_eq!(
            there(&["Shop/*"]),
            r#"["Shop/Order.class.st","Shop/Order.extension.st","Shop/package.st"]"#
        );
        assert_eq!(there(&["*/None.class.st"]), "[]");
        assert_eq!(there(&["Shop/None.class.st"]), "[]");
    }

    /// A directory without a `package.st` is none of the project: its files have no base and differ for no poll. They
    /// are new on disk once it has one, but for what the image has written there itself.
    #[test]
    fn the_files_of_a_directory_without_a_manifest_are_new_once_it_has_one() {
        let scratch = Scratch::new("unread");
        for file in [
            "Lost/Bill.class.st",
            "Lost/notes.st",
            "Shop/package.st",
            "Shop/Order.class.st",
        ] {
            let file = scratch.file(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "one\n").unwrap();
        }
        let sources = Sources::take(&scratch.0, None).unwrap();
        let words = sources.words_of_unread();
        assert_eq!(words.len(), 1);
        assert!(words[0].contains("no build reads it: Bill.class.st. If you want what is in it, define the package Lost"), "{words:?}");
        let ask = |names: Option<&[&str]>| {
            let names: Option<Vec<_>> =
                names.map(|names| names.iter().map(|name| name.to_string()).collect());
            parse(&sources.diverged(names.as_deref(), false).unwrap().0)
        };
        let unread = |name: &str| json::render(ask(Some(&[name])).get("unread").unwrap());
        let differing = |names: Option<&[&str]>| {
            let Some(Value::Array(files)) = ask(names).get("files").cloned() else {
                panic!("no files");
            };
            (files.iter())
                .map(|file| {
                    file.get("path")
                        .and_then(Value::as_str)
                        .unwrap()
                        .to_string()
                })
                .collect::<Vec<_>>()
        };
        for name in ["Lost/*", "*/*"] {
            assert_eq!(unread(name), r#"["Lost/Bill.class.st"]"#);
        }
        assert_eq!(unread("Shop/*"), "[]");
        assert!(differing(None).is_empty());
        assert!(differing(Some(&["Lost/Bill.class.st"])).is_empty());

        write(&sources, &scratch.file("Lost/package.st"), "one\n").unwrap();
        write(&sources, &scratch.file("Lost/Order.extension.st"), "one\n").unwrap();
        assert_eq!(unread("*/*"), "[]");
        assert_eq!(differing(None), ["Lost/Bill.class.st", "Lost/notes.st"]);
        let error = write(&sources, &scratch.file("Lost/Bill.class.st"), "two\n").unwrap_err();
        assert!(error.starts_with("conflict"), "{error}");
    }

    /// What a build reads and the image can't comes with its text: a directory with another name than the tools
    /// write, and a link.
    #[test]
    fn the_files_that_the_tools_cannot_read_come_with_their_texts() {
        let scratch = Scratch::new("foreign");
        let elsewhere = Scratch::new("foreign-linked");
        for file in [
            scratch.file("Café/package.st"),
            scratch.file("Café/Order.extension.st"),
            scratch.file("Shop/package.st"),
            scratch.file("Shop/Order.extension.st"),
            scratch.file("Not read/Order.extension.st"),
            elsewhere.file("More/package.st"),
            elsewhere.file("More/Order.extension.st"),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "one\n").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(elsewhere.file("More"), scratch.file("More")).unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        let foreign = |name: &str| {
            let answer = sources.diverged(Some(&[name.to_string()]), false).unwrap();
            let Some(Value::Array(files)) = parse(&answer.0).get("foreign").cloned() else {
                panic!("{}", answer.0);
            };
            let mut files: Vec<_> = (files.iter())
                .map(|file| {
                    assert_eq!(file.get("text").and_then(Value::as_str), Some("one\n"));
                    file.get("path")
                        .and_then(Value::as_str)
                        .unwrap()
                        .to_string()
                })
                .collect();
            files.sort();
            files
        };
        let linked: &[&str] = if cfg!(unix) {
            &["Café/Order.extension.st", "More/Order.extension.st"]
        } else {
            &["Café/Order.extension.st"]
        };
        assert_eq!(foreign("*/Order.extension.st"), linked);
        assert!(foreign("*/Order.class.st").is_empty());
        assert!(foreign("Shop/*").is_empty());
    }

    #[test]
    fn a_case_only_rename_is_no_new_file_where_case_is_ignored() {
        let scratch = Scratch::new("case");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "one\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        fs::rename(&shape, scratch.file("Shapes/shape.class.st")).unwrap();
        let files = files_of(&parse(&sources.diverged(None, true).unwrap().0));
        if sources.case_insensitive {
            assert!(files.is_empty(), "{files:?}");
        } else {
            assert_eq!(files.len(), 2);
        }
    }

    #[test]
    fn a_read_only_process_writes_nothing_and_says_who_writes() {
        let scratch = Scratch::new("floor");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "one\n").unwrap();
        let sources =
            Sources::take(&scratch.0, Some("process 7 (manytalk mcp)".to_string())).unwrap();
        let error = write(&sources, &shape, "two\n").unwrap_err();
        assert!(
            error.starts_with("readOnly:") && error.contains("process 7"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&shape).unwrap(), "one\n");
        let answer = parse(&sources.diverged(Some(&[]), false).unwrap().0);
        assert_eq!(
            answer.get("readOnly").and_then(Value::as_str),
            Some("process 7 (manytalk mcp)")
        );
    }

    /// Slice WS-MV10 (K.7's take-over): the floor names a new writer, then opens; under a journal
    /// the poll says `takingOver` until the image read the journal's start, and a file the writer
    /// before changed is still refused by the compare, never overwritten.
    #[test]
    fn the_floor_opens_at_a_take_over_and_the_compare_still_guards_the_writers_files() {
        let scratch = Scratch::new("takeover");
        let shape = scratch.file("Shapes/Shape.class.st");
        let circle = scratch.file("Shapes/Circle.class.st");
        fs::write(&shape, "one\n").unwrap();
        fs::write(&circle, "round\n").unwrap();
        let sources = Sources::take(&scratch.0, Some("process 7".to_string())).unwrap();
        // The writer before writes a file this process never took in.
        fs::write(&shape, "the writer's\n").unwrap();
        sources.set_writer("process 8".to_string());
        let answer = parse(&sources.diverged(Some(&[]), false).unwrap().0);
        assert_eq!(
            answer.get("readOnly").and_then(Value::as_str),
            Some("process 8")
        );
        assert!(
            write(&sources, &circle, "two\n")
                .unwrap_err()
                .contains("process 8")
        );
        sources.take_over(true, Some("build/journal/previous/1".to_string()));
        let answer = parse(&sources.diverged(Some(&[]), false).unwrap().0);
        assert_eq!(
            answer.get("readOnly").and_then(Value::as_str),
            Some("process 8")
        );
        assert_eq!(answer.get("takingOver"), Some(&Value::Bool(true)));
        assert_eq!(
            answer.get("setAside").and_then(Value::as_str),
            Some("build/journal/previous/1")
        );
        // The review's nit: the host refuses too while the journal waits for the image.
        assert!(
            write(&sources, &circle, "two\n")
                .unwrap_err()
                .starts_with("readOnly:")
        );
        sources.journal_started();
        let answer = parse(&sources.diverged(None, false).unwrap().0);
        assert_eq!(answer.get("readOnly"), Some(&Value::Null));
        assert_eq!(answer.get("takingOver"), Some(&Value::Bool(false)));
        assert_eq!(files_of(&answer).len(), 1);
        let error = write(&sources, &shape, "mine\n").unwrap_err();
        assert!(error.starts_with("conflict:"), "{error}");
        assert_eq!(fs::read_to_string(&shape).unwrap(), "the writer's\n");
        write(&sources, &circle, "two\n").unwrap();
        assert_eq!(fs::read_to_string(&circle).unwrap(), "two\n");
    }
}
