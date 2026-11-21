//! A space's words in the measuring build `placement` where the zeroed arm is (ADR-025 H.4; slice
//! WS-P3.7; never shipped): a fresh mapping as `space.rs`' arm has it (`mt_platform::Mapping`; the
//! administrator's decision D130, slice WS-K30), or, while an offset is set
//! ([`crate::Heap::set_placement_offset`]), a mapping larger by 2 MiB and the offset whose words
//! are lent from the first 2 MiB boundary past its start plus the offset. The lent slice is made
//! once, when the space is: a word access reads the slice as it reads the default arm's, so the
//! offset adds nothing to it.

use std::ptr::NonNull;
use std::sync::atomic::AtomicU64;

use mt_platform::Mapping;

use super::placement::BOUNDARY;

/// The lent words and the mapping they lie in, returned to the system with the value.
pub(crate) struct Words {
    lent: NonNull<[AtomicU64]>,
    /// Held for its drop, which returns the mapping.
    _whole: Mapping,
}

// SAFETY: the value owns its mapping of atomics, which belongs to no thread: it may move between
// threads, as the `Mapping` of the default arm does.
unsafe impl Send for Words {}
// SAFETY: the value only lends shared borrows of atomics, which every thread may read and write
// at once; `Mapping` is `Sync` for the same reason.
unsafe impl Sync for Words {}

impl Words {
    /// Lends `n` words of `whole` from word `skip` on (`skip + n` at most `whole`'s length).
    fn lend(whole: Mapping, skip: usize, n: usize) -> Words {
        assert!(
            skip.checked_add(n).is_some_and(|end| end <= whole.len()),
            "the lent words lie in the mapping"
        );
        let words = NonNull::from(&*whole).cast::<AtomicU64>();
        // SAFETY: `skip + n <= len` (checked above), so the range lies in the mapping that
        // `whole` owns, whose words do not move when the value does.
        let start = unsafe { words.add(skip) };
        Words {
            lent: NonNull::slice_from_raw_parts(start, n),
            _whole: whole,
        }
    }
}

impl std::ops::Deref for Words {
    type Target = [AtomicU64];

    #[inline]
    fn deref(&self) -> &[AtomicU64] {
        // SAFETY: `lent` lies in the mapping this value owns until its drop, which the returned
        // borrow of `self` cannot outlive; the words are atomics, every access through a shared
        // borrow, so nothing aliases them mutably.
        unsafe { self.lent.as_ref() }
    }
}

/// `n` words reserved: lent from the offset past a 2 MiB boundary while one is set; `None` when
/// the system refuses them (ADR-032 E.9).
pub(super) fn reserve(n: usize) -> Option<Words> {
    let Some(offset) = super::placement::offset() else {
        let whole = Mapping::new(n).ok()?;
        return Some(Words::lend(whole, 0, n));
    };
    let extra = (BOUNDARY + offset) / 8;
    let whole = Mapping::new(n.checked_add(extra)?).ok()?;
    let start = whole.as_ptr() as usize;
    let lent = start.next_multiple_of(BOUNDARY) + offset;
    Some(Words::lend(whole, (lent - start) / 8, n))
}

/// `n` words for the switch `HeapConfig::zeroed_semispaces` (ADR-027 B.2, D62) where this file
/// serves Windows (the measuring builds `placement` and `zeroed-semispaces` together): what
/// [`reserve`] makes, the offset included.
#[cfg(windows)]
pub(super) fn zeroed(n: usize) -> Option<Words> {
    reserve(n)
}

/// `n` zeroed words for the loader's from-space, lent whole from a mapping of their own.
pub(super) fn loader(n: usize) -> Option<Words> {
    Mapping::new(n).ok().map(|whole| Words::lend(whole, 0, n))
}

/// The lent words as plain integers, before any thread sees them (the loader's decode).
pub(super) fn plain_mut(words: &mut Words) -> &mut [u64] {
    // SAFETY: `&mut` is the only borrow of the value, and so of the lent words, for the returned
    // lifetime, so no atomic access races; `AtomicU64` has the size and bit validity of `u64` and
    // an alignment no smaller; the lent range lies in the mapping the value owns.
    unsafe { std::slice::from_raw_parts_mut(words.lent.as_ptr().cast::<u64>(), words.lent.len()) }
}

/// Words reserved.
#[inline]
pub(super) fn reserved(words: &Words) -> usize {
    words.len()
}

/// Nothing to commit ahead of a carve: pages are committed as they are touched.
#[inline]
pub(super) fn commit_below(_words: &Words, _end: usize) -> bool {
    true
}
