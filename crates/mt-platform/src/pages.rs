//! Memory given back to the system (ADR-032 E.3, D.8; the owner's decision D94, question 13):
//! `madvise` on macOS and Linux, declared by hand in an `unsafe extern "C"` block from the C
//! library every Unix executable links already. On Windows the heap's reservation decommits its
//! own pages (`Reservation::decommit_from`); elsewhere nothing is given back, D.8's `std`-only
//! fallback: the threshold shrinks, the pages stay.
//!
//! The same `madvise` asks, on Linux alone, for huge pages over the count-up's scratch heap
//! ([`advise_huge_pages`]; ADR-032 D.4, D.8; the owner's decision D97), before anything touches
//! it.
//!
//! Only pages wholly inside the words given are advised, counted in granules of [`GRANULE`]
//! bytes — the largest page size of the platforms ManyTalk builds for —, so that no page another
//! value shares is touched and no page-size query is needed.
//!
//! The words are a slice of any [`Atomics`] type: the semispaces' `AtomicU64` words, and since
//! slice WS-RC2c the sliding compaction's side tables — its bitmap, its block offsets and its
//! region records (ADR-034 C.5).

use std::io;
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, AtomicUsize};

/// Values held in atomic integers alone (ADR-034 C.5; slice WS-RC2c): what [`give_back`] leaves
/// in a page — each atomic its value or zero, an atomic being naturally aligned and so never
/// split between two pages — is again a valid value, read through atomics alone.
///
/// # Safety
///
/// An implementor's every byte that is not padding belongs to an atomic integer, each valid at
/// zero: no other field, no reference, no niche.
pub unsafe trait Atomics: Sync {}
// SAFETY: one atomic integer, valid at zero.
unsafe impl Atomics for AtomicU64 {}
// SAFETY: as above.
unsafe impl Atomics for AtomicU32 {}
// SAFETY: as above.
unsafe impl Atomics for AtomicU16 {}
// SAFETY: as above.
unsafe impl Atomics for AtomicUsize {}

/// The alignment, in bytes, of what [`give_back`] and [`take_back`] advise: 64 KiB, a multiple of
/// every page size of the platforms ManyTalk builds for (4 KiB on x86-64, 16 KiB on Apple Silicon,
/// up to 64 KiB on 64-bit ARM Linux).
pub const GRANULE: usize = 64 << 10;

/// The granule-aligned part of `words`: its first byte's address and its length in bytes, `None`
/// when no whole granule lies inside.
fn granules<T>(words: &[T]) -> Option<(usize, usize)> {
    let start = words.as_ptr() as usize;
    let end = start.checked_add(size_of_val(words))?;
    let first = start.checked_next_multiple_of(GRANULE)?;
    let last = end - end % GRANULE;
    // Lazily: a slice that holds no granule boundary has `last` below `first`.
    (last > first).then(|| (first, last - first))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod imp {
    use std::ffi::{c_int, c_void};
    use std::io;

    unsafe extern "C" {
        /// `int madvise(void *addr, size_t len, int advice)`: 0 on success, -1 with `errno` set.
        fn madvise(addr: *mut c_void, len: usize, advice: c_int) -> c_int;
    }

    /// The advice that gives pages back: on Linux `MADV_DONTNEED` (the pages are freed at once,
    /// and read as zero when touched again), on macOS `MADV_FREE_REUSABLE` (the pages leave the
    /// process's footprint at once; their contents are kept or read as zero).
    #[cfg(target_os = "linux")]
    pub(super) const GIVE_BACK: c_int = 4;
    #[cfg(target_os = "macos")]
    pub(super) const GIVE_BACK: c_int = 7;
    /// `MADV_FREE_REUSE` (macOS): the pages given back are used again, counted in the footprint
    /// as they are touched. Linux needs nothing.
    #[cfg(target_os = "macos")]
    pub(super) const TAKE_BACK: Option<c_int> = Some(8);
    #[cfg(target_os = "linux")]
    pub(super) const TAKE_BACK: Option<c_int> = None;
    /// `MADV_HUGEPAGE` (Linux): the range's pages backed by transparent huge pages where the
    /// system's setting allows them (`always` or `madvise`).
    #[cfg(target_os = "linux")]
    pub(super) const HUGE_PAGES: c_int = 14;

    /// Advises the `len` bytes at `addr` with `advice`.
    ///
    /// The caller passes a range of whole granules inside one live slice of atomic words.
    pub(super) fn advise(addr: usize, len: usize, advice: c_int) -> io::Result<()> {
        // SAFETY: the range lies inside a slice of `Atomics` values the caller borrows for the
        // call and starts and ends on page boundaries (whole granules), so no page outside the
        // slice is advised. `madvise` with these advices changes no mapping: an advised page
        // keeps its address and stays readable and writable; it reads afterwards as it did or
        // as zero (`MADV_HUGEPAGE`: as it did, only the size of the pages backing it changing),
        // so each atomic reads its value or zero, both valid (`Atomics`' contract), reached
        // through the slice's atomics alone, so no Rust value is invalidated and no non-atomic
        // access races.
        let result = unsafe { madvise(addr as *mut c_void, len, advice) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

/// Gives back to the system the pages wholly inside `words` (whole [`GRANULE`]s; ADR-032 E.3):
/// `madvise(MADV_DONTNEED)` on Linux, `madvise(MADV_FREE_REUSABLE)` on macOS. Answers the bytes
/// given back: 0 when no whole granule lies inside, and on platforms without the function
/// (Windows' reservation decommits instead; D.8's fallback, the pages kept).
///
/// **What the words read afterwards**: each word of an advised page reads its value or zero —
/// on Linux zero, on macOS either —, and a store made while the call runs may be lost to zero. So
/// a caller gives back only words whose values it no longer needs and stores into none of them
/// meanwhile (the heap's idle semispace between rounds, E.3). The words stay addressable: a page
/// touched again is backed again, zeroed on Linux. Before it uses them again on macOS, the
/// caller calls [`take_back`] so that the footprint counts them again. The words are any
/// [`Atomics`] values (slice WS-RC2c), each of whose atomics reads its value or zero.
pub fn give_back<T: Atomics>(words: &[T]) -> io::Result<usize> {
    let Some((addr, len)) = granules(words) else {
        return Ok(0);
    };
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        imp::advise(addr, len, imp::GIVE_BACK)?;
        Ok(len)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (addr, len);
        Ok(0)
    }
}

/// Takes back the pages of `words` [`give_back`] gave back, before they are used again:
/// `madvise(MADV_FREE_REUSE)` on macOS, which counts them in the footprint again as they are
/// touched; nothing elsewhere. The words' values do not change, and a page of them that was not
/// given back is left as it was.
pub fn take_back<T: Atomics>(words: &[T]) -> io::Result<()> {
    let Some((addr, len)) = granules(words) else {
        return Ok(());
    };
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if let Some(advice) = imp::TAKE_BACK {
        imp::advise(addr, len, advice)?;
    }
    let _ = (addr, len);
    Ok(())
}

/// Asks the system to back the pages wholly inside `words` with huge pages (whole [`GRANULE`]s;
/// ADR-032 D.4, D.8; the owner's decision D97): `madvise(MADV_HUGEPAGE)` on Linux, whose
/// transparent huge pages then back each 2 MiB-aligned part at its first touch — one fault and
/// one clearing where 512 pages of 4 KiB take a fault each — while the system's setting allows
/// them (`always` or `madvise`); nothing elsewhere: macOS has 16 KiB pages and no such advice, and
/// Windows' large pages need the right to lock pages in memory, a setting that is not the
/// program's. Answers the bytes advised, 0 where nothing is. For the count-up's scratch heap alone,
/// before anything touches it; never the session's heap.
///
/// The words' values do not change. A refusal (`EINVAL` from a kernel without transparent huge
/// pages) is the caller's to ignore: the pages stay small (D.8's fallback).
pub fn advise_huge_pages(words: &[AtomicU64]) -> io::Result<usize> {
    let Some((addr, len)) = granules(words) else {
        return Ok(0);
    };
    #[cfg(target_os = "linux")]
    {
        imp::advise(addr, len, imp::HUGE_PAGES)?;
        Ok(len)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (addr, len);
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn only_whole_granules_inside() {
        let words: Vec<AtomicU64> = (0..(3 * GRANULE / 8)).map(|_| AtomicU64::new(0)).collect();
        let (addr, len) = granules(&words).expect("a granule inside three");
        let start = words.as_ptr() as usize;
        assert_eq!(addr % GRANULE, 0);
        assert!(addr >= start && addr + len <= start + 3 * GRANULE);
        assert!(len >= 2 * GRANULE);
        // Eight words just past a granule boundary hold none, wherever the allocator put the
        // vector (on the owner's Linux machine its start is not granule-aligned, and the length
        // was once computed before the comparison and underflowed).
        let past = (addr - start) / 8 + 1;
        assert_eq!(granules(&words[past..past + 8]), None);
        assert_eq!(granules(&words[..8]), None);
    }

    #[test]
    fn given_back_words_read_their_value_or_zero() {
        let words: Vec<AtomicU64> = (0..(1 << 20)).map(|i| AtomicU64::new(i + 1)).collect();
        let given = give_back(&words).expect("madvise");
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(given >= (8 << 20) - 2 * GRANULE, "{given}");
        }
        for (i, word) in words.iter().enumerate() {
            let value = word.load(Ordering::Relaxed);
            assert!(value == 0 || value == i as u64 + 1, "word {i}: {value}");
        }
        take_back(&words).expect("madvise");
        for (i, word) in words.iter().enumerate() {
            word.store(i as u64 * 3, Ordering::Relaxed);
        }
        assert!(
            words
                .iter()
                .enumerate()
                .all(|(i, w)| w.load(Ordering::Relaxed) == i as u64 * 3)
        );
        assert_eq!(give_back(&words[..1]).expect("nothing"), 0);
    }

    /// Slice WS-RC2c (ADR-034 C.5): narrower atomics, as the side tables' block offsets, read
    /// their value or zero too.
    #[test]
    fn given_back_halfwords_read_their_value_or_zero() {
        let halves: Vec<AtomicU16> = (0..(1u32 << 21))
            .map(|i| AtomicU16::new(i as u16 | 1))
            .collect();
        let given = give_back(&halves).expect("madvise");
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(given >= (4 << 20) - 2 * GRANULE, "{given}");
        }
        for (i, half) in halves.iter().enumerate() {
            let value = half.load(Ordering::Relaxed);
            assert!(value == 0 || value == i as u16 | 1, "halfword {i}: {value}");
        }
        take_back(&halves).expect("madvise");
    }

    #[test]
    fn huge_pages_change_no_value() {
        let words: Vec<AtomicU64> = (0..(1 << 20)).map(|_| AtomicU64::new(0)).collect();
        // Linux may refuse the advice (a kernel without transparent huge pages); elsewhere
        // nothing is advised.
        let advised = advise_huge_pages(&words);
        if cfg!(target_os = "linux") {
            if let Ok(bytes) = advised {
                assert!(bytes >= (8 << 20) - 2 * GRANULE, "{bytes}");
            }
        } else {
            assert_eq!(advised.expect("nothing advised"), 0);
        }
        for (i, word) in words.iter().enumerate() {
            word.store(i as u64 + 7, Ordering::Relaxed);
        }
        assert!(
            words
                .iter()
                .enumerate()
                .all(|(i, w)| w.load(Ordering::Relaxed) == i as u64 + 7)
        );
        assert_eq!(advise_huge_pages(&words[..1]).expect("nothing"), 0);
    }
}
