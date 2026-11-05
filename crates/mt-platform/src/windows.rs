//! The Windows half of the crate: six foreign functions of the system's DLLs behind four safe
//! wrappers, each call in one `unsafe` block, and a reservation's committed words lent as a slice
//! (see the crate documentation); in a measuring build with the feature `timer-period` two more,
//! `timeBeginPeriod` and `timeEndPeriod`, behind [`TimerPeriod`] (ADR-025 V3).
//!
//! Its module `timer` holds six more, of `kernel32`, behind [`HighResolutionTimer`]: the wait of
//! the scheduler's timer thread (ADR-026 B.4; the owner's decision D62).

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, AsRawSocket, BorrowedHandle, BorrowedSocket};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

mod timer;

pub use timer::{HighResolutionTimer, Woken};

#[link(name = "bcryptprimitives", kind = "raw-dylib")]
unsafe extern "system" {
    /// `BOOL ProcessPrng(PBYTE pbData, SIZE_T cbData)`: fills the buffer from the processor's
    /// user-mode generator; Windows 10 and later document it as always returning TRUE.
    fn ProcessPrng(pb_data: *mut u8, cb_data: usize) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    /// `DWORD GetFileType(HANDLE hFile)`.
    fn GetFileType(h_file: *mut c_void) -> u32;
    /// `LPVOID VirtualAlloc(LPVOID lpAddress, SIZE_T dwSize, DWORD flAllocationType, DWORD
    /// flProtect)`.
    fn VirtualAlloc(
        lp_address: *mut c_void,
        dw_size: usize,
        fl_allocation_type: u32,
        fl_protect: u32,
    ) -> *mut c_void;
    /// `BOOL VirtualFree(LPVOID lpAddress, SIZE_T dwSize, DWORD dwFreeType)`.
    fn VirtualFree(lp_address: *mut c_void, dw_size: usize, dw_free_type: u32) -> i32;
}

#[link(name = "ws2_32", kind = "raw-dylib")]
unsafe extern "system" {
    /// `int WSAPoll(LPWSAPOLLFD fdArray, ULONG fds, INT timeout)`.
    fn WSAPoll(fd_array: *mut PollFd, fds: u32, timeout: i32) -> i32;
    /// `int WSAGetLastError(void)`.
    fn WSAGetLastError() -> i32;
}

#[cfg(feature = "timer-period")]
#[link(name = "winmm", kind = "raw-dylib")]
unsafe extern "system" {
    /// `MMRESULT timeBeginPeriod(UINT uPeriod)`: `TIMERR_NOERROR` (0), or `TIMERR_NOCANDO` for a
    /// period out of range.
    fn timeBeginPeriod(u_period: u32) -> u32;
    /// `MMRESULT timeEndPeriod(UINT uPeriod)`: ends the request of the same period.
    fn timeEndPeriod(u_period: u32) -> u32;
}

/// `WSAPOLLFD`: `SOCKET fd; SHORT events; SHORT revents;` (`SOCKET` is pointer-sized).
#[repr(C)]
struct PollFd {
    fd: usize,
    events: i16,
    revents: i16,
}

/// `POLLRDNORM`: normal data may be read without blocking. The error conditions (`POLLERR`,
/// `POLLHUP`, `POLLNVAL`) are always reported and need not be asked for.
const POLLRDNORM: i16 = 0x0100;

const FILE_TYPE_DISK: u32 = 0x0001;
const FILE_TYPE_CHAR: u32 = 0x0002;
const FILE_TYPE_PIPE: u32 = 0x0003;
const FILE_TYPE_REMOTE: u32 = 0x8000;

const MEM_COMMIT: u32 = 0x0000_1000;
const MEM_RESERVE: u32 = 0x0000_2000;
const MEM_RELEASE: u32 = 0x0000_8000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READWRITE: u32 = 0x04;

/// Fills `buffer` with operating-system entropy (`ProcessPrng`, Windows 10 and later "the primary
/// interface to the user-mode per-processor PRNGs"; ADR-024 B.1). The standard library imports the
/// same function for its hash keys, so the executable gains no DLL. Windows documents the call as
/// always succeeding; should it ever answer FALSE, the error is returned — never a weaker source.
pub fn fill_random(buffer: &mut [u8]) -> io::Result<()> {
    if buffer.is_empty() {
        return Ok(());
    }
    // SAFETY: the pointer and the length describe `buffer`, a live slice this call borrows
    // exclusively; `ProcessPrng` writes exactly `cb_data` bytes there and keeps no reference to
    // it after it returns.
    let succeeded = unsafe { ProcessPrng(buffer.as_mut_ptr(), buffer.len()) };
    if succeeded != 0 {
        Ok(())
    } else {
        Err(io::Error::other("ProcessPrng failed"))
    }
}

/// What a handle refers to (`GetFileType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    /// `FILE_TYPE_DISK`: a file.
    Disk,
    /// `FILE_TYPE_CHAR`: a character device — the `NUL` device, a console.
    Char,
    /// `FILE_TYPE_PIPE`: an anonymous or named pipe, or a socket.
    Pipe,
    /// `FILE_TYPE_REMOTE`: unused by Windows.
    Remote,
    /// `FILE_TYPE_UNKNOWN`: the type is unknown, or the handle is not valid (a process started
    /// without the standard handle has a null one).
    Unknown,
}

/// The file type of `handle` (`GetFileType`; ADR-024 B.2): `manytalk serve` watches its standard
/// input when it is a terminal, a pipe or a socket — [`FileType::Pipe`] covers the last two —, and
/// not when it is `NUL` ([`FileType::Char`]) or a file ([`FileType::Disk`]). A handle that is not
/// valid answers [`FileType::Unknown`].
pub fn file_type(handle: BorrowedHandle<'_>) -> FileType {
    // SAFETY: `GetFileType` only reads the type of the handle it is given; `handle` is borrowed
    // for the duration of the call, so it cannot be closed meanwhile, and a null or otherwise
    // invalid handle makes the call answer FILE_TYPE_UNKNOWN rather than misbehave.
    let kind = unsafe { GetFileType(handle.as_raw_handle()) };
    match kind {
        FILE_TYPE_DISK => FileType::Disk,
        FILE_TYPE_CHAR => FileType::Char,
        FILE_TYPE_PIPE => FileType::Pipe,
        FILE_TYPE_REMOTE => FileType::Remote,
        _ => FileType::Unknown,
    }
}

/// What [`wait_readable`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// A read would not block: data has arrived, or the peer has closed or reset the connection
    /// (the read then answers 0 bytes or the error), or the socket is no longer valid.
    Readable,
    /// The timeout passed with nothing to read.
    TimedOut,
}

/// Waits at most `timeout` (rounded up to whole milliseconds) until a read on `socket` would not
/// block (`WSAPoll`; ADR-024 B.12). Microsoft documents that once `WSAPoll` reports a TCP socket,
/// "a subsequent recv operation is guaranteed to complete without blocking", so a caller that
/// reads only after [`Readiness::Readable`] needs no receive timeout — whose expiry Windows
/// documents as leaving the connection "in an indeterminate state". A zero `timeout` only looks.
pub fn wait_readable(socket: BorrowedSocket<'_>, timeout: Duration) -> io::Result<Readiness> {
    let millis = i32::try_from(timeout.as_nanos().div_ceil(1_000_000)).unwrap_or(i32::MAX);
    let mut entry = PollFd {
        fd: socket.as_raw_socket() as usize,
        events: POLLRDNORM,
        revents: 0,
    };
    // SAFETY: `entry` is one valid `WSAPOLLFD` on this stack frame and the count says one, so
    // `WSAPoll` reads and writes that structure alone; `socket` is borrowed for the duration of
    // the call, so the socket it names stays open meanwhile.
    let ready = unsafe { WSAPoll(&mut entry, 1, millis) };
    match ready {
        0 => Ok(Readiness::TimedOut),
        n if n > 0 => Ok(Readiness::Readable),
        _ => {
            // SAFETY: `WSAGetLastError` takes no argument and only reads the calling thread's
            // last Winsock error, which the failed `WSAPoll` above set.
            let code = unsafe { WSAGetLastError() };
            Err(io::Error::from_raw_os_error(code))
        }
    }
}

/// A range of address space reserved with `VirtualAlloc(MEM_RESERVE)` whose pages are committed
/// from its start as it fills ([`Reservation::commit_to`]) and released with `VirtualFree` when
/// dropped (ADR-024 B.6): a semispace of the heap.
///
/// Reserving charges nothing against the system's commit limit; committing charges the committed
/// pages, which Windows hands out zeroed and backs with memory only once they are touched. The
/// committed part is a prefix that only grows, and [`Reservation::committed_words`] lends it as
/// atomic words: no word beyond it is reachable, and every access is atomic, so a user of the type
/// needs no `unsafe` of its own (D52). A committed page stays committed until the drop.
#[derive(Debug)]
pub struct Reservation {
    base: NonNull<u8>,
    bytes: usize,
    /// Bytes committed from the base. Every value it ever holds names a prefix a commit has made
    /// readable and writable — the committing thread stores it after its `VirtualAlloc` returned,
    /// on top of the prefix it loaded —, and nothing is decommitted before the drop.
    committed: AtomicUsize,
}

// SAFETY: a reservation is a range of the process's address space, owned by this value; nothing
// in it belongs to a thread, and `VirtualAlloc` and `VirtualFree` may be called from any thread,
// so the value may move between threads.
unsafe impl Send for Reservation {}
// SAFETY: every method takes `&self` and is safe to run on several threads at once: commits of
// overlapping ranges are allowed (committing a committed page changes nothing), the prefix only
// grows through an atomic maximum, and the lent words are atomics.
unsafe impl Sync for Reservation {}

impl Reservation {
    /// Reserves `bytes` of address space (Windows rounds the range out to whole pages), committing
    /// none of it. Zero bytes, or more than the address space has free, is the system's error.
    pub fn new(bytes: usize) -> io::Result<Reservation> {
        // SAFETY: a null address asks the system to choose the range; reserving touches no memory
        // and the result is either null (handled below) or the base of a fresh reservation of at
        // least `bytes` bytes, which this value owns from here on.
        let base = unsafe { VirtualAlloc(ptr::null_mut(), bytes, MEM_RESERVE, PAGE_NOACCESS) };
        let Some(base) = NonNull::new(base.cast::<u8>()) else {
            return Err(io::Error::last_os_error());
        };
        let reservation = Reservation {
            base,
            bytes,
            committed: AtomicUsize::new(0),
        };
        // A reservation starts at a multiple of the allocation granularity (64 KiB); the lent
        // words rely on the alignment, so it is checked rather than assumed (the drop releases).
        if base.as_ptr().align_offset(align_of::<AtomicU64>()) != 0 {
            return Err(io::Error::other(
                "a reservation's base is not aligned for a word",
            ));
        }
        Ok(reservation)
    }

    /// The number of bytes reserved, as asked.
    pub fn len(&self) -> usize {
        self.bytes
    }

    /// Whether the reservation is empty (never, since a reservation of no bytes is refused).
    pub fn is_empty(&self) -> bool {
        self.bytes == 0
    }

    /// The number of bytes committed from the start.
    pub fn committed(&self) -> usize {
        self.committed.load(Ordering::Acquire)
    }

    /// Commits the reservation's first `bytes`: the pages past the committed prefix are committed
    /// zeroed, and the prefix grows to `bytes`; a prefix that holds them already is left as it is.
    /// More bytes than the reservation holds are refused ([`io::ErrorKind::InvalidInput`]); a
    /// commit the system refuses — its commit limit reached — is the system's error and leaves the
    /// prefix as it was. Two threads may commit at once.
    pub fn commit_to(&self, bytes: usize) -> io::Result<()> {
        if bytes > self.bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "more bytes to commit than the reservation holds",
            ));
        }
        let from = self.committed.load(Ordering::Acquire);
        if bytes <= from {
            return Ok(());
        }
        // SAFETY: `from < bytes <= self.bytes`, so the range lies inside the reservation this value
        // keeps until it is dropped; committing makes its pages readable and writable — zeroed
        // where they were not committed — and alters no memory any Rust value refers to: the words
        // lent so far end at `from`, and the pages of a committed prefix keep their contents.
        let done = unsafe {
            VirtualAlloc(
                self.base.as_ptr().add(from).cast::<c_void>(),
                bytes - from,
                MEM_COMMIT,
                PAGE_READWRITE,
            )
        };
        if done.is_null() {
            return Err(io::Error::last_os_error());
        }
        // The prefix `from` named was committed before; this call committed the rest.
        self.committed.fetch_max(bytes, Ordering::Release);
        Ok(())
    }

    /// The committed prefix as atomic words: every whole word below [`Reservation::committed`],
    /// zero until something is stored. The slice is the prefix at the call; a later commit lends
    /// more words to a later call.
    pub fn committed_words(&self) -> &[AtomicU64] {
        let words = self.committed.load(Ordering::Acquire) / size_of::<AtomicU64>();
        // SAFETY: the base is aligned for `AtomicU64` (checked in `new`); the first `words` words
        // lie inside the committed prefix the counter names — its every value does (see the
        // field), and the acquire load sees the commit that stored it —, and committed pages stay
        // readable and writable until the drop, which the returned borrow of `self` cannot
        // outlive. The pages hold zeroes or what was stored through these atomics, and every bit
        // pattern is a valid `AtomicU64`; the memory is reached through this method alone, as
        // atomics (an `UnsafeCell`), so no access races and no `&mut` aliases it. The length
        // fits `isize`, since the address space holds the reservation.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr().cast::<AtomicU64>(), words) }
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        // SAFETY: `base` is the address `VirtualAlloc(MEM_RESERVE)` answered, released here once
        // and with size 0, as `MEM_RELEASE` requires; after the drop nothing can reach the range,
        // since every borrow of its words was a borrow of this value, which no longer exists.
        unsafe {
            VirtualFree(self.base.as_ptr().cast::<c_void>(), 0, MEM_RELEASE);
        }
    }
}

/// A system timer resolution asked of Windows for this process (`timeBeginPeriod`) until the
/// value is dropped (`timeEndPeriod` of the same period): the measuring feature `timer-period`
/// (ADR-025 V3; never shipped). Windows 10 2004 and later apply such a request to the process
/// that makes it — its timed waits and its sleeps end on the finer tick — rather than to the whole
/// system, and end it with the process; Windows 11 may withhold it from a process the user cannot
/// see (ADR-024 B.8), and whether it holds for `manytalk` started over SSH is what V3 measures.
#[cfg(feature = "timer-period")]
#[derive(Debug)]
pub struct TimerPeriod {
    period: u32,
}

#[cfg(feature = "timer-period")]
impl TimerPeriod {
    /// Asks for a timer resolution of `period` milliseconds; Windows' refusal (`TIMERR_NOCANDO`,
    /// a period out of the range `timeGetDevCaps` reports) is the error.
    pub fn begin(period: u32) -> io::Result<TimerPeriod> {
        // SAFETY: `timeBeginPeriod` takes a number and reads no memory of this process; every
        // request that succeeds is matched by one `timeEndPeriod` of the same period, in the drop
        // of the value this call returns.
        let result = unsafe { timeBeginPeriod(period) };
        if result == 0 {
            Ok(TimerPeriod { period })
        } else {
            Err(io::Error::other(format!(
                "timeBeginPeriod({period}) answered {result}"
            )))
        }
    }

    /// The period asked for, in milliseconds.
    pub fn period(&self) -> u32 {
        self.period
    }
}

#[cfg(feature = "timer-period")]
impl Drop for TimerPeriod {
    fn drop(&mut self) {
        // SAFETY: `timeEndPeriod` takes a number and reads no memory of this process; `period` is
        // the one `timeBeginPeriod` granted this value, ended here once.
        unsafe {
            timeEndPeriod(self.period);
        }
    }
}

/// The measuring build `placement` (ADR-025 H.4, "the real placement"; slice WS-P3.7; never
/// shipped): [`Reservation`](placement::Reservation) as above, but lending its words from an offset
/// past a 2 MiB boundary while one is set — reserved larger by 2 MiB and the offset, committed page
/// by page from the lent start as the default's are from its base, released whole. The same two
/// foreign functions, `VirtualAlloc` and `VirtualFree`; kept apart from the default's type, which
/// stays as it is, so that the default build's code does not change (H.7's D.1).
#[cfg(feature = "placement")]
pub(crate) mod placement {
    use std::ffi::c_void;
    use std::io;
    use std::ptr::{self, NonNull};
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use super::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE};
    use super::{VirtualAlloc, VirtualFree};

    /// The boundary the offset is counted from: 2 MiB, a large page.
    const BOUNDARY: usize = 2 << 20;

    /// The offset in bytes, or [`usize::MAX`] for none: lend from the reservation's base.
    static OFFSET: AtomicUsize = AtomicUsize::new(usize::MAX);

    /// Sets the offset every reservation made from now on lends its words from: `Some(b)` lends
    /// them `b` bytes past the first 2 MiB boundary inside it, `None` (the default) from its base.
    /// `mt-heap`'s `Heap::set_placement_offset` sets it, checked there (a multiple of 8 below 2 MiB).
    pub fn set_reservation_offset(offset: Option<usize>) {
        OFFSET.store(offset.unwrap_or(usize::MAX), Ordering::Release);
    }

    /// A range of address space reserved with `VirtualAlloc(MEM_RESERVE)`, lending its words from
    /// `lent` — its base, or past the first 2 MiB boundary inside it by the offset —, whose pages
    /// are committed from there as it fills and which is released with `VirtualFree` when dropped:
    /// the contract of the default build's `Reservation`, the lent start moved.
    #[derive(Debug)]
    pub struct Reservation {
        base: NonNull<u8>,
        lent: NonNull<u8>,
        bytes: usize,
        /// Bytes committed from `lent`; the default's field, counted from the lent start.
        committed: AtomicUsize,
    }

    // SAFETY: as for the default build's `Reservation`: a range of the process's address space,
    // owned by this value, which `VirtualAlloc` and `VirtualFree` may serve from any thread.
    unsafe impl Send for Reservation {}
    // SAFETY: as for the default build's: every method takes `&self`, commits of overlapping ranges
    // are allowed, the prefix only grows through an atomic maximum, and the lent words are atomics.
    unsafe impl Sync for Reservation {}

    impl Reservation {
        /// Reserves `bytes` of address space to lend — 2 MiB and the offset more while one is set
        /// —, committing none of it. Zero bytes, or more than the address space has free, is an
        /// error, as the default's is.
        pub fn new(bytes: usize) -> io::Result<Reservation> {
            if bytes == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a reservation of no bytes",
                ));
            }
            let offset = match OFFSET.load(Ordering::Acquire) {
                usize::MAX => None,
                b => Some(b),
            };
            let reserved = match offset {
                None => Some(bytes),
                Some(b) => bytes.checked_add(BOUNDARY + b),
            }
            .ok_or_else(|| io::Error::other("the reservation does not fit the address space"))?;
            // SAFETY: as in the default's `new`: a null address asks the system to choose the
            // range, reserving touches no memory, and the result is null or a fresh reservation of
            // at least `reserved` bytes, which this value owns from here on.
            let base =
                unsafe { VirtualAlloc(ptr::null_mut(), reserved, MEM_RESERVE, PAGE_NOACCESS) };
            let Some(base) = NonNull::new(base.cast::<u8>()) else {
                return Err(io::Error::last_os_error());
            };
            let skip = match offset {
                None => 0,
                Some(b) => {
                    (base.as_ptr() as usize).next_multiple_of(BOUNDARY) - base.as_ptr() as usize + b
                }
            };
            // SAFETY: `skip + bytes <= reserved` (at most 2 MiB and the offset lie before the lent
            // start), so the lent start lies inside the reservation.
            let lent = unsafe { base.add(skip) };
            let reservation = Reservation {
                base,
                lent,
                bytes,
                committed: AtomicUsize::new(0),
            };
            if lent.as_ptr().align_offset(align_of::<AtomicU64>()) != 0 {
                return Err(io::Error::other(
                    "a reservation's lent start is not aligned for a word",
                ));
            }
            Ok(reservation)
        }

        /// The number of bytes lent, as asked.
        pub fn len(&self) -> usize {
            self.bytes
        }

        /// Whether the reservation lends nothing (never: one of no bytes is refused).
        pub fn is_empty(&self) -> bool {
            self.bytes == 0
        }

        /// The number of bytes committed from the lent start.
        pub fn committed(&self) -> usize {
            self.committed.load(Ordering::Acquire)
        }

        /// Commits the first `bytes` from the lent start, as the default's `commit_to` commits
        /// them from its base: the pages past the committed prefix (Windows rounds the range out
        /// to whole pages), zeroed, the prefix growing to `bytes`.
        pub fn commit_to(&self, bytes: usize) -> io::Result<()> {
            if bytes > self.bytes {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "more bytes to commit than the reservation holds",
                ));
            }
            let from = self.committed.load(Ordering::Acquire);
            if bytes <= from {
                return Ok(());
            }
            // SAFETY: `from < bytes <= self.bytes`, and the lent bytes lie inside the reservation
            // this value keeps until its drop; committing makes the pages readable and writable
            // and alters no memory any Rust value refers to (the default's argument).
            let done = unsafe {
                VirtualAlloc(
                    self.lent.as_ptr().add(from).cast::<c_void>(),
                    bytes - from,
                    MEM_COMMIT,
                    PAGE_READWRITE,
                )
            };
            if done.is_null() {
                return Err(io::Error::last_os_error());
            }
            self.committed.fetch_max(bytes, Ordering::Release);
            Ok(())
        }

        /// The committed prefix from the lent start as atomic words.
        pub fn committed_words(&self) -> &[AtomicU64] {
            let words = self.committed.load(Ordering::Acquire) / size_of::<AtomicU64>();
            // SAFETY: as in the default's `committed_words`, from the lent start: aligned for a
            // word (checked in `new`), the first `words` words inside the committed prefix, which
            // stays readable and writable until the drop the borrow cannot outlive, and reached as
            // atomics alone.
            unsafe { std::slice::from_raw_parts(self.lent.as_ptr().cast::<AtomicU64>(), words) }
        }
    }

    impl Drop for Reservation {
        fn drop(&mut self) {
            // SAFETY: `base` is the address `VirtualAlloc(MEM_RESERVE)` answered, released once
            // here with size 0, as `MEM_RELEASE` requires; no borrow of the lent words outlives
            // the value.
            unsafe {
                VirtualFree(self.base.as_ptr().cast::<c_void>(), 0, MEM_RELEASE);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// ADR-025 H.4: with an offset set, the lent words begin that far past a 2 MiB boundary
        /// and are committed from there; without one, from the reservation's base. One test, since
        /// the offset is the process's setting.
        #[test]
        fn a_reservation_lends_from_its_offset() {
            for b in [0usize, 16, 2048] {
                set_reservation_offset(Some(b));
                let reservation = Reservation::new(16 << 20).unwrap();
                assert_eq!(reservation.len(), 16 << 20);
                assert!(reservation.committed_words().is_empty());
                reservation.commit_to(5000).unwrap();
                let words = reservation.committed_words();
                assert_eq!(words.len(), 5000 / 8);
                assert_eq!(words.as_ptr() as usize % BOUNDARY, b, "offset {b}");
                words[624].store(7, Ordering::Relaxed);
                reservation.commit_to(1 << 20).unwrap();
                assert_eq!(
                    reservation.committed_words()[624].load(Ordering::Relaxed),
                    7
                );
                assert!(reservation.commit_to((16 << 20) + 1).is_err());
            }
            set_reservation_offset(None);
            let plain = Reservation::new(1 << 20).unwrap();
            plain.commit_to(8).unwrap();
            assert_eq!(plain.committed_words().as_ptr() as usize % (64 << 10), 0);
            assert!(Reservation::new(0).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::os::windows::io::{AsHandle, AsSocket};

    #[test]
    fn entropy_fills_the_buffer() {
        let mut first = [0u8; 32];
        let mut second = [0u8; 32];
        fill_random(&mut first).unwrap();
        fill_random(&mut second).unwrap();
        assert_ne!(first, second, "two draws of 256 bits differ");
        assert_ne!(first, [0u8; 32]);
        fill_random(&mut []).unwrap();
    }

    #[test]
    fn file_types_tell_a_pipe_from_nul_and_a_file() {
        let dir = std::env::temp_dir().join(format!("mt-platform-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(dir.join("probe.txt")).unwrap();
        assert_eq!(file_type(file.as_handle()), FileType::Disk);
        drop(file);
        let nul = std::fs::File::open("NUL").unwrap();
        assert_eq!(file_type(nul.as_handle()), FileType::Char);
        let (reader, writer) = std::io::pipe().unwrap();
        assert_eq!(file_type(reader.as_handle()), FileType::Pipe);
        assert_eq!(file_type(writer.as_handle()), FileType::Pipe);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        // A socket is a handle too; `GetFileType` reports it as a pipe.
        let socket = client.as_socket();
        // SAFETY: the test borrows the socket's handle for one call while `client` lives.
        let handle =
            unsafe { BorrowedHandle::borrow_raw(socket.as_raw_socket() as usize as *mut c_void) };
        assert_eq!(file_type(handle), FileType::Pipe);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_socket_is_readable_when_data_or_the_peers_close_arrives() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let wait = |stream: &TcpStream, millis| {
            wait_readable(stream.as_socket(), Duration::from_millis(millis)).unwrap()
        };
        assert_eq!(wait(&server, 30), Readiness::TimedOut, "nothing sent yet");
        assert_eq!(
            wait(&server, 0),
            Readiness::TimedOut,
            "a zero timeout only looks"
        );
        client.write_all(b"ping").unwrap();
        assert_eq!(wait(&server, 5_000), Readiness::Readable);
        let mut buffer = [0u8; 16];
        assert_eq!(server.read(&mut buffer).unwrap(), 4);
        assert_eq!(&buffer[..4], b"ping");
        assert_eq!(
            wait(&server, 30),
            Readiness::TimedOut,
            "everything was read"
        );
        drop(client);
        assert_eq!(
            wait(&server, 5_000),
            Readiness::Readable,
            "the peer's close"
        );
        assert_eq!(
            server.read(&mut buffer).unwrap(),
            0,
            "the end of the stream"
        );
    }

    #[test]
    fn a_reservation_commits_its_prefix_and_lends_it_as_words() {
        const GIB: usize = 1 << 30;
        const MIB: usize = 1 << 20;
        let reservation = Reservation::new(4 * GIB).unwrap();
        assert_eq!(reservation.len(), 4 * GIB);
        assert!(!reservation.is_empty());
        assert_eq!(reservation.committed(), 0);
        assert!(reservation.committed_words().is_empty());
        reservation.commit_to(4096).unwrap();
        let words = reservation.committed_words();
        assert_eq!(words.len(), 512);
        assert_eq!(
            words.as_ptr() as usize % 65_536,
            0,
            "the allocation granularity"
        );
        assert_eq!(
            words[0].load(Ordering::Relaxed),
            0,
            "a committed page starts zeroed"
        );
        words[0].store(7, Ordering::Relaxed);
        reservation.commit_to(64 * MIB + 100).unwrap();
        let words = reservation.committed_words();
        assert_eq!(words.len(), (64 * MIB + 100) / 8, "whole words only");
        assert_eq!(
            words[0].load(Ordering::Relaxed),
            7,
            "a commit keeps what was stored"
        );
        words[words.len() - 1].store(9, Ordering::Relaxed);
        assert_eq!(words[words.len() - 1].load(Ordering::Relaxed), 9);
        reservation.commit_to(100).unwrap();
        assert_eq!(
            reservation.committed(),
            64 * MIB + 100,
            "the prefix never shrinks"
        );
        let beyond = reservation.commit_to(4 * GIB + 1).unwrap_err();
        assert_eq!(beyond.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            reservation.committed(),
            64 * MIB + 100,
            "a refused commit changes nothing"
        );
        reservation.commit_to(4 * GIB).unwrap();
        assert_eq!(reservation.committed_words().len(), 4 * GIB / 8);
        assert!(
            Reservation::new(0).is_err(),
            "a reservation of nothing is refused"
        );
    }

    #[test]
    fn a_reservation_is_committed_by_several_threads_at_once() {
        const MIB: usize = 1 << 20;
        let reservation = std::sync::Arc::new(Reservation::new(16 * MIB).unwrap());
        let workers: Vec<_> = (1..=8)
            .map(|i| {
                let reservation = std::sync::Arc::clone(&reservation);
                std::thread::spawn(move || {
                    reservation.commit_to(i * MIB).unwrap();
                    let words = reservation.committed_words();
                    assert!(words.len() >= i * MIB / 8);
                    words[i * MIB / 8 - 1].store(i as u64, Ordering::Relaxed);
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(reservation.committed(), 8 * MIB);
        let words = reservation.committed_words();
        for i in 1..=8 {
            assert_eq!(words[i * MIB / 8 - 1].load(Ordering::Relaxed), i as u64);
        }
    }

    /// ADR-025 V3: a 1 ms period is granted and ended with its value; a period of 0 is out of
    /// range; with the period held, a 1 ms `park_timeout` no longer waits for the 15.6 ms tick.
    #[cfg(feature = "timer-period")]
    #[test]
    fn a_timer_period_is_asked_and_ended() {
        let period = TimerPeriod::begin(1).expect("a 1 ms period");
        assert_eq!(period.period(), 1);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            std::thread::park_timeout(Duration::from_millis(1));
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(200),
            "20 waits of 1 ms took {elapsed:?} with the period held"
        );
        drop(period);
        assert!(TimerPeriod::begin(0).is_err(), "a period of 0 is refused");
    }
}
