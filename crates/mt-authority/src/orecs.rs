//! The striped orec table of ADR-019 D.1 (§3.3–3.4, §16.7.1): the orecs of every shared location
//! but a `SharedStorage` cell and a `var` binding's `VALUE` — the slots of region-0 objects, of
//! shared regions' objects and the `var` slots of class objects — kept outside the heap.
//!
//! The table holds 2ᵏ 64-bit orecs, `k` from `--orec-stripes` (default 2¹⁸, 2 MiB), and the orec
//! of `(object, unit)` is [`mix`]`(identity hash, unit) mod 2ᵏ`. The identity hash is fixed at
//! allocation and address-independent (ADR-001), so a stripe survives collections and saves, a
//! read-set entry for it holds no oop and the table is never traced; one orec covers several
//! locations, and a collision is a false conflict — a validation failure or a brief wait — which
//! §16.7.1 permits ("may conservatively invalidate") and the table's size bounds. The design and
//! its measurement are the spike's (`spikes/versioned-cell`, `RESULTS.md` (6), WS-T2.0): the
//! inline orec won for `var` bindings, stripes stay for every other location of the list above.
//!
//! **One table per session** (D.1), beside the authority tables
//! ([`crate::SharedTables::stripes`]), never a static: two sessions in one OS process, as the
//! Rust tests run them, would otherwise mistake each other's attempt ids for their own. Neither
//! the table nor the global clock is saved: a restored session's table starts unlocked at
//! version zero (ADR-019 M).
//!
//! **Slice M5.0 sized the table** (ADR-019 A.5); **WS-T2.2 brings region 0 under it** — the slots
//! of region-0 objects, class-side `var` slots, the 64-bit units of region-0 byte and word objects,
//! for ordinary and transactional accesses alike (`crate::shared`'s versioned protocol,
//! `crate::tm`'s reads, writes and commits) —, and WS-A9.4 shared regions. A commit locks a stripe
//! that several of its locations share once. Every orec holds the word of a [`crate::shared::Orec`]
//! ([`crate::shared::Orec::to_word`]: two state bits, a 60-bit payload), and every orec starts as
//! `Unlocked(0)`, the word 0. The table is laid out in 128-byte lines of 16 orecs, so orec `i`
//! lies on line `i / 16`, as in the spike.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// φ · 2⁶⁴ (odd): Knuth's multiplicative-hashing constant.
const PHI: u64 = 0x9E37_79B9_7F4A_7C15;

/// Orecs per 128-byte line.
const LINE_ORECS: usize = 16;

/// One 128-byte line of orecs (the measured layout: no orec straddles a line, and the lines of
/// the table start aligned).
#[derive(Debug, Default)]
#[repr(align(128))]
struct Line([AtomicU64; LINE_ORECS]);

/// `mix(identity hash, unit)`, whose low bits index the table: Knuth's multiplicative hash of the
/// identity hash (product bits 32–63, each depending on every bit of the hash) plus the unit, so
/// an object's consecutive slots take consecutive orecs and one slot index of different objects
/// (every binding's `VALUE`) spreads over the whole table (D.1; the spike's `Knuth` mix).
#[inline]
pub const fn mix(ident_hash: u32, unit: usize) -> usize {
    (((ident_hash as u64).wrapping_mul(PHI) >> 32) as usize).wrapping_add(unit)
}

/// A table size `--orec-stripes` refused: not a power of two between
/// [`StripeTable::MIN_STRIPES`] and [`StripeTable::MAX_STRIPES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripeCountError(pub u64);

impl std::fmt::Display for StripeCountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            // ADR-019 D.1.
            "`{}` is not a power of two between {} and {} (the orec stripes)",
            self.0,
            StripeTable::MIN_STRIPES,
            StripeTable::MAX_STRIPES
        )
    }
}

impl std::error::Error for StripeCountError {}

/// The session's striped orecs (D.1); see the module documentation. A clone is the same table: the
/// authority tables hold one beside [`crate::SharedTables`], for the events of the grants
/// ([`crate::grant_versions`]).
#[derive(Clone)]
pub struct StripeTable {
    lines: Arc<[Line]>,
    mask: usize,
}

impl std::fmt::Debug for StripeTable {
    /// The size only: a table holds 2ᵏ orecs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StripeTable")
            .field("stripes", &self.len())
            .finish()
    }
}

impl StripeTable {
    /// The default size, 2¹⁸ orecs (2 MiB), which WS-T2.0 measured: false aborts over 1 M
    /// locations stay at 0.07–0.08 %.
    pub const DEFAULT_STRIPES: usize = 1 << 18;
    /// The smallest size: one line of 16 orecs.
    pub const MIN_STRIPES: usize = LINE_ORECS;
    /// The largest size: 2²⁸ orecs (2 GiB).
    pub const MAX_STRIPES: usize = 1 << 28;

    /// A table of `stripes` orecs, every one `Unlocked(0)`; `stripes` must be a power of two
    /// between [`MIN_STRIPES`](Self::MIN_STRIPES) and [`MAX_STRIPES`](Self::MAX_STRIPES). Every
    /// orec is written at creation, so no page of the table stays a shared zero page.
    pub fn new(stripes: usize) -> Result<StripeTable, StripeCountError> {
        Self::check(stripes as u64)?;
        let lines = (0..stripes / LINE_ORECS).map(|_| Line::default()).collect();
        Ok(StripeTable {
            lines,
            mask: stripes - 1,
        })
    }

    /// Whether `stripes` is a size [`new`](Self::new) accepts (the CLI's check of
    /// `--orec-stripes`).
    pub const fn check(stripes: u64) -> Result<usize, StripeCountError> {
        if stripes.is_power_of_two()
            && stripes >= Self::MIN_STRIPES as u64
            && stripes <= Self::MAX_STRIPES as u64
        {
            Ok(stripes as usize)
        } else {
            Err(StripeCountError(stripes))
        }
    }

    /// The number of orecs, 2ᵏ.
    pub fn len(&self) -> usize {
        self.mask + 1
    }

    /// Always `false`: a table has at least [`MIN_STRIPES`](Self::MIN_STRIPES) orecs.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The index of the orec of unit `unit` of the object whose identity hash is `ident_hash`:
    /// [`mix`] modulo the table's size.
    #[inline]
    pub fn index_of(&self, ident_hash: u32, unit: usize) -> usize {
        mix(ident_hash, unit) & self.mask
    }

    /// The orec at `index` modulo the table's size.
    #[inline]
    pub fn orec(&self, index: usize) -> &AtomicU64 {
        let i = index & self.mask;
        &self.lines[i / LINE_ORECS].0[i % LINE_ORECS]
    }
}

impl Default for StripeTable {
    /// A table of [`DEFAULT_STRIPES`](Self::DEFAULT_STRIPES) orecs.
    fn default() -> StripeTable {
        StripeTable::new(Self::DEFAULT_STRIPES).expect("the default size is valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn sizes_are_powers_of_two_within_bounds() {
        assert_eq!(StripeTable::check(1 << 18), Ok(1 << 18));
        assert_eq!(StripeTable::check(16), Ok(16));
        assert_eq!(StripeTable::check(1 << 28), Ok(1 << 28));
        for bad in [0, 1, 8, 100, (1 << 18) + 1, 1 << 29, u64::MAX] {
            assert_eq!(StripeTable::check(bad), Err(StripeCountError(bad)), "{bad}");
        }
        assert!(
            StripeCountError(3)
                .to_string()
                .contains("is not a power of two between 16 and 268435456")
        );
        assert_eq!(StripeTable::default().len(), StripeTable::DEFAULT_STRIPES);
        assert_eq!(
            format!("{:?}", StripeTable::new(32).unwrap()),
            "StripeTable { stripes: 32 }"
        );
    }

    #[test]
    fn every_orec_starts_unlocked_at_version_zero_and_indices_wrap() {
        let table = StripeTable::new(64).unwrap();
        assert_eq!(table.len(), 64);
        assert!(!table.is_empty());
        for i in 0..64 {
            assert_eq!(table.orec(i).load(Ordering::Relaxed), 0, "Unlocked(0)");
        }
        table.orec(5).store(9, Ordering::Relaxed);
        assert_eq!(table.orec(64 + 5).load(Ordering::Relaxed), 9, "modulo 2^k");
        assert!(table.index_of(0xDEAD_BEEF, 3) < 64);
        // An object's consecutive slots take consecutive orecs (D.1).
        let base = table.index_of(42, 0);
        assert_eq!(table.index_of(42, 1), (base + 1) % 64);
        assert_eq!(mix(42, 7), mix(42, 0) + 7);
        assert_ne!(mix(1, 0), mix(2, 0), "different objects spread");
        // The lines are 128 bytes.
        assert_eq!(std::mem::align_of::<Line>(), 128);
        assert_eq!(std::mem::size_of::<Line>(), 128);
    }
}
