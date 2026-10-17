//! Lazy object IDs (§2.1, §2.5, ADR-001 decision D5): the global 48-bit counter, the keyed
//! Feistel bijection and the side table `IdTable`.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use mt_core::{ObjectId, Oop};

/// Counter values are handed to workers in blocks of this many; an abandoned remainder is lost.
pub const ID_BLOCK: u64 = 1024;
const MASK24: u64 = 0xFF_FFFF;

/// The 48-bit identity domain is exhausted: an allocation failure (§2.1), never a wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdExhausted;

impl std::fmt::Display for IdExhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the 48-bit object-ID space is exhausted")
    }
}

impl std::error::Error for IdExhausted {}

/// splitmix64 finalizer: a full-avalanche 64-bit mixer shared by the Feistel round function, the
/// `IdTable` hasher and the seeding of hash streams.
#[inline]
pub fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Round keys `k_i = low 24 bits of mix64(key ^ (i + 1) · 0x9E3779B97F4A7C15)`, `i = 0..4`.
fn round_keys(key: u64) -> [u64; 4] {
    std::array::from_fn(|i| {
        mix64(key ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) & MASK24
    })
}

/// Round function `F(r, k) = low 24 bits of mix64(r ^ k)`. Any `F` yields a bijection; this one
/// avalanches, so consecutive counter values land far apart and no order is recoverable.
#[inline]
fn feistel_f(r: u64, k: u64) -> u64 {
    mix64(r ^ k) & MASK24
}

/// Four-round balanced Feistel network over the two 24-bit halves `(L, R)` of a 48-bit value:
/// `(L, R) ← (R, L ^ F(R, k_i))`. A keyed bijection on `0..2^48` whose result has its top 16
/// bits zero.
pub fn feistel48(key: u64, x: u64) -> u64 {
    debug_assert!(x < ObjectId::COUNTER_LIMIT);
    let (mut l, mut r) = (x >> 24, x & MASK24);
    for k in round_keys(key) {
        (l, r) = (r, l ^ feistel_f(r, k));
    }
    (l << 24) | r
}

/// Inverse of [`feistel48`]; the VM never needs it, tests and diagnostics use it to prove the
/// bijection and to read a counter value back out of an ID.
pub fn feistel48_inverse(key: u64, y: u64) -> u64 {
    let (mut l, mut r) = (y >> 24, y & MASK24);
    for k in round_keys(key).iter().rev() {
        (l, r) = (r ^ feistel_f(l, *k), l);
    }
    (l << 24) | r
}

/// The global ID generator: the 48-bit high-water mark and the per-image bijection key. Saved
/// with the image; abandoned block remainders are never recorded and never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdGenerator {
    next: u64,
    key: u64,
}

impl IdGenerator {
    /// A fresh generator with `key`; the first counter value is 0.
    pub fn new(key: u64) -> IdGenerator {
        IdGenerator { next: 0, key }
    }

    pub(crate) fn restore(next: u64, key: u64) -> IdGenerator {
        IdGenerator { next, key }
    }

    /// The next counter value that will be handed out; everything below it is used or lost.
    pub fn high_water_mark(&self) -> u64 {
        self.next
    }

    /// The per-image bijection key.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Moves the high-water mark forward (for exhaustion tests and diagnostics). It can never
    /// move backwards: that would re-issue IDs.
    ///
    /// # Panics
    ///
    /// Panics when `mark` is below the current mark or above 2⁴⁸.
    pub fn advance_high_water_mark(&mut self, mark: u64) {
        assert!(
            mark >= self.next && mark <= ObjectId::COUNTER_LIMIT,
            "the high-water mark only moves forward"
        );
        self.next = mark;
    }

    /// Hands out `[start, end)`; the last block may be short, after it every request fails.
    pub(crate) fn take_block(&mut self) -> Result<(u64, u64), IdExhausted> {
        if self.next >= ObjectId::COUNTER_LIMIT {
            return Err(IdExhausted);
        }
        let block = (
            self.next,
            (self.next + ID_BLOCK).min(ObjectId::COUNTER_LIMIT),
        );
        self.next = block.1;
        Ok(block)
    }

    /// The ID of counter value `counter` under this generator's key.
    pub fn id_of_counter(&self, counter: u64) -> ObjectId {
        ObjectId::new(feistel48(self.key, counter)).expect("feistel48 keeps the top 16 bits zero")
    }
}

/// Hasher for `IdTable` keys: one `mix64` per oop. In-tree by decision (ADR-001 evidence:
/// SipHash doubled the rebuild cost; ADR-007: no hashing crates).
#[derive(Default)]
pub struct MixHasher(u64);

impl Hasher for MixHasher {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u64(b as u64));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = mix64(self.0 ^ i);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// The side table `Oop → ObjectId`. Keys are weak: the collector rewrites the key of every moved
/// object with HAS_ID and drops the entry of a dead one, whose ID is then gone for good.
#[derive(Default)]
pub struct IdTable {
    map: HashMap<Oop, u64, BuildHasherDefault<MixHasher>>,
}

impl IdTable {
    /// The ID recorded for `oop`, if any.
    pub fn get(&self, oop: Oop) -> Option<ObjectId> {
        self.map.get(&oop).map(|&id| ObjectId::from_raw(id))
    }

    /// Number of live objects with an ID (the diagnostic ADR-001 points at).
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// `true` when no object has an ID.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Every `(oop, id)` pair, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (Oop, ObjectId)> + '_ {
        self.map.iter().map(|(&o, &id)| (o, ObjectId::from_raw(id)))
    }

    pub(crate) fn insert(&mut self, oop: Oop, id: ObjectId) -> bool {
        self.map.insert(oop, id.raw()).is_none()
    }

    pub(crate) fn raw(&self, oop: Oop) -> u64 {
        *self
            .map
            .get(&oop)
            .expect("HAS_ID is set, so the IdTable holds the entry")
    }

    /// Empties the table and makes room for `capacity` entries (the double-buffer swap).
    pub(crate) fn clear_for(&mut self, capacity: usize) {
        self.map.clear();
        self.map.reserve(capacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_handed_out_until_the_limit() {
        let mut g = IdGenerator::new(1);
        assert_eq!(g.take_block(), Ok((0, ID_BLOCK)));
        g.advance_high_water_mark(ObjectId::COUNTER_LIMIT - 10);
        assert_eq!(
            g.take_block(),
            Ok((ObjectId::COUNTER_LIMIT - 10, ObjectId::COUNTER_LIMIT))
        );
        assert_eq!(g.take_block(), Err(IdExhausted));
        assert_eq!(g.high_water_mark(), ObjectId::COUNTER_LIMIT);
        assert_eq!(
            IdExhausted.to_string(),
            "the 48-bit object-ID space is exhausted"
        );
    }

    #[test]
    fn feistel_inverts_and_depends_on_the_key() {
        for x in [0, 1, 2, 12345, (1 << 48) - 1] {
            let y = feistel48(0xC0FFEE, x);
            assert!(y < ObjectId::COUNTER_LIMIT);
            assert_eq!(feistel48_inverse(0xC0FFEE, y), x);
            assert_ne!(feistel48(0xC0FFEF, x), y);
        }
    }

    #[test]
    #[should_panic(expected = "only moves forward")]
    fn the_high_water_mark_never_moves_back() {
        let mut g = IdGenerator::new(1);
        g.take_block().unwrap();
        g.advance_high_water_mark(5);
    }
}
