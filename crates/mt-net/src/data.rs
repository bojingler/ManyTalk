//! The data directory (ADR-T01 F row H5; slice tessera-hood-data, on the branch TESSERA): the files
//! a process may read and write inside the one directory its host grants it — `manytalk run
//! --data-dir <dir>`, and under `manytalk test` a scratch directory of the run's own —, for
//! TESSERA's file store: its Raft log, its term-and-vote record and its checkpoints, every read
//! verified by the store and a torn tail cut on open (TESSERA §2.1, §7.3).
//!
//! # The paths
//!
//! The image names a file or a directory by a path relative to the data directory
//! ([`DataPath::parse`]): one to [`MAX_COMPONENTS`] components joined by `/`, each of one to
//! [`MAX_NAME_BYTES`] bytes of ASCII letters, digits, `.`, `_` and `-`, and neither `.` nor `..`;
//! the empty path names the data directory itself, which only a listing takes. Anything else — an
//! absolute path, a way up, an empty component, a fifth component, another character — is refused
//! before any I/O, and on Windows also a name whose part before its first `.` is one of the device
//! names Windows reserves (`CON`, `NUL`, …; [`crate::sources::is_windows_device_name`], ADR-024
//! B.5). The bound on a name leaves room for the temporary file of a replace beside it.
//!
//! # Confinement
//!
//! The host canonicalises the directory once, when it grants it, and every operation starts from
//! that path ([`DataOperation::root`]). A component is a plain name, so a path could leave the
//! directory only through a link: every component that exists is looked at without following it
//! (`symlink_metadata`), and a symbolic link — on Windows a junction too, which the standard
//! library reports as one — is refused wherever it stands on the path, whether it leads out or
//! not, as is a file where a directory belongs or a directory where the file belongs. A program
//! that swaps a directory of the path for a link between that look and the operation is outside
//! the model: the image cannot make a link, and a local program that may write into the directory
//! may write its files anyway.
//!
//! # The operations
//!
//! | Kind | Primitive | Answer ([`Outcome`]) |
//! |---|---|---|
//! | [`DataKind::Append`] | `dataAppend` | the file's size after it, [`Outcome::DataWritten`]; the file and its directories made when missing; with `sync`, `sync_data` before it answers, and a file it made has its directory entries synced too |
//! | [`DataKind::Read`] | `dataRead` | at most `count` bytes from `offset` (0-based), [`Outcome::FileContents`], shorter at the end of the file and empty past it; `count` at most [`MAX_READ_BYTES`]; a missing file fails |
//! | [`DataKind::Size`] | `dataSize` | [`Outcome::DataSize`]: the file's size, or `None` when it does not exist |
//! | [`DataKind::List`] | `dataList` | [`Outcome::DataEntries`]: the names in the directory with whether each is a directory, sorted bytewise; a missing directory has none; a name the rules refuse, a link or another kind of entry is left out |
//! | [`DataKind::Delete`] | `dataDelete` | [`Outcome::DataDeleted`]: whether a file was there to remove; a missing one is no error |
//! | [`DataKind::Replace`] | `dataReplace` | [`Outcome::DataWritten`], the bytes written: a temporary file beside the target (`.<name>.replacing-<pid>-<n>`, created exclusively), `sync_all`, a rename over the target, then the directory synced, so that after a crash the file is the old one or the new one, whole |
//! | [`DataKind::Truncate`] | `dataTruncate` | [`Outcome::DataWritten`], the new size: the file shortened and synced (`sync_data`); a size beyond its end fails, a missing file too |
//!
//! A directory is synced by opening it and syncing that handle, on Unix. On Windows `File::open`
//! opens no directory (it would need the backup-semantics flag), and NTFS journals its metadata, so
//! there the step is left out. A temporary
//! file a crash left behind is listed under its name, which the rules admit, so that the store can
//! delete it. Error messages name no path (SECURITY.md).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{NetError, NetErrorKind};
use crate::pool::{MAX_FILE_BYTES, Outcome, rename_over};
use crate::sources::is_windows_device_name;

/// The most components a data path has.
pub const MAX_COMPONENTS: usize = 4;

/// The longest name of a component, in bytes: with the temporary file's prefix and suffix
/// (`.<name>.replacing-<pid>-<n>`) it stays within the 255 bytes a file name may have.
pub const MAX_NAME_BYTES: usize = 128;

/// The most bytes one read answers (`dataRead`): the bound of `fileRead`'s whole file, so that a
/// read never holds more of the heap than one of those; a larger file is read in parts.
pub const MAX_READ_BYTES: usize = MAX_FILE_BYTES;

/// A refusal of the rules: an invalid argument that names no path.
fn refused(reason: &str) -> NetError {
    NetError::new(
        NetErrorKind::InvalidArgument,
        format!("the data path is refused: {reason}"),
    )
}

/// The failure of an operation on a file that does not exist.
fn missing() -> NetError {
    NetError::new(
        NetErrorKind::Io(io::ErrorKind::NotFound),
        "the data file does not exist",
    )
}

/// Whether `name` may be a component of a data path: one to [`MAX_NAME_BYTES`] bytes of ASCII
/// letters, digits, `.`, `_` and `-`, and neither `.` nor `..`.
pub fn is_data_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A path inside the data directory, its components checked ([`DataPath::parse`]); no component
/// names the data directory itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataPath {
    names: Vec<String>,
}

impl DataPath {
    /// The path the image names, `/` between its components, under the rules of this module; the
    /// empty text is the data directory itself.
    pub fn parse(text: &str) -> Result<Self, NetError> {
        if text.is_empty() {
            return Ok(Self::default());
        }
        let names: Vec<&str> = text.split('/').collect();
        if names.len() > MAX_COMPONENTS {
            return Err(refused("it has more than four components"));
        }
        for name in &names {
            if !is_data_name(name) {
                return Err(refused(
                    "a component is empty, `.` or `..`, longer than 128 bytes, or holds a character other than A-Z, a-z, 0-9, `.`, `_` and `-`",
                ));
            }
            if cfg!(windows) && is_windows_device_name(name.split('.').next().unwrap_or(name)) {
                return Err(refused("a component is one of Windows' device names"));
            }
        }
        Ok(Self {
            names: names.into_iter().map(str::to_string).collect(),
        })
    }

    /// Whether the path names the data directory itself.
    pub fn is_root(&self) -> bool {
        self.names.is_empty()
    }

    /// The components, outermost first.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The path under `root`.
    pub fn under(&self, root: &Path) -> PathBuf {
        let mut path = root.to_path_buf();
        for name in &self.names {
            path.push(name);
        }
        path
    }
}

/// What a data operation does; each kind is one primitive (`mt_net::PRIMITIVES`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataKind {
    /// `dataAppend`: append `bytes`, making the file and its directories when missing.
    Append {
        /// The bytes to append.
        bytes: Vec<u8>,
        /// `sync_data` before the operation answers (and the new entries' directories synced).
        sync: bool,
    },
    /// `dataRead`: at most `count` bytes from `offset`.
    Read {
        /// The first byte's offset, 0-based.
        offset: u64,
        /// The most bytes answered, at most [`MAX_READ_BYTES`].
        count: usize,
    },
    /// `dataSize`: the file's size, or none.
    Size,
    /// `dataList`: the directory's entries.
    List,
    /// `dataDelete`: remove the file.
    Delete,
    /// `dataReplace`: replace the whole file atomically, making its directories when missing.
    Replace {
        /// The new contents.
        bytes: Vec<u8>,
    },
    /// `dataTruncate`: shorten the file to `size` bytes.
    Truncate {
        /// The new size, at most the file's.
        size: u64,
    },
}

impl DataKind {
    /// The selector of the primitive this kind implements.
    pub const fn primitive_name(&self) -> &'static str {
        match self {
            Self::Append { .. } => "dataAppend",
            Self::Read { .. } => "dataRead",
            Self::Size => "dataSize",
            Self::List => "dataList",
            Self::Delete => "dataDelete",
            Self::Replace { .. } => "dataReplace",
            Self::Truncate { .. } => "dataTruncate",
        }
    }
}

/// One operation on the data directory ([`crate::Operation::Data`]): the granted directory, the
/// path inside it and what to do; [`DataOperation::new`] checks the arguments before any I/O.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataOperation {
    /// The data directory, canonical, as the host granted it.
    pub root: PathBuf,
    /// The file or directory inside it.
    pub path: DataPath,
    /// What to do.
    pub kind: DataKind,
}

impl DataOperation {
    /// The operation, its arguments checked: only a listing names the data directory itself, and
    /// a read answers at most [`MAX_READ_BYTES`].
    pub fn new(root: PathBuf, path: DataPath, kind: DataKind) -> Result<Self, NetError> {
        if path.is_root() && kind != DataKind::List {
            return Err(refused("it names the data directory, not a file"));
        }
        if let DataKind::Read { count, .. } = kind
            && count > MAX_READ_BYTES
        {
            return Err(NetError::new(
                NetErrorKind::InvalidArgument,
                format!("a data read answers at most {MAX_READ_BYTES} bytes"),
            ));
        }
        Ok(Self { root, path, kind })
    }

    /// The selector of the primitive this operation implements.
    pub const fn primitive_name(&self) -> &'static str {
        self.kind.primitive_name()
    }
}

/// Executes `operation` (a pool thread's work, [`crate::ServicePool`]).
pub fn execute(operation: &DataOperation) -> Result<Outcome, NetError> {
    let root = operation.root.as_path();
    let names = operation.path.names();
    if let DataKind::List = operation.kind {
        return list(root, names);
    }
    let Some((name, directories)) = names.split_last() else {
        return Err(refused("it names the data directory, not a file"));
    };
    match &operation.kind {
        DataKind::Append { bytes, sync } => append(root, directories, name, bytes, *sync),
        DataKind::Read { offset, count } => read(root, directories, name, *offset, *count),
        DataKind::Size => size(root, directories, name),
        DataKind::Delete => delete(root, directories, name),
        DataKind::Replace { bytes } => replace(root, directories, name, bytes),
        DataKind::Truncate { size } => truncate(root, directories, name, *size),
        DataKind::List => list(root, names),
    }
}

/// Refuses an entry on the way to a file that is no directory: a symbolic link (followed by
/// nothing here) or a file.
fn check_directory(meta: &fs::Metadata) -> Result<(), NetError> {
    if meta.file_type().is_symlink() {
        Err(refused("a symbolic link stands on it"))
    } else if meta.is_dir() {
        Ok(())
    } else {
        Err(refused("a file stands where a directory of it belongs"))
    }
}

/// The directory `names` names under `root`, every component looked at without following it;
/// `None` when one is missing.
fn find_directory(root: &Path, names: &[String]) -> Result<Option<PathBuf>, NetError> {
    let mut path = root.to_path_buf();
    for name in names {
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) => check_directory(&meta)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Some(path))
}

/// The directory `names` names under `root`, as [`find_directory`] looks at it, the missing
/// components made, one at a time; with the directories it made, outermost first.
fn make_directory(root: &Path, names: &[String]) -> Result<(PathBuf, Vec<PathBuf>), NetError> {
    let mut path = root.to_path_buf();
    let mut made = Vec::new();
    for name in names {
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) => check_directory(&meta)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::create_dir(&path) {
                Ok(()) => made.push(path.clone()),
                // Made by another operation in the meantime: looked at as any other.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    check_directory(&fs::symlink_metadata(&path)?)?;
                }
                Err(error) => return Err(error.into()),
            },
            Err(error) => return Err(error.into()),
        }
    }
    Ok((path, made))
}

/// What stands at a file's place: `None` when nothing does; a symbolic link, a directory or
/// another kind of entry is refused.
fn file_at(path: &Path) -> Result<Option<fs::Metadata>, NetError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(refused("a symbolic link stands at it")),
        Ok(meta) if meta.is_file() => Ok(Some(meta)),
        Ok(_) => Err(refused(
            "a directory, or another entry that is no regular file, stands at it",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Syncs a directory's entries to its device: on Unix through a handle of the directory; on
/// Windows, where `File::open` opens no directory and NTFS journals its metadata, not at all.
#[cfg(unix)]
fn sync_directory(directory: &Path) -> io::Result<()> {
    File::open(directory)?.sync_all()
}

/// Syncs a directory's entries to its device: on Windows not at all (see the Unix twin).
#[cfg(not(unix))]
fn sync_directory(_directory: &Path) -> io::Result<()> {
    Ok(())
}

/// Syncs the entries a new file in `directory` and the directories `made` for it added: the file's
/// directory, and the directory each made one stands in.
fn sync_entries(directory: &Path, made: &[PathBuf]) -> io::Result<()> {
    sync_directory(directory)?;
    for parent in made.iter().filter_map(|made| made.parent()) {
        if parent != directory {
            sync_directory(parent)?;
        }
    }
    Ok(())
}

fn append(
    root: &Path,
    directories: &[String],
    name: &str,
    bytes: &[u8],
    sync: bool,
) -> Result<Outcome, NetError> {
    let (directory, made) = make_directory(root, directories)?;
    let path = directory.join(name);
    let existed = file_at(&path)?.is_some();
    let mut file = OpenOptions::new().append(true).create(true).open(&path)?;
    file.write_all(bytes)?;
    if sync {
        file.sync_data()?;
        if !existed {
            sync_entries(&directory, &made)?;
        }
    }
    Ok(Outcome::DataWritten(file.metadata()?.len()))
}

fn read(
    root: &Path,
    directories: &[String],
    name: &str,
    offset: u64,
    count: usize,
) -> Result<Outcome, NetError> {
    let Some(directory) = find_directory(root, directories)? else {
        return Err(missing());
    };
    let path = directory.join(name);
    if file_at(&path)?.is_none() {
        return Err(missing());
    }
    let mut file = File::open(&path)?;
    let length = file.metadata()?.len();
    if offset >= length || count == 0 {
        return Ok(Outcome::FileContents(Vec::new()));
    }
    let available = usize::try_from(length - offset).unwrap_or(usize::MAX);
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::with_capacity(count.min(available));
    file.take(count as u64).read_to_end(&mut bytes)?;
    Ok(Outcome::FileContents(bytes))
}

fn size(root: &Path, directories: &[String], name: &str) -> Result<Outcome, NetError> {
    let Some(directory) = find_directory(root, directories)? else {
        return Ok(Outcome::DataSize(None));
    };
    Ok(Outcome::DataSize(
        file_at(&directory.join(name))?.map(|meta| meta.len()),
    ))
}

fn list(root: &Path, names: &[String]) -> Result<Outcome, NetError> {
    let Some(directory) = find_directory(root, names)? else {
        return Ok(Outcome::DataEntries(Vec::new()));
    };
    let mut entries = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !is_data_name(&name) {
            continue;
        }
        // Not followed: a link is neither a file nor a directory here.
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            entries.push((name, true));
        } else if kind.is_file() {
            entries.push((name, false));
        }
    }
    // `String`'s order is its bytes' order.
    entries.sort();
    Ok(Outcome::DataEntries(entries))
}

fn delete(root: &Path, directories: &[String], name: &str) -> Result<Outcome, NetError> {
    let Some(directory) = find_directory(root, directories)? else {
        return Ok(Outcome::DataDeleted(false));
    };
    let path = directory.join(name);
    if file_at(&path)?.is_none() {
        return Ok(Outcome::DataDeleted(false));
    }
    match fs::remove_file(&path) {
        Ok(()) => Ok(Outcome::DataDeleted(true)),
        // Removed by another operation in the meantime.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Outcome::DataDeleted(false)),
        Err(error) => Err(error.into()),
    }
}

/// Distinguishes the temporary files of concurrent replaces in one process.
static REPLACE_SERIAL: AtomicU64 = AtomicU64::new(0);

/// The name of a replace's temporary file beside `name`: a name the rules admit, so that one a
/// crash left behind is listed and can be deleted.
fn temporary_name(name: &str) -> String {
    let serial = REPLACE_SERIAL.fetch_add(1, Ordering::Relaxed);
    format!(".{name}.replacing-{}-{serial}", std::process::id())
}

fn replace(
    root: &Path,
    directories: &[String],
    name: &str,
    bytes: &[u8],
) -> Result<Outcome, NetError> {
    let (directory, made) = make_directory(root, directories)?;
    let path = directory.join(name);
    file_at(&path)?;
    let temporary = directory.join(temporary_name(name));
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| rename_over(&temporary, &path));
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    sync_entries(&directory, &made)?;
    Ok(Outcome::DataWritten(bytes.len() as u64))
}

fn truncate(
    root: &Path,
    directories: &[String],
    name: &str,
    size: u64,
) -> Result<Outcome, NetError> {
    let Some(directory) = find_directory(root, directories)? else {
        return Err(missing());
    };
    let path = directory.join(name);
    if file_at(&path)?.is_none() {
        return Err(missing());
    }
    let file = OpenOptions::new().write(true).open(&path)?;
    if size > file.metadata()?.len() {
        return Err(NetError::new(
            NetErrorKind::InvalidArgument,
            "a truncate shortens a data file and never lengthens one",
        ));
    }
    file.set_len(size)?;
    file.sync_data()?;
    Ok(Outcome::DataWritten(size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_relative_plain_names_four_deep_at_most() {
        // ADR-T01 F row H5: components of [A-Za-z0-9._-], none empty, `.` or `..`, at most four.
        for good in [
            "log",
            "log/00000001.seg",
            "a/b/c/d",
            "term-and-vote",
            ".term.replacing-1-0",
            "UPPER_lower-9.x",
        ] {
            let path = DataPath::parse(good).unwrap();
            assert_eq!(path.names().join("/"), good);
            assert!(!path.is_root());
        }
        assert!(DataPath::parse("").unwrap().is_root());
        let long = "x".repeat(MAX_NAME_BYTES);
        assert!(DataPath::parse(&long).is_ok());
        for bad in [
            "/log",
            "log/",
            "/",
            "a//b",
            ".",
            "..",
            "a/../b",
            "a/./b",
            "../x",
            "a/b/c/d/e",
            "a b",
            "a\\b",
            "C:x",
            "é",
            "a\nb",
            "a\0b",
            &format!("{long}x"),
        ] {
            let error = DataPath::parse(bad).unwrap_err();
            assert_eq!(error.kind, NetErrorKind::InvalidArgument, "{bad:?}");
            // The message names no path (SECURITY.md).
            assert!(
                error.message.starts_with("the data path is refused: "),
                "{bad:?}"
            );
        }
        assert_eq!(
            DataPath::parse("CON.log").is_err(),
            cfg!(windows),
            "a device name on Windows alone"
        );
        let root = Path::new("data");
        assert_eq!(
            DataPath::parse("a/b").unwrap().under(root),
            root.join("a").join("b")
        );
    }

    #[test]
    fn only_a_listing_names_the_directory_itself_and_a_read_is_bounded() {
        let root = PathBuf::from("data");
        let directory = DataPath::default();
        assert!(DataOperation::new(root.clone(), directory.clone(), DataKind::List).is_ok());
        for kind in [
            DataKind::Size,
            DataKind::Delete,
            DataKind::Truncate { size: 0 },
            DataKind::Replace { bytes: Vec::new() },
        ] {
            assert_eq!(
                DataOperation::new(root.clone(), directory.clone(), kind)
                    .unwrap_err()
                    .kind,
                NetErrorKind::InvalidArgument
            );
        }
        let file = DataPath::parse("f").unwrap();
        let read = |count| {
            DataOperation::new(
                root.clone(),
                file.clone(),
                DataKind::Read { offset: 0, count },
            )
        };
        assert!(read(MAX_READ_BYTES).is_ok());
        assert_eq!(
            read(MAX_READ_BYTES + 1).unwrap_err().kind,
            NetErrorKind::InvalidArgument
        );
        assert_eq!(read(1).unwrap().primitive_name(), "dataRead");
    }
}
