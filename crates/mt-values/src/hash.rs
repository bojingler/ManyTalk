//! The semantic hash construction (§1.7.5): every hash starts from the image's hash salt and
//! the equality domain, then absorbs the protected contributions of the key components in key
//! order. Every input is stable across relocation and save/restore (the salt is in the image
//! header, domain ids in descriptors, identity contributions are the definitive identity hashes
//! of §2.2), so the result is too. Equal keys in the same domain absorb equal words and hash
//! equal; the baseline promises no particular algorithm and no equality across independently
//! created images.

use mt_heap::mix64;

use crate::domain::DomainId;

/// Sequential 64-bit mixing state folded to the 32-bit header hash at the end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mixer(u64);

const DOMAIN_TWEAK: u64 = 0x9E37_79B9_7F4A_7C15;
const STEP_MULTIPLIER: u64 = 0x0000_0100_0000_01B3;

impl Mixer {
    /// A mixer seeded with the salt and the domain.
    pub(crate) fn new(salt: u64, domain: DomainId) -> Mixer {
        Mixer(mix64(salt ^ mix64(domain.raw().wrapping_add(DOMAIN_TWEAK))))
    }

    /// Absorbs one contribution; order matters.
    pub(crate) fn word(&mut self, w: u64) {
        self.0 = mix64(self.0.wrapping_mul(STEP_MULTIPLIER) ^ w);
    }

    /// Absorbs a byte string, length included, so that `[1, 0]` and `[1]` differ.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            self.word(u64::from_le_bytes(w));
        }
        self.word(bytes.len() as u64);
    }

    /// The 32-bit hash.
    pub(crate) fn finish(self) -> u32 {
        let x = mix64(self.0);
        (x ^ (x >> 32)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
