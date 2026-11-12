//! A space's words in the measuring build `placement` where the zeroed arm is (ADR-025 H.4; slice
//! WS-P3.7; never shipped): `zeroed_words`' allocation as `space.rs`' zeroed arm has it, or, while an offset
//! is set ([`crate::Heap::set_placement_offset`]), a zeroed allocation larger by 2 MiB and the offset
//! whose words are lent from the first 2 MiB boundary past its start plus the offset. The lent
//! slice is made once, when the space is: a word access reads the slice as it reads the plain
//! box's, so the offset adds nothing to it.

use std::ptr::NonNull;
use std::sync::atomic::AtomicU64;

use super::placement::BOUNDARY;

/// The lent words and the allocation they lie in, owned through its raw parts (`Box::into_raw`)
/// so that no box aliases the lent slice; freed with the value.
pub(crate) struct Words {
    lent: NonNull<[AtomicU64]>,
    whole: NonNull<[AtomicU64]>,
}

// SAFETY: the value owns its allocation of atomics, which belongs to no thread: it may move
// between threads, as the `Box<[AtomicU64]>` of the arm above does.
unsafe impl Send for Words {}
// SAFETY: the value only lends shared borrows of atomics, which every thread may read and write
// at once; `Box<[AtomicU64]>` is `Sync` for the same reason.
unsafe impl Sync for Words {}

impl Words {
    /// Lends `n` words of `whole` from word `skip` on (`skip + n` at most `whole`'s length).
    fn lend(whole: Box<[AtomicU64]>, skip: usize, n: usize) -> Words {
        assert!(
            skip.checked_add(n).is_some_and(|end| end <= whole.len()),
            "the lent words lie in the allocation"
        );
        let whole = NonNull::from(Box::leak(whole));
        // SAFETY: `skip + n <= len` (checked above), so the range lies in the allocation that
        // `whole` names; the pointer is derived from it, not from a box.
        let start = unsafe { whole.cast::<AtomicU64>().add(skip) };
        Words {
            lent: NonNull::slice_from_raw_parts(start, n),
            whole,
        }
    }
}

impl std::ops::Deref for Words {
    type Target = [AtomicU64];

    #[inline]
    fn deref(&self) -> &[AtomicU64] {
        // SAFETY: `lent` lies in the allocation this value owns until its drop, which the
        // returned borrow of `self` cannot outlive; the words are atomics, every access through
        // a shared borrow, so nothing aliases them mutably.
        unsafe { self.lent.as_ref() }
    }
}

impl Drop for Words {
    fn drop(&mut self) {
        // SAFETY: `whole` came from `Box::leak` of a `Box<[AtomicU64]>` in `lend` and is turned
        // back into that box once, here; no borrow of the lent words outlives the value.
        drop(unsafe { Box::from_raw(self.whole.as_ptr()) });
    }
}

/// `n` words reserved: lent from the offset past a 2 MiB boundary while one is set; `None` when
/// the system refuses them (ADR-032 E.9).
pub(super) fn reserve(n: usize) -> Option<Words> {
    let Some(offset) = super::placement::offset() else {
        return super::try_zeroed_words(n).map(plain);
    };
    let extra = (BOUNDARY + offset) / 8;
    let whole = super::try_zeroed_words(n.checked_add(extra)?)?;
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

/// Words allocated already (the loader's from-space), lent whole.
pub(super) fn plain(words: Box<[AtomicU64]>) -> Words {
    let n = words.len();
    Words::lend(words, 0, n)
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
