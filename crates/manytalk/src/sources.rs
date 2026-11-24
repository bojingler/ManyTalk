//! The sources root's bases, the compare before every write, the poll's host half and the
//! read-only floor (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a); slice
//! WS-MV5).
//!
//! # The base and the compare (K.7)
//!
//! Wherever a command grants the image a sources root (`--project`, `--sources-dir`), the host
//! keeps, for every Tonel file of it, its **base**: the bytes the image last took in or wrote
//! there — every file as it was when the grant was made, right before the image was built from
//! the files; afterwards each write of the image's ([`Sources::write_ended`]) and each file the
//! image took in from disk ([`Sources::rebase`], `adopt_changes` and the browser's **Load from
//! disk…**). Before every `fileWrite` into the root the file on disk is compared with its base
//! ([`Sources::write_starting`]): a file that changed since — a hand edit, a checkout, Claude
//! Code's own `Edit` of a Tonel file, another process — is refused with a conflict, never
//! overwritten; a file the image never saw that appeared meanwhile is refused the same way. The
//! compare and the rename are not one step: a change landing in the microseconds between them is
//! overwritten (the window is a temporary file's write).
//!
//! # The poll's host half (K.8)
//!
//! `sourcesDiverged` ([`Sources::diverged`]) answers the files whose bytes differ from their
//! bases — sizes and modification times first, a file whose differ read and hashed —, each with
//! its base's text and the text on disk, for the image to cut into chunks and compare with what
//! it holds (`SourcesWriter`, `corpus/Web-Tools`). Std alone: no file watcher (FSEvents, inotify,
//! `ReadDirectoryChangesW` would be foreign functions for ADR-007's list). A poll's cost, untimed
//! (no timed runs this round): a directory listing of the root and of each package directory and
//! an `lstat` per Tonel file; a file whose size or time differs read and hashed; a differing
//! file's two texts handed to the image, at most [`POLL_TEXT_LIMIT`] bytes of them a poll, the
//! rest listed without their texts. The bases hold the root's bytes in memory: the size of the
//! application's sources.
//!
//! # The floor (K6 (b))
//!
//! A process that found the project's lock held by another (`crate::mcp::ProjectLock`, a marker
//! that refuses no start) serves read-only: [`Sources::read_only`] names the writing process, and
//! every write into the root is refused with that text — the image's own refusals come before
//! any effect; this one is the host's, the last line.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use mt_boot::sha256::{hex, sha256};

use crate::journal::json::{self, Value};
use crate::journal::{Listed, list_sources, read_limited};

/// How many bytes of texts — bases and files on disk — one poll hands to the image; a differing
/// file past it is listed without its texts (`unread`), so that a large checkout costs a bounded
/// poll and is never silent.
pub const POLL_TEXT_LIMIT: usize = 8 << 20;

/// The word a hash of a file that is not there takes, in the image's requests.
pub const ABSENT: &str = "absent";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A file as the image last took it in or wrote it.
#[derive(Clone, Debug)]
struct Base {
    hash: String,
    bytes: Arc<Vec<u8>>,
    size: u64,
    modified: Option<SystemTime>,
}

/// A write in progress: its new bytes, which become the base once it succeeded.
#[derive(Clone, Debug)]
struct Pending {
    rel: String,
    hash: String,
    bytes: Arc<Vec<u8>>,
}

#[derive(Default)]
struct State {
    bases: BTreeMap<String, Base>,
    pending: BTreeMap<u64, Pending>,
    operations: BTreeMap<u64, u64>,
}

/// A granted sources root's bases (the module documentation), shared by the hosts of every worker
/// ([`crate::host::HostSettings::sources`]).
pub struct Sources {
    root: PathBuf,
    read_only: Option<String>,
    state: Mutex<State>,
    tokens: AtomicU64,
}

impl std::fmt::Debug for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sources")
            .field("root", &self.root)
            .field("read_only", &self.read_only)
            .finish_non_exhaustive()
    }
}

/// A file's state now: its bytes and metadata, or `None` when it is not there.
struct Now {
    bytes: Option<Vec<u8>>,
    hash: Option<String>,
    size: u64,
    modified: Option<SystemTime>,
}

impl Sources {
    /// The bases of the root at `root` — every Tonel file read now (the grant, before the image's
    /// build) —, read-only when `read_only` names the process that writes the project.
    pub fn take(root: &Path, read_only: Option<String>) -> Result<Sources, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("cannot use the sources root: {error}"))?;
        let mut bases = BTreeMap::new();
        for file in list_sources(&root)? {
            let bytes =
                read_limited(&file.path).map_err(|reason| format!("{}: {reason}", file.rel))?;
            bases.insert(file.rel.clone(), base_of(bytes, &file));
        }
        Ok(Sources {
            root,
            read_only,
            state: Mutex::new(State {
                bases,
                ..State::default()
            }),
            tokens: AtomicU64::new(1),
        })
    }

    /// The process that writes the project, when this one reads only (K6 (b)).
    pub fn read_only(&self) -> Option<&str> {
        self.read_only.as_deref()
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

    /// The file `rel` names under the root.
    fn path_of(&self, rel: &str) -> PathBuf {
        let mut path = self.root.clone();
        for part in rel.split('/') {
            path.push(part);
        }
        path
    }

    /// The file `rel` as it is now.
    fn now(&self, rel: &str) -> Result<Now, String> {
        let path = self.path_of(rel);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                let bytes = read_limited(&path)?;
                let hash = hex(&sha256(&bytes));
                Ok(Now {
                    size: meta.len(),
                    modified: meta.modified().ok(),
                    hash: Some(hash),
                    bytes: Some(bytes),
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Now {
                bytes: None,
                hash: None,
                size: 0,
                modified: None,
            }),
            Err(error) => Err(format!("cannot read: {error}")),
        }
    }

    /// Before a `fileWrite` of `bytes` to `path` (K.7): refused in a read-only process, refused
    /// with a conflict when the file differs from its base — changed, appeared or gone since the
    /// image read or wrote it —, else noted under the answered token, its bytes the base once it
    /// succeeded ([`Sources::write_ended`]). A path outside the root is not this module's (the
    /// host's rules refuse it), and answers no token.
    pub fn write_starting(&self, path: &Path, bytes: &[u8]) -> Result<Option<u64>, String> {
        if let Some(writer) = &self.read_only {
            return Err(format!(
                "readOnly: this process reads the project only — {writer} — and writes no file (ADR-035 K.7)"
            ));
        }
        let Some(rel) = self.rel_of(path) else {
            return Ok(None);
        };
        let now = self.now(&rel).map_err(|reason| {
            format!("conflict: {rel} cannot be compared with its base ({reason}); not written")
        })?;
        let mut state = lock(&self.state);
        let base = state.bases.get(&rel).map(|base| base.hash.clone());
        if now.hash != base {
            let what = match (&base, &now.hash) {
                (None, _) => "appeared on disk, which the image never read",
                (Some(_), None) => "was removed on disk",
                (Some(_), Some(_)) => "changed on disk",
            };
            return Err(format!(
                "conflict: {rel} {what} since the image read or wrote it (a hand edit, a checkout, another process); not overwritten — take the file's version in first (Load from disk… in the browser, adopt_changes over MCP) (ADR-035 K.7)"
            ));
        }
        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        state.pending.insert(
            token,
            Pending {
                rel,
                hash: hex(&sha256(bytes)),
                bytes: Arc::new(bytes.to_vec()),
            },
        );
        Ok(Some(token))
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

    /// The write of `token` ended: when it succeeded, its bytes are the file's base.
    pub fn write_ended(&self, token: u64, ok: bool) {
        let mut state = lock(&self.state);
        let Some(write) = state.pending.remove(&token) else {
            return;
        };
        if !ok {
            return;
        }
        let meta = fs::symlink_metadata(self.path_of(&write.rel)).ok();
        state.bases.insert(
            write.rel,
            Base {
                hash: write.hash,
                size: meta
                    .as_ref()
                    .map_or(write.bytes.len() as u64, fs::Metadata::len),
                modified: meta.and_then(|meta| meta.modified().ok()),
                bytes: write.bytes,
            },
        );
    }

    /// `sourcesDiverged` (K.8): the files that differ from their bases — every file of the root
    /// and every base whose file is gone, or the files `paths` names — as JSON: `readOnly` (the
    /// writing process, or null), `files` (each `path`, `hash` — the file's now, null when it is
    /// gone —, `base` and `disk`, the two texts, null for no file, or `unread` true past the
    /// poll's limit or for a file that is no UTF-8 text) and `more`, how many past the limit. A
    /// write in progress whose bytes the file holds already is no difference.
    pub fn diverged(&self, paths: Option<&[String]>) -> Result<String, String> {
        let mut candidates: Vec<String> = match paths {
            Some(paths) => paths
                .iter()
                .filter(|rel| crate::journal::is_listed_path(rel))
                .cloned()
                .collect(),
            None => {
                let listed = list_sources(&self.root)?;
                let mut all: Vec<String> = Vec::new();
                let present: std::collections::BTreeSet<&str> =
                    listed.iter().map(|file| file.rel.as_str()).collect();
                let state = lock(&self.state);
                for file in &listed {
                    let same = state.bases.get(&file.rel).is_some_and(|base| {
                        base.size == file.size
                            && base.modified.is_some()
                            && base.modified == file.modified
                    });
                    if !same {
                        all.push(file.rel.clone());
                    }
                }
                all.extend(
                    state
                        .bases
                        .keys()
                        .filter(|rel| !present.contains(rel.as_str()))
                        .cloned(),
                );
                all
            }
        };
        candidates.sort();
        candidates.dedup();
        let mut files = Vec::new();
        let mut budget = POLL_TEXT_LIMIT;
        let mut more = 0usize;
        for rel in candidates {
            let now = match self.now(&rel) {
                Ok(now) => now,
                Err(_) => {
                    files.push(Value::object([
                        ("path", Value::str(&rel)),
                        ("hash", Value::Null),
                        ("unread", Value::Bool(true)),
                    ]));
                    continue;
                }
            };
            let mut state = lock(&self.state);
            let in_flight = state
                .pending
                .values()
                .any(|write| write.rel == rel && Some(&write.hash) == now.hash.as_ref());
            let base = state.bases.get(&rel).cloned();
            if base.as_ref().map(|base| &base.hash) == now.hash.as_ref() {
                // The same bytes under a new time: the fast path's metadata is renewed.
                if let Some(base) = state.bases.get_mut(&rel) {
                    base.size = now.size;
                    base.modified = now.modified;
                }
                continue;
            }
            drop(state);
            if in_flight {
                continue;
            }
            let size = base.as_ref().map_or(0, |base| base.bytes.len())
                + now.bytes.as_ref().map_or(0, Vec::len);
            let text = |bytes: Option<&[u8]>| match bytes {
                None => Some(Value::Null),
                Some(bytes) => std::str::from_utf8(bytes).ok().map(Value::str),
            };
            let base_text = text(base.as_ref().map(|base| base.bytes.as_slice()));
            let disk_text = text(now.bytes.as_deref());
            let hash = now.hash.clone().map_or(Value::Null, Value::Str);
            match (base_text, disk_text) {
                (Some(base_text), Some(disk_text)) if size <= budget => {
                    budget -= size;
                    files.push(Value::object([
                        ("path", Value::str(&rel)),
                        ("hash", hash),
                        ("base", base_text),
                        ("disk", disk_text),
                    ]));
                }
                (Some(_), Some(_)) => {
                    more += 1;
                    files.push(Value::object([
                        ("path", Value::str(&rel)),
                        ("hash", hash),
                        ("unread", Value::Bool(true)),
                    ]));
                }
                _ => files.push(Value::object([
                    ("path", Value::str(&rel)),
                    ("hash", hash),
                    ("unread", Value::Bool(true)),
                ])),
            }
        }
        Ok(json::render(&Value::object([
            (
                "readOnly",
                self.read_only.as_deref().map_or(Value::Null, Value::str),
            ),
            ("files", Value::Array(files)),
            ("more", Value::count(more)),
        ])))
    }

    /// `sourcesRebase` (K.8): the image took in the file `rel` as it holds the bytes of `hash`
    /// (`absent` for no file): when the file holds them still, they are its base — and `true` is
    /// answered —; when it changed again meanwhile nothing is done and `false` answered, so that
    /// the next poll shows it.
    pub fn rebase(&self, rel: &str, hash: &str) -> Result<bool, String> {
        if !crate::journal::is_listed_path(rel) {
            return Err(format!("{rel:?} is no Tonel file of a package"));
        }
        let now = self.now(rel)?;
        let mut state = lock(&self.state);
        match (now.bytes, now.hash) {
            (None, None) if hash == ABSENT => {
                state.bases.remove(rel);
                Ok(true)
            }
            (Some(bytes), Some(now_hash)) if now_hash == hash => {
                state.bases.insert(
                    rel.to_string(),
                    Base {
                        hash: now_hash,
                        bytes: Arc::new(bytes),
                        size: now.size,
                        modified: now.modified,
                    },
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

fn base_of(bytes: Vec<u8>, file: &Listed) -> Base {
    Base {
        hash: hex(&sha256(&bytes)),
        bytes: Arc::new(bytes),
        size: file.size,
        modified: file.modified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("manytalk-sources-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("Shapes")).unwrap();
            Scratch(dir)
        }

        fn file(&self, rel: &str) -> PathBuf {
            self.0.canonicalize().unwrap().join(rel)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(sources: &Sources, path: &Path, text: &str) -> Result<(), String> {
        let token = sources.write_starting(path, text.as_bytes())?;
        fs::write(path, text).unwrap();
        if let Some(token) = token {
            sources.write_ended(token, true);
        }
        Ok(())
    }

    fn parse(text: &str) -> Value {
        json::parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn a_write_over_a_file_changed_on_disk_is_refused_and_its_own_writes_go_on() {
        let scratch = Scratch::new("compare");
        let shape = scratch.file("Shapes/Shape.class.st");
        fs::write(&shape, "Class { #name : #Shape }\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        // The image's own writes: the base follows them.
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
        // A failed write keeps the old base.
        let token = sources.write_starting(&circle, b"w");
        assert!(token.is_err());
    }

    #[test]
    fn the_poll_lists_what_differs_with_both_texts_and_a_rebase_takes_the_file_in() {
        let scratch = Scratch::new("poll");
        let shape = scratch.file("Shapes/Shape.class.st");
        let package = scratch.file("Shapes/package.st");
        fs::write(&shape, "one\n").unwrap();
        fs::write(&package, "Package { #name : #Shapes }\n").unwrap();
        let sources = Sources::take(&scratch.0, None).unwrap();
        let quiet = parse(&sources.diverged(None).unwrap());
        assert_eq!(quiet.get("files").and_then(Value::as_array), Some(&[][..]));
        assert_eq!(quiet.get("readOnly"), Some(&Value::Null));
        fs::write(&shape, "two\n").unwrap();
        let circle = scratch.file("Shapes/Circle.class.st");
        fs::write(&circle, "circle\n").unwrap();
        let answer = parse(&sources.diverged(None).unwrap());
        let files = answer.get("files").and_then(Value::as_array).unwrap();
        assert_eq!(files.len(), 2, "{answer:?}");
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
        let added = by_path("Shapes/Circle.class.st");
        assert_eq!(added.get("base"), Some(&Value::Null));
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
        let answer = parse(
            &sources
                .diverged(Some(&["Shapes/package.st".to_string()]))
                .unwrap(),
        );
        let files = answer.get("files").and_then(Value::as_array).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].get("hash"), Some(&Value::Null));
        assert_eq!(files[0].get("disk"), Some(&Value::Null));
        assert!(sources.rebase("Shapes/package.st", ABSENT).unwrap());
        assert!(sources.rebase("../x.st", ABSENT).is_err());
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
        let answer = parse(&sources.diverged(Some(&[])).unwrap());
        assert_eq!(
            answer.get("readOnly").and_then(Value::as_str),
            Some("process 7 (manytalk mcp)")
        );
    }
}
