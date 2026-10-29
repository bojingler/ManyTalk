//! The tagged 64-bit word (ADR-001 "Immediates", ADR-006 hook 2).

use std::fmt;

/// A tagged 64-bit word: a heap reference or an immediate value (§1, ADR-001).
///
/// Tag scheme (low three bits, Spur-style so that the SmallInteger test is one bit):
///
/// | bits 2–0 | meaning | payload |
/// |---|---|---|
/// | `xx1` | SmallInteger | bits 63–1, two's complement (63-bit range) |
/// | `000` | heap reference | the 8-byte-aligned address of the object's H0 word; the all-zero word is [`Oop::NULL`], never an object |
/// | `010` | Character | Unicode scalar value in bits 23–3 (bits 63–24 zero) |
/// | `100` | SmallFloat | reserved for a later slice: a 64-bit IEEE double whose exponent is rotated into the low bits so that doubles with exponents in roughly ±127 fit in 61 bits; nothing produces it yet |
/// | `110` | deferred reference (§25) | reserved; never produced before stage 7 (ADR-006). Only [`Oop::is_deferred`] exists |
///
/// Immediates belong to the value branch (§1). A reference carries no information about the
/// object beyond its location; branch, class, format and ownership live in the header words.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Oop(u64);

/// The kind of word an [`Oop`] is, as decided by its tag bits (see [`Oop::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OopKind {
    /// The all-zero word: a physical "no reference" marker, never an object.
    Null,
    /// An 8-byte-aligned reference to a heap object.
    Reference,
    /// A SmallInteger immediate.
    SmallInteger,
    /// A Character immediate.
    Character,
    /// The reserved SmallFloat pattern (not produced in this slice).
    SmallFloat,
    /// The reserved deferred-reference pattern (never produced before stage 7).
    Deferred,
}

impl Oop {
    /// Mask selecting the three tag bits.
    pub const TAG_MASK: u64 = 0b111;
    /// Tag of a heap reference (and of [`Oop::NULL`]).
    pub const TAG_REFERENCE: u64 = 0b000;
    /// Tag bit of a SmallInteger: bit 0 set, whatever bits 1–2 hold.
    pub const TAG_SMALL_INTEGER: u64 = 0b001;
    /// Tag of a Character.
    pub const TAG_CHARACTER: u64 = 0b010;
    /// Reserved tag of a SmallFloat.
    pub const TAG_SMALL_FLOAT: u64 = 0b100;
    /// Reserved tag of an internal deferred reference (§25, ADR-006 hook 2).
    pub const TAG_DEFERRED: u64 = 0b110;
    /// Number of payload bits of a SmallInteger.
    pub const SMALL_INTEGER_BITS: u32 = 63;
    /// Smallest SmallInteger: −2⁶².
    pub const SMALL_INTEGER_MIN: i64 = -(1 << 62);
    /// Largest SmallInteger: 2⁶² − 1.
    pub const SMALL_INTEGER_MAX: i64 = (1 << 62) - 1;
    /// Largest Unicode scalar value a Character can hold.
    pub const CHARACTER_MAX: u32 = 0x10_FFFF;
    /// The all-zero word. It is not an object; heaps use it as "no reference" before a `nil`
    /// object exists and as the marker for a cleared reference.
    pub const NULL: Oop = Oop(0);

    /// Wraps a raw word without checking anything.
    #[inline]
    pub const fn from_raw(raw: u64) -> Oop {
        Oop(raw)
    }

    /// The raw word.
    #[inline]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// A heap reference to the object whose H0 word is at `address`.
    ///
    /// # Panics
    ///
    /// Panics when `address` is zero or not a multiple of 8.
    #[inline]
    pub const fn from_address(address: u64) -> Oop {
        assert!(
            address != 0 && address & Self::TAG_MASK == 0,
            "a reference is a non-zero multiple of 8"
        );
        Oop(address)
    }

    /// The address of a heap reference; `None` for anything else, including [`Oop::NULL`].
    #[inline]
    pub const fn address(self) -> Option<u64> {
        if self.is_reference() {
            Some(self.0)
        } else {
            None
        }
    }

    /// Whether `v` is representable as a SmallInteger.
    #[inline]
    pub const fn fits_small_integer(v: i64) -> bool {
        v >= Self::SMALL_INTEGER_MIN && v <= Self::SMALL_INTEGER_MAX
    }

    /// The SmallInteger `v`, or `None` when it does not fit.
    #[inline]
    pub const fn small_integer(v: i64) -> Option<Oop> {
        if Self::fits_small_integer(v) {
            Some(Oop(((v << 1) | 1) as u64))
        } else {
            None
        }
    }

    /// The value of a SmallInteger; `None` for any other word.
    #[inline]
    pub const fn small_integer_value(self) -> Option<i64> {
        if self.is_small_integer() {
            Some((self.0 as i64) >> 1)
        } else {
            None
        }
    }

    /// The Character with scalar value `code_point`, or `None` above [`Oop::CHARACTER_MAX`].
    #[inline]
    pub const fn character(code_point: u32) -> Option<Oop> {
        if code_point <= Self::CHARACTER_MAX {
            Some(Oop(((code_point as u64) << 3) | Self::TAG_CHARACTER))
        } else {
            None
        }
    }

    /// The scalar value of a Character; `None` for any other word.
    #[inline]
    pub const fn character_value(self) -> Option<u32> {
        if self.is_character() {
            Some((self.0 >> 3) as u32)
        } else {
            None
        }
    }

    /// The tag bits.
    #[inline]
    pub const fn tag(self) -> u64 {
        self.0 & Self::TAG_MASK
    }

    /// `true` for the all-zero word.
    #[inline]
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// `true` for a heap reference (non-zero, tag `000`).
    #[inline]
    pub const fn is_reference(self) -> bool {
        self.0 != 0 && self.tag() == Self::TAG_REFERENCE
    }

    /// `true` for a SmallInteger.
    #[inline]
    pub const fn is_small_integer(self) -> bool {
        self.0 & 1 == 1
    }

    /// `true` for a Character.
    #[inline]
    pub const fn is_character(self) -> bool {
        self.tag() == Self::TAG_CHARACTER
    }

    /// `true` for the reserved SmallFloat pattern.
    #[inline]
    pub const fn is_small_float(self) -> bool {
        self.tag() == Self::TAG_SMALL_FLOAT
    }

    /// `true` for the deferred-reference pattern (§25; ADR-022 D.1): the word
    /// [`Oop::deferred`] encodes, which only the interpreter's `Level0` mode produces (nothing
    /// produces one before WS-L1.1; slice M8.0 declares the encoding). A deferred word in a heap
    /// slot, an image or a value is a defect the heap, the loader and completion refuse (D.2).
    #[inline]
    pub const fn is_deferred(self) -> bool {
        self.tag() == Self::TAG_DEFERRED
    }

    /// Number of payload bits of a deferred reference's generation (ADR-022 D.1): the word's
    /// low 53 bits of the slot's generation above the 8 slot bits and the 3 tag bits.
    pub const DEFERRED_GENERATION_BITS: u32 = 53;

    /// The deferred reference naming slot `slot` of the issuing process's attempt table at
    /// generation `generation` (§25.1; ADR-022 D.1): the word `(generation << 11) | (slot << 3)
    /// | TAG_DEFERRED` — the generation's low 53 bits, the slot's 8. The payload is never an
    /// address: it names a slot of the issuing process's `Level0Table` and the generation that
    /// slot had, which only that process can resolve ([`Oop::deferred_slot`],
    /// [`Oop::deferred_generation`]); a stale generation resolves to nothing. A deferred oop is
    /// not an object: no class, no ID, no allocation identity, no protocol. Produced by nothing
    /// in slice M8.0 (WS-L1.1 produces one at a candidate send's hand-off, C.3); a generation
    /// past 2⁵³ − 1 is truncated to its low bits, which no session's table reaches.
    #[inline]
    pub const fn deferred(slot: u8, generation: u64) -> Oop {
        let generation = generation & ((1u64 << Self::DEFERRED_GENERATION_BITS) - 1);
        Oop((generation << 11) | ((slot as u64) << 3) | Self::TAG_DEFERRED)
    }

    /// The slot of a deferred reference (ADR-022 D.1); `None` for any other word.
    #[inline]
    pub const fn deferred_slot(self) -> Option<u8> {
        if self.is_deferred() {
            Some(((self.0 >> 3) & 0xFF) as u8)
        } else {
            None
        }
    }

    /// The generation of a deferred reference (ADR-022 D.1); `None` for any other word.
    #[inline]
    pub const fn deferred_generation(self) -> Option<u64> {
        if self.is_deferred() {
            Some(self.0 >> 11)
        } else {
            None
        }
    }

    /// `true` for any immediate (SmallInteger, Character, SmallFloat); `false` for references,
    /// the null word and the deferred pattern.
    #[inline]
    pub const fn is_immediate(self) -> bool {
        self.is_small_integer() || self.is_character() || self.is_small_float()
    }

    /// Classifies the word by its tag.
    #[inline]
    pub const fn kind(self) -> OopKind {
        if self.is_small_integer() {
            OopKind::SmallInteger
        } else {
            match self.tag() {
                Self::TAG_REFERENCE if self.0 == 0 => OopKind::Null,
                Self::TAG_REFERENCE => OopKind::Reference,
                Self::TAG_CHARACTER => OopKind::Character,
                Self::TAG_SMALL_FLOAT => OopKind::SmallFloat,
                _ => OopKind::Deferred,
            }
        }
    }
}

impl fmt::Debug for Oop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind() {
            OopKind::Null => write!(f, "Oop::NULL"),
            OopKind::Reference => write!(f, "Oop(ref {:#x})", self.0),
            OopKind::SmallInteger => write!(f, "Oop(int {})", (self.0 as i64) >> 1),
            OopKind::Character => write!(f, "Oop(char U+{:04X})", self.0 >> 3),
            OopKind::SmallFloat => write!(f, "Oop(small-float {:#x})", self.0),
            OopKind::Deferred => write!(f, "Oop(deferred {:#x})", self.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_integers_round_trip_over_the_whole_range() {
        for v in [
            0,
            1,
            -1,
            42,
            -42,
            Oop::SMALL_INTEGER_MIN,
            Oop::SMALL_INTEGER_MAX,
            1 << 40,
            -(1 << 40),
        ] {
            let o = Oop::small_integer(v).unwrap();
            assert_eq!(o.small_integer_value(), Some(v));
            assert_eq!(o.kind(), OopKind::SmallInteger);
            assert!(o.is_immediate() && !o.is_reference() && !o.is_character() && !o.is_deferred());
        }
        assert_eq!(Oop::small_integer(Oop::SMALL_INTEGER_MAX + 1), None);
        assert_eq!(Oop::small_integer(Oop::SMALL_INTEGER_MIN - 1), None);
        assert_eq!(Oop::SMALL_INTEGER_MAX, i64::MAX >> 1);
    }

    #[test]
    fn characters_round_trip_and_are_bounded() {
        for cp in [0, b'a' as u32, 0x7FF, 0xFFFF, 0x1F600, Oop::CHARACTER_MAX] {
            let o = Oop::character(cp).unwrap();
            assert_eq!(
                (o.character_value(), o.kind()),
                (Some(cp), OopKind::Character)
            );
            assert!(o.is_immediate() && !o.is_small_integer() && !o.is_reference());
        }
        assert_eq!(Oop::character(Oop::CHARACTER_MAX + 1), None);
        assert_eq!(
            Oop::character(b'x' as u32).unwrap().small_integer_value(),
            None
        );
    }

    #[test]
    fn deferred_references_encode_a_slot_and_a_generation_and_never_an_address() {
        // ADR-022 D.1 (slice M8.0): `(generation << 11) | (slot << 3) | TAG_DEFERRED`, the
        // generation's low 53 bits and the slot's 8, produced by nothing before WS-L1.1.
        for (slot, generation) in [
            (0u8, 0u64),
            (7, 1),
            (255, 2),
            (3, (1 << 53) - 1),
            (8, 0x1234_5678_9ABC),
        ] {
            let d = Oop::deferred(slot, generation);
            assert!(d.is_deferred(), "{slot} {generation}");
            assert_eq!(d.kind(), OopKind::Deferred);
            assert_eq!(d.deferred_slot(), Some(slot));
            assert_eq!(d.deferred_generation(), Some(generation));
            assert!(!d.is_reference() && !d.is_immediate() && !d.is_null());
            assert_eq!(d.address(), None);
            assert_eq!(d.small_integer_value(), None);
            assert_eq!(d.tag(), Oop::TAG_DEFERRED);
            assert_eq!(
                d.raw(),
                (generation << 11) | (u64::from(slot) << 3) | Oop::TAG_DEFERRED
            );
        }
        // Distinct slots and generations are distinct words; the generation is truncated to its
        // 53 payload bits.
        assert_ne!(Oop::deferred(1, 5), Oop::deferred(2, 5));
        assert_ne!(Oop::deferred(1, 5), Oop::deferred(1, 6));
        assert_eq!(
            Oop::deferred(1, 1 << 53).deferred_generation(),
            Some(0),
            "the generation's low 53 bits"
        );
        assert_eq!(
            Oop::deferred(1, (1 << 53) | 9).deferred_generation(),
            Some(9)
        );
        // Every other kind of word answers `None`.
        for other in [
            Oop::NULL,
            Oop::from_address(0x1000),
            Oop::small_integer(11).unwrap(),
            Oop::character(0x41).unwrap(),
            Oop::from_raw(0x40 | Oop::TAG_SMALL_FLOAT),
        ] {
            assert_eq!(other.deferred_slot(), None, "{other:?}");
            assert_eq!(other.deferred_generation(), None, "{other:?}");
        }
        assert_eq!(
            format!("{:?}", Oop::deferred(2, 1)),
            format!("Oop(deferred {:#x})", (1u64 << 11) | (2 << 3) | 0b110)
        );
    }

    #[test]
    fn references_null_and_reserved_patterns_are_distinct() {
        let r = Oop::from_address(0x1000);
        assert_eq!((r.kind(), r.address()), (OopKind::Reference, Some(0x1000)));
        assert!(!r.is_immediate() && !r.is_null());
        assert_eq!(
            (Oop::NULL.kind(), Oop::NULL.address()),
            (OopKind::Null, None)
        );
        assert_eq!(Oop::default(), Oop::NULL);
        assert!(!Oop::NULL.is_reference() && !Oop::NULL.is_immediate());
        let deferred = Oop::from_raw(0x40 | Oop::TAG_DEFERRED);
        assert!(deferred.is_deferred() && !deferred.is_immediate() && !deferred.is_reference());
        assert_eq!(deferred.kind(), OopKind::Deferred);
        let float = Oop::from_raw(0x40 | Oop::TAG_SMALL_FLOAT);
        assert!(float.is_small_float() && float.is_immediate());
        assert_eq!(float.kind(), OopKind::SmallFloat);
        // The three even non-reference tags are pairwise distinct from each other and from `000`.
        let tags = [
            Oop::TAG_REFERENCE,
            Oop::TAG_CHARACTER,
            Oop::TAG_SMALL_FLOAT,
            Oop::TAG_DEFERRED,
        ];
        for (i, a) in tags.iter().enumerate() {
            assert_eq!(a & 1, 0, "even tags never collide with SmallInteger");
            assert!(tags[i + 1..].iter().all(|b| a != b));
        }
        assert_eq!(
            format!("{:?}", Oop::small_integer(-3).unwrap()),
            "Oop(int -3)"
        );
        assert_eq!(
            format!("{:?}", Oop::character(0x41).unwrap()),
            "Oop(char U+0041)"
        );
    }

    #[test]
    #[should_panic(expected = "non-zero multiple of 8")]
    fn misaligned_addresses_are_rejected() {
        let _ = Oop::from_address(0x1004);
    }
}
