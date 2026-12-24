//! Files reached from an open directory, one name at a time, never through a link (on the branch
//! TESSERA: ADR-T01 F row H5, its decision T48; ADR-007's note of slice tessera-hood-nofollow).
//!
//! `std` opens a file by its whole path, and each component of it is looked up afresh: a directory
//! that is looked at and found to be no link can be one when the file below it is opened. A
//! [`Dir`] is an open directory, and what is opened, made, renamed, removed or listed through it
//! is an entry of that very directory, whatever its path leads to by then. No operation follows a
//! link that stands at the entry: a link is refused ([`DirError::Link`]), whether it leads out of
//! the directory or not, and so is an entry of another kind than the one asked for.
//!
//! - **macOS and Linux (64-bit):** the `*at` functions over a directory's descriptor, from the C
//!   library, declared by hand: `openat` with `O_NOFOLLOW`, `mkdirat`, `renameat`, `unlinkat`, and
//!   `fdopendir`, `readdir` and `closedir` for a listing, which `std` offers for a path alone.
//!   (`std::fs::Dir` is unstable in Rust 1.100, issue 120426, and lists nothing.) A file is opened
//!   with `O_NONBLOCK`, which a regular file ignores, so that a pipe put in its place answers at
//!   once and is refused.
//! - **Windows:** no foreign function. A directory is opened as itself, not as what it leads to
//!   (`FILE_FLAG_OPEN_REPARSE_POINT`), and without `FILE_SHARE_DELETE`: while a [`Dir`] below the
//!   first holds it, no one renames or removes it, so its path stays its own and `std` opens the
//!   entry by path, as itself again. The first directory shares its removal, since the scratch
//!   directory of `manytalk test` is removed while its session holds it; `manytalk run` keeps the
//!   lock file in it open for the process's life, and Windows renames no directory in which a file
//!   is open.
//! - **Elsewhere:** nothing opens ([`std::io::ErrorKind::Unsupported`]).
//!
//! What a directory holds may be for its user's eyes alone (the key directories of ADR-T01 F row
//! H8): [`Dir::standing`] says of the open directory whose it is and whether others may enter it,
//! and [`FileAccess::CreatePrivate`] makes a file its owner alone may read. Unix's owner and mode
//! are what is looked at (`geteuid`, `fstat`); an access control list beside them is not, and on
//! Windows nothing is.
//!
//! A hard link is a file of its own right, not a link in this sense: nothing here tells one.

use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;

/// Why an entry was not opened.
#[derive(Debug)]
pub enum DirError {
    /// A symbolic link stands at the name, on Windows a junction too.
    Link,
    /// The entry is no directory, where one was asked for.
    NotDirectory,
    /// The entry is no regular file, where one was asked for.
    NotFile,
    /// The system's error: a missing entry is [`io::ErrorKind::NotFound`].
    Io(io::Error),
}

impl fmt::Display for DirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DirError::Link => f.write_str("a symbolic link stands at the name"),
            DirError::NotDirectory => f.write_str("the entry is no directory"),
            DirError::NotFile => f.write_str("the entry is no regular file"),
            DirError::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DirError {}

impl From<io::Error> for DirError {
    fn from(error: io::Error) -> DirError {
        DirError::Io(error)
    }
}

impl DirError {
    /// Whether nothing stands at the name.
    pub fn is_missing(&self) -> bool {
        matches!(self, DirError::Io(error) if error.kind() == io::ErrorKind::NotFound)
    }
}

/// How [`Dir::file`] opens a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccess {
    /// For reading; the file exists.
    Read,
    /// For writing; the file exists.
    Write,
    /// For appending; made when it is missing.
    Append,
    /// For writing; made here, and refused when anything stands at the name.
    CreateNew,
    /// As [`FileAccess::CreateNew`], and on Unix for its owner alone (mode 0600).
    CreatePrivate,
    /// For reading and writing; made when it is missing.
    ReadWrite,
}

/// What stands at a name of a listing, not followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// A link, or another kind of entry.
    Other,
}

/// Whose an open directory is, and who may enter it ([`Dir::standing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The process's user's own, and closed to its group and to others.
    OwnerOnly,
    /// Another user's.
    AnotherUsers,
    /// The process's user's own, and open to its group or to others by this mode.
    Open(u32),
    /// Not known: this system's rights are not looked at (Windows).
    NotTold,
}

/// An open directory (the module's documentation). Its operations take the name of one entry; a
/// name with a separator, an empty one, `.` and `..` are refused as invalid input.
#[derive(Debug)]
pub struct Dir(imp::Dir);

impl Dir {
    /// Opens the directory at `path`, refused when a link stands at its last component. The
    /// components before it are followed: whoever grants the directory vouches for the way to it.
    pub fn open(path: &Path) -> Result<Dir, DirError> {
        imp::Dir::open(path).map(Dir)
    }

    /// Whose the open directory is and who may enter it, by its owner and its mode on Unix; an
    /// access control list is not looked at, and on Windows nothing is.
    pub fn standing(&self) -> io::Result<Standing> {
        self.0.standing()
    }

    /// Opens the directory `name` in this one.
    pub fn dir(&self, name: &str) -> Result<Dir, DirError> {
        self.0.dir(entry_name(name)?).map(Dir)
    }

    /// Makes the directory `name` in this one; [`io::ErrorKind::AlreadyExists`] when anything
    /// stands there.
    pub fn make_dir(&self, name: &str) -> io::Result<()> {
        self.0.make_dir(entry_name(name)?)
    }

    /// Opens the regular file `name` in this directory.
    pub fn file(&self, name: &str, access: FileAccess) -> Result<File, DirError> {
        self.0.file(entry_name(name)?, access)
    }

    /// Removes the file `name` of this directory: the entry itself, whatever it is by then, never
    /// what a link leads to; a directory is refused by the system.
    pub fn remove_file(&self, name: &str) -> io::Result<()> {
        self.0.remove_file(entry_name(name)?)
    }

    /// Renames the entry `from` of this directory to `to`, in place of a file or a link that
    /// stands there.
    pub fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        self.0.rename(entry_name(from)?, entry_name(to)?)
    }

    /// The entries but `.` and `..`, in the system's order.
    pub fn entries(&self) -> io::Result<Vec<(OsString, EntryKind)>> {
        self.0.entries()
    }

    /// Syncs the directory's entries to its device. On Windows nothing: NTFS journals its
    /// metadata, and no directory is flushed without a handle that may write to it.
    pub fn sync(&self) -> io::Result<()> {
        self.0.sync()
    }
}

/// `name` when it is one entry's.
fn entry_name(name: &str) -> io::Result<&str> {
    let one = !matches!(name, "" | "." | "..")
        && !name.contains(['/', '\0'])
        && !(cfg!(windows) && name.contains(['\\', ':']));
    if one {
        Ok(name)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not the name of one directory entry",
        ))
    }
}

/// `file` when it is a regular file.
#[cfg(any(
    windows,
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
fn regular(file: File) -> Result<File, DirError> {
    let kind = file.metadata()?.file_type();
    if kind.is_symlink() {
        Err(DirError::Link)
    } else if kind.is_file() {
        Ok(file)
    } else {
        Err(DirError::NotFile)
    }
}

#[cfg(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
mod imp {
    use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_uint};
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::marker::{PhantomData, PhantomPinned};
    use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Path;

    use super::{DirError, EntryKind, FileAccess, Standing, regular};

    const O_RDONLY: c_int = 0;
    const O_WRONLY: c_int = 1;
    const O_RDWR: c_int = 2;

    /// `sys/fcntl.h`, `sys/errno.h`.
    #[cfg(target_os = "macos")]
    mod system {
        use std::ffi::c_int;
        pub const O_NONBLOCK: c_int = 0x4;
        pub const O_APPEND: c_int = 0x8;
        pub const O_NOFOLLOW: c_int = 0x100;
        pub const O_CREAT: c_int = 0x200;
        pub const O_EXCL: c_int = 0x800;
        pub const O_DIRECTORY: c_int = 0x10_0000;
        pub const O_CLOEXEC: c_int = 0x100_0000;
        pub const ENXIO: c_int = 6;
        pub const ELOOP: c_int = 62;
        pub const EOPNOTSUPP: c_int = 102;
    }

    /// `asm-generic/fcntl.h` and `asm-generic/errno.h`; `asm/fcntl.h` of arm64 has its own
    /// `O_DIRECTORY` and `O_NOFOLLOW`.
    #[cfg(target_os = "linux")]
    mod system {
        use std::ffi::c_int;
        pub const O_CREAT: c_int = 0o100;
        pub const O_EXCL: c_int = 0o200;
        pub const O_APPEND: c_int = 0o2000;
        pub const O_NONBLOCK: c_int = 0o4000;
        pub const O_CLOEXEC: c_int = 0o200_0000;
        #[cfg(target_arch = "x86_64")]
        pub const O_DIRECTORY: c_int = 0o20_0000;
        #[cfg(target_arch = "x86_64")]
        pub const O_NOFOLLOW: c_int = 0o40_0000;
        #[cfg(target_arch = "aarch64")]
        pub const O_DIRECTORY: c_int = 0o4_0000;
        #[cfg(target_arch = "aarch64")]
        pub const O_NOFOLLOW: c_int = 0o10_0000;
        pub const ENXIO: c_int = 6;
        pub const ELOOP: c_int = 40;
        pub const EOPNOTSUPP: c_int = 95;
    }
    use system::{
        ELOOP, ENXIO, EOPNOTSUPP, O_APPEND, O_CLOEXEC, O_CREAT, O_DIRECTORY, O_EXCL, O_NOFOLLOW,
        O_NONBLOCK,
    };

    /// The mode of a file and of a directory made here, before the process's umask: `std`'s.
    const FILE_MODE: c_uint = 0o666;
    /// The mode of a file for its owner alone.
    const PRIVATE_MODE: c_uint = 0o600;
    const DIRECTORY_MODE: ModeT = 0o777;
    /// `mode_t`: 16 bits on macOS, 32 on Linux.
    #[cfg(target_os = "macos")]
    type ModeT = u16;
    #[cfg(target_os = "linux")]
    type ModeT = u32;

    /// `struct dirent` with 64-bit inode numbers, as far as it is read here: macOS's
    /// (`sys/dirent.h`) and, on 64-bit Linux, glibc's and musl's. An entry may be shorter than its
    /// longest name would make it, so only pointers to its fields are formed.
    #[repr(C)]
    struct Dirent {
        d_ino: u64,
        d_off: u64,
        d_reclen: u16,
        #[cfg(target_os = "macos")]
        d_namlen: u16,
        d_type: u8,
        d_name: [c_char; 0],
    }

    const DT_UNKNOWN: u8 = 0;
    const DT_DIR: u8 = 4;
    const DT_REG: u8 = 8;

    /// `DIR`, known to the C library alone.
    #[repr(C)]
    struct Stream {
        _opaque: [u8; 0],
        _marker: PhantomData<(*mut u8, PhantomPinned)>,
    }

    unsafe extern "C" {
        /// `int openat(int fd, const char *path, int oflag, ...)`: a descriptor, or -1 with
        /// `errno` set; the mode follows the flags when `O_CREAT` is among them.
        fn openat(fd: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
        /// `int mkdirat(int fd, const char *path, mode_t mode)`: 0, or -1 with `errno` set.
        fn mkdirat(fd: c_int, path: *const c_char, mode: ModeT) -> c_int;
        /// `int renameat(int fromfd, const char *from, int tofd, const char *to)`: as `mkdirat`.
        fn renameat(from_fd: c_int, from: *const c_char, to_fd: c_int, to: *const c_char) -> c_int;
        /// `int unlinkat(int fd, const char *path, int flag)`: as `mkdirat`; with no flag it
        /// removes no directory.
        fn unlinkat(fd: c_int, path: *const c_char, flags: c_int) -> c_int;
        /// `DIR *fdopendir(int fd)`: a stream that owns `fd` from then on; or null with `errno`
        /// set, `fd` still the caller's.
        #[cfg_attr(
            all(target_os = "macos", target_arch = "x86_64"),
            link_name = "fdopendir$INODE64"
        )]
        fn fdopendir(fd: c_int) -> *mut Stream;
        /// `struct dirent *readdir(DIR *dirp)`: the next entry, valid until the next call on the
        /// stream or its close; null at the end, `errno` untouched, and on an error, `errno` set.
        #[cfg_attr(
            all(target_os = "macos", target_arch = "x86_64"),
            link_name = "readdir$INODE64"
        )]
        fn readdir(stream: *mut Stream) -> *const Dirent;
        /// `int closedir(DIR *dirp)`: closes the stream and its descriptor.
        fn closedir(stream: *mut Stream) -> c_int;
        /// `uid_t geteuid(void)`: the process's effective user, which owns what it makes; it takes
        /// nothing and never fails, so no caller has anything to uphold.
        safe fn geteuid() -> c_uint;
        /// The address of the calling thread's `errno`.
        #[cfg_attr(target_os = "macos", link_name = "__error")]
        #[cfg_attr(target_os = "linux", link_name = "__errno_location")]
        fn errno_location() -> *mut c_int;
    }

    /// The answer of a call that says -1 for a failure, called again while a signal interrupts it.
    fn checked(mut call: impl FnMut() -> c_int) -> io::Result<c_int> {
        loop {
            let answer = call();
            if answer != -1 {
                return Ok(answer);
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    /// `name` for the C library; the caller has refused a NUL in it.
    fn c_name(name: &str) -> io::Result<CString> {
        Ok(CString::new(name)?)
    }

    #[derive(Debug)]
    pub(super) struct Dir(OwnedFd);

    impl Dir {
        pub(super) fn open(path: &Path) -> Result<Dir, DirError> {
            let opened = OpenOptions::new()
                .read(true)
                .custom_flags(O_DIRECTORY | O_NOFOLLOW)
                .open(path);
            match opened {
                Ok(directory) => Ok(Dir(directory.into())),
                // A link or a file: told apart by a look, which decides nothing but the words.
                Err(error) => Err(match std::fs::symlink_metadata(path) {
                    Ok(meta) if meta.file_type().is_symlink() => DirError::Link,
                    Ok(meta) if !meta.is_dir() => DirError::NotDirectory,
                    _ => DirError::Io(error),
                }),
            }
        }

        pub(super) fn standing(&self) -> io::Result<Standing> {
            // `fstat` of the open directory: whatever its path leads to by then.
            let meta = File::from(self.0.try_clone()?).metadata()?;
            let mode = meta.mode() & 0o7777;
            Ok(if meta.uid() != geteuid() {
                Standing::AnotherUsers
            } else if mode & 0o077 != 0 {
                Standing::Open(mode)
            } else {
                Standing::OwnerOnly
            })
        }

        /// `openat` of `name` with `flags`, never following a link at it and closed on `exec`.
        fn open_at(&self, name: &str, flags: c_int) -> io::Result<OwnedFd> {
            self.open_with(name, flags, FILE_MODE)
        }

        /// [`Dir::open_at`], a file it makes given `mode`, less the process's umask.
        fn open_with(&self, name: &str, flags: c_int, mode: c_uint) -> io::Result<OwnedFd> {
            let name = c_name(name)?;
            let flags = flags | O_NOFOLLOW | O_CLOEXEC;
            // SAFETY: the descriptor is this directory's, open while `self` is borrowed; `name` is
            // a NUL-terminated string that outlives the call, which keeps no pointer to it; the
            // mode is passed as the promoted `mode_t` the variadic function reads with `O_CREAT`,
            // and ignores without it.
            let fd = checked(|| unsafe { openat(self.0.as_raw_fd(), name.as_ptr(), flags, mode) })?;
            // SAFETY: `openat` answered a new descriptor, which nothing else owns.
            Ok(unsafe { OwnedFd::from_raw_fd(fd) })
        }

        pub(super) fn dir(&self, name: &str) -> Result<Dir, DirError> {
            self.open_at(name, O_RDONLY | O_DIRECTORY)
                .map(Dir)
                .map_err(|error| {
                    let refused = matches!(error.raw_os_error(), Some(ELOOP))
                        || error.kind() == io::ErrorKind::NotADirectory;
                    if !refused {
                        return DirError::Io(error);
                    }
                    // Which of the two the systems answer for a link differs: told apart by a
                    // second open, which decides nothing but the words.
                    match self.open_at(name, O_RDONLY | O_NONBLOCK) {
                        Err(link) if link.raw_os_error() == Some(ELOOP) => DirError::Link,
                        _ => DirError::NotDirectory,
                    }
                })
        }

        pub(super) fn make_dir(&self, name: &str) -> io::Result<()> {
            let name = c_name(name)?;
            // SAFETY: as in `open_at`: an open descriptor and a string that outlives the call.
            checked(|| unsafe { mkdirat(self.0.as_raw_fd(), name.as_ptr(), DIRECTORY_MODE) })?;
            Ok(())
        }

        pub(super) fn file(&self, name: &str, access: FileAccess) -> Result<File, DirError> {
            let flags = match access {
                FileAccess::Read => O_RDONLY,
                FileAccess::Write => O_WRONLY,
                FileAccess::Append => O_WRONLY | O_APPEND | O_CREAT,
                FileAccess::CreateNew | FileAccess::CreatePrivate => O_WRONLY | O_CREAT | O_EXCL,
                FileAccess::ReadWrite => O_RDWR | O_CREAT,
            };
            let mode = match access {
                FileAccess::CreatePrivate => PRIVATE_MODE,
                _ => FILE_MODE,
            };
            match self.open_with(name, flags | O_NONBLOCK, mode) {
                Ok(fd) => regular(File::from(fd)),
                Err(error) => Err(match error.raw_os_error() {
                    Some(ELOOP) => DirError::Link,
                    // A pipe without a reader, a socket.
                    Some(ENXIO | EOPNOTSUPP) => DirError::NotFile,
                    _ if error.kind() == io::ErrorKind::IsADirectory => DirError::NotFile,
                    _ => DirError::Io(error),
                }),
            }
        }

        pub(super) fn remove_file(&self, name: &str) -> io::Result<()> {
            let name = c_name(name)?;
            // SAFETY: as in `open_at`: an open descriptor and a string that outlives the call.
            checked(|| unsafe { unlinkat(self.0.as_raw_fd(), name.as_ptr(), 0) })?;
            Ok(())
        }

        pub(super) fn rename(&self, from: &str, to: &str) -> io::Result<()> {
            let (from, to) = (c_name(from)?, c_name(to)?);
            let fd = self.0.as_raw_fd();
            // SAFETY: as in `open_at`: one open descriptor, twice, and two strings that outlive
            // the call.
            checked(|| unsafe { renameat(fd, from.as_ptr(), fd, to.as_ptr()) })?;
            Ok(())
        }

        pub(super) fn entries(&self) -> io::Result<Vec<(OsString, EntryKind)>> {
            // A handle of its own: the stream takes it over, and a stream's place in the directory
            // is its descriptor's, which a duplicate would share with other listings.
            let mut listing = Listing::open(self.open_at(".", O_RDONLY | O_DIRECTORY)?)?;
            let mut entries = Vec::new();
            while let Some((name, kind)) = listing.next()? {
                if matches!(name.as_bytes(), b"." | b"..") {
                    continue;
                }
                let kind = match kind {
                    DT_REG => EntryKind::File,
                    DT_DIR => EntryKind::Directory,
                    // A file system that does not say: opened, which follows no link.
                    DT_UNKNOWN => self.kind_of(&name),
                    _ => EntryKind::Other,
                };
                entries.push((name, kind));
            }
            Ok(entries)
        }

        /// What stands at `name`, by opening it.
        fn kind_of(&self, name: &OsStr) -> EntryKind {
            let Some(name) = name.to_str() else {
                return EntryKind::Other;
            };
            match self.open_at(name, O_RDONLY | O_NONBLOCK).map(File::from) {
                Ok(entry) => match entry.metadata() {
                    Ok(meta) if meta.is_file() => EntryKind::File,
                    Ok(meta) if meta.is_dir() => EntryKind::Directory,
                    _ => EntryKind::Other,
                },
                Err(_) => EntryKind::Other,
            }
        }

        pub(super) fn sync(&self) -> io::Result<()> {
            File::from(self.0.try_clone()?).sync_all()
        }
    }

    /// An open listing, closed when dropped. The pointer is neither null nor shared.
    struct Listing(*mut Stream);

    impl Listing {
        fn open(directory: OwnedFd) -> io::Result<Listing> {
            let fd = directory.into_raw_fd();
            // SAFETY: `fd` is an open directory's descriptor that this function owns; on success
            // the stream owns it.
            let stream = unsafe { fdopendir(fd) };
            if stream.is_null() {
                let error = io::Error::last_os_error();
                // SAFETY: `fdopendir` failed, so `fd` is still this function's, and is closed once.
                drop(unsafe { OwnedFd::from_raw_fd(fd) });
                return Err(error);
            }
            Ok(Listing(stream))
        }

        /// The next entry: its name and its `d_type`.
        fn next(&mut self) -> io::Result<Option<(OsString, u8)>> {
            // SAFETY: `errno_location` answers the address of this thread's `errno`, valid while
            // the thread lives. It is set to 0 first because `readdir` answers null both at the
            // end and for an error.
            unsafe { *errno_location() = 0 };
            // SAFETY: the stream is open until `self` is dropped, and `&mut self` lets no other
            // call read from it meanwhile.
            let entry = unsafe { readdir(self.0) };
            if entry.is_null() {
                let error = io::Error::last_os_error();
                return match error.raw_os_error() {
                    Some(0) | None => Ok(None),
                    Some(_) => Err(error),
                };
            }
            // SAFETY: `readdir` answered an entry that stays valid until the next call on this
            // stream, which `&mut self` excludes: its type byte is initialised, and its name is a
            // NUL-terminated string that starts at `d_name`. No reference to the whole struct is
            // formed, only pointers to the two fields, and the name is copied before the return.
            let (name, kind) = unsafe {
                let name = CStr::from_ptr((&raw const (*entry).d_name).cast());
                (name, (&raw const (*entry).d_type).read())
            };
            Ok(Some((OsStr::from_bytes(name.to_bytes()).to_owned(), kind)))
        }
    }

    impl Drop for Listing {
        fn drop(&mut self) {
            // SAFETY: the stream is open and closed here alone, once.
            unsafe { closedir(self.0) };
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::fs::{self, File, OpenOptions};
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use super::{DirError, EntryKind, FileAccess, Standing, regular};

    /// `winbase.h`: opens a directory, and opens a link as itself.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    /// `winnt.h`: what others may do with a file while it is open.
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const FILE_SHARE_DELETE: u32 = 4;

    /// An open directory with those above it, up to the first: while it stands, none below the
    /// first is renamed or removed, so `path` leads to it.
    #[derive(Debug)]
    pub(super) struct Dir {
        path: PathBuf,
        held: Arc<Held>,
    }

    #[derive(Debug)]
    struct Held {
        _directory: File,
        _above: Option<Arc<Held>>,
    }

    fn open_directory(path: &Path, share: u32) -> Result<File, DirError> {
        // `read` asks for `FILE_LIST_DIRECTORY` among others, without which the sharing would not
        // count.
        let directory = OpenOptions::new()
            .read(true)
            .share_mode(share)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        let kind = directory.metadata()?.file_type();
        if kind.is_symlink() {
            Err(DirError::Link)
        } else if kind.is_dir() {
            Ok(directory)
        } else {
            Err(DirError::NotDirectory)
        }
    }

    impl Dir {
        pub(super) fn open(path: &Path) -> Result<Dir, DirError> {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
            Ok(Dir {
                held: Arc::new(Held {
                    _directory: open_directory(path, share)?,
                    _above: None,
                }),
                path: path.to_path_buf(),
            })
        }

        pub(super) fn standing(&self) -> io::Result<Standing> {
            Ok(Standing::NotTold)
        }

        pub(super) fn dir(&self, name: &str) -> Result<Dir, DirError> {
            let path = self.path.join(name);
            Ok(Dir {
                held: Arc::new(Held {
                    _directory: open_directory(&path, FILE_SHARE_READ | FILE_SHARE_WRITE)?,
                    _above: Some(Arc::clone(&self.held)),
                }),
                path,
            })
        }

        pub(super) fn make_dir(&self, name: &str) -> io::Result<()> {
            fs::create_dir(self.path.join(name))
        }

        pub(super) fn file(&self, name: &str, access: FileAccess) -> Result<File, DirError> {
            let mut options = OpenOptions::new();
            match access {
                FileAccess::Read => options.read(true),
                FileAccess::Write => options.write(true),
                FileAccess::Append => options.append(true).create(true),
                FileAccess::CreateNew | FileAccess::CreatePrivate => {
                    options.write(true).create_new(true)
                }
                FileAccess::ReadWrite => options.read(true).write(true).create(true),
            };
            let path = self.path.join(name);
            match options
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
            {
                Ok(file) => regular(file),
                // A directory answers that access is denied: told by a look, which decides nothing
                // but the words.
                Err(error) => Err(match fs::symlink_metadata(&path) {
                    Ok(meta) if meta.file_type().is_symlink() => DirError::Link,
                    Ok(meta) if meta.is_dir() => DirError::NotFile,
                    _ => DirError::Io(error),
                }),
            }
        }

        pub(super) fn remove_file(&self, name: &str) -> io::Result<()> {
            fs::remove_file(self.path.join(name))
        }

        pub(super) fn rename(&self, from: &str, to: &str) -> io::Result<()> {
            fs::rename(self.path.join(from), self.path.join(to))
        }

        pub(super) fn entries(&self) -> io::Result<Vec<(OsString, EntryKind)>> {
            fs::read_dir(&self.path)?
                .map(|entry| {
                    let entry = entry?;
                    let kind = entry.file_type()?;
                    let kind = if kind.is_file() {
                        EntryKind::File
                    } else if kind.is_dir() {
                        EntryKind::Directory
                    } else {
                        EntryKind::Other
                    };
                    Ok((entry.file_name(), kind))
                })
                .collect()
        }

        pub(super) fn sync(&self) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
mod imp {
    use std::ffi::OsString;
    use std::fs::File;
    use std::io;
    use std::path::Path;

    use super::{DirError, EntryKind, FileAccess, Standing};

    /// No directory is opened here.
    #[derive(Debug)]
    pub(super) enum Dir {}

    impl Dir {
        pub(super) fn open(_: &Path) -> Result<Dir, DirError> {
            Err(io::Error::from(io::ErrorKind::Unsupported).into())
        }
        pub(super) fn standing(&self) -> io::Result<Standing> {
            match *self {}
        }
        pub(super) fn dir(&self, _: &str) -> Result<Dir, DirError> {
            match *self {}
        }
        pub(super) fn make_dir(&self, _: &str) -> io::Result<()> {
            match *self {}
        }
        pub(super) fn file(&self, _: &str, _: FileAccess) -> Result<File, DirError> {
            match *self {}
        }
        pub(super) fn remove_file(&self, _: &str) -> io::Result<()> {
            match *self {}
        }
        pub(super) fn rename(&self, _: &str, _: &str) -> io::Result<()> {
            match *self {}
        }
        pub(super) fn entries(&self) -> io::Result<Vec<(OsString, EntryKind)>> {
            match *self {}
        }
        pub(super) fn sync(&self) -> io::Result<()> {
            match *self {}
        }
    }
}
