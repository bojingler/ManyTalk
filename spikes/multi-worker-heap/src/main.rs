//! Benchmark driver: `cargo run --release`. Prints Markdown tables for RESULTS.md.
use multi_worker_heap::deque::{run_pool, work};
use multi_worker_heap::graph::Graph;
use multi_worker_heap::heap::*;
use multi_worker_heap::sched::{self, AllocationClass, Governor, InjectionPoint, Ledger, Run, Script, World};
use multi_worker_heap::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::thread;
use std::time::{Duration, Instant};

/// 25 M words = 200 MB per semispace.
const SPACE_WORDS: usize = 25 << 20;

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }
fn spin_for(d: Duration) { let t = Instant::now(); while t.elapsed() < d { std::hint::spin_loop(); } }

fn main() {
    let t = Instant::now();
    println!("multi-worker-heap benchmark — {} hardware threads\n", thread::available_parallelism().map_or(0, |n| n.get()));
    poll_cost();
    handshake();
    alloc_throughput();
    gc_under_load();
    work_stealing();
    sched_demo();
    println!("\nTotal run time: {:.1} s", t.elapsed().as_secs_f64());
}

fn poll_cost() {
    println!("### (b) attention poll in the dispatch loop (6 steps and 2 polls per iteration, 20 M iterations, best of 3)\n");
    println!("| workers | poll | M steps/s per worker (median) | ns per step | ns per poll |");
    println!("|---|---|---|---|---|");
    let n = 20_000_000i64;
    let mut base = 0.0;
    for &workers in &[1usize, 16] {
        for poll in [false, true] {
            let heap = Heap::new(1 << 12, workers, WaitMode::Spin);
            let rates: Vec<f64> = thread::scope(|s| {
                let hs: Vec<_> = (0..workers).map(|id| { let heap = heap.clone(); s.spawn(move || {
                    let mut w = heap.attach(id);
                    let mut best = 0.0f64;
                    for _ in 0..3 {
                        let t = Instant::now();
                        let steps = if poll { w.run_loop::<true>(n) } else { w.run_loop::<false>(n) };
                        best = best.max(steps as f64 / t.elapsed().as_secs_f64());
                    }
                    w.detach();
                    best
                }) }).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let med = median(rates);
            if !poll { base = med; }
            let per_poll = if poll { (1.0 / med - 1.0 / base) * 3.0 * 1e9 } else { 0.0 };
            println!("| {workers} | {} | {:.0} | {:.2} | {per_poll:.2} |", if poll { "yes" } else { "no" }, med / 1e6, 1e9 / med);
        }
    }
}

fn handshake() {
    println!("\n### (a) safepoint handshake round trip: leader = worker 0, the others busy in the polled dispatch loop, 20 µs between rounds\n");
    println!("| workers (threads) | wait | rounds | request → all parked, µs (median / p99 / max) | request → all resumed, µs (median / p99 / max) |");
    println!("|---|---|---|---|---|");
    for &workers in &[4usize, 8, 12, 15, 16] {
        for wait in [WaitMode::Spin, WaitMode::Yield, WaitMode::Park] {
            let heap = Heap::new(1 << 12, workers, wait);
            let stop = AtomicBool::new(false);
            thread::scope(|s| {
                for id in 1..workers {
                    let (heap, stop) = (heap.clone(), &stop);
                    s.spawn(move || { let mut w = heap.attach(id); while !stop.load(Relaxed) { w.run_loop::<true>(20_000); } w.detach(); });
                }
                let mut w = heap.attach(0);
                thread::sleep(Duration::from_millis(30));
                for _ in 0..3000 { w.collect(); spin_for(Duration::from_micros(20)); }
                stop.store(true, Relaxed);
                w.detach();
            });
            let r = heap.rounds.lock().unwrap();
            let parked = Summary::of(r.iter().map(|x| x.to_parked).collect());
            let total = Summary::of(r.iter().map(|x| x.total).collect());
            println!("| {workers} | {wait:?} | {} | {} | {} |", r.len(), parked.us(), total.us());
        }
    }
}

fn alloc_throughput() {
    println!("\n### (c) allocation throughput: 500 k pointer objects of 3 slots (40 B) per worker, nothing live\n");
    println!("| workers | allocator | M objects/s per worker (median) | M objects/s aggregate | ns per allocation (median worker) | collections |");
    println!("|---|---|---|---|---|---|");
    let n = 500_000usize;
    for &workers in &[1usize, 4, 16] {
        for mode in [AllocMode::Tlab, AllocMode::GlobalCas, AllocMode::GlobalMutex] {
            let heap = Heap::new(SPACE_WORDS, workers, WaitMode::Spin);
            let t = Instant::now();
            let secs: Vec<f64> = thread::scope(|s| {
                let hs: Vec<_> = (0..workers).map(|id| { let heap = heap.clone(); s.spawn(move || {
                    let mut w = heap.attach(id);
                    w.mode = mode;
                    let t = Instant::now();
                    for _ in 0..n { std::hint::black_box(w.alloc(1, FORMAT_POINTERS, 3)); }
                    let dt = t.elapsed().as_secs_f64();
                    w.detach();
                    dt
                }) }).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let wall = t.elapsed().as_secs_f64();
            let med = median(secs);
            println!("| {workers} | {mode:?} | {:.1} | {:.1} | {:.1} | {} |", n as f64 / med / 1e6, (workers * n) as f64 / wall / 1e6, med / n as f64 * 1e9, heap.collections());
        }
    }
}

fn gc_under_load() {
    let (workers, shared, max_roots, rounds, per_round) = (16usize, 64usize, 80_000usize, 2_000usize, 2_000usize);
    println!("\n### (d) stop-the-world collection under load: {workers} workers allocating {} M objects each (60 % garbage, ≤ {max_roots} own roots), {shared} shared objects, full verification after every collection\n", rounds * per_round / 1_000_000);
    let heap = Heap::new(SPACE_WORDS, workers, WaitMode::Spin);
    {
        let mut w0 = heap.attach(0);
        let mut roots = Vec::new();
        for k in 0..shared as i64 { let r = w0.alloc(7, FORMAT_POINTERS, 2); w0.set_slot(r, 0, small_int(k)); w0.set_slot(r, 1, small_int(k * 31)); roots.push(r); }
        *heap.shared_roots.lock().unwrap() = roots;
        w0.detach();
    }
    // Verification holds oops in Rust locals and cannot poll, so it runs behind a barrier: nobody
    // allocates again until every worker has verified, otherwise the next request lands inside a
    // slow worker's verification and measures that instead of the handshake (see RESULTS.md).
    let (verified, finished) = (AtomicU64::new(0), AtomicU64::new(0));
    let t = Instant::now();
    let results: Vec<(u64, u64, usize, u64)> = thread::scope(|s| {
        let hs: Vec<_> = (0..workers).map(|id| { let (heap, verified, finished) = (heap.clone(), &verified, &finished); s.spawn(move || {
            let mut w = heap.attach(id);
            w.roots = heap.shared_roots.lock().unwrap().clone();
            let mut g = Graph::new(id as u64 + 1, shared, rounds * per_round / 2);
            let mut last = w.epoch_seen;
            // After a collection: verify, contribute one count per epoch passed, wait (polling) until
            // every worker has verified. Finished workers keep checking, or the count never completes.
            let check = |w: &mut WorkerHeap, g: &mut Graph, last: &mut u64| {
                if w.epoch_seen == *last { return; }
                g.verify(w).unwrap_or_else(|e| panic!("worker {id}: {e}"));
                verified.fetch_add(w.epoch_seen - *last, AcqRel);
                let target = workers as u64 * w.epoch_seen;
                *last = w.epoch_seen;
                while verified.load(Acquire) < target { w.poll(); std::hint::spin_loop(); }
            };
            for _ in 0..rounds {
                g.grow(&mut w, per_round, 60, max_roots);
                check(&mut w, &mut g, &mut last);
            }
            finished.fetch_add(1, AcqRel);
            while finished.load(Acquire) < workers as u64 { w.poll(); check(&mut w, &mut g, &mut last); std::hint::spin_loop(); }
            g.verify(&w).unwrap_or_else(|e| panic!("worker {id}: {e}"));
            let out = (g.verified_objects, g.verifications, g.live_models(), w.safepoints);
            w.detach();
            out
        }) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let wall = t.elapsed().as_secs_f64();
    let r = heap.rounds.lock().unwrap();
    let live_mb = median(r.iter().map(|x| x.words as f64 * 8.0 / 1e6).collect());
    let objects = median(r.iter().map(|x| x.objects as f64).collect());
    let copy = Summary::of(r.iter().map(|x| x.copy).collect());
    println!("| collections | wall s | live MB per collection (median) | objects per collection (median) | request → all parked, µs (median / p99 / max) | copy, ms (median / p99 / max) | request → all resumed, ms (median / p99 / max) | MB/s copied (median) | ns per object (median) |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let ms = |s: Summary| format!("{:.2} / {:.2} / {:.2}", s.median.as_secs_f64() * 1e3, s.p99.as_secs_f64() * 1e3, s.max.as_secs_f64() * 1e3);
    println!("| {} | {wall:.1} | {live_mb:.1} | {objects:.0} | {} | {} | {} | {:.0} | {:.1} |", r.len(), Summary::of(r.iter().map(|x| x.to_parked).collect()).us(), ms(copy), ms(Summary::of(r.iter().map(|x| x.total).collect())), live_mb / copy.median.as_secs_f64(), copy.median.as_secs_f64() * 1e9 / objects);
    println!("\nPer round, request → all parked in µs: {}", r.iter().map(|x| format!("{:.0}", x.to_parked.as_secs_f64() * 1e6)).collect::<Vec<_>>().join(", "));
    let (verified, verifications, live, safepoints) = results.iter().fold((0, 0, 0, 0), |a, r| (a.0 + r.0, a.1 + r.1, a.2 + r.2, a.3 + r.3));
    println!("\nVerification: {verifications} full graph checks over {verified} objects, {live} rooted model objects at the end, {safepoints} worker safepoints, no mismatch.");
}

fn work_stealing() {
    println!("\n### work stealing: 100 000 independent CPU-bound tasks spawned by worker 0, Chase–Lev deques + injection queue, best of 3\n");
    let t = Instant::now();
    std::hint::black_box(work(1, 20_000_000));
    let per_iter = t.elapsed().as_secs_f64() / 2e7;
    let (iters10, iters1) = ((10e-6 / per_iter) as u64, (1e-6 / per_iter) as u64);
    println!("Calibration: {:.2} ns per mix64 iteration → {iters10} iterations ≈ 10 µs, {iters1} ≈ 1 µs.\n", per_iter * 1e9);
    println!("| task | workers | wall ms | speedup | tasks/s (M) | steals | stolen % | failed steal attempts |");
    println!("|---|---|---|---|---|---|---|---|");
    for (label, iters) in [("10 µs", iters10), ("1 µs", iters1)] {
        let mut t1 = 0.0;
        for &workers in &[1usize, 2, 4, 8, 12, 16] {
            let best = (0..3).map(|_| run_pool(workers, 100_000, iters)).min_by(|a, b| a.wall.cmp(&b.wall)).unwrap();
            let wall = best.wall.as_secs_f64();
            if workers == 1 { t1 = wall; }
            println!("| {label} | {workers} | {:.1} | {:.1}× | {:.2} | {} | {:.1} % | {} |", wall * 1e3, t1 / wall, 1e5 / wall / 1e6, best.steals, best.steals as f64 / 1e3, best.failed_steals);
        }
    }
}

fn sched_demo() {
    use AllocationClass::*;
    use InjectionPoint::*;
    println!("\n### spike 2: checkpoint scheduler and allocation-class ledger (two-process toy, nothing measured)\n");
    let show = |title: &str, script: Script, seed: u64| {
        let v = script.validate().unwrap();
        let mut world = World::with_endpoint();
        let run = sched::run(&v, seed, &mut [sched::recipient(), sched::producer()], &mut world);
        match run {
            Run::Completed { trace } => println!("- {title} (seed {seed}): `{}` → `{}`; endpoint {:?}", trace.join(" → "), world.log.join("`, `"), world.endpoint.unwrap()),
            Run::Deadlock { trace, parked } => println!("- {title} (seed {seed}): **deadlock** after `{}`; parked: {}", trace.join(" → "), parked.iter().map(|p| format!("{} at #{} waiting for {:?}", p.process, p.checkpoint, p.pending)).collect::<Vec<_>>().join("; ")),
        }
    };
    show("claim racing with abandonment, script `afterClaim → beforeAbandon`", Script::new().sequence(&["afterClaim", "beforeAbandon"]), 1);
    show("same race, script `afterAbandon → beforeClaim`", Script::new().sequence(&["afterAbandon", "beforeClaim"]), 1);
    for seed in [1u64, 2, 3, 4, 5, 6] { show("unconstrained", Script::new(), seed); }
    show("acyclic script, impossible in program order: `afterClaim → beforeClaim`", Script::new().sequence(&["afterClaim", "beforeClaim"]), 1);
    println!("- cyclic script `a → b → c → a`: {:?}", Script::new().sequence(&["a", "b", "c"]).order("c", "a").validate().err().unwrap());
    let mut l = Ledger::with_governor(Governor::new(BeforeCompoundAcceptance, Admission, 1));
    let r = l.spawn_child(|_, _| Ok(()));
    println!("- X-27.6.10-01 (fail admission allocation before compound acceptance): spawn → {r:?}; footprint {:?}; attempts {:?}", l.footprint, l.attempts);
    let mut l = Ledger::with_governor(Governor::new(AfterChildAcceptance, Application, 1));
    let r = l.spawn_child(|_, _| Ok(()));
    println!("- X-27.6.10-02 (fail application allocation after child acceptance): spawn → {r:?}; child {:?}; footprint {:?}", l.children[0], l.footprint);
}
