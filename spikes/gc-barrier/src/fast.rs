//! Part A of spike `gc-barrier`: the barriers' fast paths (ADR-031 K row 4; slice WS-P8.3), each as
//! compiled code would pay it, on a tight loop and on the two interpreter shapes of
//! `spikes/authority-barrier` (predictable and dispatch-bound).
//!
//! The forms (each a `const` generic, its states data, so that every state of one form is the same
//! machine code):
//!
//! | Form | Record | The test |
//! |---|---|---|
//! | `KIND` | ADR-030 J.3 K | one byte of a kind table per 512-byte granule, `L1` or the slow path |
//! | `HDRB` | ADR-030 J.3 H | bit 6 of the holder's H0, loaded for it (`H0BASE` is the baseline with that load) |
//! | `FLAG` | ADR-030A F.6 (a) | the worker's flag byte, out-of-line slow path |
//! | `FLAGOLD` | ADR-030A F.6 (b) | the flag, then the old value loaded and filtered inline |
//! | `COMPACT` | ADR-030A I.5, I.11 flag | the flag on every physical access, then the `cset` byte |
//! | `VALBIT` | ADR-030A I.11 value bit | the space bit and tag of the word (the loaded word, a store's target) |
//! | `AUTH` | ADR-002 as built | `mt-authority`'s dispatch order on a hit, for scale |
//! | `FENCE`, `CASAR`, `CASRLX` | ADR-030 N.1, ADR-030A O.3 | an uncontended fence and CAS, for scale |

use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, SeqCst};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, fence};
use std::time::Instant;

use crate::clock::{self, Qos};

// ---------------------------------------------------------------- the object model (ADR-001)

pub const HDR: usize = 2;
pub const OBJ_WORDS: usize = 16;
pub type Obj = [AtomicU64; OBJ_WORDS];
pub const N_OBJ: usize = 512;
pub const HEAP_BYTES: usize = N_OBJ * OBJ_WORDS * 8;

/// ADR-030's granule (J.3's kind table), ADR-030A's block and line (terms; I.3).
pub const GRANULE_SHIFT: u32 = 9;
pub const BLOCK_SHIFT: u32 = 18;
pub const LINE_SHIFT: u32 = 8;
pub const LINE_WORDS: usize = 32;

/// Bit tested by `VALBIT` (ADR-030A I.11): one bit, here the 2^20 of the holder's or word's address.
pub const SPACE_BIT: u64 = 1 << 20;
pub const V_MASK: u64 = SPACE_BIT | 7;

pub const TAG_IMM: u64 = 1; // tag 001: a small integer, no reference
pub const TAG_REF: u64 = 8; // tag 000, a non-zero word: a reference
pub const TAG_STALE: u64 = TAG_REF | SPACE_BIT; // a reference still naming the from-space
pub const VAL_CLEAR: u64 = !(7 | SPACE_BIT);

/// The per-worker flag byte (ADR-030A F.6, I.4): one word `SATB` and `RELOC` bits, read Relaxed.
pub const SATB: u8 = 1;
pub const RELOC: u8 = 2;

/// Kind values (ADR-030 I.2): `L1` passes the store test, everything else takes the slow path.
pub const K_L1: u8 = 1;
pub const K_GLOBAL: u8 = 0;

/// Line-state values for F.2 row 7's filter (ADR-030A).
pub const LINE_NEW: u8 = 1;
pub const LINE_OCCUPIED: u8 = 0;

/// ADR-030A F.5: the barrier's buffer.
pub const BUF_WORDS: usize = 1024;

/// A side table's entry states (ADR-030A I.3).
pub const NOT_COPIED: u8 = 0;
pub const CLAIMED: u8 = 1;
pub const COPIED: u8 = 2;

#[inline(always)]
pub fn is_ref(w: u64) -> bool {
    w != 0 && w & 7 == 0
}

// ---------------------------------------------------------------- the forms

pub const NONE: u8 = 0;
pub const H0BASE: u8 = 1;
pub const KIND: u8 = 2;
pub const HDRB: u8 = 3;
pub const FLAG: u8 = 4;
pub const FLAGOLD: u8 = 5;
pub const COMPACT: u8 = 6;
pub const VALBIT: u8 = 7;
pub const AUTH: u8 = 8;
pub const FENCE: u8 = 9;
pub const CASAR: u8 = 10;
pub const CASRLX: u8 = 11;

// ---------------------------------------------------------------- ADR-030A F.5's buffer pool

/// A lock-free index stack (`tag << 32 | idx + 1`), one word of head, indices into `Coord`'s pool.
pub struct Stack {
    head: AtomicU64,
    next: Box<[AtomicU32]>,
}

impl Stack {
    pub fn new(cap: usize) -> Self {
        Stack { head: AtomicU64::new(0), next: (0..cap).map(|_| AtomicU32::new(0)).collect() }
    }
    pub fn push(&self, i: u32) {
        let mut h = self.head.load(Acquire);
        loop {
            self.next[i as usize].store(h as u32, Relaxed);
            let n = ((h >> 32) + 1) << 32 | u64::from(i + 1);
            match self.head.compare_exchange_weak(h, n, AcqRel, Acquire) {
                Ok(_) => return,
                Err(c) => h = c,
            }
        }
    }
    pub fn pop(&self) -> Option<u32> {
        let mut h = self.head.load(Acquire);
        loop {
            let top = h as u32;
            if top == 0 {
                return None;
            }
            let i = top - 1;
            let nx = self.next[i as usize].load(Relaxed);
            let n = ((h >> 32) + 1) << 32 | u64::from(nx);
            match self.head.compare_exchange_weak(h, n, AcqRel, Acquire) {
                Ok(_) => return Some(i),
                Err(c) => h = c,
            }
        }
    }
}

/// The coordinator's side of the barrier buffers: a fixed pool, a stack of full ones and a stack
/// of empty ones (ADR-030A F.5). The marker drains `full`; a mutator takes from `free`.
pub struct Coord {
    pool: Box<[[u64; BUF_WORDS]]>,
    pub full: Stack,
    pub free: Stack,
    pub dry: AtomicU64,
}

impl Coord {
    pub fn new(buffers: usize) -> Arc<Self> {
        let c = Coord {
            pool: vec![[0u64; BUF_WORDS]; buffers].into_boxed_slice(),
            full: Stack::new(buffers),
            free: Stack::new(buffers),
            dry: AtomicU64::new(0),
        };
        for i in 1..buffers as u32 {
            c.free.push(i);
        }
        Arc::new(c)
    }
    pub fn buf(&self, i: u32) -> *mut u64 {
        self.pool[i as usize].as_ptr() as *mut u64
    }
}

// ---------------------------------------------------------------- the worker

/// What a worker carries for the barriers (ADR-030A F.5, D.3). `flag` is read `Relaxed` so that
/// neither the compiler nor the machine can skip it; `idx` and `buf` are worker-private.
#[repr(C, align(128))]
pub struct Worker {
    pub flag: AtomicU8,
    pub cycle: AtomicU8,
    pub idx: usize,
    pub buf: *mut u64,
    pub cur: u32,
    pub coord: Arc<Coord>,
    /// The marker drains `full` on another thread; if false this thread drains its own (part A).
    pub has_marker: bool,
    /// Hand-ins so far, so that a batch can tell whether it held one (B.1).
    pub handins: u64,
    pub rd: [u32; 16],
    pub wr: [u32; 16],
    pub aux: AtomicU64,
}

impl Worker {
    pub fn new(coord: Arc<Coord>, has_marker: bool) -> Self {
        let buf = coord.buf(0);
        let mut rd = [u32::MAX; 16];
        let mut wr = [u32::MAX; 16];
        rd[(HOME_TAG & 15) as usize] = HOME_TAG;
        wr[(HOME_TAG & 15) as usize] = HOME_TAG;
        Worker {
            flag: AtomicU8::new(0),
            cycle: AtomicU8::new(0),
            idx: 0,
            buf,
            cur: 0,
            coord,
            has_marker,
            handins: 0,
            rd,
            wr,
            aux: AtomicU64::new(0),
        }
    }
}

/// F.5: a full buffer goes to the coordinator's stack and an empty one is taken; never allocates,
/// never waits. The empty one is taken first, so a buffer is on `full` only once: should the pool
/// be empty (`dry`), F.5's fallback marks directly; the spike counts the event and keeps its
/// current buffer (no bitmap here). Part A has no marker thread and drains its own `full`.
#[cold]
#[inline(never)]
pub fn hand_in(w: &mut Worker) {
    let got = match w.coord.free.pop() {
        Some(i) => Some(i),
        None if !w.has_marker => {
            while let Some(i) = w.coord.full.pop() {
                w.coord.free.push(i);
            }
            w.coord.free.pop()
        }
        None => None,
    };
    match got {
        Some(i) => {
            w.coord.full.push(w.cur);
            w.handins += 1;
            w.cur = i;
            w.buf = w.coord.buf(i);
        }
        None => {
            w.coord.dry.fetch_add(1, Relaxed);
        }
    }
    w.idx = 0;
}

/// Appends one word to the worker's buffer (F.5). The fullness test is part of the record.
#[inline(always)]
pub fn record1(w: &mut Worker, x: u64) {
    // SAFETY: `idx < BUF_WORDS` always: `hand_in` resets it at the limit.
    unsafe { *w.buf.add(w.idx) = x };
    w.idx += 1;
    if w.idx == BUF_WORDS {
        hand_in(w);
    }
}

// ---------------------------------------------------------------- ADR-030A I.3's side table

/// One block's forwarding: a `line_first` index, then in address order per line the entries'
/// from-offset, destination and state (about 9 bytes each, I.3).
pub struct SideTable {
    pub line_first: Box<[u32]>,
    pub from: Box<[u32]>,
    pub dest: Box<[u32]>,
    pub state: Box<[AtomicU8]>,
}

impl SideTable {
    /// `lines` lines of `per_line` objects (1 to 16), each of `LINE_WORDS / per_line` words.
    /// Destination word offset: `dest_of(entry)`. Every entry `COPIED`.
    pub fn new(lines: usize, per_line: usize, dest_of: impl Fn(usize) -> u32) -> Self {
        let words = (LINE_WORDS / per_line) as u32;
        let (mut line_first, mut from, mut dest) = (Vec::with_capacity(lines + 1), Vec::new(), Vec::new());
        for l in 0..lines {
            line_first.push(from.len() as u32);
            for o in 0..per_line {
                from.push(l as u32 * LINE_WORDS as u32 + o as u32 * words);
                dest.push(dest_of(from.len() - 1));
            }
        }
        line_first.push(from.len() as u32);
        let n = from.len();
        SideTable {
            line_first: line_first.into_boxed_slice(),
            from: from.into_boxed_slice(),
            dest: dest.into_boxed_slice(),
            state: (0..n).map(|_| AtomicU8::new(COPIED)).collect(),
        }
    }

    /// I.3's lookup: the word offset's line, then a scan of that line's entries; `None` when no
    /// entry answers or its state is not `Copied` (a read then uses the from-body).
    #[inline(always)]
    pub fn lookup(&self, off: u32) -> Option<u32> {
        let l = (off as usize) >> (LINE_SHIFT - 3);
        // SAFETY: `off` is within the table's lines (the caller's bound).
        unsafe {
            let (mut i, end) = (*self.line_first.get_unchecked(l), *self.line_first.get_unchecked(l + 1));
            while i < end {
                if *self.from.get_unchecked(i as usize) == off {
                    return if self.state.get_unchecked(i as usize).load(Acquire) == COPIED {
                        Some(*self.dest.get_unchecked(i as usize))
                    } else {
                        None
                    };
                }
                i += 1;
            }
        }
        None
    }
}

// ---------------------------------------------------------------- a lane: one state of one form

pub const HOME_TAG: u32 = 5;
const SHARED_TAG: u32 = 2;
const TAG_VALUE: u32 = 1;
const TAG_RUNTIME: u32 = 0;

pub struct Lane {
    pub objs: *const Obj,
    pub base: usize,
    pub to: *const AtomicU64,
    pub kinds: Box<[AtomicU8]>,
    pub lines: Box<[AtomicU8]>,
    pub cset: Box<[AtomicU8]>,
    pub table: SideTable,
    pub tag_or: u64,
}

// SAFETY: the fields are read-only pointers into storage kept alive for the whole run.
unsafe impl Sync for Lane {}
unsafe impl Send for Lane {}

/// A pure 64-bit generator, the same data for every lane (splitmix64).
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next() >> 32) * n) >> 32
    }
}

#[derive(Clone, Copy)]
pub struct Def {
    pub id: &'static str,
    pub form: u8,
    pub tag: u64,
    pub flag: u8,
    pub cycle: bool,
    pub kind: u8,
    pub h0bit: bool,
    pub cset: u8,
    pub line: u8,
    pub high: bool,
}

const D: Def = Def {
    id: "",
    form: NONE,
    tag: TAG_REF,
    flag: 0,
    cycle: false,
    kind: K_L1,
    h0bit: false,
    cset: 0,
    line: LINE_OCCUPIED,
    high: false,
};

/// Every state of every form. `id`s are the names the tables use.
pub const DEFS: &[Def] = &[
    Def { id: "none", form: NONE, ..D },
    Def { id: "h0-load", form: H0BASE, ..D },
    Def { id: "k-l1", form: KIND, kind: K_L1, ..D },
    Def { id: "k-global", form: KIND, kind: K_GLOBAL, ..D },
    Def { id: "k-cycle", form: KIND, kind: K_GLOBAL, cycle: true, ..D },
    Def { id: "h-clear", form: HDRB, ..D },
    Def { id: "h-set", form: HDRB, h0bit: true, ..D },
    Def { id: "h-cycle", form: HDRB, h0bit: true, cycle: true, ..D },
    Def { id: "f-off", form: FLAG, ..D },
    Def { id: "f-imm", form: FLAG, flag: SATB, tag: TAG_IMM, ..D },
    Def { id: "f-new", form: FLAG, flag: SATB, line: LINE_NEW, ..D },
    Def { id: "f-rec", form: FLAG, flag: SATB, ..D },
    Def { id: "fi-off", form: FLAGOLD, ..D },
    Def { id: "fi-imm", form: FLAGOLD, flag: SATB, tag: TAG_IMM, ..D },
    Def { id: "fi-new", form: FLAGOLD, flag: SATB, line: LINE_NEW, ..D },
    Def { id: "fi-rec", form: FLAGOLD, flag: SATB, ..D },
    Def { id: "c-off", form: COMPACT, ..D },
    Def { id: "c-on", form: COMPACT, flag: RELOC, ..D },
    Def { id: "c-hit", form: COMPACT, flag: RELOC, cset: 1, ..D },
    Def { id: "v-no", form: VALBIT, ..D },
    Def { id: "v-hit", form: VALBIT, tag: TAG_STALE, high: true, ..D },
    Def { id: "auth", form: AUTH, ..D },
    Def { id: "fence", form: FENCE, ..D },
    Def { id: "cas-ar", form: CASAR, ..D },
    Def { id: "cas-rlx", form: CASRLX, ..D },
];

impl Lane {
    #[allow(clippy::needless_range_loop)] // `s` indexes two bodies at once
    pub fn new(d: &Def) -> Self {
        // A region of 2 MiB aligned on 2 MiB: its low half has bit 20 clear, its high half set,
        // so `VALBIT` tests a real address with no extra arithmetic.
        let layout = std::alloc::Layout::from_size_align(2 << 20, 2 << 20).unwrap();
        // SAFETY: the layout has non-zero size; the region is never freed (a spike).
        let region = unsafe { std::alloc::alloc_zeroed(layout) } as usize;
        assert!(region != 0, "allocation failed");
        let base = if d.high { region + (1 << 20) } else { region };
        let objs = base as *const Obj;
        let to_layout = std::alloc::Layout::from_size_align(HEAP_BYTES, 128).unwrap();
        // SAFETY: as above.
        let to = unsafe { std::alloc::alloc_zeroed(to_layout) } as *const AtomicU64;
        assert!(!to.is_null(), "allocation failed");
        let mut data = Rng(0xDA7A);
        for i in 0..N_OBJ {
            // SAFETY: `i < N_OBJ` keeps both objects within their allocations.
            unsafe {
                let o = &*objs.add(i);
                let tw = to.add(i * OBJ_WORDS);
                let h0 = ((i as u64 & 0xffff) << 16) | 0x100 | if d.h0bit { 1 << 6 } else { 0 };
                let h1 = ((HOME_TAG as u64) << 32) | (data.next() & 0xffff_ffff);
                o[0].store(h0, Relaxed);
                o[1].store(h1, Relaxed);
                (*tw).store(h0, Relaxed);
                (*tw.add(1)).store(h1, Relaxed);
                for s in HDR..OBJ_WORDS {
                    let v = (data.next() >> 3 & VAL_CLEAR) | d.tag;
                    o[s].store(v, Relaxed);
                    (*tw.add(s)).store(v, Relaxed);
                }
            }
        }
        let kinds: Box<[AtomicU8]> = (0..(HEAP_BYTES >> GRANULE_SHIFT) + 2).map(|_| AtomicU8::new(d.kind)).collect();
        let lines: Box<[AtomicU8]> = (0..(HEAP_BYTES >> LINE_SHIFT) + 2).map(|_| AtomicU8::new(d.line)).collect();
        let cset: Box<[AtomicU8]> = (0..2).map(|_| AtomicU8::new(d.cset)).collect();
        // The side table for this 64 KiB: two 16-word objects per 32-word line; destinations
        // mirror the from-offsets (the to-bodies are a copy).
        let table = SideTable::new(HEAP_BYTES >> LINE_SHIFT, 2, |e| (e * OBJ_WORDS) as u32);
        Lane { objs, base, to, kinds, lines, cset, table, tag_or: d.tag }
    }
}

// ---------------------------------------------------------------- slow paths, all out of line

/// ADR-030 J.3's slow path for K and H: a cycle's shading (old and new value, two words in the
/// worker's buffer), else nothing; then the store. The value's kind and escaped-bit work of J.3
/// is not modelled (no real object graph here).
///
/// # Safety
/// `slot` is a live slot of the lane's heap.
#[cold]
#[inline(never)]
pub unsafe fn k_slow(w: &mut Worker, slot: *const AtomicU64, x: u64) {
    unsafe {
        if w.cycle.load(Relaxed) != 0 {
            let old = (*slot).load(Relaxed);
            record1(w, old);
            record1(w, x);
        }
        (*slot).store(x, Relaxed);
    }
}

/// ADR-030A F.2: the deletion record, slow path of the flag test: the old word, the immediate's
/// early exit (row 5), the `New` line filter (row 7), the record (F.5), then the store.
///
/// # Safety
/// `h` and `slot` are within the lane's heap.
#[cold]
#[inline(never)]
pub unsafe fn f_slow(lane: &Lane, w: &mut Worker, h: *const Obj, slot: *const AtomicU64, x: u64) {
    unsafe {
        let old = (*slot).load(Relaxed);
        if is_ref(old) && lane.lines.get_unchecked((h as usize - lane.base) >> LINE_SHIFT).load(Relaxed) != LINE_NEW {
            record1(w, old);
        }
        (*slot).store(x, Relaxed);
    }
}

/// F.6 (b)'s out-of-line part: the old value already loaded and filtered inline is a reference;
/// the line filter and the record.
///
/// # Safety
/// `h` is within the lane's heap.
#[cold]
#[inline(never)]
pub unsafe fn fi_record(lane: &Lane, w: &mut Worker, h: *const Obj, old: u64) {
    unsafe {
        if lane.lines.get_unchecked((h as usize - lane.base) >> LINE_SHIFT).load(Relaxed) != LINE_NEW {
            record1(w, old);
        }
    }
}

/// I.5's translation: from the holder to its to-body; every entry here is `Copied`.
#[inline(always)]
fn translate(lane: &Lane, h: *const Obj) -> usize {
    let off = ((h as usize - lane.base) / 8) as u32;
    lane.table.lookup(off).unwrap_or(off) as usize
}

/// # Safety
/// `h` is within the lane's heap, `field < 8`.
#[cold]
#[inline(never)]
pub unsafe fn store_translated(lane: &Lane, h: *const Obj, field: usize, x: u64) {
    unsafe { (*lane.to.add(translate(lane, h) + HDR + field)).store(x, Relaxed) }
}

/// # Safety
/// `h` is within the lane's heap, `field < 8`.
#[cold]
#[inline(never)]
pub unsafe fn load_translated(lane: &Lane, h: *const Obj, field: usize) -> u64 {
    unsafe { (*lane.to.add(translate(lane, h) + HDR + field)).load(Relaxed) }
}

/// I.11's value-bit slow path: the loaded word names a from-object; the object index is the
/// word's payload here (a spike's stand-in for the address).
#[cold]
#[inline(never)]
pub fn canon_loaded(lane: &Lane, v: u64) -> u64 {
    let off = (((v >> 3) as usize & (N_OBJ - 1)) * OBJ_WORDS) as u32;
    (u64::from(lane.table.lookup(off).unwrap_or(off)) << 3) | TAG_REF
}

#[cold]
#[inline(never)]
fn auth_miss() {
    black_box(());
}

// ---------------------------------------------------------------- the operations

/// The ADR-002 dispatch as built (`mt_authority::barrier::dispatch`): reserved tags, region 0,
/// then the operation's tag set. Hit path only: this is the check the runtime pays per access.
#[inline(always)]
unsafe fn auth_check<const WRITE: bool>(w: &Worker, h: *const Obj) {
    let tag = (unsafe { (&*h)[1].load(Relaxed) } >> 32) as u32;
    let way = (tag & 15) as usize;
    let hit = if tag == TAG_VALUE {
        !WRITE
    } else if tag == TAG_RUNTIME || tag == SHARED_TAG {
        false
    } else {
        tag == if WRITE { w.wr[way] } else { w.rd[way] }
    };
    if !hit {
        auth_miss();
    }
}

/// One store under form `F`: the barrier, then the physical store.
///
/// # Safety
/// `h` is within the lane's heap, `field < 8`.
#[inline(always)]
pub unsafe fn store_op<const F: u8>(lane: &Lane, w: &mut Worker, h: *const Obj, field: usize, x: u64) {
    unsafe {
        let slot = (h as *const AtomicU64).add(HDR + field);
        match F {
            H0BASE => {
                (*h)[0].load(Relaxed);
            }
            KIND => {
                let g = (h as usize - lane.base) >> GRANULE_SHIFT;
                if lane.kinds.get_unchecked(g).load(Relaxed) != K_L1 {
                    k_slow(w, slot, x);
                    return;
                }
            }
            HDRB => {
                if (*h)[0].load(Relaxed) & (1 << 6) != 0 {
                    k_slow(w, slot, x);
                    return;
                }
            }
            FLAG => {
                if w.flag.load(Relaxed) & SATB != 0 {
                    f_slow(lane, w, h, slot, x);
                    return;
                }
            }
            FLAGOLD => {
                if w.flag.load(Relaxed) & SATB != 0 {
                    let old = (*slot).load(Relaxed);
                    if is_ref(old) {
                        fi_record(lane, w, h, old);
                    }
                }
            }
            COMPACT => {
                if w.flag.load(Relaxed) & RELOC != 0
                    && lane.cset.get_unchecked((h as usize - lane.base) >> BLOCK_SHIFT).load(Relaxed) != 0
                {
                    store_translated(lane, h, field, x);
                    return;
                }
            }
            VALBIT => {
                if (h as u64) & V_MASK == SPACE_BIT {
                    store_translated(lane, h, field, x);
                    return;
                }
            }
            AUTH => auth_check::<true>(w, h),
            FENCE => fence(SeqCst),
            CASAR => {
                let cur = w.aux.load(Relaxed);
                let _ = w.aux.compare_exchange(cur, cur.wrapping_add(1), AcqRel, Acquire);
            }
            CASRLX => {
                let cur = w.aux.load(Relaxed);
                let _ = w.aux.compare_exchange(cur, cur.wrapping_add(1), Relaxed, Relaxed);
            }
            _ => {}
        }
        (*slot).store(x, Relaxed);
    }
}

/// One load under form `F`: the access check where the form has one, then the physical load.
///
/// # Safety
/// `h` is within the lane's heap, `field < 8`.
#[inline(always)]
pub unsafe fn load_op<const F: u8>(lane: &Lane, w: &Worker, h: *const Obj, field: usize) -> u64 {
    unsafe {
        let slot = (h as *const AtomicU64).add(HDR + field);
        match F {
            COMPACT => {
                if w.flag.load(Relaxed) & RELOC != 0
                    && lane.cset.get_unchecked((h as usize - lane.base) >> BLOCK_SHIFT).load(Relaxed) != 0
                {
                    return load_translated(lane, h, field);
                }
                (*slot).load(Relaxed)
            }
            VALBIT => {
                let v = (*slot).load(Relaxed);
                if v & V_MASK == SPACE_BIT { canon_loaded(lane, v) } else { v }
            }
            AUTH => {
                auth_check::<false>(w, h);
                (*slot).load(Relaxed)
            }
            _ => (*slot).load(Relaxed),
        }
    }
}

// ---------------------------------------------------------------- the tight loops

pub struct Streams {
    pub idx: Vec<u32>,
    pub vals: Vec<u64>,
    pub mask: usize,
}

/// A 64 KiB stream of holders (object index, field) and values: the same for every lane.
pub fn streams(bits: u32) -> Streams {
    let n = 1usize << bits;
    let mut r = Rng(0x5EED);
    let mut idx = Vec::with_capacity(n);
    let mut vals = Vec::with_capacity(n);
    for _ in 0..n {
        idx.push(r.below(N_OBJ as u64) as u32 | (r.below(8) as u32) << 16);
        vals.push(r.next() >> 3 & VAL_CLEAR);
    }
    Streams { idx, vals, mask: n - 1 }
}

/// A store loop: load the holder and the value from the streams, then the operation (ADR-031 K
/// row 4's "tight loop"). No `black_box` inside the loop; the slot words are atomics, which the
/// compiler keeps.
///
/// # Safety
/// The lane's objects outlive the call; the stream indices are in range by construction.
#[inline(never)]
pub unsafe fn tight_store<const F: u8>(lane: &Lane, w: &mut Worker, s: &Streams, n: usize) -> u64 {
    let (idx, vals, mask, objs, tag) = (s.idx.as_ptr(), s.vals.as_ptr(), s.mask, lane.objs, lane.tag_or);
    // The loop state is kept small (no running sum, a count down): every form then has its
    // holder and worker in registers, as compiled code would (the spike's `RESULTS.md`, Method).
    let mut i = n;
    while i != 0 {
        let j = i & mask;
        // SAFETY: `j <= mask`, both streams have `mask + 1` entries; `e & 0x1ff < N_OBJ`.
        unsafe {
            let e = *idx.add(j);
            let h = objs.add((e & 0x1ff) as usize);
            let field = ((e >> 16) & 7) as usize;
            store_op::<F>(lane, w, h, field, *vals.add(j) | tag);
        }
        i -= 1;
    }
    black_box(0)
}

/// A load loop: the holder from the stream, the load, the result into a sum.
///
/// # Safety
/// As [`tight_store`].
#[inline(never)]
pub unsafe fn tight_load<const F: u8>(lane: &Lane, w: &Worker, s: &Streams, n: usize) -> u64 {
    let (idx, mask, objs) = (s.idx.as_ptr(), s.mask, lane.objs);
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < n {
        let j = i & mask;
        // SAFETY: as in [`tight_store`].
        unsafe {
            let e = *idx.add(j);
            let h = objs.add((e & 0x1ff) as usize);
            let field = ((e >> 16) & 7) as usize;
            acc = acc.wrapping_add(load_op::<F>(lane, w, h, field));
        }
        i += 1;
    }
    black_box(acc)
}

// ---------------------------------------------------------------- the interpreter shape

const OP_PUSH: u32 = 0;
const OP_STORE: u32 = 1;
const OP_CONST: u32 = 2;
const OP_ADD: u32 = 3;
const OP_SUB: u32 = 4;
const OP_MUL: u32 = 5;
const OP_AND: u32 = 6;
const OP_OR: u32 = 7;
const OP_XOR: u32 = 8;
const OP_POP: u32 = 9;
const OP_DUP: u32 = 10;
const OP_SWAP: u32 = 11;
const OP_NEG: u32 = 12;
const OP_JUMP: u32 = 13;
const OP_RECV: u32 = 14;

#[cold]
#[inline(never)]
fn trap(faults: &mut u64, word: u32) {
    *faults += 1;
    black_box(word);
}

/// `spikes/authority-barrier`'s interpreter, carrying this spike's operations: its 16-way jump
/// table, operand stack and receiver register; `OP_PUSH` and `OP_STORE` are the barriered ones.
/// The only change to its handlers: a stored word keeps the lane's tag bits and space bit (the
/// lanes' old and new values are all of one kind) (ADR-030A F.2, I.11).
///
/// # Safety
/// As [`tight_store`]; `code` is a program from [`generate`].
#[inline(never)]
pub unsafe fn interp<const F: u8>(code: &[u32], lane: &Lane, w: &mut Worker) -> u64 {
    let mut stack = [0u64; 64];
    let (mut sp, mut pc, mut acc, mut faults) = (0usize, 0usize, 0u64, 0u64);
    let objs = lane.objs;
    let mut obj: *const Obj = objs;
    let tag = lane.tag_or;
    macro_rules! binop {
        ($f:expr) => {{
            sp = sp.wrapping_sub(1);
            let (b, i) = (stack[sp & 63], sp.wrapping_sub(1) & 63);
            stack[i] = ($f)(stack[i], b);
        }};
    }
    while pc < code.len() {
        let c = code[pc];
        let field = ((c >> 8) & 7) as usize;
        match c & 15 {
            OP_PUSH => {
                // SAFETY: `obj` is a heap object, `field < 8`.
                stack[sp & 63] = unsafe { load_op::<F>(lane, w, obj, field) };
                sp += 1;
            }
            OP_STORE => {
                sp = sp.wrapping_sub(1);
                let x = (stack[sp & 63] & VAL_CLEAR) | tag;
                // SAFETY: as above.
                unsafe { store_op::<F>(lane, w, obj, field, x) };
                acc = acc.wrapping_add(x);
            }
            OP_CONST => {
                stack[sp & 63] = field as u64;
                sp += 1;
            }
            OP_ADD => binop!(u64::wrapping_add),
            OP_SUB => binop!(u64::wrapping_sub),
            OP_MUL => binop!(u64::wrapping_mul),
            OP_AND => binop!(|a, b| a & b),
            OP_OR => binop!(|a, b| a | b),
            OP_XOR => binop!(|a, b| a ^ b),
            OP_POP => {
                sp = sp.wrapping_sub(1);
                acc ^= stack[sp & 63];
            }
            OP_DUP => {
                stack[sp & 63] = stack[sp.wrapping_sub(1) & 63];
                sp += 1;
            }
            OP_SWAP => stack.swap(sp.wrapping_sub(1) & 63, sp.wrapping_sub(2) & 63),
            OP_NEG => stack[sp.wrapping_sub(1) & 63] = stack[sp.wrapping_sub(1) & 63].wrapping_neg(),
            OP_JUMP => pc += field,
            OP_RECV => obj = unsafe { objs.add((c >> 16) as usize & (N_OBJ - 1)) },
            _ => trap(&mut faults, c),
        }
        pc += 1;
    }
    for x in stack {
        acc = acc.wrapping_add(x);
    }
    black_box(acc ^ faults)
}

pub struct Program {
    pub code: Vec<u32>,
    pub executed: u64,
    pub reads: u64,
    pub writes: u64,
}

/// (opcode, share in per cent, operands needed, stack delta): the authority spike's mix.
const MIX: [(u32, u64, i64, i64); 15] = [
    (OP_PUSH, 36, 0, 1),
    (OP_STORE, 16, 1, -1),
    (OP_CONST, 5, 0, 1),
    (OP_ADD, 8, 2, -1),
    (OP_SUB, 4, 2, -1),
    (OP_MUL, 2, 2, -1),
    (OP_AND, 2, 2, -1),
    (OP_OR, 2, 2, -1),
    (OP_XOR, 2, 2, -1),
    (OP_POP, 7, 1, -1),
    (OP_DUP, 2, 1, 1),
    (OP_SWAP, 2, 2, 0),
    (OP_NEG, 2, 1, 0),
    (OP_JUMP, 3, 0, 0),
    (OP_RECV, 7, 0, 0),
];

/// The authority spike's generator: `words` bytecodes, or a `p`-word block tiled (`period`).
pub fn generate(words: usize, seed: u64, period: Option<usize>) -> Program {
    let mut rng = Rng(seed);
    let mut p = Program { code: Vec::with_capacity(words + 4), executed: 0, reads: 0, writes: 0 };
    let mut depth = 0i64;
    while p.code.len() < period.unwrap_or(words) {
        let mut r = rng.below(100);
        let mut e = *MIX
            .iter()
            .find(|m| {
                if r < m.1 {
                    true
                } else {
                    r -= m.1;
                    false
                }
            })
            .unwrap_or(&MIX[14]);
        if depth < e.2 {
            e = MIX[0];
        } else if depth >= 48 && e.3 > 0 {
            e = MIX[1];
        }
        depth += e.3;
        p.reads += u64::from(e.0 == OP_PUSH);
        p.writes += u64::from(e.0 == OP_STORE);
        let field = rng.below(8) as u32;
        let word = match e.0 {
            OP_RECV => OP_RECV | ((rng.below(N_OBJ as u64) as u32) << 16),
            OP_JUMP => OP_JUMP | ((field & 3) << 8),
            o => o | (field << 8),
        };
        p.code.push(word);
        p.executed += 1;
        if e.0 == OP_JUMP {
            for _ in 0..(field & 3) {
                p.code.push((rng.next() as u32) | 15);
            }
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

// ---------------------------------------------------------------- the harness of part A

pub fn median_of(xs: &[f64], p: usize) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    s[(s.len() - 1) * p / 100]
}

macro_rules! by_form {
    ($call:ident, $form:expr, $($args:expr),* $(,)?) => {
        match $form {
            NONE => $call::<NONE>($($args),*),
            H0BASE => $call::<H0BASE>($($args),*),
            KIND => $call::<KIND>($($args),*),
            HDRB => $call::<HDRB>($($args),*),
            FLAG => $call::<FLAG>($($args),*),
            FLAGOLD => $call::<FLAGOLD>($($args),*),
            COMPACT => $call::<COMPACT>($($args),*),
            VALBIT => $call::<VALBIT>($($args),*),
            AUTH => $call::<AUTH>($($args),*),
            FENCE => $call::<FENCE>($($args),*),
            CASAR => $call::<CASAR>($($args),*),
            _ => $call::<CASRLX>($($args),*),
        }
    };
}

/// One run of a lane on a shape: its checksum.
///
/// # Safety
/// The lane and the worker were made for each other (`set_up`); the loops index within them.
unsafe fn run_shape(shape: &Shape, lane: &Lane, w: &mut Worker, form: u8) -> u64 {
    match shape {
        Shape::TightStore(s, n) => unsafe { by_form!(tight_store, form, lane, w, s, *n) },
        Shape::TightLoad(s, n) => unsafe { by_form!(tight_load, form, lane, w, s, *n) },
        Shape::Interp(p, _) => unsafe { by_form!(interp, form, &p.code, lane, w) },
    }
}

pub enum Shape {
    TightStore(Streams, usize),
    TightLoad(Streams, usize),
    Interp(Program, &'static str),
}

impl Shape {
    fn name(&self) -> &'static str {
        match self {
            Shape::TightStore(..) => "tight-store",
            Shape::TightLoad(..) => "tight-load",
            Shape::Interp(_, n) => n,
        }
    }
    fn counts(&self) -> (u64, u64, u64) {
        match self {
            Shape::TightStore(_, n) => (*n as u64, 0, *n as u64),
            Shape::TightLoad(_, n) => (*n as u64, *n as u64, 0),
            Shape::Interp(p, _) => (p.executed, p.reads, p.writes),
        }
    }
}

fn set_up(d: &Def) -> (Lane, Worker) {
    let lane = Lane::new(d);
    let w = Worker::new(Coord::new(8), false);
    w.flag.store(d.flag, Relaxed);
    w.cycle.store(u8::from(d.cycle), Relaxed);
    (lane, w)
}

/// Round-robin over the lanes of a shape (the authority spike's protocol): a warm-up, then timed
/// rounds, each lane run once per round.
fn bench_shape(shape: &Shape, lanes: &mut [(usize, Lane, Worker)], rounds: usize, warmup: usize, cores: &mut clock::Cores) {
    let mut out: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); lanes.len()];
    let mut sums: Vec<u64> = vec![0; lanes.len()];
    for round in 0..warmup + rounds {
        cores.note(clock::cpu_number());
        for (k, (d, lane, w)) in lanes.iter_mut().enumerate() {
            let t0 = Instant::now();
            // SAFETY: the lane's own worker; single-threaded here.
            let s = unsafe { run_shape(shape, lane, w, DEFS[*d].form) };
            let dt = t0.elapsed().as_nanos() as f64;
            if round >= warmup {
                out[k].push(dt);
            }
            sums[k] = s;
        }
    }
    let (ops, reads, writes) = shape.counts();
    for (k, (d, _, _)) in lanes.iter().enumerate() {
        let def = &DEFS[*d];
        println!(
            "A\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{:#x}\t{}",
            shape.name(),
            def.id,
            def.form,
            median_of(&out[k], 50),
            median_of(&out[k], 25),
            median_of(&out[k], 75),
            ops,
            reads,
            writes,
            sums[k],
            out[k].len()
        );
    }
}

const STORE_ONLY: &[&str] = &[
    "none", "h0-load", "k-l1", "k-global", "k-cycle", "h-clear", "h-set", "h-cycle", "f-off", "f-imm", "f-new", "f-rec",
    "fi-off", "fi-imm", "fi-new", "fi-rec", "c-off", "c-on", "c-hit", "v-no", "v-hit", "auth", "fence", "cas-ar", "cas-rlx",
];
const LOAD_SIDE: &[&str] = &["none", "c-off", "c-on", "c-hit", "v-no", "v-hit", "auth"];

/// Part A: every lane on every shape, round-robin within a shape.
pub fn part_a(rounds: usize, warmup: usize, quick: bool, _qos: Qos) {
    let bits = 20; // 1 Mi iterations per lane-run in the tight loops
    let n = if quick { 1 << 18 } else { 1 << bits };
    let mut store_lanes: Vec<(usize, Lane, Worker)> = lane_set(STORE_ONLY);
    let mut load_lanes: Vec<(usize, Lane, Worker)> = lane_set(LOAD_SIDE);
    let mut interp_lanes: Vec<(usize, Lane, Worker)> = lane_set(STORE_ONLY);
    let mut cores = clock::Cores::default();
    let s = streams(16);
    bench_shape(&Shape::TightStore(s, n), &mut store_lanes, rounds, warmup, &mut cores);
    println!("CORES\tA\ttight-store\t{}", cores.text());
    let mut cores = clock::Cores::default();
    let s = streams(16);
    bench_shape(&Shape::TightLoad(s, n), &mut load_lanes, rounds, warmup, &mut cores);
    println!("CORES\tA\ttight-load\t{}", cores.text());
    let words = if quick { 1 << 18 } else { 1 << 20 };
    for (name, period) in [("interp-tiled", Some(256)), ("interp-random", None)] {
        let p = generate(words, 0x5EED_0200, period);
        let shape = Shape::Interp(p, name);
        let mut cores = clock::Cores::default();
        bench_shape(&shape, &mut interp_lanes, rounds, warmup, &mut cores);
        println!("CORES\tA\t{name}\t{}", cores.text());
    }
}

fn lane_set(ids: &[&str]) -> Vec<(usize, Lane, Worker)> {
    ids.iter()
        .map(|id| {
            let d = DEFS.iter().position(|x| x.id == *id).unwrap();
            let (l, w) = set_up(&DEFS[d]);
            (d, l, w)
        })
        .collect()
}

/// The lane for part B's record path: `f-rec` state, its worker set for `marker` drain.
pub fn record_lane(d: &str, buffers: usize, has_marker: bool) -> (Lane, Worker) {
    let def = DEFS.iter().find(|x| x.id == d).unwrap();
    let lane = Lane::new(def);
    let w = Worker::new(Coord::new(buffers), has_marker);
    w.flag.store(def.flag, Relaxed);
    w.cycle.store(u8::from(def.cycle), Relaxed);
    (lane, w)
}

/// A marker that drains full buffers and returns empty ones (ADR-030A F.5).
pub fn marker_thread(coord: Arc<Coord>, stop: Arc<std::sync::atomic::AtomicBool>, qos: Qos) -> std::thread::JoinHandle<u64> {
    std::thread::spawn(move || {
        clock::set_qos(qos);
        let mut sum = 0u64;
        let mut drained = 0u64;
        loop {
            if let Some(i) = coord.full.pop() {
                let p = coord.buf(i);
                for j in 0..BUF_WORDS {
                    // SAFETY: `i` came from `full`: this thread owns it until it is pushed back.
                    sum = sum.wrapping_add(unsafe { *p.add(j) });
                }
                coord.free.push(i);
                drained += 1;
            } else if stop.load(Relaxed) {
                break;
            }
        }
        black_box(sum);
        drained
    })
}
