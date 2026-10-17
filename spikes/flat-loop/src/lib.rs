//! Pre-M1 spike for ADR-003 "Continuation": a FLAT interpreter loop over heap-allocated frames.
//! Throwaway code; findings are in RESULTS.md. The one rule under test: no native (Rust) frame
//! lives across a logical suspension point. Primitives that re-enter interpreted code push frames
//! and return to the loop; `Process::step` executes exactly one bytecode or one transition of a
//! native continuation frame, so a driver may park a process between any two steps and resume it
//! on another thread.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Symbol pushed on the trace by the collect: primitive's RuntimeCleanup hook (then the partial count).
pub const ABORTED: u32 = 0xA0;

/// ADR-003 `ContextRef`: one incarnation of one frame slot of one process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRef { pub pid: u32, pub index: u32, pub generation: u32 }

/// A closure: block method plus the defining (outer) frame and the home method frame (for `^`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockRef { pub method: u16, pub outer: FrameRef, pub home: FrameRef }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value { Nil, True, False, Int(i64), Sym(u32), Array(u32), Block(BlockRef) }

/// Selectors. Built-ins dispatch on receiver kind; `User(id)` is a statically linked method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sel { Add, Sub, Mul, Lt, Eq, Value0, Value1, Collect, Ensure, OnDo, Signal, PerformWith, Log, Yield, User(u16) }

/// `Return` is the local return of the current frame (method `^` and block fall-off alike);
/// `NonLocalReturn` is `^` inside a block. Jump offsets are relative to the next instruction.
#[derive(Clone, Copy, Debug)]
pub enum Op { PushLit(Value), PushTemp(u8), StoreTemp(u8), PushOuter(u8, u8), PushSelf, PushBlock(u16), Send(Sel, u8), Return, NonLocalReturn, Jump(i16), JumpIfFalse(i16), Pop }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker { None, Unwind, Handler, RuntimeCleanup }

/// What an unwind completes once every intervening cleanup has run. Stored INSIDE the ensure:
/// frame whose cleanup is running, so the unwind itself needs no native state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending { Return { home: FrameRef, value: Value }, Signal { handler: FrameRef, value: Value }, Terminate }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Start, Body, After, Unwinding(Pending) }

/// State of a native continuation frame: "the rest of the primitive's work".
/// collect: keeps its partial results in its own operand slots, so the state is tiny.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Native { Collect { array: u32, block: Value }, Ensure(Phase), Handler(Phase) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Method(u16), Block(u16, FrameRef), Native(Native) }

/// Frame record. Temps and operands live in the process value stack from `base` (the receiver
/// slot is `base - 1`; args are the first temps, in place). The caller is always `index - 1`.
#[derive(Clone, Copy, Debug)]
pub struct Frame { pub kind: Kind, pub pc: u32, pub base: u32, pub generation: u32, pub receiver: Value, pub home: FrameRef, pub marker: Marker }

pub struct Method { pub name: &'static str, pub nargs: u8, pub ntemps: u8, pub code: Vec<Op> }

#[derive(Default)]
pub struct Program { pub methods: Vec<Method>, pub arrays: Vec<Vec<Value>> }

impl Program {
    pub fn method(&mut self, name: &'static str, nargs: u8, ntemps: u8, code: Vec<Op>) -> u16 {
        self.methods.push(Method { name, nargs, ntemps, code });
        (self.methods.len() - 1) as u16
    }
    pub fn array(&mut self, items: Vec<Value>) -> Value {
        self.arrays.push(items);
        Value::Array((self.arrays.len() - 1) as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VmError { CannotReturn, Cancelled, DoesNotUnderstand(Sel), WrongArity, Unhandled(u32), DeadContext, NotBoolean }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepResult { Continue, Yield, Done(Value), Error(VmError) }
use StepResult::{Continue, Done, Error};

/// A logical process: its whole continuation is `frames` + `stack` (+ `heap`), all plain data,
/// so the struct is `Send` and can be handed to another thread between two `step` calls.
pub struct Process {
    pub pid: u32,
    prog: Arc<Program>,
    pub frames: Vec<Frame>,
    pub stack: Vec<Value>,
    pub heap: Vec<Vec<Value>>,
    pub trace: Vec<Value>,
    cancel: Arc<AtomicBool>,
    mask: u32,
    generation: u32,
    pub steps: u64,
}

impl Process {
    pub fn spawn(pid: u32, prog: Arc<Program>, entry: u16, receiver: Value, args: &[Value]) -> Process {
        let mut p = Process { pid, heap: prog.arrays.clone(), prog, frames: Vec::new(), stack: vec![receiver], trace: Vec::new(), cancel: Arc::new(AtomicBool::new(false)), mask: 0, generation: 0, steps: 0 };
        p.stack.extend_from_slice(args);
        assert_eq!(p.push_frame(Kind::Method(entry), entry, receiver, None, Marker::None, args.len()), Continue);
        p
    }
    /// The `cancel.requested` word of ADR-003; set from anywhere, delivered at the next unmasked step.
    pub fn cancel_handle(&self) -> Arc<AtomicBool> { self.cancel.clone() }
    /// True while a block invoked by the native collect: primitive is executing (test hook).
    pub fn in_callback(&self) -> bool {
        self.frames.iter().any(|f| matches!(f.kind, Kind::Native(Native::Collect { .. }))) && matches!(self.frames.last().map(|f| f.kind), Some(Kind::Block(..)))
    }
    pub fn run(&mut self) -> StepResult {
        loop { match self.step() { Continue => {} r => return r } }
    }

    /// One bytecode, or one transition of the native continuation frame on top.
    pub fn step(&mut self) -> StepResult {
        self.steps += 1;
        if self.mask == 0 && self.cancel.load(Relaxed) {
            self.cancel.store(false, Relaxed);
            return self.unwind(Pending::Terminate);
        }
        let Some(fi) = self.frames.len().checked_sub(1) else { return Done(self.stack.first().copied().unwrap_or(Value::Nil)) };
        let top = &mut self.frames[fi];
        let m = match top.kind { Kind::Method(m) | Kind::Block(m, _) => m, Kind::Native(n) => return self.step_native(n) };
        let op = self.prog.methods[m as usize].code[top.pc as usize];
        top.pc += 1;
        let base = top.base as usize;
        match op {
            Op::PushLit(v) => self.stack.push(v),
            Op::PushTemp(i) => self.stack.push(self.stack[base + i as usize]),
            Op::StoreTemp(i) => self.stack[base + i as usize] = self.stack.pop().expect("operand"),
            Op::PushSelf => self.stack.push(top.receiver),
            Op::PushBlock(method) => {
                let outer = FrameRef { pid: self.pid, index: fi as u32, generation: top.generation };
                self.stack.push(Value::Block(BlockRef { method, outer, home: top.home }));
            }
            Op::PushOuter(depth, i) => return self.push_outer(depth, i),
            Op::Send(sel, n) => return self.send(sel, n as usize),
            Op::Return => { let v = self.stack.pop().expect("operand"); return self.ret(v); }
            Op::NonLocalReturn => {
                let (home, value) = (top.home, self.stack.pop().expect("operand"));
                return self.unwind(Pending::Return { home, value });
            }
            Op::Jump(d) => top.pc = (top.pc as i32 + d as i32) as u32,
            Op::JumpIfFalse(d) => match self.stack.pop() {
                Some(Value::False) => top.pc = (top.pc as i32 + d as i32) as u32,
                Some(Value::True) => {}
                _ => return Error(VmError::NotBoolean),
            },
            Op::Pop => { self.stack.pop(); }
        }
        Continue
    }

    /// Resume the native continuation frame on top. Every arm does bounded work and then either
    /// pushes a callee frame (callback) or pops itself with a result: never both, never recursion.
    fn step_native(&mut self, nat: Native) -> StepResult {
        let fi = self.frames.len() - 1;
        let base = self.frames[fi].base as usize; // stack[base] is the primitive's first argument
        match nat {
            Native::Collect { array, block } => {
                let done = self.stack.len() - base - 1; // results collected so far = operand count
                match self.heap[array as usize].get(done) {
                    Some(&elem) => self.invoke(block, &[elem]),
                    None => {
                        let results = self.stack.split_off(base + 1);
                        self.heap.push(results);
                        self.ret(Value::Array((self.heap.len() - 1) as u32))
                    }
                }
            }
            Native::Ensure(phase) => match phase {
                Phase::Start => { self.set_phase(fi, Phase::Body); let body = self.frames[fi].receiver; self.invoke(body, &[]) }
                Phase::Body => { self.set_phase(fi, Phase::After); self.mask += 1; let cleanup = self.stack[base]; self.invoke(cleanup, &[]) }
                Phase::After => { let v = self.stack[base + 1]; self.ret(v) } // body result sits below the cleanup's
                Phase::Unwinding(p) => { self.pop_frame(); self.unwind(p) }   // cleanup done: continue the unwind
            },
            Native::Handler(phase) => match phase {
                Phase::Start => { self.set_phase(fi, Phase::Body); let body = self.frames[fi].receiver; self.invoke(body, &[]) }
                _ => { let v = *self.stack.last().expect("operand"); self.ret(v) } // body or handler block finished
            },
        }
    }

    fn send(&mut self, sel: Sel, n: usize) -> StepResult {
        use Value::*;
        let rslot = self.stack.len() - n - 1;
        let recv = self.stack[rslot];
        let dnu = Error(VmError::DoesNotUnderstand(sel));
        match (sel, recv) {
            (Sel::Add | Sel::Sub | Sel::Mul | Sel::Lt, Int(a)) => {
                let Int(b) = self.stack[rslot + 1] else { return dnu };
                let v = match sel { Sel::Add => Int(a.wrapping_add(b)), Sel::Sub => Int(a.wrapping_sub(b)), Sel::Mul => Int(a.wrapping_mul(b)), _ => bool_value(a < b) };
                self.stack.truncate(rslot);
                self.stack.push(v);
            }
            (Sel::Eq, _) => { let v = bool_value(recv == self.stack[rslot + 1]); self.stack.truncate(rslot); self.stack.push(v); }
            (Sel::Value0 | Sel::Value1, Block(b)) => return self.push_block(b, n),
            (Sel::Collect, Array(array)) => return self.push_native(Native::Collect { array, block: self.stack[rslot + 1] }, Marker::RuntimeCleanup, n),
            (Sel::Ensure, Block(_)) => return self.push_native(Native::Ensure(Phase::Start), Marker::Unwind, n),
            (Sel::OnDo, Block(_)) => return self.push_native(Native::Handler(Phase::Start), Marker::Handler, n),
            (Sel::Signal, Sym(s)) => return self.signal(s),
            (Sel::PerformWith, _) => {
                // perform: is a flat re-dispatch: drop the selector argument and send again.
                let Sym(s) = self.stack.remove(rslot + 1) else { return dnu };
                return self.send(Sel::User(s as u16), n - 1);
            }
            (Sel::Log, _) => { let v = self.stack[rslot + 1]; self.trace.push(v); self.stack.truncate(rslot + 1); }
            (Sel::Yield, _) => return StepResult::Yield,
            (Sel::User(id), _) => return self.push_frame(Kind::Method(id), id, recv, None, Marker::None, n),
            _ => return dnu,
        }
        Continue
    }

    /// Unwind towards `p`'s target. Runs at most ONE cleanup per call: it arms the topmost pending
    /// ensure: frame with `Unwinding(p)`, pushes its cleanup block and returns to the loop; that
    /// frame re-issues `p` when the cleanup returns. RuntimeCleanup hooks run inline (native, bounded).
    fn unwind(&mut self, p: Pending) -> StepResult {
        let stop = match p {
            Pending::Return { home, .. } => if self.live(home) { home.index as usize } else { return Error(VmError::CannotReturn) },
            Pending::Signal { handler, value: Value::Sym(s) } => if self.live(handler) { handler.index as usize + 1 } else { return Error(VmError::Unhandled(s)) },
            Pending::Signal { .. } => unreachable!(),
            Pending::Terminate => 0,
        };
        for i in (stop..self.frames.len()).rev() {
            if let Kind::Native(Native::Ensure(Phase::Start | Phase::Body)) = self.frames[i].kind {
                self.drop_frames_to(i + 1);
                self.set_phase(i, Phase::Unwinding(p));
                self.mask += 1;
                let cleanup = self.stack[self.frames[i].base as usize];
                return self.invoke(cleanup, &[]);
            }
        }
        match p {
            Pending::Return { home, value } => { self.drop_frames_to(home.index as usize + 1); self.ret(value) }
            Pending::Terminate => { self.drop_frames_to(0); Error(VmError::Cancelled) }
            Pending::Signal { handler, value } => {
                let h = handler.index as usize;
                self.drop_frames_to(h + 1);
                self.set_phase(h, Phase::After);
                let block = self.stack[self.frames[h].base as usize + 1];
                self.invoke(block, &[value])
            }
        }
    }

    fn signal(&mut self, s: u32) -> StepResult {
        for i in (0..self.frames.len()).rev() {
            let f = &self.frames[i];
            if let Kind::Native(Native::Handler(Phase::Body)) = f.kind
                && self.stack[f.base as usize] == Value::Sym(s)
            {
                let handler = FrameRef { pid: self.pid, index: i as u32, generation: f.generation };
                return self.unwind(Pending::Signal { handler, value: Value::Sym(s) });
            }
        }
        Error(VmError::Unhandled(s))
    }

    fn live(&self, r: FrameRef) -> bool {
        r.pid == self.pid && self.frames.get(r.index as usize).is_some_and(|f| f.generation == r.generation)
    }

    fn push_frame(&mut self, kind: Kind, m: u16, receiver: Value, home: Option<FrameRef>, marker: Marker, n: usize) -> StepResult {
        let meth = &self.prog.methods[m as usize];
        if meth.nargs as usize != n { return Error(VmError::WrongArity); }
        let base = self.stack.len() - n;
        self.stack.resize(base + meth.ntemps as usize, Value::Nil);
        self.generation += 1;
        let me = FrameRef { pid: self.pid, index: self.frames.len() as u32, generation: self.generation };
        self.frames.push(Frame { kind, pc: 0, base: base as u32, generation: self.generation, receiver, home: home.unwrap_or(me), marker });
        Continue
    }

    fn push_block(&mut self, b: BlockRef, n: usize) -> StepResult {
        let receiver = if self.live(b.home) { self.frames[b.home.index as usize].receiver } else { Value::Nil };
        self.push_frame(Kind::Block(b.method, b.outer), b.method, receiver, Some(b.home), Marker::None, n)
    }

    /// Native code "calls" a block: push receiver + args, push the frame, return to the loop.
    fn invoke(&mut self, block: Value, args: &[Value]) -> StepResult {
        let Value::Block(b) = block else { return Error(VmError::DoesNotUnderstand(Sel::Value0)) };
        self.stack.push(block);
        self.stack.extend_from_slice(args);
        self.push_block(b, args.len())
    }

    fn push_native(&mut self, nat: Native, marker: Marker, n: usize) -> StepResult {
        let base = self.stack.len() - n;
        self.generation += 1;
        let me = FrameRef { pid: self.pid, index: self.frames.len() as u32, generation: self.generation };
        self.frames.push(Frame { kind: Kind::Native(nat), pc: 0, base: base as u32, generation: self.generation, receiver: self.stack[base - 1], home: me, marker });
        Continue
    }

    fn pop_frame(&mut self) -> Frame {
        let f = self.frames.pop().expect("frame");
        if let Kind::Native(Native::Ensure(Phase::After | Phase::Unwinding(_))) = f.kind { self.mask -= 1; }
        f
    }

    /// Pop frames down to `n`, innermost first, running RuntimeCleanup hooks with the frame's
    /// operand area still intact, and keeping the value stack in sync.
    fn drop_frames_to(&mut self, n: usize) {
        while self.frames.len() > n {
            let f = self.pop_frame();
            if let (Marker::RuntimeCleanup, Kind::Native(Native::Collect { .. })) = (f.marker, f.kind) {
                let partial = self.stack.len() - f.base as usize - 1;
                self.trace.extend([Value::Sym(ABORTED), Value::Int(partial as i64)]);
            }
            self.stack.truncate(f.base as usize - 1);
        }
    }

    /// Local return: pop the top frame and deliver `v` into its receiver slot.
    fn ret(&mut self, v: Value) -> StepResult {
        let f = self.pop_frame();
        self.stack.truncate(f.base as usize - 1);
        self.stack.push(v);
        if self.frames.is_empty() { Done(v) } else { Continue }
    }

    fn set_phase(&mut self, i: usize, ph: Phase) {
        self.frames[i].kind = match self.frames[i].kind {
            Kind::Native(Native::Ensure(_)) => Kind::Native(Native::Ensure(ph)),
            Kind::Native(Native::Handler(_)) => Kind::Native(Native::Handler(ph)),
            _ => unreachable!("phase on a non-native frame"),
        };
    }

    fn push_outer(&mut self, depth: u8, i: u8) -> StepResult {
        let mut f = &self.frames[self.frames.len() - 1];
        for _ in 0..depth {
            let Kind::Block(_, outer) = f.kind else { return Error(VmError::DeadContext) };
            if !self.live(outer) { return Error(VmError::DeadContext); }
            f = &self.frames[outer.index as usize];
        }
        let v = self.stack[f.base as usize + i as usize];
        self.stack.push(v);
        Continue
    }
}

fn bool_value(b: bool) -> Value { if b { Value::True } else { Value::False } }

#[cfg(test)]
mod tests {
    use super::*;
    use Op::*;
    use Value::*;

    const BOOM: u32 = 7;
    fn log(v: i64) -> Vec<Op> { vec![PushSelf, PushLit(Int(v)), Send(Sel::Log, 1), Pop] }
    fn cat(parts: &[&[Op]]) -> Vec<Op> { parts.concat() }
    fn ints(p: &Process, v: StepResult) -> Vec<i64> {
        let Done(Array(a)) = v else { panic!("not an array: {v:?}") };
        p.heap[a as usize].iter().map(|v| match *v { Int(i) => i, _ => panic!() }).collect()
    }
    fn trace(v: &[i64]) -> Vec<Value> { v.iter().map(|&i| Int(i)).collect() }

    /// (c): `^ [ #(1 2 3) collect: [:x | [x = 2 ifTrue: [^ 99]. self log: x. x * 10] ensure: [self log: 100 + x]] ] ensure: [self log: 1000]`
    fn prog_c() -> Arc<Program> {
        let mut p = Program::default();
        let arr = p.array(vec![Int(1), Int(2), Int(3)]);
        let inner = p.method("inner", 0, 0, vec![PushOuter(1, 0), PushLit(Int(2)), Send(Sel::Eq, 1), JumpIfFalse(2), PushLit(Int(99)), NonLocalReturn,
            PushSelf, PushOuter(1, 0), Send(Sel::Log, 1), Pop, PushOuter(1, 0), PushLit(Int(10)), Send(Sel::Mul, 1), Return]);
        let inner_cl = p.method("inner_cleanup", 0, 0, vec![PushSelf, PushLit(Int(100)), PushOuter(1, 0), Send(Sel::Add, 1), Send(Sel::Log, 1), Return]);
        let each = p.method("each", 1, 1, vec![PushBlock(inner), PushBlock(inner_cl), Send(Sel::Ensure, 1), Return]);
        let body = p.method("body", 0, 0, vec![PushLit(arr), PushBlock(each), Send(Sel::Collect, 1), Return]);
        let outer_cl = p.method("outer_cleanup", 0, 0, vec![PushSelf, PushLit(Int(1000)), Send(Sel::Log, 1), Return]);
        p.method("main", 0, 0, vec![PushBlock(body), PushBlock(outer_cl), Send(Sel::Ensure, 1), Return]);
        Arc::new(p)
    }
    const C_MAIN: u16 = 5;
    const C_INNER: u16 = 0;
    fn c_trace() -> Vec<Value> { vec![Int(1), Int(101), Int(102), Sym(ABORTED), Int(1), Int(1000)] }
    /// Step until the collect: callback for element 2 has started its (ensure:-protected) body block.
    fn park_in_element_2(p: &mut Process) {
        while !(p.trace.len() == 2 && p.in_callback() && matches!(p.frames.last().map(|f| f.kind), Some(Kind::Block(m, _)) if m == C_INNER)) {
            assert_eq!(p.step(), Continue);
        }
    }

    #[test]
    fn a_collect_primitive_calls_back_into_sending_block() {
        let mut p = Program::default();
        let arr = p.array(vec![Int(1), Int(2), Int(3)]);
        let double = p.method("double:", 1, 1, vec![PushTemp(0), PushLit(Int(2)), Send(Sel::Mul, 1), Return]);
        let blk = p.method("blk", 1, 1, vec![PushSelf, PushTemp(0), Send(Sel::User(double), 1), Return]);
        let main = p.method("main", 0, 0, vec![PushLit(arr), PushBlock(blk), Send(Sel::Collect, 1), Return]);
        let perform = p.method("perform", 0, 0, vec![PushSelf, PushLit(Sym(double as u32)), PushLit(Int(21)), Send(Sel::PerformWith, 2), Return]);
        let prog = Arc::new(p);
        let mut p = Process::spawn(1, prog.clone(), main, Nil, &[]);
        let r = p.run();
        assert_eq!(ints(&p, r), vec![2, 4, 6]);
        assert!(p.frames.is_empty() && p.stack.len() == 1, "stack must be back to the receiver slot");
        let mut p = Process::spawn(1, prog, perform, Nil, &[]);
        assert_eq!(p.run(), Done(Int(42)));
    }

    #[test]
    fn b_ensure_runs_on_normal_return_nlr_signal_and_cancel() {
        let mut p = Program::default();
        let cleanup = p.method("cleanup", 0, 0, vec![PushSelf, PushLit(Int(2)), Send(Sel::Log, 1), Return]);
        let body_normal = p.method("body_normal", 0, 0, cat(&[&log(1), &[PushLit(Int(10)), Return]]));
        let normal = p.method("normal", 0, 0, vec![PushBlock(body_normal), PushBlock(cleanup), Send(Sel::Ensure, 1), Return]);
        let body_nlr = p.method("body_nlr", 0, 0, cat(&[&log(1), &[PushLit(Int(20)), NonLocalReturn]]));
        let nlr = p.method("nlr", 0, 0, cat(&[&[PushBlock(body_nlr), PushBlock(cleanup), Send(Sel::Ensure, 1), Pop], &log(99), &[PushLit(Int(0)), Return]]));
        // nested: inner cleanup must run before outer one
        let inner = p.method("inner", 0, 0, vec![PushBlock(body_nlr), PushBlock(cleanup), Send(Sel::Ensure, 1), Return]);
        let cleanup3 = p.method("cleanup3", 0, 0, vec![PushSelf, PushLit(Int(3)), Send(Sel::Log, 1), Return]);
        let nested = p.method("nested", 0, 0, vec![PushBlock(inner), PushBlock(cleanup3), Send(Sel::Ensure, 1), Return]);
        // exception-like exit: [[#boom signal] ensure: [log 2]] on: #boom do: [:ex | log 3. 7]
        let raiser = p.method("raiser", 0, 0, vec![PushLit(Sym(BOOM)), Send(Sel::Signal, 0), Return]);
        let protected = p.method("protected", 0, 0, vec![PushBlock(raiser), PushBlock(cleanup), Send(Sel::Ensure, 1), Return]);
        let handler = p.method("handler", 1, 1, cat(&[&log(3), &[PushLit(Int(7)), Return]]));
        let exc = p.method("exc", 0, 0, vec![PushBlock(protected), PushLit(Sym(BOOM)), PushBlock(handler), Send(Sel::OnDo, 2), Return]);
        // cancellation: body yields, driver cancels; cleanup itself yields and a second cancel is masked
        let body_park = p.method("body_park", 0, 0, cat(&[&log(1), &[PushSelf, Send(Sel::Yield, 0), Pop], &log(99), &[Return]]));
        let cleanup_park = p.method("cleanup_park", 0, 0, cat(&[&log(2), &[PushSelf, Send(Sel::Yield, 0), Pop], &log(3), &[Return]]));
        let inner_c = p.method("inner_c", 0, 0, vec![PushBlock(body_park), PushBlock(cleanup_park), Send(Sel::Ensure, 1), Return]);
        let cleanup4 = p.method("cleanup4", 0, 0, vec![PushSelf, PushLit(Int(4)), Send(Sel::Log, 1), Return]);
        let cancel = p.method("cancel", 0, 0, vec![PushBlock(inner_c), PushBlock(cleanup4), Send(Sel::Ensure, 1), Return]);
        // cancellation skips Handler frames: [[self yield. log 99] ensure: [log 2]] on: #boom do: [:ex | log 3. 7]
        let protected_park = p.method("protected_park", 0, 0, vec![PushBlock(body_park), PushBlock(cleanup), Send(Sel::Ensure, 1), Return]);
        let cancel_h = p.method("cancel_h", 0, 0, vec![PushBlock(protected_park), PushLit(Sym(BOOM)), PushBlock(handler), Send(Sel::OnDo, 2), Return]);
        let prog = Arc::new(p);
        let run = |m: u16| { let mut p = Process::spawn(1, prog.clone(), m, Nil, &[]); let r = p.run(); (r, p) };
        let (r, p) = run(normal);
        assert_eq!((r, p.trace.clone()), (Done(Int(10)), trace(&[1, 2])));
        let (r, p) = run(nlr);
        assert_eq!((r, p.trace.clone()), (Done(Int(20)), trace(&[1, 2])));
        let (r, p) = run(nested);
        assert_eq!((r, p.trace.clone()), (Done(Int(20)), trace(&[1, 2, 3])));
        let (r, p) = run(exc);
        assert_eq!((r, p.trace.clone()), (Done(Int(7)), trace(&[2, 3])));
        let (r, mut p) = run(cancel);
        assert_eq!(r, StepResult::Yield);
        p.cancel_handle().store(true, Relaxed);
        assert_eq!(p.run(), StepResult::Yield, "parked inside the cleanup block");
        p.cancel_handle().store(true, Relaxed); // arrives while a cleanup runs: masked until it finishes
        assert_eq!(p.run(), Error(VmError::Cancelled));
        assert_eq!(p.trace, trace(&[1, 2, 3, 4]));
        assert!(p.frames.is_empty() && p.stack.is_empty());
        let (r, mut p) = run(cancel_h);
        assert_eq!(r, StepResult::Yield);
        p.cancel_handle().store(true, Relaxed);
        assert_eq!((p.run(), p.trace.clone()), (Error(VmError::Cancelled), trace(&[1, 2])));
    }

    #[test]
    fn c_non_local_return_through_collect_and_ensure_frames() {
        let prog = prog_c();
        let mut p = Process::spawn(1, prog.clone(), C_MAIN, Nil, &[]);
        assert_eq!(p.run(), Done(Int(99)));
        assert_eq!(p.trace, c_trace());
        assert_eq!(p.heap.len(), prog.arrays.len(), "partial collect: result must never materialise");
        assert!(p.frames.is_empty() && p.stack.len() == 1);
        // cancellation from outside while the collect: callback for element 2 is running takes the same route
        let mut p = Process::spawn(1, prog, C_MAIN, Nil, &[]);
        park_in_element_2(&mut p);
        p.cancel_handle().store(true, Relaxed);
        assert_eq!((p.run(), p.trace.clone()), (Error(VmError::Cancelled), c_trace()));
    }

    #[test]
    fn d_cannot_return_when_home_is_dead_or_foreign() {
        let mut p = Program::default();
        let blk = p.method("blk", 0, 0, vec![PushLit(Int(42)), NonLocalReturn]);
        let mk = p.method("mk", 0, 0, vec![PushBlock(blk), Return]);
        let dead = p.method("dead", 0, 0, vec![PushSelf, Send(Sel::User(mk), 0), Send(Sel::Value0, 0), Return]);
        let park = p.method("park", 0, 1, vec![PushBlock(blk), StoreTemp(0), PushSelf, Send(Sel::Yield, 0), Pop, PushTemp(0), Send(Sel::Value0, 0), Return]);
        let foreign = p.method("foreign:", 1, 1, vec![PushTemp(0), Send(Sel::Value0, 0), Return]);
        let prog = Arc::new(p);
        let mut p = Process::spawn(1, prog.clone(), dead, Nil, &[]);
        assert_eq!(p.run(), Error(VmError::CannotReturn));
        // home frame alive in process A, block invoked by process B
        let mut a = Process::spawn(1, prog.clone(), park, Nil, &[]);
        assert_eq!(a.run(), StepResult::Yield);
        let block = a.stack[a.frames[0].base as usize];
        let mut b = Process::spawn(2, prog, foreign, Nil, &[block]);
        assert_eq!(b.run(), Error(VmError::CannotReturn));
        assert_eq!(a.run(), Done(Int(42)), "the owner may still return through it");
    }

    #[test]
    fn e_round_robin_and_migration_mid_callback() {
        let prog = prog_c();
        let mut solo = Process::spawn(1, prog.clone(), C_MAIN, Nil, &[]);
        let solo_r = solo.run();
        let mut p1 = Process::spawn(1, prog.clone(), C_MAIN, Nil, &[]);
        let mut p2 = Process::spawn(2, prog.clone(), C_MAIN, Nil, &[]);
        let (mut r1, mut r2) = (None, None);
        while r1.is_none() || r2.is_none() {
            for (p, r) in [(&mut p1, &mut r1), (&mut p2, &mut r2)] {
                if r.is_none() && let out @ (Done(_) | Error(_)) = p.step() { *r = Some(out) }
            }
        }
        assert_eq!((r1, r2), (Some(solo_r), Some(solo_r)));
        assert_eq!((p1.trace.clone(), p2.trace.clone()), (solo.trace.clone(), solo.trace.clone()));
        assert_eq!(p1.steps, solo.steps);
        let mut p3 = Process::spawn(3, prog, C_MAIN, Nil, &[]);
        park_in_element_2(&mut p3);
        let (r3, p3) = std::thread::spawn(move || { let r = p3.run(); (r, p3) }).join().unwrap();
        assert_eq!((r3, p3.trace.clone(), p3.steps), (solo_r, solo.trace.clone(), solo.steps));
    }

    #[test]
    fn f_deep_recursion_uses_no_native_stack() {
        let mut p = Program::default();
        p.method("rec:", 1, 1, vec![PushTemp(0), PushLit(Int(0)), Send(Sel::Eq, 1), JumpIfFalse(2), PushLit(Int(0)), Return,
            PushSelf, PushTemp(0), PushLit(Int(1)), Send(Sel::Sub, 1), Send(Sel::User(0), 1), PushLit(Int(1)), Send(Sel::Add, 1), Return]);
        let prog = Arc::new(p);
        let t = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
            let mut p = Process::spawn(1, prog, 0, Nil, &[Int(100_000)]);
            (p.run(), p.frames.capacity())
        });
        let (r, cap) = t.unwrap().join().unwrap();
        assert_eq!(r, Done(Int(100_000)));
        assert!(cap > 100_000, "100 001 frames lived on the heap, not the 128 KB native stack");
    }
}
