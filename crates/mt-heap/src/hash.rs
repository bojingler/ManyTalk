//! The mixer behind every semantic hash (§1.7.5), and the hash of a Symbol's name. The mixer moved
//! here from `mt-values` with ADR-038 (slice WS-S1), below everything that hashes a name for a
//! probe of the symbol table: the image loader's validation in this crate, the interpreter, the
//! image builder and the live compiler. `mt-values` completes every value with it, a Symbol among
//! them, so that the table's key — the hash a Symbol's completion stored in its H1 — and the hash
//! of a name are one function ([`symbol_hash`]).

use crate::mix64;

const DOMAIN_TWEAK: u64 = 0x9E37_79B9_7F4A_7C15;
const STEP_MULTIPLIER: u64 = 0x0000_0100_0000_01B3;

/// The number of the privileged symbol domain (§1.8; `mt_values::DomainId::SYMBOL`, which holds
/// itself to this constant).
pub const SYMBOL_DOMAIN: u64 = 3;

/// Sequential 64-bit mixing state folded to the 32-bit header hash at the end: seeded with the
/// image's hash salt and an equality domain's number, it absorbs the protected contributions of a
/// value's key in key order.
#[derive(Clone, Copy, Debug)]
pub struct SemanticMixer(u64);

impl SemanticMixer {
    /// A mixer seeded with the salt and the domain's number.
    #[inline]
    pub fn new(salt: u64, domain: u64) -> SemanticMixer {
        SemanticMixer(mix64(salt ^ mix64(domain.wrapping_add(DOMAIN_TWEAK))))
    }

    /// Absorbs one contribution; order matters.
    #[inline]
    pub fn word(&mut self, w: u64) {
        self.0 = mix64(self.0.wrapping_mul(STEP_MULTIPLIER) ^ w);
    }

    /// Absorbs a byte string, length included, so that `[1, 0]` and `[1]` differ.
    #[inline]
    pub fn bytes(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            self.word(u64::from_le_bytes(w));
        }
        self.word(bytes.len() as u64);
    }

    /// The 32-bit hash.
    #[inline]
    pub fn finish(self) -> u32 {
        let x = mix64(self.0);
        (x ^ (x >> 32)) as u32
    }
}

/// The semantic hash of the Symbol spelled `name` in an image of hash salt `salt` (§1.7.5; ADR-038
/// B, "One hash function"): what its completion stores in its H1, and what every probe of the
/// symbol table starts from.
pub fn symbol_hash(salt: u64, name: &[u8]) -> u32 {
    let mut mixer = SemanticMixer::new(salt, SYMBOL_DOMAIN);
    mixer.bytes(name);
    mixer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The function images carry: a change of it is a change of the image format (ADR-038 F),
    /// since every stored Symbol hash would differ from its name's.
    #[test]
    fn the_symbol_hash_is_the_one_images_carry() {
        assert_eq!(symbol_hash(0, b""), 0x149F_4506);
        assert_eq!(symbol_hash(7, b"yourself"), 0xDEC9_27A1);
        assert_eq!(symbol_hash(7, b"printOn:indent:"), 0xA1EF_A4A3);
        assert_ne!(symbol_hash(0, b"a"), symbol_hash(1, b"a"), "salted");
        assert_ne!(symbol_hash(0, b"a"), symbol_hash(0, b"a\0"), "the length");
        let mut text = SemanticMixer::new(0, 2);
        text.bytes(b"a");
        assert_ne!(symbol_hash(0, b"a"), text.finish(), "the domain");
    }
}
