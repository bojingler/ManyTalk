//! Benchmarks for the toy-heap spike. Run with `cargo run --release` (and
//! `--features siphash` for the std hasher). Prints Markdown tables; medians of `RUNS` runs.
use std::time::Instant;
use toy_heap::*;

const RUNS: usize = 11;
const BASE: u64 = 0x0000_1000_0000_0000;

fn median_secs(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// `n` rooted objects with `slots` pointer slots each (60 % references to earlier objects, 40 %
/// SmallIntegers), interleaved with as many unrooted garbage objects; compacted once so that every
/// later collection copies exactly the live set.
fn populate(n: usize, slots: u32, seed: u64) -> Heap {
    let words = n * (2 + slots as usize);
    let mut heap = Heap::new(words * 2 + 1024, BASE, 0xBEEF ^ seed, 1);
    let mut rng = Rng(seed);
    for i in 0..n {
        let r = heap.alloc(0, 1, FORMAT_POINTERS, slots);
        for s in 0..slots as usize {
            let w = if i > 0 && rng.chance(60) { heap.roots[rng.below(i as u64) as usize] } else { small_int(rng.next_u64() as i64 >> 20) };
            heap.set_slot(r, s, w);
        }
        heap.roots.push(r);
        heap.alloc(0, 2, FORMAT_POINTERS, slots); // garbage
    }
    heap.collect();
    heap
}

fn assign_ids(heap: &mut Heap, percent: u64, seed: u64) -> usize {
    let mut rng = Rng(seed);
    let mut n = 0;
    for k in 0..heap.roots.len() {
        if rng.below(100) < percent {
            heap.object_id(0, heap.roots[k]).unwrap();
            n += 1;
        }
    }
    n
}

fn main() {
    println!("toy-heap benchmark — IdTable hasher: {ID_HASHER}; median of {RUNS} runs\n");

    println!("### GC throughput (semispace copy of the whole live set, no objects with IDs)\n");
    println!("| live objects | slots/object | live MB | µs / collection | MB/s copied | ns / object |");
    println!("|---|---|---|---|---|---|");
    for &(n, slots) in &[(100_000usize, 3u32), (100_000, 4), (1_000_000, 3), (1_000_000, 4)] {
        let mut heap = populate(n, slots, 1);
        let live_mb = heap.used_words() as f64 * 8.0 / 1e6;
        let t = median_secs(RUNS, || heap.collect());
        println!("| {n} | {slots} | {live_mb:.2} | {:.0} | {:.0} | {:.1} |", t * 1e6, live_mb / t, t * 1e9 / n as f64);
    }

    println!("\n### ID assignment (100 k objects, 3 slots)\n");
    let (mut first, mut again, mut peek) = (Vec::new(), Vec::new(), Vec::new());
    for run in 0..RUNS {
        let mut heap = populate(100_000, 3, 10 + run as u64);
        let roots = heap.roots.clone();
        let n = roots.len() as f64;
        let t = Instant::now();
        for &r in &roots { heap.object_id(0, r).unwrap(); }
        first.push(t.elapsed().as_secs_f64() / n);
        let mut acc = 0u64;
        let t = Instant::now();
        for &r in &roots { acc ^= heap.object_id(0, r).unwrap(); }
        again.push(t.elapsed().as_secs_f64() / n);
        let t = Instant::now();
        for &r in &roots { acc ^= heap.peek_id(r).unwrap(); }
        peek.push(t.elapsed().as_secs_f64() / n);
        std::hint::black_box(acc);
    }
    let med = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); v[v.len() / 2] * 1e9 };
    println!("| operation | ns / call |");
    println!("|---|---|");
    println!("| first assignment (block counter + Feistel + IdTable insert + HAS_ID) | {:.1} |", med(first));
    println!("| repeated `object_id` (HAS_ID check + IdTable lookup) | {:.1} |", med(again));
    println!("| `peek_id` (IdTable lookup only) | {:.1} |", med(peek));

    println!("\n### IdTable rebuild cost per collection vs. ID density\n");
    println!("| live objects | objects with IDs | µs / collection | Δ vs 0 % (µs) | Δ as % of GC | ns per ID'd object |");
    println!("|---|---|---|---|---|---|");
    for &n in &[100_000usize, 1_000_000] {
        let mut base_t = 0.0;
        for &pct in &[0u64, 1, 10, 100] {
            let mut heap = populate(n, 3, 5);
            let k = assign_ids(&mut heap, pct, 11);
            let t = median_secs(RUNS, || heap.collect());
            if pct == 0 { base_t = t; }
            let delta = t - base_t;
            let per = if k > 0 { delta * 1e9 / k as f64 } else { 0.0 };
            println!("| {n} | {k} ({pct} %) | {:.0} | {:.0} | {:.0} % | {per:.1} |", t * 1e6, delta * 1e6, delta / base_t * 100.0);
        }
    }
}
