//! Object IDs (§2.1, decision D5) and the small identifier newtypes shared by the runtime crates.

use std::fmt;

/// A stable 64-bit object ID (§2.1, ADR-001 decision D5).
///
/// Bits 0–47 hold a counter value that went through the per-image 48-bit bijection; bits 48–63
/// are reserved: zero today, never interpreted by the baseline, preserved verbatim across image
/// save and restore. IDs encode no allocation order, address or ownership.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct ObjectId(u64);

/// A counter value outside `0..2^48` was offered to [`ObjectId::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InvalidObjectId(pub u64);

impl fmt::Display for InvalidObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x} is not a 48-bit object-ID counter value", self.0)
    }
}

impl std::error::Error for InvalidObjectId {}

impl ObjectId {
    /// Number of counter bits.
    pub const COUNTER_BITS: u32 = 48;
    /// One past the largest counter value: 2⁴⁸.
    pub const COUNTER_LIMIT: u64 = 1 << Self::COUNTER_BITS;
    const COUNTER_MASK: u64 = Self::COUNTER_LIMIT - 1;

    /// An ID with the given (already scrambled) counter value and zero reserved bits.
    pub const fn new(counter: u64) -> Result<ObjectId, InvalidObjectId> {
        if counter < Self::COUNTER_LIMIT {
            Ok(ObjectId(counter))
        } else {
            Err(InvalidObjectId(counter))
        }
    }

    /// An ID from its two parts; `reserved` occupies bits 48–63.
    pub const fn from_parts(counter: u64, reserved: u16) -> Result<ObjectId, InvalidObjectId> {
        match Self::new(counter) {
            Ok(id) => Ok(ObjectId(id.0 | ((reserved as u64) << Self::COUNTER_BITS))),
            Err(e) => Err(e),
        }
    }

    /// Reinterprets a stored 64-bit word; every word is a valid ID bit pattern.
    pub const fn from_raw(raw: u64) -> ObjectId {
        ObjectId(raw)
    }

    /// The 64-bit word.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// The 48-bit counter value (bits 0–47).
    pub const fn counter(self) -> u64 {
        self.0 & Self::COUNTER_MASK
    }

    /// The 16 reserved bits (48–63).
    pub const fn reserved(self) -> u16 {
        (self.0 >> Self::COUNTER_BITS) as u16
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({:#014x}", self.counter())?;
        if self.reserved() != 0 {
            write!(f, ", reserved {:#06x}", self.reserved())?;
        }
        write!(f, ")")
    }
}

/// Identifies a transaction or Level 0 attempt (ADR-006). Allocation chunks are labelled with
/// the attempt that was current when they were opened (hook 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttemptId(pub u64);

/// Identifies a worker: the owner of one allocation handle, one identity-hash stream and one
/// object-ID block (ADR-001). Never exposed to Smalltalk code (ADR-006 hook 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkerId(pub u32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_ids_split_into_counter_and_reserved_bits() {
        let max = ObjectId::new(ObjectId::COUNTER_LIMIT - 1).unwrap();
        assert_eq!(
            (max.counter(), max.reserved(), max.raw()),
            (0xFFFF_FFFF_FFFF, 0, 0xFFFF_FFFF_FFFF)
        );
        assert_eq!(
            ObjectId::new(ObjectId::COUNTER_LIMIT),
            Err(InvalidObjectId(1 << 48))
        );
        assert_eq!(
            ObjectId::new(u64::MAX).unwrap_err().to_string(),
            "0xffffffffffffffff is not a 48-bit object-ID counter value"
        );
        let both = ObjectId::from_parts(0x1234_5678_9ABC, 0xBEEF).unwrap();
        assert_eq!(
            (both.counter(), both.reserved()),
            (0x1234_5678_9ABC, 0xBEEF)
        );
        assert_eq!(both.raw(), 0xBEEF_1234_5678_9ABC);
        assert_eq!(
            ObjectId::from_raw(both.raw()),
            both,
            "reserved bits survive verbatim"
        );
        assert_eq!(
            ObjectId::from_parts(1 << 48, 0),
            Err(InvalidObjectId(1 << 48))
        );
        assert_eq!(
            format!("{:?}", ObjectId::new(0x2a).unwrap()),
            "ObjectId(0x00000000002a)"
        );
        assert_eq!(
            format!("{both:?}"),
            "ObjectId(0x123456789abc, reserved 0xbeef)"
        );
    }
}
