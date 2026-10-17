//! ManyTalk spike `multi-worker-heap` — evidence for the two pre-M2 risk-register rows
//! ("Quiescence handshake latency and correctness", "Race and exhaustion bullets untestable"),
//! feeding ADR-011 and the M2 parallel and `--reference` executors. Findings are in `RESULTS.md`.
//!
//! - [`heap`]: one heap shared by N OS threads — per-worker TLABs over a global bump region,
//!   per-worker `attention` words polled at sends and backward branches, a stop-the-world Cheney
//!   collection led by whichever worker first fails to allocate; [`graph`] fuzzes it.
//! - [`deque`]: a Chase–Lev deque per worker plus a global injection queue; the "independent
//!   futures" micro-benchmark.
//! - [`sched`]: the checkpoint scheduler and the allocation-class ledger on a two-process toy.
//!
//! Words are `u64` as in `spikes/toy-heap` and ADR-001: `NIL` is 0, a SmallInteger is
//! `(v << 1) | 1`, a reference is the absolute address `base + 8 · word_index` of the object's H0.
#![forbid(unsafe_code)]

pub mod deque;
pub mod graph;
pub mod heap;
pub mod sched;

use std::time::Duration;

// ------------------------------------------------------------------ header layout (ADR-001)
/// H0 bit 1: the object was copied; `H0 & !7` is the forwarding address overlaying H0.
pub const FORWARDED: u64 = 1 << 1;
/// Bits owned by the collector (GC mark, FORWARDED); cleared in every copy.
pub const GC_BITS: u64 = 0b11;
/// FORMAT (H0 bits 8–15): tagged words, scanned and relocated.
pub const FORMAT_POINTERS: u8 = 0;
/// FORMAT: raw 64-bit words, never scanned.
pub const FORMAT_WORDS: u8 = 2;
pub const HEADER_WORDS: usize = 2;
pub const NIL: u64 = 0;
/// Distance between the two semispace bases; the space index of a reference is `offset >> 36`.
pub const SPACE_STRIDE: u64 = 1 << 36;
const MASK24: u64 = 0xFF_FFFF;

/// H0 = FORMAT << 8 | CLASS_INDEX << 16 | SIZE << 40 (flag bits 0–7 zero).
pub fn make_h0(class: u32, format: u8, size: u32) -> u64 {
    debug_assert!(class as u64 <= MASK24 && size as u64 <= MASK24);
    (format as u64) << 8 | (class as u64) << 16 | (size as u64) << 40
}
pub fn h0_format(h0: u64) -> u8 { (h0 >> 8) as u8 }
pub fn h0_size(h0: u64) -> u32 { (h0 >> 40) as u32 }
/// H1 = IDENT_HASH (bits 0–31) | LEAF_SUBDIVISION tag (bits 32–63).
pub fn make_h1(ident_hash: u32, tag: u32) -> u64 { ident_hash as u64 | (tag as u64) << 32 }
pub fn h1_hash(h1: u64) -> u32 { h1 as u32 }
pub fn small_int(v: i64) -> u64 { ((v << 1) | 1) as u64 }
pub fn small_int_value(w: u64) -> i64 { (w as i64) >> 1 }
pub fn is_ref(w: u64) -> bool { w != NIL && w & 7 == 0 }

// ------------------------------------------------------------------ mixing and PRNG
/// splitmix64 finalizer.
pub fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
/// Deterministic PRNG (splitmix64) for fuzzing, victim selection and the reference scheduler.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }
    pub fn below(&mut self, n: u64) -> u64 { self.next_u64() % n }
    pub fn chance(&mut self, percent: u64) -> bool { self.below(100) < percent }
}

// ------------------------------------------------------------------ statistics
/// Median, p99 and maximum of a sample of durations.
#[derive(Clone, Copy, Debug, Default)]
pub struct Summary { pub n: usize, pub median: Duration, pub p99: Duration, pub max: Duration }
impl Summary {
    pub fn of(mut v: Vec<Duration>) -> Summary {
        if v.is_empty() { return Summary::default(); }
        v.sort();
        let n = v.len();
        Summary { n, median: v[n / 2], p99: v[(n * 99 / 100).min(n - 1)], max: v[n - 1] }
    }
    /// `median / p99 / max` in microseconds.
    pub fn us(&self) -> String {
        let f = |d: Duration| format!("{:.1}", d.as_secs_f64() * 1e6);
        format!("{} / {} / {}", f(self.median), f(self.p99), f(self.max))
    }
}
