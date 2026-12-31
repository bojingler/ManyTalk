//! The semantic hash construction (§1.7.5): every hash starts from the image's hash salt and
//! the equality domain, then absorbs the protected contributions of the key components in key
//! order. Every input is stable across relocation and save/restore (the salt is in the image
//! header, domain ids in descriptors, identity contributions are the definitive identity hashes
//! of §2.2), so the result is too. Equal keys in the same domain absorb equal words and hash
//! equal; the baseline promises no particular algorithm and no equality across independently
//! created images.
//!
//! The mixing itself is `mt_heap::SemanticMixer`'s since ADR-038 (slice WS-S1): the image loader
//! and every probe of the symbol table hash a name as a Symbol's completion here does
//! ([`mt_heap::symbol_hash`]).

use mt_heap::SemanticMixer;

use crate::domain::DomainId;

// ADR-038 B, one hash function: a Symbol's completion and `mt_heap::symbol_hash` seed alike.
const _: () = assert!(DomainId::SYMBOL.raw() == mt_heap::SYMBOL_DOMAIN);

/// Sequential 64-bit mixing state folded to the 32-bit header hash at the end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mixer(SemanticMixer);

impl Mixer {
    /// A mixer seeded with the salt and the domain.
    pub(crate) fn new(salt: u64, domain: DomainId) -> Mixer {
        Mixer(SemanticMixer::new(salt, domain.raw()))
    }

    /// Absorbs one contribution; order matters.
    pub(crate) fn word(&mut self, w: u64) {
        self.0.word(w);
    }

    /// Absorbs a byte string, length included, so that `[1, 0]` and `[1]` differ.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        self.0.bytes(bytes);
    }

    /// Absorbs the integer `value · 2^twos` exactly as [`Mixer::bytes`] absorbs its minimal two's
    /// complement ([`Integer::to_le_twos_complement`](crate::Integer::to_le_twos_complement)), which
    /// is never built.
    #[inline]
    pub(crate) fn integer(&mut self, value: i64, twos: u32) {
        if value == 0 {
            // Zero has no byte, only its length.
            return self.word(0);
        }
        // The bits below the sign bit: those of `value`, and the `twos` that the shift adds.
        let below_sign = i64::BITS - (value ^ (value >> 63)).leading_zeros() + twos;
        let len = below_sign / 8 + 1;
        for _ in 0..twos / 64 {
            self.word(0);
        }
        // What is left is at most 63 + 63 bits and the sign. Beyond the last byte are zeros,
        // whatever the sign.
        let rest = len - twos / 64 * 8;
        let bits = ((value as i128) << (twos % 64)) as u128 & (u128::MAX >> (128 - 8 * rest));
        self.word(bits as u64);
        if rest > 8 {
            self.word((bits >> 64) as u64);
        }
        self.word(u64::from(len));
    }

    /// The 32-bit hash.
    pub(crate) fn finish(self) -> u32 {
        self.0.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Integer;

    /// [`Mixer::integer`] against the bytes of the same integer: every length of `value`, beside
    /// both of its neighbours and with both signs, at every place in a word and beyond.
    #[test]
    fn an_integer_is_absorbed_as_its_bytes_are() {
        let absorbed = |by: &dyn Fn(&mut Mixer)| {
            let mut m = Mixer::new(0x5A17, DomainId::NUMERIC);
            by(&mut m);
            m.finish()
        };
        let mut values = vec![0, i64::MIN, i64::MAX];
        for bit in 0..63 {
            let power = 1i64 << bit;
            values.extend([power, power - 1, power + 1, -power, 1 - power, -power - 1]);
        }
        for value in values {
            for twos in (0..=200).chain([1023, 1024, 1074]) {
                let bytes = (&Integer::from_i64(value) << u64::from(twos)).to_le_twos_complement();
                assert_eq!(
                    absorbed(&|m| m.integer(value, twos)),
                    absorbed(&|m| m.bytes(&bytes)),
                    "{value} * 2^{twos}"
                );
            }
        }
    }

    #[test]
    fn mixing_is_deterministic_order_and_length_sensitive() {
        let h = |salt, dom, words: &[u64]| {
            let mut m = Mixer::new(salt, DomainId::new(dom).unwrap());
            words.iter().for_each(|&w| m.word(w));
            m.finish()
        };
        assert_eq!(h(1, 16, &[1, 2]), h(1, 16, &[1, 2]));
        assert_ne!(h(1, 16, &[1, 2]), h(1, 16, &[2, 1]));
        assert_ne!(h(1, 16, &[1, 2]), h(1, 17, &[1, 2]));
        assert_ne!(h(1, 16, &[1, 2]), h(2, 16, &[1, 2]));
        assert_ne!(h(1, 16, &[]), h(1, 16, &[0]));
        let b = |bytes: &[u8]| {
            let mut m = Mixer::new(5, DomainId::TEXT);
            m.bytes(bytes);
            m.finish()
        };
        assert_ne!(b(&[1, 0]), b(&[1]));
        assert_ne!(b(&[]), b(&[0]));
        assert_eq!(b(b"hello"), b(b"hello"));
        assert_ne!(b(b"hello"), b(b"hellp"));
        assert_ne!(b(&[0; 8]), b(&[0; 9]));
    }
}
