//! Seeded pseudo-random numbers for randomised tests and the `--reference` scheduler
//! (ADR-011 A.1: every choice the seed decides goes through one of these).
//!
//! The generator lives in `mt-core` so that `mt-sched` (below `mt-conformance` in the layer
//! list) can draw the quantum, the band and the wake order from the same stream the Rust test
//! suites use; `mt_conformance::rng` re-exports it.
//!
//! [`Xorshift64Star`] is Vigna's `xorshift64*`: a 64-bit xorshift state (shifts 12, 25, 27)
//! whose output is the state multiplied by `0x2545F4914F6CDD1D`; period 2^64 − 1. It is not
//! cryptographic and is not meant to be. The point is reproducibility: a failing randomised test
//! prints its seed, and the same seed replays the same decisions on every platform because the
//! generator is pure integer arithmetic with no dependence on the standard library's hashing.

/// A seeded `xorshift64*` generator.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Xorshift64Star {
    state: u64,
    seed: u64,
}

impl Xorshift64Star {
    const MULTIPLIER: u64 = 0x2545_F491_4F6C_DD1D;

    /// The state used for seed 0, which xorshift cannot use directly (an all-zero state is a
    /// fixed point). The golden-ratio constant keeps seed 0 as valid and reproducible as any.
    pub const ZERO_SEED_STATE: u64 = 0x9E37_79B9_7F4A_7C15;

    /// A generator at the start of the sequence for `seed`.
    pub const fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            Self::ZERO_SEED_STATE
        } else {
            seed
        };
        Xorshift64Star { state, seed }
    }

    /// The seed this generator was created with (print it when a randomised test fails).
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(Self::MULTIPLIER)
    }

    /// The next 32 random bits (the high half of [`next_u64`](Self::next_u64), which are the
    /// better-distributed bits of `xorshift64*`).
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// A uniformly distributed value in `0..bound` (Lemire's multiply-and-reject, unbiased).
    ///
    /// # Panics
    ///
    /// When `bound == 0`.
    pub fn next_below(&mut self, bound: u64) -> u64 {
        assert!(
            bound > 0,
            "Xorshift64Star::next_below: bound must be positive"
        );
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let product = u128::from(self.next_u64()) * u128::from(bound);
            if (product as u64) >= threshold {
                return (product >> 64) as u64;
            }
        }
    }

    /// A fair coin: the top bit of the next output.
    pub fn next_bool(&mut self) -> bool {
        self.next_u64() >> 63 == 1
    }

    /// `true` with probability `numerator / denominator` (e.g. "fail one allocation in ten").
    ///
    /// # Panics
    ///
    /// When `denominator == 0`.
    pub fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        self.next_below(denominator) < numerator
    }

    /// Fisher–Yates shuffle of `items` in place.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.next_below(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }

    /// A uniformly chosen element of `items`, or `None` when it is empty.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            Some(&items[self.next_below(items.len() as u64) as usize])
        }
    }

    /// A new generator seeded from this one's next output, e.g. one stream per worker so that
    /// the decisions of one worker do not depend on how many another made.
    pub fn fork(&mut self) -> Self {
        Xorshift64Star::new(self.next_u64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_three(seed: u64) -> [u64; 3] {
        let mut rng = Xorshift64Star::new(seed);
        [rng.next_u64(), rng.next_u64(), rng.next_u64()]
    }

    #[test]
    fn known_answers_from_an_independent_implementation() {
        assert_eq!(
            first_three(1),
            [
                0x47e4_ce4b_896c_dd1d,
                0xabcf_a6a8_e079_651d,
                0xb9d1_0d8f_eb73_1f57
            ]
        );
        assert_eq!(
            first_three(42),
            [
                0x56ce_4ab7_719b_a3a0,
                0xc841_eb53_ebbb_2dda,
                0xca46_6be0_c998_0276
            ]
        );
        assert_eq!(
            first_three(Xorshift64Star::ZERO_SEED_STATE),
            [
                0x0d83_b3e2_9a21_487a,
                0x54c4_4c79_f1fe_9d67,
                0xa845_f342_007a_0e78
            ]
        );
    }

    #[test]
    fn seed_zero_is_valid_and_remembers_its_seed() {
        let rng = Xorshift64Star::new(0);
        assert_eq!(rng.seed(), 0);
        assert_eq!(first_three(0), first_three(Xorshift64Star::ZERO_SEED_STATE));
        assert_eq!(Xorshift64Star::new(7).seed(), 7);
    }

    #[test]
    fn same_seed_same_sequence_different_seeds_differ() {
        assert_eq!(first_three(123_456), first_three(123_456));
        assert_ne!(first_three(123_456), first_three(123_457));
        let mut rng = Xorshift64Star::new(9);
        let outputs: Vec<u64> = (0..1000).map(|_| rng.next_u64()).collect();
        assert!(outputs.iter().all(|&x| x != 0));
    }

    #[test]
    fn next_below_covers_the_range_and_nothing_else() {
        let mut rng = Xorshift64Star::new(2026);
        let mut seen = [0u32; 7];
        for _ in 0..10_000 {
            let v = rng.next_below(7);
            assert!(v < 7);
            seen[v as usize] += 1;
        }
        assert!(seen.iter().all(|&n| n > 1000), "{seen:?}");
        assert_eq!(rng.next_below(1), 0);
        assert!(rng.next_below(u64::MAX) < u64::MAX);
    }

    #[test]
    #[should_panic(expected = "bound must be positive")]
    fn next_below_zero_panics() {
        let _ = Xorshift64Star::new(1).next_below(0);
    }

    #[test]
    fn next_u32_and_bool_are_derived_from_the_stream() {
        let mut a = Xorshift64Star::new(5);
        let mut b = Xorshift64Star::new(5);
        assert_eq!(a.next_u32(), (b.next_u64() >> 32) as u32);
        assert_eq!(a.next_bool(), b.next_u64() >> 63 == 1);
        let mut rng = Xorshift64Star::new(77);
        let heads = (0..10_000).filter(|_| rng.next_bool()).count();
        assert!((4500..5500).contains(&heads), "{heads}");
    }

    #[test]
    fn chance_is_roughly_proportional() {
        let mut rng = Xorshift64Star::new(31);
        let hits = (0..10_000).filter(|_| rng.chance(1, 10)).count();
        assert!((800..1200).contains(&hits), "{hits}");
        assert!(!rng.chance(0, 3));
        assert!(rng.chance(3, 3));
    }

    #[test]
    fn shuffle_is_a_permutation_and_deterministic() {
        let mut items: Vec<u32> = (0..50).collect();
        Xorshift64Star::new(11).shuffle(&mut items);
        assert_ne!(items, (0..50).collect::<Vec<_>>());
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..50).collect::<Vec<_>>());
        let mut again: Vec<u32> = (0..50).collect();
        Xorshift64Star::new(11).shuffle(&mut again);
        assert_eq!(items, again);
        let mut empty: [u8; 0] = [];
        Xorshift64Star::new(11).shuffle(&mut empty);
    }

    #[test]
    fn choose_picks_from_the_slice() {
        let mut rng = Xorshift64Star::new(3);
        let items = ["park", "help", "steal"];
        for _ in 0..100 {
            assert!(items.contains(rng.choose(&items).unwrap()));
        }
        let none: [u8; 0] = [];
        assert_eq!(rng.choose(&none), None);
    }

    #[test]
    fn fork_yields_an_independent_reproducible_stream() {
        let mut parent = Xorshift64Star::new(99);
        let mut child = parent.fork();
        let mut other_parent = Xorshift64Star::new(99);
        let mut other_child = other_parent.fork();
        assert_eq!(child.next_u64(), other_child.next_u64());
        assert_ne!(child.seed(), parent.seed());
        assert_ne!(parent.next_u64(), child.next_u64());
    }
}
