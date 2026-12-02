//! The templates (ADR-036 A.5 as slice J1a builds it): one method's or block's bytecodes to arm64
//! code over the interpreter's frame record and value stack.
//!
//! **Registers.** `x19` the context ([`Ctx`]), `x20` the value stack's base, `x21` its top (the
//! next free slot), `x23` the top frame record, `x24` its temporaries (`&stack[frame.base]`),
//! `x26` the quantum's budget left, `x27` the worker's attention word's address. `x0`–`x17` are
//! scratch; `x18` is the platform's and never touched; `x22`, `x25` and `x28` are saved and left
//! for slice J1b. A helper call writes the value stack's length and the budget back first and
//! reloads every pinned register after (the stacks may have moved, B.10); no oop lives in a
//! register across a helper call or an exit (B.2).
//!
//! **Steps** (B.3). Each straight-line run's instructions are charged to `x26` at its end — before
//! a label, a branch, a helper call or a poll —, an exit's stub charging what ran before its
//! instruction; a poll charges its own instruction and tests the budget, and its exits give that
//! charge back (the interpreter executes the instruction, or yields before it). So at every exit
//! `Process.steps` counts what compiled code executed, as the interpreter counts.
//!
//! **Entry points** (B.1): `pc` 0, every backward jump's target, every poll's own `pc`
//! (`jumpBackward`, `sendSpecial`), and the `pc` after every send, after every instruction left to
//! the interpreter and after every conditional jump (where `mustBeBoolean`'s send comes back),
//! each with the operand depth the code's analysis gives there; [`super::Jit::run`] enters only
//! where the frame's stack holds exactly that depth.

use std::mem::offset_of;

use mt_bytecode::layout::method;
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::layout::{IMAGE_SHARED_TAG, context, global_binding};
use mt_core::{Format, Header0, Header1, Oop, Stack, Tag};
use mt_process::Frame;

use crate::a64::{Asm, Cond, Label, R, SP, bitmask_imm};
use crate::{
    Ctx, EXIT_BUDGET, EXIT_FATAL, EXIT_STEP_BOOL, EXIT_STEP_INSTR, EXIT_STEP_MISS, EXIT_STEP_POLL,
    EXIT_STEP_SEND, EXIT_STRESS, Helpers,
};

const CTX: R = R(19);
const SB: R = R(20);
const ST: R = R(21);
const FP: R = R(23);
const TB: R = R(24);
const BG: R = R(26);
const AT: R = R(27);
const T16: R = R(16);
const T17: R = R(17);
/// `locate`'s answer beside the H0 address: the bytes from H0 to the space's allocated top, so
/// that no compiled read or write of an object's words reaches past the words allocated, whatever
/// the word in hand (`checked_object`, `literal`).
const ROOM: R = R(11);

/// Bytes of header before an object's body (H0, H1; ADR-001).
const BODY: u32 = (mt_heap::HEADER_WORDS * 8) as u32;
/// `locate`'s shift and span (`mt-heap`'s): the space is `offset >> SPACE_SHIFT`, below
/// `SPACES_IN_SPAN`.
const SPACE_SHIFT: u32 = mt_heap::SPACE_SHIFT;
const SPACES_IN_SPAN: u32 = (mt_heap::LOCATE_SPAN >> mt_heap::SPACE_SHIFT) as u32;
/// A word's byte offset within its space.
const OFFSET_MASK: u64 = mt_heap::SPACE_STRIDE - 1;
/// H0's format kind and SIZE fields, from `mt-core`'s constants (the integrator's note: a header
/// change on either side changes the compiled check with it).
const FORMAT_SHIFT: u32 = Header0::FORMAT_SHIFT;
const FORMAT_WIDTH: u32 = Header0::FORMAT_MASK.count_ones();
const SIZE_SHIFT: u32 = Header0::SIZE_SHIFT;
const SIZE_WIDTH: u32 = Header0::SIZE_MASK.count_ones();
/// The format kinds whose body words are oops, as bits by kind (`Format::holds_oops`).
const OOP_KINDS: u64 = {
    let mut bits = 0u64;
    let mut k = 0;
    while k < Format::ALL.len() {
        if Format::ALL[k].holds_oops() {
            bits |= 1 << (Format::ALL[k] as u8);
        }
        k += 1;
    }
    bits
};
/// The authority caches' ways (ADR-002): a tag's way is its low bits.
const CACHE_WAYS: u64 = mt_authority::CACHE_WAYS as u64;
const _: () = assert!(CACHE_WAYS.is_power_of_two());
const _: () = assert!(
    Header0::FORMAT_MASK >> FORMAT_SHIFT == (1 << FORMAT_WIDTH) - 1,
    "the format kind is one contiguous field"
);

/// The value stack's header offsets (`mt_core::Stack<Oop>`).
const STACK_BASE: u32 = Stack::<Oop>::BASE_OFFSET as u32;
const STACK_LEN: u32 = Stack::<Oop>::LEN_OFFSET as u32;

macro_rules! ctx {
    ($f:ident) => {
        offset_of!(Ctx, $f) as u32
    };
}

macro_rules! frame {
    ($f:ident) => {
        offset_of!(Frame, $f) as u32
    };
}

/// What a method or block is, for its compilation.
#[derive(Clone, Copy, Debug)]
pub struct MethodInfo<'a> {
    /// The bytecodes.
    pub bytecodes: &'a [u8],
    /// Temporaries, arguments included (the frame's `num_temps`).
    pub num_temps: u16,
    /// Literals: the method's slots from `LITERALS_START` on.
    pub literals: usize,
}

/// Why a compilation was refused (the method runs interpreted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileError {
    /// The bytecodes did not decode.
    Undecodable,
    /// A branch's target is no instruction.
    Unresolved,
    /// The operand depths do not agree where paths meet, or an instruction takes more operands
    /// than there are: no verified method does this.
    Unverified,
    /// The region is full (A.4's flush is slice J1b's).
    RegionFull,
}

/// A compiled method's code, its offsets relative to its first byte.
pub(crate) struct Output {
    pub(crate) bytes: Vec<u8>,
    pub(crate) entries: Vec<OutEntry>,
    pub(crate) max_depth: u32,
}

/// An entry point of [`Output`]: the `pc`, the byte offsets of the entry and of the resumption
/// past its stress exit, the operand depth there.
pub(crate) struct OutEntry {
    pub(crate) pc: u32,
    pub(crate) entry: u32,
    pub(crate) resume: u32,
    pub(crate) depth: u32,
}

/// The trampoline: the C entry `enter(ctx, target)`, which saves the callee-saved registers,
/// loads the pinned ones and branches to `target`; and the exit compiled code branches to with
/// the cause in `x0`, which writes the value stack's length and the budget back and returns the
/// cause. Answers the code and the exit's byte offset.
pub(crate) fn trampoline() -> (Vec<u8>, usize) {
    let mut a = Asm::new();
    a.stp_pre(R(29), R(30), SP, -96);
    a.mov_sp(R(29), SP);
    a.stp(R(19), R(20), SP, 16);
    a.stp(R(21), R(22), SP, 32);
    a.stp(R(23), R(24), SP, 48);
    a.stp(R(25), R(26), SP, 64);
    a.stp(R(27), R(28), SP, 80);
    a.mov(CTX, R(0));
    reload(&mut a);
    a.br(R(1));
    let exit = a.pos() as usize * 4;
    write_back(&mut a);
    a.ldp(R(19), R(20), SP, 16);
    a.ldp(R(21), R(22), SP, 32);
    a.ldp(R(23), R(24), SP, 48);
    a.ldp(R(25), R(26), SP, 64);
    a.ldp(R(27), R(28), SP, 80);
    a.ldp_post(R(29), R(30), SP, 96);
    a.ret();
    a.finish().expect("the trampoline resolves");
    (a.bytes(), exit)
}

/// The pinned registers loaded from the context and the value stack's header (at entry, after
/// every helper call); clobbers `x9` and `x10`, never `x0`.
fn reload(a: &mut Asm) {
    a.ldr(R(9), CTX, ctx!(stack));
    a.ldr(SB, R(9), STACK_BASE);
    a.ldr(R(10), R(9), STACK_LEN);
    a.add_lsl(ST, SB, R(10), 3);
    a.ldr(FP, CTX, ctx!(frame_top));
    a.ldr(BG, CTX, ctx!(budget));
    a.ldr(AT, CTX, ctx!(attention));
    a.ldr_w(R(9), FP, frame!(base));
    a.add_lsl(TB, SB, R(9), 3);
}

/// The value stack's length and the budget written back (at an exit, before a helper call);
/// clobbers `x9` and `x10`, never `x0`.
fn write_back(a: &mut Asm) {
    a.ldr(R(9), CTX, ctx!(stack));
    a.sub(R(10), ST, SB);
    a.lsr_imm(R(10), R(10), 3);
    a.str(R(10), R(9), STACK_LEN);
    a.str(BG, CTX, ctx!(budget));
}

/// An exit's stub: what it charges (negative: gives back), the `pc` it leaves, its cause.
struct Stub {
    label: Label,
    pc: u32,
    cause: u32,
    charge: i32,
}

/// What each instruction does to the operand stack: operands it takes, operands it leaves.
fn stack_effect(ins: &Instruction) -> (u32, u32) {
    use Instruction as I;
    match *ins {
        I::PushReceiverVariable(_)
        | I::PushTemporary(_)
        | I::PushOuterTemporary { .. }
        | I::PushLiteral(_)
        | I::PushGlobal(_)
        | I::PushSelf
        | I::PushNil
        | I::PushTrue
        | I::PushFalse
        | I::PushThisContext => (0, 1),
        I::StoreReceiverVariable(_)
        | I::StoreTemporary(_)
        | I::StoreOuterTemporary { .. }
        | I::StoreGlobal(_) => (1, 1),
        I::PopStoreReceiverVariable(_)
        | I::PopStoreTemporary(_)
        | I::PopStoreOuterTemporary { .. }
        | I::PopStoreGlobal(_)
        | I::PopBindTemporary(_)
        | I::Pop
        | I::JumpIfTrue(_)
        | I::JumpIfFalse(_)
        | I::ReturnMethod
        | I::ReturnBlock
        | I::ReturnNonLocal => (1, 0),
        I::Dup => (1, 2),
        I::SendSpecial(_) => (2, 1),
        I::Send { arity, .. } | I::SuperSend { arity, .. } => (u32::from(arity) + 1, 1),
        I::CreateBlock { copied, .. } => (u32::from(copied), 1),
        I::Jump(_) | I::JumpBackward(_) => (0, 0),
    }
}

/// The successors of an instruction: `(fall through, jump target)`.
fn successors(ins: &Instruction, next: u32) -> (Option<u32>, Option<u32>) {
    use Instruction as I;
    match *ins {
        I::ReturnMethod | I::ReturnBlock | I::ReturnNonLocal => (None, None),
        I::Jump(d) => (None, Some(next + u32::from(d))),
        I::JumpBackward(d) => (None, next.checked_sub(u32::from(d))),
        I::JumpIfTrue(d) | I::JumpIfFalse(d) => (Some(next), Some(next + u32::from(d))),
        _ => (Some(next), None),
    }
}

/// The operand depth before each instruction (its index), `None` where no path from `pc` 0
/// reaches it; `Unverified` where depths disagree or an instruction would take operands that are
/// not there, `Unresolved` where a jump leaves the instructions.
fn depths(
    instrs: &[(u32, Instruction, u32)],
    index_of: &[Option<usize>],
) -> Result<(Vec<Option<u32>>, u32), CompileError> {
    let mut depth: Vec<Option<u32>> = vec![None; instrs.len()];
    let mut max = 0u32;
    let mut work = vec![(0usize, 0u32)];
    while let Some((i, d)) = work.pop() {
        match depth[i] {
            Some(old) if old == d => continue,
            Some(_) => return Err(CompileError::Unverified),
            None => depth[i] = Some(d),
        }
        let (_, ins, next) = instrs[i];
        let (takes, leaves) = stack_effect(&ins);
        if d < takes {
            return Err(CompileError::Unverified);
        }
        let after = d - takes + leaves;
        max = max.max(after).max(d);
        if matches!(ins, Instruction::JumpBackward(d) if next < u32::from(d)) {
            return Err(CompileError::Unresolved);
        }
        let (fall, jump) = successors(&ins, next);
        if let Some(t) = jump {
            let k = index_of
                .get(t as usize)
                .copied()
                .flatten()
                .ok_or(CompileError::Unresolved)?;
            work.push((k, after));
        }
        // Falling off the end is left to the interpreter (a stub).
        if let Some(k) = fall.and_then(|pc| index_of.get(pc as usize).copied().flatten()) {
            work.push((k, after));
        }
    }
    Ok((depth, max))
}

struct Cx {
    a: Asm,
    helpers: Helpers,
    exit: usize,
    stress: bool,
    pending: u32,
    stubs: Vec<Stub>,
    method_exit: Label,
    fatal: Label,
    /// The label of each `pc` that needs one (a jump's target or an entry point).
    labels: Vec<Option<Label>>,
    /// The resume label of each entry point under the stress.
    resume: Vec<Option<Label>>,
}

impl Cx {
    fn label_at(&mut self, pc: u32) -> Label {
        if let Some(l) = self.labels[pc as usize] {
            return l;
        }
        let l = self.a.label();
        self.labels[pc as usize] = Some(l);
        l
    }

    /// Charges the instructions run since the last charge.
    fn flush(&mut self) {
        charge(&mut self.a, self.pending);
        self.pending = 0;
    }

    fn stub(&mut self, pc: u32, cause: u32, charge: i32) -> Label {
        let label = self.a.label();
        self.stubs.push(Stub {
            label,
            pc,
            cause,
            charge,
        });
        label
    }

    /// A stub charging what ran before the instruction at `pc`, which the interpreter executes.
    fn step_stub(&mut self, pc: u32, cause: u32) -> Label {
        let charge = self.pending as i32;
        self.stub(pc, cause, charge)
    }

    fn ldr_any(&mut self, t: R, n: R, offset: u32) {
        if offset.is_multiple_of(8) && offset / 8 < 4096 {
            self.a.ldr(t, n, offset);
        } else {
            self.a.mov_imm(T17, u64::from(offset));
            self.a.add(T17, n, T17);
            self.a.ldr(t, T17, 0);
        }
    }

    fn str_any(&mut self, t: R, n: R, offset: u32) {
        if offset.is_multiple_of(8) && offset / 8 < 4096 {
            self.a.str(t, n, offset);
        } else {
            self.a.mov_imm(T17, u64::from(offset));
            self.a.add(T17, n, T17);
            self.a.str(t, T17, 0);
        }
    }

    fn cmp_const(&mut self, n: R, value: u64, scratch: R) {
        if value < 4096 {
            self.a.cmp_imm(n, value as u32);
        } else {
            self.a.mov_imm(scratch, value);
            self.a.cmp(n, scratch);
        }
    }

    fn push(&mut self, r: R) {
        self.a.str_post(r, ST, 8);
    }

    /// `locate` (B.7): `out := the address of the H0 of the reference in `oop``, the two checks of
    /// the heap's `locate` (the span, the space's allocated part) to the fatal exit, and [`ROOM`]
    /// the bytes from that H0 to the space's allocated top; clobbers `t1` and `t2`.
    fn locate(&mut self, oop: R, out: R, t1: R, t2: R) {
        let fatal = self.fatal;
        let a = &mut self.a;
        a.ldr(t1, CTX, ctx!(space_base));
        a.sub(out, oop, t1);
        a.lsr_imm(t1, out, SPACE_SHIFT);
        a.cmp_imm(t1, SPACES_IN_SPAN);
        a.b_cond(Cond::Hs, fatal);
        a.and_imm(out, out, OFFSET_MASK);
        a.add_lsl(t2, CTX, t1, 4);
        a.ldr(t1, t2, ctx!(spaces) + 8);
        a.ldr(t2, t2, ctx!(spaces));
        a.ldr(t1, t1, 0);
        a.lsl_imm(t1, t1, 3);
        a.subs(ROOM, t1, out);
        a.b_cond(Cond::Ls, fatal);
        a.add(out, t2, out);
    }

    /// To `miss` unless the word at `offset` from the H0 [`locate`](Self::locate) answered lies
    /// below the space's allocated top: so a word in hand that is no object's start, its header
    /// claiming any size, still reads and writes only words allocated. Never taken for an object.
    fn within_room(&mut self, offset: u32, miss: Label) {
        self.cmp_const(ROOM, u64::from(offset), T17);
        self.a.b_cond(Cond::Ls, miss);
    }

    /// The object in `x0` as the interpreter's slot check (`slot_ok`) sees it: a reference, located
    /// (B.7), of a format whose body holds oops, without an overflow length, with more than
    /// `index` slots, and its words up to that slot below the space's allocated top (a word in hand
    /// that is no object's start reads nothing past it); anything else to `miss`. Leaves its H0's
    /// address in `x1` and H0 in `x2`; clobbers `x3` to `x5` and `x17`.
    fn checked_object(&mut self, index: u32, miss: Label) {
        let a = &mut self.a;
        a.tst_imm(R(0), Oop::TAG_MASK);
        a.b_cond(Cond::Ne, miss);
        a.cbz(R(0), miss);
        self.locate(R(0), R(1), R(2), R(3));
        let a = &mut self.a;
        a.ldr(R(2), R(1), 0);
        a.ubfx(R(3), R(2), FORMAT_SHIFT, FORMAT_WIDTH);
        a.mov_imm(R(4), OOP_KINDS);
        a.lsrv(R(4), R(4), R(3));
        // `tst` and `b.cond` rather than `tbz`: a stub at the method's end may lie beyond `tbz`'s
        // 32 KiB.
        a.tst_imm(R(4), 1);
        a.b_cond(Cond::Eq, miss);
        a.tst_imm(R(2), Header0::OVERFLOW_LENGTH);
        a.b_cond(Cond::Ne, miss);
        a.ubfx(R(3), R(2), SIZE_SHIFT, SIZE_WIDTH);
        self.cmp_const(R(3), u64::from(index), R(5));
        self.a.b_cond(Cond::Ls, miss);
        self.within_room(BODY + 8 * index, miss);
    }

    /// The H1 tag of the object whose H0 is at `x1`, into `x5`.
    fn tag(&mut self) {
        self.a.ldr(R(5), R(1), 8);
        self.a.lsr_imm(R(5), R(5), Header1::TAG_SHIFT);
    }

    /// ADR-002's dispatch inline (B.4) on slot `n` of the object in `x0`: [`checked_object`]'s
    /// checks, then the tag — tag 1 (completed values) read plainly and never written, tag 0 (the
    /// runtime's), region 0 (shared, the versioned protocol) to `miss` — and the process's tag set
    /// for the operation, two loads and a compare, its miss to `miss` too: the interpreter
    /// executes the instruction again and refills (refill-then-re-execute). Reads the slot into
    /// `x8`, or stores `x10` through the store site's helper.
    fn barrier(&mut self, n: u32, write: bool, miss: Label) {
        self.checked_object(n, miss);
        self.tag();
        let a = &mut self.a;
        let ok = a.label();
        a.cmp_imm(R(5), Tag::VALUE.0);
        if write {
            a.b_cond(Cond::Eq, miss);
        } else {
            a.b_cond(Cond::Eq, ok);
        }
        a.cmp_imm(R(5), Tag::RUNTIME.0);
        a.b_cond(Cond::Eq, miss);
        a.cmp_imm(R(5), IMAGE_SHARED_TAG);
        a.b_cond(Cond::Eq, miss);
        if write {
            a.ldr(R(6), CTX, ctx!(cache_wr));
        } else {
            a.ldr(R(6), CTX, ctx!(cache_rd));
        }
        a.and_imm(R(7), R(5), CACHE_WAYS - 1);
        a.ldr_w_idx(R(7), R(6), R(7));
        a.cmp_w(R(7), R(5));
        a.b_cond(Cond::Ne, miss);
        a.bind(ok);
        let at = BODY + 8 * n;
        if write {
            self.emit_ref_store(R(10), R(1), at, miss);
        } else {
            self.ldr_any(R(8), R(1), at);
        }
    }

    /// `emit_ref_store` (B.5; ADR-030A T's name, ADR-033 B.9): a compiled store of the reference in
    /// `value` into the heap word at `object + offset` — the plain 64-bit store, then the store
    /// site's body, empty while the shipped site is the no-op (ADR-033 B.8). In the test builds
    /// that observe every store (`mt_heap::STORE_SITE_OBSERVED`: `barrier-verify`,
    /// `frozen-verify`) no store is emitted: a branch to `miss`, so that the interpreter executes
    /// the instruction and stores through `set_slot`, where the recorder and the guard see it.
    fn emit_ref_store(&mut self, value: R, object: R, offset: u32, miss: Label) {
        if mt_heap::STORE_SITE_OBSERVED {
            self.a.b(miss);
        } else {
            self.str_any(value, object, offset);
        }
    }

    /// The literal `n` of the frame's method into `x0` (`n` below the method's literals, checked
    /// at compile time; the frame's method checked again here as `rt_slot` checks it — a reference
    /// whose format holds oops, with the slot —, so that a frame of another object reads nothing
    /// past it); clobbers `x1` to `x5`.
    fn literal(&mut self, n: u32, miss: Label) {
        let index = method::LITERALS_START as u32 + n;
        self.a.ldr(R(0), FP, frame!(code));
        self.checked_object(index, miss);
        self.ldr_any(R(0), R(1), BODY + 8 * index);
    }

    /// A helper call: `x1`, `x2` hold its arguments; its answer in `x0`.
    fn call(&mut self, helper: usize) {
        write_back(&mut self.a);
        self.a.mov(R(0), CTX);
        self.a.mov_imm(T16, helper as u64);
        self.a.blr(T16);
        reload(&mut self.a);
    }

    /// The poll (B.3) at the instruction at `pc`, which it charges with what ran before it: the
    /// budget, the worker's attention word, then the process's mask depth and request word as
    /// `Cancellation::accept` reads them; its exits give the instruction's charge back.
    fn poll(&mut self, pc: u32) {
        let charge = self.pending + 1;
        self.pending = 0;
        let budget = self.stub(pc, EXIT_BUDGET, -1);
        let poll = self.stub(pc, EXIT_STEP_POLL, -1);
        let a = &mut self.a;
        if charge < 4096 {
            a.subs_imm(BG, BG, charge);
        } else {
            a.mov_imm(T17, u64::from(charge));
            a.subs(BG, BG, T17);
        }
        a.b_cond(Cond::Lt, budget);
        a.ldr_w(R(9), AT, 0);
        a.cbnz_w(R(9), poll);
        let ok = a.label();
        a.ldr(R(9), CTX, ctx!(mask_depth));
        a.ldr_w(R(9), R(9), 0);
        a.cbnz_w(R(9), ok);
        a.ldr(R(9), CTX, ctx!(request));
        a.ldrb(R(9), R(9), 0);
        a.cbnz_w(R(9), poll);
        a.bind(ok);
    }

    /// A SmallInteger or identity fast path of `sendSpecial` (A.5) on `x0` (the receiver) and
    /// `x1` (the argument), as the interpreter's `special_fast_path` computes it: the result in
    /// `x2`, every other case to `slow`.
    fn special_fast(&mut self, s: SpecialSelector, slow: Label) {
        use SpecialSelector as S;
        let a = &mut self.a;
        let ints = |a: &mut Asm| {
            a.tbz(R(0), 0, slow);
            a.tbz(R(1), 0, slow);
        };
        let boolean = |a: &mut Asm, c: Cond| {
            a.ldp(R(3), R(4), CTX, ctx!(true_object) as i32);
            a.csel(R(2), R(3), R(4), c);
        };
        // A SmallInteger `x5` tagged into `x2`, to `slow` when it does not fit 63 bits.
        let tag_checked = |a: &mut Asm| {
            a.lsl_imm(R(2), R(5), 1);
            a.asr_imm(R(7), R(2), 1);
            a.cmp(R(7), R(5));
            a.b_cond(Cond::Ne, slow);
            a.orr_imm(R(2), R(2), 1);
        };
        match s {
            S::Plus => {
                ints(a);
                a.sub_imm(R(2), R(0), 1);
                a.adds(R(2), R(2), R(1));
                a.b_cond(Cond::Vs, slow);
            }
            S::Minus => {
                ints(a);
                a.subs(R(2), R(0), R(1));
                a.b_cond(Cond::Vs, slow);
                a.orr_imm(R(2), R(2), 1);
            }
            S::Times => {
                ints(a);
                a.asr_imm(R(3), R(0), 1);
                a.sub_imm(R(4), R(1), 1);
                a.mul(R(2), R(3), R(4));
                a.smulh(R(5), R(3), R(4));
                a.asr_imm(R(6), R(2), 63);
                a.cmp(R(5), R(6));
                a.b_cond(Cond::Ne, slow);
                a.orr_imm(R(2), R(2), 1);
            }
            S::Divide => {
                ints(a);
                a.asr_imm(R(3), R(0), 1);
                a.asr_imm(R(4), R(1), 1);
                a.cbz(R(4), slow);
                a.sdiv(R(5), R(3), R(4));
                a.msub(R(6), R(5), R(4), R(3));
                a.cbnz(R(6), slow);
                tag_checked(a);
            }
            S::Modulo | S::IntegerDivide => {
                ints(a);
                a.asr_imm(R(3), R(0), 1);
                a.asr_imm(R(4), R(1), 1);
                a.cbz(R(4), slow);
                a.sdiv(R(5), R(3), R(4));
                a.msub(R(6), R(5), R(4), R(3));
                let done = a.label();
                a.cbz(R(6), done);
                a.eor(R(7), R(6), R(4));
                a.tbz(R(7), 63, done);
                if s == S::Modulo {
                    a.add(R(6), R(6), R(4));
                } else {
                    a.sub_imm(R(5), R(5), 1);
                }
                a.bind(done);
                if s == S::Modulo {
                    a.lsl_imm(R(2), R(6), 1);
                    a.orr_imm(R(2), R(2), 1);
                } else {
                    tag_checked(a);
                }
            }
            S::Less | S::Greater | S::LessOrEqual | S::GreaterOrEqual | S::Equal | S::NotEqual => {
                ints(a);
                a.cmp(R(0), R(1));
                let c = match s {
                    S::Less => Cond::Lt,
                    S::Greater => Cond::Gt,
                    S::LessOrEqual => Cond::Le,
                    S::GreaterOrEqual => Cond::Ge,
                    S::Equal => Cond::Eq,
                    _ => Cond::Ne,
                };
                boolean(a, c);
            }
            S::Identical | S::NotIdentical => {
                // Equal words are identical; two different immediates are not; anything with a
                // reference, the null word or a deferred one goes to the send.
                let same = a.label();
                a.cmp(R(0), R(1));
                a.b_cond(Cond::Eq, same);
                for r in [R(0), R(1)] {
                    a.and_imm(R(5), r, Oop::TAG_MASK);
                    a.cbz(R(5), slow);
                    a.cmp_imm(R(5), Oop::TAG_DEFERRED as u32);
                    a.b_cond(Cond::Eq, slow);
                }
                a.cmp(R(0), R(1));
                a.bind(same);
                boolean(
                    a,
                    if s == S::Identical {
                        Cond::Eq
                    } else {
                        Cond::Ne
                    },
                );
            }
        }
    }
}

/// `x26 -= charge`, in immediates of at most 4095.
fn charge(a: &mut Asm, charge: u32) {
    let mut left = charge;
    while left > 0 {
        let k = left.min(4095);
        a.sub_imm(BG, BG, k);
        left -= k;
    }
}

/// `x26 += give`, in immediates of at most 4095.
fn give_back(a: &mut Asm, give: u32) {
    let mut left = give;
    while left > 0 {
        let k = left.min(4095);
        a.add_imm(BG, BG, k);
        left -= k;
    }
}

/// Compiles `info`'s bytecodes; `stress` compiles B.1's exit stress (every entry point exits once
/// before it runs), `exit` is the trampoline's exit.
pub(crate) fn compile(
    info: &MethodInfo<'_>,
    stress: bool,
    exit: usize,
    helpers: Helpers,
) -> Result<Output, CompileError> {
    use Instruction as I;
    debug_assert!(bitmask_imm(OFFSET_MASK).is_some());
    let code = info.bytecodes;
    let mut instrs = Vec::new();
    let mut pc = 0usize;
    while pc < code.len() {
        let (ins, next) = Instruction::decode(code, pc).map_err(|_| CompileError::Undecodable)?;
        instrs.push((pc as u32, ins, next as u32));
        pc = next;
    }
    if instrs.is_empty() {
        return Err(CompileError::Undecodable);
    }
    let mut index_of = vec![None; code.len() + 1];
    for (k, (pc, _, _)) in instrs.iter().enumerate() {
        index_of[*pc as usize] = Some(k);
    }
    let (depth, max_depth) = depths(&instrs, &index_of)?;
    let temps = usize::from(info.num_temps);
    let literals = info.literals;
    let is_poll = |ins: &Instruction| matches!(ins, I::SendSpecial(_) | I::JumpBackward(_));
    // The instructions left to the interpreter: sends and returns (slice J1a), A.5's "always" row,
    // and the ones J1a does not compile — the outer stores, `createBlock` with copied values —,
    // and an index the method does not have.
    let exit_only = |ins: &Instruction| match *ins {
        I::Send { .. }
        | I::SuperSend { .. }
        | I::ReturnMethod
        | I::ReturnBlock
        | I::ReturnNonLocal
        | I::PushThisContext
        | I::StoreOuterTemporary { .. }
        | I::PopStoreOuterTemporary { .. }
        | I::StoreGlobal(_)
        | I::PopStoreGlobal(_) => true,
        I::CreateBlock { block, copied } => copied != 0 || usize::from(block) >= literals,
        I::PushLiteral(n) | I::PushGlobal(n) => usize::from(n) >= literals,
        I::PushTemporary(n)
        | I::StoreTemporary(n)
        | I::PopStoreTemporary(n)
        | I::PopBindTemporary(n) => usize::from(n) >= temps,
        I::PushOuterTemporary { level, .. } => level == 0,
        _ => false,
    };
    // Entry points (B.1), at reached instructions alone.
    let mut is_entry = vec![false; code.len() + 1];
    let mut is_target = vec![false; code.len() + 1];
    is_entry[0] = true;
    for &(pc, ins, next) in &instrs {
        if is_poll(&ins) {
            is_entry[pc as usize] = true;
        }
        if matches!(
            ins,
            I::SendSpecial(_) | I::JumpIfTrue(_) | I::JumpIfFalse(_)
        ) || exit_only(&ins)
        {
            is_entry[next as usize] = true;
        }
        // A jump of unreached code may point anywhere: only targets inside the code count.
        if let (_, Some(t)) = successors(&ins, next)
            && (t as usize) < is_target.len()
        {
            is_target[t as usize] = true;
            if matches!(ins, I::JumpBackward(_)) {
                is_entry[t as usize] = true;
            }
        }
    }
    for (pc, e) in is_entry.iter_mut().enumerate() {
        if index_of[pc].and_then(|k| depth[k]).is_none() {
            *e = false;
        }
    }
    let mut cx = Cx {
        a: Asm::new(),
        helpers,
        exit,
        stress,
        pending: 0,
        stubs: Vec::new(),
        method_exit: Label(0),
        fatal: Label(0),
        labels: vec![None; code.len() + 1],
        resume: vec![None; code.len() + 1],
    };
    cx.method_exit = cx.a.label();
    cx.fatal = cx.a.label();
    for (k, &(pc, ins, next)) in instrs.iter().enumerate() {
        let entry = is_entry[pc as usize];
        if entry || is_target[pc as usize] {
            cx.flush();
            let l = cx.label_at(pc);
            cx.a.bind(l);
        }
        let Some(d) = depth[k] else {
            // Unreached: nothing jumps here and no entry is made; left to the interpreter.
            let s = cx.step_stub(pc, EXIT_STEP_INSTR);
            cx.a.b(s);
            cx.pending = 0;
            continue;
        };
        if cx.stress && entry {
            // B.1's exit stress: every entry point exits once; `run_jit` enters again past it.
            let s = cx.stub(pc, EXIT_STRESS, 0);
            cx.a.b(s);
            let r = cx.a.label();
            cx.a.bind(r);
            cx.resume[pc as usize] = Some(r);
        }
        if exit_only(&ins) {
            let s = cx.step_stub(pc, EXIT_STEP_INSTR);
            cx.a.b(s);
            cx.pending = 0;
            continue;
        }
        match ins {
            I::PushTemporary(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let in_ctx = cx.a.label();
                let done = cx.a.label();
                cx.a.ldr(R(0), FP, frame!(context));
                cx.a.cbnz(R(0), in_ctx);
                cx.ldr_any(R(8), TB, 8 * u32::from(n));
                cx.a.b(done);
                cx.a.bind(in_ctx);
                // A materialised frame's temporary, as `read_temp` reads it (`rt_slot`'s check).
                let slot = context::NAMED_SLOTS as u32 + u32::from(n);
                cx.checked_object(slot, miss);
                cx.ldr_any(R(8), R(1), BODY + 8 * slot);
                cx.a.bind(done);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::StoreTemporary(n) | I::PopStoreTemporary(n) | I::PopBindTemporary(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let in_ctx = cx.a.label();
                let done = cx.a.label();
                cx.a.ldur(R(10), ST, -8);
                cx.a.ldr(R(0), FP, frame!(context));
                cx.a.cbnz(R(0), in_ctx);
                cx.str_any(R(10), TB, 8 * u32::from(n));
                cx.a.b(done);
                cx.a.bind(in_ctx);
                // A materialised frame's temporary, as `write_temp` stores it (`rt_set_slot`: the
                // slot's check, a completed value refused).
                let slot = context::NAMED_SLOTS as u32 + u32::from(n);
                cx.checked_object(slot, miss);
                cx.tag();
                cx.a.cmp_imm(R(5), Tag::VALUE.0);
                cx.a.b_cond(Cond::Eq, miss);
                cx.emit_ref_store(R(10), R(1), BODY + 8 * slot, miss);
                cx.a.bind(done);
                if !matches!(ins, I::StoreTemporary(_)) {
                    cx.a.sub_imm(ST, ST, 8);
                }
                cx.pending += 1;
            }
            I::PushReceiverVariable(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.a.ldr(R(0), FP, frame!(receiver));
                cx.barrier(u32::from(n), false, miss);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::StoreReceiverVariable(n) | I::PopStoreReceiverVariable(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.a.ldur(R(10), ST, -8);
                cx.a.ldr(R(0), FP, frame!(receiver));
                cx.barrier(u32::from(n), true, miss);
                if matches!(ins, I::PopStoreReceiverVariable(_)) {
                    cx.a.sub_imm(ST, ST, 8);
                }
                cx.pending += 1;
            }
            I::PushLiteral(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.literal(u32::from(n), miss);
                cx.push(R(0));
                cx.pending += 1;
            }
            I::PushGlobal(n) => {
                // A sealed binding's value through the barrier (`read_binding`); a `var` binding
                // (region 0's tag) exits to the versioned protocol.
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.literal(u32::from(n), miss);
                cx.barrier(global_binding::VALUE as u32, false, miss);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::PushOuterTemporary { level, index } => {
                // `outer_context`'s walk and `rt_slot`'s check at each step.
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.a.ldr(R(0), FP, frame!(outer));
                for k in 0..level {
                    cx.a.cbz(R(0), miss);
                    cx.a.ldr(R(5), CTX, ctx!(nil));
                    cx.a.cmp(R(0), R(5));
                    cx.a.b_cond(Cond::Eq, miss);
                    if k + 1 < level {
                        cx.checked_object(context::OUTER as u32, miss);
                        cx.ldr_any(R(0), R(1), BODY + 8 * context::OUTER as u32);
                    }
                }
                let slot = context::NAMED_SLOTS as u32 + u32::from(index);
                cx.checked_object(slot, miss);
                cx.ldr_any(R(8), R(1), BODY + 8 * slot);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::PushSelf => {
                cx.a.ldr(R(0), FP, frame!(receiver));
                cx.push(R(0));
                cx.pending += 1;
            }
            I::PushNil | I::PushTrue | I::PushFalse => {
                let at = match ins {
                    I::PushNil => ctx!(nil),
                    I::PushTrue => ctx!(true_object),
                    _ => ctx!(false_object),
                };
                cx.a.ldr(R(0), CTX, at);
                cx.push(R(0));
                cx.pending += 1;
            }
            I::Pop => {
                cx.a.sub_imm(ST, ST, 8);
                cx.pending += 1;
            }
            I::Dup => {
                cx.a.ldur(R(0), ST, -8);
                cx.push(R(0));
                cx.pending += 1;
            }
            I::Jump(dd) => {
                cx.pending += 1;
                cx.flush();
                let t = cx.label_at(next + u32::from(dd));
                cx.a.b(t);
            }
            I::JumpIfTrue(dd) | I::JumpIfFalse(dd) => {
                let not_bool = cx.step_stub(pc, EXIT_STEP_BOOL);
                let taken = cx.pending + 1;
                cx.pending = 0;
                let target = cx.label_at(next + u32::from(dd));
                let a = &mut cx.a;
                let is_true = a.label();
                let fall = a.label();
                a.ldur(R(0), ST, -8);
                a.ldr(R(1), CTX, ctx!(true_object));
                a.cmp(R(0), R(1));
                a.b_cond(Cond::Eq, is_true);
                a.ldr(R(2), CTX, ctx!(false_object));
                a.cmp(R(0), R(2));
                a.b_cond(Cond::Ne, not_bool);
                a.sub_imm(ST, ST, 8);
                charge(a, taken);
                if matches!(ins, I::JumpIfFalse(_)) {
                    a.b(target);
                } else {
                    a.b(fall);
                }
                a.bind(is_true);
                a.sub_imm(ST, ST, 8);
                charge(a, taken);
                if matches!(ins, I::JumpIfTrue(_)) {
                    a.b(target);
                }
                a.bind(fall);
            }
            I::JumpBackward(dd) => {
                cx.poll(pc);
                let t = cx.label_at(next - u32::from(dd));
                cx.a.b(t);
            }
            I::SendSpecial(s) => {
                cx.poll(pc);
                let slow = cx.stub(pc, EXIT_STEP_SEND, -1);
                cx.a.ldp(R(0), R(1), ST, -16);
                cx.special_fast(s, slow);
                cx.a.stur(R(2), ST, -16);
                cx.a.sub_imm(ST, ST, 8);
            }
            I::CreateBlock { block, .. } => {
                cx.pending += 1;
                cx.flush();
                // The interpreter's fetch advanced `pc` before the instruction ran.
                cx.a.mov_imm(R(1), u64::from(next));
                cx.a.str_w(R(1), FP, frame!(pc));
                cx.a.mov_imm(R(1), u64::from(block));
                cx.a.mov_imm(R(2), u64::from(d + 1));
                let helper = cx.helpers.create_block;
                cx.call(helper);
                let exit = cx.method_exit;
                cx.a.cbnz(R(0), exit);
            }
            // The rest is `exit_only`.
            _ => {
                let s = cx.step_stub(pc, EXIT_STEP_INSTR);
                cx.a.b(s);
                cx.pending = 0;
            }
        }
    }
    // Falling off the end: the interpreter's decode at the end answers what it answers.
    let end = cx.step_stub(code.len() as u32, EXIT_STEP_INSTR);
    cx.a.b(end);
    let stubs = std::mem::take(&mut cx.stubs);
    for s in stubs {
        cx.a.bind(s.label);
        match s.charge.cmp(&0) {
            std::cmp::Ordering::Greater => charge(&mut cx.a, s.charge as u32),
            std::cmp::Ordering::Less => give_back(&mut cx.a, s.charge.unsigned_abs()),
            std::cmp::Ordering::Equal => {}
        }
        cx.a.mov_imm(R(1), u64::from(s.pc));
        cx.a.str_w(R(1), FP, frame!(pc));
        cx.a.mov_imm(R(0), u64::from(s.cause));
        let exit = cx.method_exit;
        cx.a.b(exit);
    }
    let (method_exit, fatal) = (cx.method_exit, cx.fatal);
    cx.a.bind(fatal);
    cx.a.mov_imm(R(0), u64::from(EXIT_FATAL));
    cx.a.bind(method_exit);
    cx.a.mov_imm(T16, cx.exit as u64);
    cx.a.br(T16);
    cx.a.finish().map_err(|_| CompileError::Unresolved)?;
    let mut entries = Vec::new();
    for (pc, e) in is_entry.iter().enumerate() {
        if !*e {
            continue;
        }
        let (Some(l), Some(k)) = (cx.labels[pc], index_of[pc]) else {
            continue;
        };
        let (Some(at), Some(d)) = (cx.a.offset_of(l), depth[k]) else {
            continue;
        };
        let resume = cx.resume[pc].and_then(|r| cx.a.offset_of(r)).unwrap_or(at);
        entries.push(OutEntry {
            pc: pc as u32,
            entry: 4 * at,
            resume: 4 * resume,
            depth: d,
        });
    }
    Ok(Output {
        bytes: cx.a.bytes(),
        entries,
        max_depth,
    })
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests {
    use super::*;
    use crate::Ctx;

    /// The interpreter's `special_fast_path` (`mt-interp`'s `exec.rs`), as the model: `None` for
    /// the send.
    fn model(s: SpecialSelector, a: Oop, b: Oop, t: Oop, f: Oop) -> Option<Oop> {
        use SpecialSelector as S;
        let boolean = |v: bool| if v { t } else { f };
        match s {
            S::Identical | S::NotIdentical => {
                let identical = if a == b {
                    true
                } else if a.is_immediate() && b.is_immediate() {
                    false
                } else {
                    return None;
                };
                Some(boolean(identical == (s == S::Identical)))
            }
            _ => {
                let (x, y) = (a.small_integer_value()?, b.small_integer_value()?);
                let int = |v: Option<i64>| v.and_then(Oop::small_integer);
                let floor_mod = |x: i64, y: i64| {
                    let r = x % y;
                    if r != 0 && ((r < 0) != (y < 0)) {
                        r + y
                    } else {
                        r
                    }
                };
                let floor_div = |x: i64, y: i64| {
                    let q = x.checked_div(y)?;
                    let r = x % y;
                    Some(if r != 0 && ((r < 0) != (y < 0)) {
                        q - 1
                    } else {
                        q
                    })
                };
                match s {
                    S::Plus => int(x.checked_add(y)),
                    S::Minus => int(x.checked_sub(y)),
                    S::Times => int(x.checked_mul(y)),
                    S::Divide => (y != 0 && x % y == 0)
                        .then(|| int(x.checked_div(y)))
                        .flatten(),
                    S::IntegerDivide => (y != 0)
                        .then(|| floor_div(x, y))
                        .flatten()
                        .and_then(Oop::small_integer),
                    S::Modulo => (y != 0).then(|| int(Some(floor_mod(x, y)))).flatten(),
                    S::Less => Some(boolean(x < y)),
                    S::Greater => Some(boolean(x > y)),
                    S::LessOrEqual => Some(boolean(x <= y)),
                    S::GreaterOrEqual => Some(boolean(x >= y)),
                    S::Equal => Some(boolean(x == y)),
                    S::NotEqual => Some(boolean(x != y)),
                    S::Identical | S::NotIdentical => None,
                }
            }
        }
    }

    /// The template of `s` wrapped as `f(a, b, ctx) -> result or 0` (0, the null word, for the
    /// send), `x19` saved around it.
    fn template(region: &mut mt_platform::CodeRegion, at: usize, s: SpecialSelector) -> usize {
        let mut cx = Cx {
            a: Asm::new(),
            helpers: Helpers { create_block: 0 },
            exit: 0,
            stress: false,
            pending: 0,
            stubs: Vec::new(),
            method_exit: Label(0),
            fatal: Label(0),
            labels: Vec::new(),
            resume: Vec::new(),
        };
        cx.a.stp_pre(CTX, R(30), SP, -16);
        cx.a.mov(CTX, R(2));
        let slow = cx.a.label();
        let out = cx.a.label();
        cx.special_fast(s, slow);
        cx.a.mov(R(0), R(2));
        cx.a.b(out);
        cx.a.bind(slow);
        cx.a.movz(R(0), 0, 0);
        cx.a.bind(out);
        cx.a.ldp_post(CTX, R(30), SP, 16);
        cx.a.ret();
        cx.a.finish().unwrap();
        let bytes = cx.a.bytes();
        region.write(at, &bytes).unwrap();
        region.publish(at + bytes.len()).unwrap();
        region.base() + at
    }

    #[test]
    fn the_special_selector_templates_compute_as_the_interpreter() {
        let mut region = mt_platform::CodeRegion::new(1 << 20).expect("a MAP_JIT region");
        let mut ctx = Ctx::new(0);
        let (t, f) = (Oop::from_raw(0x1_0000), Oop::from_raw(0x1_0008));
        ctx.true_object = t.raw();
        ctx.false_object = f.raw();
        let int = |v: i64| Oop::small_integer(v).unwrap();
        let mut values: Vec<Oop> = [
            0i64,
            1,
            -1,
            2,
            -2,
            3,
            7,
            -7,
            100,
            1 << 31,
            -(1 << 31),
            (1 << 40) + 3,
            Oop::SMALL_INTEGER_MAX,
            Oop::SMALL_INTEGER_MIN,
            Oop::SMALL_INTEGER_MAX - 1,
            Oop::SMALL_INTEGER_MIN + 1,
            1 << 61,
            -(1 << 61),
        ]
        .into_iter()
        .map(int)
        .collect();
        values.extend([
            Oop::character(65).unwrap(),
            Oop::character(66).unwrap(),
            Oop::from_raw(0x2_0000),
            Oop::NULL,
        ]);
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..200 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            values.push(int((x as i64) >> 1 >> (x % 50)));
        }
        let mut at = 0;
        for s in SpecialSelector::ALL {
            let f_at = template(&mut region, at, s);
            at = region.published().next_multiple_of(16);
            // SAFETY: `f_at` is the code just published, which follows the C calling convention
            // (three arguments, the answer in `x0`), saves and restores `x19` and `x30`, writes
            // only scratch registers and reads only `ctx`'s `true_object` and `false_object`.
            let fun = unsafe {
                std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, *mut Ctx) -> u64>(f_at)
            };
            for &a in &values {
                for &b in &values {
                    // SAFETY: as above; `ctx` lives across the call.
                    let got = unsafe { fun(a.raw(), b.raw(), &raw mut ctx) };
                    let want = model(s, a, b, t, f).map_or(0, Oop::raw);
                    assert_eq!(got, want, "{s:?} {a:?} {b:?}");
                }
            }
        }
    }
}
