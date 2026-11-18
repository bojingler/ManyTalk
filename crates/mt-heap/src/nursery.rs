//! **The nursery knob** (ADR-033 D.2, A.8; slice WS-Z1; the measuring builds `gc-log` and
//! `gc-census` only, never shipped): `MANYTALK_GC_NURSERY=<size>` places the collections every
//! B_Y words carved above the last copy's top, whatever the live words — a nursery's spacing
//! without a nursery, so that today's whole-heap collections fall where a young zone's minor
//! collections would, and the census counts what they would copy. B_Y = max(N_Y, U) (A.8): N_Y the
//! knob's size, U the words of objects an open attempt labels that the last collection copied, so
//! that an open attempt's graph is copied at most once per its own size of allocation. The knob
//! replaces the heap rule's budget (ADR-032 E) and a fixed heap's (`--heap-fixed`), the ceiling's
//! bound still last (E.8); a requested collection places the next one B_Y words after it, as a
//! young collection's request restarts the young budget (C.3).
//!
//! `<size>` is a byte count with an optional `K`, `M` or `G` (a power of 1 024), at least 64 KiB
//! and a whole number of words; D.2's readings take 4M, 16M and 64M. A malformed value stops the
//! start.

use std::sync::OnceLock;

/// The knob's variable.
pub const KNOB: &str = "MANYTALK_GC_NURSERY";

/// The smallest size the knob takes, in bytes.
pub const MIN_BYTES: u64 = 64 << 10;

/// The knob's value read: N_Y in words.
fn parse(text: &str) -> Result<usize, String> {
    let text = text.trim();
    let (digits, unit) = match text.char_indices().last() {
        Some((i, c)) if c.is_ascii_alphabetic() => (&text[..i], c.to_ascii_uppercase()),
        _ => (text, 'B'),
    };
    let shift = match unit {
        'B' => 0,
        'K' => 10,
        'M' => 20,
        'G' => 30,
        _ => u32::MAX,
    };
    let bytes = digits
        .parse::<u64>()
        .ok()
        .filter(|_| shift != u32::MAX)
        .and_then(|n| n.checked_shl(shift).filter(|b| b >> shift == n));
    match bytes {
        Some(b) if b >= MIN_BYTES && b % 8 == 0 => {
            usize::try_from(b / 8).map_err(|_| format!("{KNOB} is too large: {text:?}"))
        }
        _ => Err(format!(
            "{KNOB} is a size of at least 64K, a whole number of words (bytes, or with K, M or \
             G), not {text:?}"
        )),
    }
}

/// N_Y in words when the knob is set, read once (a malformed value panics: the start stops).
pub fn words() -> Option<usize> {
    static WORDS: OnceLock<Option<usize>> = OnceLock::new();
    *WORDS.get_or_init(|| {
        std::env::var_os(KNOB)
            .map(|text| parse(&text.to_string_lossy()).unwrap_or_else(|error| panic!("{error}")))
    })
}

/// B_Y after a collection that copied `labelled` words of objects an open attempt labels (A.8),
/// when the knob is set.
pub(crate) fn budget(labelled: usize) -> Option<usize> {
    words().map(|n| n.max(labelled))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sizes D.2 reads, the units, and what is refused.
    #[test]
    fn the_knob_reads_sizes_in_words() {
        assert_eq!(parse("4M"), Ok(4 << 17));
        assert_eq!(parse("16m"), Ok(16 << 17));
        assert_eq!(parse(" 64M "), Ok(64 << 17));
        assert_eq!(parse("1G"), Ok(1 << 27));
        assert_eq!(parse("64K"), Ok(8192));
        assert_eq!(parse("65536"), Ok(8192));
        for bad in ["", "M", "32K", "4X", "-4M", "4.5M", "65537", "99999999999G"] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
