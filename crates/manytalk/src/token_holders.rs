//! The holders of token files (ADR-035 D.3; slice WS-K53): which process a token file is of, told
//! after that process ended however it ended.
//!
//! A clean stop, `SIGINT`, `SIGTERM`, `SIGHUP` and a Windows console's events remove the token
//! files a server wrote (slices WS-MC3b, WS-K38 and WS-MC4). `SIGKILL`, a crash and a console host
//! that ends without its close event left them, each holding a token no server accepts any more —
//! `manytalk mcp header --port <n>` handed a client that dead token, for whatever then listened on
//! the port. So every token file the commands write — `serve`'s `--token-file` and MCP token's
//! file, `manytalk mcp --web-port`'s `--token-file` — gets a **holder record** in the default token
//! directory (`~/.manytalk/tokens/`, [`crate::mcp::tokens_dir`]):
//!
//! - `<pid>-<nonce>.held`, which the writing process locks with the operating system's lock on the
//!   file (`File::try_lock`: `flock` on POSIX, `LockFileEx` on Windows) and holds for as long as it
//!   holds the token file — made as `<pid>-<nonce>.taking`, locked, and only then renamed, so
//!   that no sweep meets it unlocked (the slice review's item 1; a sweep leaves a young `.taking`
//!   alone). The system releases the lock with the process, whether it stopped,
//!   crashed or was killed, so a lock that can be taken is a holder that is gone. A reused pid is
//!   never taken for the holder: the lock, not the pid, says it, and a process that took the dead
//!   one's pid holds no lock on its record. This is the project's lock's own means (C.3; slice
//!   WS-K35), and needs no foreign function.
//! - `<pid>-<nonce>.holder` beside it, a few lines of text: the pid (for the notes alone), the
//!   token file's kind, its identity ([`identity`]) and its absolute path. On Windows the locked
//!   file cannot be read by another process, hence the two files (as the project's lock's
//!   `mcp.held` beside `mcp.lock`).
//!
//! Both are created afresh for their user alone (mode 0600 in a directory made 0700 on POSIX; on
//! Windows the profile's owner-only ACL, as the token files', slice WS-MC4). A record names no
//! token.
//!
//! **The sweep** ([`sweep`]) runs at every `manytalk serve` start, every `manytalk mcp` start with
//! `--web-port`, in `manytalk mcp header`, and before every token file is written: each record
//! whose lock it can take is a dead holder's, whose token file it removes — only while that file
//! is still the one written (the same identity, a regular file holding what manytalk writes), so
//! that a later server's file at the same path stays — and then the record. A live holder's lock
//! refuses it, and its files stay. A token file of the directory that no live record names —
//! written by manytalk 0.7.0 or earlier, or by a process that could not record itself — has a
//! holder that cannot be told: it is left as it is, and the starts name it on standard error. A
//! file is never removed for its pid alone. A sweep leaves this process's own records alone, and
//! trusts only what it checked (the slice review's nits 2 and 3): a directory others may not write
//! into, regular files opened without following a link, and on POSIX records of the directory's
//! owner alone.

use std::fs::{File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use crate::mcp::Written;

/// The suffix of a holder's lock file.
const HELD_SUFFIX: &str = ".held";

/// The suffix of a lock file being taken (the slice review's item 1): made under this name, locked,
/// and only then renamed to [`HELD_SUFFIX`], so that no sweep ever meets a `.held` file before its
/// writer locked it. A sweep leaves a young one alone.
const TAKING_SUFFIX: &str = ".taking";

/// How old an unlocked `.taking` file must be before a sweep takes it for a writer that ended
/// between its lock and its rename: a writer locks it at once.
const TAKING_STALE: Duration = Duration::from_secs(60);

/// The suffix of a holder's record.
const RECORD_SUFFIX: &str = ".holder";

/// A record's first line, its format's name and version.
const RECORD_HEADER: &str = "manytalk token holder 1";

/// The most of a record a sweep reads.
const RECORD_LIMIT: u64 = 64 * 1024;

/// The records this process holds, by name (`<pid>-<nonce>`), which its own sweeps leave alone (the
/// slice review's nit 2): that its own lock refuses them is std's lock per open file, which a
/// network file system may not keep.
static OWN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The records this process holds.
fn own_records() -> std::sync::MutexGuard<'static, Vec<String>> {
    OWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The directory of the holder records: the default token directory, `~/.manytalk/tokens/`
/// ([`crate::mcp::tokens_dir`]); `None` without a home directory, where no holder is recorded.
pub(crate) fn records_dir() -> Option<PathBuf> {
    crate::mcp::tokens_dir()
}

/// Whether `dir` may hold records (the slice review's nit 3): a directory, not a link, and on
/// POSIX one no other user may write into — mode without group or other write —, as the one the
/// command makes (0700); a directory that already existed is held to it too. On Windows the
/// profile's ACL decides, as for the token files.
fn trusted_dir(dir: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.file_type().is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o022 == 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// The word a record names a kind of token file by.
fn kind_word(kind: Written) -> &'static str {
    match kind {
        Written::TokenFile => "page",
        Written::McpToken => "mcp",
        Written::Trace => "trace",
    }
}

/// The kind a record's word names.
fn kind_of(word: &str) -> Option<Written> {
    match word {
        "page" => Some(Written::TokenFile),
        "mcp" => Some(Written::McpToken),
        _ => None,
    }
}

/// The identity of the regular file at `path` (not a link): [`identity_of`] its metadata; `None`
/// for anything else, or where it cannot be read.
pub(crate) fn identity(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    meta.file_type()
        .is_file()
        .then(|| identity_of(&meta))
        .flatten()
}

/// A file's identity: its device, inode, modification time and length on POSIX — a file system
/// may give a new file the inode a removed one had —; on Windows its creation and last-write times
/// and its length (std offers no file index there yet, and NTFS may give a file made again under a
/// removed one's name its creation time); `None` elsewhere.
fn identity_of(meta: &Metadata) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(format!(
            "{}:{}:{}.{:09}:{}",
            meta.dev(),
            meta.ino(),
            meta.mtime(),
            meta.mtime_nsec(),
            meta.len()
        ))
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Some(format!(
            "{}:{}:{}",
            meta.creation_time(),
            meta.last_write_time(),
            meta.file_size()
        ))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = meta;
        None
    }
}

/// The regular file at `path` opened without following a link (the slice review's nit 3): the path
/// must name a regular file, and the file opened must be that one — so a link or a FIFO put there
/// meanwhile is refused, never read. Opened for reading and writing, which on POSIX does not wait
/// for a writer as a reading open of a FIFO would; nothing is written.
fn open_regular(path: &Path) -> Option<(File, Metadata)> {
    let before = std::fs::symlink_metadata(path).ok()?;
    if !before.file_type().is_file() {
        return None;
    }
    let file = File::options().read(true).write(true).open(path).ok()?;
    let after = file.metadata().ok()?;
    (after.file_type().is_file() && identity_of(&after) == identity_of(&before))
        .then_some((file, after))
}

/// The first bytes of `file`, at most `limit`.
fn head_of(file: &mut File, limit: u64) -> Option<Vec<u8>> {
    let mut head = Vec::new();
    file.take(limit).read_to_end(&mut head).ok()?;
    Some(head)
}

/// The record of this process as the holder of one token file: its lock file, locked for as long
/// as this value lives, and its record (the module documentation). Dropped without
/// [`remove`](Self::remove), its lock goes and its files stay, for the next sweep.
#[derive(Debug)]
pub(crate) struct Holder {
    /// `<pid>-<nonce>.held`, kept open for its lock.
    _lock: File,
    /// Its path.
    held_path: PathBuf,
    /// `<pid>-<nonce>.holder`.
    record: PathBuf,
    /// `<pid>-<nonce>`, among this process's own ([`OWN`]) while this value lives.
    name: String,
}

impl Holder {
    /// Records this process in `dir` as the holder of the token file at `path`, written as `kind`
    /// just before; `None` when it cannot — a path that is not UTF-8 or holds a line end, no
    /// identity, no entropy, a directory that cannot be made or that others may write into, a file
    /// that cannot be made, a lock the file system refuses —, and the file's holder then cannot be
    /// told, as of a file 0.7.0 wrote. The lock file is made as `<name>.taking`, locked, the record
    /// written, and only then renamed `<name>.held` (the slice review's item 1).
    pub(crate) fn record(dir: &Path, path: &Path, kind: Written) -> Option<Holder> {
        let path = std::path::absolute(path).ok()?;
        let text = path.to_str().filter(|text| !text.contains(['\n', '\r']))?;
        let identity = identity(&path)?;
        if std::fs::symlink_metadata(dir).is_ok() && !trusted_dir(dir) {
            return None;
        }
        let nonce = mt_net::entropy::session_token().ok()?;
        let name = format!("{}-{}", std::process::id(), &nonce[..16]);
        let taking = dir.join(format!("{name}{TAKING_SUFFIX}"));
        let held_path = dir.join(format!("{name}{HELD_SUFFIX}"));
        let record = dir.join(format!("{name}{RECORD_SUFFIX}"));
        let held = crate::mcp::create_private_file(&taking, "the token file's holder").ok()?;
        #[cfg(test)]
        tests::BEFORE_LOCK.with(|hook| {
            if let Some(hook) = hook.borrow().as_ref() {
                hook();
            }
        });
        let undo = |held: File| {
            drop(held);
            let _ = std::fs::remove_file(&record);
            let _ = std::fs::remove_file(&taking);
            None
        };
        if !trusted_dir(dir) || held.try_lock().is_err() {
            return undo(held);
        }
        let body = format!(
            "{RECORD_HEADER}\npid {}\nfile {} {identity} {text}",
            std::process::id(),
            kind_word(kind)
        );
        if crate::mcp::write_private_line(&record, "the token file's holder", &body).is_err()
            || std::fs::rename(&taking, &held_path).is_err()
        {
            return undo(held);
        }
        own_records().push(name.clone());
        Some(Holder {
            _lock: held,
            held_path,
            record,
            name,
        })
    }

    /// The record's path.
    #[cfg(test)]
    pub(crate) fn record_path(&self) -> &Path {
        &self.record
    }

    /// Removes the record, the holder's part of its stop once its token file is removed: the
    /// record first, then the lock file while it is still locked; the lock then goes with the
    /// handle. A sweep that meets the lock file without its record removes it.
    pub(crate) fn remove(self) {
        let _ = std::fs::remove_file(&self.record);
        let _ = std::fs::remove_file(&self.held_path);
    }
}

impl Drop for Holder {
    /// The record is no longer this process's own; its handle, and with it the lock, goes after.
    fn drop(&mut self) {
        own_records().retain(|name| name != &self.name);
    }
}

/// One token file a record names.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// Its kind.
    kind: Written,
    /// Its identity when written ([`identity`]).
    identity: String,
    /// Its absolute path.
    path: PathBuf,
}

impl Entry {
    /// Whether the file at the path is still the one written: a regular file, opened without
    /// following a link, of the same identity, holding what manytalk writes as its kind.
    fn still_written(&self) -> bool {
        let Some((mut file, meta)) = open_regular(&self.path) else {
            return false;
        };
        identity_of(&meta).as_deref() == Some(self.identity.as_str())
            && head_of(&mut file, 512)
                .is_some_and(|head| crate::mcp::is_written_as(&head, self.kind))
    }
}

/// A record read back: the pid it names, and its files.
#[derive(Debug, Default, PartialEq, Eq)]
struct Record {
    pid: Option<u32>,
    files: Vec<Entry>,
}

/// Reads the record `text`; a line it does not know is skipped, and so is a record of another
/// format.
fn parse_record(text: &str) -> Record {
    let mut lines = text.lines();
    if lines.next() != Some(RECORD_HEADER) {
        return Record::default();
    }
    let mut record = Record::default();
    for line in lines {
        if let Some(pid) = line.strip_prefix("pid ") {
            record.pid = pid.trim().parse().ok();
        } else if let Some(rest) = line.strip_prefix("file ") {
            let mut parts = rest.splitn(3, ' ');
            let (Some(kind), Some(identity), Some(path)) =
                (parts.next().and_then(kind_of), parts.next(), parts.next())
            else {
                continue;
            };
            let path = PathBuf::from(path);
            if path.is_absolute() && !identity.is_empty() {
                record.files.push(Entry {
                    kind,
                    identity: identity.to_string(),
                    path,
                });
            }
        }
    }
    record
}

/// Reads the record at `path` in the directory whose metadata is `dir`: `None` when it is no
/// regular file, cannot be read, or (on POSIX) is not its directory's owner's alone — another
/// owner, or a mode with group or other bits (the slice review's nit 3).
fn read_record(path: &Path, dir: &Metadata) -> Option<Record> {
    let (mut file, meta) = open_regular(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if meta.uid() != dir.uid() || meta.permissions().mode() & 0o077 != 0 {
            return None;
        }
    }
    #[cfg(not(unix))]
    let _ = (&meta, dir);
    let head = head_of(&mut file, RECORD_LIMIT)?;
    Some(parse_record(&String::from_utf8_lossy(&head)))
}

/// What a sweep did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Swept {
    /// The token files removed, each with the pid its gone holder's record named.
    pub removed: Vec<(PathBuf, Option<u32>)>,
    /// The token files of the directory whose holder cannot be told, left as they are.
    pub untold: Vec<PathBuf>,
}

/// Whether `stem` is a record's name without its suffix: `<pid>-<nonce>`.
fn is_record_stem(stem: &str) -> bool {
    stem.split_once('-').is_some_and(|(pid, nonce)| {
        !pid.is_empty()
            && pid.bytes().all(|b| b.is_ascii_digit())
            && !nonce.is_empty()
            && nonce.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// Whether the file at `path` was last modified [`TAKING_STALE`] ago or longer.
fn is_stale(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age >= TAKING_STALE)
}

/// Sweeps the records directory `dir` (the module documentation): removes the token files of every
/// holder that is gone, each only while it is still the file written, and the holder's record;
/// answers them, and the token files of the directory that no live record names. The records this
/// process holds are left alone, and so is a directory others may write into.
pub(crate) fn sweep(dir: &Path) -> Swept {
    let own = own_records().clone();
    sweep_beside(dir, &own)
}

/// [`sweep`], the records named `own` left alone as this process's own.
fn sweep_beside(dir: &Path, own: &[String]) -> Swept {
    let mut swept = Swept::default();
    let Some(dir_meta) = std::fs::symlink_metadata(dir)
        .ok()
        .filter(|_| trusted_dir(dir))
    else {
        return swept;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return swept;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    let mut held = Vec::new();
    for name in &names {
        let (stem, taking) = if let Some(stem) = name.strip_suffix(HELD_SUFFIX) {
            (stem, false)
        } else if let Some(stem) = name.strip_suffix(TAKING_SUFFIX) {
            (stem, true)
        } else {
            continue;
        };
        if !is_record_stem(stem) {
            continue;
        }
        let lock_path = dir.join(name);
        let record_path = dir.join(format!("{stem}{RECORD_SUFFIX}"));
        let named = |held: &mut Vec<PathBuf>| {
            if let Some(record) = read_record(&record_path, &dir_meta) {
                held.extend(record.files.into_iter().map(|entry| entry.path));
            }
        };
        // This process's own record, or a lock file being taken — young, its writer about to lock
        // it and rename it — is left alone.
        if own.iter().any(|own| own == stem) || (taking && !is_stale(&lock_path)) {
            named(&mut held);
            continue;
        }
        let Some((lock, _)) = open_regular(&lock_path) else {
            continue;
        };
        if lock.try_lock().is_err() {
            // A live holder, or a lock that cannot be told: its files stay.
            named(&mut held);
            continue;
        }
        // The system released the holder's lock: the holder is gone, whatever its pid names now.
        // Its lock is this sweep's until the record is removed, so that two sweeps never act on one
        // record. A record that does not read as its directory owner's names nothing, and stays.
        let Some(record) = read_record(&record_path, &dir_meta) else {
            if std::fs::symlink_metadata(&record_path).is_err() {
                let _ = std::fs::remove_file(&lock_path);
            }
            continue;
        };
        for entry in &record.files {
            if entry.still_written() && std::fs::remove_file(&entry.path).is_ok() {
                swept.removed.push((entry.path.clone(), record.pid));
            }
        }
        let _ = std::fs::remove_file(&record_path);
        let _ = std::fs::remove_file(&lock_path);
        drop(lock);
    }
    for name in &names {
        if name.ends_with(HELD_SUFFIX)
            || name.ends_with(RECORD_SUFFIX)
            || name.ends_with(TAKING_SUFFIX)
        {
            continue;
        }
        let path = dir.join(name);
        let named = swept
            .removed
            .iter()
            .map(|(removed, _)| removed)
            .chain(&held)
            .any(|other| crate::mcp::same_path(other, &path));
        if !named && holds_a_token(&path) {
            swept.untold.push(path);
        }
    }
    swept
}

/// Whether the regular file at `path`, opened without following a link, holds what manytalk writes
/// into a token file: the MCP token, or the page's URL with its token.
fn holds_a_token(path: &Path) -> bool {
    let Some(head) = open_regular(path).and_then(|(mut file, _)| head_of(&mut file, 512)) else {
        return false;
    };
    [Written::McpToken, Written::TokenFile]
        .into_iter()
        .any(|kind| crate::mcp::is_written_as(&head, kind))
}

/// The sweep of a start (`manytalk serve`, `manytalk mcp --web-port`): the default token directory
/// swept, each file removed and each file whose holder cannot be told named on standard error as
/// `command`'s note.
pub(crate) fn sweep_at_start(command: &str) {
    let Some(dir) = records_dir() else {
        return;
    };
    let swept = sweep(&dir);
    for (path, pid) in &swept.removed {
        errln!(
            "manytalk {command}: removed {}, a token file of {} that ended without its stop (killed or crashed)",
            path.display(),
            pid.map_or_else(|| "a server".to_string(), |pid| format!("process {pid}"))
        );
    }
    for path in &swept.untold {
        errln!(
            "manytalk {command}: left {}: which process wrote it cannot be told (manytalk 0.7.0 or earlier); remove it once no server of its port runs",
            path.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh scratch directory, its user's alone (0700 on POSIX, whatever the umask).
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("manytalk-holders-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        private_dir(&dir);
        dir
    }

    /// `dir` made, its user's alone on POSIX.
    fn private_dir(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
    }

    const TOKEN_A: &str = "0123456789abcdef0123456789abcdef";
    const TOKEN_B: &str = "fedcba9876543210fedcba9876543210";

    /// A record as a holder that is gone leaves it: its lock file unlocked, its pid `pid`.
    fn dead_record(dir: &Path, pid: u32, file: &Path, kind: Written) {
        dead_record_as(dir, pid, file, kind, HELD_SUFFIX);
    }

    /// [`dead_record`] with its lock file under `suffix` (`.held`, or `.taking` of a writer that
    /// ended before its rename), the record made 0600 as the command makes it.
    fn dead_record_as(dir: &Path, pid: u32, file: &Path, kind: Written, suffix: &str) {
        let stem = format!("{pid}-00112233aabbccdd");
        std::fs::write(dir.join(format!("{stem}{suffix}")), "").unwrap();
        let record = dir.join(format!("{stem}{RECORD_SUFFIX}"));
        crate::mcp::write_private_line(
            &record,
            "a test's record",
            &format!(
                "{RECORD_HEADER}\npid {pid}\nfile {} {} {}",
                kind_word(kind),
                identity(file).unwrap(),
                std::path::absolute(file).unwrap().display()
            ),
        )
        .unwrap();
    }

    #[test]
    fn a_record_reads_back_and_a_foreign_one_names_nothing() {
        // An absolute path on the system at hand, with a space in its name.
        let path = std::path::absolute(std::env::temp_dir().join("a b.token")).unwrap();
        let text = format!(
            "{RECORD_HEADER}\npid 42\nfile mcp 1:2 {}\nfile odd 1:2 {}\nfile page 3:4 rel\n",
            path.display(),
            path.display()
        );
        let record = parse_record(&text);
        assert_eq!(record.pid, Some(42));
        assert_eq!(
            record.files,
            vec![Entry {
                kind: Written::McpToken,
                identity: "1:2".to_string(),
                path,
            }]
        );
        assert_eq!(parse_record("pid 42\nfile mcp 1:2 /x\n"), Record::default());
        assert!(is_record_stem("12-00ff") && !is_record_stem("12") && !is_record_stem("x-00"));
    }

    /// WS-K53: a live holder's file survives a sweep; once the holder is gone — its lock released,
    /// as the system releases it with a killed process — the sweep removes the file and the record.
    #[test]
    fn a_live_holders_file_stays_and_a_gone_holders_goes() {
        let dir = scratch("live");
        let records = dir.join("tokens");
        let file = records.join("8796.mcp.token");
        let written = crate::mcp::OwnFile::write_held(
            &file,
            "--mcp-token-file",
            TOKEN_A,
            Written::McpToken,
            Some(&records),
        )
        .unwrap();
        let record = written.holder_record().unwrap().to_path_buf();
        let stem = record.file_stem().unwrap().to_str().unwrap().to_string();
        assert!(
            own_records().contains(&stem),
            "the record is this process's own"
        );
        assert_eq!(sweep(&records), Swept::default());
        assert!(file.exists() && record.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for path in [&record, &record.with_extension("held")] {
                let mode = std::fs::metadata(path).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{}", path.display());
            }
        }
        // The holder gone without its stop: its lock released with the handle, the files left.
        // The system releases it with the last descriptor of the open file, and a process another
        // test spawns meanwhile holds a copy of every descriptor from its fork to its exec: a sweep
        // in that moment finds the lock held, and the next one takes it.
        drop(written);
        assert!(!own_records().contains(&stem));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let swept = loop {
            let swept = sweep(&records);
            if !swept.removed.is_empty() || std::time::Instant::now() >= deadline {
                break swept;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(
            swept.removed,
            vec![(
                std::path::absolute(&file).unwrap(),
                Some(std::process::id())
            )]
        );
        assert!(!file.exists() && !record.exists());
        assert_eq!(std::fs::read_dir(&records).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// WS-K53: a record naming a live process — a reused pid, here this test's own — whose lock is
    /// free is a gone holder's: the pid tells nothing.
    #[test]
    fn a_reused_pid_is_not_taken_for_the_holder() {
        let dir = scratch("reused");
        let file = dir.join("8797.mcp.token");
        std::fs::write(&file, format!("{TOKEN_A}\n")).unwrap();
        dead_record(&dir, std::process::id(), &file, Written::McpToken);
        let swept = sweep(&dir);
        assert_eq!(swept.removed.len(), 1, "{swept:?}");
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// WS-K53: a gone holder's record whose path a later server wrote again — another file there —
    /// removes the record alone, and that file, which no live record names here, is left and named
    /// as a file nothing records is; a file that is no token is neither.
    #[test]
    fn a_later_file_at_the_path_stays_and_an_untold_one_is_named() {
        let dir = scratch("later");
        let file = dir.join("page.url");
        std::fs::write(&file, format!("http://127.0.0.1:1/?token={TOKEN_A}\n")).unwrap();
        dead_record(&dir, 1, &file, Written::TokenFile);
        std::fs::remove_file(&file).unwrap();
        let mut replaced = File::create_new(&file).unwrap();
        std::io::Write::write_all(
            &mut replaced,
            format!("http://127.0.0.1:8798/?token={TOKEN_B}\n").as_bytes(),
        )
        .unwrap();
        drop(replaced);
        let old = dir.join("8799.mcp.token");
        std::fs::write(&old, format!("{TOKEN_A}\n")).unwrap();
        std::fs::write(dir.join("notes.txt"), "mine\n").unwrap();
        let swept = sweep(&dir);
        assert!(swept.removed.is_empty(), "{swept:?}");
        assert_eq!(swept.untold, vec![old.clone(), file.clone()]);
        assert!(old.exists() && file.exists());
        assert!(dir.join("notes.txt").exists());
        assert!(
            !dir.join(format!("1-00112233aabbccdd{RECORD_SUFFIX}"))
                .exists()
        );
        assert!(
            !dir.join(format!("1-00112233aabbccdd{HELD_SUFFIX}"))
                .exists()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// WS-K53: a gone holder's file that is no longer what manytalk writes stays.
    #[test]
    fn a_file_changed_since_is_left() {
        let dir = scratch("changed");
        let file = dir.join("page.url");
        // The record names the file as it is now — its identity matching —, whose content is no
        // longer what manytalk writes: written over in place by hand, say.
        std::fs::write(&file, "my own notes now\n").unwrap();
        dead_record(&dir, 1, &file, Written::TokenFile);
        let swept = sweep(&dir);
        assert!(swept.removed.is_empty(), "{swept:?}");
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    thread_local! {
        /// What a test runs in [`Holder::record`] between making the lock file and locking it.
        pub(super) static BEFORE_LOCK: std::cell::RefCell<Option<Box<dyn Fn()>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// The slice review's item 1: a sweep of another process that comes between the making of a
    /// writer's lock file and its lock — another start, or `manytalk mcp header` — never takes the
    /// record: the lock file is made as `.taking`, locked, and only then renamed `.held`. The
    /// writer's record is live after it, and its token file named.
    #[test]
    fn a_sweep_racing_a_start_never_takes_its_record() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let dir = scratch("race");
        let file = dir.join("8796.mcp.token");
        std::fs::write(&file, format!("{TOKEN_A}\n")).unwrap();
        let between = Rc::new(RefCell::new(None));
        {
            let (between, dir) = (Rc::clone(&between), dir.clone());
            BEFORE_LOCK.with(|hook| {
                *hook.borrow_mut() = Some(Box::new(move || {
                    let names: Vec<_> = std::fs::read_dir(&dir)
                        .unwrap()
                        .flatten()
                        .map(|entry| entry.file_name())
                        .collect();
                    *between.borrow_mut() = Some((names.len(), sweep_as_another_process(&dir)));
                }));
            });
        }
        let holder = Holder::record(&dir, &file, Written::McpToken);
        BEFORE_LOCK.with(|hook| *hook.borrow_mut() = None);
        let holder = holder.expect("recorded");
        let (seen, swept) = between.borrow_mut().take().expect("the sweep came between");
        assert_eq!(seen, 2, "the token file and the lock file being taken");
        assert_eq!(swept.removed, Vec::new());
        let probe = File::options()
            .read(true)
            .write(true)
            .open(&holder.held_path)
            .expect("the lock file is there");
        assert!(
            matches!(probe.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
            "the lock file is its writer's"
        );
        assert_eq!(sweep_as_another_process(&dir), Swept::default());
        drop(probe);
        holder.remove();
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// [`sweep`] as another process runs it, this process's own records not left alone.
    fn sweep_as_another_process(dir: &Path) -> Swept {
        sweep_beside(dir, &[])
    }

    /// The slice review's item 1: a young `.taking` lock file — its writer about to lock it — is
    /// left alone, even unlocked; one stale and unlocked is a writer's that ended before its
    /// rename, whose token file goes with its record.
    #[test]
    fn a_young_lock_file_being_taken_stays_and_a_stale_one_goes() {
        let dir = scratch("taking");
        let file = dir.join("8796.mcp.token");
        std::fs::write(&file, format!("{TOKEN_A}\n")).unwrap();
        dead_record_as(&dir, 1, &file, Written::McpToken, TAKING_SUFFIX);
        let taking = dir.join(format!("1-00112233aabbccdd{TAKING_SUFFIX}"));
        assert_eq!(sweep(&dir), Swept::default());
        assert!(taking.exists() && file.exists());
        File::options()
            .write(true)
            .open(&taking)
            .unwrap()
            .set_modified(SystemTime::now() - 2 * TAKING_STALE)
            .unwrap();
        let swept = sweep(&dir);
        assert_eq!(swept.removed.len(), 1, "{swept:?}");
        assert!(!taking.exists() && !file.exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The slice review's nit 3: a record others could have written — another mode, here 0644 —
    /// names nothing; a FIFO where a record, a lock file or a token file would be is never opened
    /// for reading (a reading open would wait); a directory others may write into is neither swept
    /// nor recorded in.
    #[cfg(unix)]
    #[test]
    fn what_a_sweep_reads_is_checked() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("checked");
        let file = dir.join("8797.mcp.token");
        std::fs::write(&file, format!("{TOKEN_A}\n")).unwrap();
        dead_record(&dir, 1, &file, Written::McpToken);
        let record = dir.join(format!("1-00112233aabbccdd{RECORD_SUFFIX}"));
        std::fs::set_permissions(&record, std::fs::Permissions::from_mode(0o644)).unwrap();
        let swept = sweep(&dir);
        assert!(swept.removed.is_empty() && file.exists(), "{swept:?}");
        std::fs::remove_file(&record).unwrap();
        std::fs::remove_file(dir.join(format!("1-00112233aabbccdd{HELD_SUFFIX}"))).unwrap();
        for name in ["2-00ff.held", "3-00ff.holder", "8798.mcp.token"] {
            let made = std::process::Command::new("/usr/bin/mkfifo")
                .arg(dir.join(name))
                .status()
                .unwrap();
            assert!(made.success());
        }
        std::fs::write(dir.join("3-00ff.held"), "").unwrap();
        let swept = sweep(&dir);
        assert_eq!(swept.untold, vec![file.clone()], "{swept:?}");
        let _ = std::fs::remove_dir_all(&dir);

        let open = scratch("open-dir");
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
        let file = open.join("8799.mcp.token");
        std::fs::write(&file, format!("{TOKEN_A}\n")).unwrap();
        assert!(Holder::record(&open, &file, Written::McpToken).is_none());
        dead_record(&open, 1, &file, Written::McpToken);
        assert_eq!(sweep(&open), Swept::default());
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&open);
    }
}
