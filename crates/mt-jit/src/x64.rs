//! A small x86-64 encoder (ADR-036 A.2's G1, the administrator's decision D164 (1): hand-written
//! templates through an encoder in the repository; slice WS-J2a), with labels and fixups: the
//! instruction forms the x86-64 templates use, each tested against its golden encoding (`tests`
//! below: the bytes for the same Intel-syntax text, read from LLVM's assembler and checked against
//! the system's assembler by `tools/x64_golden_check.py` wherever one is installed).
//!
//! Every branch to a label is the rel32 form and every displacement the shortest the operand
//! allows, as LLVM's assembler chooses them where the text says `{disp32}` for a branch; for an
//! immediate the shortest form LLVM chooses (an 8-bit immediate where it fits, `rax`'s own
//! opcode for a 32-bit one, `D1` for a shift by one). With [`Asm::with_listing`] the encoder also
//! writes each instruction's text, so that a whole compiled method can be assembled from its text
//! and compared byte for byte (the golden listing, `crates/mt-jit/golden/x64.lst`).

use std::fmt::Write as _;

/// A general register: `rax` 0 to `r15` 15, in the encoding's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reg(pub u8);

#[allow(missing_docs)]
pub mod regs {
    use super::Reg;
    pub const RAX: Reg = Reg(0);
    pub const RCX: Reg = Reg(1);
    pub const RDX: Reg = Reg(2);
    pub const RBX: Reg = Reg(3);
    pub const RSP: Reg = Reg(4);
    pub const RBP: Reg = Reg(5);
    pub const RSI: Reg = Reg(6);
    pub const RDI: Reg = Reg(7);
    pub const R8: Reg = Reg(8);
    pub const R9: Reg = Reg(9);
    pub const R10: Reg = Reg(10);
    pub const R11: Reg = Reg(11);
    pub const R12: Reg = Reg(12);
    pub const R13: Reg = Reg(13);
    pub const R14: Reg = Reg(14);
    pub const R15: Reg = Reg(15);
}

use regs::*;

/// A register of a 64-bit Float: `xmm0` to `xmm7`, without a REX prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Xmm(pub u8);

/// An operation on two Floats, by its opcode's last byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FloatOp {
    Add = 0x58,
    Mul = 0x59,
    Sub = 0x5C,
    Div = 0x5E,
}

impl FloatOp {
    fn mnemonic(self) -> &'static str {
        match self {
            FloatOp::Add => "addsd",
            FloatOp::Mul => "mulsd",
            FloatOp::Sub => "subsd",
            FloatOp::Div => "divsd",
        }
    }
}

/// An operand size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// 8 bits.
    B,
    /// 16 bits.
    W,
    /// 32 bits (a register write zero-extends to 64).
    D,
    /// 64 bits.
    Q,
}

impl Size {
    fn ptr(self) -> &'static str {
        match self {
            Size::B => "byte ptr",
            Size::W => "word ptr",
            Size::D => "dword ptr",
            Size::Q => "qword ptr",
        }
    }
}

/// A register's name at a size.
pub fn name(r: Reg, size: Size) -> &'static str {
    const Q: [&str; 16] = [
        "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12",
        "r13", "r14", "r15",
    ];
    const D: [&str; 16] = [
        "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d",
        "r12d", "r13d", "r14d", "r15d",
    ];
    const W: [&str; 16] = [
        "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w",
        "r13w", "r14w", "r15w",
    ];
    const B: [&str; 16] = [
        "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b",
        "r13b", "r14b", "r15b",
    ];
    let i = usize::from(r.0 & 15);
    match size {
        Size::Q => Q[i],
        Size::D => D[i],
        Size::W => W[i],
        Size::B => B[i],
    }
}

/// A condition code (the low nibble of `jcc` and `cmovcc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Cond {
    O = 0,
    No = 1,
    B = 2,
    Ae = 3,
    E = 4,
    Ne = 5,
    Be = 6,
    A = 7,
    S = 8,
    Ns = 9,
    L = 12,
    Ge = 13,
    Le = 14,
    G = 15,
}

impl Cond {
    fn suffix(self) -> &'static str {
        match self {
            Cond::O => "o",
            Cond::No => "no",
            Cond::B => "b",
            Cond::Ae => "ae",
            Cond::E => "e",
            Cond::Ne => "ne",
            Cond::Be => "be",
            Cond::A => "a",
            Cond::S => "s",
            Cond::Ns => "ns",
            Cond::L => "l",
            Cond::Ge => "ge",
            Cond::Le => "le",
            Cond::G => "g",
        }
    }
}

/// A memory operand: `[base + index * 2^scale + disp]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mem {
    base: Reg,
    index: Option<(Reg, u8)>,
    disp: i32,
}

impl Mem {
    /// `[base + disp]`.
    pub fn at(base: Reg, disp: i32) -> Mem {
        Mem {
            base,
            index: None,
            disp,
        }
    }

    /// `[base + index * 2^scale + disp]` (`index` never `rsp`).
    pub fn idx(base: Reg, index: Reg, scale: u8, disp: i32) -> Mem {
        assert!(index != RSP && scale <= 3, "no such index");
        Mem {
            base,
            index: Some((index, scale)),
            disp,
        }
    }

    fn text(&self) -> String {
        let mut s = format!("[{}", name(self.base, Size::Q));
        if let Some((i, scale)) = self.index {
            let _ = write!(s, " + {}*{}", name(i, Size::Q), 1 << scale);
        }
        if self.disp > 0 {
            let _ = write!(s, " + {}", self.disp);
        } else if self.disp < 0 {
            let _ = write!(s, " - {}", -i64::from(self.disp));
        }
        s.push(']');
        s
    }
}

/// A label: a position in the code bound once, branched to before or after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(pub u32);

/// The two-operand arithmetic operations, by their `/digit` (the `81`/`83` group's) and their
/// `r/m, r` opcode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Alu {
    Add,
    Or,
    And,
    Sub,
    Xor,
    Cmp,
}

impl Alu {
    fn digit(self) -> u8 {
        match self {
            Alu::Add => 0,
            Alu::Or => 1,
            Alu::And => 4,
            Alu::Sub => 5,
            Alu::Xor => 6,
            Alu::Cmp => 7,
        }
    }

    fn mnemonic(self) -> &'static str {
        match self {
            Alu::Add => "add",
            Alu::Or => "or",
            Alu::And => "and",
            Alu::Sub => "sub",
            Alu::Xor => "xor",
            Alu::Cmp => "cmp",
        }
    }
}

/// The shifts by an immediate, by their `/digit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Shift {
    Ror,
    Shl,
    Shr,
    Sar,
}

impl Shift {
    fn digit(self) -> u8 {
        match self {
            Shift::Ror => 1,
            Shift::Shl => 4,
            Shift::Shr => 5,
            Shift::Sar => 7,
        }
    }

    fn mnemonic(self) -> &'static str {
        match self {
            Shift::Ror => "ror",
            Shift::Shl => "shl",
            Shift::Shr => "shr",
            Shift::Sar => "sar",
        }
    }
}

/// One line of a listing ([`Asm::with_listing`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// An instruction starting at the byte offset, with its Intel-syntax text.
    Ins(u32, String),
    /// A label bound here.
    Label(u32),
}

/// The r/m operand of an instruction.
#[derive(Clone, Copy)]
enum Rm {
    R(Reg),
    M(Mem),
    Rip(Label),
}

/// The encoder: bytes of code, labels and their pending rel32 fixups, and an optional listing.
#[derive(Default)]
pub struct Asm {
    /// The bytes emitted so far.
    pub code: Vec<u8>,
    labels: Vec<Option<u32>>,
    /// The rel32 fields to fill: the field's offset and its label (relative to the field's end,
    /// which is the instruction's end in every form used).
    fixups: Vec<(u32, Label)>,
    listing: Option<Vec<Line>>,
}

fn fits_i8(v: i64) -> bool {
    (-128..128).contains(&v)
}

impl Asm {
    /// An empty encoder.
    pub fn new() -> Asm {
        Asm::default()
    }

    /// An empty encoder that writes each instruction's text ([`listing`](Self::listing)).
    pub fn with_listing() -> Asm {
        Asm {
            listing: Some(Vec::new()),
            ..Asm::default()
        }
    }

    /// The listing so far, if one is written.
    pub fn listing(&self) -> Option<&[Line]> {
        self.listing.as_deref()
    }

    /// The current position, in bytes.
    pub fn pos(&self) -> u32 {
        self.code.len() as u32
    }

    /// A fresh unbound label.
    pub fn label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() as u32 - 1)
    }

    /// Binds `l` here.
    pub fn bind(&mut self, l: Label) {
        debug_assert!(self.labels[l.0 as usize].is_none(), "label bound twice");
        self.labels[l.0 as usize] = Some(self.pos());
        if let Some(listing) = &mut self.listing {
            listing.push(Line::Label(l.0));
        }
    }

    /// Where `l` was bound, in bytes.
    pub fn offset_of(&self, l: Label) -> Option<u32> {
        self.labels[l.0 as usize]
    }

    /// Resolves every fixup; `Err` names a label never bound.
    pub fn finish(&mut self) -> Result<(), &'static str> {
        for &(at, l) in &self.fixups {
            let target = self.labels[l.0 as usize].ok_or("a label never bound")?;
            let delta = i64::from(target) - (i64::from(at) + 4);
            let delta = i32::try_from(delta).map_err(|_| "branch out of range")?;
            self.code[at as usize..at as usize + 4].copy_from_slice(&delta.to_le_bytes());
        }
        self.fixups.clear();
        Ok(())
    }

    /// The code's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.code.clone()
    }

    fn note(&mut self, start: u32, text: impl FnOnce() -> String) {
        if let Some(listing) = &mut self.listing {
            listing.push(Line::Ins(start, text()));
        }
    }

    /// One instruction: `rex.w` with `w`, the opcode bytes, ModRM's `reg` field (a register's
    /// number or a `/digit`) and its r/m operand; `byte_regs` names the registers used as 8-bit
    /// operands (`spl` to `dil` need a REX prefix). Immediates follow, emitted by the caller.
    fn op(&mut self, w: bool, opcode: &[u8], reg: u8, rm: Rm, byte_regs: &[Reg]) {
        let (x, b) = match rm {
            Rm::R(r) => (0, r.0 >> 3),
            Rm::M(m) => (m.index.map_or(0, |(i, _)| i.0 >> 3), m.base.0 >> 3),
            Rm::Rip(_) => (0, 0),
        };
        let force = byte_regs.iter().any(|r| (4..8).contains(&r.0));
        let rex = 0x40 | (u8::from(w) << 3) | (((reg >> 3) & 1) << 2) | ((x & 1) << 1) | (b & 1);
        if rex != 0x40 || force {
            self.code.push(rex);
        }
        self.code.extend_from_slice(opcode);
        let reg = reg & 7;
        match rm {
            Rm::R(r) => self.code.push(0xC0 | (reg << 3) | (r.0 & 7)),
            Rm::Rip(l) => {
                self.code.push((reg << 3) | 5);
                self.fixups.push((self.pos(), l));
                self.code.extend_from_slice(&[0; 4]);
            }
            Rm::M(m) => {
                let base = m.base.0 & 7;
                let disp = i64::from(m.disp);
                // `rbp` and `r13` as a base with no displacement take a zero `disp8`.
                let md = if disp == 0 && base != 5 {
                    0
                } else if fits_i8(disp) {
                    1
                } else {
                    2
                };
                match m.index {
                    None if base != 4 => self.code.push((md << 6) | (reg << 3) | base),
                    // `rsp` and `r12` as a base take a SIB byte (index none).
                    None => {
                        self.code.push((md << 6) | (reg << 3) | 4);
                        self.code.push((4 << 3) | base);
                    }
                    Some((i, scale)) => {
                        self.code.push((md << 6) | (reg << 3) | 4);
                        self.code.push((scale << 6) | ((i.0 & 7) << 3) | base);
                    }
                }
                match md {
                    1 => self.code.push(m.disp as i8 as u8),
                    2 => self.code.extend_from_slice(&m.disp.to_le_bytes()),
                    _ => {}
                }
            }
        }
    }

    fn imm32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    // ---- moves ----

    /// `mov d, s` (64 bits).
    pub fn mov(&mut self, d: Reg, s: Reg) {
        let start = self.pos();
        self.op(true, &[0x89], s.0, Rm::R(d), &[]);
        self.note(start, || {
            format!("mov {}, {}", name(d, Size::Q), name(s, Size::Q))
        });
    }

    /// `mov d, size ptr m`: a load of 64 or 32 bits (the latter zero-extended), or `movzx` of 16
    /// or 8 bits into the 32-bit register (zero-extended to 64).
    pub fn load(&mut self, size: Size, d: Reg, m: Mem) {
        let start = self.pos();
        match size {
            Size::Q => self.op(true, &[0x8B], d.0, Rm::M(m), &[]),
            Size::D => self.op(false, &[0x8B], d.0, Rm::M(m), &[]),
            Size::W => self.op(false, &[0x0F, 0xB7], d.0, Rm::M(m), &[]),
            Size::B => self.op(false, &[0x0F, 0xB6], d.0, Rm::M(m), &[]),
        }
        self.note(start, || match size {
            Size::Q | Size::D => format!("mov {}, {} {}", name(d, size), size.ptr(), m.text()),
            Size::W | Size::B => {
                format!("movzx {}, {} {}", name(d, Size::D), size.ptr(), m.text())
            }
        });
    }

    /// `mov size ptr m, s`: a store of 64, 32 or 8 bits.
    pub fn store(&mut self, size: Size, m: Mem, s: Reg) {
        let start = self.pos();
        match size {
            Size::Q => self.op(true, &[0x89], s.0, Rm::M(m), &[]),
            Size::D => self.op(false, &[0x89], s.0, Rm::M(m), &[]),
            Size::W => {
                self.code.push(0x66);
                self.op(false, &[0x89], s.0, Rm::M(m), &[]);
            }
            Size::B => self.op(false, &[0x88], s.0, Rm::M(m), &[s]),
        }
        self.note(start, || {
            format!("mov {} {}, {}", size.ptr(), m.text(), name(s, size))
        });
    }

    /// `mov size ptr m, imm`: a store of an immediate (sign-extended to 64 bits for `Q`).
    pub fn store_imm(&mut self, size: Size, m: Mem, imm: i32) {
        let start = self.pos();
        match size {
            Size::Q => {
                self.op(true, &[0xC7], 0, Rm::M(m), &[]);
                self.imm32(imm);
            }
            Size::D => {
                self.op(false, &[0xC7], 0, Rm::M(m), &[]);
                self.imm32(imm);
            }
            Size::W => {
                self.code.push(0x66);
                self.op(false, &[0xC7], 0, Rm::M(m), &[]);
                self.code.extend_from_slice(&(imm as i16).to_le_bytes());
            }
            Size::B => {
                self.op(false, &[0xC6], 0, Rm::M(m), &[]);
                self.code.push(imm as u8);
            }
        }
        self.note(start, || {
            format!("mov {} {}, {}", size.ptr(), m.text(), imm)
        });
    }

    /// `d := value` in the shortest move, flags untouched: `mov d32, imm32` (zero-extending)
    /// below 2^32, `mov d, simm32` for a negative 32-bit value, else `movabs`.
    pub fn mov_imm(&mut self, d: Reg, value: u64) {
        if value <= u64::from(u32::MAX) {
            let start = self.pos();
            if d.0 >= 8 {
                self.code.push(0x41);
            }
            self.code.push(0xB8 | (d.0 & 7));
            self.imm32(value as u32 as i32);
            self.note(start, || format!("mov {}, {}", name(d, Size::D), value));
        } else if i32::try_from(value as i64).is_ok() {
            let start = self.pos();
            self.op(true, &[0xC7], 0, Rm::R(d), &[]);
            self.imm32(value as i64 as i32);
            self.note(start, || {
                format!("mov {}, {}", name(d, Size::Q), value as i64)
            });
        } else {
            self.movabs(d, value);
        }
    }

    /// `movabs d, value`: always the ten-byte form (a fixed length).
    pub fn movabs(&mut self, d: Reg, value: u64) {
        let start = self.pos();
        self.code.push(0x48 | (d.0 >> 3));
        self.code.push(0xB8 | (d.0 & 7));
        self.code.extend_from_slice(&value.to_le_bytes());
        self.note(start, || {
            format!("movabs {}, {:#x}", name(d, Size::Q), value)
        });
    }

    /// `lea d, m`.
    pub fn lea(&mut self, d: Reg, m: Mem) {
        let start = self.pos();
        self.op(true, &[0x8D], d.0, Rm::M(m), &[]);
        self.note(start, || format!("lea {}, {}", name(d, Size::Q), m.text()));
    }

    /// `lea d, [rip + l]`: the address of a label in the same code.
    pub fn lea_label(&mut self, d: Reg, l: Label) {
        let start = self.pos();
        self.op(true, &[0x8D], d.0, Rm::Rip(l), &[]);
        self.note(start, || {
            format!("lea {}, [rip + L{}]", name(d, Size::Q), l.0)
        });
    }

    // ---- arithmetic ----

    /// `op d, s` at 64 or 32 bits.
    pub fn alu(&mut self, op: Alu, size: Size, d: Reg, s: Reg) {
        assert!(matches!(size, Size::Q | Size::D));
        let start = self.pos();
        let opcode = op.digit() * 8 + 1;
        self.op(size == Size::Q, &[opcode], s.0, Rm::R(d), &[]);
        self.note(start, || {
            format!("{} {}, {}", op.mnemonic(), name(d, size), name(s, size))
        });
    }

    /// `op d, imm` at 64 or 32 bits (sign-extended at 64): the 8-bit form where it fits, else
    /// `rax`'s own opcode, else the 32-bit form.
    pub fn alu_imm(&mut self, op: Alu, size: Size, d: Reg, imm: i32) {
        assert!(matches!(size, Size::Q | Size::D));
        let start = self.pos();
        let w = size == Size::Q;
        if fits_i8(i64::from(imm)) {
            self.op(w, &[0x83], op.digit(), Rm::R(d), &[]);
            self.code.push(imm as i8 as u8);
        } else if d == RAX {
            if w {
                self.code.push(0x48);
            }
            self.code.push(op.digit() * 8 + 5);
            self.imm32(imm);
        } else {
            self.op(w, &[0x81], op.digit(), Rm::R(d), &[]);
            self.imm32(imm);
        }
        self.note(start, || {
            format!("{} {}, {}", op.mnemonic(), name(d, size), imm)
        });
    }

    /// `op d, size ptr m` at 64 or 32 bits.
    pub fn alu_load(&mut self, op: Alu, size: Size, d: Reg, m: Mem) {
        assert!(matches!(size, Size::Q | Size::D));
        let start = self.pos();
        let opcode = op.digit() * 8 + 3;
        self.op(size == Size::Q, &[opcode], d.0, Rm::M(m), &[]);
        self.note(start, || {
            format!(
                "{} {}, {} {}",
                op.mnemonic(),
                name(d, size),
                size.ptr(),
                m.text()
            )
        });
    }

    /// `op size ptr m, imm` at 64, 32 or 8 bits.
    pub fn alu_mem_imm(&mut self, op: Alu, size: Size, m: Mem, imm: i32) {
        let start = self.pos();
        match size {
            Size::B => {
                self.op(false, &[0x80], op.digit(), Rm::M(m), &[]);
                self.code.push(imm as u8);
            }
            Size::Q | Size::D => {
                let w = size == Size::Q;
                if fits_i8(i64::from(imm)) {
                    self.op(w, &[0x83], op.digit(), Rm::M(m), &[]);
                    self.code.push(imm as i8 as u8);
                } else {
                    self.op(w, &[0x81], op.digit(), Rm::M(m), &[]);
                    self.imm32(imm);
                }
            }
            Size::W => unreachable!("no 16-bit arithmetic"),
        }
        self.note(start, || {
            format!("{} {} {}, {}", op.mnemonic(), size.ptr(), m.text(), imm)
        });
    }

    /// `test a, b` at 64 or 32 bits.
    pub fn test(&mut self, size: Size, a: Reg, b: Reg) {
        assert!(matches!(size, Size::Q | Size::D));
        let start = self.pos();
        self.op(size == Size::Q, &[0x85], b.0, Rm::R(a), &[]);
        self.note(start, || {
            format!("test {}, {}", name(a, size), name(b, size))
        });
    }

    /// `test r, imm` at 64, 32 or 8 bits (`rax`'s own opcode where it is `r`).
    pub fn test_imm(&mut self, size: Size, r: Reg, imm: i32) {
        let start = self.pos();
        match size {
            Size::B => {
                if r == RAX {
                    self.code.push(0xA8);
                } else {
                    self.op(false, &[0xF6], 0, Rm::R(r), &[r]);
                }
                self.code.push(imm as u8);
            }
            Size::Q | Size::D => {
                let w = size == Size::Q;
                if r == RAX {
                    if w {
                        self.code.push(0x48);
                    }
                    self.code.push(0xA9);
                } else {
                    self.op(w, &[0xF7], 0, Rm::R(r), &[]);
                }
                self.imm32(imm);
            }
            Size::W => unreachable!("no 16-bit test"),
        }
        self.note(start, || format!("test {}, {}", name(r, size), imm));
    }

    /// `op d, n` (64 bits): `D1` for a shift by one, else `C1`.
    pub fn shift(&mut self, op: Shift, d: Reg, n: u8) {
        assert!(n > 0 && n < 64);
        let start = self.pos();
        if n == 1 {
            self.op(true, &[0xD1], op.digit(), Rm::R(d), &[]);
        } else {
            self.op(true, &[0xC1], op.digit(), Rm::R(d), &[]);
            self.code.push(n);
        }
        self.note(start, || {
            format!("{} {}, {}", op.mnemonic(), name(d, Size::Q), n)
        });
    }

    // ---- Floats ----

    /// `movq d, s`: the bits.
    pub fn movq_to_xmm(&mut self, d: Xmm, s: Reg) {
        let start = self.pos();
        self.code.push(0x66);
        self.op(true, &[0x0F, 0x6E], d.0, Rm::R(s), &[]);
        self.note(start, || format!("movq xmm{}, {}", d.0, name(s, Size::Q)));
    }

    /// `movq d, s`: the bits.
    pub fn movq_from_xmm(&mut self, d: Reg, s: Xmm) {
        let start = self.pos();
        self.code.push(0x66);
        self.op(true, &[0x0F, 0x7E], s.0, Rm::R(d), &[]);
        self.note(start, || format!("movq {}, xmm{}", name(d, Size::Q), s.0));
    }

    /// `cvtsi2sd d, s` (64 bits): the Float nearest to the integer, of two the even one.
    pub fn cvtsi2sd(&mut self, d: Xmm, s: Reg) {
        let start = self.pos();
        self.code.push(0xF2);
        self.op(true, &[0x0F, 0x2A], d.0, Rm::R(s), &[]);
        self.note(start, || {
            format!("cvtsi2sd xmm{}, {}", d.0, name(s, Size::Q))
        });
    }

    /// `addsd`, `mulsd`, `subsd` or `divsd d, s`.
    pub fn float_op(&mut self, op: FloatOp, d: Xmm, s: Xmm) {
        let start = self.pos();
        self.code.push(0xF2);
        self.op(false, &[0x0F, op as u8], d.0, Rm::R(Reg(s.0)), &[]);
        self.note(start, || {
            format!("{} xmm{}, xmm{}", op.mnemonic(), d.0, s.0)
        });
    }

    /// `ucomisd a, b`: the flags of an unsigned comparison.
    pub fn ucomisd(&mut self, a: Xmm, b: Xmm) {
        let start = self.pos();
        self.code.push(0x66);
        self.op(false, &[0x0F, 0x2E], a.0, Rm::R(Reg(b.0)), &[]);
        self.note(start, || format!("ucomisd xmm{}, xmm{}", a.0, b.0));
    }

    /// `imul d, s` (64 bits; OF on a signed overflow).
    pub fn imul(&mut self, d: Reg, s: Reg) {
        let start = self.pos();
        self.op(true, &[0x0F, 0xAF], d.0, Rm::R(s), &[]);
        self.note(start, || {
            format!("imul {}, {}", name(d, Size::Q), name(s, Size::Q))
        });
    }

    /// `imul d, s, imm` (64 bits).
    pub fn imul_imm(&mut self, d: Reg, s: Reg, imm: i32) {
        let start = self.pos();
        if fits_i8(i64::from(imm)) {
            self.op(true, &[0x6B], d.0, Rm::R(s), &[]);
            self.code.push(imm as i8 as u8);
        } else {
            self.op(true, &[0x69], d.0, Rm::R(s), &[]);
            self.imm32(imm);
        }
        self.note(start, || {
            format!("imul {}, {}, {}", name(d, Size::Q), name(s, Size::Q), imm)
        });
    }

    /// `cqo`: `rdx:rax` the sign extension of `rax`.
    pub fn cqo(&mut self) {
        let start = self.pos();
        self.code.extend_from_slice(&[0x48, 0x99]);
        self.note(start, || "cqo".to_string());
    }

    /// `idiv s` (64 bits): `rax` the quotient of `rdx:rax` by `s`, truncated, `rdx` the
    /// remainder.
    pub fn idiv(&mut self, s: Reg) {
        let start = self.pos();
        self.op(true, &[0xF7], 7, Rm::R(s), &[]);
        self.note(start, || format!("idiv {}", name(s, Size::Q)));
    }

    /// `bt base, bit` (64 bits): CF the bit of `base` that `bit` modulo 64 names.
    pub fn bt(&mut self, base: Reg, bit: Reg) {
        let start = self.pos();
        self.op(true, &[0x0F, 0xA3], bit.0, Rm::R(base), &[]);
        self.note(start, || {
            format!("bt {}, {}", name(base, Size::Q), name(bit, Size::Q))
        });
    }

    /// `bt base, n` (64 bits).
    pub fn bt_imm(&mut self, base: Reg, n: u8) {
        assert!(n < 64);
        let start = self.pos();
        self.op(true, &[0x0F, 0xBA], 4, Rm::R(base), &[]);
        self.code.push(n);
        self.note(start, || format!("bt {}, {}", name(base, Size::Q), n));
    }

    /// `cmovcc d, qword ptr m`.
    pub fn cmov_load(&mut self, c: Cond, d: Reg, m: Mem) {
        let start = self.pos();
        self.op(true, &[0x0F, 0x40 | c as u8], d.0, Rm::M(m), &[]);
        self.note(start, || {
            format!(
                "cmov{} {}, qword ptr {}",
                c.suffix(),
                name(d, Size::Q),
                m.text()
            )
        });
    }

    // ---- branches ----

    /// `jmp l` (rel32).
    pub fn jmp(&mut self, l: Label) {
        let start = self.pos();
        self.code.push(0xE9);
        self.fixups.push((self.pos(), l));
        self.code.extend_from_slice(&[0; 4]);
        self.note(start, || format!("{{disp32}} jmp L{}", l.0));
    }

    /// `jcc l` (rel32).
    pub fn jcc(&mut self, c: Cond, l: Label) {
        let start = self.pos();
        self.code.extend_from_slice(&[0x0F, 0x80 | c as u8]);
        self.fixups.push((self.pos(), l));
        self.code.extend_from_slice(&[0; 4]);
        self.note(start, || format!("{{disp32}} j{} L{}", c.suffix(), l.0));
    }

    /// `jmp r`.
    pub fn jmp_reg(&mut self, r: Reg) {
        let start = self.pos();
        self.op(false, &[0xFF], 4, Rm::R(r), &[]);
        self.note(start, || format!("jmp {}", name(r, Size::Q)));
    }

    /// `jmp qword ptr m`.
    pub fn jmp_mem(&mut self, m: Mem) {
        let start = self.pos();
        self.op(false, &[0xFF], 4, Rm::M(m), &[]);
        self.note(start, || format!("jmp qword ptr {}", m.text()));
    }

    /// `call r`.
    pub fn call_reg(&mut self, r: Reg) {
        let start = self.pos();
        self.op(false, &[0xFF], 2, Rm::R(r), &[]);
        self.note(start, || format!("call {}", name(r, Size::Q)));
    }

    /// `ret`.
    pub fn ret(&mut self) {
        let start = self.pos();
        self.code.push(0xC3);
        self.note(start, || "ret".to_string());
    }

    /// `push r`.
    pub fn push(&mut self, r: Reg) {
        let start = self.pos();
        if r.0 >= 8 {
            self.code.push(0x41);
        }
        self.code.push(0x50 | (r.0 & 7));
        self.note(start, || format!("push {}", name(r, Size::Q)));
    }

    /// `pop r`.
    pub fn pop(&mut self, r: Reg) {
        let start = self.pos();
        if r.0 >= 8 {
            self.code.push(0x41);
        }
        self.code.push(0x58 | (r.0 & 7));
        self.note(start, || format!("pop {}", name(r, Size::Q)));
    }

    /// `cpuid`: a serialising instruction (ADR-036 B.6 on x86-64); clobbers `eax`, `ebx`, `ecx`
    /// and `edx`.
    pub fn cpuid(&mut self) {
        let start = self.pos();
        self.code.extend_from_slice(&[0x0F, 0xA2]);
        self.note(start, || "cpuid".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// One golden encoding: `f` emits exactly one instruction whose bytes are `bytes` (hex, space
    /// separated), the encoding of the Intel-syntax `text` (`tools/x64_golden_check.py` assembles
    /// every `text` of this test with the system's assembler, where one is installed, and
    /// compares), and whose listing says `text`.
    fn g(text: &str, bytes: &str, f: impl FnOnce(&mut Asm)) {
        let mut a = Asm::with_listing();
        f(&mut a);
        a.finish().unwrap();
        assert_eq!(hex(&a.code), bytes, "{text}");
        let lines: Vec<&Line> = a
            .listing()
            .unwrap()
            .iter()
            .filter(|l| matches!(l, Line::Ins(..)))
            .collect();
        assert_eq!(lines.len(), 1, "{text}: one instruction");
        let Line::Ins(0, said) = lines[0] else {
            panic!("{text}: at 0")
        };
        // A label's name in the listing is the test's external symbol `ext`.
        assert_eq!(said.replace("L0", "ext"), text, "the listing's text");
    }

    /// The golden encodings: each form's bytes as LLVM's assembler encodes the same text
    /// (`clang --target=x86_64-pc-windows-msvc`, read on 2026-12-04), with the addressing cases
    /// the forms meet: `rsp` and `r12` as a base (a SIB byte), `rbp` and `r13` with no
    /// displacement (a zero `disp8`), the `disp8` and `disp32` boundary, an index, the REX bits,
    /// `sil` and `dil` as bytes, `rax`'s own opcodes. A branch's label is an external symbol for
    /// the assembler, whose rel32 it leaves 0, as a label bound right after the branch does.
    #[test]
    fn golden_encodings() {
        let m = Mem::at;
        g("mov rax, rcx", "48 89 c8", |a| a.mov(RAX, RCX));
        g("mov r15, rbp", "49 89 ef", |a| a.mov(R15, RBP));
        g("mov rbx, r10", "4c 89 d3", |a| a.mov(RBX, R10));
        g("mov rax, qword ptr [rbx + 16]", "48 8b 43 10", |a| {
            a.load(Size::Q, RAX, m(RBX, 16))
        });
        g("mov r10, qword ptr [r13]", "4d 8b 55 00", |a| {
            a.load(Size::Q, R10, m(R13, 0))
        });
        g("mov r10, qword ptr [r12 + 8]", "4d 8b 54 24 08", |a| {
            a.load(Size::Q, R10, m(R12, 8))
        });
        g("mov rax, qword ptr [rsp + 48]", "48 8b 44 24 30", |a| {
            a.load(Size::Q, RAX, m(RSP, 48))
        });
        g("mov rcx, qword ptr [rbp]", "48 8b 4d 00", |a| {
            a.load(Size::Q, RCX, m(RBP, 0))
        });
        g("mov rax, qword ptr [r14 - 8]", "49 8b 46 f8", |a| {
            a.load(Size::Q, RAX, m(R14, -8))
        });
        g("mov rax, qword ptr [r14 - 128]", "49 8b 46 80", |a| {
            a.load(Size::Q, RAX, m(R14, -128))
        });
        g(
            "mov rax, qword ptr [r14 - 136]",
            "49 8b 86 78 ff ff ff",
            |a| a.load(Size::Q, RAX, m(R14, -136)),
        );
        g("mov rdx, qword ptr [rbx + 127]", "48 8b 53 7f", |a| {
            a.load(Size::Q, RDX, m(RBX, 127))
        });
        g(
            "mov rdx, qword ptr [rbx + 128]",
            "48 8b 93 80 00 00 00",
            |a| a.load(Size::Q, RDX, m(RBX, 128)),
        );
        g("mov r9, qword ptr [rax]", "4c 8b 08", |a| {
            a.load(Size::Q, R9, m(RAX, 0))
        });
        g(
            "mov r10d, dword ptr [r15 + 132]",
            "45 8b 97 84 00 00 00",
            |a| a.load(Size::D, R10, m(R15, 132)),
        );
        g("mov eax, dword ptr [rcx]", "8b 01", |a| {
            a.load(Size::D, RAX, m(RCX, 0))
        });
        g("movzx eax, word ptr [rcx + 24]", "0f b7 41 18", |a| {
            a.load(Size::W, RAX, m(RCX, 24))
        });
        g(
            "movzx r9d, byte ptr [r15 + 138]",
            "45 0f b6 8f 8a 00 00 00",
            |a| a.load(Size::B, R9, m(R15, 138)),
        );
        g("mov rax, qword ptr [r12 + r11*8]", "4b 8b 04 dc", |a| {
            a.load(Size::Q, RAX, Mem::idx(R12, R11, 3, 0))
        });
        g("mov r8d, dword ptr [rdx + rcx*4]", "44 8b 04 8a", |a| {
            a.load(Size::D, R8, Mem::idx(RDX, RCX, 2, 0))
        });
        g(
            "mov rax, qword ptr [r13 + r12*8 + 16]",
            "4b 8b 44 e5 10",
            |a| a.load(Size::Q, RAX, Mem::idx(R13, R12, 3, 16)),
        );
        g("mov qword ptr [rbx + 16], rax", "48 89 43 10", |a| {
            a.store(Size::Q, m(RBX, 16), RAX)
        });
        g("mov qword ptr [r14], rdx", "49 89 16", |a| {
            a.store(Size::Q, m(R14, 0), RDX)
        });
        g("mov qword ptr [r12 + r9*8], rax", "4b 89 04 cc", |a| {
            a.store(Size::Q, Mem::idx(R12, R9, 3, 0), RAX)
        });
        g(
            "mov dword ptr [r15 + 128], eax",
            "41 89 87 80 00 00 00",
            |a| a.store(Size::D, m(R15, 128), RAX),
        );
        g("mov byte ptr [rbp + 1], sil", "40 88 75 01", |a| {
            a.store(Size::B, m(RBP, 1), RSI)
        });
        g("mov byte ptr [rbp + 1], al", "88 45 01", |a| {
            a.store(Size::B, m(RBP, 1), RAX)
        });
        g(
            "mov qword ptr [rbp + 8], 0",
            "48 c7 45 08 00 00 00 00",
            |a| a.store_imm(Size::Q, m(RBP, 8), 0),
        );
        g(
            "mov dword ptr [r15 + 128], 5",
            "41 c7 87 80 00 00 00 05 00 00 00",
            |a| a.store_imm(Size::D, m(R15, 128), 5),
        );
        g(
            "mov dword ptr [rbp + 136], -1",
            "c7 85 88 00 00 00 ff ff ff ff",
            |a| a.store_imm(Size::D, m(RBP, 136), -1),
        );
        g("mov byte ptr [rbp], 0", "c6 45 00 00", |a| {
            a.store_imm(Size::B, m(RBP, 0), 0)
        });
        g("mov eax, 42", "b8 2a 00 00 00", |a| a.mov_imm(RAX, 42));
        g("mov r9d, 0", "41 b9 00 00 00 00", |a| a.mov_imm(R9, 0));
        g("mov eax, 4294967295", "b8 ff ff ff ff", |a| {
            a.mov_imm(RAX, u64::from(u32::MAX))
        });
        g("mov rax, -1", "48 c7 c0 ff ff ff ff", |a| {
            a.mov_imm(RAX, u64::MAX)
        });
        g("mov r11, -2", "49 c7 c3 fe ff ff ff", |a| {
            a.mov_imm(R11, (-2i64) as u64)
        });
        g(
            "movabs rax, 0x123456789",
            "48 b8 89 67 45 23 01 00 00 00",
            |a| a.mov_imm(RAX, 0x1_2345_6789),
        );
        g(
            "movabs r10, 0x7f1234567000",
            "49 ba 00 70 56 34 12 7f 00 00",
            |a| a.movabs(R10, 0x7F12_3456_7000),
        );
        g("lea r14, [r12 + r11*8]", "4f 8d 34 dc", |a| {
            a.lea(R14, Mem::idx(R12, R11, 3, 0))
        });
        g("lea rsi, [r14 - 16]", "49 8d 76 f0", |a| {
            a.lea(RSI, m(R14, -16))
        });
        g("lea rcx, [rsp + 48]", "48 8d 4c 24 30", |a| {
            a.lea(RCX, m(RSP, 48))
        });
        g("lea r9, [r8 + r8*1 + 1]", "4f 8d 4c 00 01", |a| {
            a.lea(R9, Mem::idx(R8, R8, 0, 1))
        });
        g("lea r11, [rip + ext]", "4c 8d 1d 00 00 00 00", |a| {
            let l = a.label();
            a.lea_label(R11, l);
            a.bind(l);
        });
        g("add rax, rcx", "48 01 c8", |a| {
            a.alu(Alu::Add, Size::Q, RAX, RCX)
        });
        g("sub r11, r12", "4d 29 e3", |a| {
            a.alu(Alu::Sub, Size::Q, R11, R12)
        });
        g("and rdx, r8", "4c 21 c2", |a| {
            a.alu(Alu::And, Size::Q, RDX, R8)
        });
        g("or rax, rdx", "48 09 d0", |a| {
            a.alu(Alu::Or, Size::Q, RAX, RDX)
        });
        g("xor r11, r10", "4d 31 d3", |a| {
            a.alu(Alu::Xor, Size::Q, R11, R10)
        });
        g("cmp r8, r9", "4d 39 c8", |a| {
            a.alu(Alu::Cmp, Size::Q, R8, R9)
        });
        g("cmp edx, ecx", "39 ca", |a| {
            a.alu(Alu::Cmp, Size::D, RDX, RCX)
        });
        g("add rax, 1000", "48 05 e8 03 00 00", |a| {
            a.alu_imm(Alu::Add, Size::Q, RAX, 1000)
        });
        g("add rcx, 1000", "48 81 c1 e8 03 00 00", |a| {
            a.alu_imm(Alu::Add, Size::Q, RCX, 1000)
        });
        g("cmp rax, 1000", "48 3d e8 03 00 00", |a| {
            a.alu_imm(Alu::Cmp, Size::Q, RAX, 1000)
        });
        g("sub rdi, 5", "48 83 ef 05", |a| {
            a.alu_imm(Alu::Sub, Size::Q, RDI, 5)
        });
        g("sub r14, 8", "49 83 ee 08", |a| {
            a.alu_imm(Alu::Sub, Size::Q, R14, 8)
        });
        g("add rdi, -1", "48 83 c7 ff", |a| {
            a.alu_imm(Alu::Add, Size::Q, RDI, -1)
        });
        g("and r9, 7", "49 83 e1 07", |a| {
            a.alu_imm(Alu::And, Size::Q, R9, 7)
        });
        g("or rdx, 1", "48 83 ca 01", |a| {
            a.alu_imm(Alu::Or, Size::Q, RDX, 1)
        });
        g("cmp r9, 4", "49 83 f9 04", |a| {
            a.alu_imm(Alu::Cmp, Size::Q, R9, 4)
        });
        g("and edx, 16777215", "81 e2 ff ff ff 00", |a| {
            a.alu_imm(Alu::And, Size::D, RDX, 0xFF_FFFF)
        });
        g("or edx, -2147483648", "81 ca 00 00 00 80", |a| {
            a.alu_imm(Alu::Or, Size::D, RDX, i32::MIN)
        });
        g("cmp eax, 7", "83 f8 07", |a| {
            a.alu_imm(Alu::Cmp, Size::D, RAX, 7)
        });
        g(
            "cmp rcx, qword ptr [rbx + 160]",
            "48 3b 8b a0 00 00 00",
            |a| a.alu_load(Alu::Cmp, Size::Q, RCX, m(RBX, 160)),
        );
        g(
            "add rcx, qword ptr [rbx + 152]",
            "48 03 8b 98 00 00 00",
            |a| a.alu_load(Alu::Add, Size::Q, RCX, m(RBX, 152)),
        );
        g("sub rbp, qword ptr [rax]", "48 2b 28", |a| {
            a.alu_load(Alu::Sub, Size::Q, RBP, m(RAX, 0))
        });
        g("cmp edx, dword ptr [rcx]", "3b 11", |a| {
            a.alu_load(Alu::Cmp, Size::D, RDX, m(RCX, 0))
        });
        g("cmp dword ptr [r13], 0", "41 83 7d 00 00", |a| {
            a.alu_mem_imm(Alu::Cmp, Size::D, m(R13, 0), 0)
        });
        g("cmp byte ptr [r10], 0", "41 80 3a 00", |a| {
            a.alu_mem_imm(Alu::Cmp, Size::B, m(R10, 0), 0)
        });
        g(
            "cmp qword ptr [rbx + 216], 0",
            "48 83 bb d8 00 00 00 00",
            |a| a.alu_mem_imm(Alu::Cmp, Size::Q, m(RBX, 216), 0),
        );
        g("cmp qword ptr [rax], 1000", "48 81 38 e8 03 00 00", |a| {
            a.alu_mem_imm(Alu::Cmp, Size::Q, m(RAX, 0), 1000)
        });
        g("test rax, rax", "48 85 c0", |a| a.test(Size::Q, RAX, RAX));
        g("test r9d, r9d", "45 85 c9", |a| a.test(Size::D, R9, R9));
        g("test rax, 7", "48 a9 07 00 00 00", |a| {
            a.test_imm(Size::Q, RAX, 7)
        });
        g("test rdx, 32768", "48 f7 c2 00 80 00 00", |a| {
            a.test_imm(Size::Q, RDX, 1 << 15)
        });
        g("test al, 7", "a8 07", |a| a.test_imm(Size::B, RAX, 7));
        g("test cl, 1", "f6 c1 01", |a| a.test_imm(Size::B, RCX, 1));
        g("test sil, 7", "40 f6 c6 07", |a| {
            a.test_imm(Size::B, RSI, 7)
        });
        g("test r9b, 7", "41 f6 c1 07", |a| a.test_imm(Size::B, R9, 7));
        g("shl rax, 1", "48 d1 e0", |a| a.shift(Shift::Shl, RAX, 1));
        g("shl r11, 32", "49 c1 e3 20", |a| {
            a.shift(Shift::Shl, R11, 32)
        });
        g("shr r11, 3", "49 c1 eb 03", |a| a.shift(Shift::Shr, R11, 3));
        g("shr rdx, 42", "48 c1 ea 2a", |a| {
            a.shift(Shift::Shr, RDX, 42)
        });
        g("sar r8, 1", "49 d1 f8", |a| a.shift(Shift::Sar, R8, 1));
        g("sar rax, 63", "48 c1 f8 3f", |a| {
            a.shift(Shift::Sar, RAX, 63)
        });
        g("imul r8, r9", "4d 0f af c1", |a| a.imul(R8, R9));
        g("imul rbp, rdx, 160", "48 69 ea a0 00 00 00", |a| {
            a.imul_imm(RBP, RDX, 160)
        });
        g("imul rax, rcx, 16", "48 6b c1 10", |a| {
            a.imul_imm(RAX, RCX, 16)
        });
        g("cqo", "48 99", |a| a.cqo());
        g("idiv r10", "49 f7 fa", |a| a.idiv(R10));
        g("bt r9, r8", "4d 0f a3 c1", |a| a.bt(R9, R8));
        g("bt rdx, 35", "48 0f ba e2 23", |a| a.bt_imm(RDX, 35));
        g("cmovl r10, qword ptr [rbx + 48]", "4c 0f 4c 53 30", |a| {
            a.cmov_load(Cond::L, R10, m(RBX, 48))
        });
        g("cmove r10, qword ptr [rbx + 40]", "4c 0f 44 53 28", |a| {
            a.cmov_load(Cond::E, R10, m(RBX, 40))
        });
        g("{disp32} jmp ext", "e9 00 00 00 00", |a| {
            let l = a.label();
            a.jmp(l);
            a.bind(l);
        });
        g("{disp32} jne ext", "0f 85 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::Ne, l);
            a.bind(l);
        });
        g("{disp32} jo ext", "0f 80 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::O, l);
            a.bind(l);
        });
        g("{disp32} jbe ext", "0f 86 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::Be, l);
            a.bind(l);
        });
        g("{disp32} jg ext", "0f 8f 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::G, l);
            a.bind(l);
        });
        g("jmp r11", "41 ff e3", |a| a.jmp_reg(R11));
        g("jmp rax", "ff e0", |a| a.jmp_reg(RAX));
        g("jmp qword ptr [rcx + 16]", "ff 61 10", |a| {
            a.jmp_mem(m(RCX, 16))
        });
        g("call r10", "41 ff d2", |a| a.call_reg(R10));
        g("ret", "c3", |a| a.ret());
        g("push rbx", "53", |a| a.push(RBX));
        g("push r15", "41 57", |a| a.push(R15));
        g("pop rbp", "5d", |a| a.pop(RBP));
        g("pop r12", "41 5c", |a| a.pop(R12));
        g("cpuid", "0f a2", |a| a.cpuid());
        // ADR-037 C.3's predicate under `--low-latency` (slice WS-Y5; `compile_x64.rs`'s
        // `local_predicate`), each form with the predicate's operands — the context's fields at
        // their offsets, read on 2026-12-16 —, read from LLVM's assembler with the listing of the
        // golden methods compiled under the switch (`tools/x64_golden_check.py --listing`).
        g("mov r9, r8", "4d 89 c1", |a| a.mov(R9, R8));
        g("mov r9, rcx", "49 89 c9", |a| a.mov(R9, RCX));
        g(
            "sub r9, qword ptr [rbx + 488]",
            "4c 2b 8b e8 01 00 00",
            |a| a.alu_load(Alu::Sub, Size::Q, R9, m(RBX, 488)),
        );
        g("shr r9, 42", "49 c1 e9 2a", |a| a.shift(Shift::Shr, R9, 42));
        g("ror rax, 1", "48 d1 c8", |a| a.shift(Shift::Ror, RAX, 1));
        g("ror rax, 63", "48 c1 c8 3f", |a| {
            a.shift(Shift::Ror, RAX, 63)
        });
        g("movq xmm1, rax", "66 48 0f 6e c8", |a| {
            a.movq_to_xmm(Xmm(1), RAX)
        });
        g("movq rax, xmm0", "66 48 0f 7e c0", |a| {
            a.movq_from_xmm(RAX, Xmm(0))
        });
        g("cvtsi2sd xmm1, rax", "f2 48 0f 2a c8", |a| {
            a.cvtsi2sd(Xmm(1), RAX)
        });
        g("addsd xmm0, xmm1", "f2 0f 58 c1", |a| {
            a.float_op(FloatOp::Add, Xmm(0), Xmm(1))
        });
        g("subsd xmm0, xmm1", "f2 0f 5c c1", |a| {
            a.float_op(FloatOp::Sub, Xmm(0), Xmm(1))
        });
        g("mulsd xmm0, xmm1", "f2 0f 59 c1", |a| {
            a.float_op(FloatOp::Mul, Xmm(0), Xmm(1))
        });
        g("divsd xmm0, xmm1", "f2 0f 5e c1", |a| {
            a.float_op(FloatOp::Div, Xmm(0), Xmm(1))
        });
        g("ucomisd xmm0, xmm1", "66 0f 2e c1", |a| {
            a.ucomisd(Xmm(0), Xmm(1))
        });
        g(
            "mov r10, qword ptr [rbx + 152]",
            "4c 8b 93 98 00 00 00",
            |a| a.load(Size::Q, R10, m(RBX, 152)),
        );
        g("cmp r9, qword ptr [r10]", "4d 3b 0a", |a| {
            a.alu_load(Alu::Cmp, Size::Q, R9, m(R10, 0))
        });
        g("mov r10, qword ptr [r10 + r9*8]", "4f 8b 14 ca", |a| {
            a.load(Size::Q, R10, Mem::idx(R10, R9, 3, 0))
        });
        g(
            "cmp r10, qword ptr [rbx + 504]",
            "4c 3b 93 f8 01 00 00",
            |a| a.alu_load(Alu::Cmp, Size::Q, R10, m(RBX, 504)),
        );
        g("{disp32} jae ext", "0f 83 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::Ae, l);
            a.bind(l);
        });
        // Its LX entry and the holder's escaped bit (slice WS-Y4): `local_escaped` at 512, the
        // context's last field, after `running_domain`.
        g(
            "xor r10, qword ptr [rbx + 504]",
            "4c 33 93 f8 01 00 00",
            |a| a.alu_load(Alu::Xor, Size::Q, R10, m(RBX, 504)),
        );
        g("cmp r10, 1073741824", "49 81 fa 00 00 00 40", |a| {
            a.alu_imm(Alu::Cmp, Size::Q, R10, 1 << 30)
        });
        g("shr r9, 10", "49 c1 e9 0a", |a| a.shift(Shift::Shr, R9, 10));
        g("shr r9, 4", "49 c1 e9 04", |a| a.shift(Shift::Shr, R9, 4));
        g(
            "mov r10, qword ptr [rbx + 512]",
            "4c 8b 93 00 02 00 00",
            |a| a.load(Size::Q, R10, m(RBX, 512)),
        );
        g("bt r10, r9", "4d 0f a3 ca", |a| a.bt(R10, R9));
        g("{disp32} je ext", "0f 84 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::E, l);
            a.bind(l);
        });
        g("{disp32} jb ext", "0f 82 00 00 00 00", |a| {
            let l = a.label();
            a.jcc(Cond::B, l);
            a.bind(l);
        });
    }

    #[test]
    fn branches_resolve_forward_and_backward() {
        let mut a = Asm::new();
        let back = a.label();
        a.bind(back);
        let fwd = a.label();
        a.jcc(Cond::Ne, fwd); // 6 bytes, then 5
        a.jmp(back);
        a.bind(fwd);
        a.jmp(back);
        a.finish().unwrap();
        // jne +5 (over the jmp); jmp -11 (to 0 from 11); jmp -16 (to 0 from 16).
        assert_eq!(&a.code[0..6], &[0x0F, 0x85, 5, 0, 0, 0]);
        assert_eq!(&a.code[6..11], &[0xE9, 0xF5, 0xFF, 0xFF, 0xFF]);
        assert_eq!(&a.code[11..16], &[0xE9, 0xF0, 0xFF, 0xFF, 0xFF]);
        let mut b = Asm::new();
        let never = b.label();
        b.jmp(never);
        assert!(b.finish().is_err(), "a label never bound");
    }
}
