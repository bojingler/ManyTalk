//! The crate's tests: the region's W^X and coherence (C.5's items 2 to 4 in the test binary, on
//! macOS on arm64 and on Windows and Linux on x86-64), the frame record's tag bytes as compiled code reads
//! them, the trampolines and both architectures' entry points, continuations and refusals — the
//! same for every method on both (slice WS-J2a) —, and the x86-64 golden listing. The templates'
//! behaviour on real frames is tested through `mt-interp` with the image (doits with the JIT on,
//! off and under the exit stress; the image suite against the reference executor).

use mt_bytecode::{Instruction, SpecialSelector};
use mt_core::Oop;
use mt_process::{Frame, FrameKind, Marker, NativeKind};

use super::compile::{self, MethodInfo, Output};
use super::compile_x64::{self, Convention};
use super::{CodeMode, CompileError, Helpers};

/// A template set's compiler (`compile.rs`'s and `compile_x64.rs`'s `compile`).
type CompileFn =
    fn(&MethodInfo<'_>, bool, usize, usize, Helpers, u32, CodeMode) -> Result<Output, CompileError>;

/// Both template sets, with the bytes of a branch to a label (an entry point's stress exit).
const ARCHITECTURES: [(&str, CompileFn, u32); 2] = [
    ("arm64", compile::compile, 4),
    ("x86-64", compile_x64::compile, 5),
];

fn bytecodes(instrs: &[Instruction]) -> Vec<u8> {
    let mut out = Vec::new();
    for i in instrs {
        i.encode(&mut out);
    }
    out
}

fn helpers() -> Helpers {
    Helpers {
        create_block: 0,
        send: 0,
        store: 0,
        floats: compile::FLOATS,
    }
}

/// An immediate's key in the inline caches is its class's (slice WS-J1b): every SmallInteger one
/// key, whatever its value's low bits (the suite's `send` row refilled its cache at every send
/// while the key was the word's three low bits).
#[test]
fn every_small_integer_has_one_inline_cache_key() {
    let keys: Vec<Option<u32>> = [0i64, 1, 2, 3, -1, -2, 1 << 40]
        .into_iter()
        .map(|v| super::immediate_key(Oop::small_integer(v).unwrap()))
        .collect();
    assert!(
        keys.iter().all(|&k| k == keys[0] && k.is_some()),
        "{keys:?}"
    );
    assert_ne!(
        super::immediate_key(Oop::character(65).unwrap()),
        keys[0],
        "a Character's key is its own"
    );
    assert_eq!(super::immediate_key(Oop::NULL), None);
}

/// A site's entries (ADR-036's amendment of B.6, slice WS-SP1): one class takes the site's own, the
/// second asks for the block, four find room, and none is ever in two of them. What an earlier epoch
/// left is taken before anything of this one.
#[test]
fn a_site_keeps_four_classes_and_never_one_of_them_twice() {
    use crate::{IcEntry, InlineCaches};
    let mut ic = InlineCaches::new();
    ic.own.resize(3, IcEntry::EMPTY);
    let fill = |ic: &mut InlineCaches, site: usize, key: u32, epoch: u64, n: u64| {
        let slot = ic.slot(site, key, epoch, n);
        let more = slot.more;
        *slot = IcEntry {
            key,
            epoch,
            more,
            ..IcEntry::EMPTY
        };
    };
    let held = |ic: &InlineCaches, site: usize| -> Vec<(u32, u64)> {
        let own = ic.own[site];
        let block = ic.more[own.more as usize];
        let entries = std::iter::once(own).chain(block);
        (entries.filter(|e| e.key != crate::EMPTY_KEY))
            .map(|e| (e.key, e.epoch))
            .collect()
    };
    for (n, epoch) in [(1, 7), (2, 7), (3, 8)] {
        fill(&mut ic, 0, 10, epoch, n);
        assert_eq!((held(&ic, 0), ic.more.len()), (vec![(10, epoch)], 1));
    }
    for (n, key) in (4..).zip([11, 12, 13, 11, 10, 13]) {
        fill(&mut ic, 0, key, 8, n);
    }
    assert_eq!(held(&ic, 0), [(10, 8), (11, 8), (12, 8), (13, 8)]);
    assert_eq!((ic.more.len(), ic.own[0].more), (2, 1), "one block");
    // A later epoch: the key's own entry first, then those the change made worthless.
    for (n, key) in (10..).zip([12, 20, 21]) {
        fill(&mut ic, 0, key, 9, n);
    }
    assert_eq!(held(&ic, 0), [(20, 9), (21, 9), (12, 9), (13, 8)]);
    // Another class under that epoch has only an entry of another site to hope for, and leaves it.
    fill(&mut ic, 1, 20, 9, 13);
    assert_eq!((held(&ic, 1), ic.more.len()), (vec![(20, 9)], 2));
    let mut rng = generated::Rng(0x5EED_0000_0000_0036);
    let mut epoch = 9;
    for n in 14..4000 {
        epoch += u64::from(rng.below(50) == 0);
        let (site, key) = (rng.below(3) as usize, rng.below(7) as u32);
        let others: Vec<_> = (0..3)
            .filter(|&k| k != site)
            .map(|k| held(&ic, k))
            .collect();
        let before = held(&ic, site);
        fill(&mut ic, site, key, epoch, n);
        let after = held(&ic, site);
        assert!(after.contains(&(key, epoch)));
        let mut keys: Vec<u32> = after.iter().map(|e| e.0).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), after.len(), "{after:?}");
        // Nothing of this epoch goes while there is another entry to take.
        let current = |held: &[(u32, u64)]| held.iter().filter(|e| e.1 == epoch).count();
        let new = usize::from(!before.contains(&(key, epoch)));
        assert_eq!(current(&after), (current(&before) + new).min(4));
        let still: Vec<_> = (0..3)
            .filter(|&k| k != site)
            .map(|k| held(&ic, k))
            .collect();
        assert_eq!(others, still);
    }
    assert_eq!(ic.more.len(), 4, "a block a site");
    ic.clear();
    assert_eq!((ic.own.len(), ic.more.len()), (0, 1));
}

/// Five classes in turn find their entries in part: which one is given up has no period.
#[test]
fn a_fifth_class_does_not_empty_the_cache() {
    use crate::{IcEntry, InlineCaches};
    let mut ic = InlineCaches::new();
    ic.own.resize(1, IcEntry::EMPTY);
    let mut fills = 0;
    for k in 0..10_000 {
        let key = k % 5;
        let own = ic.own[0];
        let mut entries = std::iter::once(&own).chain(&ic.more[own.more as usize]);
        if !entries.any(|e| e.key == key) {
            fills += 1;
            let slot = ic.slot(0, key, 1, fills);
            *slot = IcEntry {
                key,
                epoch: 1,
                more: slot.more,
                ..IcEntry::EMPTY
            };
        }
    }
    assert!(fills < 5_000, "{fills} fills of 10,000 sends");
}

#[test]
fn the_trampolines_assemble() {
    let prefix = compile::prefix();
    assert!(prefix.exit > 0 && prefix.exit < prefix.helper && prefix.helper < prefix.bytes.len());
    assert_eq!(prefix.bytes.len() % 4, 0);
    assert!(prefix.bytes.len() <= super::PREFIX);
    for convention in [Convention::Microsoft, Convention::SystemV] {
        let prefix = compile_x64::prefix_for(convention);
        assert!(
            prefix.exit > 0 && prefix.exit < prefix.helper && prefix.helper < prefix.bytes.len()
        );
        assert!(prefix.bytes.len() <= super::PREFIX);
    }
}

/// Windows' unwind data for the x86-64 trampolines and code (ADR-036's notes of slice WS-J2b),
/// byte for byte: the entry's prologue as `UWOP_PUSH_NONVOL` and `UWOP_ALLOC_SMALL` codes at the
/// ends of its instructions (`push rbx` … `push r15`, `sub rsp, 40`), the helper trampoline's 80
/// bytes chained to it, the body's chained info of no code, and the four sorted
/// `RUNTIME_FUNCTION`s, the code's from the `int3` before it (slice WS-J2c). Tested as bytes on
/// every system; registered on Windows on x86-64.
#[test]
fn the_x64_unwind_data_describes_the_trampolines_frames() {
    let prefix = compile_x64::prefix_for(Convention::Microsoft);
    let at = prefix.bytes.len().next_multiple_of(16);
    let (code, end) = (super::PREFIX, super::PREFIX + (1 << 20));
    let u = compile_x64::unwind_data(at, code, end);
    let le = |w: usize| (w as u32).to_le_bytes();
    // The entry's prologue as the encoder emits it: rbx, rbp, rdi, rsi (one byte each), r12 to
    // r15 (two each), `sub rsp, 40` (four).
    assert_eq!(
        prefix.bytes[..16],
        [
            0x53, 0x55, 0x57, 0x56, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83,
            0xEC, 0x28
        ]
    );
    // The helper trampoline's first instruction, `sub rsp, 80`.
    assert_eq!(
        prefix.bytes[prefix.helper..prefix.helper + 4],
        [0x48, 0x83, 0xEC, 0x50]
    );
    let mut want = vec![
        // The entry's info: version 1, no flag, a prologue of 16 bytes, 9 codes (10 slots).
        0x01, 16, 9, 0, //
        16, 0x42, // sub rsp, 40: UWOP_ALLOC_SMALL, (40 - 8) / 8
        12, 0xF0, // push r15
        10, 0xE0, // push r14
        8, 0xD0, // push r13
        6, 0xC0, // push r12
        4, 0x60, // push rsi
        3, 0x70, // push rdi
        2, 0x50, // push rbp
        1, 0x30, // push rbx
        0, 0, // the even slot
        // The helper trampoline's: chained, a prologue of 4 bytes, 1 code (2 slots), the entry.
        0x21, 4, 1, 0, //
        4, 0x92, // sub rsp, 80: UWOP_ALLOC_SMALL, (80 - 8) / 8
        0, 0,
    ];
    let entry = [le(0), le(prefix.helper), le(at)].concat();
    want.extend_from_slice(&entry);
    // The body's: chained, no prologue, no code.
    want.extend_from_slice(&[0x21, 0, 0, 0]);
    want.extend_from_slice(&entry);
    assert_eq!(u.table, at + want.len());
    assert_eq!(u.count, 4);
    assert_eq!(u.bytes[..want.len()], want[..]);
    // The table: each function's start, end and info.
    let table = &u.bytes[want.len()..];
    assert_eq!(table.len(), 4 * 12);
    let word = |k: usize| u32::from_le_bytes(table[4 * k..4 * k + 4].try_into().unwrap()) as usize;
    let (helper_info, body_info) = (at + 24, at + 24 + 20);
    assert_eq!(
        [word(0), word(1), word(2)],
        [0, prefix.helper, at],
        "the entry and the exit"
    );
    assert_eq!(
        [word(3), word(5)],
        [prefix.helper, helper_info],
        "the helper's 80 bytes"
    );
    // The helper trampoline's `add rsp, 80` ends the second function and starts the third.
    let free = word(4);
    assert_eq!(prefix.bytes[free - 4..free], [0x48, 0x83, 0xC4, 0x50]);
    assert_eq!(
        [word(6), word(7), word(8)],
        [free, prefix.bytes.len(), body_info],
        "the rest of the helper trampoline"
    );
    // The compiled code's range begins at the `int3` the region writes before its first byte
    // (slice WS-J2c, the follow-up review's note 1).
    assert_eq!(
        [word(9), word(10), word(11)],
        [code - 1, end, body_info],
        "the compiled code"
    );
    assert!(
        at + u.bytes.len() < super::PREFIX,
        "within the trampolines' page, below the int3"
    );
}

/// The tag bytes compiled code tests are the records' first bytes (ADR-036 B.10).
#[test]
fn the_frame_records_tag_bytes_are_the_declared_ones() {
    fn first_byte<T>(value: &T) -> u8 {
        // SAFETY: a `#[repr(C, u8)]` enum (or a `#[repr(C)]` record starting with one) begins with
        // its tag byte, initialised; the read is within the value, borrowed for the call.
        unsafe { std::ptr::from_ref(value).cast::<u8>().read() }
    }
    let mut frame = Frame::new(FrameKind::Method, Oop::NULL, 0, 0, Oop::NULL);
    assert_eq!(first_byte(&frame), FrameKind::METHOD_TAG);
    frame.kind = FrameKind::Block;
    assert_eq!(first_byte(&frame), FrameKind::BLOCK_TAG);
    frame.kind = FrameKind::Native(NativeKind::AfterFault(mt_process::FaultCompletion::Discard));
    assert_eq!(first_byte(&frame), FrameKind::NATIVE_TAG);
    assert_eq!(first_byte(&Marker::None), Marker::NONE_TAG);
    assert_ne!(
        first_byte(&Marker::Unwind { done: false }),
        Marker::NONE_TAG
    );
}

#[test]
fn the_entry_points_are_b1s_with_their_depths() {
    use Instruction as I;
    // `^ t0 + t1` with a backward jump around nothing: 0 pushTemporary 0, 1.. pushTemporary 1,
    // sendSpecial +, returnMethod.
    let code = bytecodes(&[
        I::PushTemporary(0),
        I::PushTemporary(1),
        I::SendSpecial(SpecialSelector::Plus),
        I::Send {
            selector: 0,
            arity: 0,
        },
        I::ReturnMethod,
    ]);
    let info = MethodInfo {
        bytecodes: &code,
        num_temps: 2,
        num_args: 0,
        literals: 1,
    };
    for (arch, compile, branch) in ARCHITECTURES {
        let out = compile(&info, false, 0x1000, 0x2000, helpers(), 0, CodeMode::Plain).unwrap();
        let pcs: Vec<(u32, u32)> = out.entries.iter().map(|e| (e.pc, e.depth)).collect();
        let decoded: Vec<u32> = {
            let mut pcs = Vec::new();
            let mut pc = 0;
            while pc < code.len() {
                pcs.push(pc as u32);
                pc = Instruction::decode(&code, pc).unwrap().1;
            }
            pcs
        };
        // pc 0 (depth 0); the pc after the first push, whose check can miss (depth 1, finding 4 of
        // the review of slice WS-J1a); the sendSpecial's own pc (depth 2) and the pc after it, the
        // send's own (depth 1); the pc after the send (depth 1, the return).
        assert_eq!(
            pcs,
            vec![
                (decoded[0], 0),
                (decoded[1], 1),
                (decoded[2], 2),
                (decoded[3], 1),
                (decoded[4], 1)
            ]
        );
        assert_eq!(out.max_depth, 2);
        assert!(out.entries.iter().all(|e| e.entry == e.resume));
        // Two send sites, each continuing at the entry point after it (slice WS-J1b).
        let conts: Vec<(u32, u32)> = out.conts.iter().map(|c| (c.pc, c.depth)).collect();
        assert_eq!(conts, vec![(decoded[3], 1), (decoded[4], 1)]);
        for c in &out.conts {
            let e = out.entries.iter().find(|e| e.pc == c.pc).unwrap();
            assert_eq!(c.entry, e.entry);
        }
        // Under the stress each entry's resumption lies past its stress exit.
        let stressed = compile(&info, true, 0x1000, 0x2000, helpers(), 0, CodeMode::Plain).unwrap();
        assert!(
            stressed
                .entries
                .iter()
                .all(|e| e.resume == e.entry + branch),
            "{arch}"
        );
    }
}

/// §28.3 (slice WS-LY2): the three accesses by name are left to the interpreter, which looks the
/// variable up, and the code after each goes on compiled. The operand depths are those of the accesses by
/// number, and a method that has one compiles on every architecture.
#[test]
fn an_access_by_name_is_the_interpreters_and_the_code_after_it_goes_on() {
    use Instruction as I;
    let code = bytecodes(&[
        I::PushReceiverVariableByName(0),
        I::StoreReceiverVariableByName(1),
        I::PopStoreReceiverVariableByName(2),
        I::PushSelf,
        I::ReturnMethod,
    ]);
    let info = MethodInfo {
        bytecodes: &code,
        num_temps: 0,
        num_args: 0,
        literals: 0,
    };
    let analysed = crate::compile::analyse(&info).unwrap();
    for (k, &(pc, ins, next)) in analysed.instrs.iter().enumerate().take(3) {
        assert_eq!(
            analysed.exit_cause(&ins),
            Some(crate::EXIT_STEP_INSTR),
            "{ins}"
        );
        assert!(analysed.is_entry[next as usize], "after {ins}");
        assert_eq!(analysed.depth[k], Some(u32::from(pc > 0)), "before {ins}");
    }
    assert_eq!((analysed.depth[3], analysed.max_depth), (Some(0), 1));
    for (_, compile, _) in ARCHITECTURES {
        assert!(compile(&info, false, 0, 0, helpers(), 0, CodeMode::Plain).is_ok());
    }
}

#[test]
fn unverified_and_unresolved_code_is_refused() {
    use Instruction as I;
    fn info(code: &[u8]) -> MethodInfo<'_> {
        MethodInfo {
            bytecodes: code,
            num_temps: 0,
            num_args: 0,
            literals: 0,
        }
    }
    for (_, compile, _) in ARCHITECTURES {
        // A pop of nothing.
        let code = bytecodes(&[I::Pop, I::ReturnMethod]);
        assert_eq!(
            compile(&info(&code), false, 0, 0, helpers(), 0, CodeMode::Plain).err(),
            Some(CompileError::Unverified)
        );
        // Depths that disagree where two paths meet: true jumps over a push.
        let code = bytecodes(&[
            I::PushTrue,
            I::JumpIfTrue(1),
            I::PushNil,
            I::PushNil,
            I::ReturnMethod,
        ]);
        assert_eq!(
            compile(&info(&code), false, 0, 0, helpers(), 0, CodeMode::Plain).err(),
            Some(CompileError::Unverified)
        );
        // A jump past the end.
        let code = bytecodes(&[I::Jump(200), I::PushNil, I::ReturnMethod]);
        assert_eq!(
            compile(&info(&code), false, 0, 0, helpers(), 0, CodeMode::Plain).err(),
            Some(CompileError::Unresolved)
        );
        assert_eq!(
            compile(&info(&[]), false, 0, 0, helpers(), 0, CodeMode::Plain).err(),
            Some(CompileError::Undecodable)
        );
    }
}

/// Generated methods (slice WS-J2a): straight-line code over every instruction, conditional
/// jumps over balanced bodies, loops, jumps over unreached code and every return, with indexes
/// now and then beyond the method's temporaries or literals.
mod generated {
    use mt_bytecode::{Instruction, SpecialSelector};

    pub(super) struct Rng(pub(super) u64);

    impl Rng {
        pub(super) fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        pub(super) fn below(&mut self, n: u64) -> u64 {
            if n == 0 { 0 } else { self.next() % n }
        }
    }

    /// What each instruction does to the operand stack: operands it takes, operands it leaves.
    fn effect(ins: &Instruction) -> (u32, u32) {
        use Instruction as I;
        match *ins {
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
            _ => (0, 1),
        }
    }

    pub(super) struct Gen {
        pub(super) rng: Rng,
        pub(super) temps: u16,
        pub(super) literals: u16,
    }

    impl Gen {
        /// One instruction (no jump, no return) at `depth`, appended: the depth after it.
        fn one(&mut self, depth: u32, out: &mut Vec<u8>) -> u32 {
            use Instruction as I;
            let (t, l) = (self.temps, self.literals.max(1));
            let r = &mut self.rng;
            let wild = r.below(40) == 0;
            let tn = if wild {
                t + r.below(3) as u16
            } else {
                r.below(u64::from(t.max(1))) as u16
            };
            let ln = if wild {
                l + r.below(3) as u16
            } else {
                r.below(u64::from(l)) as u16
            };
            let temp = t > 0 || wild;
            loop {
                let (level, index) = (r.below(3) as u16, r.below(5) as u16);
                let ins = match r.below(28) {
                    0 if temp => I::PushTemporary(tn),
                    1 => I::PushReceiverVariable(r.below(10) as u16),
                    2 => I::PushLiteral(ln),
                    3 => I::PushGlobal(ln),
                    4 => I::PushOuterTemporary { level, index },
                    5 => I::PushSelf,
                    6 => I::PushNil,
                    7 => I::PushTrue,
                    8 => I::PushFalse,
                    9 if r.below(4) == 0 => I::PushThisContext,
                    10 if depth >= 1 && temp => I::StoreTemporary(tn),
                    11 if depth >= 1 && temp => I::PopStoreTemporary(tn),
                    12 if depth >= 1 && temp => I::PopBindTemporary(tn),
                    13 if depth >= 1 => I::StoreReceiverVariable(r.below(10) as u16),
                    14 if depth >= 1 => I::PopStoreReceiverVariable(r.below(10) as u16),
                    15 if depth >= 1 => I::StoreOuterTemporary { level, index },
                    16 if depth >= 1 => I::PopStoreOuterTemporary { level, index },
                    17 if depth >= 1 && r.below(3) == 0 => I::StoreGlobal(ln),
                    18 if depth >= 1 && r.below(3) == 0 => I::PopStoreGlobal(ln),
                    19 | 20 if depth >= 2 => {
                        I::SendSpecial(SpecialSelector::ALL[r.below(14) as usize])
                    }
                    21 | 22 => {
                        let arity = r.below(4) as u16;
                        if depth < u32::from(arity) + 1 {
                            continue;
                        }
                        if r.below(4) == 0 {
                            I::SuperSend {
                                selector: ln,
                                arity,
                            }
                        } else {
                            I::Send {
                                selector: ln,
                                arity,
                            }
                        }
                    }
                    23 => {
                        let copied = if r.below(6) == 0 {
                            r.below(u64::from(depth) + 1) as u16
                        } else {
                            0
                        };
                        I::CreateBlock { block: ln, copied }
                    }
                    24 | 25 if depth >= 1 => I::Pop,
                    26 if depth >= 1 => I::Dup,
                    // A large operand: a long encoding.
                    27 if r.below(8) == 0 => I::PushLiteral(300 + r.below(200) as u16),
                    _ => continue,
                };
                let (takes, leaves) = effect(&ins);
                ins.encode(out);
                return depth - takes + leaves;
            }
        }

        /// `len` pieces of code that leave `depth` as they found it.
        fn balanced(&mut self, depth: u32, len: u32, nest: u32, out: &mut Vec<u8>) {
            use Instruction as I;
            let mut d = depth;
            for _ in 0..len {
                match self.rng.below(12) {
                    0 if nest > 0 => {
                        I::PushTrue.encode(out);
                        let mut body = Vec::new();
                        let inner = 1 + self.rng.below(6) as u32;
                        self.balanced(d, inner, nest - 1, &mut body);
                        let over = body.len() as u16;
                        if self.rng.below(2) == 0 {
                            I::JumpIfTrue(over).encode(out);
                        } else {
                            I::JumpIfFalse(over).encode(out);
                        }
                        out.extend_from_slice(&body);
                    }
                    1 if nest > 0 => {
                        let start = out.len();
                        let inner = 1 + self.rng.below(6) as u32;
                        self.balanced(d, inner, nest - 1, out);
                        // The jump's distance counts its own bytes, whose form depends on it.
                        let mut back = (out.len() - start + 2) as u16;
                        loop {
                            let mut j = Vec::new();
                            I::JumpBackward(back).encode(&mut j);
                            let want = (out.len() + j.len() - start) as u16;
                            if want == back {
                                out.extend_from_slice(&j);
                                break;
                            }
                            back = want;
                        }
                    }
                    2 if nest > 0 => {
                        let mut dead = Vec::new();
                        let mut dd = d;
                        for _ in 0..1 + self.rng.below(3) {
                            dd = self.one(dd, &mut dead);
                        }
                        I::Jump(dead.len() as u16).encode(out);
                        out.extend_from_slice(&dead);
                    }
                    _ => d = self.one(d, out),
                }
            }
            for _ in depth..d {
                I::Pop.encode(out);
            }
            for _ in d..depth {
                I::PushNil.encode(out);
            }
        }

        /// A method: a balanced body, then a return of any kind or none.
        pub(super) fn method(&mut self) -> Vec<u8> {
            use Instruction as I;
            let mut out = Vec::new();
            let len = if self.rng.below(30) == 0 {
                400 + self.rng.below(800)
            } else {
                1 + self.rng.below(40)
            };
            self.balanced(0, len as u32, 3, &mut out);
            match self.rng.below(5) {
                0 => {}
                1 => [I::PushSelf, I::ReturnBlock]
                    .iter()
                    .for_each(|i| i.encode(&mut out)),
                2 => [I::PushNil, I::ReturnNonLocal]
                    .iter()
                    .for_each(|i| i.encode(&mut out)),
                _ => [I::PushSelf, I::ReturnMethod]
                    .iter()
                    .for_each(|i| i.encode(&mut out)),
            }
            out
        }
    }
}

/// Both template sets give every generated method the same answer (slice WS-J2a), in each mode
/// (slice WS-J3b2): refused alike, or compiled with the same entry points at the same `pc`s and
/// depths, the same continuations (bound alike) and the same deepest point; the x86-64 code's
/// entries and continuations inside its bytes, each stress exit one branch long — so `lib.rs`'s
/// contract holds for x86-64's code as for arm64's, whatever template a method meets.
#[test]
fn both_architectures_give_every_method_the_same_entry_points() {
    use generated::{Gen, Rng};
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut compiled, mut refused) = (0, 0);
    for _ in 0..3000 {
        let temps = rng.below(7) as u16;
        let args = rng.below(u64::from(temps) + 1) as u16;
        let literals = rng.below(40) as u16;
        let stress = rng.below(3) == 0;
        let sites = rng.below(1 << 20) as u32;
        let code = Gen {
            rng: Rng(rng.next() | 1),
            temps,
            literals,
        }
        .method();
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: temps,
            num_args: args,
            literals: usize::from(literals),
        };
        let (exit, helper) = (0x7F00_1000_0040, 0x7F00_1000_0100);
        for mode in [CodeMode::Plain, CodeMode::InAttempt] {
            let arm = compile::compile(&info, stress, exit, helper, helpers(), sites, mode);
            let x64 = compile_x64::compile(&info, stress, exit, helper, helpers(), sites, mode);
            let (arm, x64) = match (arm, x64) {
                (Ok(arm), Ok(x64)) => (arm, x64),
                (arm, x64) => {
                    assert_eq!(arm.err(), x64.err(), "{mode:?} {code:?}");
                    refused += 1;
                    continue;
                }
            };
            compiled += 1;
            same_answer(&arm, &x64, stress, &code, mode);
        }
    }
    assert!(
        compiled > 5000 && refused > 0,
        "{compiled} compiled, {refused} refused"
    );
}

/// The number of a send's arguments and the numbers of a method's temporaries are the source's choice,
/// up to 65,535. A linked send takes the first off the callee's base and off the temporaries it fills:
/// on arm64 in two instructions where one holds only 12 bits, on x86-64 as an immediate of 32 bits.
/// The arm64 encoder gave up at 4,097 and with it the program.
#[test]
fn both_architectures_compile_thousands_of_arguments_and_temporaries() {
    let (exit, helper) = (0x7F00_1000_0040, 0x7F00_1000_0100);
    let both = |info: &MethodInfo<'_>, mode| {
        let arm = compile::compile(info, false, exit, helper, helpers(), 0, mode).unwrap();
        let x64 = compile_x64::compile(info, false, exit, helper, helpers(), 0, mode).unwrap();
        same_answer(&arm, &x64, false, &[], mode);
        (arm, x64)
    };
    for n in [1000u16, 4095, 4096, 4097, 5000, 65_535] {
        let mut code = Vec::new();
        Instruction::PushSelf.encode(&mut code);
        for _ in 0..n {
            Instruction::PushNil.encode(&mut code);
        }
        let send = Instruction::Send {
            selector: 0,
            arity: n,
        };
        send.encode(&mut code);
        Instruction::PushThisContext.encode(&mut code);
        let last = n - 1;
        let mut temporaries = Vec::new();
        for i in [
            Instruction::PushTemporary(last),
            Instruction::PopStoreTemporary(last),
            Instruction::PushTemporary(0),
            Instruction::ReturnMethod,
        ] {
            i.encode(&mut temporaries);
        }
        for mode in [CodeMode::Plain, CodeMode::InAttempt] {
            let (arm, x64) = both(
                &MethodInfo {
                    bytecodes: &code,
                    num_temps: 0,
                    num_args: 0,
                    literals: 1,
                },
                mode,
            );
            // What `sub xr, xr, #imm` takes off in all: the arguments, and one for each round of the
            // loop that fills the temporaries.
            let taken = |r: u32| -> u32 {
                arm.bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|w| u32::from_le_bytes(*w))
                    .filter(|w| w & 0xFF80_03FF == 0xD100_0000 | (r << 5) | r)
                    .map(|w| ((w >> 10) & 0xFFF) << (12 * ((w >> 22) & 1)))
                    .sum()
            };
            let n32 = u32::from(n);
            assert_eq!((taken(12), taken(9)), (n32, n32 + 1), "{n} arguments");
            // `sub rbp, imm32` and `sub rax, imm32`.
            for opcode in [&[0x48, 0x81, 0xED][..], &[0x48, 0x2D]] {
                let bytes = [opcode, &n32.to_le_bytes()].concat();
                let found = x64.bytes.windows(bytes.len()).filter(|w| *w == bytes);
                assert_eq!(found.count(), 1, "{n} arguments, {opcode:x?}");
            }
            for num_args in [0, n] {
                both(
                    &MethodInfo {
                        bytecodes: &temporaries,
                        num_temps: n,
                        num_args,
                        literals: 0,
                    },
                    mode,
                );
            }
        }
    }
}

/// [`both_architectures_give_every_method_the_same_entry_points`]'s comparison of one method's
/// two compilations in `mode`.
fn same_answer(arm: &Output, x64: &Output, stress: bool, code: &[u8], mode: CodeMode) {
    let at =
        |o: &Output| -> Vec<(u32, u32)> { o.entries.iter().map(|e| (e.pc, e.depth)).collect() };
    assert_eq!(at(arm), at(x64), "{mode:?} {code:?}");
    let conts = |o: &Output| -> Vec<(u32, u32, bool)> {
        o.conts
            .iter()
            .map(|c| (c.pc, c.depth, c.entry == u32::MAX))
            .collect()
    };
    assert_eq!(conts(arm), conts(x64), "{mode:?} {code:?}");
    assert_eq!(arm.max_depth, x64.max_depth);
    let len = x64.bytes.len() as u32;
    for e in &x64.entries {
        assert!(e.entry < len && e.resume < len);
        let stress_exit = if stress { 5 } else { 0 };
        assert_eq!(e.resume, e.entry + stress_exit, "{mode:?} {code:?}");
    }
    for c in x64.conts.iter().filter(|c| c.entry != u32::MAX) {
        assert!(
            x64.entries
                .iter()
                .any(|e| e.entry == c.entry && e.pc == c.pc)
        );
    }
}

/// A `jumpBackward` to `start` appended to `code`: its distance counts its own bytes, whose
/// form depends on the distance.
fn jump_back(code: &mut Vec<u8>, start: usize) {
    let mut back = (code.len() + 2 - start) as u16;
    loop {
        let mut j = Vec::new();
        Instruction::JumpBackward(back).encode(&mut j);
        let want = (code.len() + j.len() - start) as u16;
        if want == back {
            code.extend_from_slice(&j);
            return;
        }
        back = want;
    }
}

/// A method of the golden listing: its name, bytecodes, temporaries, arguments, literals, whether
/// with the exit stress, and its mode.
type Golden = (&'static str, Vec<u8>, u16, u16, usize, bool, CodeMode);

/// The methods of the golden listing: every template (each special selector, every send and
/// store kind, the jumps, a loop, unreached code, an exit, a block's creation, a return) without
/// the exit stress, and a loop with sends and a block's return under it — each in `Plain` and,
/// since slice WS-J3b2, in `InAttempt` (the code epoch's compares, the window's tests and the
/// store helper's calls).
fn golden_methods() -> Vec<Golden> {
    use Instruction as I;
    let enc = |instrs: &[I], out: &mut Vec<u8>| instrs.iter().for_each(|i| i.encode(out));
    let mut every = Vec::new();
    enc(
        &[
            I::PushTemporary(0),
            I::PopStoreTemporary(1),
            I::PushReceiverVariable(2),
            I::StoreReceiverVariable(1),
            I::PopStoreReceiverVariable(0),
            I::PushLiteral(0),
            I::PushGlobal(1),
            I::PopBindTemporary(2),
            I::StoreTemporary(0),
            I::Pop,
            I::PushOuterTemporary { level: 1, index: 0 },
            I::PushOuterTemporary { level: 2, index: 1 },
            I::StoreOuterTemporary { level: 1, index: 2 },
            I::PopStoreOuterTemporary { level: 2, index: 0 },
            I::PushSelf,
            I::PushNil,
            I::PushTrue,
            I::PushFalse,
            I::Dup,
            I::Pop,
            I::Pop,
            I::Pop,
            I::Pop,
            I::Pop,
        ],
        &mut every,
    );
    for s in SpecialSelector::ALL {
        enc(
            &[
                I::PushTemporary(0),
                I::PushTemporary(1),
                I::SendSpecial(s),
                I::Pop,
            ],
            &mut every,
        );
    }
    enc(
        &[
            I::Send {
                selector: 2,
                arity: 0,
            },
            I::PushTemporary(0),
            I::Send {
                selector: 3,
                arity: 1,
            },
            I::PushTemporary(0),
            I::PushTemporary(1),
            I::SuperSend {
                selector: 2,
                arity: 2,
            },
            I::CreateBlock {
                block: 3,
                copied: 0,
            },
            I::Pop,
        ],
        &mut every,
    );
    let mut body = Vec::new();
    enc(&[I::PushNil, I::Pop], &mut body);
    enc(
        &[I::PushTrue, I::JumpIfFalse(body.len() as u16)],
        &mut every,
    );
    every.extend_from_slice(&body);
    enc(
        &[I::PushFalse, I::JumpIfTrue(body.len() as u16)],
        &mut every,
    );
    every.extend_from_slice(&body);
    let start = every.len();
    every.extend_from_slice(&body);
    jump_back(&mut every, start);
    enc(&[I::Jump(body.len() as u16)], &mut every);
    every.extend_from_slice(&body);
    enc(&[I::PushThisContext, I::Pop, I::ReturnMethod], &mut every);

    // The loop: `[t0 < t1] whileTrue: [self foo]. ^ self` in a block.
    let mut looping = Vec::new();
    let mut inner = Vec::new();
    enc(
        &[
            I::PushSelf,
            I::Send {
                selector: 0,
                arity: 0,
            },
            I::Pop,
        ],
        &mut inner,
    );
    let start = looping.len();
    enc(
        &[
            I::PushTemporary(0),
            I::PushTemporary(1),
            I::SendSpecial(SpecialSelector::Less),
        ],
        &mut looping,
    );
    enc(&[I::JumpIfFalse(0)], &mut looping);
    let over = looping.len();
    looping.extend_from_slice(&inner);
    jump_back(&mut looping, start);
    // The conditional jump's distance, now that the loop's end is known (a jump's operand is
    // two bytes, whatever its distance).
    let mut patched = Vec::new();
    I::JumpIfFalse((looping.len() - over) as u16).encode(&mut patched);
    looping[over - patched.len()..over].copy_from_slice(&patched);
    enc(&[I::PushSelf, I::ReturnBlock], &mut looping);
    vec![
        (
            "every template",
            every.clone(),
            3,
            1,
            4,
            false,
            CodeMode::Plain,
        ),
        (
            "a loop under the exit stress",
            looping.clone(),
            2,
            2,
            1,
            true,
            CodeMode::Plain,
        ),
        (
            "every template, InAttempt",
            every,
            3,
            1,
            4,
            false,
            CodeMode::InAttempt,
        ),
        (
            "a loop under the exit stress, InAttempt",
            looping,
            2,
            2,
            1,
            true,
            CodeMode::InAttempt,
        ),
    ]
}

/// The x86-64 golden listing (`crates/mt-jit/golden/x64.lst`; ADR-036's notes of slice WS-J2a):
/// the trampolines and [`golden_methods`] as the encoder writes them, compared with the file,
/// which `tools/x64_golden_check.py` checks against the system's assembler. With
/// `MANYTALK_UPDATE_GOLDEN=1` the test rewrites the file. Not in the builds that observe every
/// store, whose stores are jumps to the interpreter.
#[test]
fn the_x64_golden_listing_holds() {
    if mt_heap::STORE_SITE_OBSERVED {
        return;
    }
    let methods = golden_methods();
    let infos: Vec<(&str, MethodInfo<'_>, bool, CodeMode)> = methods
        .iter()
        .map(|(name, code, temps, args, literals, stress, mode)| {
            let info = MethodInfo {
                bytecodes: code,
                num_temps: *temps,
                num_args: *args,
                literals: *literals,
            };
            (*name, info, *stress, *mode)
        })
        .collect();
    let helpers = Helpers {
        create_block: 0x7F12_3456_7000,
        send: 0x7F12_3456_8000,
        store: 0x7F12_3456_9000,
        floats: compile::FLOATS,
    };
    let text = compile_x64::listing(&infos, 0x7F00_1000_0040, 0x7F00_1000_0100, helpers);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/golden/x64.lst");
    if std::env::var_os("MANYTALK_UPDATE_GOLDEN").is_some() {
        std::fs::write(path, &text).expect("the golden listing written");
        return;
    }
    // A checkout may have turned the line ends into the system's.
    let golden = std::fs::read_to_string(path)
        .expect("the golden listing (MANYTALK_UPDATE_GOLDEN=1 writes it)")
        .replace("\r\n", "\n");
    if golden != text {
        let (k, (want, got)) = golden
            .lines()
            .zip(text.lines())
            .enumerate()
            .find(|(_, (a, b))| a != b)
            .unwrap_or((0, ("(lengths differ)", "")));
        panic!(
            "the x86-64 code differs from crates/mt-jit/golden/x64.lst at line {}: {want:?} != \
             {got:?} (MANYTALK_UPDATE_GOLDEN=1 rewrites it; tools/x64_golden_check.py checks it)",
            k + 1
        );
    }
}

/// The digest of what a template set emits for the golden methods and 3 000 generated ones, in
/// both modes, with and without the exit stress: FNV-1a over each method's bytes, entry points and
/// continuations (ADR-037 F.3; slice WS-Y2). `compile` is the code without `--low-latency`.
fn emission_digest(compile: CompileFn) -> u64 {
    use generated::{Gen, Rng};
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
        }
    };
    let (exit, helper) = (0x7F00_1000_0040, 0x7F00_1000_0100);
    let helpers = Helpers {
        create_block: 0x7F12_3456_7000,
        send: 0x7F12_3456_8000,
        store: 0x7F12_3456_9000,
        floats: compile::FLOATS,
    };
    let mut emit = |info: &MethodInfo<'_>, stress: bool, sites: u32, mode: CodeMode| match compile(
        info, stress, exit, helper, helpers, sites, mode,
    ) {
        Ok(out) => {
            eat(&out.bytes);
            for e in &out.entries {
                eat(&[e.pc, e.entry, e.resume, e.depth]
                    .map(u32::to_le_bytes)
                    .concat());
            }
            for c in &out.conts {
                eat(&[c.entry, c.pc, c.depth].map(u32::to_le_bytes).concat());
            }
            eat(&out.max_depth.to_le_bytes());
        }
        Err(e) => eat(format!("{e:?}").as_bytes()),
    };
    for (_, code, temps, args, literals, stress, mode) in golden_methods() {
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: temps,
            num_args: args,
            literals,
        };
        emit(&info, stress, 0, mode);
    }
    let mut rng = Rng(0x5EED_F0FF_0E3D_1E57);
    for _ in 0..3000 {
        let temps = rng.below(7) as u16;
        let args = rng.below(u64::from(temps) + 1) as u16;
        let literals = rng.below(40) as u16;
        let stress = rng.below(3) == 0;
        let sites = rng.below(1 << 20) as u32;
        let code = Gen {
            rng: Rng(rng.next() | 1),
            temps,
            literals,
        }
        .method();
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: temps,
            num_args: args,
            literals: usize::from(literals),
        };
        for mode in [CodeMode::Plain, CodeMode::InAttempt] {
            emit(&info, stress, sites, mode);
        }
    }
    h
}

/// Without `--low-latency` both template sets emit what they emitted before the switch existed,
/// byte for byte (ADR-037 F.3, the administrator's decision D195 (3): "the JIT emits today's
/// store and allocation sequences when the switch is off"; slice WS-Y2): the digest of
/// [`emission_digest`]'s corpus — every template in both modes, with and without the exit stress,
/// and 3 000 generated methods — is the one main's emitters gave at the slice's base (deb0ea59's
/// `compile.rs` and `compile_x64.rs`, m3 be59e826). A change to the emitters' off form changes
/// it; a deliberate one writes the new digests here with its reason. Not in the builds that
/// observe every store, whose stores are branches to the interpreter.
///
/// Slice WS-SP1 wrote them anew: a send that isn't to `super` looks through the site's three other
/// entries before it goes to the helper, and an entry's `extra` has 16 bits. Nothing else in the
/// x86-64 listing changed. Slice WS-SP5 as well: where a special selector's SmallInteger path has no
/// answer, the site asks the Float routine before it sends. And runtime layout 18 (Foundation §28.1): a return
/// no longer stores the `pc` into an environment, whose variables begin two slots earlier.
#[test]
fn the_off_emission_is_the_emitters_before_the_switch() {
    if mt_heap::STORE_SITE_OBSERVED {
        return;
    }
    let arm64 = emission_digest(compile::compile);
    let x64 = emission_digest(compile_x64::compile);
    // The send prelude's mask is the stand-in's bit (`Header0::REMOTE`; ADR-T01 D.2, ADR-036's
    // amendment of 2026-12-04), so every compiled cache hit but a super send's tests it. The first
    // pair of digests holds under the mask 0, the one before TESSERA was merged (taken on
    // 2027-01-02 with the mask set to 0 for the run).
    let expected = if mt_core::Header0::SEND_PRELUDE_MASK == 0 {
        (0xF20F_722D_4A56_0C2C, 0x24AF_E55A_33D7_4E06)
    } else {
        (0x034D_9802_7F2A_DDC5, 0x496C_D274_2672_0A04)
    };
    assert_eq!(
        (arm64, x64),
        expected,
        "the off emission's digests (arm64, x86-64): {arm64:#018x}, {x64:#018x}"
    );
}

/// With `--low-latency` (ADR-037 C.3, F.3; slices WS-Y2, WS-Y3, WS-Y5) `Plain` code tests the
/// predicate before every reference store and before nothing else, on both architectures. arm64's
/// `local_predicate` begins with the load of space 3's base into `x2`, its third word the shift;
/// x86-64's with `mov r9, r8` and the subtraction of the base, its third instruction the shift,
/// and ends at the label its first branch goes to, the store right after it. Counted per method
/// over the golden methods and 500 generated ones, the two architectures' predicates agree;
/// x86-64's stores are the same with the switch as without it, each behind a
/// predicate (C.5: one of an immediate needs none, which escapes nothing and is put
/// into `r8` by the instruction before). Without the switch neither emits a predicate, nor in
/// `InAttempt` code compiled without it (the region asks for the predicate in `Plain` code
/// alone).
#[test]
fn the_low_latency_emission_tests_every_reference_store() {
    use generated::{Gen, Rng};
    use std::mem::offset_of;

    use crate::Ctx;
    use crate::a64::{Asm, R};
    if mt_heap::STORE_SITE_OBSERVED {
        return;
    }
    let word = |f: &dyn Fn(&mut Asm)| {
        let mut a = Asm::new();
        f(&mut a);
        a.code[0]
    };
    let base_load = word(&|a| a.ldr(R(2), R(19), offset_of!(Ctx, local_base) as u32));
    let shift = word(&|a| a.lsr_imm(R(2), R(2), mt_heap::SPACE_SHIFT));
    let predicates = |bytes: &[u8]| {
        let words: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        let at: Vec<usize> = (0..words.len())
            .filter(|&i| words[i] == base_load)
            .collect();
        // Each load begins the four words, the shift its third.
        assert!(at.iter().all(|&i| words.get(i + 2) == Some(&shift)));
        at.len()
    };
    let helpers = Helpers {
        create_block: 0x7F12_3456_7000,
        send: 0x7F12_3456_8000,
        store: 0x7F12_3456_9000,
        floats: compile::FLOATS,
    };
    let (exit, helper) = (0x7F00_1000_0040, 0x7F00_1000_0100);
    let sub_base = format!("sub r9, qword ptr [rbx + {}]", offset_of!(Ctx, local_base));
    let shr = format!("shr r9, {}", mt_heap::SPACE_SHIFT);
    // x86-64's listing of `info` in `mode`, the method's lines: its predicates, its stores, the
    // stores right after a predicate and the stores of an immediate (the `pc`'s).
    let x64 = |info: &MethodInfo<'_>, stress: bool, local: bool, mode: CodeMode| {
        let text =
            compile_x64::listing_as(&[("m", *info, stress, mode)], exit, helper, helpers, local);
        let body = text.split("## m\n").nth(1).expect("the method's section");
        // An instruction's text, or a label's name with its colon.
        let lines: Vec<&str> = body
            .lines()
            .map(|l| if l.ends_with(':') { l } else { &l[42..] })
            .collect();
        let is_store = |l: &str| l.starts_with("mov qword ptr [rcx + ") && l.ends_with(", r8");
        let stores = lines.iter().filter(|l| is_store(l)).count();
        let immediate_stores = (1..lines.len())
            .filter(|&i| is_store(lines[i]))
            .filter(|&i| {
                let before = lines[i - 1];
                (before.starts_with("mov r8") || before.starts_with("movabs r8"))
                    && !before.contains('[')
            })
            .count();
        let mut predicates = 0;
        for i in (1..lines.len()).filter(|&i| lines[i] == sub_base) {
            assert_eq!(lines[i - 1], "mov r9, r8", "(i)'s first instruction");
            assert_eq!(lines.get(i + 1), Some(&shr.as_str()), "(i)'s shift");
            let store = lines[i + 2]
                .strip_prefix("{disp32} jne ")
                .expect("(i)'s branch past (ii)");
            let at = lines
                .iter()
                .position(|l| l.strip_suffix(':') == Some(store))
                .expect("the store's label");
            assert!(
                lines[at - 1].starts_with("{disp32} jb "),
                "(ii)'s last branch to the miss before the store's label (the escaped bit's)"
            );
            assert!(is_store(lines[at + 1]), "the store after the predicate");
            predicates += 1;
        }
        (predicates, stores, immediate_stores)
    };
    let mut tested = 0;
    let mut check = |info: &MethodInfo<'_>, stress: bool| {
        let arm = |local: bool, mode: CodeMode| {
            compile::compile_as(info, stress, exit, helper, helpers, 0, mode, local, local)
        };
        let (Ok(off), Ok(on), Ok(attempt)) = (
            arm(false, CodeMode::Plain),
            arm(true, CodeMode::Plain),
            arm(false, CodeMode::InAttempt),
        ) else {
            return;
        };
        assert_eq!(predicates(&off.bytes), 0, "a predicate without the switch");
        assert_eq!(
            predicates(&attempt.bytes),
            0,
            "a predicate in InAttempt code"
        );
        let (x_on, stores_on, immediate) = x64(info, stress, true, CodeMode::Plain);
        let (x_off, stores_off, _) = x64(info, stress, false, CodeMode::Plain);
        let (x_attempt, _, _) = x64(info, stress, false, CodeMode::InAttempt);
        assert_eq!(
            (x_off, x_attempt),
            (0, 0),
            "x86-64: a predicate off or in InAttempt"
        );
        assert_eq!(stores_on, stores_off, "x86-64 keeps every store inline");
        assert_eq!(
            x_on + immediate,
            stores_on,
            "x86-64: a predicate before each reference store: {:?}",
            info.bytecodes
        );
        assert_eq!(
            predicates(&on.bytes),
            x_on,
            "arm64's predicates against x86-64's: {:?}",
            info.bytecodes
        );
        assert_eq!(on.local_stores as usize, x_on, "arm64's count");
        tested += usize::from(x_on > 0);
    };
    for (_, code, temps, args, literals, stress, mode) in golden_methods() {
        if mode == CodeMode::Plain {
            let info = MethodInfo {
                bytecodes: &code,
                num_temps: temps,
                num_args: args,
                literals,
            };
            check(&info, stress);
        }
    }
    let mut rng = Rng(0x0057_0E5D_1A7E_0C41);
    for _ in 0..500 {
        let temps = rng.below(7) as u16;
        let args = rng.below(u64::from(temps) + 1) as u16;
        let literals = rng.below(40) as u16;
        let stress = rng.below(3) == 0;
        let code = Gen {
            rng: Rng(rng.next() | 1),
            temps,
            literals,
        }
        .method();
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: temps,
            num_args: args,
            literals: usize::from(literals),
        };
        check(&info, stress);
    }
    assert!(tested > 100, "{tested} methods with a reference store");
}

/// Space 3's tables as compiled code's predicate reads them (ADR-037 A.4, C.3; slices WS-Y3,
/// WS-Y5), and C.3's answer for a store over them: the model both architectures' predicates are
/// held to — arm64's run on the Mac, x86-64's run on Windows and modelled instruction by
/// instruction on every system ([`the_x64_predicate_computes_c3s_answer`]).
pub(crate) struct LocalTables {
    /// Space 3's base, `base + 3·SPACE_STRIDE` (`Ctx::local_base`).
    pub(crate) local_base: u64,
    /// Space 3's first word's address (the context's `spaces[3][0]`).
    pub(crate) words: u64,
    /// Its bump pointer: the words allocated (the word the context's `spaces[3][1]` names).
    pub(crate) top: Box<u64>,
    /// The owner table, a word a granule (`Ctx::local_owner` names its first).
    pub(crate) owner: Vec<u64>,
    /// The running domain's owner entry, `u64::MAX` for none (`Ctx::running_domain`).
    pub(crate) running: u64,
    /// The escaped bitmap, a bit per two words of space 3 (`Ctx::local_escaped` names its first
    /// word; slice WS-Y4).
    pub(crate) escaped: Vec<u64>,
}

impl LocalTables {
    /// C.3's answer for a store of `value` into the holder whose H0 lies at `holder`: `true` where
    /// the store needs no out-of-line path — (i) the value's bits outside space 3's stride, or
    /// (ii) the holder's H0 among space 3's allocated words and its granule's entry the running
    /// domain's (an L chunk of it), or since slice WS-Y4 the running domain's LX (a granule that
    /// holds an escaped object) with the holder's own escaped bit clear; `false` for the miss.
    pub(crate) fn model(&self, value: u64, holder: u64) -> bool {
        if value.wrapping_sub(self.local_base) >= mt_heap::SPACE_STRIDE {
            return true;
        }
        let end = self.words + 8 * *self.top;
        if holder < self.words || holder >= end {
            return false;
        }
        let word = ((holder - self.words) / 8) as usize;
        let entry = self.owner[word / mt_heap::GRANULE_WORDS];
        let bit = word / 2;
        entry == self.running
            || (self.running != u64::MAX
                && entry == self.running | mt_heap::OWNER_LX
                && self.escaped[bit / 64] >> (bit % 64) & 1 == 0)
    }

    /// The context's words the predicate reads, from these tables.
    pub(crate) fn lend(&self, ctx: &mut crate::Ctx) {
        ctx.local_base = self.local_base;
        ctx.spaces[mt_heap::LOCAL_SPACE] =
            [self.words as usize, std::ptr::from_ref(&*self.top) as usize];
        ctx.local_owner = self.owner.as_ptr() as u64;
        ctx.running_domain = self.running;
        ctx.local_escaped = self.escaped.as_ptr() as u64;
    }
}

/// The tables and the stores the model tests try (slice WS-Y5): space 3 with five granules
/// allocated, the last in part — the running domain's L, its LX, F, another domain's L, its L
/// again — and a sixth entry past the top; under the running domain, under none and under the
/// other domain. Since slice WS-Y4 the escaped bitmap marks objects in the LX granule — its first
/// (and so its second word's bit), one in its second bitmap word, its last two words' — and one
/// in an L granule of each domain, whose entry answers before any bit is read; the holders take in
/// the LX granule escaped and plain H0s on either side of each. The values: immediates, references
/// of the other spaces, space 3's first and last words, the words around both ends of its stride
/// and words in it with an immediate's tag bits; the holders: H0s in each granule, at its ends and
/// around the top, below space 3's words and in other mappings below and above them.
pub(crate) fn local_cases() -> Vec<(LocalTables, Vec<(u64, u64)>)> {
    use mt_heap::{GRANULE_WORDS, OWNER_FROZEN, OWNER_LX, SPACE_STRIDE};
    let g = GRANULE_WORDS as u64;
    let base = 1u64 << 44;
    let local_base = base + 3 * SPACE_STRIDE;
    let words = 0x0000_6000_0000_0000u64;
    let top = 4 * g + 100;
    let (d, other) = (5u64, 0x3FFF_FFFFu64);
    let owner = vec![d, d | OWNER_LX, OWNER_FROZEN, other, d, d];
    // A bit per two words over the allocated words: the bits of words 0 (an L granule's), g and
    // g + 1, g + 128, 2g − 2 and 2g − 1 (the LX granule's) and 3g + 40 (the other domain's L).
    let mut escaped = vec![0u64; (top as usize / 2) / 64 + 1];
    for w in [0, g, g + 128, 2 * g - 2, 3 * g + 40] {
        let bit = w as usize / 2;
        escaped[bit / 64] |= 1 << (bit % 64);
    }
    let int = |v: i64| Oop::small_integer(v).map_or(1, Oop::raw);
    let values = [
        0,
        int(0),
        int(7),
        int(-1),
        Oop::character(65).map_or(2, Oop::raw),
        base,
        base + 8,
        base + SPACE_STRIDE + 16,
        base + 2 * SPACE_STRIDE + 24,
        local_base - 8,
        local_base - 1,
        local_base,
        local_base + 1,
        local_base + 3,
        local_base + 8,
        local_base + 8 * g,
        local_base + 8 * top,
        local_base + SPACE_STRIDE - 8,
        local_base + SPACE_STRIDE - 1,
        local_base + SPACE_STRIDE,
        local_base + SPACE_STRIDE + 8,
        u64::MAX,
    ];
    let mut holders: Vec<u64> = [
        0,
        1,
        g - 2,
        g - 1,
        g,
        g + 1,
        g + 2,
        g + 64,
        g + 126,
        g + 128,
        g + 130,
        2 * g - 4,
        2 * g - 2,
        2 * g - 1,
        2 * g,
        3 * g + 40,
        4 * g,
        top - 2,
        top - 1,
        top,
        top + 1,
        5 * g,
        6 * g,
    ]
    .iter()
    .map(|k| words + 8 * k)
    .collect();
    holders.extend([
        words - 8,
        words - 16 * g,
        0x1000_0000,
        words + (1 << 40),
        0,
        u64::MAX - 7,
    ]);
    let stores: Vec<(u64, u64)> = values
        .iter()
        .flat_map(|&v| holders.iter().map(move |&h| (v, h)))
        .collect();
    [d, u64::MAX, other]
        .into_iter()
        .map(|running| {
            let tables = LocalTables {
                local_base,
                words,
                top: Box::new(top),
                owner: owner.clone(),
                running,
                escaped: escaped.clone(),
            };
            (tables, stores.clone())
        })
        .collect()
}

/// A model of the x86-64 instructions [`compile_x64::predicate_probe`] is made of, read from its
/// listing's Intel-syntax text, which the encoder writes beside the bytes and
/// `tools/x64_golden_check.py` holds to them through each form's golden (`x64.rs`'s
/// `golden_encodings`): the sixteen registers, ZF and CF, and a memory of the words the probe may
/// read — the context's six, the top's word, the owner table's, the escaped bitmap's (slice
/// WS-Y4) and the stack's —, any other read a failure. Run with Microsoft's convention's
/// arguments, it answers `rax` at the `ret`, with the registers written.
struct X64Model {
    regs: [u64; 16],
    zf: bool,
    cf: bool,
    mem: std::collections::HashMap<u64, u64>,
    written: std::collections::BTreeSet<usize>,
}

impl X64Model {
    const NAMES: [[&'static str; 16]; 2] = [
        [
            "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11",
            "r12", "r13", "r14", "r15",
        ],
        [
            "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d",
            "r12d", "r13d", "r14d", "r15d",
        ],
    ];

    /// A register's number and whether it is named at 64 bits.
    fn reg(name: &str) -> Option<(usize, bool)> {
        Self::NAMES
            .iter()
            .enumerate()
            .find_map(|(k, names)| names.iter().position(|&n| n == name).map(|r| (r, k == 0)))
    }

    /// A `qword ptr [base + index*scale ± disp]` operand's address.
    fn address(&self, operand: &str) -> u64 {
        let inner = operand
            .strip_prefix("qword ptr [")
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or_else(|| panic!("a memory operand: {operand}"));
        let mut at = 0u64;
        let mut sign = 1i64;
        for term in inner.split(' ') {
            match term {
                "+" => sign = 1,
                "-" => sign = -1,
                t => {
                    let v = if let Some((r, scale)) = t.split_once('*') {
                        let (r, _) = Self::reg(r).expect("an index register");
                        self.regs[r].wrapping_mul(scale.parse().expect("a scale"))
                    } else if let Some((r, _)) = Self::reg(t) {
                        self.regs[r]
                    } else {
                        t.parse::<u64>().expect("a displacement")
                    };
                    at = if sign > 0 {
                        at.wrapping_add(v)
                    } else {
                        at.wrapping_sub(v)
                    };
                }
            }
        }
        at
    }

    fn load(&self, at: u64) -> u64 {
        *self
            .mem
            .get(&at)
            .unwrap_or_else(|| panic!("the probe read {at:#x}, no word it may read"))
    }

    fn set(&mut self, r: usize, wide: bool, v: u64) {
        self.regs[r] = if wide { v } else { v & 0xFFFF_FFFF };
        self.written.insert(r);
    }

    /// Runs `lines` from the first, `rcx`, `rdx` and `r8` the arguments, `rsp` at `stack` with a
    /// return address there, to the `ret`: `rax`.
    fn run(&mut self, lines: &[crate::x64::Line], args: [u64; 3], stack: u64) -> u64 {
        use crate::x64::Line;
        const RETURN: u64 = 0x0BAD_C0DE;
        let (rcx, rdx, r8) = (1, 2, 8);
        self.regs[rcx] = args[0];
        self.regs[rdx] = args[1];
        self.regs[r8] = args[2];
        self.regs[4] = stack;
        self.mem.insert(stack, RETURN);
        let texts: Vec<Option<&str>> = lines
            .iter()
            .map(|l| match l {
                Line::Ins(_, text) => Some(text.as_str()),
                Line::Label(_) => None,
            })
            .collect();
        let label = |name: &str| -> usize {
            let n: u32 = name
                .strip_prefix('L')
                .and_then(|n| n.parse().ok())
                .expect("a label");
            lines
                .iter()
                .position(|l| matches!(l, Line::Label(k) if *k == n))
                .expect("a bound label")
        };
        let mut pc = 0;
        for _ in 0..200 {
            let Some(text) = texts[pc] else {
                pc += 1;
                continue;
            };
            pc += 1;
            let text = text.strip_prefix("{disp32} ").unwrap_or(text);
            let (op, operands) = text.split_once(' ').unwrap_or((text, ""));
            let ops: Vec<&str> = operands.split(", ").collect();
            let source = |m: &X64Model, s: &str| -> u64 {
                if s.contains('[') {
                    m.load(m.address(s))
                } else if let Some((r, _)) = Self::reg(s) {
                    m.regs[r]
                } else {
                    s.parse::<i64>().expect("an immediate") as u64
                }
            };
            match op {
                "push" => {
                    let (r, _) = Self::reg(ops[0]).expect("a register");
                    self.regs[4] -= 8;
                    let v = self.regs[r];
                    self.mem.insert(self.regs[4], v);
                    self.written.insert(4);
                }
                "pop" => {
                    let (r, _) = Self::reg(ops[0]).expect("a register");
                    let v = self.load(self.regs[4]);
                    self.set(r, true, v);
                    self.regs[4] += 8;
                }
                "mov" => {
                    let (r, wide) = Self::reg(ops[0]).unwrap_or_else(|| panic!("a store: {text}"));
                    let v = source(self, ops[1]);
                    self.set(r, wide, v);
                }
                "sub" | "cmp" | "xor" => {
                    let (r, wide) = Self::reg(ops[0]).expect("a register");
                    let (a, b) = (self.regs[r], source(self, ops[1]));
                    let (a, b) = if wide {
                        (a, b)
                    } else {
                        (a & 0xFFFF_FFFF, b & 0xFFFF_FFFF)
                    };
                    let v = if op == "xor" {
                        a ^ b
                    } else {
                        a.wrapping_sub(b)
                    };
                    let v = if wide { v } else { v & 0xFFFF_FFFF };
                    self.zf = v == 0;
                    self.cf = op != "xor" && a < b;
                    if op != "cmp" {
                        self.set(r, wide, v);
                    }
                }
                "shr" => {
                    let (r, wide) = Self::reg(ops[0]).expect("a register");
                    assert!(wide, "{text}");
                    let n: u32 = ops[1].parse().expect("a count");
                    assert!(n > 0 && n < 64, "{text}");
                    let v = self.regs[r];
                    self.cf = (v >> (n - 1)) & 1 == 1;
                    self.zf = v >> n == 0;
                    self.set(r, true, v >> n);
                }
                "bt" => {
                    let (r, wide) = Self::reg(ops[0]).expect("a register");
                    let (b, _) = Self::reg(ops[1]).expect("a bit register");
                    assert!(wide, "{text}");
                    // CF the bit the index names modulo 64; ZF unaffected.
                    self.cf = (self.regs[r] >> (self.regs[b] % 64)) & 1 == 1;
                }
                "jmp" => pc = label(ops[0]),
                "jne" | "je" | "jae" | "jb" => {
                    let taken = match op {
                        "jne" => !self.zf,
                        "je" => self.zf,
                        "jae" => !self.cf,
                        _ => self.cf,
                    };
                    if taken {
                        pc = label(ops[0]);
                    }
                }
                "ret" => {
                    assert_eq!(self.load(self.regs[4]), RETURN, "the return address");
                    assert_eq!(self.regs[4], stack, "the stack balanced");
                    return self.regs[0];
                }
                _ => panic!("no model of `{text}`"),
            }
        }
        panic!("the probe ran 200 instructions without its `ret`");
    }
}

/// x86-64's predicate (slice WS-Y5) computes ADR-037 C.3's answer, on every system: the probe of
/// [`compile_x64::predicate_probe`] modelled instruction by instruction ([`X64Model`]) over
/// [`local_cases`] answers [`LocalTables::model`]'s answer for each store, reads no word but the
/// context's six, the top's, the owner table's, the escaped bitmap's and the stack's, keeps the
/// store's value in `r8`
/// and its holder's H0 in `rcx`, and writes no register but the probe's own (`rax`, `rcx`, `r8`,
/// the saved `rbx`) and the predicate's `r9` and `r10` — the registers it may clobber at the three
/// stores. On Windows on x86-64 the same probe runs natively against the same model
/// (`compile_x64.rs`' `the_local_predicate_answers_c3s_model`).
#[test]
fn the_x64_predicate_computes_c3s_answer() {
    use std::mem::offset_of;

    use crate::Ctx;
    let a = compile_x64::predicate_probe(crate::x64::Asm::with_listing());
    let lines = a.listing().expect("a listing").to_vec();
    const CTX: u64 = 0x0000_2000_0000_0000;
    const STACK: u64 = 0x0000_3000_0000_0000;
    const SAVED_RBX: u64 = 0x5A5A_5A5A;
    let mut tried = [0usize; 2];
    for (tables, stores) in local_cases() {
        let mut ctx = Ctx::new(0);
        tables.lend(&mut ctx);
        let space3 = offset_of!(Ctx, spaces) + 16 * mt_heap::LOCAL_SPACE;
        let mut mem: std::collections::HashMap<u64, u64> = [
            (offset_of!(Ctx, local_base), ctx.local_base),
            (space3, ctx.spaces[mt_heap::LOCAL_SPACE][0] as u64),
            (space3 + 8, ctx.spaces[mt_heap::LOCAL_SPACE][1] as u64),
            (offset_of!(Ctx, local_owner), ctx.local_owner),
            (offset_of!(Ctx, running_domain), ctx.running_domain),
            (offset_of!(Ctx, local_escaped), ctx.local_escaped),
        ]
        .into_iter()
        .map(|(offset, v)| (CTX + offset as u64, v))
        .collect();
        mem.insert(ctx.spaces[mt_heap::LOCAL_SPACE][1] as u64, *tables.top);
        for (k, &entry) in tables.owner.iter().enumerate() {
            mem.insert(ctx.local_owner + 8 * k as u64, entry);
        }
        for (k, &bits) in tables.escaped.iter().enumerate() {
            mem.insert(ctx.local_escaped + 8 * k as u64, bits);
        }
        for (value, holder) in stores {
            let mut model = X64Model {
                regs: [0; 16],
                zf: false,
                cf: false,
                mem: mem.clone(),
                written: std::collections::BTreeSet::new(),
            };
            model.regs[3] = SAVED_RBX;
            let got = model.run(&lines, [value, holder, CTX], STACK);
            let want = tables.model(value, holder);
            assert_eq!(got, u64::from(want), "value {value:#x}, holder {holder:#x}");
            assert_eq!(model.regs[3], SAVED_RBX, "rbx restored");
            // The store after the predicate stores `r8` at `rcx`: the predicate keeps both (the
            // review RV-Y5: the probe writes them before it, so the list below cannot tell).
            assert_eq!(
                (model.regs[8], model.regs[1]),
                (value, holder),
                "the store's r8 and rcx kept"
            );
            let written: Vec<&str> = model
                .written
                .iter()
                .map(|&r| X64Model::NAMES[0][r])
                .collect();
            let allowed = ["rax", "rcx", "rbx", "rsp", "r8", "r9", "r10"];
            assert!(
                written.iter().all(|r| allowed.contains(r)),
                "registers written: {written:?}"
            );
            tried[usize::from(want)] += 1;
        }
    }
    assert!(
        tried[0] > 100 && tried[1] > 100,
        "stores tried, miss and store: {tried:?}"
    );
}

/// x86-64's `InAttempt` templates (ADR-036 D.3 as built; slice WS-J3b2), read in their listing on
/// every system: "every template" compiled in `InAttempt` compares the attempt's code epoch where
/// arm64's does — at each of its three inline caches' hits (two sends, a super send), after its
/// backward jump's poll and at its sealed binding's read —, tests the object of each of its four
/// owned stores against both ends of the window and calls the store helper for each from its
/// out-of-line half; compiled in `Plain` it does none of it. Each compare is read with the branch
/// after it (the review of slice WS-J3b2): `jne` after the epoch's, `jb` after the window's low
/// end and `jae` after its high end — unsigned, as a signed branch or `ja` would pass every other
/// test here and, with user addresses below 2^47, the running tests too; the golden listing is
/// written by the same code.
#[test]
fn the_x64_attempt_templates_compare_the_epoch_and_test_the_window() {
    use std::mem::offset_of;

    use crate::Ctx;
    let every = golden_methods()
        .into_iter()
        .find(|g| g.0 == "every template")
        .expect("the golden method");
    let info = MethodInfo {
        bytecodes: &every.1,
        num_temps: every.2,
        num_args: every.3,
        literals: every.4,
    };
    let helpers = Helpers {
        create_block: 0x7F12_3456_7000,
        send: 0x7F12_3456_8000,
        store: 0x7F12_3456_9000,
        floats: compile::FLOATS,
    };
    let count = |mode: CodeMode| {
        let text = compile_x64::listing(
            &[("m", info, false, mode)],
            0x7F00_1000_0040,
            0x7F00_1000_0100,
            helpers,
        );
        let body = text.split("## m\n").nth(1).expect("the method's section");
        let lines: Vec<&str> = body.lines().collect();
        // The mnemonic of the instruction after each line ending in `needle`: a listing line ends
        // in its mnemonic and its label (`… {disp32} jb L15`).
        let branches_after = |needle: &str| -> Vec<String> {
            (0..lines.len())
                .filter(|&i| lines[i].ends_with(needle))
                .map(|i| {
                    let next: Vec<&str> = lines
                        .get(i + 1)
                        .map_or(Vec::new(), |l| l.split_whitespace().collect());
                    next.len()
                        .checked_sub(2)
                        .map_or_else(String::new, |k| next[k].to_owned())
                })
                .collect()
        };
        let operand = |offset: usize| format!("qword ptr [rbx + {offset}]");
        (
            branches_after(&operand(offset_of!(Ctx, attempt_epoch))),
            branches_after(&format!("rax, {}", operand(offset_of!(Ctx, own_lo)))),
            branches_after(&format!("rax, {}", operand(offset_of!(Ctx, own_hi)))),
            body.lines()
                .filter(|l| l.ends_with("movabs r10, 0x7f1234569000"))
                .count(),
        )
    };
    let none: Vec<String> = Vec::new();
    assert_eq!(
        count(CodeMode::Plain),
        (none.clone(), none.clone(), none, 0),
        "Plain"
    );
    let (epoch, low, high, helper_calls) = count(CodeMode::InAttempt);
    assert_eq!(
        epoch, ["jne"; 5],
        "InAttempt: each epoch compare (three caches' hits, the backward jump, the sealed read) \
         then jne"
    );
    assert_eq!(low, ["jb"; 4], "InAttempt: each window's low end then jb");
    assert_eq!(
        high, ["jae"; 4],
        "InAttempt: each window's high end then jae"
    );
    assert_eq!(helper_calls, 4, "InAttempt: a store helper call per store");
}

/// The flush counts leave the mode's bit free (slice WS-J3b1; ADR-036 B.10 as amended): a raw
/// value of the process-wide counter gives its bits below [`crate::MODE_BIT`], none for 0, so the
/// counter wraps through the bit — the review's note 8: no loop skips half the range — and no
/// count ever reads as an `InAttempt` stamp of another.
#[test]
fn a_flush_count_never_carries_the_mode_bit() {
    use crate::{MODE_BIT, flush_count_of};
    assert_eq!(flush_count_of(0), None);
    assert_eq!(flush_count_of(5), Some(5));
    assert_eq!(
        flush_count_of(MODE_BIT),
        None,
        "the wrap through the bit skips 0"
    );
    assert_eq!(flush_count_of(MODE_BIT | 7), Some(7));
    assert_eq!(flush_count_of(u32::MAX), Some(MODE_BIT - 1));
    assert_eq!(CodeMode::Plain.bit(), 0);
    assert_eq!(CodeMode::InAttempt.bit(), MODE_BIT);
}

/// The tests that run compiled code: where the JIT compiles, macOS on arm64, Windows and Linux on
/// x86-64 (slices WS-J2a, WS-JL).
#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(any(windows, target_os = "linux"), target_arch = "x86_64")
))]
mod running {
    use mt_authority::{AuthorityContext, RegionId, SubdivisionId};
    use mt_bytecode::Instruction;
    use mt_core::Oop;
    use mt_heap::{Heap, HeapConfig};
    use mt_platform::CodeRegion;
    use mt_process::{Frame, FrameKind, Process};

    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use crate::{
        CodeMode, EXIT_RESULT, EXIT_STEP_CONTEXT, Jit, Lookup, MethodInfo, Region, Runtime, View,
    };

    /// A safe runtime as a careless one might be (the review of slice WS-J1a): its `create_block`
    /// keeps the frame and the operand count the shim checks, but may replace the value stack's
    /// storage by a clone (capacity = length), and may give no view after its first.
    struct Careless {
        heap: Heap,
        epoch: AtomicU64,
        clone_stack: bool,
        views: u32,
        views_given: u32,
    }

    impl Runtime for Careless {
        fn view(&mut self) -> Option<View<'_>> {
            if self.views_given == self.views {
                return None;
            }
            self.views_given += 1;
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, process: &mut Process, _literal: u32) -> bool {
            process.stack.push(Oop::small_integer(7).unwrap());
            if self.clone_stack {
                process.stack = process.stack.clone();
            }
            true
        }
    }

    /// A table entry of `hash` (no runtime half compares it).
    fn add(jit: &mut Jit, hash: u32) -> u32 {
        add_in(jit, hash, CodeMode::Plain)
    }

    /// A new table entry of `hash` in `mode`.
    fn add_in(jit: &mut Jit, hash: u32, mode: CodeMode) -> u32 {
        match jit.find_or_add(hash, mode, |_| false, |_| true) {
            Lookup::Found(idx) => idx,
            other => panic!("{other:?}"),
        }
    }

    /// The entry of `hash` in `mode`, found where the mode's index holds one of the hash (any
    /// entry of it accepted), else added.
    fn find_in(jit: &mut Jit, hash: u32, mode: CodeMode) -> u32 {
        match jit.find_or_add(hash, mode, |_| true, |_| true) {
            Lookup::Found(idx) => idx,
            other => panic!("{other:?}"),
        }
    }

    /// `bytecodes` compiled into entry `idx`.
    fn compile_into(jit: &mut Jit, idx: u32, bytecodes: &[u8]) {
        let info = MethodInfo {
            bytecodes,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        jit.compile(idx, &info).unwrap();
    }

    /// A method compiled once per mode it runs in (ADR-036 D.3; slice WS-J3b1): its entry of one
    /// mode is never the other's — a lookup that accepts any entry of the hash finds the mode's
    /// own —, each compiled for its mode, its entry points of that mode.
    #[test]
    fn a_method_has_an_entry_of_its_own_in_each_mode() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        let plain = find_in(&mut jit, 42, CodeMode::Plain);
        let attempt = find_in(&mut jit, 42, CodeMode::InAttempt);
        assert_ne!(plain, attempt, "one entry per mode");
        assert_eq!(find_in(&mut jit, 42, CodeMode::Plain), plain);
        assert_eq!(find_in(&mut jit, 42, CodeMode::InAttempt), attempt);
        let mut code = Vec::new();
        Instruction::PushNil.encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        compile_into(&mut jit, plain, &code);
        // Both architectures compile the mode (slices WS-J3b1, WS-J3b2).
        compile_into(&mut jit, attempt, &code);
        assert_eq!(jit.entry(plain, 0, false).unwrap().mode(), CodeMode::Plain);
        let stats = jit.take_stats();
        assert_eq!(stats.compiled, 2);
        assert_eq!(
            jit.entry(attempt, 0, false).unwrap().mode(),
            CodeMode::InAttempt
        );
        assert_eq!(stats.attempt_compiled, 1);
        // Another worker of the region mirrors each entry in its mode.
        let mut other = Jit::new(std::sync::Arc::clone(jit.region()));
        assert_eq!(find_in(&mut other, 42, CodeMode::Plain), plain);
        assert_eq!(find_in(&mut other, 42, CodeMode::InAttempt), attempt);
    }

    /// The review's finding 6 of slice WS-J3b1, the turn's half: a frame's code field stamped for
    /// one mode names no code of the other — an `InAttempt` turn looks a `Plain`-stamped frame up
    /// again, and the reverse —, nor any code after a flush.
    #[test]
    fn a_frame_stamped_in_one_mode_is_looked_up_again_in_the_other() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        jit.sync();
        assert_ne!(jit.stamp(CodeMode::Plain), jit.stamp(CodeMode::InAttempt));
        let mut frame = Frame::new(FrameKind::Method, Oop::NULL, 1, 0, Oop::NULL);
        assert_eq!(jit.current(&frame, CodeMode::Plain), None, "never stamped");
        assert_eq!(jit.current(&frame, CodeMode::InAttempt), None);
        frame.jit_index = 3;
        frame.jit_flush = jit.stamp(CodeMode::Plain);
        assert_eq!(jit.current(&frame, CodeMode::Plain), Some(3));
        assert_eq!(jit.current(&frame, CodeMode::InAttempt), None);
        frame.jit_flush = jit.stamp(CodeMode::InAttempt);
        assert_eq!(jit.current(&frame, CodeMode::InAttempt), Some(3));
        assert_eq!(jit.current(&frame, CodeMode::Plain), None);
        jit.flush();
        assert_eq!(jit.current(&frame, CodeMode::InAttempt), None, "flushed");
        assert_eq!(jit.stamp(CodeMode::Plain) & crate::MODE_BIT, 0);
    }

    /// `createBlock` then `pushes` pushes and `pushThisContext` (an exit), run on a frame of no
    /// method: the exit's cause and the value stack's length.
    fn careless_run(clone_stack: bool, views: u32, pushes: usize) -> (u32, usize) {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        let mut code = Vec::new();
        Instruction::CreateBlock {
            block: 0,
            copied: 0,
        }
        .encode(&mut code);
        for _ in 0..pushes {
            Instruction::PushNil.encode(&mut code);
        }
        Instruction::PushThisContext.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let idx = add(&mut jit, 1234);
        jit.compile(idx, &info).unwrap();
        let at = jit.entry(idx, 0, false).expect("an entry at pc 0");
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let mut rt = Careless {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            clone_stack,
            views,
            views_given: 0,
        };
        let (cause, _) = jit
            .run(&mut process, &mut rt, at, 1_000_000)
            .expect("entered");
        assert!(process.stack.len() <= process.stack.capacity());
        (cause, process.stack.len())
    }

    /// A frame whose method is a byte object (a safe caller may build any frame, a safe runtime
    /// set any `code`): `pushLiteral`'s check is `rt_slot`'s — a format that holds oops, the slot
    /// within the object and below the space's top —, so it exits to the interpreter instead of
    /// reading the object's neighbour (the review's second probe).
    #[test]
    fn a_literal_of_no_method_is_never_read() {
        use mt_core::{Branch, Format};
        let mut heap = Heap::new(HeapConfig::default());
        let class = heap
            .classes_mut()
            .define(mt_heap::ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = mt_heap::RootSet::new();
        let w = heap.worker();
        let bytes = heap
            .alloc(w, &mut roots, mt_heap::AllocRequest::bytes(class, 80))
            .unwrap();
        roots.push(bytes);
        let next = heap
            .alloc(w, &mut roots, mt_heap::AllocRequest::pointers(class, 100))
            .unwrap();
        roots.push(next);
        let sentinel = Oop::small_integer(0x5EED).unwrap();
        for k in 0..100 {
            heap.set_slot(next, k, sentinel);
        }
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        let mut code = Vec::new();
        // Slot 11 + 29 = 40, below the byte object's SIZE (80, in bytes).
        Instruction::PushLiteral(29).encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 100,
        };
        let idx = add(&mut jit, 99);
        jit.compile(idx, &info).unwrap();
        let at = jit.entry(idx, 0, false).unwrap();
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, bytes, 1, 0, receiver));
        let mut rt = Careless {
            heap,
            epoch: AtomicU64::new(0),
            clone_stack: false,
            views: 1,
            views_given: 0,
        };
        let (cause, _) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        assert_eq!(cause, crate::EXIT_STEP_MISS, "the interpreter executes it");
        assert_eq!(process.stack.len(), 1, "nothing pushed");
        assert_eq!(process.frames[0].pc, 0, "at the instruction");
    }

    /// The review's case: a runtime that replaces the value stack's storage inside `create_block`
    /// leaves compiled code its room (the shim reserves it again), and one that gives no view
    /// after the call ends the run at once.
    #[test]
    fn a_careless_runtime_cannot_make_compiled_code_write_past_the_stack() {
        assert_eq!(careless_run(false, 2, 64), (EXIT_STEP_CONTEXT, 1 + 1 + 64));
        assert_eq!(careless_run(true, 2, 64), (EXIT_STEP_CONTEXT, 1 + 1 + 64));
        assert_eq!(careless_run(true, 1, 64), (EXIT_RESULT, 1 + 1));
    }

    /// A backtrace taken in a helper that compiled code called, as a panic there prints one: it names the
    /// helper, where the build has names, and comes to an end. Windows knows the region's frames and goes on to the Rust code below
    /// (`unwinding`). Nobody has told Linux of them, where the walk ends at the helper's trampoline
    /// (ADR-036 C.6).
    #[test]
    fn a_backtrace_from_a_helper_comes_to_an_end() {
        struct Traced(Careless, String);
        impl Runtime for Traced {
            fn view(&mut self) -> Option<View<'_>> {
                self.0.view()
            }

            fn create_block(&mut self, process: &mut Process, literal: u32) -> bool {
                self.1 = std::backtrace::Backtrace::force_capture().to_string();
                self.0.create_block(process, literal)
            }
        }
        let mut jit = Jit::new(Region::new(1 << 20, false).expect("a code region"));
        let mut code = Vec::new();
        Instruction::CreateBlock {
            block: 0,
            copied: 0,
        }
        .encode(&mut code);
        Instruction::PushThisContext.encode(&mut code);
        let idx = add(&mut jit, 4321);
        compile_into(&mut jit, idx, &code);
        let at = jit.entry(idx, 0, false).expect("an entry at pc 0");
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let careless = Careless {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            clone_stack: false,
            views: 2,
            views_given: 0,
        };
        let mut rt = Traced(careless, String::new());
        let (cause, _) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        assert_eq!(cause, EXIT_STEP_CONTEXT, "compiled code went on after it");
        // Windows names a frame from the debug information, which a release build is without.
        if cfg!(debug_assertions) || !cfg!(windows) {
            assert!(rt.1.contains("create_block"), "{}", rt.1);
        }
        // The first frame of every thread there.
        if cfg!(windows) {
            assert!(rt.1.contains("RtlUserThreadStart"), "{}", rt.1);
        }
    }

    /// A safe runtime whose send leaves the frames otherwise than any send does (slice WS-J1b): it
    /// pushes `pushes` operands and, with `frame`, a method activation whose base lies far past
    /// the value stack, then answers that the send went.
    struct CarelessSender {
        heap: Heap,
        epoch: AtomicU64,
        pushes: usize,
        frame: bool,
    }

    impl Runtime for CarelessSender {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _process: &mut Process, _literal: u32) -> bool {
            false
        }

        fn send(
            &mut self,
            process: &mut Process,
            _kind: crate::SendKind,
            _arity: u32,
        ) -> crate::SendOutcome {
            for _ in 0..self.pushes {
                process.stack.push(Oop::small_integer(5).unwrap());
            }
            if self.frame {
                process.frames.push(Frame::new(
                    FrameKind::Method,
                    Oop::NULL,
                    1 << 30,
                    3,
                    Oop::NULL,
                ));
            }
            crate::SendOutcome::Went(None)
        }
    }

    /// `send` of literal 0 with no argument, then `pushThisContext` (an exit), on a frame of no
    /// method: the exit's cause, the value stack's length and the frames' count.
    fn careless_send(pushes: usize, frame: bool) -> (u32, usize, usize) {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        let mut code = Vec::new();
        Instruction::PushSelf.encode(&mut code);
        Instruction::Send {
            selector: 0,
            arity: 0,
        }
        .encode(&mut code);
        Instruction::PushThisContext.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let idx = add(&mut jit, 77);
        jit.compile(idx, &info).unwrap();
        let at = jit.entry(idx, 0, false).unwrap();
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let mut rt = CarelessSender {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            pushes,
            frame,
        };
        let (cause, _) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        assert!(process.stack.len() <= process.stack.capacity());
        (cause, process.stack.len(), process.frames.len())
    }

    /// The send helper's checks (slice WS-J1b): a send that leaves the caller's operands as the
    /// instruction does goes on in compiled code (here to the exit after it); one that leaves
    /// more, or pushes a frame whose code the worker does not hold (its base far past the stack),
    /// hands the frames to `run_jit` (`reenter`), compiled code entering nothing.
    #[test]
    fn a_careless_runtimes_send_cannot_make_compiled_code_run_on_its_frames() {
        // The receiver's slot left holding a word: the operands as the instruction leaves them.
        assert_eq!(careless_send(0, false), (EXIT_STEP_CONTEXT, 1 + 1, 1));
        // More operands than the send leaves.
        assert_eq!(careless_send(1, false).0, crate::EXIT_REENTER);
        assert_eq!(careless_send(5, false).0, crate::EXIT_REENTER);
        // A frame the worker holds no code for.
        assert_eq!(careless_send(0, true), (crate::EXIT_REENTER, 1 + 1, 2));
    }

    /// The flush's rewind (A.4; slice WS-J1b) waits while a worker executes compiled code: the
    /// table is emptied and the flush count advanced at once, but no compilation succeeds — the
    /// code's space is not taken back — until the worker's flag is clear.
    #[test]
    fn the_flush_takes_the_code_back_only_when_no_worker_executes_it() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let mut b = Jit::new(std::sync::Arc::clone(&region));
        let mut code = Vec::new();
        Instruction::PushNil.encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 0,
        };
        let idx = add(&mut a, 1);
        a.compile(idx, &info).unwrap();
        let used = region.used();
        let before = region.flush_count();
        // Worker `b` in compiled code (its entry's flag), `a` flushing.
        assert!(b.enter_code(before));
        a.flush();
        assert_ne!(region.flush_count(), before, "the count advanced");
        assert_eq!(region.entries(), 0, "the table emptied");
        assert_eq!(
            a.find_or_add(2, crate::CodeMode::Plain, |_| false, |_| true),
            Lookup::Full,
            "no entry, no compilation, while a worker may run the old code"
        );
        assert_eq!(region.used(), used, "nothing taken back");
        // `b` comes back from a helper: the count moved, so it leaves compiled code.
        assert!(
            !b.enter_code(before),
            "no return into code of the old count"
        );
        b.leave_code();
        let idx = add(&mut a, 2);
        a.compile(idx, &info).unwrap();
        assert!(
            region.used() < used + 16,
            "the space taken back: {}",
            region.used()
        );
        b.sync();
        assert_eq!(b.flush_count(), region.flush_count());
    }

    /// A method of `sends` sends of its literal 0 without arguments, each answer popped: a few
    /// hundred bytes of code a send, so that a small budget fills after a few methods.
    fn sending(sends: usize) -> Vec<u8> {
        let mut code = Vec::new();
        for _ in 0..sends {
            Instruction::PushNil.encode(&mut code);
            Instruction::Send {
                selector: 0,
                arity: 0,
            }
            .encode(&mut code);
            Instruction::Pop.encode(&mut code);
        }
        Instruction::PushNil.encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        code
    }

    /// Entries of the hashes 1, 2, … compiled from `info` until a compilation finds the region
    /// full: the `(hash, index)` pairs compiled, and the pair whose compilation found it full.
    fn fill(jit: &mut Jit, info: &MethodInfo<'_>) -> (Vec<(u32, u32)>, (u32, u32)) {
        fill_from(jit, info, 1)
    }

    /// [`fill`] with methods of the hashes from `first` up: after a flush, methods new to the
    /// region, not recompilations (the growth rule's misses, slice WS-K80).
    fn fill_from(
        jit: &mut Jit,
        info: &MethodInfo<'_>,
        first: u32,
    ) -> (Vec<(u32, u32)>, (u32, u32)) {
        let mut compiled = Vec::new();
        for hash in first.. {
            let idx = add(jit, hash);
            match jit.compile(idx, info) {
                Ok(()) => compiled.push((hash, idx)),
                Err(crate::CompileError::RegionFull) => return (compiled, (hash, idx)),
                Err(e) => panic!("{e:?}"),
            }
        }
        unreachable!("the region never filled")
    }

    /// The payback rule (ADR-036 A.4 as amended by slice WS-K80; the size audit's F9), forced by
    /// the smallest budget whatever the image: a full region compiles nothing more — no entry
    /// added, the entry that found it full refused before any work, a hash found absent noted —
    /// while its code runs on (another worker mirrors it), and asks for its flush only once the
    /// workers' steps reach sixteen a byte of its code; after the flush the region is no longer
    /// full, a frame stamped "no entry" under the old count is stale, and the methods refused
    /// meanwhile compile.
    #[test]
    fn a_full_region_waits_for_its_payback_then_compiles_what_it_refused() {
        use crate::{CompileError, MIN_BUDGET, Mirror, PAYBACK_STEPS_PER_BYTE, PREFIX, STEP_BATCH};
        let region = Region::new(MIN_BUDGET, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let (compiled, (late_hash, late)) = fill(&mut a, &info);
        assert!(
            compiled.len() > 2,
            "a few methods fill 16K: {}",
            compiled.len()
        );
        assert!(region.full(), "the region is full");
        let bytes = (region.used() - PREFIX) as u64;
        assert_eq!(
            region.payback(),
            Some(PAYBACK_STEPS_PER_BYTE * bytes),
            "sixteen steps a byte of its code since the region was made"
        );
        assert!(!region.flush_wanted(), "the code has not paid for itself");
        // Nothing more is compiled: no entry added, and a hash found absent answers again
        // without an entry (the worker's note).
        let entries = region.entries();
        let absent = late_hash + 1;
        for _ in 0..2 {
            assert_eq!(
                a.find_or_add(absent, CodeMode::Plain, |_| false, |_| true),
                Lookup::Full
            );
        }
        assert_eq!(region.entries(), entries, "no entry added while full");
        let spent = a.stats().compile_ns;
        assert_eq!(a.compile(late, &info), Err(CompileError::RegionFull));
        assert_eq!(a.stats().compile_ns, spent, "refused before any work");
        assert_eq!(a.mirror(late), Mirror::Refused);
        assert!(a.stats().deferred >= 3, "{:?}", a.stats());
        // The code runs on: another worker finds and mirrors a compiled method.
        let mut b = Jit::new(std::sync::Arc::clone(&region));
        let (hash, idx) = compiled[0];
        assert_eq!(find_in(&mut b, hash, CodeMode::Plain), idx);
        assert_eq!(b.mirror(idx), Mirror::Compiled);
        assert!(b.entry(idx, 0, false).is_some(), "its entry point answers");
        // The steps: one short of the payback asks for nothing, the next batch for the flush.
        let owed = region.payback().unwrap();
        a.count_steps(owed - 1);
        assert_eq!(
            region.steps(),
            owed - 1,
            "a batch added at once past 64K steps"
        );
        assert!(!region.flush_wanted(), "one step short");
        b.count_steps(STEP_BATCH);
        assert!(region.flush_wanted(), "paid for: the flush asked for");
        // A frame of a method refused meanwhile, stamped "no entry" (`mt-interp`'s `NO_ENTRY`).
        let mut frame = Frame::new(FrameKind::Method, Oop::NULL, 0, 0, Oop::NULL);
        frame.jit_index = u32::MAX;
        frame.jit_flush = a.stamp(CodeMode::Plain);
        assert_eq!(a.current(&frame, CodeMode::Plain), Some(u32::MAX));
        a.flush();
        assert!(!region.full() && !region.flush_wanted() && region.payback().is_none());
        assert_eq!(
            a.current(&frame, CodeMode::Plain),
            None,
            "the stamp went stale: the next turn looks the method up afresh"
        );
        // The methods refused while the region waited compile now: the one that found it full,
        // and the one the worker had noted absent.
        for hash in [late_hash, absent] {
            let idx = add(&mut a, hash);
            a.compile(idx, &info).expect("compiled after the flush");
            assert!(a.entry(idx, 0, false).is_some());
        }
        b.sync();
        assert_eq!(
            b.flush_count(),
            region.flush_count(),
            "b followed the flush"
        );
    }

    /// The decision `mt-interp` takes in the world stop the region asked for (slice WS-K80), with
    /// a census whose methods all live (`live`) or all died: what it chose.
    fn decide(region: &Region, live: bool) -> crate::Decision {
        assert!(region.take_decision_wanted(), "the decision asked for");
        region.decide(&region.census(|_| live))
    }

    /// The growth rule (slice WS-K80, D185), forced by the smallest size whatever the image: a
    /// full region below its limit whose refused methods are activated again — misses, a batch of
    /// them reaching the table — asks for its decision and, its code live, doubles instead of
    /// flushing; nothing moves (the flush count, the entries' code addresses, the workers' mirrors
    /// stay), the methods it refused compile, and it grows again up to its limit, where the
    /// payback rule alone is left. Its address space is the limit's from the start.
    #[test]
    fn a_full_region_below_its_limit_grows_without_moving_its_code() {
        use crate::{Decision, MIN_BUDGET, MISS_BATCH, Mirror, PAYBACK_STEPS_PER_BYTE, PREFIX};
        let region = Region::growing(MIN_BUDGET, 4 * MIN_BUDGET, false).expect("a code region");
        assert_eq!(
            (region.budget(), region.limit()),
            (MIN_BUDGET, 4 * MIN_BUDGET)
        );
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let mut b = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let (compiled, (late_hash, late)) = fill(&mut a, &info);
        assert!(region.full() && region.grows() == 0);
        assert_eq!(decide(&region, true), Decision::Wait, "live, no miss yet");
        let bytes = (region.used() - PREFIX) as u64;
        assert_eq!(
            region.payback(),
            Some(PAYBACK_STEPS_PER_BYTE * bytes),
            "below the limit the payback, or the window when longer"
        );
        let (hash0, idx0) = compiled[0];
        assert_eq!(find_in(&mut b, hash0, CodeMode::Plain), idx0);
        assert_eq!(b.mirror(idx0), Mirror::Compiled);
        let address = a.entry(idx0, 0, false).expect("an entry point").address;
        let flush = region.flush_count();
        // The refused method activated again and again: a miss each, the batch added at its end.
        // The compilation that found the region full was a first refusal, no miss.
        for k in 1..MISS_BATCH {
            assert_eq!(a.mirror(late), Mirror::Refused, "still full at miss {k}");
            assert!(region.full() && !region.decision_wanted());
        }
        assert_eq!(a.mirror(late), Mirror::Refused);
        assert!(
            region.full() && region.stop_wanted(),
            "the decision asked for"
        );
        assert_eq!(decide(&region, true), Decision::Grow);
        assert!(!region.full(), "grown: no longer full");
        assert_eq!((region.budget(), region.grows()), (2 * MIN_BUDGET, 1));
        assert_eq!(region.flush_count(), flush, "no flush");
        assert_eq!(region.flushes(), 0);
        assert!(!region.flush_wanted() && region.payback().is_none());
        // Nothing moved: a's and b's code where it was, their mirrors kept across the growth.
        a.sync();
        b.sync();
        assert_eq!(a.entry(idx0, 0, false).map(|e| e.address), Some(address));
        assert_eq!(b.entry(idx0, 0, false).map(|e| e.address), Some(address));
        assert_eq!(b.mirror(idx0), Mirror::Compiled);
        // The method refused while full compiles now, above the old size.
        a.compile(late, &info).expect("compiled after the growth");
        assert!(a.entry(late, 0, false).expect("an entry").address >= address);
        // Up to the limit: grown once more, then full at the limit with the payback alone.
        let mut hash = late_hash + 1;
        loop {
            let idx = add(&mut a, hash);
            hash += 1;
            if a.compile(idx, &info).is_ok() {
                continue;
            }
            assert_eq!(decide(&region, true), Decision::Wait, "the fill's decision");
            if region.budget() == region.limit() {
                break;
            }
            for _ in 0..MISS_BATCH {
                let _ = a.mirror(idx);
            }
            assert_eq!(decide(&region, true), Decision::Grow);
            assert!(!region.full(), "grown again");
            a.sync();
        }
        assert_eq!((region.budget(), region.grows()), (4 * MIN_BUDGET, 2));
        assert!(region.full());
        for _ in 0..4 * MISS_BATCH {
            assert_eq!(
                a.find_or_add(hash, CodeMode::Plain, |_| false, |_| true),
                Lookup::Full
            );
        }
        assert!(
            region.full() && !region.decision_wanted(),
            "at the limit no growth, no decision"
        );
        assert_eq!(region.grows(), 2);
        let owed = region.payback().expect("the payback rule alone");
        a.count_steps(owed);
        assert!(region.flush_wanted(), "paid for: the flush");
        assert_eq!(a.entry(idx0, 0, false).map(|e| e.address), Some(address));
    }

    /// The full region's decision (slice WS-K80; D185 as the integrator widened it), its three
    /// branches by the census `mt-interp` takes: code mostly dead at the fill is flushed at once,
    /// its payback far off; code live without misses waits for its payback; code live with misses
    /// past the growth rule's share grows; and code that died while the region waited — a doit
    /// series, then a hot working set whose refusals are misses — is flushed instead of grown.
    #[test]
    fn a_full_region_flushes_mostly_dead_code_and_grows_only_for_live_code() {
        use crate::{Decision, MIN_BUDGET, MISS_BATCH, Mirror};
        let region = Region::growing(MIN_BUDGET, 8 * MIN_BUDGET, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        // 1. Mostly dead at the fill: the flush now, whatever the payback.
        let (compiled, _) = fill(&mut a, &info);
        assert!(
            region.steps() < region.payback().unwrap(),
            "the payback far off"
        );
        assert!(region.stop_wanted() && !region.flush_wanted());
        let first = compiled[0].1;
        let one_live = region.census(|i| i == first);
        assert_eq!(one_live.live_entries, 1);
        assert!(region.take_decision_wanted());
        assert_eq!(region.decide(&one_live), Decision::Flush);
        assert!(region.flush_wanted(), "flushed in the same stop");
        assert_eq!(region.budget(), MIN_BUDGET, "not grown");
        a.flush();
        // 2. Live, no misses: the payback; live with misses past the share: growth.
        let (_, (_, late)) = fill_from(&mut a, &info, 1_000);
        assert_eq!(decide(&region, true), Decision::Wait);
        assert!(region.full() && !region.flush_wanted());
        for _ in 0..MISS_BATCH {
            assert_eq!(a.mirror(late), Mirror::Refused);
        }
        assert_eq!(decide(&region, true), Decision::Grow);
        assert_eq!(region.budget(), 2 * MIN_BUDGET);
        a.sync();
        // 3. The residual case: the region fills with code that dies (a doit series), its fill's
        // census found it live (not collected yet); a hot working set's refusals then reach the
        // growth rule's share, and the census now finds it dead: the flush, not a growth.
        let (_, (_, late)) = fill_from(&mut a, &info, 2_000);
        assert_eq!(decide(&region, true), Decision::Wait, "live at the fill");
        for _ in 0..MISS_BATCH {
            assert_eq!(a.mirror(late), Mirror::Refused);
        }
        assert_eq!(decide(&region, false), Decision::Flush, "dead since");
        assert!(region.flush_wanted());
        assert_eq!(region.budget(), 2 * MIN_BUDGET, "not grown");
        assert_eq!(region.grows(), 1);
    }

    /// The recompilations a dead-code flush causes are no misses (slice WS-K80; the review of
    /// b3decb83, finding 1): the live part it dropped — a hot set of a quarter of the methods —
    /// compiles again because the region dropped it, and the next fill, the code live, waits
    /// instead of growing; after a payback flush the same recompilations are misses (the working
    /// set did not fit), and the next fill grows. Repeated, the first would have ratcheted the
    /// region up to its limit.
    #[test]
    fn the_live_code_a_dead_code_flush_drops_recompiles_without_growing_the_region() {
        use crate::{Decision, MIN_BUDGET};
        let region = Region::growing(MIN_BUDGET, 8 * MIN_BUDGET, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let (compiled, _) = fill(&mut a, &info);
        let hot: Vec<(u32, u32)> = compiled[..(compiled.len() / 4).max(1)].to_vec();
        assert!(
            compiled.len() >= 3 && hot.len() * 8 >= compiled.len(),
            "a hot set's recompilations would reach the growth rule's share: {}",
            compiled.len()
        );
        let refill = |a: &mut Jit, first: u32| {
            for &(hash, _) in &hot {
                let idx = add(a, hash);
                a.compile(idx, &info).expect("the hot set recompiled");
            }
            fill_from(a, &info, first)
        };
        // The dead-code flush: three quarters of the code dead.
        let hot_idx: Vec<u32> = hot.iter().map(|&(_, idx)| idx).collect();
        assert!(region.take_decision_wanted());
        assert_eq!(
            region.decide(&region.census(|i| hot_idx.contains(&i))),
            Decision::Flush
        );
        a.flush();
        let _ = refill(&mut a, 1_000);
        assert_eq!(
            decide(&region, true),
            Decision::Wait,
            "the working set fits"
        );
        assert_eq!((region.budget(), region.grows()), (MIN_BUDGET, 0));
        // A payback flush (the census's code live): the hot set's recompilations are misses.
        a.flush();
        let _ = refill(&mut a, 2_000);
        assert_eq!(
            decide(&region, true),
            Decision::Grow,
            "the working set did not fit"
        );
        assert_eq!(region.grows(), 1);
    }

    /// The decision's repetition (slice WS-K80): a full region that decided to wait, with no misses
    /// at all — a doit series, each compiled once —, takes its decision again after
    /// [`MIN_RECHECK_STEPS`](crate::MIN_RECHECK_STEPS), long before its payback (4 MiB of code
    /// owe 64 million steps), and code the collector found dead meanwhile is flushed then.
    #[test]
    fn a_waiting_region_decides_again_before_its_payback() {
        use crate::{Decision, MIN_RECHECK_STEPS, STEP_BATCH};
        let region = Region::new(4 << 20, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let _ = fill(&mut a, &info);
        assert_eq!(decide(&region, true), Decision::Wait, "live at the fill");
        a.count_steps(MIN_RECHECK_STEPS - STEP_BATCH);
        assert!(!region.stop_wanted(), "not yet");
        a.count_steps(2 * STEP_BATCH);
        assert!(region.decision_wanted(), "the decision again");
        assert!(!region.flush_wanted() && region.steps() < region.payback().unwrap());
        assert_eq!(decide(&region, true), Decision::Wait, "still live");
        a.count_steps(MIN_RECHECK_STEPS + STEP_BATCH);
        assert!(!region.flush_wanted(), "the payback not reached");
        assert_eq!(decide(&region, false), Decision::Flush, "found dead since");
    }

    /// A limit above 1 GiB (slice WS-K80; `--jit-code-limit` raises the default 1G): the region
    /// reserves it at once, starts at its first size, and grows past 1 GiB — the growth itself
    /// forced here, since filling a GiB of code is too slow for a test —, its code where it was.
    /// On Windows, where every page committed is charged to the commit limit beside the other
    /// test threads, the region starts at the smallest size and grows once (the review of
    /// b3decb83, Windows note): the reservation of 2 GiB is what is tested there.
    #[test]
    fn a_region_reserves_a_limit_above_one_gib_and_grows_past_it() {
        let gib = 1usize << 30;
        let first = if cfg!(windows) {
            crate::MIN_BUDGET
        } else {
            gib
        };
        let region = Region::growing(first, 2 * gib, false).expect("2 GiB reserved");
        assert_eq!((region.budget(), region.limit()), (first, 2 * gib));
        let mut jit = Jit::new(std::sync::Arc::clone(&region));
        let idx = add(&mut jit, 1);
        let code = sending(1);
        compile_into(&mut jit, idx, &code);
        let address = jit.entry(idx, 0, false).unwrap().address;
        assert!(region.grow_for_test(), "grown");
        assert_eq!(region.budget(), 2 * first);
        jit.sync();
        assert_eq!(jit.entry(idx, 0, false).map(|e| e.address), Some(address));
        assert!(
            region.write_for_test(first + (1 << 10)),
            "a page past the first size written"
        );
        if !cfg!(windows) {
            assert!(!region.grow_for_test(), "no growth past the limit");
        }
    }

    /// Under the exit stress (`MANYTALK_JIT_STRESS=exit`) a full region asks for its flush at
    /// once, as before slice WS-K80: the stress is the flush's test, and `scripts/check.sh`'s
    /// stress lane counts its flushes under a 1M budget.
    #[test]
    fn under_the_exit_stress_a_full_region_flushes_at_once() {
        let region = Region::new(crate::MIN_BUDGET, true).expect("a code region");
        let mut jit = Jit::new(std::sync::Arc::clone(&region));
        let code = sending(4);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let _ = fill(&mut jit, &info);
        assert!(region.full());
        assert_eq!(region.payback(), Some(0), "nothing owed");
        assert!(region.flush_wanted(), "the flush asked for at once");
        // Nor does a stressed region grow (slice WS-K80): its limit is its size.
        let growing = Region::growing(crate::MIN_BUDGET, 4 * crate::MIN_BUDGET, true).unwrap();
        assert_eq!(growing.limit(), crate::MIN_BUDGET);
    }

    /// Slice WS-LY2 (A.4's amendment): all code dropped because it is wrong, as a flush drops it,
    /// but a method compiled again after it is no miss, as it is after a flush for room.
    #[test]
    fn code_dropped_as_wrong_is_no_working_set_that_did_not_fit() {
        let mut code = Vec::new();
        Instruction::PushNil.encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 0,
        };
        for (wrong, misses) in [(false, 1), (true, 0)] {
            let region = Region::new(1 << 20, false).expect("a code region");
            let mut jit = Jit::new(std::sync::Arc::clone(&region));
            let idx = add(&mut jit, 1);
            jit.compile(idx, &info).unwrap();
            let before = region.flush_count();
            if wrong {
                region.drop_code();
            } else {
                region.flush();
            }
            assert_ne!(region.flush_count(), before, "the count advanced");
            assert_eq!(region.entries(), 0, "the table emptied");
            jit.sync();
            let idx = add(&mut jit, 1);
            jit.compile(idx, &info).unwrap();
            assert_eq!(crate::lock(&region.table).misses, misses, "wrong: {wrong}");
        }
    }

    /// A send that ends the run (the review of 038eee19, its test ported): the runtime keeps the
    /// step, and another worker's flush happens while this one waits inside the helper.
    struct EndingSender {
        heap: Heap,
        epoch: AtomicU64,
        flush_during: Option<std::sync::Arc<Region>>,
    }

    impl Runtime for EndingSender {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn send(&mut self, _: &mut Process, _: crate::SendKind, _: u32) -> crate::SendOutcome {
            if let Some(region) = &self.flush_during {
                region.flush();
            }
            crate::SendOutcome::Ended
        }
    }

    /// `pushSelf`, `send` of literal 0, `returnMethod`, entered on a frame of no method with
    /// `rt`: the exit's cause.
    fn send_then_return(region: &std::sync::Arc<Region>, rt: &mut dyn Runtime) -> u32 {
        let mut jit = Jit::new(std::sync::Arc::clone(region));
        let mut code = Vec::new();
        Instruction::PushSelf.encode(&mut code);
        Instruction::Send {
            selector: 0,
            arity: 0,
        }
        .encode(&mut code);
        Instruction::ReturnMethod.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let idx = add(&mut jit, 77);
        jit.compile(idx, &info).unwrap();
        let at = jit.entry(idx, 0, false).unwrap();
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        jit.run(&mut process, rt, at, 1_000_000).unwrap().0
    }

    /// The review's must-fix: a send that ends the run answers `result` whether or not the region
    /// was flushed while the helper ran (it answered `flushed`, which `run_jit` continued past,
    /// losing the step: `atomic:`'s mode switch, a park, an error).
    #[test]
    fn a_send_that_ends_the_run_during_a_flush_still_answers_result() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut rt = EndingSender {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            flush_during: None,
        };
        assert_eq!(send_then_return(&region, &mut rt), EXIT_RESULT);
        rt.flush_during = Some(std::sync::Arc::clone(&region));
        assert_eq!(
            send_then_return(&region, &mut rt),
            EXIT_RESULT,
            "a flush meanwhile"
        );
    }

    /// A safe runtime that swaps the JIT it is lent (the review of 038eee19, its test ported).
    struct Swapper {
        heap: Heap,
        epoch: AtomicU64,
        stale: Jit,
        stale_idx: u32,
    }

    impl Runtime for Swapper {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        /// A send that activates a method of no temporaries, as `activate_method` pushes it.
        fn send(
            &mut self,
            process: &mut Process,
            _: crate::SendKind,
            _: u32,
        ) -> crate::SendOutcome {
            let base = process.stack.len();
            let receiver = process.stack[base - 1];
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, base, 0, receiver));
            crate::SendOutcome::Went(None)
        }

        /// Safe code: the lent JIT swapped with one that never followed the flush.
        fn top_entry(&mut self, jit: &mut Jit, _: &mut Process) -> Option<crate::EntryPoint> {
            std::mem::swap(jit, &mut self.stale);
            jit.entry(self.stale_idx, 0, false)
        }
    }

    /// The review's should-fix: a runtime that swaps in a JIT of the same region that never
    /// followed a flush cannot make compiled code jump into the code the flush took back — the
    /// helper leaves compiled code (`flushed`) when the JIT it was lent is no longer of the
    /// context's flush count; the callee's frame stays at `pc` 0, nothing run in it.
    #[test]
    fn a_swapped_jit_cannot_make_compiled_code_run_code_the_flush_took_back() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut a = Jit::new(std::sync::Arc::clone(&region));
        let mut stale = Jit::new(std::sync::Arc::clone(&region));
        let compile = |jit: &mut Jit, hash: u32, code: &[u8]| -> u32 {
            let idx = add(jit, hash);
            let info = MethodInfo {
                bytecodes: code,
                num_temps: 0,
                num_args: 0,
                literals: 1,
            };
            jit.compile(idx, &info).unwrap();
            idx
        };
        // Before the flush `stale` compiles a filler, then P: two pushes and an exit.
        let mut filler = Vec::new();
        for _ in 0..400 {
            Instruction::PushNil.encode(&mut filler);
        }
        Instruction::ReturnMethod.encode(&mut filler);
        compile(&mut stale, 1, &filler);
        let mut p = Vec::new();
        Instruction::PushNil.encode(&mut p);
        Instruction::PushNil.encode(&mut p);
        Instruction::PushThisContext.encode(&mut p);
        let p_idx = compile(&mut stale, 2, &p);
        a.flush();
        // After it `a` compiles C (a send, then an exit) into the space taken back.
        let mut c = Vec::new();
        Instruction::PushSelf.encode(&mut c);
        Instruction::Send {
            selector: 0,
            arity: 0,
        }
        .encode(&mut c);
        Instruction::PushThisContext.encode(&mut c);
        let c_idx = compile(&mut a, 3, &c);
        let at = a.entry(c_idx, 0, false).unwrap();
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let mut rt = Swapper {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            stale,
            stale_idx: p_idx,
        };
        let (cause, _) = a.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        let top = process.frames.last().unwrap();
        assert_eq!(
            (cause, process.frames.len(), top.pc, process.stack.len()),
            (crate::EXIT_FLUSHED, 2, 0, 2),
            "compiled code ran P's code from before the flush"
        );
    }

    /// B.6 per thread (the review of 038eee19): a JIT moved to another thread owes that thread an
    /// `isb` before its next entry, whatever it synchronised on the thread it came from.
    #[test]
    fn a_jit_moved_to_another_thread_synchronises_it_afresh() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        jit.on_this_thread();
        jit.isb = false;
        jit.on_this_thread();
        assert!(!jit.isb, "the same thread owes nothing");
        let jit = std::thread::spawn(move || {
            jit.on_this_thread();
            jit
        })
        .join()
        .unwrap();
        assert!(jit.isb, "another thread owes an isb");
    }

    /// A runtime that runs the JIT it is lent on another thread inside a helper (the re-review of
    /// def8e510): its send activates a method of no temporaries, its `top_entry` claims the JIT
    /// for a thread of its own and answers no entry.
    struct ThreadHopper {
        heap: Heap,
        epoch: AtomicU64,
    }

    impl Runtime for ThreadHopper {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn send(
            &mut self,
            process: &mut Process,
            _: crate::SendKind,
            _: u32,
        ) -> crate::SendOutcome {
            let base = process.stack.len();
            let receiver = process.stack[base - 1];
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, base, 0, receiver));
            crate::SendOutcome::Went(None)
        }

        fn top_entry(&mut self, jit: &mut Jit, _: &mut Process) -> Option<crate::EntryPoint> {
            std::thread::scope(|s| {
                s.spawn(|| {
                    jit.on_this_thread();
                    jit.isb = false;
                });
            });
            None
        }
    }

    /// B.6 per thread in the helpers (the re-review of def8e510): a helper returning into
    /// compiled code claims the JIT for its thread again, owing it an `isb`, whatever another
    /// thread did with the JIT meanwhile.
    #[test]
    fn a_helper_returning_into_code_synchronises_its_own_thread() {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut rt = ThreadHopper {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
        };
        let mut jit = Jit::new(std::sync::Arc::clone(&region));
        let mut code = Vec::new();
        Instruction::PushSelf.encode(&mut code);
        Instruction::Send {
            selector: 0,
            arity: 0,
        }
        .encode(&mut code);
        Instruction::PushThisContext.encode(&mut code);
        let info = MethodInfo {
            bytecodes: &code,
            num_temps: 0,
            num_args: 0,
            literals: 1,
        };
        let idx = add(&mut jit, 5);
        jit.compile(idx, &info).unwrap();
        let at = jit.entry(idx, 0, false).unwrap();
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let (cause, _) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        assert_eq!(
            cause,
            crate::EXIT_REENTER,
            "no entry: the callee left to run_jit"
        );
        assert_eq!(
            jit.thread,
            crate::thread_token(),
            "the helper claimed the JIT for this thread again"
        );
    }

    /// A runtime whose send activates a method of no temporaries and whose `top_entry` answers
    /// entry `callee`'s code at `pc` 0, as `jit_entry` answers a callee's.
    struct Linker {
        heap: Heap,
        epoch: AtomicU64,
        callee: u32,
    }

    impl Runtime for Linker {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn send(
            &mut self,
            process: &mut Process,
            _: crate::SendKind,
            _: u32,
        ) -> crate::SendOutcome {
            let base = process.stack.len();
            let receiver = process.stack[base - 1];
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, base, 0, receiver));
            crate::SendOutcome::Went(None)
        }

        fn top_entry(&mut self, jit: &mut Jit, _: &mut Process) -> Option<crate::EntryPoint> {
            jit.entry(self.callee, 0, false)
        }
    }

    /// A caller C (`pushSelf`, `send`, `pushThisContext`) and a callee P (`pushNil`,
    /// `returnMethod`) compiled in `mode`, C's frame stamped for `stamped`, run from C's entry for
    /// a process inside an attempt exactly when `mode` is `InAttempt`: the exit's cause and the
    /// frames left.
    fn return_into(mode: CodeMode, stamped: CodeMode) -> (u32, usize) {
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(region);
        let mut c = Vec::new();
        Instruction::PushSelf.encode(&mut c);
        Instruction::Send {
            selector: 0,
            arity: 0,
        }
        .encode(&mut c);
        Instruction::PushThisContext.encode(&mut c);
        let mut p = Vec::new();
        Instruction::PushNil.encode(&mut p);
        Instruction::ReturnMethod.encode(&mut p);
        let c_idx = add_in(&mut jit, 1, mode);
        let p_idx = add_in(&mut jit, 2, mode);
        compile_into(&mut jit, c_idx, &c);
        compile_into(&mut jit, p_idx, &p);
        let at = jit.entry(c_idx, 0, false).unwrap();
        assert_eq!(at.mode(), mode);
        let receiver = Oop::small_integer(1).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        if mode == CodeMode::InAttempt {
            process.txn = Some(mt_core::AttemptId(1));
        }
        process.stack.push(receiver);
        let mut caller = Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver);
        caller.jit_index = c_idx;
        caller.jit_flush = jit.stamp(stamped);
        process.frames.push(caller);
        let mut rt = Linker {
            heap: Heap::new(HeapConfig::default()),
            epoch: AtomicU64::new(0),
            callee: p_idx,
        };
        let (cause, _) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        (cause, process.frames.len())
    }

    /// The review's finding 6 of slice WS-J3b1, the linked return's half: compiled code returns
    /// into its caller's code only where the caller's frame carries the running code's stamp, its
    /// mode's bit included — a return of `InAttempt` code into a `Plain`-stamped caller exits to
    /// the interpreter's return, and the reverse —, so no linked return joins code of two modes.
    #[test]
    fn a_compiled_return_into_a_caller_of_the_other_mode_exits() {
        use CodeMode::{InAttempt, Plain};
        let linked = (EXIT_STEP_CONTEXT, 1);
        let exited = (crate::EXIT_STEP_RETURN, 2);
        assert_eq!(return_into(Plain, Plain), linked, "linked: Plain");
        assert_eq!(
            return_into(Plain, InAttempt),
            exited,
            "a caller stamped InAttempt"
        );
        assert_eq!(
            return_into(InAttempt, InAttempt),
            linked,
            "linked: InAttempt"
        );
        assert_eq!(
            return_into(InAttempt, Plain),
            exited,
            "a caller stamped Plain"
        );
    }

    /// What [`Owner`]'s `owned_store` does (slice WS-J3b1).
    #[derive(Clone, Copy, PartialEq)]
    enum OnStore {
        Store,
        Refuse,
        /// Stores, a flush of the region meanwhile (the review's finding 2).
        StoreAndFlush,
    }

    /// A runtime of `InAttempt` code (slice WS-J3b1): its attempt's view — the code epoch and a
    /// window — as the test sets them, its `owned_store` as `on_store` says, counted.
    struct Owner {
        heap: Heap,
        epoch: AtomicU64,
        view: crate::AttemptView,
        on_store: OnStore,
        region: std::sync::Arc<Region>,
        stores: u32,
    }

    impl Runtime for Owner {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &[],
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn attempt_view(&mut self, _: &Process) -> crate::AttemptView {
            self.view
        }

        fn owned_store(&mut self, _: &mut Process, object: Oop, slot: usize, value: Oop) -> bool {
            self.stores += 1;
            if self.on_store == OnStore::Refuse {
                return false;
            }
            if self.on_store == OnStore::StoreAndFlush {
                self.region.flush();
            }
            self.heap.set_slot(object, slot, value);
            true
        }
    }

    /// The exit of a store of `InAttempt` code (slice WS-J3b1; ADR-019 C.2, C.3): `pushNil`,
    /// `popStoreReceiverVariable 0`, `pushThisContext` (an exit) on a receiver of two slots whose
    /// tag the process may write, with the window `[lo, hi)` given as offsets around the
    /// receiver's address (`None`: no window) and `on_store` the runtime's answer.
    struct StoreRun {
        cause: u32,
        consumed: i64,
        pc: u32,
        depth: usize,
        slot: Oop,
        stores: u32,
        helper_stores: u64,
        /// The `pc`s of the store and of `pushThisContext`.
        store_pc: u32,
        next_pc: u32,
    }

    fn store_in_attempt(window: Option<(i64, i64)>, on_store: OnStore) -> StoreRun {
        use mt_core::{Branch, Format, Tag};
        let mut heap = Heap::new(HeapConfig::default());
        let class = heap
            .classes_mut()
            .define(mt_heap::ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 2,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = mt_heap::RootSet::new();
        let w = heap.worker();
        let receiver = heap
            .alloc(w, &mut roots, mt_heap::AllocRequest::pointers(class, 2))
            .unwrap();
        roots.push(receiver);
        let sentinel = Oop::small_integer(0x5EED).unwrap();
        heap.set_slot(receiver, 0, sentinel);
        // An ordinary tag the process may write (not `RUNTIME`, `VALUE` or the image's shared one).
        let tag = Tag(0x40);
        heap.set_tag(receiver, tag);
        let region = Region::new(1 << 20, false).expect("a code region");
        let mut jit = Jit::new(std::sync::Arc::clone(&region));
        let mut code = Vec::new();
        Instruction::PushNil.encode(&mut code);
        let store_pc = code.len() as u32;
        Instruction::PopStoreReceiverVariable(0).encode(&mut code);
        let next_pc = code.len() as u32;
        Instruction::PushThisContext.encode(&mut code);
        let idx = add_in(&mut jit, 5, CodeMode::InAttempt);
        compile_into(&mut jit, idx, &code);
        let at = jit.entry(idx, 0, false).unwrap();
        let mut process = Process::new(
            1,
            receiver,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.authority.cache_wr[tag.0 as usize % mt_authority::CACHE_WAYS] = tag.0;
        process.txn = Some(mt_core::AttemptId(1));
        process.stack.push(receiver);
        process
            .frames
            .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
        let address = receiver.raw() as i64;
        let owned = window.map_or((0, 0), |(lo, hi)| {
            ((address + lo) as u64, (address + hi) as u64)
        });
        let mut rt = Owner {
            heap,
            epoch: AtomicU64::new(0),
            view: crate::AttemptView {
                code_epoch: 0,
                owned,
            },
            on_store,
            region,
            stores: 0,
        };
        let (cause, consumed) = jit.run(&mut process, &mut rt, at, 1_000_000).unwrap();
        StoreRun {
            cause,
            consumed,
            pc: process.frames[0].pc,
            depth: process.stack.len(),
            slot: rt.heap.slot(receiver, 0),
            stores: rt.stores,
            helper_stores: jit.stats().helper_stores,
            store_pc,
            next_pc,
        }
    }

    /// The window of `InAttempt` code (ADR-036 D.3 as built; slice WS-J3b1): a store into an object
    /// inside it is made inline, without the runtime; one outside it — no window, or a window
    /// that ends at the object or starts past it — goes to the runtime's `owned_store` (the
    /// undo log's question), which stores, the code going on after the instruction with the same
    /// charge as inline.
    #[test]
    fn a_store_outside_the_window_goes_to_the_runtime() {
        let stored = Oop::small_integer(0).unwrap();
        let inline = store_in_attempt(Some((0, 8)), OnStore::Store);
        assert_eq!(
            (inline.cause, inline.stores, inline.helper_stores),
            (EXIT_STEP_CONTEXT, 0, 0),
            "inside the window: inline"
        );
        assert_eq!(inline.slot, stored);
        for window in [None, Some((-64, 0)), Some((8, 64))] {
            let run = store_in_attempt(window, OnStore::Store);
            assert_eq!(
                (run.cause, run.stores, run.helper_stores),
                (EXIT_STEP_CONTEXT, 1, 1),
                "{window:?}: the runtime's store"
            );
            assert_eq!(run.slot, stored, "{window:?}");
            assert_eq!(
                (run.pc, run.depth, run.consumed),
                (inline.pc, inline.depth, inline.consumed),
                "{window:?}: as inline"
            );
        }
        assert_eq!(inline.pc, inline.next_pc);
        assert_eq!((inline.depth, inline.consumed), (1, 2));
    }

    /// The store helper's refusal and a flush inside it (slice WS-J3b1; the review's finding 2,
    /// `createBlock`'s discipline): refused, nothing is stored, the operand stays, the frame's
    /// `pc` is the store's and only the instructions before it are charged — the interpreter
    /// executes it from its start; stored with a flush meanwhile, compiled code is left at once
    /// (`flushed`), the frame after the store as the interpreter would leave it: the value
    /// popped, the `pc` the next instruction's, the store charged.
    #[test]
    fn a_refused_or_flushed_store_leaves_the_frame_as_the_interpreter_would() {
        let refused = store_in_attempt(None, OnStore::Refuse);
        assert_eq!((refused.cause, refused.stores), (crate::EXIT_STEP_MISS, 1));
        assert_eq!(
            refused.slot,
            Oop::small_integer(0x5EED).unwrap(),
            "unchanged"
        );
        assert_eq!(
            (refused.pc, refused.depth, refused.consumed),
            (refused.store_pc, 2, 1),
            "at the store, its operand kept, its charge given back"
        );
        let flushed = store_in_attempt(None, OnStore::StoreAndFlush);
        assert_eq!((flushed.cause, flushed.stores), (crate::EXIT_FLUSHED, 1));
        assert_eq!(flushed.slot, Oop::small_integer(0).unwrap(), "stored once");
        assert_eq!(
            (flushed.pc, flushed.depth, flushed.consumed),
            (flushed.next_pc, 1, 2),
            "after the store, popped, charged"
        );
    }

    /// The code epoch at a backward jump of `InAttempt` code (ADR-019 B.10; slice WS-J3b1, the
    /// review's finding 4): `pushNil`, `pop`, `jumpBackward` to the start, run with the attempt's
    /// epoch equal to the session's or not — equal, the loop runs until the budget ends it; not,
    /// the jump exits after its poll to the interpreter, which retries the attempt, at the jump's
    /// `pc`, the jump's charge given back.
    #[test]
    fn a_backward_jump_exits_when_the_code_epoch_changed() {
        let run = |attempt_epoch: u64| {
            let region = Region::new(1 << 20, false).expect("a code region");
            let mut jit = Jit::new(std::sync::Arc::clone(&region));
            let mut code = Vec::new();
            Instruction::PushNil.encode(&mut code);
            Instruction::Pop.encode(&mut code);
            let jump_pc = code.len() as u32;
            super::jump_back(&mut code, 0);
            let idx = add_in(&mut jit, 6, CodeMode::InAttempt);
            compile_into(&mut jit, idx, &code);
            let at = jit.entry(idx, 0, false).unwrap();
            let receiver = Oop::small_integer(1).unwrap();
            let mut process = Process::new(
                1,
                receiver,
                AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
            );
            process.txn = Some(mt_core::AttemptId(1));
            process.stack.push(receiver);
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
            let mut rt = Owner {
                heap: Heap::new(HeapConfig::default()),
                epoch: AtomicU64::new(7),
                view: crate::AttemptView {
                    code_epoch: attempt_epoch,
                    owned: (0, 0),
                },
                on_store: OnStore::Refuse,
                region,
                stores: 0,
            };
            let (cause, consumed) = jit.run(&mut process, &mut rt, at, 300).unwrap();
            (cause, consumed, process.frames[0].pc, jump_pc)
        };
        let (cause, consumed, _, _) = run(7);
        assert_eq!(cause, crate::EXIT_BUDGET, "the same epoch: the loop runs");
        assert!(consumed >= 300, "{consumed}");
        let (cause, consumed, pc, jump_pc) = run(8);
        assert_eq!(
            (cause, consumed, pc),
            (crate::EXIT_STEP_MISS, 2, jump_pc),
            "a changed epoch: at the jump, the two instructions before it charged"
        );
    }

    /// The code epoch at a sealed binding's read in `InAttempt` code (ADR-019 B.10; slice
    /// WS-J3b1): `pushGlobal` of a binding tagged `VALUE` (`IMMUTABLE`), then `pushThisContext`
    /// (an exit) — with the attempt's epoch the session's, the value is pushed inline; with
    /// another, the instruction goes to the interpreter, which retries the attempt, nothing
    /// pushed or charged.
    #[test]
    fn a_sealed_binding_read_compares_the_attempts_code_epoch() {
        use mt_bytecode::layout::method;
        use mt_core::layout::global_binding;
        use mt_core::{Branch, Format, Tag};
        let run = |attempt_epoch: u64| {
            let mut heap = Heap::new(HeapConfig::default());
            let class = heap
                .classes_mut()
                .define(mt_heap::ClassRecord {
                    name_symbol: Oop::NULL,
                    class_object: Oop::NULL,
                    format: Format::Pointers,
                    branch: Branch::Identity,
                    instance_size: 0,
                    superclass: None,
                    descriptor: None,
                })
                .unwrap();
            let mut roots = mt_heap::RootSet::new();
            let w = heap.worker();
            let binding = heap
                .alloc(w, &mut roots, mt_heap::AllocRequest::pointers(class, 2))
                .unwrap();
            roots.push(binding);
            heap.set_slot(
                binding,
                global_binding::VALUE,
                Oop::small_integer(42).unwrap(),
            );
            heap.set_tag(binding, Tag::VALUE);
            let literals = method::LITERALS_START + 1;
            let code_object = heap
                .alloc(
                    w,
                    &mut roots,
                    mt_heap::AllocRequest::pointers(class, literals),
                )
                .unwrap();
            roots.push(code_object);
            heap.set_slot(code_object, method::LITERALS_START, binding);
            let region = Region::new(1 << 20, false).expect("a code region");
            let mut jit = Jit::new(std::sync::Arc::clone(&region));
            let mut code = Vec::new();
            Instruction::PushGlobal(0).encode(&mut code);
            Instruction::PushThisContext.encode(&mut code);
            let idx = add_in(&mut jit, 9, CodeMode::InAttempt);
            compile_into(&mut jit, idx, &code);
            let at = jit.entry(idx, 0, false).unwrap();
            let receiver = Oop::small_integer(1).unwrap();
            let mut process = Process::new(
                1,
                receiver,
                AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
            );
            process.txn = Some(mt_core::AttemptId(1));
            process.stack.push(receiver);
            process
                .frames
                .push(Frame::new(FrameKind::Method, code_object, 1, 0, receiver));
            let mut rt = Owner {
                heap,
                epoch: AtomicU64::new(5),
                view: crate::AttemptView {
                    code_epoch: attempt_epoch,
                    owned: (0, 0),
                },
                on_store: OnStore::Refuse,
                region,
                stores: 0,
            };
            let (cause, consumed) = jit.run(&mut process, &mut rt, at, 1_000).unwrap();
            let top = *process.stack.last().unwrap();
            (cause, consumed, process.frames[0].pc, top)
        };
        let forty_two = Oop::small_integer(42).unwrap();
        let (cause, consumed, _, top) = run(5);
        assert_eq!(
            (cause, consumed, top),
            (EXIT_STEP_CONTEXT, 1, forty_two),
            "the same epoch: read inline"
        );
        let (cause, consumed, pc, top) = run(6);
        assert_eq!(
            (cause, consumed, pc),
            (crate::EXIT_STEP_MISS, 0, 0),
            "another epoch: to the interpreter"
        );
        assert_ne!(top, forty_two, "nothing pushed");
    }

    /// A runtime whose send activates the method of entry `callee` again — a recursion — and
    /// fills the site's inline cache, counted; its attempt's code epoch as the test sets it.
    struct Recurser {
        heap: Heap,
        epoch: AtomicU64,
        attempt_epoch: u64,
        callee: u32,
        sends: u32,
        /// The code table's methods and bytecodes, two words per entry: none nil.
        methods: Vec<AtomicU64>,
    }

    impl Runtime for Recurser {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &self.methods,
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn send(
            &mut self,
            process: &mut Process,
            _: crate::SendKind,
            _: u32,
        ) -> crate::SendOutcome {
            self.sends += 1;
            let base = process.stack.len();
            let receiver = process.stack[base - 1];
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, base, 0, receiver));
            crate::SendOutcome::Went(Some(crate::IcFill {
                key: crate::immediate_key(receiver).unwrap(),
                epoch: self.epoch.load(std::sync::atomic::Ordering::Relaxed),
            }))
        }

        fn top_entry(&mut self, jit: &mut Jit, _: &mut Process) -> Option<crate::EntryPoint> {
            jit.entry(self.callee, 0, false)
        }

        fn attempt_view(&mut self, _: &Process) -> crate::AttemptView {
            crate::AttemptView {
                code_epoch: self.attempt_epoch,
                owned: (0, 0),
            }
        }
    }

    /// The code epoch at an inline cache's hit in `InAttempt` code (ADR-019 B.10; ADR-036 D.3 as
    /// built, slice WS-J3b1): a method sending itself (`pushSelf`, `send`, `returnMethod`), its
    /// cache filled at the first send — with the attempt's epoch the session's, every later send
    /// hits it, the runtime sent once; with another, none does: every send goes to the runtime,
    /// whose send (`send_for_jit::<InAttempt>`) retries the attempt.
    #[test]
    fn an_inline_cache_hit_compares_the_attempts_code_epoch() {
        let run = |attempt_epoch: u64| {
            let region = Region::new(1 << 20, false).expect("a code region");
            let mut jit = Jit::new(region);
            let mut code = Vec::new();
            Instruction::PushSelf.encode(&mut code);
            Instruction::Send {
                selector: 0,
                arity: 0,
            }
            .encode(&mut code);
            Instruction::ReturnMethod.encode(&mut code);
            let idx = add_in(&mut jit, 8, CodeMode::InAttempt);
            compile_into(&mut jit, idx, &code);
            let at = jit.entry(idx, 0, false).unwrap();
            let receiver = Oop::small_integer(1).unwrap();
            let mut process = Process::new(
                1,
                receiver,
                AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
            );
            process.txn = Some(mt_core::AttemptId(1));
            process.stack.push(receiver);
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
            // Room for every frame and operand, so that only the cache decides.
            process.frames.reserve(1000);
            process.stack.reserve(1000);
            let mut rt = Recurser {
                heap: Heap::new(HeapConfig::default()),
                epoch: AtomicU64::new(3),
                attempt_epoch,
                callee: idx,
                sends: 0,
                methods: (0..2 * (idx + 1))
                    .map(|_| AtomicU64::new(Oop::small_integer(5).unwrap().raw()))
                    .collect(),
            };
            let _ = jit.run(&mut process, &mut rt, at, 400).unwrap();
            (rt.sends, process.frames.len())
        };
        let (sends, frames) = run(3);
        assert_eq!(sends, 1, "the same epoch: the cache hit ({frames} frames)");
        assert!(frames > 20, "{frames}");
        let (sends, frames) = run(4);
        assert!(
            sends > 20 && sends as usize + 1 == frames,
            "another epoch: every send to the runtime ({sends} sends, {frames} frames)"
        );
    }

    /// A runtime of several classes, each with a method of its own for selector 0 and all with one for
    /// selector 1: its send activates the receiver's and fills the site's inline cache, counted.
    struct Classes {
        heap: Heap,
        epoch: AtomicU64,
        /// The code table's entry of each class' method for selector 0, by class index.
        entries: Vec<(u32, u32)>,
        /// The entry of the method for selector 1.
        common: u32,
        temps: u16,
        sends: u32,
        methods: Vec<AtomicU64>,
    }

    impl Runtime for Classes {
        fn view(&mut self) -> Option<View<'_>> {
            let int = |v| Oop::small_integer(v).unwrap();
            Some(View {
                heap: self.heap.jit_view()?,
                nil: int(0),
                true_object: int(1),
                false_object: int(2),
                methods: &self.methods,
                code_epoch: &self.epoch,
            })
        }

        fn create_block(&mut self, _: &mut Process, _: u32) -> bool {
            false
        }

        fn send(
            &mut self,
            process: &mut Process,
            kind: crate::SendKind,
            arity: u32,
        ) -> crate::SendOutcome {
            self.sends += 1;
            let base = process.stack.len() - arity as usize;
            let receiver = process.stack[base - 1];
            let idx = match kind {
                crate::SendKind::Literal(0) => self.entry_of(receiver),
                _ => self.common,
            };
            let code = Oop::from_raw(self.methods[2 * idx as usize].load(Relaxed));
            process.frames.push(Frame::new(
                FrameKind::Method,
                code,
                base,
                self.temps,
                receiver,
            ));
            crate::SendOutcome::Went(Some(crate::IcFill {
                key: self.heap.class_index(receiver).get(),
                epoch: self.epoch.load(Relaxed),
            }))
        }

        fn top_entry(&mut self, jit: &mut Jit, process: &mut Process) -> Option<crate::EntryPoint> {
            let code = process.frames.last()?.code.raw();
            let idx = (self.methods.iter().step_by(2)).position(|m| m.load(Relaxed) == code)?;
            jit.entry(idx as u32, 0, false)
        }
    }

    impl Classes {
        fn entry_of(&self, receiver: Oop) -> u32 {
            let class = self.heap.class_index(receiver).get();
            self.entries.iter().find(|e| e.0 == class).unwrap().1
        }
    }

    /// A send that sees several classes in turn (ADR-036's amendment of B.6, slice WS-SP1). One method
    /// sends selector 0 to its first argument, with the others and itself behind it, so that the
    /// receivers go round; each class' method for it sends selector 1, the first method, to itself.
    /// Every frame has its receiver's method, whichever entry led there. Up to four classes go to the
    /// runtime once each, and once more after a change of the code; five do so at times.
    #[test]
    fn a_send_enters_the_method_of_every_class_it_sees() {
        for n in [1u16, 2, 3, 4, 5, 9] {
            let mut heap = Heap::new(HeapConfig::default());
            let mut roots = mt_heap::RootSet::new();
            let w = heap.worker();
            let objects: Vec<Oop> = (0..n)
                .map(|_| {
                    let class = heap
                        .classes_mut()
                        .define(mt_heap::ClassRecord {
                            name_symbol: Oop::NULL,
                            class_object: Oop::NULL,
                            format: mt_core::Format::Pointers,
                            branch: mt_core::Branch::Identity,
                            instance_size: 0,
                            superclass: None,
                            descriptor: None,
                        })
                        .unwrap();
                    let request = mt_heap::AllocRequest::pointers(class, 1);
                    heap.alloc(w, &mut roots, request).unwrap()
                })
                .collect();
            let arity = n - 1;
            let region = Region::new(1 << 20, false).expect("a code region");
            let mut jit = Jit::new(region);
            let mut method = |hash: u32, own_first: bool, selector: u16| {
                let mut code = Vec::new();
                if own_first {
                    Instruction::PushSelf.encode(&mut code);
                }
                for k in 0..arity {
                    Instruction::PushTemporary(k).encode(&mut code);
                }
                if !own_first {
                    Instruction::PushSelf.encode(&mut code);
                }
                Instruction::Send { selector, arity }.encode(&mut code);
                Instruction::ReturnMethod.encode(&mut code);
                let idx = add(&mut jit, hash);
                let info = MethodInfo {
                    bytecodes: &code,
                    num_temps: arity,
                    num_args: arity,
                    literals: 2,
                };
                jit.compile(idx, &info).unwrap();
                idx
            };
            let common = method(100, false, 0);
            let entries: Vec<(u32, u32)> = (objects.iter().zip(101..))
                .map(|(&o, hash)| (heap.class_index(o).get(), method(hash, true, 1)))
                .collect();
            let last = entries.iter().map(|e| e.1).max().unwrap();
            let code_of = |k: u32| Oop::small_integer(1000 + i64::from(k)).unwrap();
            let mut process = Process::new(
                1,
                objects[0],
                AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
            );
            // Room for every frame and operand, so that only the cache decides.
            process.frames.reserve(8000);
            process.stack.reserve(40_000);
            process.stack.extend(&objects);
            process.frames.push(Frame::new(
                FrameKind::Method,
                code_of(common),
                1,
                arity,
                objects[0],
            ));
            let mut rt = Classes {
                heap,
                epoch: AtomicU64::new(3),
                entries,
                common,
                temps: arity,
                sends: 0,
                methods: (0..=last)
                    .flat_map(|k| [code_of(k), code_of(k)])
                    .map(|m| AtomicU64::new(m.raw()))
                    .collect(),
            };
            let n = u32::from(n);
            let mut sends = Vec::new();
            for epoch in [3, 4] {
                rt.epoch.store(epoch, Relaxed);
                rt.sends = 0;
                // Where the frame the quantum before ended in goes on.
                let top = process.frames.last().unwrap();
                let (pc, code) = (top.pc, top.code);
                let idx = (0..=last).find(|&k| code_of(k) == code).unwrap();
                let at = jit.entry(idx, pc, false).unwrap();
                let _ = jit.run(&mut process, &mut rt, at, 6000).unwrap();
                sends.push(rt.sends);
            }
            let frames = process.frames.len();
            assert!(frames > 800, "{n} classes: {frames} frames");
            for (k, frame) in process.frames.iter().enumerate() {
                let receiver = objects[k.div_ceil(2) % n as usize];
                assert_eq!(frame.receiver, receiver, "{n} classes, frame {k}");
                let idx = match k % 2 {
                    0 => common,
                    _ => rt.entry_of(receiver),
                };
                assert_eq!(frame.code, code_of(idx), "{n} classes, frame {k}");
            }
            if n <= 4 {
                assert_eq!(sends, [2 * n, 2 * n], "{n} classes");
            } else {
                assert!(sends[0] > 2 * n, "{n} classes: {sends:?}");
            }
            if n == 5 {
                assert!((sends[0] as usize) < frames / 8, "{sends:?} of {frames}");
            }
            let wide = u64::from(n > 1);
            assert_eq!(
                (jit.stats().ic_wide, jit.ic.more.len() as u64),
                (wide, 1 + wide)
            );
        }
    }

    /// The region's unwind data on Windows on x86-64 (ADR-036's notes of slice WS-J2b, the
    /// review's should-fix): a stack walk from a helper that compiled code called passes the
    /// trampolines and reaches the Rust frames that entered the code.
    #[cfg(all(windows, target_arch = "x86_64"))]
    mod unwinding {
        use super::*;
        use crate::lock;

        use std::ffi::c_void;
        use std::ptr::null_mut;

        // Windows' unwinder, as debuggers, crash reports and Rust's backtraces walk a stack.
        // `RtlCaptureStackBackTrace` walks code in images alone: it stops at the region even with
        // the table registered (visit 1 of slice WS-J2b).
        #[link(name = "kernel32", kind = "raw-dylib")]
        unsafe extern "system" {
            /// `VOID RtlCaptureContext(PCONTEXT ContextRecord)`.
            fn RtlCaptureContext(context_record: *mut Context);
            /// `PRUNTIME_FUNCTION RtlLookupFunctionEntry(DWORD64 ControlPc, PDWORD64 ImageBase,
            /// PUNWIND_HISTORY_TABLE HistoryTable)`.
            fn RtlLookupFunctionEntry(
                control_pc: u64,
                image_base: *mut u64,
                history_table: *mut c_void,
            ) -> *const c_void;
            /// `PEXCEPTION_ROUTINE RtlVirtualUnwind(DWORD HandlerType, DWORD64 ImageBase,
            /// DWORD64 ControlPc, PRUNTIME_FUNCTION FunctionEntry, PCONTEXT ContextRecord, PVOID
            /// *HandlerData, PDWORD64 EstablisherFrame, PKNONVOLATILE_CONTEXT_POINTERS
            /// ContextPointers)`.
            fn RtlVirtualUnwind(
                handler_type: u32,
                image_base: u64,
                control_pc: u64,
                function_entry: *const c_void,
                context_record: *mut Context,
                handler_data: *mut *mut c_void,
                establisher_frame: *mut u64,
                context_pointers: *mut c_void,
            ) -> *mut c_void;
        }

        /// x64's `CONTEXT`: 1232 bytes, 16-aligned; the walk reads its `Rip`, at offset 0xF8.
        #[repr(C, align(16))]
        struct Context([u8; 1232]);

        /// The calling thread's return addresses, innermost first, as Windows' unwinder walks them
        /// (`RtlLookupFunctionEntry`, `RtlVirtualUnwind`): at most 64, ending at an address no
        /// function entry describes.
        fn capture() -> Vec<usize> {
            let mut context = Context([0; 1232]);
            // SAFETY: a buffer of `CONTEXT`'s size and alignment, which the call fills.
            unsafe { RtlCaptureContext(&mut context) };
            let mut frames = Vec::new();
            while frames.len() < 64 {
                let pc = u64::from_le_bytes(context.0[0xF8..0x100].try_into().unwrap());
                if pc == 0 {
                    break;
                }
                frames.push(pc as usize);
                let mut base = 0u64;
                // SAFETY: a lookup of an address, which reads the tables alone; no history table.
                let entry = unsafe { RtlLookupFunctionEntry(pc, &mut base, null_mut()) };
                if entry.is_null() {
                    break;
                }
                let (mut data, mut frame) = (null_mut(), 0u64);
                // SAFETY: the entry the lookup answered for `pc`, and the context of this thread's
                // live stack at that frame, which the call moves to its caller's; no handler runs
                // (`UNW_FLAG_NHANDLER`), no context pointers are asked for.
                unsafe {
                    RtlVirtualUnwind(
                        0,
                        base,
                        pc,
                        entry,
                        &mut context,
                        &mut data,
                        &mut frame,
                        null_mut(),
                    )
                };
            }
            frames
        }

        /// A runtime whose `create_block`, which compiled code calls through the helper
        /// trampoline, captures the stack it runs on.
        struct Tracing {
            heap: Heap,
            epoch: AtomicU64,
            trace: Vec<usize>,
        }

        impl Runtime for Tracing {
            fn view(&mut self) -> Option<View<'_>> {
                let int = |v| Oop::small_integer(v).unwrap();
                Some(View {
                    heap: self.heap.jit_view()?,
                    nil: int(0),
                    true_object: int(1),
                    false_object: int(2),
                    methods: &[],
                    code_epoch: &self.epoch,
                })
            }

            fn create_block(&mut self, process: &mut Process, _literal: u32) -> bool {
                self.trace = capture();
                process.stack.push(Oop::small_integer(7).unwrap());
                true
            }
        }

        /// The stack below this function, captured before it enters compiled code; the stack the
        /// helper's call captured; the region's first address and size.
        #[inline(never)]
        fn enter_and_trace() -> (Vec<usize>, Vec<usize>, usize, usize) {
            let below = capture();
            let region = Region::new(1 << 20, false).expect("a code region");
            let (base, len) = (region.trampoline, lock(&region.code).len());
            let mut jit = Jit::new(region);
            let mut code = Vec::new();
            Instruction::CreateBlock {
                block: 0,
                copied: 0,
            }
            .encode(&mut code);
            Instruction::PushThisContext.encode(&mut code);
            let info = MethodInfo {
                bytecodes: &code,
                num_temps: 0,
                num_args: 0,
                literals: 1,
            };
            let idx = add(&mut jit, 4321);
            jit.compile(idx, &info).unwrap();
            let at = jit.entry(idx, 0, false).expect("an entry at pc 0");
            let receiver = Oop::small_integer(1).unwrap();
            let mut process = Process::new(
                1,
                receiver,
                AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
            );
            process.stack.push(receiver);
            process
                .frames
                .push(Frame::new(FrameKind::Method, Oop::NULL, 1, 0, receiver));
            let mut rt = Tracing {
                heap: Heap::new(HeapConfig::default()),
                epoch: AtomicU64::new(0),
                trace: Vec::new(),
            };
            let (cause, _) = jit
                .run(&mut process, &mut rt, at, 1_000_000)
                .expect("entered");
            assert_eq!(cause, EXIT_STEP_CONTEXT, "pushThisContext exits");
            (below, std::mem::take(&mut rt.trace), base, len)
        }

        #[test]
        fn a_stack_walk_from_a_helper_passes_the_trampolines_into_the_rust_test() {
            let (below, deep, base, len) = std::hint::black_box(enter_and_trace());
            // The helper's return address into the helper trampoline.
            let in_region = deep
                .iter()
                .position(|&a| a >= base && a < base + len)
                .unwrap_or_else(|| panic!("no frame in the region {base:#x}: {deep:x?}"));
            // Three return addresses among this test's callers: the first walk's frames 3 to 5
            // (its frames 0 to 2 hold at most `capture`'s, `enter_and_trace`'s and this test's
            // own, as inlining decides). The walk from the helper must reach them past the region,
            // in order; a walk cut at 64 frames at its far end still holds them.
            assert!(below.len() >= 6, "a short walk: {below:x?}");
            let tail = &below[3..6];
            assert!(
                deep[in_region + 1..].windows(3).any(|w| w == tail),
                "the walk from the helper did not reach this test past the region: below \
                 {below:x?}, from the helper {deep:x?}, region {base:#x} + {len:#x}"
            );
        }

        /// `CONTEXT`'s integer register `n` (the encoding's numbering, `rax` 0 to `r15` 15) at
        /// 0x78 + 8n, `Rip` (16 here) at 0xF8.
        fn word(c: &Context, n: usize) -> u64 {
            u64::from_le_bytes(c.0[0x78 + 8 * n..0x80 + 8 * n].try_into().unwrap())
        }

        fn set_word(c: &mut Context, n: usize, v: u64) {
            c.0[0x78 + 8 * n..0x80 + 8 * n].copy_from_slice(&v.to_le_bytes());
        }

        const RSP: usize = 4;
        const RIP: usize = 16;
        /// The entry's pushes in their order: rbx, rbp, rdi, rsi, r12 to r15.
        const PUSHED: [usize; 8] = [3, 5, 7, 6, 12, 13, 14, 15];
        const NAMES: [&str; 8] = ["rbx", "rbp", "rdi", "rsi", "r12", "r13", "r14", "r15"];

        /// A stack in this thread's own, 16-aligned; the entry's depth at word [`AT`], room for
        /// the helper trampoline's 80 bytes below it.
        #[repr(C, align(16))]
        struct Stack([u64; 48]);
        const AT: usize = 16;

        /// Where an instruction runs: `rsp`'s bytes above the entry's depth (the 40 bytes taken
        /// below the pushes) and how many of the eight registers, in their push order, are on the
        /// stack.
        #[derive(Clone, Copy, Debug)]
        struct Depth {
            bytes: i64,
            pushed: usize,
        }

        const ENTERED: Depth = Depth {
            bytes: 0,
            pushed: 8,
        };

        /// Each of `instructions` (offset, text) with its depth, the trampolines' as their own
        /// text moves `rsp` from the entry's first byte — `push`, `pop`, `sub rsp` and `add rsp`
        /// —, every instruction after an unconditional jump or a `ret` at the entry's depth: the
        /// exit, the helper trampoline and its abort path are each reached from compiled code or
        /// the helper trampoline's tail, at that depth.
        fn depths(instructions: &[(u32, String)], first: Depth) -> Vec<(u32, String, Depth)> {
            let mut at = first;
            let mut out = Vec::new();
            for (offset, text) in instructions {
                out.push((*offset, text.clone(), at));
                let arg = |prefix: &str| text.strip_prefix(prefix).map(str::to_string);
                if let Some(r) = arg("push ") {
                    assert_eq!(NAMES[at.pushed], r, "the entry's push order");
                    at.pushed += 1;
                    at.bytes -= 8;
                } else if let Some(r) = arg("pop ") {
                    at.pushed -= 1;
                    assert_eq!(NAMES[at.pushed], r, "the exit's pop order");
                    at.bytes += 8;
                } else if let Some(n) = arg("sub rsp, ") {
                    at.bytes -= n.parse::<i64>().unwrap();
                } else if let Some(n) = arg("add rsp, ") {
                    at.bytes += n.parse::<i64>().unwrap();
                } else if text == "ret" || text.starts_with("jmp ") || text.contains("} jmp ") {
                    at = ENTERED;
                } else {
                    assert!(
                        !text.contains("rsp") || text.contains("[rsp + "),
                        "an instruction that moves rsp: {text}"
                    );
                }
            }
            out
        }

        /// One synthetic unwind from the instruction at `pc` at `depth`: `None` when it reaches
        /// the frame that entered the region, else what it answered.
        fn unwind_from(base: usize, pc: usize, depth: Depth, ret: u64) -> Option<String> {
            const VALUE: u64 = 0x5A5A_0000_0000_0000;
            const JUNK: u64 = 0xDEAD_0000_0000_0000;
            let mut stack = Stack([0; 48]);
            for (k, w) in stack.0.iter_mut().enumerate() {
                *w = JUNK | 0x100 | k as u64;
            }
            // The entry's frame: the return address above the eight pushes, the last pushed
            // lowest, 40 bytes below them.
            stack.0[AT + 13] = ret;
            let mut context = Context([0; 1232]);
            // `ContextFlags`: `CONTEXT_FULL` (control, integer, floating point).
            context.0[0x30..0x34].copy_from_slice(&0x0010_000Bu32.to_le_bytes());
            for (k, &r) in PUSHED.iter().enumerate() {
                let value = VALUE | ((r as u64) << 8);
                if k < depth.pushed {
                    stack.0[AT + 12 - k] = value;
                    set_word(&mut context, r, JUNK | 0x200 | r as u64);
                } else {
                    set_word(&mut context, r, value);
                }
            }
            // The address from the whole buffer's pointer, whose provenance covers every word
            // the unwinder reads, not one element's.
            let entered = stack.0.as_ptr().wrapping_add(AT) as usize;
            let rsp = entered.wrapping_add_signed(depth.bytes as isize);
            set_word(&mut context, RSP, rsp as u64);
            set_word(&mut context, RIP, pc as u64);
            let mut image = 0u64;
            // SAFETY: a lookup of an address, which reads the registered tables alone.
            let entry = unsafe { RtlLookupFunctionEntry(pc as u64, &mut image, null_mut()) };
            if entry.is_null() || image != base as u64 {
                return Some(format!("no function entry (image {image:#x})"));
            }
            let (mut data, mut frame) = (null_mut(), 0u64);
            // SAFETY: the entry the lookup answered for `pc`, and a context whose `rsp` points into
            // `stack`, a live buffer of this thread's stack holding every word the unwind may read
            // (the entry's frame and the helper trampoline's 80 bytes below it); no handler is
            // named, no context pointers are asked for.
            unsafe {
                RtlVirtualUnwind(
                    0,
                    image,
                    pc as u64,
                    entry,
                    &mut context,
                    &mut data,
                    &mut frame,
                    null_mut(),
                )
            };
            let got_rip = word(&context, RIP);
            let got_rsp = word(&context, RSP) as usize;
            let want_rsp = &raw const stack.0[AT + 14] as usize;
            let wrong: Vec<String> = PUSHED
                .iter()
                .enumerate()
                .filter(|&(_, &r)| word(&context, r) != VALUE | ((r as u64) << 8))
                .map(|(k, &r)| format!("{} {:#x}", NAMES[k], word(&context, r)))
                .collect();
            if got_rip == ret && got_rsp == want_rsp && wrong.is_empty() {
                return None;
            }
            Some(format!(
                "rip {got_rip:#x} (want {ret:#x}), rsp {:+} bytes from the return address's \
                 slot above (want 8), wrong registers {wrong:?}",
                got_rsp as isize - want_rsp as isize + 8
            ))
        }

        /// The follow-up review's note 3 (slice WS-J2c): a synthetic `RtlVirtualUnwind` from every
        /// instruction of the region — the entry's prologue and body, the exit's write-back and
        /// epilogue, the helper trampoline inside its 80 bytes and its tail (the abort path's
        /// jump to the exit's restoring half among it), and each golden method compiled as the
        /// first code of a region, a jump back to the first one's first byte among them (note 1),
        /// in both modes since slice WS-J3b2 (`InAttempt` code's out-of-line stores and their
        /// helper calls among them) — reaches the frame that entered the region. Each unwind starts from a stack built as
        /// the entry builds its frame below a return address into this test: the eight
        /// callee-saved registers where its pushes put them, its 40 bytes, inside the helper
        /// trampoline 80 more, `rsp` at the instruction's depth; a register not yet pushed or
        /// already popped is in the context, its slot junk, a pushed one the other way round.
        /// One unwind must answer the return address as `rip`, the word above it as `rsp` and
        /// every register's value.
        #[test]
        fn every_instruction_of_the_region_unwinds_to_the_frame_that_entered_it() {
            let ret = capture as fn() -> Vec<usize> as usize as u64;
            let mut image = 0u64;
            // SAFETY: a lookup of an address, which reads the tables alone.
            let caller = unsafe { RtlLookupFunctionEntry(ret, &mut image, null_mut()) };
            assert!(
                !caller.is_null(),
                "the return address lies in this test's image"
            );
            let mut failures = Vec::new();
            let mut tried = 0usize;
            let mut back_to_first_byte = 0usize;
            for (name, code, temps, args, literals, stress, mode) in crate::tests::golden_methods()
            {
                let region = Region::new(1 << 20, stress).expect("a code region");
                let base = region.trampoline;
                let (bytes, prefix) = crate::compile_x64::prefix_instructions();
                let info = MethodInfo {
                    bytecodes: &code,
                    num_temps: temps,
                    num_args: args,
                    literals,
                };
                let (method, listed) = crate::compile_x64::compiled_instructions(
                    &info,
                    stress,
                    region.exit,
                    region.helper,
                    crate::helper_addresses(region.floats),
                    0,
                    mode,
                );
                let mut jit = Jit::new(std::sync::Arc::clone(&region));
                let idx = add_in(&mut jit, 0x5ca1_ab1e, mode);
                jit.compile(idx, &info).unwrap();
                let code_at = base + crate::PREFIX;
                // SAFETY: the published part of a live region, readable through its executable
                // view: the trampolines, the unwind data and the `int3` (the first page), then
                // the one method compiled (`Jit::compile` appends at the first 16-byte boundary
                // above the page).
                let live = unsafe {
                    (
                        std::slice::from_raw_parts(base as *const u8, bytes.len()),
                        *((code_at - 1) as *const u8),
                        std::slice::from_raw_parts(code_at as *const u8, method.len()),
                    )
                };
                assert_eq!(live.0, &bytes[..], "the live trampolines");
                assert_eq!(live.1, crate::compile_x64::INT3, "the int3 before the code");
                assert_eq!(
                    live.2,
                    &method[..],
                    "{name}: the live code is the listing's"
                );
                let mut all = depths(
                    &prefix,
                    Depth {
                        bytes: 104,
                        pushed: 0,
                    },
                )
                .into_iter()
                .map(|(offset, text, depth)| (base + offset as usize, text, depth))
                .collect::<Vec<_>>();
                for (offset, text) in &listed {
                    assert!(
                        !text.contains("rsp")
                            && !text.starts_with("push")
                            && !text.starts_with("pop")
                            && !text.starts_with("call")
                            && text != "ret",
                        "{name}: compiled code moves rsp: {text}"
                    );
                    let at = *offset as usize;
                    if method[at] == 0xE9 {
                        let rel = i32::from_le_bytes(method[at + 1..at + 5].try_into().unwrap());
                        if (at + 5).wrapping_add_signed(rel as isize) == 0 {
                            back_to_first_byte += 1;
                        }
                    }
                    all.push((code_at + at, format!("{name}: {text}"), ENTERED));
                }
                for (pc, text, depth) in all {
                    tried += 1;
                    if let Some(answer) = unwind_from(base, pc, depth, ret) {
                        failures.push(format!(
                            "region+{:#x} `{text}` at {depth:?}: {answer}",
                            pc - base
                        ));
                    }
                }
            }
            assert!(
                back_to_first_byte > 0,
                "no jump back to a first method's first byte was tried"
            );
            assert!(
                failures.is_empty(),
                "{} of {tried} unwinds missed the frame that entered the region:\n{}",
                failures.len(),
                failures[..failures.len().min(40)].join("\n")
            );
        }
    }

    /// A function of no arguments answering `n`: arm64's `mov w0, #n; ret`, x86-64's
    /// `mov eax, n; ret`.
    fn answering(n: u16) -> Vec<u8> {
        #[cfg(target_arch = "aarch64")]
        {
            let mut a = crate::a64::Asm::new();
            a.movz(crate::a64::R(0), n, 0);
            a.ret();
            a.finish().unwrap();
            a.bytes()
        }
        #[cfg(target_arch = "x86_64")]
        {
            let mut a = crate::x64::Asm::new();
            a.mov_imm(crate::x64::regs::RAX, u64::from(n));
            a.ret();
            a.finish().unwrap();
            a.bytes()
        }
    }

    /// A function answering 42 written and published, called (C.5 item 2).
    ///
    /// No serialising step (B.6's `isb` or `cpuid`) before the calls (the review's note 6, slice
    /// WS-J2b). On arm64, `sys_icache_invalidate`, which `publish` calls, makes the range coherent
    /// for this thread (Apple's documentation, C.2). On x86-64 the Intel SDM (Vol. 3A 11.6) asks
    /// for a serialising instruction when code is changed through another linear address than the
    /// one it is fetched from, as the writable view is; the test does without it because the code
    /// is written once, at addresses this thread has never fetched from, so no fetched or
    /// prefetched instruction there can be stale. The other thread of
    /// [`published_code_runs_and_another_thread_runs_it_while_this_one_writes`] runs only code
    /// published before it was spawned. The JIT itself takes B.6's step before running new code.
    fn published_42() -> (CodeRegion, usize) {
        let mut region = CodeRegion::new(1 << 16).expect("a code region");
        let bytes = answering(42);
        region.write(0, &bytes).unwrap();
        region.publish(bytes.len()).unwrap();
        let at = region.base();
        (region, at)
    }

    fn call(at: usize) -> u64 {
        // SAFETY: `at` is code published in a live region (written with the thread's protection
        // off, then on, or through the writable view; made coherent) that follows the C calling
        // convention: no arguments, the answer in `x0` or `rax`, nothing else written, `ret` at
        // the end.
        unsafe {
            let f = std::mem::transmute::<usize, unsafe extern "C" fn() -> u64>(at);
            f()
        }
    }

    #[test]
    fn published_code_runs_and_another_thread_runs_it_while_this_one_writes() {
        let (mut region, at) = published_42();
        assert_eq!(call(at), 42);
        // C.5 item 3: a second thread calls the function while this one writes further on.
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let runner = {
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut calls = 0u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) || calls == 0 {
                    assert_eq!(call(at), 42);
                    calls += 1;
                }
                calls
            })
        };
        let bytes = answering(7);
        for k in 1..2000usize {
            let off = 16 * k;
            region.write(off, &bytes).unwrap();
            region.publish(off + bytes.len()).unwrap();
            assert_eq!(call(region.base() + off), 7);
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(runner.join().unwrap() > 0);
    }

    /// C.5 item 4: a store into the region by a thread whose protection is on faults (W^X) —
    /// on Windows, a store into the executable view —, in a child process: this test binary run
    /// again for the store alone.
    #[test]
    fn a_store_into_the_region_with_the_protection_on_faults() {
        if std::env::var_os("MT_JIT_WX_CHILD").is_some() {
            let (_region, at) = published_42();
            // SAFETY: none in the sense of memory: this store into the published, executable
            // region must fault (the point of the test), in a child process that exists for it.
            unsafe { (at as *mut u32).write_volatile(0) };
            // Not reached when W^X holds.
            std::process::exit(0);
        }
        let exe = std::env::current_exe().unwrap();
        let status = std::process::Command::new(exe)
            .args([
                "--exact",
                "tests::running::a_store_into_the_region_with_the_protection_on_faults",
                "--nocapture",
            ])
            .env("MT_JIT_WX_CHILD", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert!(
                status.signal().is_some(),
                "the store did not fault: {status:?}"
            );
        }
        // The child ends with the exception's code, `STATUS_ACCESS_VIOLATION`.
        #[cfg(windows)]
        assert_eq!(
            status.code().map(|c| c as u32),
            Some(0xC000_0005),
            "the store did not fault: {status:?}"
        );
    }
}
