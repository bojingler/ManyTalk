//! Spike `authority-barrier` — evidence for ADR-002 (spec §4, §34.4 "ownership checks"): cost of
//! the per-access authority check ("access barrier") inside an interpreter-shaped loop (bytecode
//! fetch, 16-way jump-table dispatch, operand stack, receiver register, cold out-of-line paths)
//! relative to unchecked slot access. Standard library only. `cargo run --release [rounds]`.
//! Objects (ADR-001) are `[u64; 16]`: H0, H1 (hash | tag << 32), 8 slots, 6 words padding (one
//! 128-byte line, shift addressing). The heap is a fixed-size boxed array with masked indices, so
//! no variant carries bounds checks in the hot loop.

use std::collections::HashMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicU32, Ordering::Acquire};
use std::time::Instant;

// ---------------------------------------------------------------- object model (ADR-001)

const HDR: usize = 2;
const OBJ_WORDS: usize = 16;
const TAG_RUNTIME: u32 = 0;
const TAG_VALUE: u32 = 1;
/// Spike convention: the high tag bit marks a shared region, the low bits index the region table.
const TAG_SHARED: u32 = 0x8000_0000;
const HOME_TAG: u32 = 2;
/// Variants c, d, f, h, i, j spread objects over tags 2..=9: eight distinct cache slots.
const PRIVATE_TAGS: u64 = 8;
/// Per-mille share of objects in (d) tagged 18..=25, which collide with 2..=9 in `tag & 15`.
const COLLIDING_PERMILLE: u64 = 55;

type Obj = [u64; OBJ_WORDS];
type Heap<const N: usize> = [Obj; N];

// ---------------------------------------------------------------- authority (ADR-002)

const V_NONE: u8 = 0;
const V_RO: u8 = 1;
const V_RW: u8 = 2;
/// Not a verdict: the fast path defers to `barrier_miss`, after which the bytecode re-executes.
const V_MISS: u8 = 3;

/// `AuthorityContext` of ADR-002 reduced to what the fast path touches. `cache` is the ADR layout
/// (direct-mapped `(tag, verdict)`); `packed` is the same pair in one word (`tag | verdict << 32`);
/// `rd`/`wr` are the "minimal" layout: the tags whose verdict allows a read (RO or RW) resp. a
/// write (RW), one load and one compare. `table` stands in for subdivision → region → grants.
#[repr(C, align(128))]
struct AuthorityContext {
    cache: [(u32, u8); 16],
    rd: [u32; 16],
    wr: [u32; 16],
    packed: [u64; 16],
    regions: [AtomicU32; 8], // shared-region state words (0 = quiescent); a real table is global
    home_tag: u32,
    misses: u64,
    faults: u64,
    table: HashMap<u32, u8>,
}

impl AuthorityContext {
    fn new(home_tag: u32) -> Self {
        let tags = HOME_TAG..HOME_TAG + PRIVATE_TAGS as u32;
        let table = tags.flat_map(|t| [(t, V_RW), (t + 16, V_RW)]).collect(); // t + 16: variant (d)
        let mut rd = [u32::MAX; 16];
        rd[1] = TAG_VALUE; // completed values are always readable
        let (regions, cache) = (std::array::from_fn(|_| AtomicU32::new(0)), [(u32::MAX, V_NONE); 16]);
        Self { cache, rd, wr: [u32::MAX; 16], packed: [u64::MAX; 16], regions, home_tag, misses: 0, faults: 0, table }
    }
}

/// Everything off the fast path: `authority::check` for a private tag (refills the caches), tag 0
/// (`OwnershipError` outside a trusted primitive), a non-quiescent shared region (ADR-006, out of
/// scope). Returns whether the operation may proceed; if so the interpreter re-executes the bytecode.
#[cold] #[inline(never)]
fn barrier_miss(ctx: &mut AuthorityContext, h1: u64, write: bool) -> bool {
    let tag = (h1 >> 32) as u32;
    ctx.misses += 1;
    if tag == TAG_RUNTIME || tag & TAG_SHARED != 0 { return false; }
    let v = if tag == ctx.home_tag { V_RW } else { ctx.table.get(&tag).copied().unwrap_or(V_NONE) };
    let s = (tag & 15) as usize;
    (ctx.cache[s], ctx.packed[s]) = ((tag, v), tag as u64 | (v as u64) << 32);
    if v != V_NONE { ctx.rd[s] = tag; }
    if v == V_RW { ctx.wr[s] = tag; }
    if write { v == V_RW } else { v != V_NONE }
}

#[inline(always)]
fn shared_verdict(ctx: &AuthorityContext, tag: u32) -> u8 {
    if ctx.regions[(tag & 7) as usize].load(Acquire) == 0 { V_RW } else { V_MISS }
}

/// The ADR-002 fast path in the ADR's own order: 1. completed value (reads succeed, writes fail),
/// 2. runtime-protected (OwnershipError unless in a trusted primitive), 3. shared region (bypass
/// the cache, read the state word), 4. private region (probe the direct-mapped cache).
#[inline(always)]
fn verdict_adr(ctx: &AuthorityContext, h1: u64) -> u8 {
    let tag = (h1 >> 32) as u32;
    match tag {
        TAG_VALUE => V_RO,
        TAG_RUNTIME => V_MISS,
        _ if tag & TAG_SHARED != 0 => shared_verdict(ctx, tag),
        _ => match ctx.cache[(tag & 15) as usize] {
            (t, v) if t == tag => v,
            _ => V_MISS,
        },
    }
}

/// Minimal shape: probe the per-operation tag cache first (one load, one compare); tags 0, 1 and
/// shared tags never enter it and are classified on the miss side.
#[inline(always)]
fn verdict_min<const WRITE: bool>(ctx: &AuthorityContext, h1: u64) -> u8 {
    let tag = (h1 >> 32) as u32;
    let s = (tag & 15) as usize;
    if tag == (if WRITE { ctx.wr[s] } else { ctx.rd[s] }) { V_RW } else { classify(ctx, tag) }
}

#[inline(always)]
fn classify(ctx: &AuthorityContext, tag: u32) -> u8 {
    if tag & TAG_SHARED != 0 { shared_verdict(ctx, tag) } else if tag == TAG_VALUE { V_RO } else { V_MISS }
}

/// Attribution shape (i): the ADR order (steps 1–3), then the per-operation tag cache.
#[inline(always)]
fn verdict_adr_split<const WRITE: bool>(ctx: &AuthorityContext, h1: u64) -> u8 {
    let tag = (h1 >> 32) as u32;
    match tag {
        TAG_VALUE => V_RO,
        TAG_RUNTIME => V_MISS,
        _ if tag & TAG_SHARED != 0 => shared_verdict(ctx, tag),
        _ if tag == (if WRITE { ctx.wr[(tag & 15) as usize] } else { ctx.rd[(tag & 15) as usize] }) => V_RW,
        _ => V_MISS,
    }
}

/// Attribution shape (j): the ADR order, then the `(tag, verdict)` pair loaded as one word.
#[inline(always)]
fn verdict_adr_packed(ctx: &AuthorityContext, h1: u64) -> u8 {
    let tag = (h1 >> 32) as u32;
    let e = ctx.packed[(tag & 15) as usize];
    match tag {
        TAG_VALUE => V_RO,
        TAG_RUNTIME => V_MISS,
        _ if tag & TAG_SHARED != 0 => shared_verdict(ctx, tag),
        _ if e as u32 == tag => (e >> 32) as u8,
        _ => V_MISS,
    }
}

// ---------------------------------------------------------------- interpreter

const OP_PUSH: u32 = 0; // push receiver slot `field`
const OP_STORE: u32 = 1; // pop into receiver slot `field`
const OP_CONST: u32 = 2; // push the literal `field`
const OP_ADD: u32 = 3; const OP_SUB: u32 = 4; const OP_MUL: u32 = 5; // 3..=8: binary ALU ops
const OP_AND: u32 = 6; const OP_OR: u32 = 7; const OP_XOR: u32 = 8;
const OP_POP: u32 = 9; const OP_DUP: u32 = 10; const OP_SWAP: u32 = 11; const OP_NEG: u32 = 12; // stack shuffles
const OP_JUMP: u32 = 13; // skip the next `field` words
const OP_RECV: u32 = 14; // switch receiver (stands for method entry / a new `self`); 15 traps

// Barrier modes, selected per monomorphisation: none; ADR-002 order on every access; per-operation
// tag cache probed first on every access; ADR-002 check once per receiver switch (verdict in a
// register); and the two attribution shapes (i) and (j).
const UNCHECKED: u8 = 0; const ADR: u8 = 1; const MINIMAL: u8 = 2; const HOISTED: u8 = 3;
const ADR_SPLIT: u8 = 4; const ADR_PACKED: u8 = 5;

#[cold] #[inline(never)]
fn trap(ctx: &mut AuthorityContext, word: u32) {
    ctx.faults += 1;
    black_box(word);
}

/// One pass over `code`; returns a checksum. Denied accesses and illegal opcodes count in `ctx.faults`.
#[inline(never)]
fn interp<const MODE: u8, const N: usize>(code: &[u32], heap: &mut Heap<N>, ctx: &mut AuthorityContext) -> u64 {
    let mut stack = [0u64; 64];
    let (mut sp, mut pc, mut acc) = (0usize, 0usize, 0u64);
    let mut obj: &mut Obj = &mut heap[0]; // the receiver register
    let mut hoisted = V_RW; // verdict established at the last OP_RECV (HOISTED only)
    macro_rules! check {
        ($h1:expr, $write:literal) => {
            match MODE {
                ADR => verdict_adr(ctx, $h1),
                MINIMAL => verdict_min::<$write>(ctx, $h1),
                ADR_SPLIT => verdict_adr_split::<$write>(ctx, $h1),
                ADR_PACKED => verdict_adr_packed(ctx, $h1),
                _ => hoisted,
            }
        };
    }
    macro_rules! binop {
        ($f:expr) => {{ sp = sp.wrapping_sub(1); let (b, i) = (stack[sp & 63], sp.wrapping_sub(1) & 63); stack[i] = ($f)(stack[i], b); }};
    }
    while pc < code.len() {
        let c = code[pc];
        let field = ((c >> 8) & 7) as usize;
        match c & 15 {
            OP_PUSH => {
                let h1 = obj[1];
                let v = check!(h1, false);
                if v != V_RO && v != V_RW {
                    // Off the hot path and self-contained, so the hot path stays straight-line.
                    if v == V_MISS && barrier_miss(ctx, h1, false) { continue; } // re-execute, cache refilled
                    (ctx.faults, stack[sp & 63], sp, pc) = (ctx.faults + 1, 0, sp + 1, pc + 1);
                    continue;
                }
                stack[sp & 63] = obj[HDR + field];
                sp += 1;
            }
            OP_STORE => {
                let h1 = obj[1];
                let v = check!(h1, true);
                if v != V_RW {
                    if v == V_MISS && barrier_miss(ctx, h1, true) { continue; }
                    (ctx.faults, sp, pc) = (ctx.faults + 1, sp.wrapping_sub(1), pc + 1); // discard the value
                    continue;
                }
                sp = sp.wrapping_sub(1);
                let x = stack[sp & 63];
                (obj[HDR + field], acc) = (x, acc.wrapping_add(x));
            }
            OP_CONST => { stack[sp & 63] = field as u64; sp += 1; }
            OP_ADD => binop!(u64::wrapping_add),
            OP_SUB => binop!(u64::wrapping_sub),
            OP_MUL => binop!(u64::wrapping_mul),
            OP_AND => binop!(|a, b| a & b),
            OP_OR => binop!(|a, b| a | b),
            OP_XOR => binop!(|a, b| a ^ b),
            OP_POP => { sp = sp.wrapping_sub(1); acc ^= stack[sp & 63]; }
            OP_DUP => { stack[sp & 63] = stack[sp.wrapping_sub(1) & 63]; sp += 1; }
            OP_SWAP => stack.swap(sp.wrapping_sub(1) & 63, sp.wrapping_sub(2) & 63),
            OP_NEG => stack[sp.wrapping_sub(1) & 63] = stack[sp.wrapping_sub(1) & 63].wrapping_neg(),
            OP_JUMP => pc += field,
            OP_RECV => {
                obj = &mut heap[(c >> 16) as usize & (N - 1)];
                if MODE == HOISTED {
                    let h1 = obj[1];
                    hoisted = verdict_adr(ctx, h1);
                    if hoisted == V_MISS {
                        if barrier_miss(ctx, h1, false) { continue; }
                        hoisted = V_NONE;
                    }
                }
            }
            _ => trap(ctx, c),
        }
        pc += 1;
    }
    for x in stack {
        acc = acc.wrapping_add(x);
    }
    black_box(acc)
}

// ---------------------------------------------------------------- workload

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); // splitmix64
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 { ((self.next() >> 32) * n) >> 32 }
}

struct Program { code: Vec<u32>, executed: u64, reads: u64, writes: u64 }

/// (opcode, share in per cent, operands needed, stack delta). 52 % of bytecodes access a slot,
/// reads:writes ≈ 69:31, and a receiver serves ~7 accesses (a short method).
const MIX: [(u32, u64, i64, i64); 15] = [
    (OP_PUSH, 36, 0, 1), (OP_STORE, 16, 1, -1), (OP_CONST, 5, 0, 1), (OP_ADD, 8, 2, -1), (OP_SUB, 4, 2, -1),
    (OP_MUL, 2, 2, -1), (OP_AND, 2, 2, -1), (OP_OR, 2, 2, -1), (OP_XOR, 2, 2, -1), (OP_POP, 7, 1, -1),
    (OP_DUP, 2, 1, 1), (OP_SWAP, 2, 2, 0), (OP_NEG, 2, 1, 0), (OP_JUMP, 3, 0, 0), (OP_RECV, 7, 0, 0),
];

/// ~`words` bytecodes drawn from `MIX`. The operand stack depth is kept within 0..=48 by
/// substituting a push/store when the sampled opcode would underflow/overflow. Jumps skip 0–3
/// filler words that are never executed (and would trap if they were). With `period = Some(p)` a
/// block of `p` words (padded back to depth 0) is tiled instead, so dispatch becomes predictable.
fn generate(words: usize, nobj: usize, seed: u64, period: Option<usize>) -> Program {
    let mut rng = Rng(seed);
    let mut p = Program { code: Vec::with_capacity(words + 4), executed: 0, reads: 0, writes: 0 };
    let mut depth = 0i64;
    while p.code.len() < period.unwrap_or(words) {
        let mut r = rng.below(100);
        let mut e = *MIX.iter().find(|m| (r < m.1) || { r -= m.1; false }).unwrap_or(&MIX[14]);
        if depth < e.2 { e = MIX[0]; } // underflow: push instead
        else if depth >= 48 && e.3 > 0 { e = MIX[1]; } // overflow: store instead
        depth += e.3;
        p.reads += (e.0 == OP_PUSH) as u64;
        p.writes += (e.0 == OP_STORE) as u64;
        let field = rng.below(8) as u32;
        let word = match e.0 {
            OP_RECV => OP_RECV | ((rng.below(nobj as u64) as u32) << 16),
            OP_JUMP => OP_JUMP | ((field & 3) << 8),
            o => o | (field << 8),
        };
        p.code.push(word);
        p.executed += 1;
        if e.0 == OP_JUMP {
            for _ in 0..(field & 3) { p.code.push((rng.next() as u32) | 15); } // filler: illegal, never executed
        }
    }
    if period.is_some() {
        p.code.extend(std::iter::repeat_n(OP_POP, depth as usize));
        p.executed += depth as u64;
        let (block, reps) = (p.code.clone(), (words / p.code.len()) as u64);
        (1..reps).for_each(|_| p.code.extend_from_slice(&block));
        (p.executed, p.reads, p.writes) = (p.executed * reps, p.reads * reps, p.writes * reps);
    }
    p
}

/// Same slot values and identity hashes for every variant (separate data RNG); only tags differ.
fn make_heap<const N: usize>(tag_of: Tagger) -> Box<Heap<N>> {
    let (mut data, mut tags) = (Rng(0xDA7A), Rng(0x7A95));
    let mut v = vec![[0u64; OBJ_WORDS]; N];
    for (i, obj) in v.iter_mut().enumerate() {
        obj[0] = ((i as u64 & 0xffff) << 16) | 0x100; // CLASS_INDEX + FORMAT (cosmetic)
        obj[1] = ((tag_of(&mut tags) as u64) << 32) | (data.next() & 0xffff_ffff); // tag:hash
        obj[HDR..HDR + 8].iter_mut().for_each(|s| *s = data.next() >> 3);
    }
    v.into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!("heap size"))
}

// ---------------------------------------------------------------- variants and harness

type Tagger = fn(&mut Rng) -> u32;
const EIGHT: Tagger = |r| HOME_TAG + r.below(PRIVATE_TAGS) as u32;

/// (id, description, barrier mode, tag assignment per object).
const VARIANTS: [(char, &str, u8, Tagger); 10] = [
    ('a', "unchecked access", UNCHECKED, |_| HOME_TAG),
    ('b', "ADR barrier, all objects home tag", ADR, |_| HOME_TAG),
    ('c', "ADR barrier, 8 tags, all cached", ADR, EIGHT),
    ('d', "ADR barrier, 8 tags, ~1 % misses", ADR, |r| EIGHT(r) + if r.below(1000) < COLLIDING_PERMILLE { 16 } else { 0 }),
    ('e', "ADR barrier, shared regions (state word)", ADR, |r| TAG_SHARED | r.below(8) as u32),
    ('f', "minimal barrier, 8 tags, all cached", MINIMAL, EIGHT),
    ('g', "minimal barrier, shared regions", MINIMAL, |r| TAG_SHARED | r.below(8) as u32),
    ('h', "check hoisted to receiver switch, 8 tags", HOISTED, EIGHT),
    ('i', "attribution: ADR order, per-op tag cache", ADR_SPLIT, EIGHT),
    ('j', "attribution: ADR order, packed u64 entry", ADR_PACKED, EIGHT),
];

struct Lane<const N: usize> { heap: Box<Heap<N>>, ctx: AuthorityContext, ns: Vec<f64> } // per variant

fn percentile(xs: &[f64], p: usize) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    s[(s.len() - 1) * p / 100]
}

fn bench<const N: usize>(rounds: usize, warmup: usize, period: Option<usize>) {
    const { assert!(N.is_power_of_two()) };
    let prog = generate(1 << 20, N, 0x5EED_0000 + N as u64, period);
    let run = |mode: u8, lane: &mut Lane<N>| match mode {
        UNCHECKED => interp::<UNCHECKED, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
        ADR => interp::<ADR, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
        MINIMAL => interp::<MINIMAL, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
        ADR_SPLIT => interp::<ADR_SPLIT, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
        ADR_PACKED => interp::<ADR_PACKED, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
        _ => interp::<HOISTED, N>(&prog.code, &mut lane.heap, &mut lane.ctx),
    };
    let accesses = (prog.reads + prog.writes) as f64;
    let lane = |v: &(char, &str, u8, Tagger)| Lane { heap: make_heap::<N>(v.3), ctx: AuthorityContext::new(HOME_TAG), ns: Vec::new() };
    let mut lanes: Vec<Lane<N>> = VARIANTS.iter().map(lane).collect();
    for round in 0..warmup + rounds {
        let mut sums = Vec::with_capacity(VARIANTS.len());
        for (v, lane) in VARIANTS.iter().zip(lanes.iter_mut()) {
            let t = Instant::now();
            sums.push(run(v.2, lane));
            let dt = t.elapsed().as_nanos() as f64;
            if round >= warmup { lane.ns.push(dt); }
        }
        // Every variant must compute the same checksum and fault nowhere.
        assert!(sums.iter().all(|&s| s == sums[0]) && lanes.iter().all(|l| l.ctx.faults == 0), "diverged: {sums:?}");
    }
    let (kb, n, ex, rd) = (N * OBJ_WORDS * 8 / 1024, prog.code.len(), prog.executed, prog.reads as f64 / accesses * 100.0);
    let wr = accesses / ex as f64 * 100.0;
    let shape = period.map_or("random stream".into(), |p| format!("{p}-word block tiled, predictable dispatch"));
    println!("\n### Working set {N} objects × {} B = {kb} KB · program {n} words ({shape}), {ex} executed ({} reads, {} writes: {rd:.1} % reads, {wr:.1} % of bytecodes access a slot)\n", OBJ_WORDS * 8, prog.reads, prog.writes);
    println!("| id | variant | ns/access | ns/bytecode | Δ ns/access | overhead vs (a) | p25–p75 ms/run | slow path |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    let base = percentile(&lanes[0].ns, 50);
    for (v, lane) in VARIANTS.iter().zip(&lanes) {
        let med = percentile(&lane.ns, 50);
        let miss = lane.ctx.misses as f64 / (accesses * (warmup + rounds) as f64) * 100.0;
        let (p25, p75) = (percentile(&lane.ns, 25) / 1e6, percentile(&lane.ns, 75) / 1e6);
        let (acc, bc, d, pct) = (med / accesses, med / ex as f64, (med - base) / accesses, (med - base) / base * 100.0);
        println!("| {} | {} | {acc:.3} | {bc:.3} | {d:+.3} | {pct:+.1} % | {p25:.2}–{p75:.2} | {miss:.3} % |", v.0, v.1);
    }
}

fn main() {
    let rounds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(31);
    let warmup = 5;
    println!("authority-barrier spike — ADR-002 access barrier cost in an interpreter-shaped loop");
    println!("round-robin over variants; {warmup} warm-up + {rounds} timed rounds per variant; medians");
    bench::<512>(rounds, warmup, None);
    bench::<16384>(rounds, warmup, None);
    bench::<512>(rounds, warmup, Some(256));
}
