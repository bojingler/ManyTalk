//! The Windows half of the crate: six foreign functions of the system's DLLs behind four safe
//! wrappers, each call in one `unsafe` block, and a reservation's committed words lent as a slice
//! — or, as a [`ReservedTable`], its committed elements (slice WS-RC3) — (see the crate
//! documentation); in a measuring build with the feature `timer-period` two more,
//! `timeBeginPeriod` and `timeEndPeriod`, behind [`TimerPeriod`] (ADR-025 V3).
//!
//! Its module `timer` holds six more, of `kernel32`, behind [`HighResolutionTimer`]: the wait of
//! the scheduler's timer thread (ADR-026 B.4; the owner's decision D62). Its module `console` one
//! more, `SetConsoleCtrlHandler` of `kernel32`, behind `on_termination`: a console's Ctrl-C,
//! Ctrl-Break and closed window (the administrator's decision D139; slice WS-MC4).

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, AsRawSocket, BorrowedHandle, BorrowedSocket};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

pub(crate) mod console;
mod system;
mod timer;

pub(crate) use system::{
    active_processor_count, current_processor_number, job_memory_limit, pin_thread,
    processor_information, set_group_affinity, total_physical_memory,
};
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
pub(crate) struct PollFd {
    pub(crate) fd: usize,
    pub(crate) events: i16,
    pub(crate) revents: i16,
}

/// `POLLRDNORM`: normal data may be read without blocking. The error conditions (`POLLERR`,
/// `POLLHUP`, `POLLNVAL`) are always reported and need not be asked for.
pub(crate) const POLLRDNORM: i16 = 0x0100;

/// `POLLWRNORM`: normal data may be written without blocking.
pub(crate) const POLLWRNORM: i16 = 0x0010;

const FILE_TYPE_DISK: u32 = 0x0001;
const FILE_TYPE_CHAR: u32 = 0x0002;
const FILE_TYPE_PIPE: u32 = 0x0003;
const FILE_TYPE_REMOTE: u32 = 0x8000;

const MEM_COMMIT: u32 = 0x0000_1000;
const MEM_RESERVE: u32 = 0x0000_2000;
const MEM_DECOMMIT: u32 = 0x0000_4000;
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
    match poll_sockets(std::slice::from_mut(&mut entry), millis)? {
        0 => Ok(Readiness::TimedOut),
        _ => Ok(Readiness::Readable),
    }
}

/// `WSAPoll` over `entries`, at most `millis` milliseconds: how many have `revents` set. The caller
/// keeps every socket the entries name open for the call ([`wait_readable`] and
/// [`crate::SocketSet`] borrow them).
pub(crate) fn poll_sockets(entries: &mut [PollFd], millis: i32) -> io::Result<usize> {
    let count =
        u32::try_from(entries.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: the pointer and the count describe `entries`, a live slice of `WSAPOLLFD`s this call
    // borrows exclusively; `WSAPoll` reads each and writes its `revents` alone, and keeps no
    // pointer after it returns.
    let ready = unsafe { WSAPoll(entries.as_mut_ptr(), count, millis) };
    usize::try_from(ready).map_err(|_| {
        // SAFETY: `WSAGetLastError` takes no argument and only reads the calling thread's last
        // Winsock error, which the failed `WSAPoll` above set.
        let code = unsafe { WSAGetLastError() };
        io::Error::from_raw_os_error(code)
    })
}

/// A range of address space reserved with `VirtualAlloc(MEM_RESERVE)` whose pages are committed
/// from its start as it fills and released with `VirtualFree` when dropped (ADR-024 B.6): a
/// semispace of the heap, whose chunks are carved off the reservation's own bump pointer
/// ([`Reservation::carve`]; ADR-027 B.1 (ii), the form ADR-026 B.1 (d) designed).
///
/// Reserving charges nothing against the system's commit limit; committing charges the committed
/// pages, which Windows hands out zeroed and backs with memory only once they are touched. The
/// committed part is a prefix that only grows; the carved part, below the bump pointer, lies inside
/// it, since a carve commits its words before it moves the pointer. [`Reservation::carved_words`]
/// lends the carved part as atomic words and [`Reservation::committed_words`] the committed one: no
/// word beyond the committed prefix is reachable, and every access is atomic, so a user of the type
/// needs no `unsafe` of its own (D52). A committed page stays committed until the drop, or until
/// [`Reservation::decommit_from`] gives it back (ADR-032 E.3; slice WS-R1P.3): an `unsafe` method
/// that decommits past the bump pointer alone, after lowering the committed prefix, and whose
/// caller keeps every slice lent over the pages it gives back unused until they are committed
/// again (the heap's idle semispace between rounds).
#[derive(Debug)]
pub struct Reservation {
    base: NonNull<u8>,
    bytes: usize,
    /// Bytes past which a commit is refused as the system refuses one at its commit limit: the
    /// reservation's, fewer for the tests of a refused commit ([`Reservation::with_commit_limit`]).
    commit_limit: usize,
    /// Bytes committed from the base. Every value it ever holds names a prefix a commit has made
    /// readable and writable — the committing thread stores it after its `VirtualAlloc` returned,
    /// on top of the prefix it loaded —; a decommit ([`Reservation::decommit_from`]) lowers it by
    /// a release store before it decommits the pages above, so it never names a decommitted page.
    committed: AtomicUsize,
    /// Words carved from the base: the bump pointer. Every value it holds lies within the
    /// committed prefix: a carve stores it by a compare-and-swap made after the carve's words were
    /// committed ([`Reservation::carve`]), and a [reset](Reservation::reset) stores zero.
    carved: AtomicUsize,
}

// SAFETY: a reservation is a range of the process's address space, owned by this value; nothing
// in it belongs to a thread, and `VirtualAlloc` and `VirtualFree` may be called from any thread,
// so the value may move between threads.
unsafe impl Send for Reservation {}
// SAFETY: every method takes `&self` and is safe to run on several threads at once: commits of
// overlapping ranges are allowed (committing a committed page changes nothing), the committed
// prefix only grows through an atomic maximum, the bump pointer moves by a compare-and-swap made
// after its words were committed or back to zero, and the lent words are atomics.
unsafe impl Sync for Reservation {}

/// Bytes of a word of the lent slices.
const WORD: usize = size_of::<AtomicU64>();

/// Bytes of a page as a decommit counts them: Windows' page on x86-64 and ARM64.
const PAGE: usize = 4096;

impl Reservation {
    /// Reserves `bytes` of address space (Windows rounds the range out to whole pages), committing
    /// none of it. Zero bytes, or more than the address space has free, is the system's error.
    pub fn new(bytes: usize) -> io::Result<Reservation> {
        Reservation::with_commit_limit(bytes, bytes)
    }

    /// Reserves `bytes` as [`Reservation::new`] does, refusing every commit past `commit_limit`
    /// bytes as the system refuses one at its commit limit: the tests of a refused commit.
    pub fn with_commit_limit(bytes: usize, commit_limit: usize) -> io::Result<Reservation> {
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
            commit_limit: commit_limit.min(bytes),
            committed: AtomicUsize::new(0),
            carved: AtomicUsize::new(0),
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

    /// The number of bytes committed from the start. Inlined into its callers' crates, as
    /// [`Reservation::committed_words`] is (ADR-026 B.1 (c)).
    #[inline]
    pub fn committed(&self) -> usize {
        self.committed.load(Ordering::Acquire)
    }

    /// Commits the reservation's first `bytes`: the pages past the committed prefix are committed
    /// zeroed, and the prefix grows to `bytes`; a prefix that holds them already is left as it is.
    /// More bytes than the reservation holds are refused ([`io::ErrorKind::InvalidInput`]); a
    /// commit the system refuses — its commit limit reached, or the one
    /// [`with_commit_limit`](Reservation::with_commit_limit) sets — is an error and leaves the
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
        if bytes > self.commit_limit {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "the reservation's commit limit",
            ));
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
    ///
    /// Inlined into its callers' crates (ADR-026 B.1 (c), ADR-027 B.1 (ii)): the release profile
    /// builds without LTO (ADR-021 E.4 c) — one codegen unit a crate changes no call into another
    /// (ADR-027 Found 3) —, and without the attribute every word access of the heap's semispaces
    /// was a call into this crate — an acquire load, a shift and the slice, then the caller's
    /// bounds check —, which kept the compiler from hoisting either out of the heap's loops. The
    /// heap's operations borrow [`Reservation::carved_words`] since ADR-027 B.1 (ii); this prefix
    /// serves the commits ahead of a copy, the tests and the measuring build `placement`.
    #[inline]
    pub fn committed_words(&self) -> &[AtomicU64] {
        let words = self.committed.load(Ordering::Acquire) / WORD;
        // SAFETY: the base is aligned for `AtomicU64` (checked in `new`); the first `words` words
        // lie inside the committed prefix the counter names — its every value does (see the
        // field), and the acquire load sees the commit that stored it —, and committed pages stay
        // readable and writable until the drop, which the returned borrow of `self` cannot
        // outlive, or until `decommit_from` gives back those above its bytes — after lowering the
        // prefix, and under its contract that no slice lent over them is used until they are
        // committed again (ADR-032 E.3: the heap's idle semispace between rounds, whose leader
        // cancels and joins the give-back before a round opens; `mt_heap`'s `Background`). The
        // pages hold zeroes or what was stored through these atomics, and every bit
        // pattern is a valid `AtomicU64`; the memory is reached through this value's slices
        // alone, as atomics (an `UnsafeCell`), so no access races and no `&mut` aliases it. The
        // length fits `isize`, since the address space holds the reservation.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr().cast::<AtomicU64>(), words) }
    }

    /// The words carved off the reservation so far: its bump pointer (ADR-027 B.1 (ii)).
    /// Inlined into its callers' crates, as the lent slices are.
    #[inline]
    pub fn carved(&self) -> usize {
        self.carved.load(Ordering::Acquire)
    }

    /// The address of the bump pointer (an `AtomicUsize` of the words carved), which the JIT's
    /// compiled code reads as `locate`'s bound (ADR-036 B.7 on Windows; slice WS-J2a): an integer,
    /// never a reference, so that safe code cannot store through it. Every value the pointer holds
    /// lies within the committed prefix (see the field), and words below it are never decommitted.
    pub fn carved_address(&self) -> usize {
        std::ptr::from_ref(&self.carved) as usize
    }

    /// Carves `words` words off the bump pointer, below `limit` words and the reservation's own,
    /// committing them first — the pages up to the carve's end and `step` words beyond, within the
    /// limit and the reservation, or the carve's own words alone when the system refuses the step
    /// —, and answers the carve's first word (ADR-027 B.1 (ii); the carve of ADR-024 B.6). `None`,
    /// with nothing carved, when the words do not fit below the limit or the system refuses to
    /// commit even the carve's own. Several threads may carve at once: each carve is one
    /// compare-and-swap of the bump pointer, made after its words were committed, so every word
    /// below the pointer lies in the committed prefix.
    ///
    /// The step stops at the limit (ADR-034 C.6, ADR-024 B.6 as amended; the administrator's
    /// decision D124, slice WS-RC4): no carve can pass the limit, so nothing past it is committed
    /// ahead of one — the heap's mutators carve below their threshold, whose commit charge between
    /// two collections stays within what the rule step counted.
    pub fn carve(&self, words: usize, limit: usize, step: usize) -> Option<usize> {
        let limit = limit.min(self.bytes / WORD);
        let mut start = self.carved.load(Ordering::Relaxed);
        loop {
            let end = start.checked_add(words)?;
            if end > limit || !self.commit_below(end, step, limit) {
                return None;
            }
            match self
                .carved
                .compare_exchange_weak(start, end, Ordering::AcqRel, Ordering::Relaxed)
            {
                Ok(_) => return Some(start),
                Err(seen) => start = seen,
            }
        }
    }

    /// Whether the words below `end` (at most `limit`, itself at most the reservation's) are
    /// committed, committing them and `step` words beyond, within `limit`, first unless the
    /// prefix holds them.
    #[inline]
    fn commit_below(&self, end: usize, step: usize, limit: usize) -> bool {
        end * WORD <= self.committed.load(Ordering::Acquire) || self.commit_ahead(end, step, limit)
    }

    /// Commits the words below `end` and `step` words beyond within `limit` (at most the
    /// reservation's), or the words below `end` alone when the system refuses the step; whether
    /// the words below `end` are committed.
    #[cold]
    fn commit_ahead(&self, end: usize, step: usize, limit: usize) -> bool {
        let stepped = end.saturating_add(step).min(limit);
        self.commit_to(stepped * WORD).is_ok()
            || (stepped > end && self.commit_to(end * WORD).is_ok())
    }

    /// Empties the carved part: the bump pointer back to the base (the heap's to-space before a
    /// collection). The pages stay committed, so a borrow of the carved words made before stays
    /// one of committed words.
    pub fn reset(&self) {
        self.carved.store(0, Ordering::Release);
    }

    /// The carved part as atomic words: every word below the bump pointer
    /// ([`Reservation::carved`]), each inside the committed prefix (ADR-027 B.1 (ii)): what every
    /// operation of the heap borrows once on Windows, inlined into its callers' crates. The slice
    /// is the carved part at the call; a later carve lends more words to a later call.
    #[inline]
    pub fn carved_words(&self) -> &[AtomicU64] {
        let words = self.carved.load(Ordering::Acquire);
        // SAFETY: the base is aligned for `AtomicU64` (checked in `new`). The first `words` words
        // lie inside the committed prefix: every value the bump pointer holds was stored either by
        // a reset — zero — or by a carve's compare-and-swap after the carve's words had been
        // committed, by its own `commit_to` or by a commit whose release store of the prefix the
        // carve's acquire load saw (`commit_below`), and nothing below the bump pointer is
        // decommitted before the drop: `decommit_from` refuses carved words above its bytes and
        // gives back pages past them alone (ADR-032 E.3; slice WS-R1P.3), its caller keeping any
        // older slice that reaches above them unused until they are committed again; the acquire
        // load here sees the compare-and-swap that stored the value, and with it that commit.
        // Committed pages below the pointer stay readable and writable until the drop, which the
        // returned borrow of `self` cannot outlive. The pages hold zeroes or what was stored
        // through these atomics, every bit pattern is a valid `AtomicU64`, and the memory is
        // reached through this value's slices alone, as atomics (an `UnsafeCell`), so no access
        // races and no `&mut` aliases it. The length fits `isize`, since the address space holds
        // the reservation.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr().cast::<AtomicU64>(), words) }
    }

    /// Gives memory back (ADR-032 E.3; the owner's decision D94, question 13): lowers the
    /// committed prefix to `bytes`, rounded up to a whole page, by a release store, then decommits
    /// the pages above it that were committed (`VirtualFree` with `MEM_DECOMMIT`), which leave
    /// the process's commit charge. Answers the bytes the prefix lost; 0, with nothing done,
    /// when the prefix ends there already. A later [`commit_to`](Self::commit_to) or
    /// [`carve`](Self::carve) commits the pages again, zeroed. More bytes than the reservation
    /// holds, or carved words above the rounded `bytes` (the bump pointer past it), are refused
    /// ([`io::ErrorKind::InvalidInput`]) with nothing done. A decommit the system refuses is the
    /// error, the prefix staying lowered: its pages stay committed, which a later commit leaves
    /// as they are.
    ///
    /// # Safety
    ///
    /// The decommitted pages are unmapped: a word of them read or written through a slice lent
    /// before would fault. So the caller guarantees, from the call until the words above `bytes`
    /// are committed again by a later `commit_to` or `carve`:
    ///
    /// - no slice this reservation lent ([`committed_words`](Self::committed_words),
    ///   [`carved_words`](Self::carved_words)) that reaches above `bytes` is used, and none lent
    ///   during the call;
    /// - no other thread commits or carves while the call runs: a commit or a carve that read the
    ///   prefix before it was lowered would take the pages above it for committed.
    ///
    /// (For the heap: the idle semispace after its reset, between rounds, while no view of it
    /// exists; ADR-032 E.3. Slice WS-R1P.3 states the heap's argument at its call.)
    pub unsafe fn decommit_from(&self, bytes: usize) -> io::Result<usize> {
        let Some(from) = bytes
            .checked_next_multiple_of(PAGE)
            .filter(|&from| from <= self.bytes)
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "more bytes to keep than the reservation holds",
            ));
        };
        if self.carved.load(Ordering::Acquire) * WORD > from {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "carved words above the bytes to keep",
            ));
        }
        let committed = self.committed.load(Ordering::Acquire);
        if committed <= from {
            return Ok(0);
        }
        self.committed.store(from, Ordering::Release);
        // SAFETY: `from` is page-aligned (the base is aligned to the allocation granularity) and
        // `from < committed <= self.bytes`, so the range lies inside the reservation this value
        // keeps and ends inside its committed prefix; `MEM_DECOMMIT` unmaps the whole pages that
        // hold its bytes, all at or above `from`, so no word below `from` is touched. No Rust
        // value reaches the words above: by this function's contract no slice lent over them is
        // used until they are committed again, and the prefix lowered above (release) keeps every
        // later slice below `from`.
        let done = unsafe {
            VirtualFree(
                self.base.as_ptr().add(from).cast::<c_void>(),
                committed - from,
                MEM_DECOMMIT,
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(committed - from)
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

/// A [`Reservation`] lent as a table of `T` (ADR-034 A.9, C.4, C.5; slice WS-RC3): the sliding
/// compaction's side tables on the heap's reservation arm — its bitmap, its block offsets and its
/// region records, each a table of its own —, whose pages are committed ahead of a compaction's
/// mark, up to the share of the words it covers, and decommitted when the heap gives them back.
///
/// The reservation's own commit and decommit do the work ([`Reservation::commit_to`],
/// [`Reservation::decommit_from`]), so no foreign function is added; its bump pointer is never
/// carved. The table is lent by its committed prefix alone, as whole elements
/// ([`ReservedTable::committed_elements`]), and never as words: the memory is reached as `T`'s
/// atomics and nothing else, each valid at zero ([`Atomics`](crate::Atomics)), which is what a
/// commit hands out and what a decommitted page reads when it is committed again.
#[derive(Debug)]
pub struct ReservedTable<T: crate::Atomics> {
    reservation: Reservation,
    /// Elements reserved.
    len: usize,
    elements: std::marker::PhantomData<[T]>,
}

impl<T: crate::Atomics> ReservedTable<T> {
    /// Reserves `len` elements of address space, committing none: zero elements, a zero-sized
    /// `T`, or more than the address space has free, is an error.
    pub fn new(len: usize) -> io::Result<ReservedTable<T>> {
        ReservedTable::with_commit_limit(len, len)
    }

    /// Reserves `len` elements as [`ReservedTable::new`] does, refusing every commit past
    /// `commit_limit` elements as the system refuses one at its commit limit: the tests of a
    /// refused commit ([`Reservation::with_commit_limit`]).
    pub fn with_commit_limit(len: usize, commit_limit: usize) -> io::Result<ReservedTable<T>> {
        let size = size_of::<T>();
        let invalid = |what| io::Error::new(io::ErrorKind::InvalidInput, what);
        if size == 0 {
            return Err(invalid("a table of zero-sized elements"));
        }
        let bytes = len
            .checked_mul(size)
            .ok_or_else(|| invalid("more elements than the address space holds"))?;
        let reservation = Reservation::with_commit_limit(bytes, commit_limit.saturating_mul(size))?;
        // The base is a multiple of the allocation granularity (64 KiB); checked against the
        // element's alignment rather than assumed (the drop releases).
        if reservation.base.as_ptr().align_offset(align_of::<T>()) != 0 {
            return Err(io::Error::other(
                "a reservation's base is not aligned for the table's elements",
            ));
        }
        Ok(ReservedTable {
            reservation,
            len,
            elements: std::marker::PhantomData,
        })
    }

    /// The elements reserved, as asked.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the table is empty (never, since a reservation of no bytes is refused).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The whole elements committed from the start.
    #[inline]
    pub fn committed(&self) -> usize {
        self.reservation.committed() / size_of::<T>()
    }

    /// Commits the table's first `elements` elements, zeroed where they were not committed
    /// ([`Reservation::commit_to`]): more than the table holds is refused
    /// ([`io::ErrorKind::InvalidInput`]); a commit the system refuses — its commit limit reached,
    /// or the one [`with_commit_limit`](Self::with_commit_limit) sets — is an error and leaves the
    /// prefix as it was. Two threads may commit at once.
    pub fn commit_to(&self, elements: usize) -> io::Result<()> {
        if elements > self.len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "more elements to commit than the table holds",
            ));
        }
        self.reservation.commit_to(elements * size_of::<T>())
    }

    /// The committed prefix as elements: every whole element below the committed bytes, each its
    /// atomics' zeroes until something is stored. The slice is the prefix at the call; a later
    /// commit lends more elements to a later call. Inlined into its callers' crates, as
    /// [`Reservation::committed_words`] is: the heap borrows it once for a compaction's stop.
    #[inline]
    pub fn committed_elements(&self) -> &[T] {
        let elements = self.committed();
        // SAFETY: the base is aligned for `T` (checked in `with_commit_limit`), and `T` is not
        // zero-sized. The first `elements` elements lie inside the committed bytes the counter
        // names — its every value names a prefix a commit made readable and writable, and the
        // acquire load sees the commit that stored it (`Reservation::committed`) —, and committed
        // pages stay readable and writable until the drop, which the returned borrow of `self`
        // cannot outlive, or until `decommit_from` gives back those above its elements — after
        // lowering the prefix, and under its contract that no slice lent over them is used until
        // they are committed again. The memory is reached through this value's slices alone, as
        // `T` — the reservation inside is never lent as words —, so it holds zeroes or what was
        // stored through `T`'s atomics, and by `Atomics`' contract every byte of an element that
        // is not padding belongs to an atomic valid at zero: each element is a valid `T`, every
        // access atomic (an `UnsafeCell`), so no access races and no `&mut` aliases it. The length
        // fits `isize`, since the address space holds the reservation.
        unsafe { std::slice::from_raw_parts(self.reservation.base.as_ptr().cast::<T>(), elements) }
    }

    /// Gives the pages from element `elements` on back ([`Reservation::decommit_from`]: the
    /// committed prefix lowered by a release store, then `VirtualFree` with `MEM_DECOMMIT` over the
    /// whole pages above it), and answers the bytes the prefix lost; 0, with nothing done, where it
    /// ends there already. A later [`commit_to`](Self::commit_to) commits the pages again, zeroed.
    /// More elements than the table holds are refused ([`io::ErrorKind::InvalidInput`]).
    ///
    /// # Safety
    ///
    /// [`Reservation::decommit_from`]'s: from the call until the elements from `elements` on are
    /// committed again, no slice this table lent ([`committed_elements`](Self::committed_elements))
    /// that reaches past `elements` is used, none is lent during the call, and no other thread
    /// commits while the call runs. (For the heap: inside a collection's pause, the compaction's
    /// threads gone and the work between rounds, which touches the tables ahead, cancelled and
    /// joined; ADR-034 C.5, ADR-032 E.3.)
    pub unsafe fn decommit_from(&self, elements: usize) -> io::Result<usize> {
        if elements > self.len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "more elements to keep than the table holds",
            ));
        }
        // SAFETY: the caller keeps `decommit_from`'s contract for every slice this table lent,
        // the only slices over the reservation (its words are never lent); its bump pointer is
        // never carved, so no carved word lies above the bytes kept.
        unsafe { self.reservation.decommit_from(elements * size_of::<T>()) }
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

    use super::{
        MEM_COMMIT, MEM_DECOMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE,
    };
    use super::{PAGE, VirtualAlloc, VirtualFree};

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
    /// are committed from there as it fills, whose chunks are carved off its own bump pointer, and
    /// which is released with `VirtualFree` when dropped: the contract of the default build's
    /// `Reservation`, the lent start moved.
    #[derive(Debug)]
    pub struct Reservation {
        base: NonNull<u8>,
        lent: NonNull<u8>,
        bytes: usize,
        /// The default's field: bytes from `lent` past which a commit is refused.
        commit_limit: usize,
        /// Bytes committed from `lent`; the default's field, counted from the lent start.
        committed: AtomicUsize,
        /// Words carved from `lent`: the default's bump pointer, inside the committed prefix.
        carved: AtomicUsize,
    }

    // SAFETY: as for the default build's `Reservation`: a range of the process's address space,
    // owned by this value, which `VirtualAlloc` and `VirtualFree` may serve from any thread.
    unsafe impl Send for Reservation {}
    // SAFETY: as for the default build's: every method takes `&self`, commits of overlapping ranges
    // are allowed, the prefix only grows through an atomic maximum, the bump pointer moves by a
    // compare-and-swap made after its words were committed or back to zero, and the lent words are
    // atomics.
    unsafe impl Sync for Reservation {}

    /// Bytes of a word of the lent slices.
    const WORD: usize = size_of::<AtomicU64>();

    impl Reservation {
        /// Reserves `bytes` of address space to lend — 2 MiB and the offset more while one is set
        /// —, committing none of it. Zero bytes, or more than the address space has free, is an
        /// error, as the default's is.
        pub fn new(bytes: usize) -> io::Result<Reservation> {
            Reservation::with_commit_limit(bytes, bytes)
        }

        /// Reserves `bytes` as [`Reservation::new`] does, refusing every commit past
        /// `commit_limit` bytes from the lent start, as the default's does.
        pub fn with_commit_limit(bytes: usize, commit_limit: usize) -> io::Result<Reservation> {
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
                commit_limit: commit_limit.min(bytes),
                committed: AtomicUsize::new(0),
                carved: AtomicUsize::new(0),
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

        /// The number of bytes committed from the lent start; inlined as the default's is
        /// (ADR-026 B.1 (c)), so that the measuring build's access path stays the default's.
        #[inline]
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
            if bytes > self.commit_limit {
                return Err(io::Error::new(
                    io::ErrorKind::OutOfMemory,
                    "the reservation's commit limit",
                ));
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

        /// The committed prefix from the lent start as atomic words; inlined as the default's is
        /// (ADR-026 B.1 (c); H.4: the offset adds nothing to a word access).
        #[inline]
        pub fn committed_words(&self) -> &[AtomicU64] {
            let words = self.committed.load(Ordering::Acquire) / size_of::<AtomicU64>();
            // SAFETY: as in the default's `committed_words`, from the lent start: aligned for a
            // word (checked in `new`), the first `words` words inside the committed prefix, which
            // stays readable and writable until the drop the borrow cannot outlive, and reached as
            // atomics alone.
            unsafe { std::slice::from_raw_parts(self.lent.as_ptr().cast::<AtomicU64>(), words) }
        }

        /// The words carved off so far, from the lent start (the default's `carved`).
        #[inline]
        pub fn carved(&self) -> usize {
            self.carved.load(Ordering::Acquire)
        }

        /// The address of the bump pointer, as the default's (ADR-036 B.7; slice WS-J2a): an
        /// integer, never a reference.
        pub fn carved_address(&self) -> usize {
            std::ptr::from_ref(&self.carved) as usize
        }

        /// Carves `words` words off the bump pointer below `limit`, committing ahead first, as
        /// the default's `carve` does from its base, the step within the limit (ADR-034 C.6).
        pub fn carve(&self, words: usize, limit: usize, step: usize) -> Option<usize> {
            let limit = limit.min(self.bytes / WORD);
            let mut start = self.carved.load(Ordering::Relaxed);
            loop {
                let end = start.checked_add(words)?;
                if end > limit || !self.commit_below(end, step, limit) {
                    return None;
                }
                match self.carved.compare_exchange_weak(
                    start,
                    end,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => return Some(start),
                    Err(seen) => start = seen,
                }
            }
        }

        /// The default's `commit_below`.
        #[inline]
        fn commit_below(&self, end: usize, step: usize, limit: usize) -> bool {
            end * WORD <= self.committed.load(Ordering::Acquire)
                || self.commit_ahead(end, step, limit)
        }

        /// The default's `commit_ahead`.
        #[cold]
        fn commit_ahead(&self, end: usize, step: usize, limit: usize) -> bool {
            let stepped = end.saturating_add(step).min(limit);
            self.commit_to(stepped * WORD).is_ok()
                || (stepped > end && self.commit_to(end * WORD).is_ok())
        }

        /// The bump pointer back to the lent start; the pages stay committed.
        pub fn reset(&self) {
            self.carved.store(0, Ordering::Release);
        }

        /// The carved part from the lent start as atomic words (the default's `carved_words`).
        #[inline]
        pub fn carved_words(&self) -> &[AtomicU64] {
            let words = self.carved.load(Ordering::Acquire);
            // SAFETY: as in the default's `carved_words`, from the lent start: aligned for a word
            // (checked in `new`), the first `words` words inside the committed prefix — the bump
            // pointer moves only by a carve's compare-and-swap after its words were committed, or
            // back to zero —, which stays readable and writable until the drop the borrow cannot
            // outlive, and reached as atomics alone.
            unsafe { std::slice::from_raw_parts(self.lent.as_ptr().cast::<AtomicU64>(), words) }
        }

        /// The default's `decommit_from`, counted from the lent start: the prefix lowered to
        /// `bytes`, rounded up so that it ends on a page, then the committed pages above it
        /// decommitted.
        ///
        /// # Safety
        ///
        /// The default's contract: no slice lent over the words above `bytes` is used, and no
        /// other thread commits or carves, until those words are committed again.
        pub unsafe fn decommit_from(&self, bytes: usize) -> io::Result<usize> {
            let lent = self.lent.as_ptr() as usize;
            let Some(from) = lent
                .checked_add(bytes)
                .and_then(|end| end.checked_next_multiple_of(PAGE))
                .map(|end| end - lent)
                .filter(|&from| from <= self.bytes)
            else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "more bytes to keep than the reservation holds",
                ));
            };
            if self.carved.load(Ordering::Acquire) * WORD > from {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "carved words above the bytes to keep",
                ));
            }
            let committed = self.committed.load(Ordering::Acquire);
            if committed <= from {
                return Ok(0);
            }
            self.committed.store(from, Ordering::Release);
            // SAFETY: as in the default's `decommit_from`, from the lent start: `lent + from` is
            // page-aligned and the range ends inside the committed prefix, so the pages unmapped
            // hold no word below `from`; by the contract no slice over the words above is used.
            let done = unsafe {
                VirtualFree(
                    self.lent.as_ptr().add(from).cast::<c_void>(),
                    committed - from,
                    MEM_DECOMMIT,
                )
            };
            if done == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(committed - from)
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

    /// ADR-027 B.1 (ii): a carve commits its words and a step beyond before it moves the bump
    /// pointer, and the carved words are lent below it; a carve past the limit, or whose words the
    /// commit limit refuses, carves nothing; a refused step leaves the carve its own words; a reset
    /// empties the carved part and keeps the pages, so an earlier borrow stays readable.
    #[test]
    fn a_reservation_carves_after_committing_and_lends_its_carved_words() {
        const MIB: usize = 1 << 20;
        let step = MIB / 8;
        let reservation = Reservation::new(16 * MIB).unwrap();
        assert_eq!((reservation.carved(), reservation.committed()), (0, 0));
        assert!(reservation.carved_words().is_empty());
        assert_eq!(reservation.carve(100, usize::MAX, step), Some(0));
        assert_eq!(reservation.carved(), 100);
        assert_eq!(
            reservation.committed(),
            (100 + step) * 8,
            "the carve and a step beyond"
        );
        let first = reservation.carved_words();
        assert_eq!(first.len(), 100);
        first[99].store(7, Ordering::Relaxed);
        assert_eq!(reservation.carve(50, usize::MAX, step), Some(100));
        assert_eq!(
            reservation.committed(),
            (100 + step) * 8,
            "inside the prefix: no commit"
        );
        assert_eq!(reservation.carve(1, 150, step), None, "past the limit");
        assert_eq!(
            reservation.carve(2 * MIB, usize::MAX, step),
            None,
            "past the reservation"
        );
        assert_eq!(reservation.carved(), 150, "nothing carved");
        reservation.reset();
        assert_eq!(reservation.carved(), 0);
        assert!(reservation.carved_words().is_empty());
        assert_eq!(
            first[99].load(Ordering::Relaxed),
            7,
            "an earlier borrow stays readable"
        );
        assert_eq!(
            reservation.committed(),
            (100 + step) * 8,
            "the pages stay committed"
        );
        assert_eq!(reservation.carve(100, usize::MAX, step), Some(0));
        assert_eq!(reservation.carved_words()[99].load(Ordering::Relaxed), 7);
        // A commit limit of 5000 words: the step refused, the carve's own words committed, then
        // the carve past the limit refused before anything is carved.
        let limited = Reservation::with_commit_limit(16 * MIB, 5000 * 8).unwrap();
        assert_eq!(limited.carve(1000, usize::MAX, step), Some(0));
        assert_eq!(
            limited.committed(),
            1000 * 8,
            "the step refused, the carve's words kept"
        );
        assert_eq!(limited.carve(4000, usize::MAX, step), Some(1000));
        assert_eq!(
            limited.carve(1, usize::MAX, step),
            None,
            "the commit refused"
        );
        assert_eq!((limited.carved(), limited.committed()), (5000, 5000 * 8));
        assert!(limited.commit_to(5001 * 8).is_err());
    }

    /// ADR-032 E.3: a decommit lowers the committed prefix to a whole page at or above the bytes
    /// kept and gives the pages above back; the words below keep their values, a later carve
    /// commits the pages again zeroed, and carved words above the bytes kept refuse it.
    #[test]
    fn a_reservation_decommits_above_the_bytes_kept() {
        const MIB: usize = 1 << 20;
        let reservation = Reservation::new(16 * MIB).unwrap();
        assert_eq!(reservation.carve(4 * MIB / 8, usize::MAX, 0), Some(0));
        let words = reservation.carved_words();
        words[10].store(7, Ordering::Relaxed);
        words[MIB / 8].store(9, Ordering::Relaxed);
        // SAFETY: the carved words reach above the bytes to keep, so the call refuses and
        // decommits nothing.
        let refused = unsafe { reservation.decommit_from(100) };
        assert!(refused.is_err(), "carved words above");
        reservation.reset();
        assert_eq!(
            words[MIB / 8].load(Ordering::Relaxed),
            9,
            "nothing decommitted"
        );
        // SAFETY: the bump pointer is reset, `words` is not used above 4 KiB from here on, and
        // this thread alone commits and carves.
        let given = unsafe { reservation.decommit_from(100) }.unwrap();
        assert_eq!(given, 4 * MIB - 4096);
        assert_eq!(reservation.committed(), 4096, "a whole page kept");
        assert_eq!(
            words[10].load(Ordering::Relaxed),
            7,
            "the page kept keeps its words"
        );
        // SAFETY: the prefix ends at 4 KiB already.
        assert_eq!(unsafe { reservation.decommit_from(8192) }.unwrap(), 0);
        assert_eq!(reservation.carve(2 * MIB / 8, usize::MAX, 0), Some(0));
        let again = reservation.carved_words();
        assert_eq!(again[10].load(Ordering::Relaxed), 7);
        assert_eq!(
            again[MIB / 8].load(Ordering::Relaxed),
            0,
            "committed again, zeroed"
        );
        // SAFETY: more than the reservation holds is refused before anything is done.
        assert!(unsafe { reservation.decommit_from(17 * MIB) }.is_err());
    }

    /// ADR-034 C.6, ADR-024 B.6 as amended (the administrator's decision D124; slice WS-RC4): a
    /// carve's commit step stops at the carve's limit — no carve passes it, so nothing past it is
    /// committed ahead of one —, and a later carve under a higher limit steps again.
    #[test]
    fn a_carves_commit_step_stops_at_its_limit() {
        const MIB: usize = 1 << 20;
        let step = MIB / 8;
        let reservation = Reservation::new(16 * MIB).unwrap();
        assert_eq!(reservation.carve(100, 1000, step), Some(0));
        assert_eq!(
            reservation.committed(),
            1000 * 8,
            "the step stops at the limit"
        );
        assert_eq!(reservation.carve(900, 1000, step), Some(100));
        assert_eq!(
            reservation.committed(),
            1000 * 8,
            "inside the prefix: no commit"
        );
        assert_eq!(reservation.carve(1, 1000, step), None, "past the limit");
        // A higher limit, but below the carve's end and a step: the step up to the limit.
        let limit = 1000 + step / 2;
        assert_eq!(reservation.carve(1, limit, step), Some(1000));
        assert_eq!(
            reservation.committed(),
            limit * 8,
            "a higher limit, the step up to it"
        );
        assert_eq!(reservation.carve(1, usize::MAX, step), Some(1001));
        assert_eq!(reservation.committed(), limit * 8, "inside the prefix");
        assert_eq!(reservation.carve(2 * step, usize::MAX, step), Some(1002));
        assert_eq!(
            reservation.committed(),
            (1002 + 3 * step) * 8,
            "without a limit below the reservation, a whole step beyond the carve"
        );
    }

    /// ADR-027 B.1 (ii): eight threads carve chunks off one reservation at once, each carve
    /// committing ahead of its compare-and-swap; every chunk lies in the carved part lent after
    /// its carve, the carved part never passes the committed one, the chunks are disjoint and
    /// cover the carved part, and every word keeps what its thread stored.
    #[test]
    fn a_reservation_is_carved_by_eight_threads_at_once() {
        const MIB: usize = 1 << 20;
        let reservation = std::sync::Arc::new(Reservation::new(256 * MIB).unwrap());
        let workers: Vec<_> = (0..8u64)
            .map(|t| {
                let reservation = std::sync::Arc::clone(&reservation);
                std::thread::spawn(move || {
                    let mut chunks = Vec::new();
                    for k in 0..400u64 {
                        let words = 64 + ((t * 31 + k * 17) % 4000) as usize;
                        let start = reservation
                            .carve(words, usize::MAX, MIB / 8)
                            .expect("the chunks fit the reservation");
                        let lent = reservation.carved_words();
                        assert!(lent.len() >= start + words, "the chunk lies in the borrow");
                        assert!(reservation.carved() * 8 <= reservation.committed());
                        let mark = (t << 32) | k;
                        for word in &lent[start..start + words] {
                            word.store(mark, Ordering::Relaxed);
                        }
                        chunks.push((start, words, mark));
                    }
                    chunks
                })
            })
            .collect();
        let mut chunks: Vec<(usize, usize, u64)> = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect();
        chunks.sort_unstable();
        let mut next = 0;
        for &(start, words, _) in &chunks {
            assert_eq!(start, next, "disjoint chunks that leave no gap");
            next = start + words;
        }
        assert_eq!(reservation.carved(), next, "every word carved once");
        let lent = reservation.carved_words();
        for &(start, words, mark) in &chunks {
            assert!(
                lent[start..start + words]
                    .iter()
                    .all(|word| word.load(Ordering::Relaxed) == mark)
            );
        }
    }

    /// A record of 40 bytes, as the compaction's region records are (ADR-034 A.3): atomics alone,
    /// an element size that does not divide a page.
    #[derive(Debug)]
    #[repr(C)]
    struct Record {
        a: AtomicU64,
        b: AtomicU64,
        c: AtomicU64,
        d: AtomicU64,
        e: std::sync::atomic::AtomicU32,
        f: std::sync::atomic::AtomicU16,
    }

    // SAFETY: atomics alone, each valid at zero; the padding is no value.
    unsafe impl crate::Atomics for Record {}

    /// ADR-034 A.9, C.4, C.5 (slice WS-RC3): a reserved table commits its prefix in whole elements
    /// and lends it, zeroed at first; a later commit keeps what was stored; a decommit gives the
    /// pages above a whole page back and lends nothing past it; committing again lends zeroes; a
    /// refused commit leaves the prefix as it was; more than the table holds is refused.
    #[test]
    fn a_reserved_table_commits_lends_and_decommits_whole_elements() {
        assert_eq!(size_of::<Record>(), 40);
        let table = ReservedTable::<Record>::new(1 << 20).unwrap();
        assert_eq!(table.len(), 1 << 20);
        assert_eq!(table.committed(), 0);
        assert!(table.committed_elements().is_empty());
        table.commit_to(1000).unwrap();
        let lent = table.committed_elements();
        assert_eq!(lent.len(), 1000);
        assert_eq!(
            lent.as_ptr() as usize % 65_536,
            0,
            "the allocation granularity"
        );
        assert!(lent.iter().all(|r| r.a.load(Ordering::Relaxed) == 0
            && r.e.load(Ordering::Relaxed) == 0
            && r.f.load(Ordering::Relaxed) == 0));
        lent[3].d.store(7, Ordering::Relaxed);
        lent[999].f.store(5, Ordering::Relaxed);
        table.commit_to(5000).unwrap();
        let more = table.committed_elements();
        assert_eq!(more.len(), 5000);
        assert_eq!(
            more[3].d.load(Ordering::Relaxed),
            7,
            "a commit keeps the prefix"
        );
        assert_eq!(more[999].f.load(Ordering::Relaxed), 5);
        more[4000].a.store(9, Ordering::Relaxed);
        // SAFETY: `lent` and `more` are not used from here on, and this thread alone commits.
        let given = unsafe { table.decommit_from(0) }.unwrap();
        assert_eq!(given, 5000 * 40, "the whole prefix given back");
        assert_eq!(table.committed(), 0);
        assert!(table.committed_elements().is_empty());
        table.commit_to(5000).unwrap();
        let again = table.committed_elements();
        assert_eq!(
            again[3].d.load(Ordering::Relaxed),
            0,
            "committed again, zeroed"
        );
        assert_eq!(again[4000].a.load(Ordering::Relaxed), 0);
        // A decommit keeps whole pages: elements below the page at or above the kept bytes stay.
        again[10].c.store(3, Ordering::Relaxed);
        // SAFETY: `again` is not used past element 200 from here on.
        let given = unsafe { table.decommit_from(200) }.unwrap();
        assert_eq!(
            given,
            5000 * 40 - 8192,
            "200 elements are 8 000 bytes, two pages kept"
        );
        let kept = table.committed_elements();
        assert_eq!(
            kept.len(),
            8192 / 40,
            "whole elements within the pages kept"
        );
        assert_eq!(kept[10].c.load(Ordering::Relaxed), 3);
        assert!(
            table.commit_to((1 << 20) + 1).is_err(),
            "more than the table holds"
        );
        // SAFETY: refused before anything is done.
        assert!(unsafe { table.decommit_from((1 << 20) + 1) }.is_err());
        let words = ReservedTable::<std::sync::atomic::AtomicU16>::new(1 << 20).unwrap();
        words.commit_to(3).unwrap();
        assert_eq!(words.committed_elements().len(), 3);
        assert!(ReservedTable::<AtomicU64>::new(0).is_err());
    }

    /// ADR-034 C.4 (slice WS-RC3): a commit the system refuses — here the tests' commit limit —
    /// is an error that leaves the committed prefix, and what it holds, as it was.
    #[test]
    fn a_reserved_tables_refused_commit_leaves_its_prefix() {
        let table = ReservedTable::<AtomicU64>::with_commit_limit(1 << 20, 4096).unwrap();
        table.commit_to(1000).unwrap();
        table.committed_elements()[999].store(11, Ordering::Relaxed);
        assert!(table.commit_to(5000).is_err(), "past the commit limit");
        assert_eq!(table.committed(), 1000);
        assert_eq!(table.committed_elements()[999].load(Ordering::Relaxed), 11);
        table.commit_to(4096).unwrap();
        assert_eq!(table.committed(), 4096);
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
