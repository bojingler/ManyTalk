//! Part B of spike `gc-barrier`: the slow paths' latency as a distribution (ADR-031 K row 4; slice
//! WS-P8.3): a store barrier's record into a per-worker buffer with the buffer-full hand-in
//! (ADR-030A F.5), a load barrier's translation through a side table (I.3) and the wait on a
//! copier partway through an object (I.6). Every reading is a difference of counter values
//! (`clock::ticks`, `META ns_per_unit` nanoseconds per unit, about 1 on the release machine) with a
//! resolution of `clock::QUANTUM_NS` (41.67 ns, the 24 MHz counter); where a single event is below
//! it the reading is a batch of `k` events, and the line says so.

use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize};

use crate::clock::{self, Cores, Qos, ticks};
use crate::fast::{self, CLAIMED, COPIED, FLAG, LINE_WORDS, NOT_COPIED, Rng, SATB, SideTable, Streams, record1, store_op};

// ---------------------------------------------------------------- distributions

/// Prints one `B` line: the name, `k` (the events per reading), the readings, the percentiles,
/// the mean and maximum in ticks, then `key=value` extras.
pub fn report(name: &str, k: usize, xs: &mut [u32], extra: &str) {
    assert!(!xs.is_empty(), "{name}: no samples");
    xs.sort_unstable();
    let at = |p: f64| xs[((xs.len() - 1) as f64 * p).round() as usize];
    let sum: u64 = xs.iter().map(|&x| u64::from(x)).sum();
    println!(
        "B\t{name}\t{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{extra}",
        xs.len(),
        at(0.50),
        at(0.90),
        at(0.99),
        at(0.999),
        xs[xs.len() - 1],
        sum as f64 / xs.len() as f64
    );
}

/// The first few tick values of a distribution, `tick:count`, for the reader who wants the
/// quantisation itself (a reading of 0 ticks means below one).
fn head(xs: &[u32], n: usize) -> String {
    let mut c = std::collections::BTreeMap::<u32, u64>::new();
    for &x in xs {
        *c.entry(x).or_insert(0) += 1;
    }
    let v: Vec<String> = c.iter().take(n).map(|(k, v)| format!("{k}:{v}")).collect();
    v.join(",")
}

/// A's spin-wait primitive for the wait: a bare load loop, no `spin_loop` hint (ADR-030A I.6).
#[inline(always)]
fn spin_until(a: &AtomicU8, want: u8) {
    while a.load(Acquire) != want {}
}

// ---------------------------------------------------------------- B.1 the record and the hand-in

/// B.1: F.2's deletion barrier on a set flag (an old reference, not a `New` line): a store runs
/// `store_op::<FLAG>`, whose out-of-line slow path does the record into the worker's buffer
/// (F.5). A marker thread drains the full buffers. `k` stores per reading; a reading is filed
/// `.handin` when a buffer was handed in inside it.
fn b1_batches(k: usize, batches: usize, qos: Qos, s: &Streams) {
    let (lane, mut w) = fast::record_lane("f-rec", 8, true);
    let stop = Arc::new(AtomicBool::new(false));
    let marker = fast::marker_thread(w.coord.clone(), stop.clone(), qos);
    let objs = lane.objs;
    let (idx, vals, mask, tag) = (s.idx.as_ptr(), s.vals.as_ptr(), s.mask, lane.tag_or);
    let mut i = 0usize;
    let mut control: Vec<u32> = Vec::with_capacity(batches);
    let mut plain: Vec<u32> = Vec::with_capacity(batches);
    let mut with: Vec<u32> = Vec::with_capacity(batches / 8);
    let mut acc = 0u64;
    let mut cores = Cores::default();
    // The control first: the same loop with the flag clear, no slow path taken (the fast path
    // F.6 (a) pays per store).
    w.flag.store(0, Relaxed);
    for b in 0..batches / 4 {
        let t0 = ticks();
        for _ in 0..k {
            let j = i & mask;
            i = i.wrapping_add(1);
            // SAFETY: `j <= mask`; the stream's object index and field are in range.
            unsafe {
                let e = *idx.add(j);
                let h = objs.add((e & 0x1ff) as usize);
                store_op::<FLAG>(&lane, &mut w, h, ((e >> 16) & 7) as usize, *vals.add(j) | tag);
            }
        }
        let t1 = ticks();
        control.push((t1 - t0) as u32);
        if b & 0xfff == 0 {
            cores.note(clock::cpu_number());
        }
    }
    w.flag.store(SATB, Relaxed);
    for b in 0..batches {
        let before = w.handins;
        let t0 = ticks();
        for _ in 0..k {
            let j = i & mask;
            i = i.wrapping_add(1);
            // SAFETY: as above.
            unsafe {
                let e = *idx.add(j);
                let h = objs.add((e & 0x1ff) as usize);
                let x = *vals.add(j) | tag;
                store_op::<FLAG>(&lane, &mut w, h, ((e >> 16) & 7) as usize, x);
                acc = acc.wrapping_add(x);
            }
        }
        let t1 = ticks();
        if w.handins != before {
            with.push((t1 - t0) as u32);
        } else {
            plain.push((t1 - t0) as u32);
        }
        if b & 0xfff == 0 {
            cores.note(clock::cpu_number());
        }
    }
    black_box(acc);
    stop.store(true, Relaxed);
    let drained = marker.join().unwrap();
    let dry = w.coord.dry.load(Relaxed);
    report(&format!("b1.control.k{k}"), k, &mut control, &format!("cores={}", cores.text()));
    let ex = format!("drained={drained};dry={dry};cores={}", cores.text());
    report(&format!("b1.record.k{k}"), k, &mut plain, &ex);
    report(&format!("b1.record.k{k}.handin"), k, &mut with, &ex);
}

/// The hand-in alone, single readings, the marker draining: `n` hand-ins with the record path
/// filling the buffer between them, each hand-in timed by itself.
fn b1_handin(n: usize, qos: Qos, s: &Streams) {
    let (lane, mut w) = fast::record_lane("f-rec", 8, true);
    let stop = Arc::new(AtomicBool::new(false));
    let marker = fast::marker_thread(w.coord.clone(), stop.clone(), qos);
    let objs = lane.objs;
    let (idx, vals, mask, tag) = (s.idx.as_ptr(), s.vals.as_ptr(), s.mask, lane.tag_or);
    let mut i = 0usize;
    let mut xs: Vec<u32> = Vec::with_capacity(n);
    let mut cores = Cores::default();
    for r in 0..n {
        while w.idx + 1 < fast::BUF_WORDS {
            let j = i & mask;
            i = i.wrapping_add(1);
            // SAFETY: as in [`b1_batches`].
            unsafe {
                let e = *idx.add(j);
                let h = objs.add((e & 0x1ff) as usize);
                store_op::<FLAG>(&lane, &mut w, h, ((e >> 16) & 7) as usize, *vals.add(j) | tag);
            }
        }
        // The buffer holds one word short of full; the next record's `hand_in` is what is timed.
        let t0 = ticks();
        record1(&mut w, 8);
        let t1 = ticks();
        xs.push((t1 - t0) as u32);
        if r & 0xff == 0 {
            cores.note(clock::cpu_number());
        }
    }
    stop.store(true, Relaxed);
    let drained = marker.join().unwrap();
    let dry = w.coord.dry.load(Relaxed);
    let h = head(&xs, 12);
    report("b1.handin.single", 1, &mut xs, &format!("drained={drained};dry={dry};dist={h};cores={}", cores.text()));
}

// ---------------------------------------------------------------- B.2 the translation

/// I.3: `blocks` blocks of 256 KiB, 1 024 lines each, `per_line` objects per 32-word line, one
/// table per block, a `cset` byte per block. A lookup: the `cset` test, the block's table, the
/// line, then a scan of the line's entries.
struct Tables {
    cset: Vec<AtomicU8>,
    tables: Vec<SideTable>,
}

fn tables(blocks: usize, per_line: usize) -> Tables {
    let mut r = Rng(0x7AB1E);
    let tables = (0..blocks)
        .map(|_| {
            let shift = r.next() as u32 & 0xfff;
            SideTable::new(1024, per_line, |e| shift.wrapping_add(e as u32 * 8))
        })
        .collect();
    Tables { cset: (0..blocks).map(|_| AtomicU8::new(1)).collect(), tables }
}

/// One reading's `k` lookups over a precomputed random stream of (block, word offset) pairs.
///
/// # Safety
/// Every pair is in range for `t` (they were built from the same `blocks`).
#[inline(never)]
#[allow(clippy::collapsible_if)] // the measured code as WS-P8.3 read it
unsafe fn lookups(t: &Tables, keys: &[(u32, u32)], at: usize, k: usize) -> u64 {
    let mut acc = 0u64;
    for j in 0..k {
        let (b, off) = keys[(at + j) & (keys.len() - 1)];
        let b = b as usize;
        // SAFETY: the caller's bound.
        unsafe {
            if t.cset.get_unchecked(b).load(Relaxed) != 0 {
                if let Some(d) = t.tables.get_unchecked(b).lookup(off) {
                    acc ^= u64::from(d);
                }
            }
        }
    }
    acc
}

fn b2_scenario(name: &str, blocks: usize, per_line: usize, last: bool, k: usize, n: usize) {
    let t = tables(blocks, per_line);
    let mut r = Rng(0xB2 + blocks as u64 * 7 + per_line as u64);
    let words = (LINE_WORDS / per_line) as u32;
    let keys: Vec<(u32, u32)> = (0..1 << 16)
        .map(|_| {
            let line = r.below(1024) as u32;
            let pos = if last { per_line as u32 - 1 } else { r.below(per_line as u64) as u32 };
            (r.below(blocks as u64) as u32, line * LINE_WORDS as u32 + pos * words)
        })
        .collect();
    let mut xs: Vec<u32> = Vec::with_capacity(n);
    let mut acc = 0u64;
    let mut cores = Cores::default();
    for s in 0..n {
        let t0 = ticks();
        // SAFETY: `keys` is in range for `t`; `s * k` wraps within the mask.
        acc ^= unsafe { lookups(&t, &keys, s.wrapping_mul(k), k) };
        let t1 = ticks();
        xs.push((t1 - t0) as u32);
        if s & 0xfff == 0 {
            cores.note(clock::cpu_number());
        }
    }
    black_box(acc);
    let bytes: usize = t.tables.iter().map(|t| t.line_first.len() * 4 + t.from.len() * 9).sum();
    report(&format!("b2.{name}.k{k}"), k, &mut xs, &format!("tables_bytes={bytes};cores={}", cores.text()));
}

// ---------------------------------------------------------------- B.3 the wait on a copier

#[repr(align(128))]
struct Padded<T>(T);

struct Copy {
    go: Padded<AtomicU64>,
    state: Padded<AtomicU8>,
    arrived: Padded<AtomicU8>,
    stop: Padded<AtomicBool>,
    copier_core: Padded<AtomicUsize>,
    from: Box<[AtomicU64]>,
    to: Box<[AtomicU64]>,
}

const AT_CLAIM: u8 = 0;
const PARTWAY: u8 = 1;

/// The copier (ADR-030A I.6): claim by CAS, copy word by word `Relaxed` into storage no other
/// thread reads before `Copied`, then `Copied` with `Release`. In `AT_CLAIM` it first waits until
/// the mutator has arrived, so that the mutator's arrival is at the start of the copy.
fn copier(c: Arc<Copy>, mode: u8, qos: Qos, words: usize) {
    clock::set_qos(qos);
    let mut last = 0u64;
    let mut n = 0u64;
    loop {
        let g = loop {
            let g = c.go.0.load(Acquire);
            if g != last {
                break g;
            }
            if c.stop.0.load(Relaxed) {
                return;
            }
        };
        last = g;
        if c.state.0.compare_exchange(NOT_COPIED, CLAIMED, AcqRel, Acquire).is_ok() {
            if mode == AT_CLAIM {
                spin_until(&c.arrived.0, 1);
            }
            for i in 0..words {
                c.to[i].store(c.from[i].load(Relaxed), Relaxed);
            }
            c.state.0.store(COPIED, Release);
        }
        n += 1;
        if n & 0xff == 0 {
            c.copier_core.0.store(clock::cpu_number(), Relaxed);
        }
    }
}

/// B.3: `n` waits for one object of `bytes` (0: the protocol alone). `AT_CLAIM`: the mutator
/// arrives at the copy's start, so it waits the whole copy (and a coherence hop). `PARTWAY`: it
/// arrives a random time into the copy, as a store that meets a copier in progress does; a sample
/// that finds the object already `Copied` is counted, not timed.
#[allow(clippy::missing_spin_loop)] // a bare load loop, as `spin_until` (ADR-030A I.6)
fn b3_wait(bytes: usize, mode: u8, n: usize, qos: Qos, copy_ticks: u64) {
    let words = bytes / 8;
    let c = Arc::new(Copy {
        go: Padded(AtomicU64::new(0)),
        state: Padded(AtomicU8::new(COPIED)),
        arrived: Padded(AtomicU8::new(0)),
        stop: Padded(AtomicBool::new(false)),
        copier_core: Padded(AtomicUsize::new(usize::MAX)),
        from: (0..words.max(1)).map(|i| AtomicU64::new(i as u64 | 8)).collect(),
        to: (0..words.max(1)).map(|_| AtomicU64::new(0)).collect(),
    });
    let h = {
        let c = c.clone();
        std::thread::spawn(move || copier(c, mode, qos, words))
    };
    let mut r = Rng(0xB3 + bytes as u64);
    let mut xs: Vec<u32> = Vec::with_capacity(n);
    let mut late = 0u64;
    let mut cores = Cores::default();
    let mut c_cores = Cores::default();
    for s in 0..n {
        c.state.0.store(NOT_COPIED, Relaxed);
        c.arrived.0.store(0, Relaxed);
        c.go.0.store(s as u64 + 1, Release);
        // Arrive when the copier has claimed the object (for a small object in `PARTWAY` it can
        // be `Copied` already, so that the mutator never sees `Claimed`).
        if mode == AT_CLAIM {
            spin_until(&c.state.0, CLAIMED);
        } else {
            while c.state.0.load(Acquire) == NOT_COPIED {}
        }
        let t0 = if mode == AT_CLAIM {
            // A store loses the CAS (the copier claimed), then waits (I.6).
            let lost = c.state.0.compare_exchange(NOT_COPIED, CLAIMED, AcqRel, Acquire).is_err();
            c.arrived.0.store(1, Relaxed);
            debug_assert!(lost);
            ticks()
        } else {
            let until = ticks() + r.below(copy_ticks.max(1));
            while ticks() < until {}
            if c.state.0.load(Acquire) == COPIED {
                late += 1;
                continue;
            }
            ticks()
        };
        spin_until(&c.state.0, COPIED);
        let t1 = ticks();
        xs.push((t1 - t0) as u32);
        if s & 0xff == 0 {
            cores.note(clock::cpu_number());
            let cc = c.copier_core.0.load(Relaxed);
            if cc != usize::MAX {
                c_cores.note(cc);
            }
        }
    }
    c.stop.0.store(true, Relaxed);
    h.join().unwrap();
    let tag = if mode == AT_CLAIM { "at-claim" } else { "partway" };
    let extra = format!("late={late};copy_ticks={copy_ticks};cores={};copier_cores={}", cores.text(), c_cores.text());
    if xs.is_empty() {
        println!("B\tb3.{tag}.{bytes}B\t1\t0\t0\t0\t0\t0\t0\t0.000\t{extra}");
    } else {
        report(&format!("b3.{tag}.{bytes}B"), 1, &mut xs, &extra);
    }
}

/// How long the copy takes (`bytes`), single-threaded, in ticks, for `PARTWAY`'s arrival time.
fn copy_time(bytes: usize) -> u64 {
    let words = (bytes / 8).max(1);
    let from: Vec<AtomicU64> = (0..words).map(|i| AtomicU64::new(i as u64)).collect();
    let to: Vec<AtomicU64> = (0..words).map(|_| AtomicU64::new(0)).collect();
    let reps = 2048 / words.min(2048) + 16;
    let mut best = u64::MAX;
    for _ in 0..16 {
        let t0 = ticks();
        for _ in 0..reps {
            for i in 0..words {
                to[i].store(from[i].load(Relaxed), Relaxed);
            }
        }
        best = best.min(ticks() - t0);
    }
    (best / reps as u64).max(1)
}

// ---------------------------------------------------------------- the timer's floor

/// Back-to-back counter readings: how long a reading takes and what the tick does to a short event.
fn timer_floor(n: usize) {
    let mut xs: Vec<u32> = Vec::with_capacity(n);
    for _ in 0..n {
        let t0 = ticks();
        let t1 = ticks();
        xs.push((t1 - t0) as u32);
    }
    let h = head(&xs, 8);
    report("timer.floor", 1, &mut xs, &format!("dist={h}"));
}

// ---------------------------------------------------------------- part B

/// A progress line: the seconds since part B began, for the hold's record and the reader who
/// wants to know what each distribution cost in time.
fn progress(t0: &std::time::Instant, what: &str) {
    println!("P\t{what}\t{:.3}", t0.elapsed().as_secs_f64());
}

pub fn part_b(quick: bool, qos: Qos) {
    let scale = if quick { 40 } else { 1 };
    let t0 = std::time::Instant::now();
    timer_floor(2_000_000 / scale);
    progress(&t0, "timer");
    let s = fast::streams(16);
    // B.1: batches of 64 and 256 stores, the hand-in inside or not; the hand-in alone.
    b1_batches(64, 1_600_000 / scale, qos, &s);
    progress(&t0, "b1.k64");
    b1_batches(256, 400_000 / scale, qos, &s);
    progress(&t0, "b1.k256");
    b1_handin(200_000 / scale, qos, &s);
    progress(&t0, "b1.handin");
    // B.2: warm tables, then a table set beyond the caches; e = 1 / 16 per line, uniform and last.
    for (name, blocks, per_line, last) in [
        ("warm.e1", 1usize, 1usize, false),
        ("warm.e16", 1, 16, false),
        ("warm.e16.last", 1, 16, true),
        ("big.e16", 64, 16, false),
        ("cold.e16", 1024, 16, false),
        ("cold.e16.last", 1024, 16, true),
    ] {
        b2_scenario(name, blocks, per_line, last, 32, 400_000 / scale);
        b2_scenario(name, blocks, per_line, last, 1, 400_000 / scale);
        progress(&t0, name);
    }
    // B.3: the object sizes of the brief, both arrival modes, the protocol alone first.
    let n = 40_000 / scale;
    for bytes in [0usize, 16, 64, 256, 1024, 4096, 16 * 1024, 64 * 1024] {
        let t = copy_time(bytes);
        b3_wait(bytes, AT_CLAIM, n, qos, t);
        if bytes > 0 {
            b3_wait(bytes, PARTWAY, n, qos, t);
        }
        progress(&t0, &format!("b3.{bytes}"));
    }
}
