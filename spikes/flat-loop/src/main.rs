//! Benchmark driver for the spike: `cargo run --release`. Prints steps/second for a send-heavy
//! loop and the cost of a one-million-deep recursion (frame vector growth = "segment" cost).
use flat_loop::{Frame, Op::*, Process, Program, Sel, Value, Value::*};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    println!("size_of: Value={} Frame={} Op={}", size_of::<Value>(), size_of::<Frame>(), size_of::<flat_loop::Op>());
    let mut prog = Program::default();
    // inc: i   ^ i + 1
    let inc = prog.method("inc:", 1, 1, vec![PushTemp(0), PushLit(Int(1)), Send(Sel::Add, 1), Return]);
    // loop: n   | i | i := 0. [i < n] whileTrue: [i := self inc: i]. ^ i
    let lp = prog.method("loop:", 1, 2, vec![PushLit(Int(0)), StoreTemp(1), PushTemp(1), PushTemp(0), Send(Sel::Lt, 1), JumpIfFalse(5),
        PushSelf, PushTemp(1), Send(Sel::User(inc), 1), StoreTemp(1), Jump(-9), PushTemp(1), Return]);
    // rec: n   n = 0 ifTrue: [^ 0]. ^ (self rec: n - 1) + 1
    let rec = prog.method("rec:", 1, 1, vec![PushTemp(0), PushLit(Int(0)), Send(Sel::Eq, 1), JumpIfFalse(2), PushLit(Int(0)), Return,
        PushSelf, PushTemp(0), PushLit(Int(1)), Send(Sel::Sub, 1), Send(Sel::User(2), 1), PushLit(Int(1)), Send(Sel::Add, 1), Return]);
    let prog = Arc::new(prog);

    let n = 10_000_000i64;
    let mut p = Process::spawn(1, prog.clone(), lp, Nil, &[Int(n)]);
    let t = Instant::now();
    let r = p.run();
    let dt = t.elapsed().as_secs_f64();
    println!("send-heavy loop: {r:?} after {} steps in {dt:.3}s -> {:.1} M steps/s, {:.1} M iterations/s (1 real send + 2 primitive sends each)",
        p.steps, p.steps as f64 / dt / 1e6, n as f64 / dt / 1e6);

    let depth = 1_000_000i64;
    for reserve in [false, true] {
        let mut p = Process::spawn(2, prog.clone(), rec, Nil, &[Int(depth)]);
        if reserve { p.frames.reserve(depth as usize + 1); p.stack.reserve(4 * depth as usize); }
        let t = Instant::now();
        let r = p.run();
        let dt = t.elapsed().as_secs_f64();
        println!("recursion depth {depth} (pre-reserved: {reserve}): {r:?} after {} steps in {dt:.3}s -> {:.1} M steps/s (frames cap {} = {} MB)",
            p.steps, p.steps as f64 / dt / 1e6, p.frames.capacity(), p.frames.capacity() * size_of::<Frame>() / (1 << 20));
    }
}
