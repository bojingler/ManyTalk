//! The heap's semispaces as fresh anonymous memory (the administrator's decision D130; ADR-032
//! D.8's amendment of 2026-11-21; slice WS-K30): `mmap` (anonymous, private, readable and
//! writable) and `munmap`, declared by hand in an `unsafe extern "C"` block from the C library
//! every Unix executable links already — macOS's `libSystem`, Linux's `libc` —, behind the safe
//! [`Mapping`]: words the system maps fresh, zero until written and backed as they are touched,
//! and returned to it, every page, when the mapping is dropped.
//!
//! **Why** (slice WS-K30's finding): the semispaces were the global allocator's zeroed allocations
//! (`std::alloc::alloc_zeroed`), mapped lazily only where the allocator maps a block afresh. On
//! macOS it keeps a freed large block once a page of it was touched and hands it to the next
//! zeroed allocation of a size it fits, clearing it whole: a heap made after another was dropped
//! in the same process made its two 2 GiB semispaces resident at once (4.1 GiB), and the freed
//! block stayed resident in the allocator after its drop. Linux's glibc maps such blocks afresh
//! and unmaps them when freed, which a mapping does on both systems alike.
//!
//! **Elsewhere** — Windows, where the heap's reservation arm makes its semispaces with
//! `Reservation` and only the measuring build `zeroed-semispaces` takes this type, Linux on an
//! architecture other than x86-64 and AArch64 (whose `MAP_ANONYMOUS` and `off_t` the declarations
//! below do not claim), and any other system — a [`Mapping`] is the global allocator's zeroed
//! allocation, as every semispace was off Windows before D130 (D.8's `std`-only fallback): on
//! Windows the process heap commits it whole when it makes it, the meaning that measuring build
//! has (ADR-025 V4).
//!
//! **A refusal** is the caller's: `mmap` answering `MAP_FAILED` (Linux's overcommit heuristic
//! refuses a private writable mapping larger than memory and swap, as it refused the allocator's
//! own mapping before) is an error, never a fallback, so that a refused mapping is a refused
//! reservation (ADR-032 E.9).
//!
//! For the semispaces (D130), and for the storage of a process's large stacks (D261;
//! `mt_core::Stack`; ADR-003's amendment "the storage of large stacks comes from the system"), which the
//! allocator would keep after each deep recursion. The heap's other blocks — the class table, the
//! compaction's side tables, the collector's scratch — stay the allocator's.

use std::io;
use std::ptr::NonNull;
use std::sync::atomic::AtomicU64;

/// `n` words of fresh memory, zero until written, lent as atomic words and returned to the system
/// when dropped: on macOS and Linux an anonymous private mapping (`mmap`, `munmap`; D130),
/// elsewhere the global allocator's zeroed allocation (the module's documentation).
///
/// The value is one wide pointer — the words' address and count, 16 bytes like the
/// `Box<[AtomicU64]>` it replaces, so that the structures holding a semispace keep their layout
/// (ADR-032 A.1: the allocation path's fields within an acquire load's offset) — and the words are
/// borrowed through [`Deref`](std::ops::Deref) as a box's are, with no branch and no other
/// load.
pub struct Mapping {
    words: NonNull<[AtomicU64]>,
}

// SAFETY: the value owns its words, which belong to no thread: it may move between threads, as the
// `Box<[AtomicU64]>` it replaces does.
unsafe impl Send for Mapping {}
// SAFETY: the value lends shared borrows of atomics alone, which every thread may read and write at
// once; `Box<[AtomicU64]>` is `Sync` for the same reason.
unsafe impl Sync for Mapping {}

impl Mapping {
    /// Whether a mapping comes from the system itself on this platform, and goes back to it. Elsewhere it is
    /// an allocation of the global allocator (the module's documentation).
    pub const FROM_SYSTEM: bool = imp::FROM_SYSTEM;

    /// `n` fresh words, zero; `n == 0` makes an empty value with no call. An error when the
    /// system refuses the memory or `n` words overflow the address space — never a fallback.
    pub fn new(n: usize) -> io::Result<Mapping> {
        if n == 0 {
            return Ok(Mapping {
                words: NonNull::slice_from_raw_parts(NonNull::dangling(), 0),
            });
        }
        let bytes = n
            .checked_mul(size_of::<AtomicU64>())
            .filter(|&b| b <= isize::MAX as usize)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "too many words"))?;
        let start = imp::map(bytes)?;
        Ok(Mapping {
            words: NonNull::slice_from_raw_parts(start, n),
        })
    }

    /// Lets the words go without giving them back: whoever takes them owns them, until
    /// [`from_raw`](Self::from_raw) makes a value of them again.
    pub fn into_raw(self) -> NonNull<[AtomicU64]> {
        std::mem::ManuallyDrop::new(self).words
    }

    /// The value of `words` again.
    ///
    /// # Safety
    ///
    /// `words` is what [`into_raw`](Self::into_raw) answered, the same address and the same count, and it is
    /// given here once; nothing reaches the words but through the value from now on.
    pub unsafe fn from_raw(words: NonNull<[AtomicU64]>) -> Mapping {
        Mapping { words }
    }

    /// The words as plain integers, for the one who holds the value alone: the image loader decodes
    /// the saved words into them before any thread can see them (`mt_heap`'s loader).
    pub fn words_mut(&mut self) -> &mut [u64] {
        // SAFETY: `&mut self` is the only borrow of the words for the returned lifetime, so no
        // atomic access races; `AtomicU64` has the size and bit validity of `u64` and an alignment
        // no smaller, so the words are valid `u64`s at their place; the range is the value's own.
        unsafe {
            std::slice::from_raw_parts_mut(self.words.as_ptr().cast::<u64>(), self.words.len())
        }
    }
}

impl std::ops::Deref for Mapping {
    type Target = [AtomicU64];

    #[inline(always)]
    fn deref(&self) -> &[AtomicU64] {
        // SAFETY: the words are the value's own until its drop, which the returned borrow of
        // `self` cannot outlive: mapped readable and writable (or allocated) and zero-initialised,
        // every bit pattern a valid `AtomicU64`, reached through shared borrows of atomics alone.
        unsafe { self.words.as_ref() }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        let n = self.words.len();
        if n > 0 {
            // SAFETY: the words are the range `imp::map` made for `n` words, returned once, here;
            // no borrow of them outlives the value.
            unsafe { imp::unmap(self.words.cast::<AtomicU64>(), n * size_of::<AtomicU64>()) };
        }
    }
}

impl std::fmt::Debug for Mapping {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mapping")
            .field("words", &self.words.len())
            .finish()
    }
}

// The systems whose declarations below hold: macOS (64-bit on either architecture) and Linux on
// x86-64 and AArch64, where `MAP_ANONYMOUS` is 0x20 and `off_t` 64 bits (the review's n3).
#[cfg(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
mod imp {
    pub(super) const FROM_SYSTEM: bool = true;

    use std::ffi::{c_int, c_void};
    use std::io;
    use std::ptr::NonNull;
    use std::sync::atomic::AtomicU64;

    /// `PROT_READ | PROT_WRITE`, 1 and 2 on both systems (`sys/mman.h`).
    const PROT_READ_WRITE: c_int = 1 | 2;
    /// `MAP_PRIVATE | MAP_ANON`: `MAP_PRIVATE` is 2 on both; `MAP_ANON` 0x1000 on macOS,
    /// `MAP_ANONYMOUS` 0x20 on Linux's x86-64 and AArch64 (other architectures differ: the gate
    /// above leaves them the fallback).
    #[cfg(target_os = "macos")]
    const MAP_PRIVATE_ANON: c_int = 0x0002 | 0x1000;
    #[cfg(target_os = "linux")]
    const MAP_PRIVATE_ANON: c_int = 0x02 | 0x20;
    /// `MAP_FAILED`: `(void *) -1`.
    const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

    unsafe extern "C" {
        /// `void *mmap(void *addr, size_t len, int prot, int flags, int fd, off_t offset)`: the
        /// mapping's address, or `MAP_FAILED` with `errno` set. `off_t` is 64 bits on macOS and on
        /// Linux's x86-64 and AArch64 (the gate above).
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            offset: i64,
        ) -> *mut c_void;
        /// `int munmap(void *addr, size_t len)`: 0 on success, -1 with `errno` set.
        fn munmap(addr: *mut c_void, len: usize) -> c_int;
    }

    /// A fresh anonymous private mapping of `bytes` bytes (more than zero), readable and writable,
    /// zero-filled by the system as its pages are first touched; the system chooses the address,
    /// page-aligned.
    pub(super) fn map(bytes: usize) -> io::Result<NonNull<AtomicU64>> {
        // SAFETY: an anonymous mapping (`fd` -1, offset 0) at an address the system chooses (null
        // hint, no `MAP_FIXED`) replaces no existing mapping and reads no memory of this process.
        let start = unsafe {
            mmap(
                std::ptr::null_mut(),
                bytes,
                PROT_READ_WRITE,
                MAP_PRIVATE_ANON,
                -1,
                0,
            )
        };
        if start == MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        NonNull::new(start.cast::<AtomicU64>())
            .ok_or_else(|| io::Error::other("mmap answered a null mapping"))
    }

    /// Returns the mapping of `bytes` bytes at `start` to the system.
    ///
    /// # Safety
    ///
    /// `start` and `bytes` are a mapping [`map`] made, not yet returned, and nothing reaches it
    /// afterwards.
    pub(super) unsafe fn unmap(start: NonNull<AtomicU64>, bytes: usize) {
        // SAFETY: the caller's contract: a mapping of this process that `map` made and nothing
        // reaches after the call.
        let result = unsafe { munmap(start.as_ptr().cast::<c_void>(), bytes) };
        // A failure is ignored, never a panic, since this runs in a drop (the review's n2):
        // `EINVAL` is a range that is no mapping, which the contract rules out, and Linux answers
        // `ENOMEM` where unmapping would split a mapping past `vm.max_map_count`: the range here
        // is the whole mapping `map` made, but Linux joins neighbouring mappings of one kind, and
        // returning one of them splits what it has joined.
        // Either way the pages stay mapped and nothing reaches them: address space and their
        // touched pages are lost to the process, nothing is unsound, and no caller is there to
        // tell.
        let _ = result;
    }
}

#[cfg(not(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
mod imp {
    pub(super) const FROM_SYSTEM: bool = false;

    use std::alloc::Layout;
    use std::io;
    use std::ptr::NonNull;
    use std::sync::atomic::AtomicU64;

    /// The layout of `bytes` bytes of words (`bytes` a multiple of 8, at most `isize::MAX`).
    fn layout(bytes: usize) -> io::Result<Layout> {
        Layout::from_size_align(bytes, align_of::<AtomicU64>())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many words"))
    }

    /// D.8's `std`-only fallback: the global allocator's zeroed allocation of `bytes` bytes (more
    /// than zero), which Windows' process heap commits when it makes it.
    pub(super) fn map(bytes: usize) -> io::Result<NonNull<AtomicU64>> {
        let layout = layout(bytes)?;
        // SAFETY: the layout's size is not zero (`bytes > 0`).
        let start = unsafe { std::alloc::alloc_zeroed(layout) };
        NonNull::new(start.cast::<AtomicU64>())
            .ok_or_else(|| io::Error::from(io::ErrorKind::OutOfMemory))
    }

    /// Frees the allocation of `bytes` bytes at `start`.
    ///
    /// # Safety
    ///
    /// `start` and `bytes` are an allocation [`map`] made, not yet freed, and nothing reaches it
    /// afterwards.
    pub(super) unsafe fn unmap(start: NonNull<AtomicU64>, bytes: usize) {
        if let Ok(layout) = layout(bytes) {
            // SAFETY: the caller's contract: `map` allocated it with this layout.
            unsafe { std::alloc::dealloc(start.as_ptr().cast::<u8>(), layout) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn a_mapping_is_zero_writable_and_sixteen_bytes() {
        assert_eq!(size_of::<Mapping>(), 16, "one wide pointer (ADR-032 A.1)");
        let n = (64 << 20) / 8;
        let mut words = Mapping::new(n).expect("64 MiB");
        assert_eq!(words.len(), n);
        // Fresh: every page reads zero; on macOS and Linux it is page-aligned.
        assert!(
            words
                .iter()
                .step_by(512)
                .all(|w| w.load(Ordering::Relaxed) == 0)
        );
        if cfg!(any(
            target_os = "macos",
            all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            )
        )) {
            assert_eq!(words.as_ptr() as usize % 4096, 0);
        }
        for (i, w) in words.iter().enumerate().step_by(4096) {
            w.store(i as u64 + 1, Ordering::Relaxed);
        }
        assert_eq!(words[4096].load(Ordering::Relaxed), 4097);
        let plain = words.words_mut();
        plain[1] = 7;
        assert_eq!((plain[0], plain[1], plain[4096]), (1, 7, 4097));
        drop(words);
        let empty = Mapping::new(0).expect("no call");
        assert!(empty.is_empty());
    }

    /// A refused mapping is an error, never a fallback (ADR-032 E.9; D130): 2^59 words, 2^62
    /// bytes, below `isize::MAX` so that the call is made, and past every address space a system
    /// grants a process (x86-64's 47 bits, 56 with five-level paging; AArch64's 48, 52 with large
    /// addresses; macOS's), so that `mmap` answers `MAP_FAILED` with `errno` on macOS and Linux
    /// whatever their overcommit (the review's m1: the cases before stopped at the byte count's
    /// check and never reached the call). Past `isize::MAX` bytes, and past the word count's
    /// overflow, the error comes before any call.
    #[test]
    fn a_refused_mapping_is_an_error() {
        let refused = Mapping::new(1 << 59).expect_err("no system maps 2^62 bytes");
        if cfg!(any(
            target_os = "macos",
            all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            )
        )) {
            assert!(
                refused.raw_os_error().is_some(),
                "mmap's refusal, with errno: {refused}"
            );
        }
        for words in [1 << 60, usize::MAX] {
            let error = Mapping::new(words).expect_err("past isize::MAX bytes");
            assert_eq!(
                error.kind(),
                io::ErrorKind::InvalidInput,
                "{words}: {error}"
            );
            assert!(error.raw_os_error().is_none(), "{words}: no call made");
        }
    }
}
