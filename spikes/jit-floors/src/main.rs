//! Spike `jit-floors` (the engine plan's step J0, D163; slice WS-J0A): what the operations an
//! interpreter step pays for cost when compiled code does them directly, on the release machine,
//! so that J0's headroom table has measured floors beside the interpreter's measured costs.
//!
//! Each kernel runs `N` iterations of one operation in a loop whose own cost is measured apart
//! (`loop`) and subtracted; `black_box` keeps every operand live. Std only, one thread. Run:
//! `cargo run --release -- [--rounds R] [--n N]`; prints one line per kernel: the median and the
//! range of `R` rounds, ns per iteration, and the median over the loop.
//!
//! The kernels (the model, fixed before the first run):
//! - `loop`: the counted loop alone, one `black_box` of the index.
//! - `send`: a monomorphic inline cache's compare and a direct call — load the receiver's class
//!   index from its header word, compare it with the site's cached class, branch (predicted taken)
//!   to a direct call of a non-inlined callee, which pushes a frame of three words (receiver,
//!   method, return pc) onto a frame stack in memory, reads its argument, pops the frame and
//!   returns the receiver — the shape of `x := i yourself` compiled.
//! - `poll`: one relaxed load of an attention word and a branch never taken.
//! - `alloc2`, `alloc16`: a bump allocation of an object of 2 and of 16 slots into a nursery
//!   buffer — the limit compare, two header words and the slots filled with nil — whose address
//!   is kept; the buffer wraps (one branch rarely taken).
//! - `ivar`: a load of slot 1 of an object through its address (the access itself, no check).
//! - `ivar+check`: the same with ADR-002's check in its binary per-operation layout (the
//!   authority-barrier spike's variant i): load H1, test the value and runtime tags, probe the
//!   read set `rd[tag & 15]`, compare, branch.

use std::hint::black_box;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

const NIL: u64 = 0x10;

#[repr(C)]
struct Object {
    h0: u64,
    h1: u64,
    slots: [u64; 2],
}

struct Frames {
    words: Vec<u64>,
    top: usize,
}

#[inline(never)]
fn callee(frames: &mut Frames, receiver: u64, method: u64, ret: u64, arg: u64) -> u64 {
    let t = frames.top;
    frames.words[t] = receiver;
    frames.words[t + 1] = method;
    frames.words[t + 2] = ret;
    frames.top = t + 3;
    let a = black_box(arg);
    frames.top -= 3;
    let _ = a;
    frames.words[t]
}

fn time(n: u64, mut body: impl FnMut(u64)) -> f64 {
    let t0 = Instant::now();
    for i in 0..n {
        body(i);
    }
    t0.elapsed().as_nanos() as f64 / n as f64
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    v[v.len() / 2]
}

/// The kernels' state: the receiver, the frame stack, the attention word, the nursery.
struct State {
    receiver: Box<Object>,
    frames: Frames,
    attention: AtomicU32,
    nursery: Vec<u64>,
    bump: usize,
    rd: [u32; 16],
}

const KERNELS: [&str; 7] = [
    "loop",
    "send",
    "poll",
    "alloc2",
    "alloc16",
    "ivar",
    "ivar+check",
];

fn alloc(st: &mut State, n: u64, slots: usize) -> f64 {
    let len = st.nursery.len();
    let (nursery, bump) = (&mut st.nursery, &mut st.bump);
    time(n, |_| {
        let size = 2 + slots;
        if *bump + size > len {
            *bump = 0;
        }
        let at = *bump;
        *bump += size;
        nursery[at] = (7 << 32) | slots as u64;
        nursery[at + 1] = 42 << 32;
        for word in &mut nursery[at + 2..at + 2 + slots] {
            *word = NIL;
        }
        black_box(&nursery[at]);
    })
}

fn kernel(k: usize, st: &mut State, n: u64) -> f64 {
    match KERNELS[k] {
        "loop" => time(n, |i| {
            black_box(i);
        }),
        "send" => {
            let cached_class = 7u64;
            let receiver_addr = &*st.receiver as *const Object as u64;
            let (receiver, frames) = (&st.receiver, &mut st.frames);
            time(n, |i| {
                let recv = black_box(&**receiver);
                let class = black_box(recv.h0) >> 32;
                let sink = if class == cached_class {
                    callee(frames, receiver_addr, 0xABC, i, i)
                } else {
                    black_box(0)
                };
                black_box(sink);
            })
        }
        "poll" => {
            let attention = &st.attention;
            time(n, |i| {
                if black_box(attention).load(Ordering::Relaxed) != 0 {
                    black_box(i);
                }
                black_box(i);
            })
        }
        "alloc2" => alloc(st, n, 2),
        "alloc16" => alloc(st, n, 16),
        "ivar" => {
            let receiver = &st.receiver;
            time(n, |_| {
                let o = black_box(&**receiver);
                black_box(o.slots[1]);
            })
        }
        "ivar+check" => {
            let (receiver, rd) = (&st.receiver, &st.rd);
            let mut faults = 0u64;
            let r = time(n, |_| {
                let o = black_box(&**receiver);
                let tag = (o.h1 >> 32) as u32;
                if tag == 1 || tag == 0 || black_box(rd)[(tag & 15) as usize] != tag {
                    faults += 1;
                }
                black_box(o.slots[1]);
            });
            black_box(faults);
            r
        }
        _ => unreachable!(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |name: &str, default: u64| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let rounds = opt("--rounds", 21) as usize;
    let n = opt("--n", 50_000_000);
    let mut st = State {
        receiver: Box::new(Object {
            h0: 7 << 32,
            h1: 42 << 32,
            slots: [NIL, 5],
        }),
        frames: Frames {
            words: vec![0; 1024],
            top: 0,
        },
        attention: AtomicU32::new(0),
        nursery: vec![0; 1 << 20],
        bump: 0,
        rd: {
            let mut t = [0u32; 16];
            t[42 & 15] = 42;
            t
        },
    };
    // A warm-up of every kernel, then the rounds, every kernel once a round in order.
    for k in 0..KERNELS.len() {
        kernel(k, &mut st, n / 10);
    }
    let mut results: Vec<Vec<f64>> = vec![Vec::new(); KERNELS.len()];
    for _ in 0..rounds {
        for (k, result) in results.iter_mut().enumerate() {
            result.push(kernel(k, &mut st, n));
        }
    }
    let loop_median = median(&mut results[0].clone());
    println!("| kernel | ns per iteration, median | range | over `loop` |");
    println!("|---|---:|---:|---:|");
    for (k, mut v) in results.into_iter().enumerate() {
        let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = v.iter().cloned().fold(0.0, f64::max);
        let m = median(&mut v);
        println!(
            "| `{}` | {m:.3} | {lo:.3}–{hi:.3} | {:+.3} |",
            KERNELS[k],
            m - loop_median
        );
    }
    println!("rounds {rounds}, n {n}");
}
