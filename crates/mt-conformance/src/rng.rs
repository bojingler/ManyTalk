//! Seeded pseudo-random numbers for randomised tests: [`Xorshift64Star`] moved to `mt-core` with
//! M2 slice 1 (ADR-011 A.1), where the `--reference` scheduler draws its decisions from it; this
//! module keeps the path `mt_conformance::rng::Xorshift64Star` valid.

pub use mt_core::rng::Xorshift64Star;
