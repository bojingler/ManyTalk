//! Work stealing: a Chase–Lev deque per worker (Lê, Pop, Cohen, Nardelli 2013, the C11 version)
//! plus a global injection queue, and the "independent futures" micro-benchmark.
//!
//! Buffers are fixed-size (`CAPACITY` tasks); an owner whose deque is full pushes to the injection
//! queue instead, so no buffer ever has to be reclaimed. `push`/`pop` are owner-only by
//! convention — the real `mt-sched` will split the type into `Worker` and `Stealer` handles.
use crate::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering::*, fence};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const CAPACITY: usize = 1 << 17;

pub struct Deque { top: AtomicIsize, bottom: AtomicIsize, buf: Box<[AtomicU64]> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steal { Empty, Retry, Success(u64) }

impl Default for Deque { fn default() -> Deque { Deque::new() } }
impl Deque {
    pub fn new() -> Deque {
        Deque { top: AtomicIsize::new(0), bottom: AtomicIsize::new(0), buf: (0..CAPACITY).map(|_| AtomicU64::new(0)).collect() }
    }
    #[inline] fn at(&self, i: isize) -> &AtomicU64 { &self.buf[(i as usize) & (CAPACITY - 1)] }
    /// Owner only. `Err(task)` when the buffer is full.
    pub fn push(&self, task: u64) -> Result<(), u64> {
        let b = self.bottom.load(Relaxed);
        let t = self.top.load(Acquire);
        if b - t >= CAPACITY as isize { return Err(task); }
        self.at(b).store(task, Relaxed);
        self.bottom.store(b + 1, Release);
        Ok(())
    }
    /// Owner only: LIFO end.
    pub fn pop(&self) -> Option<u64> {
        let b = self.bottom.load(Relaxed) - 1;
        self.bottom.store(b, Relaxed);
        fence(SeqCst);
        let t = self.top.load(Relaxed);
        if t > b { self.bottom.store(b + 1, Relaxed); return None; }
        let task = self.at(b).load(Relaxed);
        if t == b {
            // last element: race the thieves for it
            let won = self.top.compare_exchange(t, t + 1, SeqCst, Relaxed).is_ok();
            self.bottom.store(b + 1, Relaxed);
            return won.then_some(task);
        }
        Some(task)
    }
    /// Any thread: FIFO end.
    pub fn steal(&self) -> Steal {
        let t = self.top.load(Acquire);
        fence(SeqCst);
        let b = self.bottom.load(Acquire);
        if t >= b { return Steal::Empty; }
        let task = self.at(t).load(Relaxed);
        if self.top.compare_exchange(t, t + 1, SeqCst, Relaxed).is_err() { return Steal::Retry; }
        Steal::Success(task)
    }
}

/// The global injection queue for tasks spawned from outside the pool (and overflow).
#[derive(Default)]
pub struct Injector(Mutex<VecDeque<u64>>);
impl Injector {
    pub fn push(&self, task: u64) { self.0.lock().unwrap().push_back(task) }
    pub fn pop(&self) -> Option<u64> { self.0.lock().unwrap().pop_front() }
}

/// CPU-bound task body: `iters` rounds of mix64 (calibrated to ~10 µs by the benchmark).
#[inline(never)]
pub fn work(task: u64, iters: u64) -> u64 {
    let mut x = task;
    for _ in 0..iters { x = mix64(x); }
    x
}

#[derive(Clone, Debug, Default)]
pub struct PoolStats {
    pub wall: Duration,
    pub tasks: u64,
    pub steals: u64,
    pub failed_steals: u64,
    pub injected: u64,
    pub per_worker: Vec<u64>,
    pub checksum: u64,
}

/// `tasks` independent tasks of `iters` work each, all spawned by worker 0 at the start; the
/// pool runs until every task has executed exactly once.
pub fn run_pool(workers: usize, tasks: u64, iters: u64) -> PoolStats {
    let deques: Vec<Arc<Deque>> = (0..workers).map(|_| Arc::new(Deque::new())).collect();
    let injector = Arc::new(Injector::default());
    let remaining = Arc::new(AtomicU64::new(tasks));
    let started = Instant::now();
    let results: Vec<(u64, u64, u64, u64, u64)> = thread::scope(|s| {
        let hs: Vec<_> = (0..workers).map(|me| {
            let (deques, injector, remaining) = (deques.clone(), injector.clone(), remaining.clone());
            s.spawn(move || {
                let mine = &deques[me];
                let mut rng = Rng(me as u64 + 7);
                let (mut done, mut steals, mut failed, mut injected, mut sum) = (0u64, 0u64, 0u64, 0u64, 0u64);
                let run = |t: u64, sum: &mut u64| { *sum = sum.wrapping_add(work(t, iters)); remaining.fetch_sub(1, AcqRel); };
                if me == 0 {
                    for t in 0..tasks { if let Err(t) = mine.push(t) { injector.push(t); injected += 1; } }
                }
                loop {
                    if let Some(t) = mine.pop() { run(t, &mut sum); done += 1; continue; }
                    let mut found = None;
                    for _ in 0..2 * workers {
                        let v = rng.below(workers as u64) as usize;
                        if v == me { continue; }
                        match deques[v].steal() {
                            Steal::Success(t) => { found = Some(t); break; }
                            _ => failed += 1,
                        }
                    }
                    if let Some(t) = found { steals += 1; run(t, &mut sum); done += 1; continue; }
                    if let Some(t) = injector.pop() { run(t, &mut sum); done += 1; continue; }
                    if remaining.load(Acquire) == 0 { break; }
                    std::hint::spin_loop();
                }
                (done, steals, failed, injected, sum)
            })
        }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let wall = started.elapsed();
    let total: u64 = results.iter().map(|r| r.0).sum();
    assert_eq!(total, tasks, "every task runs exactly once");
    PoolStats {
        wall, tasks,
        steals: results.iter().map(|r| r.1).sum(),
        failed_steals: results.iter().map(|r| r.2).sum(),
        injected: results.iter().map(|r| r.3).sum(),
        per_worker: results.iter().map(|r| r.0).collect(),
        checksum: results.iter().fold(0u64, |a, r| a.wrapping_add(r.4)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_and_three_thieves_see_every_item_exactly_once() {
        let d = Arc::new(Deque::new());
        let n = 400_000u64;
        let (owner_sum, owner_count, thief): (u64, u64, Vec<(u64, u64)>) = thread::scope(|s| {
            let thieves: Vec<_> = (0..3).map(|_| {
                let d = d.clone();
                s.spawn(move || {
                    let (mut sum, mut count, mut empties) = (0u64, 0u64, 0u32);
                    loop {
                        match d.steal() {
                            Steal::Success(t) => { sum += t; count += 1; empties = 0; }
                            Steal::Retry => {}
                            Steal::Empty => { empties += 1; if empties > 1_000_000 { break; } }
                        }
                    }
                    (sum, count)
                })
            }).collect();
            let (mut sum, mut count) = (0u64, 0u64);
            for t in 1..=n {
                while d.push(t).is_err() { if let Some(x) = d.pop() { sum += x; count += 1; } }
                if t % 3 == 0 && let Some(x) = d.pop() { sum += x; count += 1; }
            }
            while let Some(x) = d.pop() { sum += x; count += 1; }
            (sum, count, thieves.into_iter().map(|h| h.join().unwrap()).collect())
        });
        let total_count = owner_count + thief.iter().map(|t| t.1).sum::<u64>();
        let total_sum = owner_sum + thief.iter().map(|t| t.0).sum::<u64>();
        assert_eq!(total_count, n);
        assert_eq!(total_sum, n * (n + 1) / 2);
    }

    #[test]
    fn pool_runs_every_task_once_on_one_and_eight_workers() {
        let a = run_pool(1, 5_000, 50);
        let b = run_pool(8, 5_000, 50);
        assert_eq!(a.tasks, 5_000);
        assert_eq!(a.checksum, b.checksum);
        assert!(b.steals > 0 && b.per_worker.iter().filter(|&&n| n > 0).count() > 1);
    }

    #[test]
    fn a_full_deque_refuses_the_push_so_the_owner_can_inject() {
        let d = Deque::new();
        for t in 0..CAPACITY as u64 { assert_eq!(d.push(t), Ok(())); }
        assert_eq!(d.push(7), Err(7));
        assert_eq!(d.steal(), Steal::Success(0));
        assert_eq!(d.push(7), Ok(()));
        assert_eq!(d.pop(), Some(7));
    }
}
