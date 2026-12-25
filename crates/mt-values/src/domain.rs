//! Equality domains (§1.7.2 nominal, §1.8 privileged exceptional) and the declarative
//! constraint vocabulary (§1.9.2).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// The identity of an equality domain: a 48-bit number that is the only thing two values
/// compare by before their keys (§1.7.3). The six privileged domains have fixed ids below
/// [`DomainId::FIRST_NOMINAL`]; every ordinary declaration draws a fresh id from the
/// [`DomainGenerator`], which is persisted with the image so that no id is ever issued twice.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DomainId(u64);

impl DomainId {
    /// The privileged numeric domain (`#numeric`: SmallInteger, LargeInteger, Fraction,
    /// ScaledDecimal, Float).
    pub const NUMERIC: DomainId = DomainId(1);
    /// The privileged text domain (`#text`: String).
    pub const TEXT: DomainId = DomainId(2);
    /// The privileged symbol domain (`#symbol`: Symbol; distinct from text, `#abc ~= 'abc'`).
    pub const SYMBOL: DomainId = DomainId(3);
    /// The privileged bytes domain (`#bytes`: ByteArray).
    pub const BYTES: DomainId = DomainId(4);
    /// The privileged character domain (`#character`: Character immediates).
    pub const CHARACTER: DomainId = DomainId(5);
    /// The privileged domain of array literals (`#literalArray`: LiteralArray; §1.11).
    pub const LITERAL_ARRAY: DomainId = DomainId(6);
    /// The first id the generator hands out to an ordinary declaration.
    pub const FIRST_NOMINAL: u64 = 16;
    /// The largest id (2⁴⁸ − 1).
    pub const MAX: u64 = (1 << 48) - 1;

    /// A validated id, `None` above [`DomainId::MAX`] or for zero (never a domain).
    pub const fn new(raw: u64) -> Option<DomainId> {
        if raw == 0 || raw > Self::MAX {
            None
        } else {
            Some(DomainId(raw))
        }
    }

    /// The numeric id.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// `true` for one of the six privileged domains.
    pub const fn is_privileged(self) -> bool {
        self.privileged().is_some()
    }

    /// The privileged domain this id denotes, if any.
    pub const fn privileged(self) -> Option<PrivilegedDomain> {
        match self.0 {
            1 => Some(PrivilegedDomain::Numeric),
            2 => Some(PrivilegedDomain::Text),
            3 => Some(PrivilegedDomain::Symbol),
            4 => Some(PrivilegedDomain::Bytes),
            5 => Some(PrivilegedDomain::Character),
            6 => Some(PrivilegedDomain::LiteralArray),
            _ => None,
        }
    }
}

impl fmt::Debug for DomainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.privileged() {
            Some(p) => write!(f, "DomainId(#{})", p.name()),
            None => write!(f, "DomainId({})", self.0),
        }
    }
}

/// The six protected equality domains the runtime installs (§1.8.3, §1.11). Their
/// semantic descriptors are this crate's trusted implementation; the corpus names them with
/// `#domain :` in the class header (ADR-004) and cannot add members.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrivilegedDomain {
    /// Exact mathematical value across SmallInteger, LargeInteger, Fraction and Float.
    Numeric,
    /// Strings compare by their UTF-8 bytes.
    Text,
    /// Symbols compare by their UTF-8 bytes, in a domain of their own.
    Symbol,
    /// Byte arrays compare by content.
    Bytes,
    /// Characters compare by Unicode scalar value.
    Character,
    /// Array literals compare element by element, in order (§1.11).
    LiteralArray,
}

impl PrivilegedDomain {
    /// Every privileged domain.
    pub const ALL: [PrivilegedDomain; 6] = [
        PrivilegedDomain::Numeric,
        PrivilegedDomain::Text,
        PrivilegedDomain::Symbol,
        PrivilegedDomain::Bytes,
        PrivilegedDomain::Character,
        PrivilegedDomain::LiteralArray,
    ];

    /// The fixed domain id.
    pub const fn id(self) -> DomainId {
        match self {
            PrivilegedDomain::Numeric => DomainId::NUMERIC,
            PrivilegedDomain::Text => DomainId::TEXT,
            PrivilegedDomain::Symbol => DomainId::SYMBOL,
            PrivilegedDomain::Bytes => DomainId::BYTES,
            PrivilegedDomain::Character => DomainId::CHARACTER,
            PrivilegedDomain::LiteralArray => DomainId::LITERAL_ARRAY,
        }
    }

    /// The corpus name (`#domain : #numeric` ...), without the hash sign.
    pub const fn name(self) -> &'static str {
        match self {
            PrivilegedDomain::Numeric => "numeric",
            PrivilegedDomain::Text => "text",
            PrivilegedDomain::Symbol => "symbol",
            PrivilegedDomain::Bytes => "bytes",
            PrivilegedDomain::Character => "character",
            PrivilegedDomain::LiteralArray => "literalArray",
        }
    }

    /// The domain named by a corpus symbol's bytes.
    pub fn from_name(name: &[u8]) -> Option<PrivilegedDomain> {
        PrivilegedDomain::ALL
            .into_iter()
            .find(|d| d.name().as_bytes() == name)
    }

    /// The semantic descriptor version of the domain (§1.8.2); an incompatible revision would
    /// be a new domain, so this stays 1 until then.
    pub const fn version(self) -> i64 {
        1
    }
}

/// Fresh nominal domain ids (§1.7.2). Ids only move forward; the next id is the generator's
/// whole state and travels with the image in [`crate::ValuesState`]. The counter is atomic, so
/// one `Values` serves every worker without a lock (M2 slice 2).
#[derive(Debug)]
pub struct DomainGenerator {
    next: AtomicU64,
}

impl Clone for DomainGenerator {
    fn clone(&self) -> DomainGenerator {
        DomainGenerator {
            next: AtomicU64::new(self.next_raw()),
        }
    }
}

impl PartialEq for DomainGenerator {
    fn eq(&self, other: &DomainGenerator) -> bool {
        self.next_raw() == other.next_raw()
    }
}

impl Eq for DomainGenerator {}

/// All 2⁴⁸ − 16 nominal domain ids have been issued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomainsExhausted;

impl fmt::Display for DomainsExhausted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the 48-bit nominal domain space is exhausted")
    }
}

impl std::error::Error for DomainsExhausted {}

impl Default for DomainGenerator {
    fn default() -> DomainGenerator {
        DomainGenerator::new()
    }
}

impl DomainGenerator {
    /// A generator that starts at [`DomainId::FIRST_NOMINAL`].
    pub const fn new() -> DomainGenerator {
        DomainGenerator {
            next: AtomicU64::new(DomainId::FIRST_NOMINAL),
        }
    }

    /// A generator whose next id is `next`; `None` outside
    /// `FIRST_NOMINAL..=MAX + 1` (`MAX + 1` is the exhausted state).
    pub const fn restore(next: u64) -> Option<DomainGenerator> {
        if next < DomainId::FIRST_NOMINAL || next > DomainId::MAX + 1 {
            None
        } else {
            Some(DomainGenerator {
                next: AtomicU64::new(next),
            })
        }
    }

    /// The id the next successful call to [`DomainGenerator::next_domain`] will answer.
    pub fn next_raw(&self) -> u64 {
        self.next.load(Ordering::Acquire)
    }

    /// Issues a fresh id (one compare-and-swap; two workers never receive the same id).
    pub fn next_domain(&self) -> Result<DomainId, DomainsExhausted> {
        let mut current = self.next.load(Ordering::Acquire);
        loop {
            let id = DomainId::new(current).ok_or(DomainsExhausted)?;
            match self.next.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(id),
                Err(seen) => current = seen,
            }
        }
    }
}

/// The fixed vocabulary of declarative construction constraints (§1.9.2, ADR-004). Every check
/// is a protected operation on the component's class or branch, never an application predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// A member of the numeric domain.
    Number,
    /// A SmallInteger or LargeInteger.
    Integer,
    /// A member of the text domain (a String; a Symbol is not, §1.7.2).
    Text,
    /// Any value: an immediate or a completed value-branch object.
    Value,
    /// An identity-branch object.
    Identity,
}

impl Constraint {
    /// Every constraint.
    pub const ALL: [Constraint; 5] = [
        Constraint::Number,
        Constraint::Integer,
        Constraint::Text,
        Constraint::Value,
        Constraint::Identity,
    ];

    /// The corpus name (`#number` ...), without the hash sign.
    pub const fn name(self) -> &'static str {
        match self {
            Constraint::Number => "number",
            Constraint::Integer => "integer",
            Constraint::Text => "text",
            Constraint::Value => "value",
            Constraint::Identity => "identity",
        }
    }

    /// The constraint named by a corpus symbol's bytes; `None` for anything outside the
    /// vocabulary (rejected at declaration, §1.9.2).
    pub fn from_name(name: &[u8]) -> Option<Constraint> {
        Constraint::ALL
            .into_iter()
            .find(|c| c.name().as_bytes() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privileged_ids_are_fixed_and_below_the_nominal_range() {
        for d in PrivilegedDomain::ALL {
            assert_eq!(d.id().privileged(), Some(d));
            assert!(d.id().is_privileged());
            assert!(d.id().raw() < DomainId::FIRST_NOMINAL);
            assert_eq!(PrivilegedDomain::from_name(d.name().as_bytes()), Some(d));
            assert_eq!(d.version(), 1);
            assert_eq!(format!("{:?}", d.id()), format!("DomainId(#{})", d.name()));
        }
        assert_eq!(PrivilegedDomain::from_name(b"Numeric"), None);
        assert_eq!(DomainId::new(0), None);
        assert_eq!(DomainId::new(DomainId::MAX + 1), None);
        assert_eq!(DomainId::new(16).map(|d| d.is_privileged()), Some(false));
        assert_eq!(format!("{:?}", DomainId::new(16).unwrap()), "DomainId(16)");
    }

    #[test]
    fn generator_moves_forward_and_exhausts() {
        let g = DomainGenerator::new();
        assert_eq!(g.next_domain().unwrap().raw(), DomainId::FIRST_NOMINAL);
        assert_eq!(g.next_domain().unwrap().raw(), DomainId::FIRST_NOMINAL + 1);
        assert_eq!(g.next_raw(), DomainId::FIRST_NOMINAL + 2);
        assert_eq!(DomainGenerator::restore(3), None);
        assert_eq!(DomainGenerator::restore(DomainId::MAX + 2), None);
        let g = DomainGenerator::restore(DomainId::MAX).unwrap();
        assert_eq!(g.next_domain().unwrap().raw(), DomainId::MAX);
        assert_eq!(g.next_domain(), Err(DomainsExhausted));
        assert_eq!(g.next_raw(), DomainId::MAX + 1);
        assert_eq!(
            DomainsExhausted.to_string(),
            "the 48-bit nominal domain space is exhausted"
        );
        assert_eq!(DomainGenerator::default(), DomainGenerator::new());
    }

    #[test]
    fn constraint_vocabulary() {
        for c in Constraint::ALL {
            assert_eq!(Constraint::from_name(c.name().as_bytes()), Some(c));
        }
        assert_eq!(Constraint::from_name(b"unicorn"), None);
    }
}
