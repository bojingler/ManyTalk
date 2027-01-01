//! The templates (ADR-036 A.5 as slices J1a and J1b build them): one method's or block's bytecodes
//! to arm64 code over the interpreter's frame record and value stack.
//!
//! **Registers.** `x19` the context ([`Ctx`]), `x20` the value stack's base, `x21` its top (the
//! next free slot), `x23` the top frame record, `x24` its temporaries (`&stack[frame.base]`),
//! `x26` the quantum's budget left, `x27` the worker's attention word's address. `x0`–`x17` are
//! scratch; `x18` is the platform's and never touched; `x22`, `x25` and `x28` are saved and
//! unused; `x29` keeps the entry trampoline's frame, which the helper trampoline's abort restores
//! the stack pointer from; `x30` is clobbered by the helper calls. A helper call writes the value
//! stack's length, the budget and the code's reserve back first and reloads every pinned register
//! after (the stacks may have moved, B.10); no oop lives in a register across a helper call or an
//! exit (B.2).
//!
//! **Steps** (B.3). Each straight-line run's instructions are charged to `x26` at its end — before
//! a label, a branch, a helper call or a poll —, an exit's stub charging what ran before its
//! instruction; a poll charges its own instruction and tests the budget, and its exits give that
//! charge back (the interpreter executes the instruction, or yields before it). So at every exit
//! `Process.steps` counts what compiled code executed, as the interpreter counts.
//!
//! **Entry points** (B.1): `pc` 0, every backward jump's target, every poll's own `pc` (`send`,
//! `superSend`, `sendSpecial`, `jumpBackward`), and the `pc` after every send (its continuation),
//! after every instruction left to the interpreter, after every conditional jump (where
//! `mustBeBoolean`'s send comes back) and after every instruction whose check can miss (the
//! review's finding 4 of slice WS-J1a), each with the operand depth the code's analysis gives
//! there; [`super::Jit::run`] enters only where the frame's stack holds exactly that depth.
//!
//! **Sends and returns** (slice WS-J1b). Every send site has an ordinal in its method, its
//! inline cache's number (the method's first site's number plus the ordinal) and a continuation
//! record (the entry point after it). A send writes the frame's `pc`, its continuation's `pc` and
//! the site's ordinal into the frame (`jit_cont_pc`, `jit_cont`), then tries its inline cache —
//! the receiver's key, the epoch, the method held by the code table, room for the frame record
//! and the callee's operands —, pushes the callee's frame record and jumps to its code; on a miss
//! it calls the send helper. A return links when the frame and its caller allow it (no marker, no
//! handler list, the caller's code current) and the caller's continuation is in this worker's
//! table, checked against the caller's `pc`, its length and its room; otherwise it exits.

use std::mem::offset_of;

use mt_bytecode::layout::method;
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::layout::{IMAGE_SHARED_TAG, context, global_binding};
use mt_core::{Format, Header0, Header1, Oop, Stack, Tag};
use mt_process::{Frame, FrameKind, FrameStack, Marker};

use crate::a64::{Asm, Cond, D, FloatOp, Label, R, SP, bitmask_imm};
use crate::{
    CodeMode, ContTable, Ctx, EXIT_BUDGET, EXIT_CAUSES, EXIT_FATAL, EXIT_STEP_BOOL,
    EXIT_STEP_CONTEXT, EXIT_STEP_INSTR, EXIT_STEP_MISS, EXIT_STEP_NONLOCAL, EXIT_STEP_POLL,
    EXIT_STEP_RETURN, EXIT_STEP_SEND, EXIT_STEP_STORE, EXIT_STRESS, Helpers, IMMEDIATE_KEY,
    IcEntry, MORE_ENTRIES, NO_SITE, SUPER_KEY, SendKind,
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

/// Whether an entry point follows every instruction whose check can miss (the review's finding 4
/// of slice WS-J1a): after the miss the interpreter executes the instruction and compiled code
/// takes the next one over at once, instead of the interpreter running to the next entry point.
const ENTRY_AFTER_MISS: bool = true;

/// Bytes of header before an object's body (H0, H1; ADR-001).
pub(crate) const BODY: u32 = (mt_heap::HEADER_WORDS * 8) as u32;
/// `locate`'s shift and span (`mt-heap`'s): the space is `offset >> SPACE_SHIFT`, below
/// `SPACES_IN_SPAN`.
pub(crate) const SPACE_SHIFT: u32 = mt_heap::SPACE_SHIFT;
pub(crate) const SPACES_IN_SPAN: u32 = (mt_heap::LOCATE_SPAN >> mt_heap::SPACE_SHIFT) as u32;
/// The spaces code compiled under `--low-latency` locates (ADR-037 A.4; slice WS-Y3): space 3's
/// local objects too.
pub(crate) const SPACES_IN_HEAP: u32 = (mt_heap::HEAP_SPAN >> mt_heap::SPACE_SHIFT) as u32;
/// A word's byte offset within its space.
pub(crate) const OFFSET_MASK: u64 = mt_heap::SPACE_STRIDE - 1;
/// H0's format kind, class index and SIZE fields, from `mt-core`'s constants (the integrator's
/// note: a header change on either side changes the compiled check with it).
pub(crate) const FORMAT_SHIFT: u32 = Header0::FORMAT_SHIFT;
pub(crate) const FORMAT_WIDTH: u32 = Header0::FORMAT_MASK.count_ones();
pub(crate) const CLASS_SHIFT: u32 = Header0::CLASS_SHIFT;
pub(crate) const CLASS_WIDTH: u32 = Header0::CLASS_MASK.count_ones();
pub(crate) const SIZE_SHIFT: u32 = Header0::SIZE_SHIFT;
pub(crate) const SIZE_WIDTH: u32 = Header0::SIZE_MASK.count_ones();
/// The format kinds whose body words are oops, as bits by kind (`Format::holds_oops`).
pub(crate) const OOP_KINDS: u64 = {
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
pub(crate) const CACHE_WAYS: u64 = mt_authority::CACHE_WAYS as u64;
const _: () = assert!(CACHE_WAYS.is_power_of_two());
const _: () = assert!(
    Header0::FORMAT_MASK >> FORMAT_SHIFT == (1 << FORMAT_WIDTH) - 1,
    "the format kind is one contiguous field"
);
const _: () = assert!(
    Header0::CLASS_MASK >> CLASS_SHIFT == (1 << CLASS_WIDTH) - 1,
    "the class index is one contiguous field"
);

/// The value stack's header offsets (`mt_core::Stack<Oop>`).
pub(crate) const STACK_BASE: u32 = Stack::<Oop>::BASE_OFFSET as u32;
pub(crate) const STACK_LEN: u32 = Stack::<Oop>::LEN_OFFSET as u32;
pub(crate) const STACK_CAP: u32 = Stack::<Oop>::CAP_OFFSET as u32;
/// The frame stack's header offsets (`mt_process::FrameStack`: the records' `Stack<Frame>`
/// first, then the generation counter).
pub(crate) const FRAMES_BASE: u32 = Stack::<Frame>::BASE_OFFSET as u32;
pub(crate) const FRAMES_LEN: u32 = Stack::<Frame>::LEN_OFFSET as u32;
pub(crate) const FRAMES_CAP: u32 = Stack::<Frame>::CAP_OFFSET as u32;
pub(crate) const FRAMES_GENERATION: u32 = FrameStack::GENERATION_OFFSET as u32;
/// A frame record's size.
pub(crate) const FRAME_SIZE: u64 = std::mem::size_of::<Frame>() as u64;

// The frame record's fields compiled sends and returns write and read together (B.10; ADR-003's
// amendment of slice WS-J1a): checked here, so that a change of the record's layout changes the
// templates or fails the build.
const _: () = {
    assert!(
        FrameStack::GENERATION_OFFSET == Stack::<Frame>::CAP_OFFSET + 8,
        "the records' header first"
    );
    assert!(offset_of!(Frame, outer) == offset_of!(Frame, closure) + 8);
    assert!(offset_of!(Frame, context) == offset_of!(Frame, home) + 8);
    assert!(offset_of!(Frame, pc).is_multiple_of(8));
    assert!(offset_of!(Frame, base) == offset_of!(Frame, pc) + 4);
    assert!(offset_of!(Frame, num_temps).is_multiple_of(8));
    assert!(offset_of!(Frame, marker) == offset_of!(Frame, num_temps) + 2);
    assert!(std::mem::size_of::<Marker>() == 2);
    assert!(offset_of!(Frame, jit_cont_pc) == offset_of!(Frame, num_temps) + 4);
    assert!(offset_of!(Frame, jit_index).is_multiple_of(8));
    assert!(offset_of!(Frame, jit_flush) == offset_of!(Frame, jit_index) + 4);
    assert!(FrameKind::METHOD_TAG == 0 && FrameKind::BLOCK_TAG == 1);
    assert!(FrameKind::NATIVE_TAG > FrameKind::BLOCK_TAG);
    assert!(Marker::NONE_TAG == 0);
};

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

macro_rules! ic {
    ($f:ident) => {
        offset_of!(IcEntry, $f) as u32
    };
}

/// What a method or block is, for its compilation.
#[derive(Clone, Copy, Debug)]
pub struct MethodInfo<'a> {
    /// The bytecodes.
    pub bytecodes: &'a [u8],
    /// Temporaries, arguments included (the frame's `num_temps`).
    pub num_temps: u16,
    /// Arguments (`NUM_ARGS`), which an inline cache's activation checks against its site's.
    pub num_args: u16,
    /// Literals: the method's slots from `LITERALS_START` on.
    pub literals: usize,
}

/// Why a compilation was refused (the method runs interpreted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileError {
    /// The bytecodes did not decode.
    Undecodable,
    /// A branch's target is no instruction, or out of a branch's reach.
    Unresolved,
    /// The operand depths do not agree where paths meet, or an instruction takes more operands
    /// than there are: no verified method does this.
    Unverified,
    /// The region or its table is full, or still flushing (A.4): the method stays uncompiled and
    /// a flush is asked for.
    RegionFull,
}

/// A compiled method's code, its offsets relative to its first byte.
pub(crate) struct Output {
    pub(crate) bytes: Vec<u8>,
    pub(crate) entries: Vec<OutEntry>,
    /// The send sites' continuations, by ordinal.
    pub(crate) conts: Vec<OutCont>,
    pub(crate) max_depth: u32,
    /// The reference stores compiled under `--low-latency` (ADR-037 F.3; slices WS-Y2, WS-Y5):
    /// each tests C.3's predicate inline, on both architectures; 0 without it.
    pub(crate) local_stores: u32,
}

/// An entry point of [`Output`]: the `pc`, the byte offsets of the entry and of the resumption
/// past its stress exit, the operand depth there.
pub(crate) struct OutEntry {
    pub(crate) pc: u32,
    pub(crate) entry: u32,
    pub(crate) resume: u32,
    pub(crate) depth: u32,
}

/// A send site's continuation in [`Output`]: the entry point after the send (its byte offset, or
/// `u32::MAX` where the send is never reached), its `pc` and operand depth.
pub(crate) struct OutCont {
    pub(crate) entry: u32,
    pub(crate) pc: u32,
    pub(crate) depth: u32,
}

/// The trampolines (B.1, B.6), the region's first bytes, never flushed: the entry, the exit and
/// the helper trampoline, as byte offsets.
pub(crate) struct Prefix {
    pub(crate) bytes: Vec<u8>,
    pub(crate) exit: usize,
    pub(crate) helper: usize,
    /// The Float routines, in [`FLOAT_SPECIALS`]' order.
    pub(crate) floats: FloatRoutines,
}

/// What a special selector's SmallInteger path leaves, on Floats in the reference itself and on one
/// beside a SmallInteger (ADR-036's amendment of A.5, slice WS-SP5): a routine for each of these, in
/// the trampolines, so that a site has its call alone.
pub(crate) const FLOAT_SPECIALS: [SpecialSelector; 10] = [
    SpecialSelector::Plus,
    SpecialSelector::Minus,
    SpecialSelector::Times,
    SpecialSelector::Divide,
    SpecialSelector::Less,
    SpecialSelector::Greater,
    SpecialSelector::LessOrEqual,
    SpecialSelector::GreaterOrEqual,
    SpecialSelector::Equal,
    SpecialSelector::NotEqual,
];

/// A word for each of [`FLOAT_SPECIALS`]: a routine's offset or its address.
pub(crate) type FloatRoutines = [usize; FLOAT_SPECIALS.len()];

/// Addresses for the tests that read code and don't run it.
#[cfg(test)]
pub(crate) const FLOATS: FloatRoutines = [
    0x7F00_1000_1000,
    0x7F00_1000_1100,
    0x7F00_1000_1200,
    0x7F00_1000_1300,
    0x7F00_1000_1400,
    0x7F00_1000_1500,
    0x7F00_1000_1600,
    0x7F00_1000_1700,
    0x7F00_1000_1800,
    0x7F00_1000_1900,
];

/// The place of `s` in [`FLOAT_SPECIALS`].
pub(crate) fn float_routine_of(s: SpecialSelector) -> Option<usize> {
    FLOAT_SPECIALS.iter().position(|&f| f == s)
}

/// Whether `s` compares, and so has to see every integer exactly.
pub(crate) fn compares(s: SpecialSelector) -> bool {
    use SpecialSelector as S;
    !matches!(s, S::Plus | S::Minus | S::Times | S::Divide)
}

/// The Float routine of `s`: `x0` the receiver and `x1` the argument; the answer in `x2`, or 0 where the
/// send has to find it. It clobbers `x3` to `x6`, `d0` and `d1`.
///
/// An immediate Float is never NaN nor an infinity, so the processor's order of two is that of §1.8.4,
/// with -0.0 equal to 0.0. A SmallInteger in an arithmetic operation becomes the nearest Float, as
/// `asFloat` makes it. In a comparison it counts exactly: from 2⁵³ on, where not every integer is a Float,
/// the send compares. A result that no immediate holds is the send's too, NaN and the infinities of a
/// division by zero among them.
fn float_routine(a: &mut Asm, s: SpecialSelector) {
    use SpecialSelector as S;
    let send = a.label();
    // Two SmallIntegers come here where their own path had no answer.
    a.and(R(3), R(0), R(1));
    a.tbnz(R(3), 0, send);
    a.mov_imm(R(6), Oop::SMALL_FLOAT_OFFSET);
    for (r, d) in [(R(0), D(0)), (R(1), D(1))] {
        let (integer, zero, done) = (a.label(), a.label(), a.label());
        a.tbnz(r, 0, integer);
        a.and_imm(R(3), r, Oop::TAG_MASK);
        a.cmp_imm(R(3), Oop::TAG_SMALL_FLOAT as u32);
        a.b_cond(Cond::Ne, send);
        a.lsr_imm(R(3), r, 3);
        a.cmp_imm(R(3), 1);
        a.b_cond(Cond::Ls, zero);
        a.add(R(3), R(3), R(6));
        a.bind(zero);
        a.ror_imm(R(3), R(3), 1);
        a.fmov_to_d(d, R(3));
        a.b(done);
        a.bind(integer);
        a.asr_imm(R(3), r, 1);
        if compares(s) {
            a.mov_imm(R(4), 1 << 53);
            a.add(R(4), R(3), R(4));
            a.lsr_imm(R(4), R(4), 54);
            a.cbnz(R(4), send);
        }
        a.scvtf(d, R(3));
        a.bind(done);
    }
    let arithmetic = |a: &mut Asm, op: FloatOp| {
        let zero = a.label();
        a.float_op(op, D(0), D(0), D(1));
        a.fmov_from_d(R(3), D(0));
        a.ror_imm(R(3), R(3), 63);
        a.cmp_imm(R(3), 1);
        a.b_cond(Cond::Ls, zero);
        a.sub(R(3), R(3), R(6));
        a.lsr_imm(R(4), R(3), 61);
        a.cbnz(R(4), send);
        a.cmp_imm(R(3), 1);
        a.b_cond(Cond::Ls, send);
        a.bind(zero);
        a.lsl_imm(R(2), R(3), 3);
        a.orr_imm(R(2), R(2), Oop::TAG_SMALL_FLOAT);
        a.ret();
    };
    let comparison = |a: &mut Asm, c: Cond| {
        a.fcmp(D(0), D(1));
        a.ldp(R(3), R(4), CTX, ctx!(true_object) as i32);
        a.csel(R(2), R(3), R(4), c);
        a.ret();
    };
    match s {
        S::Plus => arithmetic(a, FloatOp::Add),
        S::Minus => arithmetic(a, FloatOp::Sub),
        S::Times => arithmetic(a, FloatOp::Mul),
        S::Divide => arithmetic(a, FloatOp::Div),
        S::Less => comparison(a, Cond::Lo),
        S::Greater => comparison(a, Cond::Hi),
        S::LessOrEqual => comparison(a, Cond::Ls),
        S::GreaterOrEqual => comparison(a, Cond::Hs),
        S::Equal => comparison(a, Cond::Eq),
        S::NotEqual => comparison(a, Cond::Ne),
        S::IntegerDivide | S::Modulo | S::Identical | S::NotIdentical => {}
    }
    a.bind(send);
    a.mov_imm(R(2), 0);
    a.ret();
}

/// The trampolines:
///
/// - **the entry** `enter(ctx, target)`, which saves the callee-saved registers, loads the pinned
///   ones, executes an `isb` when the context asks (B.6) and branches to `target`;
/// - **the exit**, which compiled code branches to with the cause in `x0`: it writes the value
///   stack's length and the budget back, restores the callee-saved registers and returns the
///   cause;
/// - **the helper trampoline**, which compiled code calls (`blr`) with the helper's address in
///   `x17` and its arguments in `x0`–`x4`: it calls the helper and returns its answer `x0` into
///   compiled code, after an `isb` when the helper's `x1` asks — unless the answer is `ABORT`
///   (the region was flushed while the helper ran, so the code it would return into may be taken
///   back): then it restores the entry's stack pointer from `x29` and leaves through the exit's
///   restoring half with the cause in `x1` — [`EXIT_FLUSHED`](crate::EXIT_FLUSHED), or
///   [`EXIT_RESULT`](crate::EXIT_RESULT) when the helper's call ended the run —, never returning
///   into compiled code (the helper wrote the process's state and the budget already).
#[cfg_attr(target_arch = "x86_64", allow(dead_code))]
pub(crate) fn prefix() -> Prefix {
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
    let go = a.label();
    a.ldr(R(9), CTX, ctx!(isb));
    a.cbz(R(9), go);
    a.isb();
    a.bind(go);
    a.br(R(1));
    let floats = FLOAT_SPECIALS.map(|s| {
        let at = a.pos() as usize * 4;
        float_routine(&mut a, s);
        at
    });
    let exit = a.pos() as usize * 4;
    write_back(&mut a);
    let restore = a.label();
    a.bind(restore);
    a.ldp(R(19), R(20), SP, 16);
    a.ldp(R(21), R(22), SP, 32);
    a.ldp(R(23), R(24), SP, 48);
    a.ldp(R(25), R(26), SP, 64);
    a.ldp(R(27), R(28), SP, 80);
    a.ldp_post(R(29), R(30), SP, 96);
    a.ret();
    let helper = a.pos() as usize * 4;
    let abort = a.label();
    let done = a.label();
    a.stp_pre(R(29), R(30), SP, -16);
    a.blr(T17);
    a.ldp_post(R(29), R(30), SP, 16);
    // `cmn x0, #1`: the answer is `ABORT` (all ones).
    a.adds_imm(SP, R(0), 1);
    a.b_cond(Cond::Eq, abort);
    a.cbz(R(1), done);
    a.isb();
    a.bind(done);
    a.ret();
    a.bind(abort);
    a.mov_sp(SP, R(29));
    // The exit's cause, the helper's `x1` (`flushed`, or `result` when the run ended).
    a.mov(R(0), R(1));
    a.b(restore);
    a.finish().expect("the trampolines resolve");
    Prefix {
        bytes: a.bytes(),
        exit,
        helper,
        floats,
    }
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
/// clobbers `x9` and `x10`, never `x0` to `x8`.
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

/// The out-of-line half of an `InAttempt` store whose object lies outside the window (slice
/// WS-J3b1): the store helper's call, the object in `x0`; `charge` what ran since the last
/// charge, the store included, which the call's side charges before it and gives back after a
/// store, so that both sides join at `done` with the same charge pending.
struct SlowStore {
    label: Label,
    done: Label,
    pc: u32,
    next: u32,
    slot: u32,
    pop: bool,
    charge: u32,
}

/// What each instruction does to the operand stack: operands it takes, operands it leaves.
fn stack_effect(ins: &Instruction) -> (u32, u32) {
    use Instruction as I;
    match *ins {
        I::PushReceiverVariable(_)
        | I::PushReceiverVariableByName(_)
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
        | I::StoreReceiverVariableByName(_)
        | I::StoreTemporary(_)
        | I::StoreOuterTemporary { .. }
        | I::StoreGlobal(_) => (1, 1),
        I::PopStoreReceiverVariable(_)
        | I::PopStoreReceiverVariableByName(_)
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

/// Whether the instruction is a send site: it has an ordinal, an inline cache's number and a
/// continuation.
pub(crate) fn is_site(ins: &Instruction) -> bool {
    matches!(
        ins,
        Instruction::Send { .. } | Instruction::SuperSend { .. } | Instruction::SendSpecial(_)
    )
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
    helper: usize,
    stress: bool,
    /// The mode the code is compiled for (slice WS-J3b1).
    mode: CodeMode,
    /// Whether every reference store tests ADR-037 C.3's predicate (`--low-latency`, `Plain`
    /// code alone; slice WS-Y2).
    local: bool,
    /// Code compiled under `--low-latency`, in either mode (ADR-037 A.4; slice WS-Y3): `locate`
    /// admits space 3's local objects — escaped and frozen ones stay there, global in place, so
    /// that `InAttempt` code reads them too.
    heap_span: bool,
    /// The reference stores compiled with the predicate ([`Output::local_stores`]).
    local_stores: u32,
    pending: u32,
    /// The code's reserve: its deepest point plus one, which helper calls write into the context.
    reserve: u32,
    stubs: Vec<Stub>,
    /// `InAttempt` stores' out-of-line halves (slice WS-J3b1).
    slow_stores: Vec<SlowStore>,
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

    /// The operand `k` places below the top (`k` 1 the top) into `t`.
    fn operand(&mut self, t: R, k: u32) {
        let offset = 8 * k;
        if offset <= 256 {
            self.a.ldur(t, ST, -(offset as i32));
        } else {
            self.a.mov_imm(T17, u64::from(offset));
            self.a.sub(T17, ST, T17);
            self.a.ldr(t, T17, 0);
        }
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
        // ADR-037 A.4 (slice WS-Y3): code compiled under `--low-latency` locates space 3's local
        // objects too; without it the span is the one before the switch, byte for byte.
        a.cmp_imm(
            t1,
            if self.heap_span {
                SPACES_IN_HEAP
            } else {
                SPACES_IN_SPAN
            },
        );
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
        self.barrier_in(n, write, miss, None, false);
    }

    /// [`barrier`](Self::barrier) for `InAttempt` code (slice WS-J3b1): a write's object tested
    /// against the window before the store, outside it to `window`'s label (the store helper's
    /// call, [`SlowStore`]); with `sealed`, a read of a completed value — a sealed binding's
    /// (`pushGlobal`; `Tag::IMMUTABLE` is `Tag::VALUE`) — compares the attempt's code epoch
    /// first, a change to `miss` (ADR-019 B.10, as `step::<InAttempt>` compares it).
    fn barrier_in(
        &mut self,
        n: u32,
        write: bool,
        miss: Label,
        window: Option<Label>,
        sealed: bool,
    ) {
        self.checked_object(n, miss);
        self.tag();
        let ok = self.a.label();
        self.a.cmp_imm(R(5), Tag::VALUE.0);
        if write {
            self.a.b_cond(Cond::Eq, miss);
        } else if sealed {
            let other = self.a.label();
            self.a.b_cond(Cond::Ne, other);
            self.attempt_epoch_check(miss, R(6), R(7));
            self.a.b(ok);
            self.a.bind(other);
        } else {
            self.a.b_cond(Cond::Eq, ok);
        }
        let a = &mut self.a;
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
            if let Some(slow) = window {
                self.window(slow);
            }
            self.emit_ref_store(R(10), R(1), at, miss);
        } else {
            self.ldr_any(R(8), R(1), at);
        }
    }

    /// `InAttempt` code's compare of the session's code epoch with its attempt's (ADR-019 B.10;
    /// slice WS-J3b1), to `changed` where they differ; clobbers `t1` and `t2`.
    fn attempt_epoch_check(&mut self, changed: Label, t1: R, t2: R) {
        let a = &mut self.a;
        a.ldr(t1, CTX, ctx!(code_epoch));
        a.ldar(t1, t1);
        a.ldr(t2, CTX, ctx!(attempt_epoch));
        a.cmp(t1, t2);
        a.b_cond(Cond::Ne, changed);
    }

    /// The window's test (slice WS-J3b1; ADR-019 C.2, C.3): the object in `x0` inside
    /// `[own_lo, own_hi)` — the innermost label allocated it, a store needs no undo entry — or to
    /// `slow`, the store helper's call; clobbers `x6` and `x7`.
    fn window(&mut self, slow: Label) {
        let a = &mut self.a;
        a.ldr(R(6), CTX, ctx!(own_lo));
        a.ldr(R(7), CTX, ctx!(own_hi));
        a.cmp(R(0), R(6));
        a.b_cond(Cond::Lo, slow);
        a.cmp(R(0), R(7));
        a.b_cond(Cond::Hs, slow);
    }

    /// An `InAttempt` store's out-of-line half (slice WS-J3b1), emitted after the code: its label,
    /// which the window's test branches to, and the label after the store, where both halves
    /// join. `slot` is the object's slot, `pop` whether the instruction pops.
    fn slow_store(&mut self, pc: u32, next: u32, slot: u32, pop: bool) -> (Label, Label) {
        let label = self.a.label();
        let done = self.a.label();
        self.slow_stores.push(SlowStore {
            label,
            done,
            pc,
            next,
            slot,
            pop,
            charge: self.pending + 1,
        });
        (label, done)
    }

    /// `emit_ref_store` (B.5; ADR-030A T's name, ADR-033 B.9): a compiled store of the reference in
    /// `value` into the heap word at `object + offset` — the plain 64-bit store, then the store
    /// site's body, empty while the shipped site is the no-op (ADR-033 B.8). In the test builds
    /// that observe every store (`mt_heap::STORE_SITE_OBSERVED`: `barrier-verify`,
    /// `frozen-verify`) no store is emitted: a branch to `miss`, so that the interpreter executes
    /// the instruction and stores through `set_slot`, where the recorder and the guard see it.
    ///
    /// Under `--low-latency` (`Plain` code; ADR-037 C.3, F.3; slice WS-Y2) the store site's
    /// post-write half comes first, inline: C.3's predicate (i), the value outside space 3 → the
    /// store; else `miss`, where the interpreter's on twin executes the instruction and its store
    /// takes the out-of-line path. Without it the emission is the one before the switch existed,
    /// byte for byte (the test `the_off_emission_is_the_emitters_before_the_switch`).
    fn emit_ref_store(&mut self, value: R, object: R, offset: u32, miss: Label) {
        if self.local && !mt_heap::STORE_SITE_OBSERVED {
            self.local_predicate(value, object, miss);
            self.local_stores += 1;
        }
        self.emit_immediate_store(value, object, offset, miss);
    }

    /// [`emit_ref_store`](Self::emit_ref_store) of a value the compiler knows to be an immediate
    /// (ADR-037 C.5: such a store escapes nothing, so it never tests the predicate): the plain
    /// 64-bit store, or the branch to `miss` in the builds that observe every store.
    fn emit_immediate_store(&mut self, value: R, object: R, offset: u32, miss: Label) {
        if mt_heap::STORE_SITE_OBSERVED {
            self.a.b(miss);
        } else {
            self.str_any(value, object, offset);
        }
    }

    /// ADR-037 C.3's predicate before a store of `value` into the object whose H0 lies at the
    /// address `object` (slices WS-Y2, WS-Y3): **(i)** its bits minus space 3's base, shifted by
    /// `SPACE_SHIFT`, non-zero outside space 3's stride — the store, four instructions; inside it
    /// **(ii)**: the holder's H0 address within space 3's words, below its allocated top, and its
    /// granule's owner entry the running domain's (an L chunk of this domain) — the store; or,
    /// since slice WS-Y4, the domain's LX (a granule holding an escaped object, an adopted
    /// orphan's among them) with the holder's own escaped bit clear — the store; else `slow`,
    /// where the interpreter's on twin executes the instruction and its store takes the
    /// out-of-line path (an immediate whose bits fall in the stride included, which that path
    /// tests first). Clobbers `x2`, `x16` and `x17`.
    ///
    /// Since slice WS-Y7 (ADR-037's notes of the slice) four instructions shorter to an L entry's
    /// answer, its answer the same for every store (the model test): space 3's base and its top's
    /// address loaded by one `ldp`, the top compared shifted (`cmp x2, x16, lsl #3`, where an
    /// `lsl` came first), the owner table's address and the running domain loaded by one `ldp`
    /// (adjacent in the context), the owner entry by a scaled index (where an `add` came first).
    /// The prototype's predicate (WS-Y0's `local_test`, a granule table for value and holder) ran
    /// 20 instructions on its local path; this one runs 14 to an L entry's answer (18 before),
    /// 25 to an LX entry's (29 before), 4 outside space 3.
    fn local_predicate(&mut self, value: R, object: R, slow: Label) {
        const { assert!(ctx!(running_domain) == ctx!(local_owner) + 8, "one ldp") };
        let store = self.a.label();
        let space3 = ctx!(spaces) + 3 * 16;
        let a = &mut self.a;
        a.ldr(R(2), CTX, ctx!(local_base));
        a.sub(R(2), value, R(2));
        a.lsr_imm(R(2), R(2), SPACE_SHIFT);
        a.cbnz(R(2), store);
        // (ii): the holder's byte offset in space 3's words, its word below the top.
        a.ldp(R(2), T16, CTX, space3 as i32);
        a.sub(R(2), object, R(2));
        a.ldr(T16, T16, 0);
        a.cmp_lsl(R(2), T16, 3);
        a.b_cond(Cond::Hs, slow);
        // Its granule's owner entry, the running domain's.
        a.lsr_imm(R(2), R(2), 3 + mt_heap::GRANULE_SHIFT);
        a.ldp(T16, T17, CTX, ctx!(local_owner) as i32);
        a.ldr_idx(T16, T16, R(2));
        a.cmp(T16, T17);
        a.b_cond(Cond::Eq, store);
        // The domain's LX: the holder's escaped bit (a bit per two words) clear — the store.
        a.orr_imm(T17, T17, mt_heap::OWNER_LX);
        a.cmp(T16, T17);
        a.b_cond(Cond::Ne, slow);
        a.ldr(R(2), CTX, space3);
        a.sub(R(2), object, R(2));
        a.lsr_imm(T17, R(2), 10);
        a.ldr(T16, CTX, ctx!(local_escaped));
        a.ldr_idx(T16, T16, T17);
        a.lsr_imm(T17, R(2), 4);
        a.lsrv(T16, T16, T17);
        a.tbnz(T16, 0, slow);
        a.bind(store);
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

    /// The outer context `level` scopes out (`outer_context`'s walk, `rt_slot`'s check at each
    /// step) into `x0`, checked for slot `slot` (its H0's address in `x1`, H0 in `x2`), anything
    /// else to `miss`.
    fn outer(&mut self, level: u16, slot: u32, miss: Label) {
        self.a.ldr(R(0), FP, frame!(outer));
        for k in 0..level {
            self.a.cbz(R(0), miss);
            self.a.ldr(R(5), CTX, ctx!(nil));
            self.a.cmp(R(0), R(5));
            self.a.b_cond(Cond::Eq, miss);
            if k + 1 < level {
                self.checked_object(context::OUTER as u32, miss);
                self.ldr_any(R(0), R(1), BODY + 8 * context::OUTER as u32);
            }
        }
        self.checked_object(slot, miss);
    }

    /// A helper call through the helper trampoline: `x1` to `x4` hold its arguments; its answer
    /// in `x0`. The value stack's length, the budget and the code's reserve written back first,
    /// the pinned registers reloaded after.
    fn call(&mut self, helper: usize) {
        write_back(&mut self.a);
        self.a.mov_imm(R(9), u64::from(self.reserve));
        self.a.str(R(9), CTX, ctx!(reserve));
        self.a.mov(R(0), CTX);
        self.a.mov_imm(T17, helper as u64);
        self.a.mov_imm(T16, self.helper as u64);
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

    /// The receiver's H0 in `h0` against `Header0::SEND_PRELUDE_MASK` (the review of 038eee19):
    /// any bit set takes the miss path, the interpreter's send, whose prelude acts on it. Emitted
    /// only while the mask is not 0, as it is for stand-ins (`Header0::REMOTE`); clobbers `x17`.
    fn prelude_test(&mut self, h0: R, slow: Label) {
        let mask = Header0::SEND_PRELUDE_MASK;
        if mask == 0 {
            return;
        }
        if bitmask_imm(mask).is_some() {
            self.a.tst_imm(h0, mask);
            self.a.b_cond(Cond::Ne, slow);
        } else {
            self.a.mov_imm(T17, mask);
            self.a.and(T17, h0, T17);
            self.a.cbnz(T17, slow);
        }
    }

    /// A send site's frame fields (B.10): the frame's `pc` past the send (the interpreter's fetch
    /// advanced it before the instruction ran), and its continuation — the `pc` and the site's
    /// ordinal plus one —, which a compiled return of the callee looks up in the worker's table.
    fn send_frame(&mut self, next: u32, ordinal: u32) {
        let a = &mut self.a;
        a.mov_imm(R(9), u64::from(next));
        a.str_w(R(9), FP, frame!(pc));
        a.str_w(R(9), FP, frame!(jit_cont_pc));
        a.mov_imm(R(9), u64::from(ordinal) + 1);
        a.str(R(9), FP, frame!(jit_cont));
    }

    /// The send helper's call and its answer's dispatch: 0 goes on at `done` (the continuation),
    /// an exit's cause exits, anything else is a callee's code, jumped to.
    fn send_helper(
        &mut self,
        kind: SendKind,
        arity: u32,
        site: u64,
        depth_after: u32,
        done: Label,
    ) {
        let a = &mut self.a;
        a.mov_imm(R(1), kind.encode());
        a.mov_imm(R(2), u64::from(arity));
        a.mov_imm(R(3), site);
        a.mov_imm(R(4), u64::from(depth_after));
        let helper = self.helpers.send;
        self.call(helper);
        let exit = self.method_exit;
        let a = &mut self.a;
        a.cbz(R(0), done);
        a.cmp_imm(R(0), EXIT_CAUSES as u32);
        a.b_cond(Cond::Lo, exit);
        a.br(R(0));
    }

    /// A `send` or `superSend` of `arity` arguments (A.5, B.6), the poll passed: the frame's send
    /// fields, the inline cache of site `site` — the receiver's key ([`IMMEDIATE_KEY`] with an
    /// immediate's tag, a reference's class index, [`SUPER_KEY`]), looked for in the site's own
    /// entry and then, out of line, in the three of its block, the epoch, the method and its
    /// bytecodes held by the code table, room for the frame record and the callee's operands —,
    /// the callee's frame record pushed and a jump to its code; else the send helper.
    fn send(&mut self, next: u32, ordinal: u32, site: u32, kind: SendKind, arity: u32, depth: u32) {
        self.send_frame(next, ordinal);
        let slow = self.a.label();
        let done = self.a.label();
        let sup = matches!(kind, SendKind::Super(_));
        // The site's own entry.
        let a = &mut self.a;
        a.mov_imm(R(2), u64::from(site));
        a.ldr(R(3), CTX, ctx!(ic_len));
        a.cmp(R(2), R(3));
        a.b_cond(Cond::Hs, slow);
        a.ldr(R(3), CTX, ctx!(ic));
        a.add_lsl(R(3), R(3), R(2), 5);
        // The receiver and its key.
        self.operand(R(0), arity + 1);
        if sup {
            // The lookup class is the site's and the prelude acts on no super send, whatever its
            // receiver: no test of the receiver.
            self.a.mov_imm(R(4), u64::from(SUPER_KEY));
        } else {
            let imm = self.a.label();
            let have = self.a.label();
            self.a.tst_imm(R(0), Oop::TAG_MASK);
            self.a.b_cond(Cond::Ne, imm);
            self.a.cbz(R(0), slow);
            self.locate(R(0), R(1), R(5), R(6));
            self.a.ldr(R(4), R(1), 0);
            self.prelude_test(R(4), slow);
            let a = &mut self.a;
            a.ubfx(R(4), R(4), CLASS_SHIFT, CLASS_WIDTH);
            a.b(have);
            a.bind(imm);
            // A SmallInteger's key is its one tag bit, whatever its value's (`immediate_key`).
            let other = a.label();
            a.tst_imm(R(0), Oop::TAG_SMALL_INTEGER);
            a.b_cond(Cond::Eq, other);
            a.mov_imm(R(4), u64::from(IMMEDIATE_KEY) | Oop::TAG_SMALL_INTEGER);
            a.b(have);
            a.bind(other);
            a.and_imm(R(4), R(0), Oop::TAG_MASK);
            a.cmp_imm(R(4), Oop::TAG_DEFERRED as u32);
            a.b_cond(Cond::Eq, slow);
            a.orr_imm(R(4), R(4), u64::from(IMMEDIATE_KEY));
            a.bind(have);
        }
        let a = &mut self.a;
        // A `super` send has one key for every receiver, so nothing beside its own entry.
        let others = if sup { slow } else { a.label() };
        let hit = a.label();
        a.ldr_w(R(5), R(3), ic!(key));
        a.cmp_w(R(5), R(4));
        a.b_cond(Cond::Ne, others);
        a.bind(hit);
        a.ldr(R(5), R(3), ic!(epoch));
        a.ldr(R(6), CTX, ctx!(code_epoch));
        a.ldar(R(6), R(6));
        a.cmp(R(5), R(6));
        a.b_cond(Cond::Ne, slow);
        if self.mode == CodeMode::InAttempt {
            // ADR-019 B.10 (slice WS-J3b1): the session's epoch against the attempt's, as
            // `send_at::<InAttempt>` compares first; a change goes to the helper, whose send
            // retries the attempt.
            a.ldr(R(5), CTX, ctx!(attempt_epoch));
            a.cmp(R(5), R(6));
            a.b_cond(Cond::Ne, slow);
        }
        // The method and its bytecodes, two words of the code table's weak array, not cleared.
        a.ldr_w(R(7), R(3), ic!(index));
        a.ldr(R(8), CTX, ctx!(methods_len));
        a.lsl_imm(R(9), R(7), 1);
        a.add_imm(R(9), R(9), 1);
        a.cmp(R(9), R(8));
        a.b_cond(Cond::Hs, slow);
        a.ldr(R(8), CTX, ctx!(methods));
        a.add_lsl(R(8), R(8), R(7), 4);
        a.ldp(R(10), R(11), R(8), 0);
        a.ldr(R(12), CTX, ctx!(nil));
        a.cmp(R(10), R(12));
        a.b_cond(Cond::Eq, slow);
        a.cmp(R(11), R(12));
        a.b_cond(Cond::Eq, slow);
        // Room for the frame record (the frame stack grows in Rust: the helper).
        a.ldr(R(13), CTX, ctx!(frames));
        a.ldr(R(14), R(13), FRAMES_LEN);
        a.ldr(R(15), R(13), FRAMES_CAP);
        a.cmp(R(14), R(15));
        a.b_cond(Cond::Hs, slow);
        // Room for the callee's temporaries and its deepest point.
        a.ldrh(R(15), R(3), ic!(extra));
        a.ldr(R(9), CTX, ctx!(stack));
        a.ldr(R(9), R(9), STACK_CAP);
        a.sub(R(12), ST, SB);
        a.lsr_imm(R(12), R(12), 3);
        a.sub(R(9), R(9), R(12));
        a.cmp(R(9), R(15));
        a.b_cond(Cond::Lo, slow);
        // The record: `push_frame`'s stamps (the generation counter beside the header, the
        // process's attempt epoch), then `activate_method`'s fields.
        a.ldr(R(15), R(13), FRAMES_BASE);
        a.mov_imm(R(9), FRAME_SIZE);
        a.madd(R(15), R(14), R(9), R(15));
        a.add_imm(R(14), R(14), 1);
        a.str(R(14), R(13), FRAMES_LEN);
        a.ldr(R(9), R(13), FRAMES_GENERATION);
        a.add_imm(R(9), R(9), 1);
        a.str(R(9), R(13), FRAMES_GENERATION);
        a.str(R(9), R(15), frame!(generation));
        a.ldr(R(9), CTX, ctx!(epoch));
        a.ldr(R(9), R(9), 0);
        a.str(R(9), R(15), frame!(epoch));
        a.mov_imm(R(9), u64::from(FrameKind::METHOD_TAG));
        a.strb(R(9), R(15), frame!(kind));
        a.str(R(10), R(15), frame!(code));
        a.str(R(11), R(15), frame!(bytecodes));
        a.str(R(0), R(15), frame!(receiver));
        a.stp(SP, SP, R(15), frame!(closure) as i32);
        a.stp(SP, SP, R(15), frame!(home) as i32);
        // `pc` 0 and `base` (the first argument), one word.
        a.sub_imm(R(12), R(12), arity);
        a.lsl_imm(R(9), R(12), 32);
        a.str(R(9), R(15), frame!(pc));
        // `num_temps`, the marker `None` (its tag and payload 0) and `jit_cont_pc` none, one
        // word.
        a.ldrh(R(9), R(3), ic!(temps));
        a.orr_imm(R(9), R(9), 0xFFFF_FFFF_0000_0000);
        a.str(R(9), R(15), frame!(num_temps));
        // The code field: the callee's index under the worker's flush count; no continuation.
        a.ldr(R(9), CTX, ctx!(flush));
        a.lsl_imm(R(9), R(9), 32);
        a.orr(R(9), R(9), R(7));
        a.str(R(9), R(15), frame!(jit_index));
        a.str(SP, R(15), frame!(jit_cont));
        // `nil` for the temporaries beyond the arguments.
        a.ldrh(R(9), R(3), ic!(temps));
        a.sub_imm(R(9), R(9), arity);
        a.ldr(R(10), CTX, ctx!(nil));
        let fill = a.label();
        let filled = a.label();
        a.bind(fill);
        a.cbz(R(9), filled);
        a.str_post(R(10), ST, 8);
        a.sub_imm(R(9), R(9), 1);
        a.b(fill);
        a.bind(filled);
        a.mov(FP, R(15));
        a.add_lsl(TB, SB, R(12), 3);
        a.ldr(T16, R(3), ic!(entry));
        a.br(T16);
        if !sup {
            // The site's other entries, 96 bytes a block.
            a.bind(others);
            a.ldr_w(R(5), R(3), ic!(more));
            a.cbz(R(5), slow);
            a.add_lsl(R(5), R(5), R(5), 1);
            a.ldr(R(3), CTX, ctx!(ic_more));
            a.add_lsl(R(3), R(3), R(5), 5);
            for k in 0..MORE_ENTRIES {
                if k > 0 {
                    a.add_imm(R(3), R(3), size_of::<IcEntry>() as u32);
                }
                a.ldr_w(R(5), R(3), ic!(key));
                a.cmp_w(R(5), R(4));
                a.b_cond(Cond::Eq, hit);
            }
        }
        a.bind(slow);
        let depth_after = depth - arity;
        self.send_helper(kind, arity, u64::from(site), depth_after, done);
        self.a.bind(done);
    }

    /// `returnMethod` or `returnBlock` at `pc` (A.5, B.1): linked when the frame carries no marker,
    /// the process's handler list is empty and the caller is a method or block activation without
    /// a marker whose code field is current and whose continuation this worker's table holds for
    /// its `pc`, with the caller's operands and room as that continuation expects them; a
    /// materialised frame's `pc` stored into its `Context` first, as `return_from_top` does. Else
    /// the interpreter returns.
    fn ret(&mut self, pc: u32, next: u32) {
        let stub = self.step_stub(pc, EXIT_STEP_RETURN);
        let linked = self.pending + 1;
        self.pending = 0;
        let plain = self.a.label();
        let a = &mut self.a;
        a.ldr(R(9), CTX, ctx!(handlers_empty));
        a.cbz(R(9), stub);
        a.ldrb(R(9), FP, frame!(marker));
        a.cbnz_w(R(9), stub);
        a.ldr(R(0), FP, frame!(context));
        a.cbz(R(0), plain);
        // `return_from_top`'s store of the `pc` into the materialised context (`rt_set_slot`: the
        // slot's check, a completed value refused), a SmallInteger.
        self.checked_object(context::PC as u32, stub);
        self.tag();
        self.a.cmp_imm(R(5), Tag::VALUE.0);
        self.a.b_cond(Cond::Eq, stub);
        let pc_value = Oop::small_integer(i64::from(next)).map_or(0, Oop::raw);
        self.a.mov_imm(R(10), pc_value);
        // ADR-037 C.5: the `pc` is an immediate, which escapes nothing.
        self.emit_immediate_store(R(10), R(1), BODY + 8 * context::PC as u32, stub);
        let a = &mut self.a;
        a.bind(plain);
        // The caller: the record below the top.
        a.ldr(R(13), CTX, ctx!(frames));
        a.ldr(R(14), R(13), FRAMES_LEN);
        a.cmp_imm(R(14), 2);
        a.b_cond(Cond::Lo, stub);
        a.ldr(R(15), R(13), FRAMES_BASE);
        a.sub_imm(R(12), R(14), 2);
        a.mov_imm(R(9), FRAME_SIZE);
        a.madd(R(12), R(12), R(9), R(15));
        a.ldrb(R(9), R(12), frame!(kind));
        a.cmp_imm(R(9), u32::from(FrameKind::BLOCK_TAG));
        a.b_cond(Cond::Hi, stub);
        a.ldrb(R(9), R(12), frame!(marker));
        a.cbnz_w(R(9), stub);
        // Its code field current, its continuation's ordinal and `pc`.
        a.ldr_w(R(9), R(12), frame!(jit_flush));
        a.ldr(R(10), CTX, ctx!(flush));
        a.cmp_w(R(9), R(10));
        a.b_cond(Cond::Ne, stub);
        a.ldr(R(9), R(12), frame!(jit_cont));
        a.cbz(R(9), stub);
        a.sub_imm(R(9), R(9), 1);
        a.ldr_w(R(6), R(12), frame!(pc));
        a.ldr_w(R(7), R(12), frame!(jit_cont_pc));
        a.cmp_w(R(6), R(7));
        a.b_cond(Cond::Ne, stub);
        // The continuation in this worker's table: entry `jit_index`'s records, the ordinal below
        // their count, its `pc` the caller's, its address set.
        a.ldr_w(R(10), R(12), frame!(jit_index));
        a.ldr(R(11), CTX, ctx!(conts_len));
        a.cmp(R(10), R(11));
        a.b_cond(Cond::Hs, stub);
        a.ldr(R(11), CTX, ctx!(conts));
        a.add_lsl(R(11), R(11), R(10), 4);
        a.ldp(R(10), R(11), R(11), offset_of!(ContTable, records) as i32);
        a.cmp(R(9), R(11));
        a.b_cond(Cond::Hs, stub);
        a.add_lsl(R(10), R(10), R(9), 5);
        a.ldr_w(R(7), R(10), offset_of!(crate::Cont, pc) as u32);
        a.cmp_w(R(7), R(6));
        a.b_cond(Cond::Ne, stub);
        a.ldr(T16, R(10), offset_of!(crate::Cont, address) as u32);
        a.cbz(T16, stub);
        // The returning frame's receiver slot, below the value stack's length.
        a.ldr_w(R(9), FP, frame!(base));
        a.cbz(R(9), stub);
        a.sub_imm(R(9), R(9), 1);
        a.sub(R(8), ST, SB);
        a.lsr_imm(R(8), R(8), 3);
        a.cmp(R(9), R(8));
        a.b_cond(Cond::Hs, stub);
        // The caller's operands as the continuation expects them: its length after the return,
        // and room for its deepest point.
        a.ldr_w(R(8), R(12), frame!(base));
        a.ldr_w(R(7), R(10), offset_of!(crate::Cont, temps) as u32);
        a.add(R(8), R(8), R(7));
        a.ldr_w(R(7), R(10), offset_of!(crate::Cont, depth) as u32);
        a.add(R(8), R(8), R(7));
        a.add_imm(R(7), R(9), 1);
        a.cmp(R(7), R(8));
        a.b_cond(Cond::Ne, stub);
        a.ldr(R(7), CTX, ctx!(stack));
        a.ldr(R(7), R(7), STACK_CAP);
        a.sub(R(7), R(7), R(8));
        a.ldr_w(R(6), R(10), offset_of!(crate::Cont, room) as u32);
        a.cmp(R(7), R(6));
        a.b_cond(Cond::Lo, stub);
        // `return_value`: the value into the receiver's slot, the frame popped (no drop hook for a
        // method or block activation, no handler to prune), the caller on top.
        a.ldur(R(0), ST, -8);
        a.str_idx(R(0), SB, R(9));
        a.add_lsl(ST, SB, R(8), 3);
        a.sub_imm(R(14), R(14), 1);
        a.str(R(14), R(13), FRAMES_LEN);
        a.mov(FP, R(12));
        a.ldr_w(R(9), FP, frame!(base));
        a.add_lsl(TB, SB, R(9), 3);
        charge(a, linked);
        a.br(T16);
    }

    /// What the fast path of `s` left, `x0` and `x1` as it found them: to `found` with the answer in `x2`
    /// where the Float routine has one, and on where the send has to find it.
    fn floats(&mut self, s: SpecialSelector, found: Label) {
        if let Some(routine) = float_routine_of(s) {
            self.a.mov_imm(T16, self.helpers.floats[routine] as u64);
            self.a.blr(T16);
            self.a.cbnz(R(2), found);
        }
    }

    /// A SmallInteger or identity fast path of `sendSpecial` (A.5) on `x0` (the receiver) and
    /// `x1` (the argument), as the interpreter's `special_fast_path` computes it: the result in
    /// `x2`, every other case to `slow`.
    fn special_fast(&mut self, s: SpecialSelector, slow: Label) {
        use SpecialSelector as S;
        let a = &mut self.a;
        // `tst` and `b.cond` rather than `tbz` (the review's finding 3 of slice WS-J1a): `slow`
        // may lie beyond `tbz`'s 32 KiB in a large method.
        let ints = |a: &mut Asm| {
            a.tst_imm(R(0), 1);
            a.b_cond(Cond::Eq, slow);
            a.tst_imm(R(1), 1);
            a.b_cond(Cond::Eq, slow);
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
                // Equal words are identical; two different immediates are not; and since the
                // administrator's decision D190 nil is not identical to any other immediate or
                // reference (no class answers `==` itself, no second `UndefinedObject` exists:
                // ADR-036's notes of slice WS-K93). A deferred word, the null word, or a reference
                // paired with anything but nil goes to the helper, which asks
                // `Interpreter::identical`.
                let same = a.label();
                a.cmp(R(0), R(1));
                a.b_cond(Cond::Eq, same);
                a.ldr(R(6), CTX, ctx!(nil));
                for r in [R(0), R(1)] {
                    let next = a.label();
                    a.and_imm(R(5), r, Oop::TAG_MASK);
                    a.cmp_imm(R(5), Oop::TAG_DEFERRED as u32);
                    a.b_cond(Cond::Eq, slow);
                    a.cbnz(R(5), next);
                    // A reference (or the null word): only beside nil.
                    a.cbz(r, slow);
                    a.cmp(R(0), R(6));
                    a.b_cond(Cond::Eq, next);
                    a.cmp(R(1), R(6));
                    a.b_cond(Cond::Ne, slow);
                    a.bind(next);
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

/// The instructions left to the interpreter, with their exit's cause: A.5's "always" row, the
/// ones the templates do not compile — `createBlock` with copied values, which the interpreter
/// refuses too —, and an index the method does not have (`temps` temporaries, `literals`
/// literals).
fn exit_cause(ins: &Instruction, temps: usize, literals: usize) -> Option<u32> {
    use Instruction as I;
    match *ins {
        I::ReturnNonLocal => Some(EXIT_STEP_NONLOCAL),
        // §28.3 (slice WS-LY2): at each access the interpreter asks where the receiver has the
        // variable.
        I::PushReceiverVariableByName(_)
        | I::StoreReceiverVariableByName(_)
        | I::PopStoreReceiverVariableByName(_) => Some(EXIT_STEP_INSTR),
        I::PushThisContext => Some(EXIT_STEP_CONTEXT),
        I::StoreGlobal(_) | I::PopStoreGlobal(_) => Some(EXIT_STEP_STORE),
        I::Send { selector, .. } | I::SuperSend { selector, .. } => {
            (usize::from(selector) >= literals).then_some(EXIT_STEP_SEND)
        }
        I::CreateBlock { block, copied } => {
            (copied != 0 || usize::from(block) >= literals).then_some(EXIT_STEP_INSTR)
        }
        I::PushLiteral(n) | I::PushGlobal(n) => {
            (usize::from(n) >= literals).then_some(EXIT_STEP_INSTR)
        }
        I::PushTemporary(n)
        | I::StoreTemporary(n)
        | I::PopStoreTemporary(n)
        | I::PopBindTemporary(n) => (usize::from(n) >= temps).then_some(EXIT_STEP_INSTR),
        I::PushOuterTemporary { level, .. }
        | I::StoreOuterTemporary { level, .. }
        | I::PopStoreOuterTemporary { level, .. } => (level == 0).then_some(EXIT_STEP_INSTR),
        _ => None,
    }
}

/// Whether the instruction polls (B.3): `send`, `superSend`, `sendSpecial`, `jumpBackward`.
fn is_poll(ins: &Instruction) -> bool {
    use Instruction as I;
    matches!(
        ins,
        I::SendSpecial(_) | I::JumpBackward(_) | I::Send { .. } | I::SuperSend { .. }
    )
}

/// The instructions whose check can miss (an exit at the instruction, executed by the
/// interpreter), after which an entry point lets compiled code take over at once.
fn can_miss(ins: &Instruction) -> bool {
    use Instruction as I;
    matches!(
        ins,
        I::PushTemporary(_)
            | I::StoreTemporary(_)
            | I::PopStoreTemporary(_)
            | I::PopBindTemporary(_)
            | I::PushReceiverVariable(_)
            | I::StoreReceiverVariable(_)
            | I::PopStoreReceiverVariable(_)
            | I::PushLiteral(_)
            | I::PushGlobal(_)
            | I::PushOuterTemporary { .. }
            | I::StoreOuterTemporary { .. }
            | I::PopStoreOuterTemporary { .. }
    )
}

/// A method's bytecodes as every architecture's templates compile them (shared since slice
/// WS-J2a, so that arm64's and x86-64's give one method the same entry points with the same
/// depths and the same continuations): the decoded instructions — each with its `pc` and the `pc`
/// after it —, each `pc`'s instruction, the operand depth before each instruction (`None` where
/// no path from `pc` 0 reaches it) and the deepest, the entry points (B.1) and the jumps' targets.
pub(crate) struct Analysis {
    pub(crate) instrs: Vec<(u32, Instruction, u32)>,
    pub(crate) index_of: Vec<Option<usize>>,
    pub(crate) depth: Vec<Option<u32>>,
    pub(crate) max_depth: u32,
    pub(crate) is_entry: Vec<bool>,
    pub(crate) is_target: Vec<bool>,
    temps: usize,
    literals: usize,
}

impl Analysis {
    /// The exit's cause of an instruction left to the interpreter ([`exit_cause`]).
    pub(crate) fn exit_cause(&self, ins: &Instruction) -> Option<u32> {
        exit_cause(ins, self.temps, self.literals)
    }
}

/// Decodes `info`'s bytecodes and finds their depths, entry points and jumps' targets
/// ([`Analysis`]); a method that does not decode or verify is refused.
pub(crate) fn analyse(info: &MethodInfo<'_>) -> Result<Analysis, CompileError> {
    use Instruction as I;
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
    // Entry points (B.1), at reached instructions alone.
    let mut is_entry = vec![false; code.len() + 1];
    let mut is_target = vec![false; code.len() + 1];
    is_entry[0] = true;
    for &(pc, ins, next) in &instrs {
        if is_poll(&ins) {
            is_entry[pc as usize] = true;
        }
        if is_site(&ins)
            || matches!(ins, I::JumpIfTrue(_) | I::JumpIfFalse(_))
            || exit_cause(&ins, temps, literals).is_some()
            || (ENTRY_AFTER_MISS && can_miss(&ins))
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
    Ok(Analysis {
        instrs,
        index_of,
        depth,
        max_depth,
        is_entry,
        is_target,
        temps,
        literals,
    })
}

/// The entry points' table and the send sites' continuations of compiled code (shared since
/// slice WS-J2a): every entry point whose label `at` answers — its entry's and its resumption's
/// byte offsets — with the depth there, sorted by `pc`; and each site's continuation, the entry
/// point at the `pc` after it (`site_nexts`, by ordinal; bound where the site is reached), else
/// none.
pub(crate) fn tables(
    an: &Analysis,
    site_nexts: &[u32],
    at: impl Fn(usize) -> Option<(u32, u32)>,
) -> (Vec<OutEntry>, Vec<OutCont>) {
    let mut entries = Vec::new();
    for (pc, e) in an.is_entry.iter().enumerate() {
        if !*e {
            continue;
        }
        let Some(d) = an.index_of[pc].and_then(|k| an.depth[k]) else {
            continue;
        };
        let Some((entry, resume)) = at(pc) else {
            continue;
        };
        entries.push(OutEntry {
            pc: pc as u32,
            entry,
            resume,
            depth: d,
        });
    }
    let conts = site_nexts
        .iter()
        .map(|&next| {
            entries.binary_search_by_key(&next, |e| e.pc).ok().map_or(
                OutCont {
                    entry: u32::MAX,
                    pc: next,
                    depth: 0,
                },
                |k| OutCont {
                    entry: entries[k].entry,
                    pc: next,
                    depth: entries[k].depth,
                },
            )
        })
        .collect();
    (entries, conts)
}

/// Compiles `info`'s bytecodes for `mode`; `stress` compiles B.1's exit stress (every entry point
/// exits once before it runs), `exit` is the trampoline's exit, `helper` the helper trampoline,
/// `sites` the first send site's number in the inline caches.
// The off form: the tests' entry; the region compiles through `compile_as`.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn compile(
    info: &MethodInfo<'_>,
    stress: bool,
    exit: usize,
    helper: usize,
    helpers: Helpers,
    sites: u32,
    mode: CodeMode,
) -> Result<Output, CompileError> {
    compile_as(
        info, stress, exit, helper, helpers, sites, mode, false, false,
    )
}

/// [`compile`] with ADR-037 C.3's predicate before every reference store when `local` (slice
/// WS-Y2; `--low-latency`'s `Plain` code): [`compile`] is the form without it.
#[cfg_attr(target_arch = "x86_64", allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn compile_as(
    info: &MethodInfo<'_>,
    stress: bool,
    exit: usize,
    helper: usize,
    helpers: Helpers,
    sites: u32,
    mode: CodeMode,
    local: bool,
    heap_span: bool,
) -> Result<Output, CompileError> {
    use Instruction as I;
    debug_assert!(bitmask_imm(OFFSET_MASK).is_some());
    let an = analyse(info)?;
    let code_len = info.bytecodes.len();
    let (instrs, depth, is_entry, is_target) = (&an.instrs, &an.depth, &an.is_entry, &an.is_target);
    let max_depth = an.max_depth;
    let mut cx = Cx {
        a: Asm::new(),
        helpers,
        exit,
        helper,
        stress,
        mode,
        local,
        heap_span,
        local_stores: 0,
        pending: 0,
        reserve: max_depth + 1,
        stubs: Vec::new(),
        slow_stores: Vec::new(),
        method_exit: Label(0),
        fatal: Label(0),
        labels: vec![None; code_len + 1],
        resume: vec![None; code_len + 1],
    };
    cx.method_exit = cx.a.label();
    cx.fatal = cx.a.label();
    // The send sites' continuations: the `pc` after each site, by ordinal.
    let mut site_nexts: Vec<u32> = Vec::new();
    for (k, &(pc, ins, next)) in instrs.iter().enumerate() {
        let entry = is_entry[pc as usize];
        if entry || is_target[pc as usize] {
            cx.flush();
            let l = cx.label_at(pc);
            cx.a.bind(l);
        }
        let ordinal = if is_site(&ins) {
            site_nexts.push(next);
            Some(site_nexts.len() as u32 - 1)
        } else {
            None
        };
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
        if let Some(cause) = an.exit_cause(&ins) {
            let s = cx.step_stub(pc, cause);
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
                let pop = matches!(ins, I::PopStoreReceiverVariable(_));
                // `InAttempt` (slice WS-J3b1): the window's test before the store, a miss to the
                // store helper, which undo-logs as `log_owned` does.
                let slow = (mode == CodeMode::InAttempt)
                    .then(|| cx.slow_store(pc, next, u32::from(n), pop));
                cx.a.ldur(R(10), ST, -8);
                cx.a.ldr(R(0), FP, frame!(receiver));
                cx.barrier_in(u32::from(n), true, miss, slow.map(|(l, _)| l), false);
                if pop {
                    cx.a.sub_imm(ST, ST, 8);
                }
                if let Some((_, done)) = slow {
                    cx.a.bind(done);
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
                // `InAttempt` (slice WS-J3b1): a sealed binding's read compares the code epoch.
                let sealed = mode == CodeMode::InAttempt;
                cx.barrier_in(global_binding::VALUE as u32, false, miss, None, sealed);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::PushOuterTemporary { level, index } => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let slot = context::NAMED_SLOTS as u32 + u32::from(index);
                cx.outer(level, slot, miss);
                cx.ldr_any(R(8), R(1), BODY + 8 * slot);
                cx.push(R(8));
                cx.pending += 1;
            }
            I::StoreOuterTemporary { level, index }
            | I::PopStoreOuterTemporary { level, index } => {
                // Slice WS-J1b (A.5): the outer context's slot through `rt_set_owned_slot`'s
                // `Plain` form, the trusted store (the slot's check, a completed value refused),
                // the store site's helper.
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let slot = context::NAMED_SLOTS as u32 + u32::from(index);
                let pop = matches!(ins, I::PopStoreOuterTemporary { .. });
                // `InAttempt` (slice WS-J3b1): a context older than the attempt's innermost label
                // is undo-logged (C.3) — outside the window, the store helper.
                let slow =
                    (mode == CodeMode::InAttempt).then(|| cx.slow_store(pc, next, slot, pop));
                cx.outer(level, slot, miss);
                cx.tag();
                cx.a.cmp_imm(R(5), Tag::VALUE.0);
                cx.a.b_cond(Cond::Eq, miss);
                cx.a.ldur(R(10), ST, -8);
                if let Some((l, _)) = slow {
                    cx.window(l);
                }
                cx.emit_ref_store(R(10), R(1), BODY + 8 * slot, miss);
                if pop {
                    cx.a.sub_imm(ST, ST, 8);
                }
                if let Some((_, done)) = slow {
                    cx.a.bind(done);
                }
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
                if mode == CodeMode::InAttempt {
                    // ADR-019 B.10 (slice WS-J3b1): after the poll, as `step::<InAttempt>`
                    // compares; a change exits at the jump, its charge given back (the review's
                    // finding 4: the poll charged it), and the interpreter's step retries.
                    let changed = cx.stub(pc, EXIT_STEP_MISS, -1);
                    cx.attempt_epoch_check(changed, R(9), R(10));
                }
                let t = cx.label_at(next - u32::from(dd));
                cx.a.b(t);
            }
            I::Send { selector, arity } | I::SuperSend { selector, arity } => {
                cx.poll(pc);
                let ordinal = ordinal.expect("a site");
                let kind = if matches!(ins, I::SuperSend { .. }) {
                    SendKind::Super(u32::from(selector))
                } else {
                    SendKind::Literal(u32::from(selector))
                };
                cx.send(next, ordinal, sites + ordinal, kind, u32::from(arity), d);
            }
            I::SendSpecial(s) => {
                cx.poll(pc);
                let ordinal = ordinal.expect("a site");
                let miss = cx.a.label();
                let found = cx.a.label();
                let done = cx.a.label();
                cx.a.ldp(R(0), R(1), ST, -16);
                cx.special_fast(s, miss);
                cx.a.bind(found);
                cx.a.stur(R(2), ST, -16);
                cx.a.sub_imm(ST, ST, 8);
                cx.a.b(done);
                cx.a.bind(miss);
                cx.floats(s, found);
                // Slice WS-J1b: the case without a fast path sent by the helper, as the
                // interpreter's instruction sends the special selector (no inline cache).
                cx.send_frame(next, ordinal);
                cx.send_helper(SendKind::Special(s.index()), 1, NO_SITE, d - 1, done);
                cx.a.bind(done);
            }
            I::ReturnMethod | I::ReturnBlock => {
                cx.ret(pc, next);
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
            // The rest is `exit_cause`'s.
            _ => {
                let s = cx.step_stub(pc, EXIT_STEP_INSTR);
                cx.a.b(s);
                cx.pending = 0;
            }
        }
    }
    // Falling off the end: the interpreter's decode at the end answers what it answers.
    let end = cx.step_stub(code_len as u32, EXIT_STEP_INSTR);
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
    // `InAttempt` stores outside the window (slice WS-J3b1): `createBlock`'s discipline (ADR-036's
    // notes of the slice) — the store charged and the frame's `pc` the instruction's before
    // the call; the helper pops and advances the `pc` on a store, gives the charge back on a
    // refusal ([`EXIT_STEP_MISS`]: the interpreter executes the instruction). After a store the
    // charge is given back in the register too, so that this half joins the inline one at `done`
    // with the same charge pending (the helper counted it into the steps already).
    let slow_stores = std::mem::take(&mut cx.slow_stores);
    for s in slow_stores {
        cx.a.bind(s.label);
        charge(&mut cx.a, s.charge);
        cx.a.mov_imm(R(1), u64::from(s.pc));
        cx.a.str_w(R(1), FP, frame!(pc));
        cx.a.mov(R(1), R(0));
        cx.a.mov_imm(R(2), u64::from(s.slot));
        cx.a.mov_imm(R(3), u64::from(s.next) | (u64::from(s.pop) << 32));
        let helper = cx.helpers.store;
        cx.call(helper);
        let exit = cx.method_exit;
        cx.a.cbnz(R(0), exit);
        give_back(&mut cx.a, s.charge);
        cx.a.b(s.done);
    }
    let (method_exit, fatal) = (cx.method_exit, cx.fatal);
    cx.a.bind(fatal);
    cx.a.mov_imm(R(0), u64::from(EXIT_FATAL));
    cx.a.bind(method_exit);
    cx.a.mov_imm(T16, cx.exit as u64);
    cx.a.br(T16);
    cx.a.finish().map_err(|_| CompileError::Unresolved)?;
    let (entries, conts) = tables(&an, &site_nexts, |pc| {
        let at = cx.a.offset_of(cx.labels[pc]?)?;
        let resume = cx.resume[pc].and_then(|r| cx.a.offset_of(r)).unwrap_or(at);
        Some((4 * at, 4 * resume))
    });
    Ok(Output {
        bytes: cx.a.bytes(),
        entries,
        conts,
        max_depth,
        local_stores: cx.local_stores,
    })
}

#[cfg(all(
    test,
    any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )
))]
/// The interpreter's `special_fast_path` (`mt-interp`'s `exec.rs`), as the model: `None` for
/// the send; `t`, `f` and `nil` the three objects' words.
pub(crate) fn special_model(
    s: SpecialSelector,
    a: Oop,
    b: Oop,
    t: Oop,
    f: Oop,
    nil: Oop,
) -> Option<Oop> {
    use SpecialSelector as S;
    let boolean = |v: bool| if v { t } else { f };
    match s {
        S::Identical | S::NotIdentical => {
            let identical = if a == b {
                true
            } else if ((a.is_immediate() || a == nil) && (b.is_immediate() || b == nil))
                || (a == nil && b.is_reference())
                || (b == nil && a.is_reference())
            {
                false
            } else {
                return None;
            };
            Some(boolean(identical == (s == S::Identical)))
        }
        _ if a.is_small_float() || b.is_small_float() => {
            let number = |o: Oop| {
                o.small_float_value().or_else(|| {
                    let exact = |v: &i64| !compares(s) || (-(1 << 53)..1 << 53).contains(v);
                    o.small_integer_value().filter(exact).map(|v| v as f64)
                })
            };
            let (x, y) = (number(a)?, number(b)?);
            match s {
                S::Plus => Oop::small_float(x + y),
                S::Minus => Oop::small_float(x - y),
                S::Times => Oop::small_float(x * y),
                S::Divide => Oop::small_float(x / y),
                S::Less => Some(boolean(x < y)),
                S::Greater => Some(boolean(x > y)),
                S::LessOrEqual => Some(boolean(x <= y)),
                S::GreaterOrEqual => Some(boolean(x >= y)),
                S::Equal => Some(boolean(x == y)),
                S::NotEqual => Some(boolean(x != y)),
                S::IntegerDivide | S::Modulo | S::Identical | S::NotIdentical => None,
            }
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

/// The word the template tests give nil (`Ctx::nil`), a reference beside [`special_values`]' two.
#[cfg(all(
    test,
    any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )
))]
pub(crate) const SPECIAL_NIL: Oop = Oop::from_raw(0x1_0010);

/// The operands the special selectors' templates are tried on, against [`special_model`]: the
/// SmallInteger range's edges, characters, two references, nil's word ([`SPECIAL_NIL`]), the null
/// word, deferred words and generated integers.
#[cfg(all(
    test,
    any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(any(windows, target_os = "linux"), target_arch = "x86_64")
    )
))]
pub(crate) fn special_values() -> Vec<Oop> {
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
        (1 << 53) - 1,
        1 << 53,
        (1 << 53) + 1,
        1 - (1 << 53),
        -(1 << 53),
        -(1 << 53) - 1,
    ]
    .into_iter()
    .map(int)
    .collect();
    values.extend([
        Oop::character(65).unwrap(),
        Oop::character(66).unwrap(),
        Oop::from_raw(0x2_0000),
        Oop::from_raw(0x2_0040),
        SPECIAL_NIL,
        Oop::NULL,
        Oop::deferred(0, 1),
        Oop::deferred(3, 9),
    ]);
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..200 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        values.push(int((x as i64) >> 1 >> (x % 50)));
    }
    // Floats: the two zeros, those of integers, the ones beside the borders of what fits, some whose
    // product is a border, and any.
    let low = 2f64.powi(-127).to_bits();
    let high = 2f64.powi(129).to_bits();
    let borders = (1..4).flat_map(|k| [low + k, high - k]);
    let plain = [
        0.0,
        1.0,
        0.5,
        3.0,
        2f64.powi(53),
        2f64.powi(62),
        2f64.powi(-64),
        2f64.powi(-63),
        2f64.powi(64),
        2f64.powi(65),
    ];
    for bits in borders.chain(plain.map(f64::to_bits)) {
        for sign in [0, 1 << 63] {
            values.push(Oop::small_float(f64::from_bits(bits | sign)).expect("it fits"));
        }
    }
    for _ in 0..200 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        values.push(Oop::from_raw(x & !Oop::TAG_MASK | Oop::TAG_SMALL_FLOAT));
        // Near each other, so that their sums and differences are of every size.
        let near = f64::from_bits((1023 - x % 4) << 52 | x >> 12);
        values.push(Oop::small_float(if x & 16 == 0 { near } else { -near }).expect("it fits"));
    }
    values
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests {
    use super::*;
    use crate::Ctx;

    /// The template of `s` wrapped as `f(a, b, ctx) -> result or 0` (0, the null word, for the
    /// send), `x19` saved around it.
    fn template(
        region: &mut mt_platform::CodeRegion,
        at: usize,
        floats: FloatRoutines,
        s: SpecialSelector,
    ) -> usize {
        let mut cx = Cx {
            a: Asm::new(),
            helpers: Helpers {
                create_block: 0,
                send: 0,
                store: 0,
                floats,
            },
            exit: 0,
            helper: 0,
            stress: false,
            mode: CodeMode::Plain,
            local: false,
            heap_span: false,
            local_stores: 0,
            pending: 0,
            reserve: 1,
            stubs: Vec::new(),
            slow_stores: Vec::new(),
            method_exit: Label(0),
            fatal: Label(0),
            labels: Vec::new(),
            resume: Vec::new(),
        };
        cx.a.stp_pre(CTX, R(30), SP, -16);
        cx.a.mov(CTX, R(2));
        let miss = cx.a.label();
        let found = cx.a.label();
        let out = cx.a.label();
        cx.special_fast(s, miss);
        cx.a.bind(found);
        cx.a.mov(R(0), R(2));
        cx.a.b(out);
        cx.a.bind(miss);
        cx.floats(s, found);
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
        ctx.nil = SPECIAL_NIL.raw();
        let values = special_values();
        let prefix = prefix();
        region.write(0, &prefix.bytes).unwrap();
        let floats = prefix.floats.map(|at| region.base() + at);
        let mut at = prefix.bytes.len().next_multiple_of(16);
        for s in SpecialSelector::ALL {
            let f_at = template(&mut region, at, floats, s);
            at = region.published().next_multiple_of(16);
            // SAFETY: `f_at` is the code just published, which follows the C calling convention
            // (three arguments, the answer in `x0`), saves and restores `x19` and `x30`, writes
            // only scratch registers, calls only the routine of the trampolines before it, which does
            // the same, and reads only `ctx`'s `true_object`, `false_object` and `nil`.
            let fun = unsafe {
                std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, *mut Ctx) -> u64>(f_at)
            };
            for &a in &values {
                for &b in &values {
                    // SAFETY: as above; `ctx` lives across the call.
                    let got = unsafe { fun(a.raw(), b.raw(), &raw mut ctx) };
                    let want = special_model(s, a, b, t, f, SPECIAL_NIL).map_or(0, Oop::raw);
                    assert_eq!(got, want, "{s:?} {a:?} {b:?}");
                }
            }
        }
    }

    /// arm64's predicate run (slices WS-Y3, WS-Y5): `local_predicate` wrapped as
    /// `f(value, holder, ctx, kept) -> 1 or 0` — the value in `x10` and the holder's H0 address in
    /// `x1`, as the three stores hold them, the context in `x19` — answers `tests.rs`' C.3 model
    /// over [`local_cases`](crate::tests::local_cases), the same stores x86-64's predicate is held
    /// to, and keeps the store's `x10` and `x1`, which the probe writes to `kept` after it (the
    /// review RV-Y5).
    #[test]
    fn the_local_predicate_answers_c3s_model() {
        let mut region = mt_platform::CodeRegion::new(1 << 16).expect("a MAP_JIT region");
        let mut cx = Cx {
            a: Asm::new(),
            helpers: Helpers {
                create_block: 0,
                send: 0,
                store: 0,
                floats: FLOATS,
            },
            exit: 0,
            helper: 0,
            stress: false,
            mode: CodeMode::Plain,
            local: true,
            heap_span: true,
            local_stores: 0,
            pending: 0,
            reserve: 1,
            stubs: Vec::new(),
            slow_stores: Vec::new(),
            method_exit: Label(0),
            fatal: Label(0),
            labels: Vec::new(),
            resume: Vec::new(),
        };
        cx.a.stp_pre(CTX, R(30), SP, -16);
        cx.a.mov(CTX, R(2));
        cx.a.mov(R(10), R(0));
        let slow = cx.a.label();
        let out = cx.a.label();
        cx.local_predicate(R(10), R(1), slow);
        cx.a.movz(R(0), 1, 0);
        cx.a.b(out);
        cx.a.bind(slow);
        cx.a.movz(R(0), 0, 0);
        cx.a.bind(out);
        cx.a.str(R(10), R(3), 0);
        cx.a.str(R(1), R(3), 8);
        cx.a.ldp_post(CTX, R(30), SP, 16);
        cx.a.ret();
        cx.a.finish().unwrap();
        let bytes = cx.a.bytes();
        region.write(0, &bytes).unwrap();
        region.publish(bytes.len()).unwrap();
        // SAFETY: the code just published, which follows the C calling convention (four
        // arguments, the answer in `x0`), saves and restores `x19` and `x30`, writes only `x0`,
        // `x2`, `x10`, `x16` and `x17` besides and the two words at `kept`, and reads only `ctx`'s
        // `local_base`, `spaces[3]`, `local_owner`, `running_domain` and `local_escaped`, the word
        // `spaces[3][1]` names, the owner table's words and the escaped bitmap's.
        let fun = unsafe {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(u64, u64, *mut Ctx, *mut [u64; 2]) -> u64,
            >(region.base())
        };
        let mut tried = 0;
        for (tables, stores) in crate::tests::local_cases() {
            let mut ctx = Ctx::new(0);
            tables.lend(&mut ctx);
            for (value, holder) in stores {
                let mut kept = [0u64; 2];
                // SAFETY: as above; `ctx`, the tables it names and `kept` live across the call.
                let got = unsafe { fun(value, holder, &raw mut ctx, &raw mut kept) };
                let want = u64::from(tables.model(value, holder));
                assert_eq!(got, want, "value {value:#x}, holder {holder:#x}");
                assert_eq!(kept, [value, holder], "the store's x10 and x1 kept");
                tried += 1;
            }
        }
        assert!(tried > 1000, "{tried}");
    }
}
