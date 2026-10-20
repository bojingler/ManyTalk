//! Pre-M1 spike for ADR-006 ("TL2-hybrid transactional memory"): what does a `VersionedCell`
//! cost on arm64 compared with a plain slot? One file: orec encoding, ordinary + TL2 protocols,
//! `Granted(lease)`, baselines, sanity tests (strong isolation §3.4, SC litmus §3.3), harness.
//! `cargo run --release` prints the tables in RESULTS.md; `cargo test --release` runs the tests.
//! WS-T2.0 (ADR-019 D.1) adds `stripes.rs`: the same protocols over a striped orec table outside
//! the heap, table (6); `cargo run --release -- stripes` prints only that section.

use std::cell::UnsafeCell;
use std::hint::{black_box, spin_loop};
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::thread;
use std::time::{Duration, Instant};

// ───────────────────────────── orec encoding and global clock ─────────────────────────────
// orec = 2 tag bits (63:62) + 62-bit payload. Tag 0 is Unlocked(version), so an unlocked orec
// *is* its version and `o <= rv` needs no decoding; 1 = TxLocked(attempt), 2 = Granted(lease).
const TAG_SHIFT: u32 = 62;
const PAYLOAD: u64 = (1 << TAG_SHIFT) - 1;
const UNLOCKED: u64 = 0;
const TXLOCKED: u64 = 1 << TAG_SHIFT;
const GRANTED: u64 = 2 << TAG_SHIFT;
#[inline(always)] fn tag(o: u64) -> u64 { o & !PAYLOAD }
#[inline(always)] fn tx_locked(attempt: u64) -> u64 { TXLOCKED | (attempt & PAYLOAD) }
#[inline(always)] fn granted(lease: u64) -> u64 { GRANTED | (lease & PAYLOAD) }

/// Keeps a value on its own 128-byte line (Apple Silicon line size).
#[repr(align(128))]
struct Padded<T>(T);
/// The global version clock of TL2.
static GVC: Padded<AtomicU64> = Padded(AtomicU64::new(0));
#[inline(always)] fn gvc() -> &'static AtomicU64 { &GVC.0 }

/// Wait policy while an orec is TxLocked/Granted: `SPIN` x `spin_loop` (ISB on arm64), then yield.
const SPIN: u32 = 64;
#[inline(always)]
fn backoff(n: &mut u32) {
    if *n < SPIN { spin_loop() } else { thread::yield_now() }
    *n += 1;
}

// ───────────────────────────────────── VersionedCell ─────────────────────────────────────
/// `{ value, orec }`, 16 bytes, 16-byte aligned so that one 128-bit load can see both halves.
///
/// Memory orderings (arm64 mapping in brackets). The first orec load is SeqCst [ldar]: with the
/// `rcpc` target feature an Acquire load becomes `ldapr`, which may pass an earlier `stlr` and
/// would break the store-buffering litmus. The value load is Acquire [ldapr]: nothing after it
/// (the recheck, later cell reads) can be hoisted above it. The writer stores the value with
/// Release [stlr] so that a reader who sees the new value has the lock CAS in happens-before and
/// its recheck must observe TxLocked (the seqlock argument, with no fences). Every write ticks
/// GVC with an RMW, so all shared writes are totally ordered on one clock.
#[repr(C, align(16))]
pub struct VersionedCell {
    value: AtomicU64,
    orec: AtomicU64,
}

impl VersionedCell {
    pub const fn new(v: u64) -> Self {
        Self { value: AtomicU64::new(v), orec: AtomicU64::new(UNLOCKED) }
    }
    /// Ordinary read: orec → wait while not Unlocked → value → recheck orec → value.
    #[inline]
    pub fn read(&self) -> u64 { self.read_v::<true>().0 }
    /// Design option: no recheck. With redo-buffer TM a shared cell never holds a speculative
    /// value and the cell's lock makes later reads of *other* cells of the same transaction
    /// wait, so a single-word ordinary read stays linearizable without the third load.
    #[inline]
    pub fn read_norecheck(&self) -> u64 { self.read_v::<false>().0 }
    /// Returns `(value, version)`; the version lets a caller detect an intervening write.
    #[inline(always)]
    fn read_v<const RECHECK: bool>(&self) -> (u64, u64) {
        let mut n = 0;
        loop {
            let o1 = self.orec.load(SeqCst);
            if tag(o1) != UNLOCKED { backoff(&mut n); continue; }
            let v = self.value.load(Acquire);
            if !RECHECK || self.orec.load(Relaxed) == o1 { return (v, o1); }
        }
    }
    /// Spin until Unlocked(v), then CAS in `word`; returns the Unlocked word that was replaced.
    #[inline]
    fn acquire(&self, word: u64) -> u64 {
        let mut n = 0;
        loop {
            let o = self.orec.load(Relaxed);
            if tag(o) == UNLOCKED && self.orec.compare_exchange_weak(o, word, SeqCst, Relaxed).is_ok() { return o; }
            backoff(&mut n);
        }
    }
    /// Ordinary write: Unlocked(v) → TxLocked(me), store, release with Unlocked(GVC+1).
    #[inline]
    pub fn write(&self, v: u64, me: u64) {
        self.acquire(tx_locked(me));
        self.value.store(v, Release);
        let wv = gvc().fetch_add(1, SeqCst) + 1;
        self.orec.store(wv, SeqCst);
    }
    /// Design probe: ordinary write without a GVC tick (`wv = max(GVC, old) + 1`, no RMW on the
    /// shared clock). Sound only with two companion changes on the TL2 side; see RESULTS.md.
    #[inline]
    pub fn write_notick(&self, v: u64, me: u64) {
        let old = self.acquire(tx_locked(me));
        self.value.store(v, Release);
        self.orec.store(gvc().load(SeqCst).max(old) + 1, SeqCst);
    }
    /// One-shot lock attempt for commit (TL2 never blocks on another attempt's lock).
    #[inline]
    fn try_lock(&self, me: u64) -> Result<u64, ()> {
        let o = self.orec.load(Relaxed);
        if tag(o) != UNLOCKED { return Err(()); }
        self.orec.compare_exchange(o, tx_locked(me), SeqCst, Relaxed).map_err(|_| ())
    }
    /// Transaction-local grant: Unlocked(v) → Granted(lease); returns the replaced word.
    pub fn grant(&self, lease: u64) -> u64 { self.acquire(granted(lease)) }
    /// Lease return: restore the old version (nothing written) or publish a fresh one.
    pub fn release_grant(&self, unlocked_word: u64) { self.orec.store(unlocked_word, SeqCst) }
}

#[cfg(target_arch = "aarch64")]
impl VersionedCell {
    /// EXPERIMENT: `(value, orec)` in one 128-bit load-acquire. `AtomicU128` is unstable in std
    /// (`integer_atomics`), hence inline asm. LDAXP is single-copy atomic at 128 bits on FEAT_LSE2
    /// hardware (every Apple M-series core) and RCsc-acquire; CLREX drops the exclusive monitor.
    /// A consistent pair needs no recheck: any Unlocked orec is paired with its own value.
    #[inline]
    pub fn read_pair(&self) -> u64 {
        let mut n = 0;
        loop {
            let (v, o): (u64, u64);
            // SAFETY: `self` is a live, 16-byte aligned cell; the asm only reads memory.
            unsafe {
                core::arch::asm!("ldaxp {v}, {o}, [{p}]", "clrex",
                    p = in(reg) (self as *const Self), v = out(reg) v, o = out(reg) o,
                    options(nostack, readonly, preserves_flags));
            }
            if tag(o) == UNLOCKED { return v; }
            backoff(&mut n);
        }
    }
}

// ───────────────────────────────────── TL2 transactions ─────────────────────────────────────
#[derive(Debug)]
pub struct Abort;

/// One attempt: `rv`, read-set `(cell, version)`, redo buffer `(cell, new value, pre-lock orec)`.
pub struct Tx<'a> {
    me: u64,
    rv: u64,
    reads: Vec<(&'a VersionedCell, u64)>,
    redo: Vec<(&'a VersionedCell, u64, u64)>,
    pub commits: u64,
    pub aborts: u64,
}

impl<'a> Tx<'a> {
    pub fn new(thread: u64) -> Self {
        Self { me: thread << 32, rv: 0, reads: Vec::with_capacity(16), redo: Vec::with_capacity(8), commits: 0, aborts: 0 }
    }
    /// Attempt id = thread << 32 | attempt number; `rv := GVC` is the base cut (§16.7.2).
    pub fn begin(&mut self) {
        self.me += 1;
        self.rv = gvc().load(SeqCst);
        (self.reads.clear(), self.redo.clear());
    }
    fn abort<T>(&mut self) -> Result<T, Abort> {
        self.aborts += 1;
        Err(Abort)
    }
    /// Transactional read: own redo first; else Unlocked(v) with v <= rv, read, recheck, record.
    /// v > rv revalidates the read-set and extends rv; a cell locked by another attempt is spun
    /// on briefly and then aborts (TL2 never waits on a lock).
    pub fn read(&mut self, c: &'a VersionedCell) -> Result<u64, Abort> {
        if let Some(e) = self.redo.iter().find(|e| std::ptr::eq(e.0, c)) { return Ok(e.1); }
        let mut n = 0;
        loop {
            let o1 = c.orec.load(SeqCst);
            if tag(o1) != UNLOCKED {
                if n >= SPIN { return self.abort(); }
                backoff(&mut n);
                continue;
            }
            if o1 > self.rv { self.revalidate()?; continue; }
            let v = c.value.load(Acquire);
            if c.orec.load(Relaxed) != o1 { continue; }
            self.reads.push((c, o1));
            return Ok(v);
        }
    }
    /// Take a new rv; valid iff every recorded version is still current (and unlocked).
    fn revalidate(&mut self) -> Result<(), Abort> {
        let rv = gvc().load(SeqCst);
        if self.reads.iter().any(|&(c, v)| c.orec.load(SeqCst) != v) { return self.abort(); }
        self.rv = rv;
        Ok(())
    }
    pub fn write(&mut self, c: &'a VersionedCell, v: u64) {
        if let Some(e) = self.redo.iter_mut().find(|e| std::ptr::eq(e.0, c)) { e.1 = v } else { self.redo.push((c, v, 0)) }
    }
    /// Try-lock the redo cells, wv := GVC+1, validate the read-set, write back, release.
    pub fn commit(&mut self) -> Result<(), Abort> {
        for i in 0..self.redo.len() {
            match self.redo[i].0.try_lock(self.me) {
                Ok(o) => self.redo[i].2 = o,
                Err(()) => { self.unlock(i); return self.abort(); }
            }
        }
        let wv = gvc().fetch_add(1, SeqCst) + 1;
        // wv == rv + 1 means nobody committed since rv: the read-set is trivially valid (TL2).
        if wv != self.rv + 1 {
            let (me, redo) = (self.me, &self.redo);
            let stale = self.reads.iter().any(|&(c, v)| {
                let o = c.orec.load(SeqCst);
                o != v && !(o == tx_locked(me) && redo.iter().any(|e| std::ptr::eq(e.0, c) && e.2 == v))
            });
            if stale { self.unlock(self.redo.len()); return self.abort(); }
        }
        for &(c, v, _) in &self.redo {
            c.value.store(v, Release);
            c.orec.store(wv, SeqCst);
        }
        self.commits += 1;
        Ok(())
    }
    fn unlock(&self, k: usize) {
        for &(c, _, o) in &self.redo[..k] { c.orec.store(o, SeqCst); }
    }
}

// ───────────────────────────── slot flavours under one interface ─────────────────────────────
trait Slot: Sync {
    const NAME: &'static str;
    fn new(v: u64) -> Self;
    fn get(&self, me: u64) -> u64;
    fn set(&self, v: u64, me: u64);
}
/// `slot!(Type, "name", |v| new, |self, me| get, |self, v, me| set)`: one line per flavour
/// (`self` is passed in because `macro_rules!` hygiene hides the method receiver).
macro_rules! slot {
    ($t:ty, $name:literal, |$v:ident| $new:expr, |$s:ident, $me:ident| $get:expr, |$s2:ident, $v2:ident, $me2:ident| $set:expr) => {
        impl Slot for $t {
            const NAME: &'static str = $name;
            fn new($v: u64) -> Self { $new }
            #[inline(always)] fn get(&$s, $me: u64) -> u64 { $get }
            #[inline(always)] fn set(&$s2, $v2: u64, $me2: u64) { $set }
        }
    };
}
slot!(VersionedCell, "versioned", |v| VersionedCell::new(v), |self, _m| self.read(), |self, v, me| self.write(v, me));
/// Baseline 1: `AtomicU64` with Relaxed load/store (plain `ldr`/`str` on arm64).
struct Relaxed64(AtomicU64);
slot!(Relaxed64, "relaxed-atomic", |v| Self(AtomicU64::new(v)), |self, _m| self.0.load(Relaxed), |self, v, _m| self.0.store(v, Relaxed));
/// Baseline 1b: the same Relaxed atomic in a 16-byte slot (the cell's footprint, no protocol).
#[repr(C, align(16))]
struct Relaxed128(AtomicU64, AtomicU64);
slot!(Relaxed128, "relaxed-16B", |v| Self(AtomicU64::new(v), AtomicU64::new(0)), |self, _m| self.0.load(Relaxed), |self, v, _m| self.0.store(v, Relaxed));
/// Baseline 2: a truly plain `u64`. Single-threaded use only (the `Sync` impl exists so it can
/// go through the same generic harness; it is never handed to more than one thread).
struct Plain(UnsafeCell<u64>);
unsafe impl Sync for Plain {}
slot!(Plain, "plain-u64", |v| Self(UnsafeCell::new(v)), |self, _m| unsafe { *self.0.get() }, |self, v, _m| unsafe { *self.0.get() = v });
/// Harness floor: index generation + loop only, no memory access to the slot.
struct Nop;
slot!(Nop, "loop-only", |_v| Nop, |self, _m| 0, |self, _v, _m| ());
struct NoRecheck(VersionedCell);
slot!(NoRecheck, "versioned-norecheck", |v| Self(VersionedCell::new(v)), |self, _m| self.0.read_norecheck(), |self, v, me| self.0.write(v, me));
struct NoTick(VersionedCell);
slot!(NoTick, "versioned-notick", |v| Self(VersionedCell::new(v)), |self, _m| self.0.read(), |self, v, me| self.0.write_notick(v, me));
#[cfg(target_arch = "aarch64")]
struct PairLoad(VersionedCell);
#[cfg(target_arch = "aarch64")]
slot!(PairLoad, "versioned-ldaxp", |v| Self(VersionedCell::new(v)), |self, _m| self.0.read_pair(), |self, v, me| self.0.write(v, me));

// ───────────────────────────────────── harness ─────────────────────────────────────
const RUNS: usize = 7;

#[inline(always)]
fn next(r: &mut u64) -> u64 {
    let mut x = *r;
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    *r = x;
    x
}
#[inline(always)] fn idx(r: u64, n: usize) -> usize { (((r >> 32) * n as u64) >> 32) as usize }
fn seed(t: usize) -> u64 { 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(t as u64 + 1) | 1 }

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}
/// One warm-up, then the median of `RUNS` timed runs, in seconds.
fn timed<F: FnMut() -> Duration>(mut f: F) -> f64 {
    f();
    let mut v: Vec<f64> = (0..RUNS).map(|_| f().as_secs_f64()).collect();
    median(&mut v)
}
/// Runs `f(thread_index)` on `n` threads released together by a `Barrier`; returns the parallel
/// phase as the workers see it, from the earliest worker start to the latest worker end. (Until
/// WS-T2.0 the main thread stamped the start after its own `Barrier::wait`, which can return up to
/// 6 ms after the workers started and so cut a short 16-thread phase to as little as 37 %;
/// RESULTS.md, table (6c'').)
fn par<F: Fn(usize) + Sync>(n: usize, f: F) -> Duration {
    let b = Barrier::new(n + 1);
    let origin = Instant::now();
    let spans: Vec<(Duration, Duration)> = thread::scope(|s| {
        let hs: Vec<_> = (0..n)
            .map(|t| {
                let (b, f) = (&b, &f);
                s.spawn(move || { b.wait(); let t0 = origin.elapsed(); f(t); (t0, origin.elapsed()) })
            })
            .collect();
        b.wait();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let start = spans.iter().map(|s| s.0).min().unwrap();
    spans.iter().map(|s| s.1).max().unwrap() - start
}
/// `ops` pseudo-random accesses over `cells`; every `write_every`-th op is a write (0 = never,
/// 1 = always). The index is a multiplicative hash of the loop counter (no loop-carried chain, so
/// the harness floor stays low); the cell reference goes through `black_box` so nothing is hoisted.
fn workload<S: Slot>(cells: &[S], t: usize, ops: u64, write_every: u64) {
    let (base, me, mut acc, mut k) = (seed(t), t as u64 + 1, 0u64, write_every);
    for i in 0..ops {
        let x = base.wrapping_add(i).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let c = black_box(&cells[idx(x, cells.len())]);
        if write_every != 0 {
            k -= 1;
            if k == 0 { k = write_every; c.set(x, me); continue; }
        }
        acc ^= c.get(me);
    }
    black_box(acc);
}
fn cells<S: Slot>(n: usize) -> Vec<S> { (0..n).map(|_| S::new(0)).collect() }
/// Median seconds for `threads` x `ops` on `n` cells.
fn tp<S: Slot>(n: usize, threads: usize, ops: u64, write_every: u64) -> f64 {
    let cs = cells::<S>(n);
    timed(|| par(threads, |t| workload::<S>(&cs, t, ops, write_every)))
}
/// Dependent chain: each read's address is the previous value (one random cycle through all
/// cells), so the result is latency per access rather than throughput.
fn chain<S: Slot>(n: usize, ops: u64) -> f64 {
    let (mut p, mut r): (Vec<usize>, u64) = ((0..n).collect(), seed(1));
    for i in (1..n).rev() { p.swap(i, idx(next(&mut r), i + 1)); }
    let cs = cells::<S>(n);
    for i in 0..n { cs[p[i]].set(p[(i + 1) % n] as u64, 1); }
    timed(|| {
        let (t, mut i) = (Instant::now(), 0usize);
        for _ in 0..ops { i = cs[i].get(1) as usize; }
        black_box(i);
        t.elapsed()
    })
}
fn ns(secs: f64, ops: u64) -> f64 { secs * 1e9 / ops as f64 }
fn mops(secs: f64, ops: u64) -> f64 { ops as f64 / secs / 1e6 }

// ───────────────────────────────────── benchmarks ─────────────────────────────────────
fn bench_single_threaded() {
    const OPS: u64 = 1 << 24;
    println!("\n## (1) single-threaded ns/op over 1 024 L1-resident cells (median of {RUNS}; floor = `loop-only`)\n");
    println!("| slot | random read (throughput) | random write (throughput) | dependent read chain (latency) |");
    println!("|---|---:|---:|---:|");
    fn row<S: Slot>() {
        let (a, b, c) = (tp::<S>(1024, 1, OPS, 0), tp::<S>(1024, 1, OPS, 1), chain::<S>(1024, OPS));
        println!("| {} | {:.2} | {:.2} | {:.2} |", S::NAME, ns(a, OPS), ns(b, OPS), ns(c, OPS));
    }
    row::<Nop>();
    row::<Plain>();
    row::<Relaxed64>();
    row::<Relaxed128>();
    row::<VersionedCell>();
    row::<NoRecheck>();
    row::<NoTick>();
    #[cfg(target_arch = "aarch64")]
    row::<PairLoad>();
}

fn bench_throughput() {
    const THREADS: [usize; 5] = [1, 2, 4, 8, 16];
    println!("\n## (2) ordinary access throughput, aggregate Mops/s (ns/op per thread in parentheses)\n");
    println!("| cells | op | slot | 1 | 2 | 4 | 8 | 16 |");
    println!("|---|---|---|---:|---:|---:|---:|---:|");
    fn row<S: Slot>(n: usize, write_every: u64, ops: u64) {
        let op = if write_every == 0 { "read" } else { "write" };
        print!("| {n} | {op} | {} |", S::NAME);
        for &th in &THREADS {
            let s = tp::<S>(n, th, ops, write_every);
            print!(" {:.0} ({:.1}) |", mops(s, ops * th as u64), ns(s, ops));
        }
        println!();
    }
    for &(n, ops) in &[(1_000_000usize, 1u64 << 20), (64, 1 << 17)] {
        for we in [0u64, 1] {
            row::<Relaxed64>(n, we, ops);
            if we == 0 { row::<Relaxed128>(n, we, ops) }
            row::<VersionedCell>(n, we, ops);
            if we == 1 { row::<NoTick>(n, we, ops) }
        }
    }
}

/// 8 random reads, then read-modify-write of the first 4 (increment), commit; retry on abort.
fn tx_workload(cs: &[VersionedCell], t: usize, txns: u64) -> (u64, u64) {
    let (mut tx, mut r, mut done) = (Tx::new(t as u64 + 1), seed(t), 0);
    while done < txns {
        tx.begin();
        let mut body = || -> Result<(), Abort> {
            let (mut cells, mut vals) = ([&cs[0]; 8], [0u64; 8]);
            for k in 0..8 {
                cells[k] = &cs[idx(next(&mut r), cs.len())];
                vals[k] = tx.read(cells[k])?;
            }
            for k in 0..4 {
                tx.write(cells[k], vals[k].wrapping_add(1));
            }
            tx.commit()
        };
        if body().is_ok() {
            done += 1;
        }
    }
    (tx.commits, tx.aborts)
}

fn bench_transactions() {
    println!("\n## (3) transactions of 8 reads / 4 writes (RMW): commits/s and abort rate\n");
    println!("| cells | threads | Mcommits/s | ns/commit (per thread) | aborts / (commits+aborts) |");
    println!("|---|---:|---:|---:|---:|");
    for &(n, txns) in &[(1_000_000usize, 1u64 << 17), (1024, 1 << 17), (64, 1 << 15)] {
        let cs = cells::<VersionedCell>(n);
        for th in [1usize, 4, 16] {
            let stats: Vec<[AtomicU64; 2]> = (0..th).map(|_| [AtomicU64::new(0), AtomicU64::new(0)]).collect();
            let s = timed(|| par(th, |t| {
                let (c, a) = tx_workload(&cs, t, txns);
                stats[t][0].fetch_add(c, Relaxed);
                stats[t][1].fetch_add(a, Relaxed);
            }));
            let c: u64 = stats.iter().map(|x| x[0].load(Relaxed)).sum();
            let a: u64 = stats.iter().map(|x| x[1].load(Relaxed)).sum();
            println!("| {n} | {th} | {:.2} | {:.0} | {:.2}% |", mops(s, txns * th as u64), ns(s, txns), 100.0 * a as f64 / (c + a) as f64);
        }
    }
}

fn bench_read_mostly() {
    const OPS: u64 = 1 << 22;
    println!("\n## (4) global-binding pattern: 16 threads, 1 000 cells, 1 write per 10 000 reads\n");
    println!("| slot | aggregate Mops/s | ns/op per thread |");
    println!("|---|---:|---:|");
    fn row<S: Slot>() {
        let s = tp::<S>(1000, 16, OPS, 10_000);
        println!("| {} | {:.0} | {:.2} |", S::NAME, mops(s, OPS * 16), ns(s, OPS));
    }
    row::<Relaxed64>();
    row::<VersionedCell>();
    row::<NoRecheck>();
    #[cfg(target_arch = "aarch64")]
    row::<PairLoad>();
}

/// Wakeup latency of an ordinary read blocked on `Granted(lease)`: the holder stamps the release
/// time just before releasing; the waiter stamps when its read returns. `hold` is how long the
/// grant is held after the waiter arrived (short: waiter still spinning; long: waiter yielding).
fn lease_latency(iters: usize, hold: Duration) -> (f64, f64, f64) {
    let cell = VersionedCell::new(7);
    let (armed, released) = (AtomicBool::new(false), AtomicU64::new(0));
    let origin = Instant::now();
    let mut lat = Vec::with_capacity(iters);
    thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..iters {
                let v = cell.grant(1);
                while !armed.swap(false, AcqRel) { spin_loop() }
                let t = Instant::now(); while t.elapsed() < hold { spin_loop() }
                released.store(origin.elapsed().as_nanos() as u64, SeqCst);
                cell.release_grant(v);
                while released.load(SeqCst) != 0 { spin_loop() }
            }
        });
        for _ in 0..iters {
            while tag(cell.orec.load(SeqCst)) != GRANTED { spin_loop() }
            armed.store(true, Release);
            assert_eq!(cell.read(), 7);
            let seen = origin.elapsed().as_nanos() as u64;
            lat.push(seen.saturating_sub(released.load(SeqCst)) as f64);
            released.store(0, SeqCst);
        }
    });
    lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (lat[iters / 2], lat[iters * 99 / 100], lat[iters - 1])
}

fn bench_lease() {
    println!("\n## Granted(lease) wakeup latency, ordinary read blocked on a lease (1 000 handoffs)\n");
    println!("| lease held after waiter arrives | waiter state | median ns | p99 ns | max ns |");
    println!("|---|---|---:|---:|---:|");
    for (hold, state) in [(Duration::from_nanos(500), "spinning"), (Duration::from_micros(50), "yielding")] {
        let (m, p99, mx) = lease_latency(1000, hold);
        println!("| {hold:?} | {state} | {m:.0} | {p99:.0} | {mx:.0} |");
    }
}

// ───────────────────────────────────── sanity tests ─────────────────────────────────────
/// Strong isolation: writers keep `x + y == 0` with transactional increments; readers use
/// ordinary reads of x then y. A commit *between* the two reads is a legal SC interleaving, not a
/// torn state, so a pair only counts when x's version is unchanged after reading y (which is what
/// a two-read transaction would validate). `torn` swaps the writers for one that bypasses the
/// orec (negative control: the harness must then see violations).
fn strong_isolation(torn: bool, dur: Duration) -> (u64, u64, u64) {
    let (x, y) = (VersionedCell::new(0), VersionedCell::new(0));
    let stop = AtomicBool::new(false);
    let (violations, pairs, commits) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    thread::scope(|s| {
        for t in 0..if torn { 1 } else { 8 } {
            let (x, y, stop, commits) = (&x, &y, &stop, &commits);
            s.spawn(move || {
                let (mut tx, mut r) = (Tx::new(t as u64 + 1), seed(t));
                while !stop.load(Relaxed) {
                    let d = (next(&mut r) & 0xff) as i64;
                    if torn {
                        let (a, b) = (x.read() as i64 + d, y.read() as i64 - d);
                        for (c, v) in [(x, a), (y, b)] { c.value.store(v as u64, Relaxed); }
                        let wv = gvc().fetch_add(1, SeqCst) + 1;
                        for c in [x, y] { c.orec.store(wv, SeqCst); }
                        commits.fetch_add(1, Relaxed);
                        continue;
                    }
                    tx.begin();
                    let ok = (|| {
                        let (a, b) = (tx.read(&x)? as i64, tx.read(&y)? as i64);
                        tx.write(&x, (a + d) as u64);
                        tx.write(&y, (b - d) as u64);
                        tx.commit()
                    })();
                    if ok.is_ok() {
                        commits.fetch_add(1, Relaxed);
                    }
                }
            });
        }
        for _ in 0..8 {
            s.spawn(|| {
                let (mut v, mut p) = (0, 0);
                while !stop.load(Relaxed) {
                    let (a, vx) = x.read_v::<true>();
                    let b = y.read();
                    if x.orec.load(SeqCst) == vx {
                        p += 1;
                        v += (a as i64 + b as i64 != 0) as u64;
                    }
                }
                violations.fetch_add(v, Relaxed);
                pairs.fetch_add(p, Relaxed);
            });
        }
        thread::sleep(dur);
        stop.store(true, Relaxed);
    });
    assert!(torn || x.read() as i64 + y.read() as i64 == 0, "writers themselves broke the invariant");
    (violations.load(Relaxed), pairs.load(Relaxed), commits.load(Relaxed))
}

/// Store buffering (SB) litmus with ordinary ops: T0 writes a, reads b; T1 writes b, reads a.
/// Iteration i writes i+1; "stale" = reading <= i. Both stale is forbidden under SC.
fn sb_litmus<S: Slot>(iters: usize) -> usize {
    let cs = [Padded(S::new(0)), Padded(S::new(0))];
    let gate = AtomicU64::new(0);
    let run = |me: usize| -> Vec<u64> {
        let (mine, other) = (&cs[me].0, &cs[1 - me].0);
        let mut seen = Vec::with_capacity(iters);
        for i in 0..iters as u64 {
            gate.fetch_add(1, AcqRel);
            while gate.load(Acquire) < 2 * (i + 1) { spin_loop() }
            mine.set(i + 1, me as u64 + 1);
            seen.push(other.get(me as u64 + 1));
        }
        seen
    };
    let (a, b) = thread::scope(|s| {
        let h = s.spawn(|| run(0));
        let b = run(1);
        (h.join().unwrap(), b)
    });
    (0..iters).filter(|&i| a[i] <= i as u64 && b[i] <= i as u64).count()
}

fn sanity() {
    println!("\n## (5) sanity tests\n");
    let (v, p, c) = strong_isolation(false, Duration::from_millis(500));
    println!("- strong isolation (8 tx writers, 8 ordinary readers, 500 ms): {v} torn pairs in {p} consistent pairs, {c} commits -> {}", if v == 0 { "PASS" } else { "FAIL" });
    let (v, p, c) = strong_isolation(true, Duration::from_millis(200));
    println!("- negative control (1 writer bypassing the orec): {v} torn pairs in {p} pairs, {c} writes -> {}", if v > 0 { "harness detects torn publication" } else { "WARNING: harness saw nothing" });
    let (n, sb_v, sb_n, sb_r) = (200_000, sb_litmus::<VersionedCell>(200_000), sb_litmus::<NoTick>(200_000), sb_litmus::<Relaxed64>(200_000));
    println!("- SC store-buffering litmus ({n} rounds): versioned both-stale = {sb_v} -> {}; versioned-notick both-stale = {sb_n}; relaxed-atomic baseline both-stale = {sb_r} (shows the test can observe reordering)", if sb_v == 0 && sb_n == 0 { "PASS" } else { "FAIL" });
    assert!(sb_v == 0 && sb_n == 0, "SC litmus failed");
}

mod stripes;

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().skip(1).any(|a| a == "diag") {
        return stripes::diag();
    }
    let only_stripes = std::env::args().skip(1).any(|a| a == "stripes");
    println!("# versioned-cell spike ({} hardware threads; {RUNS} runs per cell, median)", thread::available_parallelism().map_or(0, |n| n.get()));
    if !only_stripes {
        bench_single_threaded();
        bench_throughput();
        bench_transactions();
        bench_read_mostly();
        bench_lease();
        sanity();
    }
    stripes::bench();
    stripes::sanity();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orec_encoding() {
        assert_eq!((tag(UNLOCKED), tag(tx_locked(42)), tag(granted(7))), (UNLOCKED, TXLOCKED, GRANTED));
        assert_eq!((tx_locked(PAYLOAD + 5) & PAYLOAD, tag(123_456)), (4, UNLOCKED));
    }

    #[test]
    fn ordinary_write_publishes_with_fresh_version() {
        let c = VersionedCell::new(1);
        let (v0, o0) = c.read_v::<true>();
        c.write(2, 9);
        let (v1, o1) = c.read_v::<true>();
        assert_eq!((v0, v1), (1, 2));
        assert!(o1 > o0 && o1 <= gvc().load(SeqCst));
        assert_eq!(c.read_norecheck(), 2);
        #[cfg(target_arch = "aarch64")]
        assert_eq!(c.read_pair(), 2);
    }

    #[test]
    fn tx_commit_and_read_set_validation() {
        let (a, b) = (VersionedCell::new(10), VersionedCell::new(20));
        let mut tx = Tx::new(1);
        tx.begin();
        let va = tx.read(&a).unwrap();
        tx.write(&b, va + 1);
        assert_eq!(tx.read(&b).unwrap(), 11, "read-your-own-write via redo");
        assert!(tx.commit().is_ok());
        assert_eq!((a.read(), b.read()), (10, 11));
        // Read-set conflict: a is rewritten after we read it -> commit must abort.
        tx.begin();
        let _ = tx.read(&a).unwrap();
        a.write(99, 7);
        tx.write(&b, 0);
        assert!(tx.commit().is_err());
        assert_eq!((a.read(), b.read()), (99, 11));
        // Write-set conflict: b is locked by someone else at commit -> abort, orec restored.
        tx.begin();
        tx.write(&b, 5);
        let old = b.acquire(tx_locked(77));
        assert!(tx.commit().is_err());
        b.orec.store(old, SeqCst);
        assert_eq!(b.read(), 11);
        assert_eq!((tx.commits, tx.aborts), (1, 2));
    }

    #[test]
    fn tx_read_extends_rv_when_version_is_newer() {
        let (a, b) = (VersionedCell::new(1), VersionedCell::new(2));
        let mut tx = Tx::new(2);
        tx.begin();
        let rv = tx.rv;
        let _ = tx.read(&a).unwrap();
        b.write(3, 7); // version of b > rv; read-set {a} still valid -> extend
        assert_eq!(tx.read(&b).unwrap(), 3);
        assert!(tx.rv > rv && tx.aborts == 0);
        a.write(4, 7); // now the read-set is stale: a further extension must abort
        let c = VersionedCell::new(5); c.write(6, 7);
        assert!(tx.read(&c).is_err() && tx.aborts == 1);
    }

    #[test]
    fn granted_lease_blocks_ordinary_access_until_release() {
        let c = VersionedCell::new(1);
        let old = c.grant(3);
        let done = AtomicBool::new(false);
        thread::scope(|s| {
            s.spawn(|| {
                assert_eq!(c.read(), 1);
                c.write(2, 1);
                done.store(true, SeqCst);
            });
            thread::sleep(Duration::from_millis(20));
            assert!(!done.load(SeqCst), "reader got through a Granted orec");
            c.release_grant(old);
        });
        assert_eq!(c.read(), 2);
    }

    #[test]
    fn strong_isolation_holds() {
        let (v, p, c) = strong_isolation(false, Duration::from_millis(400));
        assert!(p > 0 && c > 0, "test did not exercise anything (pairs {p}, commits {c})");
        assert_eq!(v, 0, "ordinary readers observed partial publication");
    }

    #[test]
    fn strong_isolation_harness_detects_torn_publication() {
        let (v, ..) = strong_isolation(true, Duration::from_millis(400));
        assert!(v > 0, "negative control saw no torn pair: the harness proves nothing");
    }

    #[test]
    fn sc_store_buffering_never_both_stale() {
        assert_eq!((sb_litmus::<VersionedCell>(100_000), sb_litmus::<NoTick>(100_000)), (0, 0));
    }
}
