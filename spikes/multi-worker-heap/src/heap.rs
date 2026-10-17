//! Spike 1 — one heap shared by N OS threads.
//!
//! Memory is `AtomicU64` words: relaxed loads and stores compile to plain `ldr`/`str` on arm64,
//! so the model stays data-race free in safe Rust at no cost, and the handshake's acquire/release
//! edges (worker `state` store → collector `state` load; collector `released` store → worker
//! `released` load) are what make the collector's view of every worker's writes complete and
//! vice versa — exactly the two fences the real heap must have.
//!
//! Protocol (one round): the worker whose allocation failed wins `leader` by CAS (losers park like
//! everyone else), bumps `epoch`, sets every other worker's `attention` bit and waits until every
//! slot is `PARKED` (the worker published its roots in its mailbox and parks) or `HELD` (the slot
//! was `IDLE`, i.e. in a managed wait with its roots already in the mailbox; the collector takes it
//! so it cannot wake mid-round). It copies, rewrites every mailbox, clears the attention bits,
//! stores `released = epoch`, waits until nobody is `PARKED`, and drops leadership.
use crate::*;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

/// Words per TLAB (64 KB; `mt-heap`'s `CHUNK_WORDS` is 2^16 = 512 KB).
pub const TLAB_WORDS: usize = 1 << 13;
const NO_LEADER: u32 = u32::MAX;
/// Bit 0 of the attention word: a safepoint is requested. Other bits would carry cancellation
/// and quiescence requests; the loop only tests for non-zero.
pub const ATTN_SAFEPOINT: u32 = 1;
const RUNNING: u32 = 0;
const PARKED: u32 = 1;
const IDLE: u32 = 2;
const HELD: u32 = 3;

/// How a parked worker waits for the release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitMode { Spin, Yield, Park }
/// Allocation strategy under test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocMode { Tlab, GlobalCas, GlobalMutex }

/// One semispace at a virtual base; `bump` is the lock-free region allocator for TLAB refills.
pub struct Space { words: Box<[AtomicU64]>, pub base: u64, bump: AtomicUsize }
impl Space {
    fn new(base: u64, capacity: usize) -> Space {
        Space { words: (0..capacity).map(|_| AtomicU64::new(0)).collect(), base, bump: AtomicUsize::new(0) }
    }
    #[inline] pub fn load(&self, i: usize) -> u64 { self.words[i].load(Relaxed) }
    #[inline] pub fn store(&self, i: usize, w: u64) { self.words[i].store(w, Relaxed) }
    /// `n` words off the top (one `fetch_add`), or `None` when the space is full.
    fn acquire(&self, n: usize) -> Option<usize> {
        let s = self.bump.fetch_add(n, Relaxed);
        (s + n <= self.words.len()).then_some(s)
    }
}

/// Per-worker shared state on its own cache line: the word the dispatch loop polls, the handshake
/// state, the mailbox through which roots are published at the safepoint, the thread for `Park`.
#[repr(align(128))]
pub struct WorkerSlot { pub attention: AtomicU32, state: AtomicU32, mailbox: Mutex<Vec<u64>>, thread: Mutex<Option<Thread>> }

/// Timing of one collection round as the leader saw it.
#[derive(Clone, Copy, Debug, Default)]
pub struct GcRound {
    /// Request → every other worker parked (or held idle).
    pub to_parked: Duration,
    /// Copy and scan.
    pub copy: Duration,
    /// Request → every worker back in its loop.
    pub total: Duration,
    pub objects: u64,
    pub words: u64,
}

pub struct Heap {
    spaces: [Space; 2],
    active: AtomicUsize,
    pub slots: Vec<Arc<WorkerSlot>>,
    leader: AtomicU32,
    epoch: AtomicU64,
    released: AtomicU64,
    bump_lock: Mutex<()>,
    /// Global roots (the toy's "class table": objects every worker may reference).
    pub shared_roots: Mutex<Vec<u64>>,
    pub rounds: Mutex<Vec<GcRound>>,
    pub wait: WaitMode,
}

impl Heap {
    pub fn new(capacity_words: usize, workers: usize, wait: WaitMode) -> Arc<Heap> {
        const BASE: u64 = 0x1000_0000_0000;
        assert!((capacity_words as u64) * 8 < SPACE_STRIDE);
        let slot = || Arc::new(WorkerSlot { attention: AtomicU32::new(0), state: AtomicU32::new(IDLE), mailbox: Mutex::new(Vec::new()), thread: Mutex::new(None) });
        Arc::new(Heap {
            spaces: [Space::new(BASE, capacity_words), Space::new(BASE + SPACE_STRIDE, capacity_words)],
            active: AtomicUsize::new(0),
            slots: (0..workers).map(|_| slot()).collect(),
            leader: AtomicU32::new(NO_LEADER), epoch: AtomicU64::new(0), released: AtomicU64::new(0),
            bump_lock: Mutex::new(()), shared_roots: Mutex::new(Vec::new()), rounds: Mutex::new(Vec::new()), wait,
        })
    }
    pub fn capacity_words(&self) -> usize { self.spaces[0].words.len() }
    pub fn used_words(&self) -> usize { self.spaces[self.active.load(Relaxed)].bump.load(Relaxed).min(self.capacity_words()) }
    pub fn collections(&self) -> u64 { self.epoch.load(Acquire) }
    /// The space holding `r` and the word index of its H0; no shared `active` read is needed.
    #[inline] fn locate(&self, r: u64) -> (&Space, usize) {
        let off = r - self.spaces[0].base;
        (&self.spaces[(off >> 36) as usize & 1], ((off & (SPACE_STRIDE - 1)) >> 3) as usize)
    }
    #[inline] pub fn h0(&self, r: u64) -> u64 { let (s, i) = self.locate(r); s.load(i) }
    #[inline] pub fn ident_hash(&self, r: u64) -> u32 { let (s, i) = self.locate(r); h1_hash(s.load(i + 1)) }
    #[inline] pub fn slot(&self, r: u64, k: usize) -> u64 { let (s, i) = self.locate(r); s.load(i + HEADER_WORDS + k) }
    #[inline] pub fn set_slot(&self, r: u64, k: usize, w: u64) { let (s, i) = self.locate(r); s.store(i + HEADER_WORDS + k, w) }

    /// Joins the running set from the calling thread (slots start idle); a per-worker view.
    pub fn attach(self: &Arc<Heap>, id: usize) -> WorkerHeap {
        let slot = self.slots[id].clone();
        *slot.thread.lock().unwrap() = Some(thread::current());
        let mut w = WorkerHeap { heap: self.clone(), slot, id, active: 0, tlab_top: 0, tlab_end: 0, roots: Vec::new(), hash_state: mix64(id as u64 + 1) | 1, mode: AllocMode::Tlab, epoch_seen: 0, refills: 0, safepoints: 0 };
        w.wake();
        w
    }

    /// Cheney copy of everything reachable from the leader's roots, the shared roots and every
    /// other worker's mailbox; swaps the spaces. Runs with the world stopped.
    fn copy_world(&self, leader: usize, leader_roots: &mut [u64]) -> (u64, usize) {
        let from_i = self.active.load(Relaxed);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        let mut c = Copier { from, to, top: 0, objects: 0 };
        leader_roots.iter_mut().for_each(|r| *r = c.fwd(*r));
        self.shared_roots.lock().unwrap().iter_mut().for_each(|r| *r = c.fwd(*r));
        for (i, s) in self.slots.iter().enumerate() {
            if i != leader { s.mailbox.lock().unwrap().iter_mut().for_each(|r| *r = c.fwd(*r)); }
        }
        let mut scan = 0;
        while scan < c.top {
            let h0 = to.load(scan);
            let n = HEADER_WORDS + h0_size(h0) as usize;
            if h0_format(h0) == FORMAT_POINTERS {
                for k in scan + HEADER_WORDS..scan + n { let f = c.fwd(to.load(k)); to.store(k, f); }
            }
            scan += n;
        }
        to.bump.store(c.top, Relaxed);
        from.bump.store(0, Relaxed);
        self.active.store(1 - from_i, Release);
        (c.objects, c.top)
    }
}

struct Copier<'a> { from: &'a Space, to: &'a Space, top: usize, objects: u64 }
impl Copier<'_> {
    fn fwd(&mut self, w: u64) -> u64 {
        if !is_ref(w) { return w; }
        debug_assert!(w >= self.from.base && w < self.from.base + SPACE_STRIDE, "reference into the wrong space");
        let i = ((w - self.from.base) >> 3) as usize;
        let h0 = self.from.load(i);
        if h0 & FORWARDED != 0 { return h0 & !7; }
        let n = HEADER_WORDS + h0_size(h0) as usize;
        let dst = self.top;
        self.top += n;
        self.to.store(dst, h0 & !GC_BITS);
        for k in 1..n { self.to.store(dst + k, self.from.load(i + k)); }
        let nref = self.to.base + (dst as u64) * 8;
        self.from.store(i, nref | FORWARDED);
        self.objects += 1;
        nref
    }
}

/// The per-worker view: the TLAB, the roots this worker holds, its hash stream and statistics.
/// This is what `&mut Heap` in the interpreter's signatures becomes.
pub struct WorkerHeap {
    pub heap: Arc<Heap>,
    slot: Arc<WorkerSlot>,
    pub id: usize,
    active: usize,
    tlab_top: usize,
    tlab_end: usize,
    /// Everything this worker keeps alive; relocated in place at every safepoint.
    pub roots: Vec<u64>,
    hash_state: u64,
    pub mode: AllocMode,
    /// The last collection epoch this worker passed through (changes ⇒ its roots moved).
    pub epoch_seen: u64,
    pub refills: u64,
    pub safepoints: u64,
}

impl WorkerHeap {
    /// Allocates an object with `size` slots filled with `NIL`; collects when the space is full.
    #[inline]
    pub fn alloc(&mut self, class: u32, format: u8, size: u32) -> u64 {
        let n = HEADER_WORDS + size as usize;
        let epoch = self.epoch_seen;
        loop {
            let i = match self.mode {
                AllocMode::Tlab => {
                    if self.tlab_top + n <= self.tlab_end { let i = self.tlab_top; self.tlab_top += n; Some(i) }
                    else if self.refill(n) { continue } else { None }
                }
                AllocMode::GlobalCas => self.heap.spaces[self.active].acquire(n),
                AllocMode::GlobalMutex => { let _g = self.heap.bump_lock.lock().unwrap(); self.heap.spaces[self.active].acquire(n) }
            };
            match i {
                Some(i) => return self.init(i, class, format, size),
                None => {
                    assert!(self.epoch_seen < epoch + 3, "out of memory: the live data does not fit a semispace");
                    self.collect();
                }
            }
        }
    }
    #[cold]
    fn refill(&mut self, n: usize) -> bool {
        self.refills += 1;
        match self.heap.spaces[self.active].acquire(TLAB_WORDS.max(n)) {
            Some(s) => { self.tlab_top = s; self.tlab_end = s + TLAB_WORDS.max(n); true }
            None => false,
        }
    }
    #[inline]
    fn init(&mut self, i: usize, class: u32, format: u8, size: u32) -> u64 {
        let hash = self.next_hash();
        let s = &self.heap.spaces[self.active];
        s.store(i, make_h0(class, format, size));
        s.store(i + 1, make_h1(hash, 0));
        for k in 0..size as usize { s.store(i + HEADER_WORDS + k, NIL); }
        s.base + (i as u64) * 8
    }
    fn next_hash(&mut self) -> u32 {
        let mut x = self.hash_state;
        x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
        self.hash_state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    #[inline] pub fn h0(&self, r: u64) -> u64 { self.heap.h0(r) }
    #[inline] pub fn ident_hash(&self, r: u64) -> u32 { self.heap.ident_hash(r) }
    #[inline] pub fn slot(&self, r: u64, k: usize) -> u64 { self.heap.slot(r, k) }
    #[inline] pub fn set_slot(&self, r: u64, k: usize, w: u64) { self.heap.set_slot(r, k, w) }

    /// The `attention` poll of the dispatch loop: one relaxed load of this worker's own word.
    #[inline(always)]
    pub fn poll(&mut self) {
        if self.slot.attention.load(Relaxed) != 0 { self.safepoint_slow(); }
    }

    /// Requests a collection: lead it, or — when another worker already leads — park like everyone.
    pub fn collect(&mut self) {
        if self.heap.leader.compare_exchange(NO_LEADER, self.id as u32, AcqRel, Relaxed).is_ok() { self.lead(); } else { self.safepoint_slow(); }
    }

    /// Reached a safepoint with a request pending: publish the roots, park until released.
    #[cold]
    #[inline(never)]
    fn safepoint_slow(&mut self) {
        let h = &*self.heap;
        if self.slot.attention.load(Acquire) & ATTN_SAFEPOINT == 0 { return; }
        let epoch = h.epoch.load(Acquire);
        *self.slot.mailbox.lock().unwrap() = std::mem::take(&mut self.roots);
        self.slot.state.store(PARKED, Release);
        let mut spins = 0u32;
        while h.released.load(Acquire) < epoch {
            match h.wait {
                WaitMode::Spin => std::hint::spin_loop(),
                WaitMode::Yield => thread::yield_now(),
                WaitMode::Park => if spins < 64 { spins += 1; std::hint::spin_loop() } else { thread::park() },
            }
        }
        self.roots = std::mem::take(&mut *self.slot.mailbox.lock().unwrap());
        self.refresh();
        self.safepoints += 1;
        self.slot.state.store(RUNNING, Release);
    }

    /// After a round: the active space may have changed, the TLAB is gone.
    fn refresh(&mut self) {
        self.active = self.heap.active.load(Acquire);
        self.tlab_top = 0;
        self.tlab_end = 0;
        self.epoch_seen = self.heap.epoch.load(Acquire);
    }

    fn lead(&mut self) {
        let heap = self.heap.clone();
        let h = &*heap;
        let t0 = Instant::now();
        let epoch = h.epoch.fetch_add(1, AcqRel) + 1;
        let others: Vec<&Arc<WorkerSlot>> = h.slots.iter().enumerate().filter(|(i, _)| *i != self.id).map(|(_, s)| s).collect();
        for s in &others { s.attention.fetch_or(ATTN_SAFEPOINT, Release); }
        for s in &others {
            loop {
                match s.state.load(Acquire) {
                    PARKED | HELD => break,
                    IDLE => if s.state.compare_exchange(IDLE, HELD, AcqRel, Relaxed).is_ok() { break },
                    _ => std::hint::spin_loop(),
                }
            }
        }
        let t1 = Instant::now();
        let (objects, words) = h.copy_world(self.id, &mut self.roots);
        let t2 = Instant::now();
        for s in &others {
            s.attention.fetch_and(!ATTN_SAFEPOINT, Release);
            if s.state.load(Relaxed) == HELD { s.state.store(IDLE, Release); }
        }
        h.released.store(epoch, Release);
        if h.wait == WaitMode::Park {
            for s in &others { if let Some(t) = &*s.thread.lock().unwrap() { t.unpark(); } }
        }
        for s in &others { while s.state.load(Acquire) == PARKED { std::hint::spin_loop(); } }
        let t3 = Instant::now();
        self.refresh();
        h.leader.store(NO_LEADER, Release);
        h.rounds.lock().unwrap().push(GcRound { to_parked: t1 - t0, copy: t2 - t1, total: t3 - t0, objects, words: words as u64 });
    }

    /// A managed wait: the roots sit in the mailbox, the collector treats the slot as acknowledged
    /// (`IDLE` → `HELD` while a round runs), `until()` is polled without touching the heap.
    pub fn idle(&mut self, mut until: impl FnMut() -> bool) {
        *self.slot.mailbox.lock().unwrap() = std::mem::take(&mut self.roots);
        self.slot.state.store(IDLE, Release);
        while !until() { thread::yield_now(); }
        self.wake();
    }
    fn wake(&mut self) {
        while self.slot.state.compare_exchange(IDLE, RUNNING, AcqRel, Relaxed).is_err() { std::hint::spin_loop(); }
        self.roots = std::mem::take(&mut *self.slot.mailbox.lock().unwrap());
        self.refresh();
    }
    /// Leaves the running set for good; the roots stay alive in the mailbox.
    pub fn detach(mut self) {
        *self.slot.mailbox.lock().unwrap() = std::mem::take(&mut self.roots);
        self.slot.state.store(IDLE, Release);
    }

    /// The interpreter-shaped loop: `i := 0. [i < n] whileTrue: [i := self inc: i]`, six steps per
    /// iteration, polled at the send and the backward branch when `POLL`. Returns the step count.
    pub fn run_loop<const POLL: bool>(&mut self, n: i64) -> u64 {
        let mut stack = [0u64; 8];
        let (mut sp, mut pc, mut steps) = (0usize, 0usize, 0u64);
        loop {
            steps += 1;
            match LOOP_PROGRAM[pc] {
                Op::Push(v) => { stack[sp & 7] = small_int(v); sp += 1; pc += 1; }
                Op::PushN => { stack[sp & 7] = small_int(n); sp += 1; pc += 1; }
                Op::Dup => { stack[sp & 7] = stack[(sp - 1) & 7]; sp += 1; pc += 1; }
                Op::Lt => { sp -= 1; let b = stack[sp & 7]; let a = &mut stack[(sp - 1) & 7]; *a = ((*a as i64) < (b as i64)) as u64; pc += 1; }
                Op::JumpIfFalse(d) => { sp -= 1; pc = if stack[sp & 7] == 0 { (pc as i32 + d as i32) as usize } else { pc + 1 }; }
                Op::Send => { if POLL { self.poll(); } let a = &mut stack[(sp - 1) & 7]; *a = small_int(small_int_value(*a) + 1); pc += 1; }
                Op::Jump(d) => { if POLL { self.poll(); } pc = (pc as i32 + d as i32) as usize; }
                Op::Halt => return steps,
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Op { Push(i64), PushN, Dup, Lt, JumpIfFalse(i8), Send, Jump(i8), Halt }
const LOOP_PROGRAM: [Op; 8] = [Op::Push(0), Op::Dup, Op::PushN, Op::Lt, Op::JumpIfFalse(3), Op::Send, Op::Jump(-5), Op::Halt];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Graph;
    use std::sync::atomic::AtomicBool;

    fn fuzz_workers(workers: usize, wait: WaitMode, mode: AllocMode, rounds: usize) -> (u64, u64) {
        let heap = Heap::new(1 << 18, workers, wait); // 2 MB semispaces: many collections
        {
            let mut w0 = heap.attach(0);
            let mut shared = Vec::new();
            for k in 0..8u64 { let r = w0.alloc(7, FORMAT_POINTERS, 2); w0.set_slot(r, 0, small_int(k as i64)); w0.set_slot(r, 1, small_int(k as i64 * 31)); shared.push(r); }
            *heap.shared_roots.lock().unwrap() = shared;
            w0.detach();
        }
        let results: Vec<(u64, u64)> = thread::scope(|s| {
            let hs: Vec<_> = (0..workers).map(|id| {
                let heap = heap.clone();
                s.spawn(move || {
                    let mut w = heap.attach(id);
                    w.mode = mode;
                    w.roots = heap.shared_roots.lock().unwrap().clone();
                    let mut g = Graph::new(id as u64 + 1, 8, 1 << 16);
                    let mut last = w.epoch_seen;
                    for _ in 0..rounds {
                        g.grow(&mut w, 500, 40, 1_500);
                        if w.epoch_seen != last { last = w.epoch_seen; g.verify(&w).unwrap(); }
                        if id % 2 == 1 { w.idle(|| true); } // odd workers take a managed wait every round
                    }
                    g.verify(&w).unwrap();
                    let n = g.verified_objects;
                    w.detach();
                    (n, g.verifications)
                })
            }).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert!(heap.collections() >= 3, "the heap must have collected a few times: {}", heap.collections());
        (results.iter().map(|r| r.0).sum(), results.iter().map(|r| r.1).sum())
    }

    #[test]
    fn four_workers_fuzz_graphs_survive_collections_spin() {
        let (objects, verifications) = fuzz_workers(4, WaitMode::Spin, AllocMode::Tlab, 150);
        assert!(objects > 10_000 && verifications >= 4, "{objects} objects, {verifications} verifications");
    }
    #[test]
    fn eight_workers_fuzz_graphs_survive_collections_park_and_global_cas() {
        fuzz_workers(8, WaitMode::Park, AllocMode::GlobalCas, 60);
        fuzz_workers(3, WaitMode::Yield, AllocMode::GlobalMutex, 150);
    }

    #[test]
    fn concurrent_requesters_serialise_and_every_round_is_complete() {
        let heap = Heap::new(1 << 16, 4, WaitMode::Spin);
        let (stop, finished) = (AtomicBool::new(false), AtomicU32::new(0));
        thread::scope(|s| {
            for id in 0..4 {
                let (heap, stop, finished) = (heap.clone(), &stop, &finished);
                s.spawn(move || {
                    let mut w = heap.attach(id);
                    for i in 0..300 {
                        if i % 3 == id % 3 { w.collect(); } else { w.alloc(1, FORMAT_POINTERS, 3); }
                        w.poll();
                    }
                    finished.fetch_add(1, AcqRel);
                    w.idle(|| stop.load(Acquire)); // keeps serving rounds led by the others
                    w.detach();
                });
            }
            while finished.load(Acquire) < 4 { thread::yield_now(); }
            stop.store(true, Release);
        });
        let rounds = heap.rounds.lock().unwrap();
        assert!(rounds.len() >= 4 && rounds.len() as u64 == heap.collections(), "{} rounds", rounds.len());
        assert!(rounds.iter().all(|r| r.total >= r.to_parked + r.copy));
    }

    #[test]
    fn dispatch_loop_counts_steps_with_and_without_poll() {
        let heap = Heap::new(1 << 12, 1, WaitMode::Spin);
        let mut w = heap.attach(0);
        assert_eq!(w.run_loop::<true>(1000), 1 + 6 * 1000 + 5);
        assert_eq!(w.run_loop::<false>(1000), w.run_loop::<true>(1000));
    }
}
