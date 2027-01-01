//! The x86-64 templates (ADR-036 A.5 as slices J1a and J1b build them on arm64, slice WS-J2a's
//! x86-64 half): one method's or block's bytecodes to x86-64 code over the interpreter's frame
//! record and value stack. The code of a method knows no calling convention: it jumps, and the two
//! trampolines alone stand between it and Rust, in Microsoft's x64 convention on Windows and in System V's
//! on Linux ([`Convention`]; slice WS-JL).
//! Every method gets the entry points, depths and continuations `compile.rs`'s shared analysis
//! gives it ([`analyse`], [`tables`]), as on arm64; the templates compute what arm64's compute,
//! instruction for instruction, in this architecture's forms. Compiled on every system and tested
//! as bytes everywhere (the golden listing, `crates/mt-jit/golden/x64.lst`); run on Windows and Linux on
//! x86-64.
//!
//! **Registers** (ADR-036's notes of slice WS-J2a): `rbx` the context ([`Ctx`]), `r12` the value
//! stack's base, `r14` its top (the next free slot), `r15` the top frame record, `rsi` its
//! temporaries (`&stack[frame.base]`), `rdi` the quantum's budget left, `r13` the worker's
//! attention word's address — all callee-saved under Microsoft's convention, which the entry
//! trampoline saves. System V's lets a helper change `rsi` and `rdi`; compiled code loads both again after
//! every helper's call, as it does all of these but `rbx`, which both conventions keep. `rax`, `rcx`, `rdx`, `r8`–`r11` and `rbp` are scratch; `rsp` stays where the
//! entry put it, 16-aligned. A helper call writes the value stack's length, the budget and the
//! code's reserve back first and reloads every pinned register after; no oop lives in a register
//! across a helper call or an exit (B.2).
//!
//! **Calls** (C.3's CET note). The only `call`s are Rust's into the entry trampoline and the
//! helper trampoline's into a helper, each returned from by `ret` once: compiled code reaches the
//! helper trampoline, the exit, methods and continuations by jumps, and the helper trampoline
//! returns into compiled code by a jump to the return point compiled code gave it (`r11`).
//!
//! **Steps, entry points, sends and returns** as `compile.rs` says for arm64.
//!
//! **Modes** (ADR-036 D.3 as built; slice WS-J3b2, arm64's of WS-J3b1 carried over): `InAttempt`
//! code compares the attempt's code epoch (`Ctx::attempt_epoch`) with the session's at an inline
//! cache's hit, after a backward jump's poll and at a sealed binding's read, and tests the object
//! of `storeReceiverVariable` and `storeOuterTemporary` against the window (`Ctx::own_lo`,
//! `Ctx::own_hi`) — a compare of `rax` with the context's words —, a miss calling the store
//! helper through the helper trampoline, whose frame and unwind data are the other helpers'.

use std::mem::offset_of;

use mt_bytecode::layout::method;
use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::layout::{IMAGE_SHARED_TAG, context, global_binding};
use mt_core::{Header0, Header1, Oop, Tag};
use mt_process::{Frame, FrameKind};

use crate::compile::{
    BODY, CACHE_WAYS, CLASS_SHIFT, CLASS_WIDTH, CompileError, FLOAT_SPECIALS, FORMAT_SHIFT,
    FORMAT_WIDTH, FRAME_SIZE, FRAMES_BASE, FRAMES_CAP, FRAMES_GENERATION, FRAMES_LEN, MethodInfo,
    OFFSET_MASK, OOP_KINDS, Output, Prefix, SIZE_SHIFT, SIZE_WIDTH, SPACE_SHIFT, SPACES_IN_SPAN,
    STACK_BASE, STACK_CAP, STACK_LEN, analyse, float_routine_of, is_site, tables,
};
use crate::x64::regs::*;
use crate::x64::{Alu, Asm, Cond, FloatOp, Label, Mem, Reg, Shift, Size, Xmm};
use crate::{
    CodeMode, ContTable, Ctx, EXIT_BUDGET, EXIT_CAUSES, EXIT_FATAL, EXIT_STEP_BOOL,
    EXIT_STEP_INSTR, EXIT_STEP_MISS, EXIT_STEP_POLL, EXIT_STEP_RETURN, EXIT_STRESS, Helpers,
    IMMEDIATE_KEY, IcEntry, MORE_ENTRIES, NO_SITE, SUPER_KEY, SendKind,
};

const CTX: Reg = RBX;
const SB: Reg = R12;
const ST: Reg = R14;
const FP: Reg = R15;
const TB: Reg = RSI;
const BG: Reg = RDI;
const AT: Reg = R13;
/// `locate`'s answer beside the H0 address: the bytes from H0 to the space's allocated top
/// (`compile.rs`'s `ROOM`).
const ROOM: Reg = R11;

macro_rules! ctx {
    ($f:ident) => {
        offset_of!(Ctx, $f) as i32
    };
}

macro_rules! frame {
    ($f:ident) => {
        offset_of!(Frame, $f) as i32
    };
}

macro_rules! ic {
    ($f:ident) => {
        offset_of!(IcEntry, $f) as i32
    };
}

fn m(base: Reg, disp: i32) -> Mem {
    Mem::at(base, disp)
}

/// A compile-time quantity as a displacement or an immediate: every one the templates use fits
/// (offsets into the context, a frame record or an object's first 2^24 slots; charges, counts and
/// `pc`s of a method that decoded), which the conversion checks.
fn imm(v: impl TryInto<i32>) -> i32 {
    v.try_into()
        .unwrap_or_else(|_| panic!("an immediate beyond 32 bits"))
}

/// How Rust calls the entry trampoline and how the helper trampoline calls Rust: what `extern "C"` means on
/// the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Convention {
    /// Windows: the arguments in `rcx`, `rdx`, `r8`, `r9` and on the stack above 32 bytes that belong to the
    /// callee; an answer of two words through a pointer that comes first.
    Microsoft,
    /// Linux: the arguments in `rdi`, `rsi`, `rdx`, `rcx`, `r8`; an answer of two words in `rax` and `rdx`.
    SystemV,
}

impl Convention {
    /// This system's.
    const HERE: Convention = if cfg!(windows) {
        Convention::Microsoft
    } else {
        Convention::SystemV
    };
}

/// The trampolines (B.1, B.6), the region's first bytes, never flushed:
///
/// - **the entry** `enter(ctx, target)` (Microsoft's convention: `rcx`, `rdx`; System V's: `rdi`, `rsi`),
///   which saves the
///   eight callee-saved registers it uses, keeps `rsp` 16-aligned below them, executes `cpuid`
///   when the context asks (B.6), loads the pinned registers and jumps to `target`;
/// - **the exit**, which compiled code jumps to with the cause in `rax`: it writes the value
///   stack's length and the budget back, restores the callee-saved registers and returns the
///   cause;
/// - **the helper trampoline**, which compiled code jumps to with the helper's address in `r10`,
///   its return point in `r11` and the helper's arguments after the context in `r8`, `r9`, `rax`
///   and `rdx`: it calls the helper — under Microsoft's convention the 16-byte answer through the hidden
///   pointer in `rcx`, the
///   context in `rdx`, the third and fourth arguments above the shadow space; under System V's all in
///   registers — and jumps back to
///   the return point with the answer's first word in `rax`, after `cpuid` when its second word
///   asks — unless the answer is `ABORT`: then it leaves through the exit's restoring half with
///   the cause the second word names, never returning into compiled code.
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
pub(crate) fn prefix() -> Prefix {
    prefix_for(Convention::HERE)
}

/// [`prefix`] for `convention`.
pub(crate) fn prefix_for(convention: Convention) -> Prefix {
    prefix_with(Asm::new(), convention).0
}

/// The bytes the entry trampoline takes below its pushes, so that `rsp` is 16-aligned.
const ENTRY_ALLOC: u8 = 40;
/// The bytes the helper trampoline takes: shadow space, two arguments, the answer, its return
/// point.
const HELPER_ALLOC: u8 = 80;
/// And System V's: the return point, and 8 bytes that keep `rsp` 16-aligned.
const HELPER_ALLOC_SYSTEM_V: u8 = 16;

/// Where Windows' unwind data looks in the trampolines ([`unwind_data`]): the end of each
/// instruction of the entry's prologue with the register it saves (`None` for the allocation), and
/// the ends of the helper trampoline's `sub rsp, 80` and `add rsp, 80`.
struct Marks {
    prologue: Vec<(u32, Option<Reg>)>,
    helper_alloc_end: u32,
    helper_free_end: u32,
}

/// The Float routine of `s` (`compile.rs`'s `float_routine`): `r8` the receiver, `r9` the argument and
/// `r11` the return point; the answer in `r10`, or 0. It clobbers `rax`, `rcx`, `rdx`, `xmm0` and `xmm1`
/// and leaves `rsp` alone, as compiled code does.
fn float_routine(a: &mut Asm, s: SpecialSelector) {
    use SpecialSelector as S;
    let send = a.label();
    // Two SmallIntegers come here where their own path had no answer.
    a.mov(RAX, R8);
    a.alu(Alu::And, Size::Q, RAX, R9);
    a.test_imm(Size::B, RAX, 1);
    a.jcc(Cond::Ne, send);
    a.mov_imm(RDX, Oop::SMALL_FLOAT_OFFSET);
    for (r, x) in [(R8, Xmm(0)), (R9, Xmm(1))] {
        let (integer, zero, done) = (a.label(), a.label(), a.label());
        a.test_imm(Size::B, r, 1);
        a.jcc(Cond::Ne, integer);
        a.mov(RAX, r);
        a.alu_imm(Alu::And, Size::D, RAX, imm(Oop::TAG_MASK));
        a.alu_imm(Alu::Cmp, Size::D, RAX, imm(Oop::TAG_SMALL_FLOAT));
        a.jcc(Cond::Ne, send);
        a.mov(RAX, r);
        a.shift(Shift::Shr, RAX, 3);
        a.alu_imm(Alu::Cmp, Size::Q, RAX, 1);
        a.jcc(Cond::Be, zero);
        a.alu(Alu::Add, Size::Q, RAX, RDX);
        a.bind(zero);
        a.shift(Shift::Ror, RAX, 1);
        a.movq_to_xmm(x, RAX);
        a.jmp(done);
        a.bind(integer);
        a.mov(RAX, r);
        a.shift(Shift::Sar, RAX, 1);
        if crate::compile::compares(s) {
            a.mov_imm(RCX, 1 << 53);
            a.alu(Alu::Add, Size::Q, RCX, RAX);
            a.shift(Shift::Shr, RCX, 54);
            a.jcc(Cond::Ne, send);
        }
        a.cvtsi2sd(x, RAX);
        a.bind(done);
    }
    let arithmetic = |a: &mut Asm, op: FloatOp| {
        let zero = a.label();
        a.float_op(op, Xmm(0), Xmm(1));
        a.movq_from_xmm(RAX, Xmm(0));
        a.shift(Shift::Ror, RAX, 63);
        a.alu_imm(Alu::Cmp, Size::Q, RAX, 1);
        a.jcc(Cond::Be, zero);
        a.alu(Alu::Sub, Size::Q, RAX, RDX);
        a.mov(RCX, RAX);
        a.shift(Shift::Shr, RCX, 61);
        a.jcc(Cond::Ne, send);
        a.alu_imm(Alu::Cmp, Size::Q, RAX, 1);
        a.jcc(Cond::Be, send);
        a.bind(zero);
        a.mov(R10, RAX);
        a.shift(Shift::Shl, R10, 3);
        a.alu_imm(Alu::Or, Size::Q, R10, imm(Oop::TAG_SMALL_FLOAT));
        a.jmp_reg(R11);
    };
    let comparison = |a: &mut Asm, c: Cond| {
        a.ucomisd(Xmm(0), Xmm(1));
        a.load(Size::Q, R10, m(CTX, ctx!(false_object)));
        a.cmov_load(c, R10, m(CTX, ctx!(true_object)));
        a.jmp_reg(R11);
    };
    match s {
        S::Plus => arithmetic(a, FloatOp::Add),
        S::Minus => arithmetic(a, FloatOp::Sub),
        S::Times => arithmetic(a, FloatOp::Mul),
        S::Divide => arithmetic(a, FloatOp::Div),
        S::Less => comparison(a, Cond::B),
        S::Greater => comparison(a, Cond::A),
        S::LessOrEqual => comparison(a, Cond::Be),
        S::GreaterOrEqual => comparison(a, Cond::Ae),
        S::Equal => comparison(a, Cond::E),
        S::NotEqual => comparison(a, Cond::Ne),
        S::IntegerDivide | S::Modulo | S::Identical | S::NotIdentical => {}
    }
    a.bind(send);
    a.alu(Alu::Xor, Size::D, R10, R10);
    a.jmp_reg(R11);
}

fn prefix_with(mut a: Asm, convention: Convention) -> (Prefix, Asm, Marks) {
    let mut prologue = Vec::new();
    for r in [RBX, RBP, RDI, RSI, R12, R13, R14, R15] {
        a.push(r);
        prologue.push((a.pos(), Some(r)));
    }
    a.alu_imm(Alu::Sub, Size::Q, RSP, i32::from(ENTRY_ALLOC));
    prologue.push((a.pos(), None));
    let (ctx, target) = match convention {
        Convention::Microsoft => (RCX, RDX),
        Convention::SystemV => (RDI, RSI),
    };
    a.mov(RBP, target);
    a.mov(R10, ctx);
    let go = a.label();
    a.alu_mem_imm(Alu::Cmp, Size::Q, m(R10, ctx!(isb)), 0);
    a.jcc(Cond::E, go);
    a.alu(Alu::Xor, Size::D, RAX, RAX);
    a.cpuid();
    a.bind(go);
    a.mov(CTX, R10);
    reload(&mut a);
    a.jmp_reg(RBP);
    // Within the entry's function for Windows' unwinder: a routine runs at the entry's depth, as the
    // code that calls it.
    let floats = FLOAT_SPECIALS.map(|s| {
        let at = a.pos() as usize;
        float_routine(&mut a, s);
        at
    });
    let exit = a.pos() as usize;
    write_back(&mut a);
    let restore = a.label();
    a.bind(restore);
    a.alu_imm(Alu::Add, Size::Q, RSP, i32::from(ENTRY_ALLOC));
    for r in [R15, R14, R13, R12, RSI, RDI, RBP, RBX] {
        a.pop(r);
    }
    a.ret();
    let helper = a.pos() as usize;
    let abort = a.label();
    let done = a.label();
    let helper_alloc_end;
    match convention {
        Convention::Microsoft => {
            a.alu_imm(Alu::Sub, Size::Q, RSP, i32::from(HELPER_ALLOC));
            helper_alloc_end = a.pos();
            a.store(Size::Q, m(RSP, 64), R11);
            a.store(Size::Q, m(RSP, 32), RAX);
            a.store(Size::Q, m(RSP, 40), RDX);
            a.lea(RCX, m(RSP, 48));
            a.mov(RDX, CTX);
            a.call_reg(R10);
            a.load(Size::Q, RAX, m(RSP, 48));
            a.load(Size::Q, RDX, m(RSP, 56));
            a.load(Size::Q, R11, m(RSP, 64));
            a.alu_imm(Alu::Add, Size::Q, RSP, i32::from(HELPER_ALLOC));
        }
        Convention::SystemV => {
            a.alu_imm(Alu::Sub, Size::Q, RSP, i32::from(HELPER_ALLOC_SYSTEM_V));
            helper_alloc_end = a.pos();
            a.store(Size::Q, m(RSP, 0), R11);
            // `r8`, `r9`, `rax` and `rdx` to `rsi`, `rdx`, `rcx` and `r8`, each read before it is written.
            a.mov(RSI, R8);
            a.mov(R8, RDX);
            a.mov(RDX, R9);
            a.mov(RCX, RAX);
            a.mov(RDI, CTX);
            a.call_reg(R10);
            a.load(Size::Q, R11, m(RSP, 0));
            a.alu_imm(Alu::Add, Size::Q, RSP, i32::from(HELPER_ALLOC_SYSTEM_V));
        }
    }
    let helper_free_end = a.pos();
    // The answer is `ABORT` (all ones).
    a.alu_imm(Alu::Cmp, Size::Q, RAX, -1);
    a.jcc(Cond::E, abort);
    a.test(Size::Q, RDX, RDX);
    a.jcc(Cond::E, done);
    // `cpuid` writes `eax`, `ebx`, `ecx` and `edx`: the answer and the context kept around it.
    a.mov(R9, RAX);
    a.mov(R10, CTX);
    a.alu(Alu::Xor, Size::D, RAX, RAX);
    a.cpuid();
    a.mov(CTX, R10);
    a.mov(RAX, R9);
    a.bind(done);
    a.jmp_reg(R11);
    a.bind(abort);
    // The exit's cause, the answer's second word (`flushed`, or `result` when the run ended).
    a.mov(RAX, RDX);
    a.jmp(restore);
    a.finish().expect("the trampolines resolve");
    (
        Prefix {
            bytes: a.bytes(),
            exit,
            helper,
            floats,
        },
        a,
        Marks {
            prologue,
            helper_alloc_end,
            helper_free_end,
        },
    )
}

/// Windows' unwind data for a region whose trampolines are [`prefix`]'s ([`unwind_data`]).
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) struct Unwind {
    /// The `UNWIND_INFO`s and the function table, to be written at the offset given.
    pub(crate) bytes: Vec<u8>,
    /// The function table's offset in the region.
    pub(crate) table: usize,
    /// Its `RUNTIME_FUNCTION`s.
    pub(crate) count: u32,
}

/// `UNWIND_INFO`'s flag: a secondary info, the primary's `RUNTIME_FUNCTION` after its codes.
const UNW_FLAG_CHAININFO: u8 = 4;
/// `UWOP_PUSH_NONVOL`: a push of the register its operation info names.
const UWOP_PUSH_NONVOL: u8 = 0;
/// `UWOP_ALLOC_SMALL`: 8 to 128 bytes taken from `rsp`, `(size - 8) / 8` in its operation info.
const UWOP_ALLOC_SMALL: u8 = 2;
/// `int3`, the byte the region writes just before its compiled code, where the code's unwind range
/// begins ([`unwind_data`]'s fourth function); nothing jumps to it or executes it.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) const INT3: u8 = 0xCC;

/// Windows' unwind data for the region (ADR-036's notes of slices WS-J2b and WS-J2c), written at
/// offset `at` (4-aligned, above the trampolines' bytes), its compiled code from offset `code` to
/// `end`: four `RUNTIME_FUNCTION`s, sorted, their offsets from the region's base —
///
/// 1. the entry and the exit, from 0 to the helper trampoline: the entry's prologue (its eight
///    pushes and [`ENTRY_ALLOC`] bytes) in `UWOP_PUSH_NONVOL` and `UWOP_ALLOC_SMALL` codes at their
///    instructions' ends; the exit's `add rsp`, pops and `ret` are the epilogue Windows' unwinder
///    recognises;
/// 2. the helper trampoline up to the end of its `add rsp, 80`: [`HELPER_ALLOC`] bytes after its
///    first instruction, chained to the first;
/// 3. the rest of the helper trampoline, at the entry's depth: no code, chained to the first;
/// 4. the compiled code, every method, block and continuation at the entry's depth (compiled code
///    never moves `rsp`): the third's info, from the byte before `code`, an [`INT3`] the region
///    writes there, to `end`. By the documented epilogue rule an unwinder may take a `jmp` to a
///    function's first byte for a tail call, an epilogue (a recursive one): begun at `code`, the
///    range would let the first method compiled, which lies there, unwind as if it had returned
///    at each jump back to its first byte — a loop's, the follow-up review's note 1 —, reading the
///    entry's spare bytes for a return address. (Windows 11's unwinder, build 26300, did not take
///    that jump for one, perhaps because the code's info is chained: ADR-036's notes of slice
///    WS-J2c.) Begun a byte earlier, the range's first byte is a guard nothing jumps to.
///
/// No handler is named: the region handles no exception, and a stack walk passes through it to
/// the Rust frame that called the entry. Every other jump in the region keeps the unwinder out of
/// its epilogue rule: compiled code reaches the trampolines, the exit and other code through a
/// register or memory (`jmp rcx`, `jmp rax`, `jmp rbp`, `jmp qword ptr [rcx + 16]`; no REX.W,
/// which marks a tail call), and a rel32 `jmp` stays inside its function but for the helper
/// trampoline's `jmp` to the exit's restoring half, from the third function into the first, whose
/// primary it is (the synthetic unwinding test of slice WS-J2c unwinds from each of them).
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) fn unwind_data(at: usize, code: usize, end: usize) -> Unwind {
    let (prefix, _, marks) = prefix_with(Asm::new(), Convention::Microsoft);
    let helper = prefix.helper;
    let trampolines = prefix.bytes.len();
    assert!(
        at.is_multiple_of(4) && at >= trampolines && code > at && end > code,
        "the unwind data's place"
    );
    let rva = |x: usize| u32::try_from(x).expect("a region below 4 GiB");
    let byte = |x: u32| u8::try_from(x).expect("a prologue within 255 bytes");
    let mut bytes = Vec::new();
    // An `UNWIND_INFO`: version 1, its flags, the prologue's size, its codes (an even number of
    // slots), the primary's `RUNTIME_FUNCTION` when chained.
    let info =
        |bytes: &mut Vec<u8>, prolog: u8, codes: &[(u8, u8, u8)], chain: Option<[u32; 3]>| {
            let flags = if chain.is_some() {
                UNW_FLAG_CHAININFO
            } else {
                0
            };
            bytes.extend_from_slice(&[1 | (flags << 3), prolog, codes.len() as u8, 0]);
            for &(offset, op, op_info) in codes {
                bytes.extend_from_slice(&[offset, op | (op_info << 4)]);
            }
            if codes.len() % 2 == 1 {
                bytes.extend_from_slice(&[0, 0]);
            }
            for word in chain.into_iter().flatten() {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
        };
    let entry_info = at;
    let entry = [0, rva(helper), rva(entry_info)];
    // The entry's codes, the prologue's last instruction first.
    let codes: Vec<(u8, u8, u8)> = marks
        .prologue
        .iter()
        .rev()
        .map(|&(end, saved)| match saved {
            Some(r) => (byte(end), UWOP_PUSH_NONVOL, r.0),
            None => (byte(end), UWOP_ALLOC_SMALL, (ENTRY_ALLOC - 8) / 8),
        })
        .collect();
    let entry_prolog = byte(marks.prologue.last().expect("a prologue").0);
    info(&mut bytes, entry_prolog, &codes, None);
    let helper_info = at + bytes.len();
    let alloc = byte(marks.helper_alloc_end - helper as u32);
    info(
        &mut bytes,
        alloc,
        &[(alloc, UWOP_ALLOC_SMALL, (HELPER_ALLOC - 8) / 8)],
        Some(entry),
    );
    let body_info = at + bytes.len();
    info(&mut bytes, 0, &[], Some(entry));
    let table = at + bytes.len();
    let free = marks.helper_free_end as usize;
    let functions = [
        entry,
        [rva(helper), rva(free), rva(helper_info)],
        [rva(free), rva(trampolines), rva(body_info)],
        [rva(code - 1), rva(end), rva(body_info)],
    ];
    for word in functions.iter().flatten() {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    assert!(
        at + bytes.len() < code,
        "the unwind data ends below the int3 before the code"
    );
    Unwind {
        bytes,
        table,
        count: functions.len() as u32,
    }
}

/// The pinned registers loaded from the context and the value stack's header (at entry, after
/// every helper call); clobbers `r10` and `r11`, never `rax`.
fn reload(a: &mut Asm) {
    a.load(Size::Q, R10, m(CTX, ctx!(stack)));
    a.load(Size::Q, SB, m(R10, imm(STACK_BASE)));
    a.load(Size::Q, R11, m(R10, imm(STACK_LEN)));
    a.lea(ST, Mem::idx(SB, R11, 3, 0));
    a.load(Size::Q, FP, m(CTX, ctx!(frame_top)));
    a.load(Size::Q, BG, m(CTX, ctx!(budget)));
    a.load(Size::Q, AT, m(CTX, ctx!(attention)));
    a.load(Size::D, R10, m(FP, frame!(base)));
    a.lea(TB, Mem::idx(SB, R10, 3, 0));
}

/// The value stack's length and the budget written back (at an exit, before a helper call);
/// clobbers `r10` and `r11` alone.
fn write_back(a: &mut Asm) {
    a.load(Size::Q, R10, m(CTX, ctx!(stack)));
    a.mov(R11, ST);
    a.alu(Alu::Sub, Size::Q, R11, SB);
    a.shift(Shift::Shr, R11, 3);
    a.store(Size::Q, m(R10, imm(STACK_LEN)), R11);
    a.store(Size::Q, m(CTX, ctx!(budget)), BG);
}

/// `rdi -= charge`.
fn charge(a: &mut Asm, charge: u32) {
    let mut left = charge;
    while left > 0 {
        let k = left.min(i32::MAX as u32);
        a.alu_imm(Alu::Sub, Size::Q, BG, k as i32);
        left -= k;
    }
}

/// `rdi += give`.
fn give_back(a: &mut Asm, give: u32) {
    let mut left = give;
    while left > 0 {
        let k = left.min(i32::MAX as u32);
        a.alu_imm(Alu::Add, Size::Q, BG, k as i32);
        left -= k;
    }
}

/// `d := (s >> shift) & (2^width - 1)` (arm64's `ubfx`).
fn field(a: &mut Asm, d: Reg, s: Reg, shift: u32, width: u32) {
    if d != s {
        a.mov(d, s);
    }
    if shift + width == 64 {
        a.shift(Shift::Shr, d, shift as u8);
    } else if width <= 31 {
        if shift > 0 {
            a.shift(Shift::Shr, d, shift as u8);
        }
        a.alu_imm(Alu::And, Size::D, d, ((1u32 << width) - 1) as i32);
    } else {
        a.shift(Shift::Shl, d, (64 - shift - width) as u8);
        a.shift(Shift::Shr, d, (64 - width) as u8);
    }
}

/// To `to` when `r & mask` is not 0 (`set`) or is 0 (not `set`); `scratch` for a mask no
/// immediate encodes.
fn test_mask(a: &mut Asm, r: Reg, mask: u64, set: bool, to: Label, scratch: Reg) {
    let c = if set { Cond::Ne } else { Cond::E };
    if mask < 0x100 {
        a.test_imm(Size::B, r, mask as i32);
        a.jcc(c, to);
    } else if mask <= i32::MAX as u64 {
        a.test_imm(Size::Q, r, mask as i32);
        a.jcc(c, to);
    } else if mask.is_power_of_two() {
        a.bt_imm(r, mask.trailing_zeros() as u8);
        a.jcc(if set { Cond::B } else { Cond::Ae }, to);
    } else {
        a.mov_imm(scratch, mask);
        a.test(Size::Q, r, scratch);
        a.jcc(c, to);
    }
}

/// An exit's stub: what it charges (negative: gives back), the `pc` it leaves, its cause.
struct Stub {
    label: Label,
    pc: u32,
    cause: u32,
    charge: i32,
}

/// The out-of-line half of an `InAttempt` store whose object lies outside the window (slice
/// WS-J3b2; `compile.rs`'s `SlowStore`): the store helper's call, the object in `rax`; `charge`
/// what ran since the last charge, the store included, which the call's side charges before it
/// and gives back after a store, so that both sides join at `done` with the same charge pending.
struct SlowStore {
    label: Label,
    done: Label,
    pc: u32,
    next: u32,
    slot: u32,
    pop: bool,
    charge: u32,
}

struct Cx {
    a: Asm,
    helpers: Helpers,
    exit: usize,
    helper: usize,
    stress: bool,
    /// The mode the code is compiled for (slices WS-J3b1, WS-J3b2).
    mode: CodeMode,
    /// Whether every reference store tests ADR-037 C.3's predicate inline (`--low-latency`,
    /// `Plain` code alone; slices WS-Y2, WS-Y5; [`Cx::local_predicate`]).
    local: bool,
    /// Code compiled under `--low-latency`, in either mode (ADR-037 A.4; slice WS-Y3): `locate`
    /// admits space 3's local objects.
    heap_span: bool,
    /// The reference stores compiled with the predicate (`Output::local_stores`).
    local_stores: u32,
    pending: u32,
    /// The code's reserve: its deepest point plus one, which helper calls write into the context.
    reserve: u32,
    stubs: Vec<Stub>,
    /// `InAttempt` stores' out-of-line halves (slice WS-J3b2).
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

    /// `r` pushed onto the value stack.
    fn push(&mut self, r: Reg) {
        self.a.store(Size::Q, m(ST, 0), r);
        self.a.alu_imm(Alu::Add, Size::Q, ST, 8);
    }

    /// The operand `k` places below the top (`k` 1 the top) into `t`.
    fn operand(&mut self, t: Reg, k: u32) {
        self.a.load(Size::Q, t, m(ST, -imm(8 * k)));
    }

    /// `locate` (B.7): `out := the address of the H0 of the reference in `oop``, the two checks of
    /// the heap's `locate` (the span, the space's allocated part) to the fatal exit, and [`ROOM`]
    /// the bytes from that H0 to the space's allocated top; clobbers `t1` and `t2`.
    fn locate(&mut self, oop: Reg, out: Reg, t1: Reg, t2: Reg) {
        let fatal = self.fatal;
        let a = &mut self.a;
        a.mov(out, oop);
        a.alu_load(Alu::Sub, Size::Q, out, m(CTX, ctx!(space_base)));
        a.mov(t1, out);
        a.shift(Shift::Shr, t1, SPACE_SHIFT as u8);
        // ADR-037 A.4 (slice WS-Y3): code compiled under `--low-latency` locates space 3's local
        // objects too; without it the span is the one before the switch, byte for byte.
        let spaces = if self.heap_span {
            crate::compile::SPACES_IN_HEAP
        } else {
            SPACES_IN_SPAN
        };
        a.alu_imm(Alu::Cmp, Size::Q, t1, imm(spaces));
        a.jcc(Cond::Ae, fatal);
        field(a, out, out, 0, OFFSET_MASK.count_ones());
        a.shift(Shift::Shl, t1, 4);
        a.load(Size::Q, t2, Mem::idx(CTX, t1, 0, ctx!(spaces)));
        a.load(Size::Q, t1, Mem::idx(CTX, t1, 0, ctx!(spaces) + 8));
        a.load(Size::Q, t1, m(t1, 0));
        a.shift(Shift::Shl, t1, 3);
        a.mov(ROOM, t1);
        a.alu(Alu::Sub, Size::Q, ROOM, out);
        a.jcc(Cond::Be, fatal);
        a.alu(Alu::Add, Size::Q, out, t2);
    }

    /// To `miss` unless the word at `offset` from the H0 [`locate`](Self::locate) answered lies
    /// below the space's allocated top.
    fn within_room(&mut self, offset: u32, miss: Label) {
        self.a.alu_imm(Alu::Cmp, Size::Q, ROOM, imm(offset));
        self.a.jcc(Cond::Be, miss);
    }

    /// The object in `rax` as the interpreter's slot check (`slot_ok`) sees it (`compile.rs`'s
    /// `checked_object`): anything else to `miss`. Leaves its H0's address in `rcx` and H0 in
    /// `rdx`; clobbers `r8`, `r9` and `r11`.
    fn checked_object(&mut self, index: u32, miss: Label) {
        test_mask(&mut self.a, RAX, Oop::TAG_MASK, true, miss, R9);
        self.a.test(Size::Q, RAX, RAX);
        self.a.jcc(Cond::E, miss);
        self.locate(RAX, RCX, R8, R9);
        let a = &mut self.a;
        a.load(Size::Q, RDX, m(RCX, 0));
        field(a, R8, RDX, FORMAT_SHIFT, FORMAT_WIDTH);
        a.mov_imm(R9, OOP_KINDS);
        a.bt(R9, R8);
        a.jcc(Cond::Ae, miss);
        test_mask(a, RDX, Header0::OVERFLOW_LENGTH, true, miss, R9);
        field(a, R8, RDX, SIZE_SHIFT, SIZE_WIDTH);
        a.alu_imm(Alu::Cmp, Size::Q, R8, imm(index));
        a.jcc(Cond::Be, miss);
        self.within_room(BODY + 8 * index, miss);
    }

    /// The H1 tag of the object whose H0 is at `rcx`, into `r10`.
    fn tag(&mut self) {
        self.a.load(Size::Q, R10, m(RCX, 8));
        self.a.shift(Shift::Shr, R10, Header1::TAG_SHIFT as u8);
    }

    /// ADR-002's dispatch inline (B.4) on slot `n` of the object in `rax` (`compile.rs`'s
    /// `barrier`): reads the slot into `r8`, or stores the value stack's top through the store
    /// site's helper.
    fn barrier(&mut self, n: u32, write: bool, miss: Label) {
        self.barrier_in(n, write, miss, None, false);
    }

    /// [`barrier`](Self::barrier) for `InAttempt` code (slice WS-J3b2; `compile.rs`'s
    /// `barrier_in`): a write's object tested against the window before the store, outside it to
    /// `window`'s label (the store helper's call, [`SlowStore`]); with `sealed`, a read of a
    /// completed value — a sealed binding's (`pushGlobal`; `Tag::IMMUTABLE` is `Tag::VALUE`) —
    /// compares the attempt's code epoch first, a change to `miss` (ADR-019 B.10, as
    /// `step::<InAttempt>` compares it).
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
        self.a.alu_imm(Alu::Cmp, Size::Q, R10, imm(Tag::VALUE.0));
        if write {
            self.a.jcc(Cond::E, miss);
        } else if sealed {
            let other = self.a.label();
            self.a.jcc(Cond::Ne, other);
            self.attempt_epoch_check(miss, R9);
            self.a.jmp(ok);
            self.a.bind(other);
        } else {
            self.a.jcc(Cond::E, ok);
        }
        let a = &mut self.a;
        a.alu_imm(Alu::Cmp, Size::Q, R10, imm(Tag::RUNTIME.0));
        a.jcc(Cond::E, miss);
        a.alu_imm(Alu::Cmp, Size::Q, R10, imm(IMAGE_SHARED_TAG));
        a.jcc(Cond::E, miss);
        let set = if write {
            ctx!(cache_wr)
        } else {
            ctx!(cache_rd)
        };
        a.load(Size::Q, R8, m(CTX, set));
        a.mov(R9, R10);
        a.alu_imm(Alu::And, Size::D, R9, imm(CACHE_WAYS - 1));
        a.alu_load(Alu::Cmp, Size::D, R10, Mem::idx(R8, R9, 2, 0));
        a.jcc(Cond::Ne, miss);
        a.bind(ok);
        let at = imm(BODY + 8 * n);
        if write {
            if let Some(slow) = window {
                self.window(slow);
            }
            self.a.load(Size::Q, R8, m(ST, -8));
            self.emit_ref_store(R8, RCX, at, miss);
        } else {
            self.a.load(Size::Q, R8, m(RCX, at));
        }
    }

    /// `InAttempt` code's compare of the session's code epoch with its attempt's (ADR-019 B.10;
    /// slice WS-J3b2, `compile.rs`'s `attempt_epoch_check`), to `changed` where they differ;
    /// clobbers `t`. x86-TSO's load is an acquire load (arm64's `ldar`).
    fn attempt_epoch_check(&mut self, changed: Label, t: Reg) {
        let a = &mut self.a;
        a.load(Size::Q, t, m(CTX, ctx!(code_epoch)));
        a.load(Size::Q, t, m(t, 0));
        a.alu_load(Alu::Cmp, Size::Q, t, m(CTX, ctx!(attempt_epoch)));
        a.jcc(Cond::Ne, changed);
    }

    /// The window's test (slice WS-J3b2, `compile.rs`'s `window`; ADR-019 C.2, C.3): the object
    /// in `rax` inside `[own_lo, own_hi)` — the innermost label allocated it, a store needs no
    /// undo entry — or to `slow`, the store helper's call; compares with the context's words, no
    /// register clobbered.
    fn window(&mut self, slow: Label) {
        let a = &mut self.a;
        a.alu_load(Alu::Cmp, Size::Q, RAX, m(CTX, ctx!(own_lo)));
        a.jcc(Cond::B, slow);
        a.alu_load(Alu::Cmp, Size::Q, RAX, m(CTX, ctx!(own_hi)));
        a.jcc(Cond::Ae, slow);
    }

    /// An `InAttempt` store's out-of-line half (slice WS-J3b2, `compile.rs`'s `slow_store`),
    /// emitted after the code: its label, which the window's test jumps to, and the label after
    /// the store, where both halves join. `slot` is the object's slot, `pop` whether the
    /// instruction pops.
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

    /// `emit_ref_store` (B.5; `compile.rs`'s): the plain 64-bit store of `value` at
    /// `object + offset`, or a jump to `miss` in the builds that observe every store.
    ///
    /// Under `--low-latency` (`Plain` code; ADR-037 C.3, F.3; slices WS-Y2, WS-Y5) the store
    /// site's post-write half comes first, inline: C.3's predicate
    /// ([`local_predicate`](Self::local_predicate)), its miss the interpreter's on twin, whose
    /// store takes the out-of-line path. Without the switch the emission is the one before it
    /// existed, byte for byte (the golden listing; the test
    /// `the_off_emission_is_the_emitters_before_the_switch`).
    fn emit_ref_store(&mut self, value: Reg, object: Reg, offset: i32, miss: Label) {
        if self.local && !mt_heap::STORE_SITE_OBSERVED {
            self.local_predicate(value, object, miss);
            self.local_stores += 1;
        }
        self.emit_immediate_store(value, object, offset, miss);
    }

    /// ADR-037 C.3's predicate before a store of `value` into the object whose H0 lies at the
    /// address `object` (slice WS-Y5; `compile.rs`'s `local_predicate`, instruction for
    /// instruction where the two architectures allow): **(i)** its bits minus space 3's base
    /// (`Ctx::local_base`), shifted by `SPACE_SHIFT`, non-zero outside space 3's stride — the
    /// store, four instructions (`shr` sets ZF from its result, so no `test` precedes `jne`);
    /// inside it **(ii)**: the holder's H0 within space 3's words, its word index below the
    /// allocated top (the bump pointer's word, compared in memory), and its granule's owner entry
    /// (`Ctx::local_owner`, a word a granule) the running domain's (`Ctx::running_domain`, compared
    /// in memory) — the store; or, since slice WS-Y4, the domain's LX (the entry xor the running
    /// domain's is `OWNER_LX` alone: no entry is `u64::MAX` xor it, so where no domain runs none
    /// passes) with the holder's escaped bit clear (`Ctx::local_escaped`, a bit per two words: the
    /// bitmap word by the H0's byte offset over 1 024, its bit by the offset over 16, modulo 64 in
    /// `bt`) — the store; else `slow`, where the interpreter's on twin executes the
    /// instruction and its store takes the out-of-line path (an immediate whose bits fall in the
    /// stride included, which that path tests first). A holder of another space lies in another
    /// mapping, so its H0 minus space 3's words is never below the top (the subtraction wraps).
    ///
    /// Clobbers `r9`, `r10` and the flags, free at each of the three stores (`storeTemporary`'s
    /// materialised frame, `storeReceiverVariable`'s barrier, `storeOuterTemporary`): the value is
    /// in `r8`, the holder's H0 in `rcx`, the holder in `rax`, and nothing after the store or in
    /// the miss's stub reads `r9` or `r10`. Where x86-64 differs from arm64: memory operands take
    /// arm64's loads of space 3's base and first word into the subtractions and of the top and
    /// the running domain into the compares, and the scaled index the owner table's `add`, so
    /// (ii) is eleven instructions to arm64's fourteen to the L entry's answer, 24 to its 25 to
    /// the LX entry's, and two registers to its three; the top is compared in words (the index
    /// shifted first), where arm64 shifts the top into bytes; with two registers the bit's index
    /// is computed again after the bitmap word's load.
    fn local_predicate(&mut self, value: Reg, object: Reg, slow: Label) {
        const { assert!(mt_heap::OWNER_LX <= i32::MAX as u64, "LX as a cmp's imm32") };
        debug_assert!(![value, object].iter().any(|r| [R9, R10].contains(r)));
        let space3 = ctx!(spaces) + imm(16 * mt_heap::LOCAL_SPACE);
        let store = self.a.label();
        let a = &mut self.a;
        a.mov(R9, value);
        a.alu_load(Alu::Sub, Size::Q, R9, m(CTX, ctx!(local_base)));
        a.shift(Shift::Shr, R9, SPACE_SHIFT as u8);
        a.jcc(Cond::Ne, store);
        // (ii): the holder's word index in space 3's words, below its top.
        a.mov(R9, object);
        a.alu_load(Alu::Sub, Size::Q, R9, m(CTX, space3));
        a.shift(Shift::Shr, R9, 3);
        a.load(Size::Q, R10, m(CTX, space3 + 8));
        a.alu_load(Alu::Cmp, Size::Q, R9, m(R10, 0));
        a.jcc(Cond::Ae, slow);
        // Its granule's owner entry, the running domain's.
        a.shift(Shift::Shr, R9, mt_heap::GRANULE_SHIFT as u8);
        a.load(Size::Q, R10, m(CTX, ctx!(local_owner)));
        a.load(Size::Q, R10, Mem::idx(R10, R9, 3, 0));
        a.alu_load(Alu::Cmp, Size::Q, R10, m(CTX, ctx!(running_domain)));
        a.jcc(Cond::E, store);
        // Or its LX (slice WS-Y4) ...
        a.alu_load(Alu::Xor, Size::Q, R10, m(CTX, ctx!(running_domain)));
        a.alu_imm(Alu::Cmp, Size::Q, R10, mt_heap::OWNER_LX as i32);
        a.jcc(Cond::Ne, slow);
        // ... with the holder's escaped bit clear: its bitmap word, then the bit in it.
        a.mov(R9, object);
        a.alu_load(Alu::Sub, Size::Q, R9, m(CTX, space3));
        a.shift(Shift::Shr, R9, 10);
        a.load(Size::Q, R10, m(CTX, ctx!(local_escaped)));
        a.load(Size::Q, R10, Mem::idx(R10, R9, 3, 0));
        a.mov(R9, object);
        a.alu_load(Alu::Sub, Size::Q, R9, m(CTX, space3));
        a.shift(Shift::Shr, R9, 4);
        a.bt(R10, R9);
        a.jcc(Cond::B, slow);
        a.bind(store);
    }

    /// [`emit_ref_store`](Self::emit_ref_store) of a value the compiler knows to be an immediate
    /// (ADR-037 C.5: it escapes nothing, so it stays inline under `--low-latency`).
    fn emit_immediate_store(&mut self, value: Reg, object: Reg, offset: i32, miss: Label) {
        if mt_heap::STORE_SITE_OBSERVED {
            self.a.jmp(miss);
        } else {
            self.a.store(Size::Q, m(object, offset), value);
        }
    }

    /// The literal `n` of the frame's method into `rax` (`compile.rs`'s `literal`); clobbers
    /// `rcx`, `rdx`, `r8`, `r9` and `r11`.
    fn literal(&mut self, n: u32, miss: Label) {
        let index = method::LITERALS_START as u32 + n;
        self.a.load(Size::Q, RAX, m(FP, frame!(code)));
        self.checked_object(index, miss);
        self.a.load(Size::Q, RAX, m(RCX, imm(BODY + 8 * index)));
    }

    /// The outer context `level` scopes out into `rax`, checked for slot `slot` (its H0's address
    /// in `rcx`, H0 in `rdx`), anything else to `miss` (`compile.rs`'s `outer`).
    fn outer(&mut self, level: u16, slot: u32, miss: Label) {
        self.a.load(Size::Q, RAX, m(FP, frame!(outer)));
        for k in 0..level {
            self.a.test(Size::Q, RAX, RAX);
            self.a.jcc(Cond::E, miss);
            self.a.alu_load(Alu::Cmp, Size::Q, RAX, m(CTX, ctx!(nil)));
            self.a.jcc(Cond::E, miss);
            if k + 1 < level {
                self.checked_object(context::OUTER as u32, miss);
                let at = imm(BODY + 8 * context::OUTER as u32);
                self.a.load(Size::Q, RAX, m(RCX, at));
            }
        }
        self.checked_object(slot, miss);
    }

    /// A helper call through the helper trampoline: `r8`, `r9`, `rax` and `rdx` hold its arguments
    /// after the context; its answer in `rax`. The value stack's length, the budget and the code's
    /// reserve written back first, the pinned registers reloaded after.
    fn call(&mut self, helper: usize) {
        let back = self.a.label();
        write_back(&mut self.a);
        let reserve = imm(self.reserve);
        self.a.store_imm(Size::Q, m(CTX, ctx!(reserve)), reserve);
        self.a.movabs(R10, helper as u64);
        self.a.lea_label(R11, back);
        self.a.movabs(RCX, self.helper as u64);
        self.a.jmp_reg(RCX);
        self.a.bind(back);
        reload(&mut self.a);
    }

    /// The poll (B.3) at the instruction at `pc` (`compile.rs`'s `poll`).
    fn poll(&mut self, pc: u32) {
        let charge = self.pending + 1;
        self.pending = 0;
        let budget = self.stub(pc, EXIT_BUDGET, -1);
        let poll = self.stub(pc, EXIT_STEP_POLL, -1);
        let a = &mut self.a;
        a.alu_imm(Alu::Sub, Size::Q, BG, imm(charge));
        a.jcc(Cond::L, budget);
        a.alu_mem_imm(Alu::Cmp, Size::D, m(AT, 0), 0);
        a.jcc(Cond::Ne, poll);
        let ok = a.label();
        a.load(Size::Q, R10, m(CTX, ctx!(mask_depth)));
        a.alu_mem_imm(Alu::Cmp, Size::D, m(R10, 0), 0);
        a.jcc(Cond::Ne, ok);
        a.load(Size::Q, R10, m(CTX, ctx!(request)));
        a.alu_mem_imm(Alu::Cmp, Size::B, m(R10, 0), 0);
        a.jcc(Cond::Ne, poll);
        a.bind(ok);
    }

    /// The receiver's H0 in `h0` against `Header0::SEND_PRELUDE_MASK` (`compile.rs`'s
    /// `prelude_test`); emitted only while the mask is not 0, as it is for stand-ins.
    fn prelude_test(&mut self, h0: Reg, slow: Label, scratch: Reg) {
        let mask = Header0::SEND_PRELUDE_MASK;
        if mask != 0 {
            test_mask(&mut self.a, h0, mask, true, slow, scratch);
        }
    }

    /// A send site's frame fields (B.10; `compile.rs`'s `send_frame`).
    fn send_frame(&mut self, next: u32, ordinal: u32) {
        let a = &mut self.a;
        a.store_imm(Size::D, m(FP, frame!(pc)), imm(next));
        a.store_imm(Size::D, m(FP, frame!(jit_cont_pc)), imm(next));
        a.store_imm(Size::Q, m(FP, frame!(jit_cont)), imm(ordinal + 1));
    }

    /// The send helper's call and its answer's dispatch: 0 goes on at `done`, an exit's cause
    /// exits, anything else is a callee's code, jumped to.
    fn send_helper(
        &mut self,
        kind: SendKind,
        arity: u32,
        site: u64,
        depth_after: u32,
        done: Label,
    ) {
        let a = &mut self.a;
        a.mov_imm(R8, kind.encode());
        a.mov_imm(R9, u64::from(arity));
        a.mov_imm(RAX, site);
        a.mov_imm(RDX, u64::from(depth_after));
        let helper = self.helpers.send;
        self.call(helper);
        let exit = self.method_exit;
        let a = &mut self.a;
        a.test(Size::Q, RAX, RAX);
        a.jcc(Cond::E, done);
        a.alu_imm(Alu::Cmp, Size::Q, RAX, imm(EXIT_CAUSES));
        a.jcc(Cond::B, exit);
        a.jmp_reg(RAX);
    }

    /// A `send` or `superSend` of `arity` arguments (A.5, B.6; `compile.rs`'s `send`), the poll
    /// passed. The receiver is read from the value stack again where its register was needed.
    fn send(&mut self, next: u32, ordinal: u32, site: u32, kind: SendKind, arity: u32, depth: u32) {
        self.send_frame(next, ordinal);
        let slow = self.a.label();
        let done = self.a.label();
        let sup = matches!(kind, SendKind::Super(_));
        // The site's own entry, in `rcx`.
        let a = &mut self.a;
        a.mov_imm(RDX, u64::from(site));
        a.alu_load(Alu::Cmp, Size::Q, RDX, m(CTX, ctx!(ic_len)));
        a.jcc(Cond::Ae, slow);
        a.shift(Shift::Shl, RDX, 5);
        a.load(Size::Q, RCX, m(CTX, ctx!(ic)));
        a.alu(Alu::Add, Size::Q, RCX, RDX);
        // The receiver and its key, in `edx`.
        self.operand(RAX, arity + 1);
        if sup {
            // No test of the receiver (`compile.rs`'s).
            self.a.mov_imm(RDX, u64::from(SUPER_KEY));
        } else {
            let imm_receiver = self.a.label();
            let have = self.a.label();
            test_mask(&mut self.a, RAX, Oop::TAG_MASK, true, imm_receiver, R9);
            self.a.test(Size::Q, RAX, RAX);
            self.a.jcc(Cond::E, slow);
            self.locate(RAX, R8, R9, R10);
            self.a.load(Size::Q, RDX, m(R8, 0));
            self.prelude_test(RDX, slow, R9);
            let a = &mut self.a;
            field(a, RDX, RDX, CLASS_SHIFT, CLASS_WIDTH);
            a.jmp(have);
            a.bind(imm_receiver);
            // A SmallInteger's key is its one tag bit, whatever its value's (`immediate_key`).
            let other = a.label();
            test_mask(a, RAX, Oop::TAG_SMALL_INTEGER, false, other, R9);
            a.mov_imm(RDX, u64::from(IMMEDIATE_KEY) | Oop::TAG_SMALL_INTEGER);
            a.jmp(have);
            a.bind(other);
            a.mov(RDX, RAX);
            a.alu_imm(Alu::And, Size::D, RDX, imm(Oop::TAG_MASK));
            a.alu_imm(Alu::Cmp, Size::D, RDX, imm(Oop::TAG_DEFERRED));
            a.jcc(Cond::E, slow);
            a.alu_imm(Alu::Or, Size::D, RDX, IMMEDIATE_KEY as i32);
            a.bind(have);
        }
        let a = &mut self.a;
        // A `super` send has one key for every receiver, so nothing beside its own entry.
        let others = if sup { slow } else { a.label() };
        let hit = a.label();
        a.alu_load(Alu::Cmp, Size::D, RDX, m(RCX, ic!(key)));
        a.jcc(Cond::Ne, others);
        a.bind(hit);
        // The epoch: x86-TSO's load is an acquire load (arm64's `ldar`).
        a.load(Size::Q, R8, m(CTX, ctx!(code_epoch)));
        a.load(Size::Q, R8, m(R8, 0));
        a.alu_load(Alu::Cmp, Size::Q, R8, m(RCX, ic!(epoch)));
        a.jcc(Cond::Ne, slow);
        if self.mode == CodeMode::InAttempt {
            // ADR-019 B.10 (slice WS-J3b2, as arm64's since WS-J3b1): the session's epoch
            // against the attempt's, as `send_at::<InAttempt>` compares first; a change goes to
            // the helper, whose send retries the attempt.
            a.alu_load(Alu::Cmp, Size::Q, R8, m(CTX, ctx!(attempt_epoch)));
            a.jcc(Cond::Ne, slow);
        }
        // The method and its bytecodes, two words of the code table's weak array, not cleared:
        // the index in `r8`, the pair's address in `r9`.
        a.load(Size::D, R8, m(RCX, ic!(index)));
        a.lea(R9, Mem::idx(R8, R8, 0, 1));
        a.alu_load(Alu::Cmp, Size::Q, R9, m(CTX, ctx!(methods_len)));
        a.jcc(Cond::Ae, slow);
        a.mov(R9, R8);
        a.shift(Shift::Shl, R9, 4);
        a.alu_load(Alu::Add, Size::Q, R9, m(CTX, ctx!(methods)));
        a.load(Size::Q, R10, m(CTX, ctx!(nil)));
        a.alu_load(Alu::Cmp, Size::Q, R10, m(R9, 0));
        a.jcc(Cond::E, slow);
        a.alu_load(Alu::Cmp, Size::Q, R10, m(R9, 8));
        a.jcc(Cond::E, slow);
        // Room for the frame record (the frame stack grows in Rust: the helper): the frames'
        // header in `r11`, their count in `rdx`.
        a.load(Size::Q, R11, m(CTX, ctx!(frames)));
        a.load(Size::Q, RDX, m(R11, imm(FRAMES_LEN)));
        a.alu_load(Alu::Cmp, Size::Q, RDX, m(R11, imm(FRAMES_CAP)));
        a.jcc(Cond::Ae, slow);
        // Room for the callee's temporaries and its deepest point; the value stack's length in
        // `rbp`.
        a.load(Size::Q, R10, m(CTX, ctx!(stack)));
        a.load(Size::Q, R10, m(R10, imm(STACK_CAP)));
        a.mov(RBP, ST);
        a.alu(Alu::Sub, Size::Q, RBP, SB);
        a.shift(Shift::Shr, RBP, 3);
        a.alu(Alu::Sub, Size::Q, R10, RBP);
        a.load(Size::W, RAX, m(RCX, ic!(extra)));
        a.alu(Alu::Cmp, Size::Q, R10, RAX);
        a.jcc(Cond::B, slow);
        // The record, in `r10`: `push_frame`'s stamps (the generation counter beside the header,
        // the process's attempt epoch), then `activate_method`'s fields.
        a.imul_imm(R10, RDX, imm(FRAME_SIZE));
        a.alu_load(Alu::Add, Size::Q, R10, m(R11, imm(FRAMES_BASE)));
        a.alu_imm(Alu::Add, Size::Q, RDX, 1);
        a.store(Size::Q, m(R11, imm(FRAMES_LEN)), RDX);
        a.load(Size::Q, RAX, m(R11, imm(FRAMES_GENERATION)));
        a.alu_imm(Alu::Add, Size::Q, RAX, 1);
        a.store(Size::Q, m(R11, imm(FRAMES_GENERATION)), RAX);
        a.store(Size::Q, m(R10, frame!(generation)), RAX);
        a.load(Size::Q, RAX, m(CTX, ctx!(epoch)));
        a.load(Size::Q, RAX, m(RAX, 0));
        a.store(Size::Q, m(R10, frame!(epoch)), RAX);
        a.store_imm(
            Size::B,
            m(R10, frame!(kind)),
            i32::from(FrameKind::METHOD_TAG),
        );
        // The pair read again (arm64 keeps both words in the registers it checked them in; here
        // none is free — the review's note 3, ADR-036's notes of slice WS-J2b): nothing writes it
        // between the two reads — a pair is written at an index added before any cache names it,
        // and only a collection, in a stop compiled code does not reach in between, clears it.
        a.load(Size::Q, RAX, m(R9, 0));
        a.store(Size::Q, m(R10, frame!(code)), RAX);
        a.load(Size::Q, RAX, m(R9, 8));
        a.store(Size::Q, m(R10, frame!(bytecodes)), RAX);
        self.operand(RAX, arity + 1);
        let a = &mut self.a;
        a.store(Size::Q, m(R10, frame!(receiver)), RAX);
        a.alu(Alu::Xor, Size::D, RAX, RAX);
        for f in [
            frame!(closure),
            frame!(outer),
            frame!(home),
            frame!(context),
        ] {
            a.store(Size::Q, m(R10, f), RAX);
        }
        // `pc` 0 and `base` (the first argument), one word.
        a.alu_imm(Alu::Sub, Size::Q, RBP, imm(arity));
        a.mov(RAX, RBP);
        a.shift(Shift::Shl, RAX, 32);
        a.store(Size::Q, m(R10, frame!(pc)), RAX);
        // `num_temps` with the marker `None` (its tag and payload 0), and `jit_cont_pc` none.
        a.load(Size::W, RAX, m(RCX, ic!(temps)));
        a.store(Size::D, m(R10, frame!(num_temps)), RAX);
        a.store_imm(Size::D, m(R10, frame!(jit_cont_pc)), -1);
        // The code field: the callee's index under the worker's flush count; no continuation.
        a.load(Size::Q, RAX, m(CTX, ctx!(flush)));
        a.shift(Shift::Shl, RAX, 32);
        a.alu(Alu::Or, Size::Q, RAX, R8);
        a.store(Size::Q, m(R10, frame!(jit_index)), RAX);
        a.store_imm(Size::Q, m(R10, frame!(jit_cont)), 0);
        // `nil` for the temporaries beyond the arguments.
        a.load(Size::W, RAX, m(RCX, ic!(temps)));
        a.alu_imm(Alu::Sub, Size::Q, RAX, imm(arity));
        a.load(Size::Q, RDX, m(CTX, ctx!(nil)));
        let fill = a.label();
        let filled = a.label();
        a.bind(fill);
        a.test(Size::Q, RAX, RAX);
        a.jcc(Cond::E, filled);
        a.store(Size::Q, m(ST, 0), RDX);
        a.alu_imm(Alu::Add, Size::Q, ST, 8);
        a.alu_imm(Alu::Sub, Size::Q, RAX, 1);
        a.jmp(fill);
        a.bind(filled);
        a.mov(FP, R10);
        a.lea(TB, Mem::idx(SB, RBP, 3, 0));
        a.jmp_mem(m(RCX, ic!(entry)));
        if !sup {
            // The site's other entries, 96 bytes a block.
            a.bind(others);
            a.load(Size::D, RCX, m(RCX, ic!(more)));
            a.test(Size::D, RCX, RCX);
            a.jcc(Cond::E, slow);
            a.lea(RCX, Mem::idx(RCX, RCX, 1, 0));
            a.shift(Shift::Shl, RCX, 5);
            a.alu_load(Alu::Add, Size::Q, RCX, m(CTX, ctx!(ic_more)));
            for k in 0..MORE_ENTRIES {
                if k > 0 {
                    a.alu_imm(Alu::Add, Size::Q, RCX, imm(size_of::<IcEntry>()));
                }
                a.alu_load(Alu::Cmp, Size::D, RDX, m(RCX, ic!(key)));
                a.jcc(Cond::E, hit);
            }
        }
        a.bind(slow);
        let depth_after = depth - arity;
        self.send_helper(kind, arity, u64::from(site), depth_after, done);
        self.a.bind(done);
    }

    /// `returnMethod` or `returnBlock` at `pc` (A.5, B.1; `compile.rs`'s `ret`).
    fn ret(&mut self, pc: u32, next: u32) {
        let stub = self.step_stub(pc, EXIT_STEP_RETURN);
        let linked = self.pending + 1;
        self.pending = 0;
        let plain = self.a.label();
        let a = &mut self.a;
        a.alu_mem_imm(Alu::Cmp, Size::Q, m(CTX, ctx!(handlers_empty)), 0);
        a.jcc(Cond::E, stub);
        a.alu_mem_imm(Alu::Cmp, Size::B, m(FP, frame!(marker)), 0);
        a.jcc(Cond::Ne, stub);
        a.load(Size::Q, RAX, m(FP, frame!(context)));
        a.test(Size::Q, RAX, RAX);
        a.jcc(Cond::E, plain);
        // `return_from_top`'s store of the `pc` into the materialised context (`rt_set_slot`: the
        // slot's check, a completed value refused), a SmallInteger.
        self.checked_object(context::PC as u32, stub);
        self.tag();
        self.a.alu_imm(Alu::Cmp, Size::Q, R10, imm(Tag::VALUE.0));
        self.a.jcc(Cond::E, stub);
        let pc_value = Oop::small_integer(i64::from(next)).map_or(0, Oop::raw);
        self.a.mov_imm(R8, pc_value);
        // ADR-037 C.5: the `pc` is an immediate, which escapes nothing.
        self.emit_immediate_store(R8, RCX, imm(BODY + 8 * context::PC as u32), stub);
        let a = &mut self.a;
        a.bind(plain);
        // The caller, the record below the top, in `r10`; the frames' header in `r11`, their
        // count in `rdx`.
        a.load(Size::Q, R11, m(CTX, ctx!(frames)));
        a.load(Size::Q, RDX, m(R11, imm(FRAMES_LEN)));
        a.alu_imm(Alu::Cmp, Size::Q, RDX, 2);
        a.jcc(Cond::B, stub);
        a.lea(R10, m(RDX, -2));
        a.imul_imm(R10, R10, imm(FRAME_SIZE));
        a.alu_load(Alu::Add, Size::Q, R10, m(R11, imm(FRAMES_BASE)));
        a.alu_mem_imm(
            Alu::Cmp,
            Size::B,
            m(R10, frame!(kind)),
            i32::from(FrameKind::BLOCK_TAG),
        );
        a.jcc(Cond::A, stub);
        a.alu_mem_imm(Alu::Cmp, Size::B, m(R10, frame!(marker)), 0);
        a.jcc(Cond::Ne, stub);
        // Its code field current, its continuation's ordinal (`rax`) and `pc` (`ecx`).
        a.load(Size::D, RAX, m(R10, frame!(jit_flush)));
        a.alu_load(Alu::Cmp, Size::D, RAX, m(CTX, ctx!(flush)));
        a.jcc(Cond::Ne, stub);
        a.load(Size::Q, RAX, m(R10, frame!(jit_cont)));
        a.test(Size::Q, RAX, RAX);
        a.jcc(Cond::E, stub);
        a.alu_imm(Alu::Sub, Size::Q, RAX, 1);
        a.load(Size::D, RCX, m(R10, frame!(pc)));
        a.alu_load(Alu::Cmp, Size::D, RCX, m(R10, frame!(jit_cont_pc)));
        a.jcc(Cond::Ne, stub);
        // The continuation in this worker's table (its record's address in `r8`): entry
        // `jit_index`'s records, the ordinal below their count, its `pc` the caller's, its address
        // set (in `rbp`).
        a.load(Size::D, R8, m(R10, frame!(jit_index)));
        a.alu_load(Alu::Cmp, Size::Q, R8, m(CTX, ctx!(conts_len)));
        a.jcc(Cond::Ae, stub);
        a.shift(Shift::Shl, R8, 4);
        a.alu_load(Alu::Add, Size::Q, R8, m(CTX, ctx!(conts)));
        let records = offset_of!(ContTable, records) as i32;
        let len = offset_of!(ContTable, len) as i32;
        a.load(Size::Q, R9, m(R8, len));
        a.load(Size::Q, R8, m(R8, records));
        a.alu(Alu::Cmp, Size::Q, RAX, R9);
        a.jcc(Cond::Ae, stub);
        a.shift(Shift::Shl, RAX, 5);
        a.alu(Alu::Add, Size::Q, R8, RAX);
        let cont = |f: usize| f as i32;
        a.alu_load(
            Alu::Cmp,
            Size::D,
            RCX,
            m(R8, cont(offset_of!(crate::Cont, pc))),
        );
        a.jcc(Cond::Ne, stub);
        a.load(Size::Q, RBP, m(R8, cont(offset_of!(crate::Cont, address))));
        a.test(Size::Q, RBP, RBP);
        a.jcc(Cond::E, stub);
        // The returning frame's receiver slot (`rax`), below the value stack's length (`r9`).
        a.load(Size::D, RAX, m(FP, frame!(base)));
        a.test(Size::Q, RAX, RAX);
        a.jcc(Cond::E, stub);
        a.alu_imm(Alu::Sub, Size::Q, RAX, 1);
        a.mov(R9, ST);
        a.alu(Alu::Sub, Size::Q, R9, SB);
        a.shift(Shift::Shr, R9, 3);
        a.alu(Alu::Cmp, Size::Q, RAX, R9);
        a.jcc(Cond::Ae, stub);
        // The caller's operands as the continuation expects them: its length after the return
        // (`r9`), and room for its deepest point.
        a.load(Size::D, R9, m(R10, frame!(base)));
        a.load(Size::D, RCX, m(R8, cont(offset_of!(crate::Cont, temps))));
        a.alu(Alu::Add, Size::Q, R9, RCX);
        a.load(Size::D, RCX, m(R8, cont(offset_of!(crate::Cont, depth))));
        a.alu(Alu::Add, Size::Q, R9, RCX);
        a.lea(RCX, m(RAX, 1));
        a.alu(Alu::Cmp, Size::Q, RCX, R9);
        a.jcc(Cond::Ne, stub);
        a.load(Size::Q, RCX, m(CTX, ctx!(stack)));
        a.load(Size::Q, RCX, m(RCX, imm(STACK_CAP)));
        a.alu(Alu::Sub, Size::Q, RCX, R9);
        a.load(Size::D, R8, m(R8, cont(offset_of!(crate::Cont, room))));
        a.alu(Alu::Cmp, Size::Q, RCX, R8);
        a.jcc(Cond::B, stub);
        // `return_value`: the value into the receiver's slot, the frame popped (no drop hook for a
        // method or block activation, no handler to prune), the caller on top.
        a.load(Size::Q, RCX, m(ST, -8));
        a.store(Size::Q, Mem::idx(SB, RAX, 3, 0), RCX);
        a.lea(ST, Mem::idx(SB, R9, 3, 0));
        a.alu_imm(Alu::Sub, Size::Q, RDX, 1);
        a.store(Size::Q, m(R11, imm(FRAMES_LEN)), RDX);
        a.mov(FP, R10);
        a.load(Size::D, RAX, m(FP, frame!(base)));
        a.lea(TB, Mem::idx(SB, RAX, 3, 0));
        charge(a, linked);
        a.jmp_reg(RBP);
    }

    /// What the fast path of `s` left, `r8` and `r9` as it found them (`compile.rs`'s `floats`): the
    /// answer in `r10`.
    fn floats(&mut self, s: SpecialSelector, found: Label) {
        if let Some(routine) = float_routine_of(s) {
            let back = self.a.label();
            self.a.lea_label(R11, back);
            self.a.movabs(RCX, self.helpers.floats[routine] as u64);
            self.a.jmp_reg(RCX);
            self.a.bind(back);
            self.a.test(Size::Q, R10, R10);
            self.a.jcc(Cond::Ne, found);
        }
    }

    /// A SmallInteger or identity fast path of `sendSpecial` (A.5) on `r8` (the receiver) and
    /// `r9` (the argument), as the interpreter's `special_fast_path` computes it (`compile.rs`'s
    /// `special_fast`): the result in `r10`, every other case to `slow`; clobbers `rax`, `rdx` and
    /// `r11`.
    fn special_fast(&mut self, s: SpecialSelector, slow: Label) {
        use SpecialSelector as S;
        let a = &mut self.a;
        let ints = |a: &mut Asm| {
            a.test_imm(Size::B, R8, 1);
            a.jcc(Cond::E, slow);
            a.test_imm(Size::B, R9, 1);
            a.jcc(Cond::E, slow);
        };
        // The flags' condition `c` as `true` or `false` into `r10` (`mov` keeps the flags).
        let boolean = |a: &mut Asm, c: Cond| {
            a.load(Size::Q, R10, m(CTX, ctx!(false_object)));
            a.cmov_load(c, R10, m(CTX, ctx!(true_object)));
        };
        // A SmallInteger `rax` tagged into `r10`, to `slow` when it does not fit 63 bits.
        let tag_checked = |a: &mut Asm| {
            a.mov(R10, RAX);
            a.alu(Alu::Add, Size::Q, R10, R10);
            a.jcc(Cond::O, slow);
            a.alu_imm(Alu::Or, Size::Q, R10, 1);
        };
        // The values in `rax` (the receiver's) and `r11` (the argument's, not 0), the truncated
        // quotient in `rax` and the remainder in `rdx` (no SmallInteger divides as
        // `i64::MIN / -1`, the one quotient `idiv` faults on).
        let divide = |a: &mut Asm| {
            ints(a);
            a.mov(RAX, R8);
            a.shift(Shift::Sar, RAX, 1);
            a.mov(R11, R9);
            a.shift(Shift::Sar, R11, 1);
            a.test(Size::Q, R11, R11);
            a.jcc(Cond::E, slow);
            a.cqo();
            a.idiv(R11);
        };
        match s {
            S::Plus => {
                ints(a);
                a.mov(R10, R8);
                a.alu_imm(Alu::Sub, Size::Q, R10, 1);
                a.alu(Alu::Add, Size::Q, R10, R9);
                a.jcc(Cond::O, slow);
            }
            S::Minus => {
                ints(a);
                a.mov(R10, R8);
                a.alu(Alu::Sub, Size::Q, R10, R9);
                a.jcc(Cond::O, slow);
                a.alu_imm(Alu::Or, Size::Q, R10, 1);
            }
            S::Times => {
                ints(a);
                a.mov(R10, R8);
                a.shift(Shift::Sar, R10, 1);
                a.mov(R11, R9);
                a.alu_imm(Alu::Sub, Size::Q, R11, 1);
                a.imul(R10, R11);
                a.jcc(Cond::O, slow);
                a.alu_imm(Alu::Or, Size::Q, R10, 1);
            }
            S::Divide => {
                divide(a);
                a.test(Size::Q, RDX, RDX);
                a.jcc(Cond::Ne, slow);
                tag_checked(a);
            }
            S::Modulo | S::IntegerDivide => {
                divide(a);
                let done = a.label();
                a.test(Size::Q, RDX, RDX);
                a.jcc(Cond::E, done);
                a.mov(R10, RDX);
                a.alu(Alu::Xor, Size::Q, R10, R11);
                a.jcc(Cond::Ns, done);
                if s == S::Modulo {
                    a.alu(Alu::Add, Size::Q, RDX, R11);
                } else {
                    a.alu_imm(Alu::Sub, Size::Q, RAX, 1);
                }
                a.bind(done);
                if s == S::Modulo {
                    a.lea(R10, Mem::idx(RDX, RDX, 0, 1));
                } else {
                    tag_checked(a);
                }
            }
            S::Less | S::Greater | S::LessOrEqual | S::GreaterOrEqual | S::Equal | S::NotEqual => {
                ints(a);
                a.alu(Alu::Cmp, Size::Q, R8, R9);
                let c = match s {
                    S::Less => Cond::L,
                    S::Greater => Cond::G,
                    S::LessOrEqual => Cond::Le,
                    S::GreaterOrEqual => Cond::Ge,
                    S::Equal => Cond::E,
                    _ => Cond::Ne,
                };
                boolean(a, c);
            }
            S::Identical | S::NotIdentical => {
                // Equal words are identical; two different immediates are not; and since the
                // administrator's decision D190 nil is not identical to any other immediate or
                // reference (`compile.rs`'s `special_fast`; ADR-036's notes of slice WS-K93). A
                // deferred word, the null word, or a reference paired with anything but nil goes
                // to the helper, which asks `Interpreter::identical`.
                let same = a.label();
                a.alu(Alu::Cmp, Size::Q, R8, R9);
                a.jcc(Cond::E, same);
                for r in [R8, R9] {
                    let next = a.label();
                    let reference = a.label();
                    a.mov(R10, r);
                    a.alu_imm(Alu::And, Size::D, R10, imm(Oop::TAG_MASK));
                    a.jcc(Cond::E, reference);
                    a.alu_imm(Alu::Cmp, Size::D, R10, imm(Oop::TAG_DEFERRED));
                    a.jcc(Cond::E, slow);
                    a.jmp(next);
                    // A reference (or the null word): only beside nil.
                    a.bind(reference);
                    a.test(Size::Q, r, r);
                    a.jcc(Cond::E, slow);
                    a.alu_load(Alu::Cmp, Size::Q, R8, m(CTX, ctx!(nil)));
                    a.jcc(Cond::E, next);
                    a.alu_load(Alu::Cmp, Size::Q, R9, m(CTX, ctx!(nil)));
                    a.jcc(Cond::Ne, slow);
                    a.bind(next);
                }
                a.alu(Alu::Cmp, Size::Q, R8, R9);
                a.bind(same);
                boolean(a, if s == S::Identical { Cond::E } else { Cond::Ne });
            }
        }
    }
}

/// Compiles `info`'s bytecodes to x86-64 code for `mode` (`compile.rs`'s `compile`, its arguments
/// alike). Both modes since slice WS-J3b2: `InAttempt` code differs from `Plain` code where
/// arm64's does (ADR-036 D.3 as built) — the code epoch compared at an inline cache's hit, after
/// a backward jump's poll and at a sealed binding's read; the two owned stores tested against the
/// window, a miss through the store helper.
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

/// [`compile`] for `--low-latency`'s `Plain` code when `local` (ADR-037 F.3; slices WS-Y2, WS-Y5;
/// `compile.rs`'s `compile_as`): C.3's predicate before every reference store
/// ([`Cx::emit_ref_store`]).
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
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
    compile_with(
        Asm::new(),
        info,
        stress,
        exit,
        helper,
        helpers,
        sites,
        mode,
        (local, heap_span),
    )
    .map(|(out, _)| out)
}

/// [`compile_as`] with the encoder `a` (one that writes a listing, for the golden listing), which
/// it answers beside the code.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn compile_with(
    a: Asm,
    info: &MethodInfo<'_>,
    stress: bool,
    exit: usize,
    helper: usize,
    helpers: Helpers,
    sites: u32,
    mode: CodeMode,
    (local, heap_span): (bool, bool),
) -> Result<(Output, Asm), CompileError> {
    use Instruction as I;
    let an = analyse(info)?;
    let code_len = info.bytecodes.len();
    // Every `pc` an immediate; no verified method comes near.
    if code_len >= i32::MAX as usize {
        return Err(CompileError::Unresolved);
    }
    let (instrs, depth, is_entry, is_target) = (&an.instrs, &an.depth, &an.is_entry, &an.is_target);
    let max_depth = an.max_depth;
    let mut cx = Cx {
        a,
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
            cx.a.jmp(s);
            cx.pending = 0;
            continue;
        };
        if cx.stress && entry {
            // B.1's exit stress: every entry point exits once; `run_jit` enters again past it.
            let s = cx.stub(pc, EXIT_STRESS, 0);
            cx.a.jmp(s);
            let r = cx.a.label();
            cx.a.bind(r);
            cx.resume[pc as usize] = Some(r);
        }
        if let Some(cause) = an.exit_cause(&ins) {
            let s = cx.step_stub(pc, cause);
            cx.a.jmp(s);
            cx.pending = 0;
            continue;
        }
        match ins {
            I::PushTemporary(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let in_ctx = cx.a.label();
                let done = cx.a.label();
                cx.a.load(Size::Q, RAX, m(FP, frame!(context)));
                cx.a.test(Size::Q, RAX, RAX);
                cx.a.jcc(Cond::Ne, in_ctx);
                cx.a.load(Size::Q, R8, m(TB, imm(8 * u32::from(n))));
                cx.a.jmp(done);
                cx.a.bind(in_ctx);
                // A materialised frame's temporary, as `read_temp` reads it (`rt_slot`'s check).
                let slot = context::NAMED_SLOTS as u32 + u32::from(n);
                cx.checked_object(slot, miss);
                cx.a.load(Size::Q, R8, m(RCX, imm(BODY + 8 * slot)));
                cx.a.bind(done);
                cx.push(R8);
                cx.pending += 1;
            }
            I::StoreTemporary(n) | I::PopStoreTemporary(n) | I::PopBindTemporary(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let in_ctx = cx.a.label();
                let done = cx.a.label();
                cx.a.load(Size::Q, RAX, m(FP, frame!(context)));
                cx.a.test(Size::Q, RAX, RAX);
                cx.a.jcc(Cond::Ne, in_ctx);
                cx.a.load(Size::Q, R8, m(ST, -8));
                cx.a.store(Size::Q, m(TB, imm(8 * u32::from(n))), R8);
                cx.a.jmp(done);
                cx.a.bind(in_ctx);
                // A materialised frame's temporary, as `write_temp` stores it (`rt_set_slot`: the
                // slot's check, a completed value refused).
                let slot = context::NAMED_SLOTS as u32 + u32::from(n);
                cx.checked_object(slot, miss);
                cx.tag();
                cx.a.alu_imm(Alu::Cmp, Size::Q, R10, imm(Tag::VALUE.0));
                cx.a.jcc(Cond::E, miss);
                cx.a.load(Size::Q, R8, m(ST, -8));
                cx.emit_ref_store(R8, RCX, imm(BODY + 8 * slot), miss);
                cx.a.bind(done);
                if !matches!(ins, I::StoreTemporary(_)) {
                    cx.a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                }
                cx.pending += 1;
            }
            I::PushReceiverVariable(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.a.load(Size::Q, RAX, m(FP, frame!(receiver)));
                cx.barrier(u32::from(n), false, miss);
                cx.push(R8);
                cx.pending += 1;
            }
            I::StoreReceiverVariable(n) | I::PopStoreReceiverVariable(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let pop = matches!(ins, I::PopStoreReceiverVariable(_));
                // `InAttempt` (slice WS-J3b2): the window's test before the store, a miss to the
                // store helper, which undo-logs as `log_owned` does.
                let slow = (mode == CodeMode::InAttempt)
                    .then(|| cx.slow_store(pc, next, u32::from(n), pop));
                cx.a.load(Size::Q, RAX, m(FP, frame!(receiver)));
                cx.barrier_in(u32::from(n), true, miss, slow.map(|(l, _)| l), false);
                if pop {
                    cx.a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                }
                if let Some((_, done)) = slow {
                    cx.a.bind(done);
                }
                cx.pending += 1;
            }
            I::PushLiteral(n) => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.literal(u32::from(n), miss);
                cx.push(RAX);
                cx.pending += 1;
            }
            I::PushGlobal(n) => {
                // A sealed binding's value through the barrier (`read_binding`); a `var` binding
                // (region 0's tag) exits to the versioned protocol.
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                cx.literal(u32::from(n), miss);
                // `InAttempt` (slice WS-J3b2): a sealed binding's read compares the code epoch.
                let sealed = mode == CodeMode::InAttempt;
                cx.barrier_in(global_binding::VALUE as u32, false, miss, None, sealed);
                cx.push(R8);
                cx.pending += 1;
            }
            I::PushOuterTemporary { level, index } => {
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let slot = context::NAMED_SLOTS as u32 + u32::from(index);
                cx.outer(level, slot, miss);
                cx.a.load(Size::Q, R8, m(RCX, imm(BODY + 8 * slot)));
                cx.push(R8);
                cx.pending += 1;
            }
            I::StoreOuterTemporary { level, index }
            | I::PopStoreOuterTemporary { level, index } => {
                // The outer context's slot through `rt_set_owned_slot`'s `Plain` form, the trusted
                // store (the slot's check, a completed value refused), the store site's helper.
                let miss = cx.step_stub(pc, EXIT_STEP_MISS);
                let slot = context::NAMED_SLOTS as u32 + u32::from(index);
                let pop = matches!(ins, I::PopStoreOuterTemporary { .. });
                // `InAttempt` (slice WS-J3b2): a context older than the attempt's innermost label
                // is undo-logged (C.3) — outside the window, the store helper.
                let slow =
                    (mode == CodeMode::InAttempt).then(|| cx.slow_store(pc, next, slot, pop));
                cx.outer(level, slot, miss);
                cx.tag();
                cx.a.alu_imm(Alu::Cmp, Size::Q, R10, imm(Tag::VALUE.0));
                cx.a.jcc(Cond::E, miss);
                if let Some((l, _)) = slow {
                    cx.window(l);
                }
                cx.a.load(Size::Q, R8, m(ST, -8));
                cx.emit_ref_store(R8, RCX, imm(BODY + 8 * slot), miss);
                if pop {
                    cx.a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                }
                if let Some((_, done)) = slow {
                    cx.a.bind(done);
                }
                cx.pending += 1;
            }
            I::PushSelf => {
                cx.a.load(Size::Q, RAX, m(FP, frame!(receiver)));
                cx.push(RAX);
                cx.pending += 1;
            }
            I::PushNil | I::PushTrue | I::PushFalse => {
                let at = match ins {
                    I::PushNil => ctx!(nil),
                    I::PushTrue => ctx!(true_object),
                    _ => ctx!(false_object),
                };
                cx.a.load(Size::Q, RAX, m(CTX, at));
                cx.push(RAX);
                cx.pending += 1;
            }
            I::Pop => {
                cx.a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                cx.pending += 1;
            }
            I::Dup => {
                cx.a.load(Size::Q, RAX, m(ST, -8));
                cx.push(RAX);
                cx.pending += 1;
            }
            I::Jump(dd) => {
                cx.pending += 1;
                cx.flush();
                let t = cx.label_at(next + u32::from(dd));
                cx.a.jmp(t);
            }
            I::JumpIfTrue(dd) | I::JumpIfFalse(dd) => {
                let not_bool = cx.step_stub(pc, EXIT_STEP_BOOL);
                let taken = cx.pending + 1;
                cx.pending = 0;
                let target = cx.label_at(next + u32::from(dd));
                let a = &mut cx.a;
                let is_true = a.label();
                let fall = a.label();
                a.load(Size::Q, RAX, m(ST, -8));
                a.alu_load(Alu::Cmp, Size::Q, RAX, m(CTX, ctx!(true_object)));
                a.jcc(Cond::E, is_true);
                a.alu_load(Alu::Cmp, Size::Q, RAX, m(CTX, ctx!(false_object)));
                a.jcc(Cond::Ne, not_bool);
                a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                charge(a, taken);
                if matches!(ins, I::JumpIfFalse(_)) {
                    a.jmp(target);
                } else {
                    a.jmp(fall);
                }
                a.bind(is_true);
                a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                charge(a, taken);
                if matches!(ins, I::JumpIfTrue(_)) {
                    a.jmp(target);
                }
                a.bind(fall);
            }
            I::JumpBackward(dd) => {
                cx.poll(pc);
                if mode == CodeMode::InAttempt {
                    // ADR-019 B.10 (slice WS-J3b2): after the poll, as `step::<InAttempt>`
                    // compares; a change exits at the jump, its charge given back (the poll
                    // charged it), and the interpreter's step retries.
                    let changed = cx.stub(pc, EXIT_STEP_MISS, -1);
                    cx.attempt_epoch_check(changed, R10);
                }
                let t = cx.label_at(next - u32::from(dd));
                cx.a.jmp(t);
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
                cx.a.load(Size::Q, R8, m(ST, -16));
                cx.a.load(Size::Q, R9, m(ST, -8));
                cx.special_fast(s, miss);
                cx.a.bind(found);
                cx.a.store(Size::Q, m(ST, -16), R10);
                cx.a.alu_imm(Alu::Sub, Size::Q, ST, 8);
                cx.a.jmp(done);
                cx.a.bind(miss);
                cx.floats(s, found);
                // The case without a fast path sent by the helper, as the interpreter's
                // instruction sends the special selector (no inline cache).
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
                cx.a.store_imm(Size::D, m(FP, frame!(pc)), imm(next));
                cx.a.mov_imm(R8, u64::from(block));
                cx.a.mov_imm(R9, u64::from(d + 1));
                let helper = cx.helpers.create_block;
                cx.call(helper);
                let exit = cx.method_exit;
                cx.a.test(Size::Q, RAX, RAX);
                cx.a.jcc(Cond::Ne, exit);
            }
            // The rest is `exit_cause`'s.
            _ => {
                let s = cx.step_stub(pc, EXIT_STEP_INSTR);
                cx.a.jmp(s);
                cx.pending = 0;
            }
        }
    }
    // Falling off the end: the interpreter's decode at the end answers what it answers.
    let end = cx.step_stub(code_len as u32, EXIT_STEP_INSTR);
    cx.a.jmp(end);
    let stubs = std::mem::take(&mut cx.stubs);
    for s in stubs {
        cx.a.bind(s.label);
        match s.charge.cmp(&0) {
            std::cmp::Ordering::Greater => charge(&mut cx.a, s.charge as u32),
            std::cmp::Ordering::Less => give_back(&mut cx.a, s.charge.unsigned_abs()),
            std::cmp::Ordering::Equal => {}
        }
        cx.a.store_imm(Size::D, m(FP, frame!(pc)), imm(s.pc));
        cx.a.mov_imm(RAX, u64::from(s.cause));
        let exit = cx.method_exit;
        cx.a.jmp(exit);
    }
    // `InAttempt` stores outside the window (slice WS-J3b2, arm64's of WS-J3b1): `createBlock`'s
    // discipline — the store charged and the frame's `pc` the instruction's before the call; the
    // helper pops and advances the `pc` on a store, gives the charge back on a refusal
    // ([`EXIT_STEP_MISS`]: the interpreter executes the instruction). After a store the charge is
    // given back in the register too, so that this half joins the inline one at `done` with the
    // same charge pending (the helper counted it into the steps already). The object goes from
    // `rax` to `r8` before `rax` takes the third argument.
    let slow_stores = std::mem::take(&mut cx.slow_stores);
    for s in slow_stores {
        cx.a.bind(s.label);
        charge(&mut cx.a, s.charge);
        cx.a.store_imm(Size::D, m(FP, frame!(pc)), imm(s.pc));
        cx.a.mov(R8, RAX);
        cx.a.mov_imm(R9, u64::from(s.slot));
        cx.a.mov_imm(RAX, u64::from(s.next) | (u64::from(s.pop) << 32));
        let helper = cx.helpers.store;
        cx.call(helper);
        let exit = cx.method_exit;
        cx.a.test(Size::Q, RAX, RAX);
        cx.a.jcc(Cond::Ne, exit);
        give_back(&mut cx.a, s.charge);
        cx.a.jmp(s.done);
    }
    let (method_exit, fatal) = (cx.method_exit, cx.fatal);
    cx.a.bind(fatal);
    cx.a.mov_imm(RAX, u64::from(EXIT_FATAL));
    cx.a.bind(method_exit);
    cx.a.movabs(RCX, cx.exit as u64);
    cx.a.jmp_reg(RCX);
    cx.a.finish().map_err(|_| CompileError::Unresolved)?;
    let (entries, conts) = tables(&an, &site_nexts, |pc| {
        let at = cx.a.offset_of(cx.labels[pc]?)?;
        let resume = cx.resume[pc].and_then(|r| cx.a.offset_of(r)).unwrap_or(at);
        Some((at, resume))
    });
    Ok((
        Output {
            bytes: cx.a.bytes(),
            entries,
            conts,
            max_depth,
            local_stores: cx.local_stores,
        },
        cx.a,
    ))
}

/// The golden listing's text (`crates/mt-jit/golden/x64.lst`; ADR-036's notes of slice WS-J2a):
/// the trampolines and each of `methods` (a name, the method, whether with the exit stress, its
/// mode — `InAttempt` since slice WS-J3b2), every instruction with its offset, its bytes and its
/// Intel-syntax text, the labels between them, in sections `tools/x64_golden_check.py` assembles
/// one by one.
#[cfg(test)]
pub(crate) fn listing(
    methods: &[(&str, MethodInfo<'_>, bool, CodeMode)],
    exit: usize,
    helper: usize,
    helpers: Helpers,
) -> String {
    listing_as(methods, exit, helper, helpers, false)
}

/// [`listing`] of the code `--low-latency` compiles when `local` (ADR-037 F.3; slice WS-Y2).
#[cfg(test)]
pub(crate) fn listing_as(
    methods: &[(&str, MethodInfo<'_>, bool, CodeMode)],
    exit: usize,
    helper: usize,
    helpers: Helpers,
    local: bool,
) -> String {
    use std::fmt::Write as _;

    use crate::x64::Line;

    fn section(out: &mut String, name: &str, a: &Asm) {
        let _ = writeln!(out, "## {name}");
        let lines = a.listing().expect("a listing");
        let ends: Vec<u32> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Ins(at, _) => Some(*at),
                Line::Label(_) => None,
            })
            .skip(1)
            .chain(std::iter::once(a.pos()))
            .collect();
        let mut k = 0;
        for l in lines {
            match l {
                Line::Label(n) => {
                    let _ = writeln!(out, "L{n}:");
                }
                Line::Ins(at, text) => {
                    let bytes: Vec<String> = a.code[*at as usize..ends[k] as usize]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    let _ = writeln!(out, "{at:06x}  {:<33} {text}", bytes.join(" "));
                    k += 1;
                }
            }
        }
    }
    let mut out = String::from(
        "# The x86-64 templates' golden listing (ADR-036's notes of slice WS-J2a): written by\n\
         # mt-jit's test the_x64_golden_listing_holds (MANYTALK_UPDATE_GOLDEN=1 rewrites it),\n\
         # checked against the system's assembler by tools/x64_golden_check.py.\n",
    );
    for (name, convention) in [
        ("trampolines", Convention::Microsoft),
        ("trampolines, System V", Convention::SystemV),
    ] {
        let (_, a, _) = prefix_with(Asm::with_listing(), convention);
        section(&mut out, name, &a);
    }
    for (name, info, stress, mode) in methods {
        let (_, a) = compile_with(
            Asm::with_listing(),
            info,
            *stress,
            exit,
            helper,
            helpers,
            0,
            *mode,
            (local, local),
        )
        .expect("the listing's methods compile");
        section(&mut out, name, &a);
    }
    out
}

/// Each instruction of `a`'s listing: its offset and its Intel-syntax text.
#[cfg(all(test, windows, target_arch = "x86_64"))]
fn instructions(a: &Asm) -> Vec<(u32, String)> {
    use crate::x64::Line;

    a.listing()
        .expect("a listing")
        .iter()
        .filter_map(|l| match l {
            Line::Ins(at, text) => Some((*at, text.clone())),
            Line::Label(_) => None,
        })
        .collect()
}

/// The trampolines' bytes and instructions, for the synthetic unwinding test (slice WS-J2c).
#[cfg(all(test, windows, target_arch = "x86_64"))]
pub(crate) fn prefix_instructions() -> (Vec<u8>, Vec<(u32, String)>) {
    let (prefix, a, _) = prefix_with(Asm::with_listing(), Convention::HERE);
    (prefix.bytes, instructions(&a))
}

/// A method's bytes and instructions as [`compile`] compiles it with the same arguments, for the
/// synthetic unwinding test (slices WS-J2c, WS-J3b2).
#[cfg(all(test, windows, target_arch = "x86_64"))]
pub(crate) fn compiled_instructions(
    info: &MethodInfo<'_>,
    stress: bool,
    exit: usize,
    helper: usize,
    helpers: Helpers,
    sites: u32,
    mode: CodeMode,
) -> (Vec<u8>, Vec<(u32, String)>) {
    let (out, a) = compile_with(
        Asm::with_listing(),
        info,
        stress,
        exit,
        helper,
        helpers,
        sites,
        mode,
        (false, false),
    )
    .expect("the method compiles");
    (out.bytes, instructions(&a))
}

/// ADR-037 C.3's predicate as `emit_ref_store` emits it under `--low-latency` (slice WS-Y5),
/// wrapped as `f(value, holder, ctx) -> 1 or 0` for the model tests (Microsoft's convention:
/// `rcx`, `rdx`, `r8`): the context into `rbx` (saved around it), the value into `r8` and the
/// holder's H0 address into `rcx`, as the three stores hold them, then [`Cx::local_predicate`]
/// and 1 where the store would follow, 0 at its miss. Assembled into `a` (with a listing for
/// `tests.rs`' model of the instructions, which runs on every system; bare for the run on
/// x86-64).
#[cfg(test)]
pub(crate) fn predicate_probe(a: Asm) -> Asm {
    let mut cx = Cx {
        a,
        helpers: Helpers {
            create_block: 0,
            send: 0,
            store: 0,
            floats: crate::compile::FLOATS,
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
    cx.a.push(CTX);
    cx.a.mov(CTX, R8);
    cx.a.mov(R8, RCX);
    cx.a.mov(RCX, RDX);
    let slow = cx.a.label();
    let out = cx.a.label();
    cx.local_predicate(R8, RCX, slow);
    cx.a.mov_imm(RAX, 1);
    cx.a.jmp(out);
    cx.a.bind(slow);
    cx.a.alu(Alu::Xor, Size::D, RAX, RAX);
    cx.a.bind(out);
    cx.a.pop(CTX);
    cx.a.ret();
    cx.a.finish().expect("the probe's labels bound");
    cx.a
}

#[cfg(all(test, any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod tests {
    use super::*;
    use crate::Ctx;
    use crate::compile::{FloatRoutines, SPECIAL_NIL, special_model};

    /// The template of `s` wrapped as `f(a, b, ctx) -> result or 0` (Microsoft's convention:
    /// `rcx`, `rdx`, `r8`; 0, the null word, for the send), `rbx` saved around it.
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
        cx.a.push(CTX);
        cx.a.mov(CTX, R8);
        cx.a.mov(R8, RCX);
        cx.a.mov(R9, RDX);
        let miss = cx.a.label();
        let found = cx.a.label();
        let out = cx.a.label();
        cx.special_fast(s, miss);
        cx.a.bind(found);
        cx.a.mov(RAX, R10);
        cx.a.jmp(out);
        cx.a.bind(miss);
        cx.floats(s, found);
        cx.a.alu(Alu::Xor, Size::D, RAX, RAX);
        cx.a.bind(out);
        cx.a.pop(CTX);
        cx.a.ret();
        cx.a.finish().unwrap();
        let bytes = cx.a.bytes();
        region.write(at, &bytes).unwrap();
        region.publish(at + bytes.len()).unwrap();
        region.base() + at
    }

    /// Each template written, published and run by this thread, without B.6's serialising step
    /// (`cpuid`) before the calls (the review's note 6, slice WS-J2b). The Intel SDM (Vol. 3A
    /// 11.6) asks for one when code is changed through another linear address than the one it is
    /// fetched from, as the writable view is. The test does without it because each template is
    /// written once, at addresses this thread has never fetched from, so no fetched or prefetched
    /// instruction there can be stale. The JIT itself takes B.6's step before running new code.
    #[test]
    fn the_special_selector_templates_compute_as_the_interpreter() {
        let mut region = mt_platform::CodeRegion::new(1 << 20).expect("a dual-mapped region");
        let mut ctx = Ctx::new(0);
        let (t, f) = (Oop::from_raw(0x1_0000), Oop::from_raw(0x1_0008));
        ctx.true_object = t.raw();
        ctx.false_object = f.raw();
        ctx.nil = SPECIAL_NIL.raw();
        let values = crate::compile::special_values();
        let prefix = prefix();
        region.write(0, &prefix.bytes).unwrap();
        let floats = prefix.floats.map(|at| region.base() + at);
        let mut at = prefix.bytes.len().next_multiple_of(16);
        for s in SpecialSelector::ALL {
            let f_at = template(&mut region, at, floats, s);
            at = region.published().next_multiple_of(16);
            // SAFETY: `f_at` is the code just published, which follows Microsoft's x64
            // convention (three arguments, the answer in `rax`), saves and restores `rbx`, writes
            // only volatile registers besides, jumps only to the routine of the trampolines before it,
            // which does the same and comes back, and reads only `ctx`'s `true_object`,
            // `false_object` and `nil`.
            let fun = unsafe {
                std::mem::transmute::<usize, unsafe extern "win64" fn(u64, u64, *mut Ctx) -> u64>(
                    f_at,
                )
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

    /// x86-64's predicate run (slice WS-Y5): [`predicate_probe`] written, published and called
    /// over `tests.rs`' [`local_cases`](crate::tests::local_cases) answers C.3's model for each
    /// store, as its model of the instructions does on every system
    /// (`the_x64_predicate_computes_c3s_answer`). Without B.6's serialising step, as above.
    #[test]
    fn the_local_predicate_answers_c3s_model() {
        let mut region = mt_platform::CodeRegion::new(1 << 16).expect("a dual-mapped region");
        let bytes = predicate_probe(Asm::new()).bytes();
        region.write(0, &bytes).unwrap();
        region.publish(bytes.len()).unwrap();
        // SAFETY: the code just published, which follows Microsoft's x64 convention (three
        // arguments, the answer in `rax`), saves and restores `rbx`, writes only volatile
        // registers besides and reads only `ctx`'s `local_base`, `spaces[3]`, `local_owner` and
        // `running_domain`, the word `spaces[3][1]` names and the owner table's words.
        let fun = unsafe {
            std::mem::transmute::<usize, unsafe extern "win64" fn(u64, u64, *mut Ctx) -> u64>(
                region.base(),
            )
        };
        let mut tried = 0;
        for (tables, stores) in crate::tests::local_cases() {
            let mut ctx = Ctx::new(0);
            tables.lend(&mut ctx);
            for (value, holder) in stores {
                // SAFETY: as above; `ctx` and the tables it names live across the call.
                let got = unsafe { fun(value, holder, &raw mut ctx) };
                let want = u64::from(tables.model(value, holder));
                assert_eq!(got, want, "value {value:#x}, holder {holder:#x}");
                tried += 1;
            }
        }
        assert!(tried > 1000, "{tried}");
    }
}
