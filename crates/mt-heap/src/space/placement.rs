//! The measuring feature `placement` (ADR-025 H.4, "the real placement"; slice WS-P3.7; never
//! shipped): each semispace's words begin a chosen number of bytes past a 2 MiB boundary, which
//! changes where the hardware sees the heap — which objects straddle a cache line, which words share
//! a first-level set or alias the stack modulo 4 KiB — and nothing the interpreter sees: the
//! references stay virtual (`base + 8 · word_index`), so the method cache's slots, the objects'
//! order and every count of a run are what they are without it (Found 1).
//!
//! The offset is set once, before the heap is made ([`Heap::set_placement_offset`]; `manytalk
//! --features placement` reads it from `MT_PLACEMENT`): `None`, the default, keeps the system's own
//! placement — off Windows since slice WS-K30 a fresh mapping (`mt_platform::Mapping`, D130),
//! page-aligned (before it the zeroed allocation, which glibc put 16 bytes past a page and macOS on
//! a page), and on Windows the reservation at the 64 KiB allocation granularity (Found 2) —;
//! `Some(b)` lends each semispace's words from the first 2 MiB boundary past its mapping's start
//! plus `b` bytes, `b` a multiple of 8: off Windows (and on Windows in the build
//! `zeroed-semispaces`) from a mapping larger by 2 MiB and `b` (`space.rs`' third `words` arm), on
//! Windows from a reservation larger by as much (`mt_platform::Reservation` in its own measuring
//! build, committed page by page as the default's
//! is). Either way the lent slice is made once, so a word access costs what it costs without the
//! feature (H.4: "neither option may add work to a word access or a send").
//!
//! [`SharedHeap::placement_addresses`] answers where each semispace's words lie for the run's
//! report line (H.4's "randomization as it is"). The module is `space`'s, declared there, and its
//! interface associated functions of [`Heap`] and [`SharedHeap`], so that the crate's root keeps
//! its every byte in the default build (ADR-025 H.7's D.1: a source file's length moves the spans
//! of inlined `asm!` blocks a downstream crate's code carries, and with them its ThinLTO names).

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{Heap, SharedHeap};

/// The boundary the offset is counted from: 2 MiB, a large page on both x86 systems.
pub const BOUNDARY: usize = 2 << 20;

/// The offset in bytes, or [`usize::MAX`] for none (the system's own placement).
static OFFSET: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Sets the offset every semispace made from now on is lent from ([`Heap::set_placement_offset`]).
pub(crate) fn set_offset(offset: Option<usize>) -> Result<(), String> {
    if let Some(b) = offset
        && (!b.is_multiple_of(8) || b >= BOUNDARY)
    {
        return Err(format!(
            "a semispace's offset is a multiple of 8 below {BOUNDARY} bytes, not {b}"
        ));
    }
    OFFSET.store(offset.unwrap_or(usize::MAX), Ordering::Release);
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    mt_platform::set_reservation_offset(offset);
    Ok(())
}

/// The offset set, or `None` for the system's own placement.
pub(crate) fn offset() -> Option<usize> {
    match OFFSET.load(Ordering::Acquire) {
        usize::MAX => None,
        b => Some(b),
    }
}

impl Heap {
    /// The boundary a semispace's offset is counted from (the measuring build `placement`).
    pub const PLACEMENT_BOUNDARY: usize = BOUNDARY;

    /// Sets the offset every semispace made from now on is lent from (the measuring build
    /// `placement`, ADR-025 H.4): `Some(b)` lends its words `b` bytes past a 2 MiB boundary, `None`
    /// (the default) keeps the system's own placement. On Windows the platform crate's
    /// reservations take it too. `b` must be a multiple of 8 below 2 MiB: an offset that is not is
    /// refused, and nothing changes.
    pub fn set_placement_offset(offset: Option<usize>) -> Result<(), String> {
        set_offset(offset)
    }

    /// The offset set ([`Heap::set_placement_offset`]), or `None` for the system's own placement.
    pub fn placement_offset() -> Option<usize> {
        offset()
    }
}

impl SharedHeap {
    /// The two semispaces, in their order, as the measuring build `placement` reports them: each
    /// one's virtual base (the first at the configured base, the second [`crate::SPACE_STRIDE`]
    /// above it), the real address of its first word, and the words it lends (on Windows the
    /// committed prefix). The semispaces alone: on macOS and Linux the frozen code region and the
    /// empty fourth space follow them in `spaces` (ADR-033 stage C, G.2; slice WS-FC1).
    pub fn placement_addresses(&self) -> [(u64, usize, usize); 2] {
        [&self.spaces[0], &self.spaces[1]]
            .map(|space| (space.base, space.words.as_ptr() as usize, space.words.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HeapConfig;

    #[test]
    fn an_offset_lends_the_words_past_a_2_mib_boundary() {
        // ADR-025 H.4: the offsets the follow-up sets — 0 and 16 bytes, each one system's own,
        // and 2 048, half an x86 page on —, each semispace's first word that far past a 2 MiB
        // boundary, the references unchanged; `None` restores the system's own placement. One
        // test, since the offset is the process's setting.
        let config = HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        };
        for b in [0usize, 16, 2048] {
            set_offset(Some(b)).unwrap();
            assert_eq!(offset(), Some(b));
            let heap = Heap::new(config);
            for (_, words, len) in heap.shared().placement_addresses() {
                assert_eq!(words % BOUNDARY, b, "offset {b}");
                // On Windows the reservation lends its committed prefix, which grows with use.
                assert!(len <= config.max_words);
                assert!(
                    cfg!(all(windows, not(feature = "zeroed-semispaces")))
                        || len == config.max_words
                );
            }
            assert_eq!(heap.shared().placement_addresses()[0].0, config.base);
        }
        set_offset(None).unwrap();
        assert_eq!(offset(), None);
        let heap = Heap::new(config);
        assert_eq!(
            heap.shared().placement_addresses()[1].0,
            config.base + crate::SPACE_STRIDE
        );
        assert!(set_offset(Some(12)).is_err(), "not a multiple of 8");
        assert!(set_offset(Some(BOUNDARY)).is_err(), "not below 2 MiB");
        assert_eq!(offset(), None, "a refused offset changes nothing");
    }
}
