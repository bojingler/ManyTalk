//! Part Z of spike `gc-barrier`: the rows zoning's store barrier needs (ADR-033 D.3, slice WS-Z2;
//! ADR-031 K row 4), in the form of part A (tight loops, `black_box`, every state of a form the same
//! machine code, the states data).
//!
//! The site of ADR-033 B: the physical store, then B.3's **generational filter** (record when the
//! new value is a reference into the young zone and the holder is not in the young zone: two shifts
//! of offsets from `base` by `SPACE_SHIFT + 1`, two branches), then B.4's out-of-line path, which
//! reaches the worker's buffer **through a thread-local** naming the heap and the slot, checks that
//! the slot's registered thread is its own, and appends one word (the holder) or two (holder and
//! slot, for a holder of more than 256 slots), unless the record equals the buffer's last (the
//! one-entry filter); a full buffer is handed to the heap's lock-free stack and an empty one taken
//! from the slot's pool of four. Beside it: the card marks (conditional on the same filter, and
//! unconditional for scale), the combined site of B.6 (the marking flag's test before the store),
//! the context in a register as compiled code would keep it (B.7), and a shape where k threads store
//! into neighbouring holders.
//!
//! | Form | What it adds to the store |
//! |---|---|
//! | `Z_NONE` | nothing: the baseline |
//! | `Z_FOFF` | ADR-030A F.6 (a): the marking flag's byte and branch before the store (B.6's pre-write half, clear) |
//! | `Z_G` | B.3's filter, the value's test first, then B.4's record through the thread-local (one-entry filter) |
//! | `Z_GH` | the same, the holder's test first |
//! | `Z_G1` | the same predicate as one comparison (`value zone < holder zone`), one branch |
//! | `Z_GN` | `Z_G` without the one-entry filter |
//! | `Z_GR` | `Z_G` with the context passed in a register (B.7), no thread-local |
//! | `Z_CC` | the filter, then a card byte store (cards of 512 bytes) |
//! | `Z_CK` | the filter, then the card byte tested and stored only when clean (not in D.3: the usual answer to shared card lines) |
//! | `Z_CU` | a card byte store at every store, for scale |
//! | `Z_GF` | the combined site: the flag's test before the store and `Z_G`'s filter after it (B.6) |
//!
//! The address model (ADR-033 A.2): offsets from a virtual `base` (2⁴⁴); the young zone below
//! `base + 2⁴³`, the old zone above. A lane's holders are real memory whose virtual offset is their
//! address less a per-lane constant (`zb`), so that one lane's holders are young and another's old
//! with the same code; a value is a word of the stream or'ed with its zone's base.

use std::cell::Cell;
use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize};
use std::time::Instant;

use crate::clock::{self, Qos, ticks};
use crate::fast::{BUF_WORDS, HDR, N_OBJ, OBJ_WORDS, Obj, Rng, SATB, Stack, is_ref, median_of};
use crate::slow::report;

// ---------------------------------------------------------------- the zones (ADR-033 A.2)

/// `base` today (2⁴⁴) and the zone shift, `SPACE_SHIFT + 1` with `SPACE_STRIDE` 2⁴² (A.2, B.3).
pub const VBASE: u64 = 1 << 44;
pub const ZONE_SHIFT: u32 = 43;
pub const OLD: u64 = 1 << ZONE_SHIFT;
/// A value's payload: below 2⁴⁰, a multiple of 8 (a reference's tag 000).
const PAYLOAD: u64 = ((1 << 40) - 1) & !7;

/// Cards of 512 bytes (D.3), the byte a mark stores.
pub const CARD_SHIFT: u32 = 9;
const DIRTY: u8 = 1;

/// B.4: a holder of more than 256 slots (the copy's piece size) is recorded with its slot. The
/// spike keeps a slot count in H0's bits 32 to 47 (a stand-in for the header's size field: the
/// out-of-line path loads the holder's first word and compares).
pub const PIECE_SLOTS: u64 = 256;
const H0_SLOTS_SHIFT: u32 = 32;

/// The largest pool a slot may have (the hand-in's batches); the record lanes use B.4's four.
pub const POOL_MAX: usize = 64;
pub const POOL_B4: usize = 4;

// ---------------------------------------------------------------- the forms

pub const Z_NONE: u8 = 0;
pub const Z_FOFF: u8 = 1;
pub const Z_G: u8 = 2;
pub const Z_GH: u8 = 3;
pub const Z_G1: u8 = 4;
pub const Z_GN: u8 = 5;
pub const Z_GR: u8 = 6;
pub const Z_CC: u8 = 7;
pub const Z_CK: u8 = 8;
pub const Z_CU: u8 = 9;
pub const Z_GF: u8 = 10;

// ---------------------------------------------------------------- the heap's buffers (B.4)

/// What the heap keeps for the records: the lock-free stack of full buffers (ADR-030A F.5's form),
/// the buffers themselves (allocated once, never by a record) and the overflow flag (A.3).
pub struct ZHeap {
    pub full: Stack,
    base: *mut u64,
    pub overflow: AtomicBool,
}

// SAFETY: the buffers are owned one at a time, by a slot or by the stack (B.4); the rest is atomic.
unsafe impl Sync for ZHeap {}
unsafe impl Send for ZHeap {}

impl ZHeap {
    pub fn new(buffers: usize) -> Self {
        let layout = std::alloc::Layout::from_size_align(buffers * BUF_WORDS * 8, 128).unwrap();
        // SAFETY: non-zero size; the buffers live as long as the spike (never freed).
        let base = unsafe { std::alloc::alloc_zeroed(layout) } as *mut u64;
        assert!(!base.is_null(), "allocation failed");
        ZHeap { full: Stack::new(buffers), base, overflow: AtomicBool::new(false) }
    }
    pub fn buf(&self, i: u32) -> *mut u64 {
        // SAFETY: `i` is below the count `new` allocated (the caller's indices come from it).
        unsafe { self.base.add(i as usize * BUF_WORDS) }
    }
}

/// B.4's per-worker slot: the current buffer, the one-entry filter's last record, the pool, the
/// thread that registered last. Written by its own thread only (the leader in a stop in the real
/// design); 128-byte aligned so that two slots never share a line.
#[repr(C, align(128))]
pub struct ZSlot {
    pub buf: *mut u64,
    pub idx: usize,
    pub last0: u64,
    pub last1: u64,
    pub heap: *const ZHeap,
    pub cur: u32,
    pub npool: usize,
    pub pool_cap: usize,
    pub registered: AtomicUsize,
    pub handins: u64,
    pub drains: u64,
    pub nhanded: usize,
    pub pool: [u32; POOL_MAX],
    pub handed: [u32; POOL_MAX],
}

impl ZSlot {
    /// A slot of `heap` holding buffer `first` and the next `pool_cap` ones in its pool.
    pub fn new(heap: &ZHeap, first: u32, pool_cap: usize) -> Self {
        assert!(pool_cap <= POOL_MAX);
        let mut pool = [0u32; POOL_MAX];
        for (j, p) in pool.iter_mut().take(pool_cap).enumerate() {
            *p = first + 1 + j as u32;
        }
        ZSlot {
            buf: heap.buf(first),
            idx: 0,
            last0: u64::MAX,
            last1: u64::MAX,
            heap,
            cur: first,
            npool: pool_cap,
            pool_cap,
            registered: AtomicUsize::new(0),
            handins: 0,
            drains: 0,
            nhanded: 0,
            pool,
            handed: [0; POOL_MAX],
        }
    }
}

/// B.4's hand-in: the full buffer onto the heap's stack, an empty one from the slot's pool. Should
/// the pool be empty, the real path sets the overflow flag and the next collection, a full one,
/// drains the stack in its stop. The spike stands in for that collection without touching the
/// stack: the slot keeps the indices it handed in and takes them back into its pool (counted in
/// `drains`), so that the stack sees only the mutators' pushes, as between two stops. The stack's
/// list is then stale (a buffer pushed again while on it) and is never popped: a hand-in's cost is
/// the push's, which is all the mutator pays.
///
/// # Safety
/// `s` is the calling thread's own slot; its heap outlives it.
#[cold]
#[inline(never)]
pub unsafe fn z_hand_in(s: &mut ZSlot) {
    // SAFETY: the slot's heap outlives it (the caller's bound).
    let heap = unsafe { &*s.heap };
    if s.npool == 0 {
        s.drains += 1;
        s.npool = s.nhanded;
        s.pool[..s.nhanded].copy_from_slice(&s.handed[..s.nhanded]);
        s.nhanded = 0;
    }
    heap.full.push(s.cur);
    s.handed[s.nhanded] = s.cur;
    s.nhanded += 1;
    s.npool -= 1;
    s.cur = s.pool[s.npool];
    s.buf = heap.buf(s.cur);
    s.idx = 0;
    s.handins += 1;
}

/// B.4's append: one word (the holder's offset) or, for a holder of more than 256 slots, two (the
/// offset with bit 0 set, then the slot), skipped when equal to the last record (`FILTER`); a
/// buffer with no room for two more words is handed in.
///
/// # Safety
/// `s` is the calling thread's own slot; `h` a live holder.
#[inline(always)]
unsafe fn append<const FILTER: bool>(s: &mut ZSlot, h: *const Obj, ho: u64, field: usize) {
    unsafe {
        let slots = ((*h)[0].load(Relaxed) >> H0_SLOTS_SHIFT) & 0xffff;
        if slots > PIECE_SLOTS {
            let (a, b) = (ho | 1, (HDR + field) as u64);
            if FILTER && s.last0 == a && s.last1 == b {
                return;
            }
            *s.buf.add(s.idx) = a;
            *s.buf.add(s.idx + 1) = b;
            s.idx += 2;
            s.last0 = a;
            s.last1 = b;
        } else {
            if FILTER && s.last0 == ho {
                return;
            }
            *s.buf.add(s.idx) = ho;
            s.idx += 1;
            s.last0 = ho;
        }
        if s.idx + 2 > BUF_WORDS {
            z_hand_in(s);
        }
    }
}

// ---------------------------------------------------------------- the thread-local (B.4)

/// What the thread-local names: the heap and the slot (B.4).
#[derive(Clone, Copy)]
pub struct Ctx {
    pub heap: *const ZHeap,
    pub slot: *mut ZSlot,
}

impl Ctx {
    const NONE: Ctx = Ctx { heap: std::ptr::null(), slot: std::ptr::null_mut() };
}

thread_local! {
    /// Constant-initialised and without a destructor: the platform's own thread-local access, with
    /// no lazy initialisation and no state check (`LocalKey::with` cannot fail here).
    static CTX: Cell<Ctx> = const { Cell::new(Ctx::NONE) };
}

/// The calling thread's token: the address of its own thread-local, unique among live threads.
pub fn token() -> usize {
    CTX.with(|c| c as *const Cell<Ctx> as usize)
}

/// `Heap::register_idle_thread`'s part here (B.4): the thread-local names the heap and the slot,
/// and the slot records this thread as the one that registered last.
///
/// # Safety
/// `slot` is live and belongs to `heap`.
pub unsafe fn register(heap: *const ZHeap, slot: *mut ZSlot) {
    CTX.with(|c| {
        c.set(Ctx { heap, slot });
        // SAFETY: the caller's bound.
        unsafe { (*slot).registered.store(c as *const Cell<Ctx> as usize, Relaxed) };
    });
}

/// B.4's out-of-line path as the interpreter reaches it: `is_reference` first, then the
/// thread-local, the heap and the registered thread compared (a mismatch: no buffer, the overflow
/// flag), then the append.
///
/// # Safety
/// `heap` is live, `h` a live holder of it.
#[cold]
#[inline(never)]
pub unsafe fn rec_tls<const FILTER: bool>(heap: *const ZHeap, h: *const Obj, ho: u64, field: usize, v: u64) {
    if !is_ref(v) {
        return;
    }
    CTX.with(|c| {
        let ctx = c.get();
        let me = c as *const Cell<Ctx> as usize;
        // SAFETY: a registered slot is live while its heap is (the caller's bound).
        unsafe {
            if ctx.heap != heap || (*ctx.slot).registered.load(Relaxed) != me {
                (*heap).overflow.store(true, Relaxed);
                return;
            }
            append::<FILTER>(&mut *ctx.slot, h, ho, field);
        }
    });
}

/// B.7's context in a register: the same checks and append, the context an argument.
pub struct RegCtx {
    pub heap: *const ZHeap,
    pub slot: *mut ZSlot,
    pub me: usize,
}

/// # Safety
/// As [`rec_tls`]; `rc` names a live slot of `heap`.
#[cold]
#[inline(never)]
pub unsafe fn rec_reg<const FILTER: bool>(rc: &RegCtx, heap: *const ZHeap, h: *const Obj, ho: u64, field: usize, v: u64) {
    if !is_ref(v) {
        return;
    }
    // SAFETY: the caller's bound.
    unsafe {
        if rc.heap != heap || (*rc.slot).registered.load(Relaxed) != rc.me {
            (*heap).overflow.store(true, Relaxed);
            return;
        }
        append::<FILTER>(&mut *rc.slot, h, ho, field);
    }
}

/// The pre-write half's body (B.6) while the marking flag is set: never taken in these rows (the
/// flag is clear), kept out of line as a marker's would be.
#[cold]
#[inline(never)]
fn pre_slow(slot: *const AtomicU64) {
    // SAFETY: `slot` is a live slot (the site's caller's bound).
    black_box(unsafe { (*slot).load(Relaxed) });
}

// ---------------------------------------------------------------- a lane: one state of one form

/// One state of one form: where its holders lie (`zb`), which zone its values name (`vor`), its
/// streams, its card table (biased so that `ho >> 9` indexes it), its heap and slot.
pub struct ZLane {
    pub objs: *const Obj,
    pub zb: u64,
    pub vbase: u64,
    pub vor: u64,
    pub idx: *const u32,
    pub vals: *const u64,
    pub mask: usize,
    pub cards: *const AtomicU8,
    pub card_mem: *const AtomicU8,
    pub card_len: usize,
    pub heap: *const ZHeap,
    pub slot: *mut ZSlot,
    pub flag: AtomicU8,
    pub rc: RegCtx,
}

// SAFETY: read-only pointers into storage kept alive for the run; a lane runs on one thread at a time.
unsafe impl Sync for ZLane {}
unsafe impl Send for ZLane {}

/// What the site holds in registers across the loop, as the heap's accessor holds `base` and
/// compiled code its context: the lane's constants, copied out of the lane (whose atomics would
/// otherwise make the compiler reload them after every store).
#[derive(Clone, Copy)]
pub struct Site {
    pub zb: u64,
    pub vbase: u64,
    pub cards: *const AtomicU8,
    pub heap: *const ZHeap,
    pub flag: *const AtomicU8,
    pub rc: *const RegCtx,
}

impl ZLane {
    pub fn site(&self) -> Site {
        Site { zb: self.zb, vbase: self.vbase, cards: self.cards, heap: self.heap, flag: &self.flag, rc: &self.rc }
    }
}

/// The site: the pre-write test (forms with the flag), the store, the post-write filter.
///
/// # Safety
/// `h` is a live holder of the lane `s` was taken from, `field < 8`.
#[inline(always)]
pub unsafe fn zsite<const F: u8>(s: Site, h: *const Obj, field: usize, v: u64) {
    unsafe {
        let slot = (h as *const AtomicU64).add(HDR + field);
        if (F == Z_FOFF || F == Z_GF) && (*s.flag).load(Relaxed) & SATB != 0 {
            pre_slow(slot);
        }
        (*slot).store(v, Relaxed);
        let ho = (h as u64).wrapping_sub(s.zb);
        let vz = v.wrapping_sub(s.vbase) >> ZONE_SHIFT;
        let hz = ho >> ZONE_SHIFT;
        let card = s.cards.wrapping_add((ho >> CARD_SHIFT) as usize);
        match F {
            Z_G | Z_GF => {
                if vz == 0 && hz != 0 {
                    rec_tls::<true>(s.heap, h, ho, field, v);
                }
            }
            Z_GH => {
                if hz != 0 && vz == 0 {
                    rec_tls::<true>(s.heap, h, ho, field, v);
                }
            }
            Z_G1 => {
                if vz < hz {
                    rec_tls::<true>(s.heap, h, ho, field, v);
                }
            }
            Z_GN => {
                if vz == 0 && hz != 0 {
                    rec_tls::<false>(s.heap, h, ho, field, v);
                }
            }
            Z_GR => {
                if vz == 0 && hz != 0 {
                    rec_reg::<true>(&*s.rc, s.heap, h, ho, field, v);
                }
            }
            Z_CC => {
                if vz == 0 && hz != 0 {
                    (*card).store(DIRTY, Relaxed);
                }
            }
            Z_CK => {
                if vz == 0 && hz != 0 && (*card).load(Relaxed) != DIRTY {
                    (*card).store(DIRTY, Relaxed);
                }
            }
            Z_CU => (*card).store(DIRTY, Relaxed),
            _ => {}
        }
    }
}

/// The store loop of part A, carrying the site: holder and value from the lane's streams.
///
/// # Safety
/// The lane's storage outlives the call; its stream indices are in range by construction.
#[inline(never)]
pub unsafe fn zstore<const F: u8>(l: &ZLane, n: usize) -> u64 {
    let (idx, vals, mask, objs, vor, site) = (l.idx, l.vals, l.mask, l.objs, l.vor, l.site());
    let mut i = n;
    while i != 0 {
        let j = i & mask;
        // SAFETY: `j <= mask`, both streams have `mask + 1` entries; `e & 0x1ff` is a holder.
        unsafe {
            let e = *idx.add(j);
            let h = objs.add((e & 0x1ff) as usize);
            zsite::<F>(site, h, ((e >> 16) & 7) as usize, *vals.add(j) | vor);
        }
        i -= 1;
    }
    black_box(0)
}

macro_rules! by_zform {
    ($form:expr, $l:expr, $n:expr) => {
        match $form {
            Z_NONE => zstore::<Z_NONE>($l, $n),
            Z_FOFF => zstore::<Z_FOFF>($l, $n),
            Z_G => zstore::<Z_G>($l, $n),
            Z_GH => zstore::<Z_GH>($l, $n),
            Z_G1 => zstore::<Z_G1>($l, $n),
            Z_GN => zstore::<Z_GN>($l, $n),
            Z_GR => zstore::<Z_GR>($l, $n),
            Z_CC => zstore::<Z_CC>($l, $n),
            Z_CK => zstore::<Z_CK>($l, $n),
            Z_CU => zstore::<Z_CU>($l, $n),
            _ => zstore::<Z_GF>($l, $n),
        }
    };
}

// ---------------------------------------------------------------- the lanes' data

/// The streams: holder (index | field << 16) and value payloads, the same for every lane.
pub struct ZStreams {
    pub idx: Vec<u32>,
    pub vals: Vec<u64>,
}

/// `holders` holders, fields 0 to 7, values below 2⁴⁰ (`seed` picks the data).
pub fn zstreams(bits: u32, holders: u64, seed: u64) -> ZStreams {
    let n = 1usize << bits;
    let mut r = Rng(seed);
    let mut idx = Vec::with_capacity(n);
    let mut vals = Vec::with_capacity(n);
    for _ in 0..n {
        idx.push(r.below(holders) as u32 | (r.below(8) as u32) << 16);
        vals.push(r.next() & PAYLOAD);
    }
    ZStreams { idx, vals }
}

/// The sharing shape's streams: the thread's `holders` in turn (so that no two consecutive stores
/// name one holder and the one-entry filter never hits), random fields, values below 2⁴⁰.
pub fn zstreams_turn(bits: u32, holders: u64, seed: u64) -> ZStreams {
    let mut s = zstreams(bits, 1, seed);
    for (j, e) in s.idx.iter_mut().enumerate() {
        *e = (j as u64 % holders) as u32 | (*e & 0x7_0000);
    }
    s
}

/// Repeated stores into one old slot (D.3's row for the one-entry filter): holder 7, field 3.
pub fn zstreams_rep(bits: u32, seed: u64) -> ZStreams {
    let mut s = zstreams(bits, 1, seed);
    s.idx.iter_mut().for_each(|e| *e = 7 | 3 << 16);
    s
}

#[derive(Clone, Copy)]
pub struct ZDef {
    pub id: &'static str,
    pub form: u8,
    /// The holders' zone and the values' zone (0 young, `OLD`).
    pub hzone: u64,
    pub vzone: u64,
    /// The holders' slot count (H0): above 256, two-word records.
    pub slots: u64,
    pub rep: bool,
}

const ZD: ZDef = ZDef { id: "", form: Z_NONE, hzone: OLD, vzone: 0, slots: 14, rep: false };

/// Every lane of the tight loop. States: `old` (the value not young: an old reference), `yh` (a
/// young value into a young holder), `rec` (a young value into an old holder: recorded), `rec2`
/// (the same into a holder of more than 256 slots: two words), `rep` (repeated stores of young
/// values into one old slot), `mark` (a card marked).
pub const ZDEFS: &[ZDef] = &[
    ZDef { id: "none", ..ZD },
    ZDef { id: "f-off", form: Z_FOFF, ..ZD },
    ZDef { id: "g-old", form: Z_G, vzone: OLD, ..ZD },
    ZDef { id: "g-yh", form: Z_G, hzone: 0, ..ZD },
    ZDef { id: "g-rec", form: Z_G, ..ZD },
    ZDef { id: "g-rec2", form: Z_G, slots: 300, ..ZD },
    ZDef { id: "g-rep", form: Z_G, rep: true, ..ZD },
    ZDef { id: "gh-old", form: Z_GH, vzone: OLD, ..ZD },
    ZDef { id: "gh-yh", form: Z_GH, hzone: 0, ..ZD },
    ZDef { id: "gh-rec", form: Z_GH, ..ZD },
    ZDef { id: "g1-old", form: Z_G1, vzone: OLD, ..ZD },
    ZDef { id: "g1-yh", form: Z_G1, hzone: 0, ..ZD },
    ZDef { id: "g1-rec", form: Z_G1, ..ZD },
    ZDef { id: "gn-rec", form: Z_GN, ..ZD },
    ZDef { id: "gn-rec2", form: Z_GN, slots: 300, ..ZD },
    ZDef { id: "gn-rep", form: Z_GN, rep: true, ..ZD },
    ZDef { id: "gr-rec", form: Z_GR, ..ZD },
    ZDef { id: "gr-rec2", form: Z_GR, slots: 300, ..ZD },
    ZDef { id: "gr-rep", form: Z_GR, rep: true, ..ZD },
    ZDef { id: "cc-old", form: Z_CC, vzone: OLD, ..ZD },
    ZDef { id: "cc-yh", form: Z_CC, hzone: 0, ..ZD },
    ZDef { id: "cc-mark", form: Z_CC, ..ZD },
    ZDef { id: "ck-mark", form: Z_CK, ..ZD },
    ZDef { id: "cu", form: Z_CU, ..ZD },
    ZDef { id: "gf-old", form: Z_GF, vzone: OLD, ..ZD },
    ZDef { id: "gf-yh", form: Z_GF, hzone: 0, ..ZD },
    ZDef { id: "gf-rec", form: Z_GF, ..ZD },
];

/// The holders: `count` objects of 16 words, 128-byte aligned, H0 carrying the slot count.
fn holders(count: usize, slots: u64, seed: u64) -> *const Obj {
    let layout = std::alloc::Layout::from_size_align(count * OBJ_WORDS * 8, 128).unwrap();
    // SAFETY: non-zero size; never freed (a spike).
    let objs = unsafe { std::alloc::alloc_zeroed(layout) } as *const Obj;
    assert!(!objs.is_null(), "allocation failed");
    let mut r = Rng(seed);
    for i in 0..count {
        // SAFETY: `i < count`.
        let o = unsafe { &*objs.add(i) };
        o[0].store((slots << H0_SLOTS_SHIFT) | ((i as u64 & 0xffff) << 16) | 0x100, Relaxed);
        o[1].store(r.next() & 0xffff_ffff, Relaxed);
        for w in &o[HDR..] {
            w.store(r.next() & PAYLOAD | VBASE, Relaxed);
        }
    }
    objs
}

/// A card table for `bytes` of holders, and its pointer biased for holders in zone `hzone` whose
/// offsets start at `hzone` (`ho >> 9` then indexes it).
fn cards(bytes: usize, hzone: u64) -> (*const AtomicU8, *const AtomicU8, usize) {
    let len = (bytes >> CARD_SHIFT) + 1;
    let mem: &'static [AtomicU8] = Box::leak((0..len).map(|_| AtomicU8::new(0)).collect());
    let p = mem.as_ptr();
    (p.wrapping_sub((hzone >> CARD_SHIFT) as usize), p, len)
}

fn clean_cards(l: &ZLane) {
    for i in 0..l.card_len {
        // SAFETY: `card_mem` holds `card_len` bytes.
        unsafe { (*l.card_mem.add(i)).store(0, Relaxed) };
    }
}

/// A single-threaded lane: its own holders, heap of five buffers, slot with B.4's pool of four.
fn lane(d: &ZDef, s: &ZStreams, rep: &ZStreams) -> ZLane {
    let objs = holders(N_OBJ, d.slots, 0xDA7A);
    let heap: &'static ZHeap = Box::leak(Box::new(ZHeap::new(1 + POOL_B4)));
    let slot: *mut ZSlot = Box::leak(Box::new(ZSlot::new(heap, 0, POOL_B4)));
    let (cards, card_mem, card_len) = cards(N_OBJ * OBJ_WORDS * 8, d.hzone);
    let st = if d.rep { rep } else { s };
    ZLane {
        objs,
        zb: (objs as u64).wrapping_sub(d.hzone),
        vbase: VBASE,
        vor: VBASE | d.vzone,
        idx: st.idx.as_ptr(),
        vals: st.vals.as_ptr(),
        mask: st.idx.len() - 1,
        cards,
        card_mem,
        card_len,
        heap,
        slot,
        flag: AtomicU8::new(0),
        rc: RegCtx { heap, slot, me: 0 },
    }
}

/// Before a lane runs on this thread: the thread-local names its heap and slot (B.4's
/// registration), the register context the same; the cards clean.
fn enter(l: &mut ZLane) {
    // SAFETY: the lane's slot belongs to its heap.
    unsafe { register(l.heap, l.slot) };
    l.rc.me = token();
    clean_cards(l);
}

// ---------------------------------------------------------------- part Z, single thread

/// The tight loop's lanes, round-robin (part A's protocol): `A` lines with shape `z-store`, then
/// one `ZC` line a lane with what its slot did (hand-ins, the stand-in's drains, its index, the
/// overflow flag) so that each state can be checked to have done what it names.
pub fn part_z(rounds: usize, warmup: usize, quick: bool) {
    let n = if quick { 1 << 18 } else { 1 << 20 };
    let s = zstreams(16, N_OBJ as u64, 0x5EED);
    let rep = zstreams_rep(16, 0x5EED);
    let mut lanes: Vec<(ZDef, ZLane)> = ZDEFS.iter().map(|d| (*d, lane(d, &s, &rep))).collect();
    let mut out: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); lanes.len()];
    let mut cores = clock::Cores::default();
    for round in 0..warmup + rounds {
        cores.note(clock::cpu_number());
        for (k, (d, l)) in lanes.iter_mut().enumerate() {
            enter(l);
            let t0 = Instant::now();
            // SAFETY: the lane's storage lives for the run; this thread is registered for it.
            let sum = unsafe { by_zform!(d.form, l, n) };
            let dt = t0.elapsed().as_nanos() as f64;
            black_box(sum);
            if round >= warmup {
                out[k].push(dt);
            }
        }
    }
    for (k, (d, l)) in lanes.iter().enumerate() {
        println!(
            "A\tz-store\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{n}\t0\t{n}\t0x0\t{}",
            d.id,
            d.form,
            median_of(&out[k], 50),
            median_of(&out[k], 25),
            median_of(&out[k], 75),
            out[k].len()
        );
        // SAFETY: the slot and heap live for the run; no lane runs now.
        let (sl, heap) = unsafe { (&*l.slot, &*l.heap) };
        println!(
            "ZC\t{}\thandins={}\tdrains={}\tidx={}\toverflow={}",
            d.id,
            sl.handins,
            sl.drains,
            sl.idx,
            heap.overflow.load(Relaxed)
        );
    }
    println!("CORES\tZ\tz-store\t{}", cores.text());
}

/// B.4's hand-in alone, in batches of `k` (the slot's pool holds `k`): the record's fullness test
/// led here, the full buffer onto the stack, an empty one from the pool. Between batches, untimed,
/// the stop's drain puts every buffer back into the pool. A `B` line, as part B's.
pub fn z_handin(k: usize, batches: usize) {
    let heap = ZHeap::new(1 + k);
    let mut s = ZSlot::new(&heap, 0, k);
    let mut xs: Vec<u32> = Vec::with_capacity(batches);
    let mut cores = clock::Cores::default();
    for b in 0..batches {
        let t0 = ticks();
        for _ in 0..k {
            s.idx = BUF_WORDS;
            // SAFETY: the slot is this thread's own, its heap outlives it.
            unsafe { z_hand_in(&mut s) };
        }
        let t1 = ticks();
        xs.push((t1 - t0) as u32);
        while let Some(i) = heap.full.pop() {
            s.pool[s.npool] = i;
            s.npool += 1;
        }
        s.nhanded = 0;
        if b & 0xfff == 0 {
            cores.note(clock::cpu_number());
        }
    }
    let extra = format!("handins={};drains={};cores={}", s.handins, s.drains, cores.text());
    report(&format!("z.handin.k{k}"), k, &mut xs, &extra);
}

// ---------------------------------------------------------------- the sharing shape

/// Holders a thread stores into in the sharing shape: four of 128 bytes, one card of 512 bytes,
/// next to the next thread's four, so that every thread's card byte lies in one or two lines of the
/// card table, and no two threads share a line of holders.
pub const HPT: usize = 4;

/// The lanes of the sharing shape, each on old holders and young values (every store records or
/// marks): the baseline, the record through the thread-local with B.4's one stack of full buffers
/// for the heap (`g-rec`) and, the same code, with a stack of the thread's own (`g-rec-own`: what
/// sharing the stack costs), the three card marks. (id, form, the thread's own stack.)
pub const SHARE: &[(&str, u8, bool)] = &[
    ("none", Z_NONE, false),
    ("g-rec", Z_G, false),
    ("g-rec-own", Z_G, true),
    ("cc-mark", Z_CC, false),
    ("ck-mark", Z_CK, false),
    ("cu", Z_CU, false),
];

struct Gate {
    go: AtomicU64,
    done: AtomicUsize,
    stop: AtomicBool,
}

#[repr(C, align(128))]
struct Res {
    ns: AtomicU64,
    core: AtomicUsize,
}

/// `k` threads store into neighbouring holders (D.3's shape), each its own `n` stores of each form
/// round-robin, started together by a spinning gate and timed each by itself; `S` lines: per form,
/// the median over rounds of the threads' median, maximum and minimum ns per store.
pub fn part_share(k: usize, rounds: usize, warmup: usize, n: usize, qos: Qos) {
    let objs = holders(k * HPT, 14, 0x5A4E);
    let heap: &'static ZHeap = Box::leak(Box::new(ZHeap::new(k * (1 + POOL_B4))));
    let (cards, card_mem, card_len) = cards(k * HPT * OBJ_WORDS * 8, OLD);
    let zb = (objs as u64).wrapping_sub(OLD);
    let gate = Arc::new(Gate { go: AtomicU64::new(0), done: AtomicUsize::new(0), stop: AtomicBool::new(false) });
    let res: Arc<Vec<Res>> = Arc::new((0..k).map(|_| Res { ns: AtomicU64::new(0), core: AtomicUsize::new(usize::MAX) }).collect());
    let mut handles = Vec::with_capacity(k);
    for t in 0..k {
        let (gate, res) = (gate.clone(), res.clone());
        // SAFETY: thread `t`'s holders are within the `k * HPT` allocated.
        let my = unsafe { objs.add(t * HPT) } as usize;
        let (heap_a, cards_a, mem_a, zb_t) = (heap as *const ZHeap as usize, cards as usize, card_mem as usize, zb);
        handles.push(std::thread::spawn(move || {
            clock::set_qos(qos);
            let heap = heap_a as *const ZHeap;
            // SAFETY: the heap lives for the run; buffers 5t to 5t + 4 are this thread's.
            let slot: *mut ZSlot = Box::leak(Box::new(ZSlot::new(unsafe { &*heap }, (t * (1 + POOL_B4)) as u32, POOL_B4)));
            // `g-rec-own`'s heap: the thread's own stack and five buffers.
            let own: *const ZHeap = Box::leak(Box::new(ZHeap::new(1 + POOL_B4)));
            // SAFETY: as above.
            let own_slot: *mut ZSlot = Box::leak(Box::new(ZSlot::new(unsafe { &*own }, 0, POOL_B4)));
            let s = zstreams_turn(16, HPT as u64, 0x5EED + t as u64);
            // The thread's holders' offsets are its address less `zb`, the same base for all.
            let lane = |heap: *const ZHeap, slot: *mut ZSlot| ZLane {
                objs: my as *const Obj,
                zb: zb_t,
                vbase: VBASE,
                vor: VBASE,
                idx: s.idx.as_ptr(),
                vals: s.vals.as_ptr(),
                mask: s.idx.len() - 1,
                cards: cards_a as *const AtomicU8,
                card_mem: mem_a as *const AtomicU8,
                card_len: 0,
                heap,
                slot,
                flag: AtomicU8::new(0),
                rc: RegCtx { heap, slot, me: 0 },
            };
            let (l, lo) = (lane(heap, slot), lane(own, own_slot));
            let mut seen = 0u64;
            loop {
                let g = loop {
                    let g = gate.go.load(Acquire);
                    if g != seen {
                        break g;
                    }
                    if gate.stop.load(Relaxed) {
                        // SAFETY: no lane runs any more.
                        let (a, b) = unsafe { (&*slot, &*own_slot) };
                        return (a.handins + b.handins, a.drains + b.drains);
                    }
                    std::hint::spin_loop();
                };
                seen = g;
                let (_, form, mine) = SHARE[(g & 0xff) as usize];
                let l = if mine { &lo } else { &l };
                // SAFETY: the lane's slot belongs to its heap (B.4's registration, untimed).
                unsafe { register(l.heap, l.slot) };
                let t0 = Instant::now();
                // SAFETY: as in `part_z`.
                let sum = unsafe { by_zform!(form, l, n) };
                let dt = t0.elapsed().as_nanos() as u64;
                black_box(sum);
                res[t].ns.store(dt, Relaxed);
                res[t].core.store(clock::cpu_number(), Relaxed);
                gate.done.fetch_add(1, Release);
            }
        }));
    }
    let mut med: Vec<Vec<f64>> = vec![Vec::new(); SHARE.len()];
    let mut max: Vec<Vec<f64>> = vec![Vec::new(); SHARE.len()];
    let mut min: Vec<Vec<f64>> = vec![Vec::new(); SHARE.len()];
    let mut cores = clock::Cores::default();
    let mut generation = 0u64;
    for round in 0..warmup + rounds {
        for f in 0..SHARE.len() {
            for i in 0..card_len {
                // SAFETY: `card_mem` holds `card_len` bytes; no thread runs now.
                unsafe { (*card_mem.add(i)).store(0, Relaxed) };
            }
            gate.done.store(0, Relaxed);
            generation += 1;
            gate.go.store(generation << 8 | f as u64, Release);
            // The main thread yields while the k threads run, so that at k = the machine's
            // processors less one the system keeps a processor.
            while gate.done.load(Acquire) != k {
                std::thread::yield_now();
            }
            if round >= warmup {
                let mut per: Vec<f64> = res.iter().map(|r| r.ns.load(Relaxed) as f64 / n as f64).collect();
                per.sort_by(f64::total_cmp);
                med[f].push(median_of(&per, 50));
                max[f].push(per[k - 1]);
                min[f].push(per[0]);
                res.iter().for_each(|r| cores.note(r.core.load(Relaxed)));
            }
        }
    }
    gate.stop.store(true, Relaxed);
    let mut counts = (0u64, 0u64);
    for h in handles {
        let (a, b) = h.join().unwrap();
        counts = (counts.0 + a, counts.1 + b);
    }
    for (f, (id, form, _)) in SHARE.iter().enumerate() {
        println!(
            "S\t{k}\t{id}\t{form}\t{:.4}\t{:.4}\t{:.4}\t{n}\t{}",
            median_of(&med[f], 50),
            median_of(&max[f], 50),
            median_of(&min[f], 50),
            med[f].len()
        );
    }
    println!(
        "SC\t{k}\thandins={}\tdrains={}\toverflow={}\tcores={}",
        counts.0,
        counts.1,
        heap.overflow.load(Relaxed),
        cores.text()
    );
}
