//! A small arm64 encoder (ADR-036 A.2's G1, the administrator's decision D164 (1): hand-written
//! templates through an encoder in the repository), with labels and fixups: the instruction forms
//! the templates use, each tested against its golden encoding (`tests` below: the words the
//! architecture defines for the same assembly text, read from LLVM's assembler, and checked
//! against the system's disassembler by `tools/a64_golden_check.py` wherever one is installed) and,
//! on arm64, by running code built from them (the crate's tests). Ported from slice WS-J0C's
//! spike.

/// A general register `x0`–`x30`; 31 is `xzr` or `sp`, as the instruction reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R(pub u8);

/// The zero register (in the forms that read register 31 as zero).
pub const XZR: R = R(31);
/// The stack pointer (in the forms that read register 31 as `sp`).
pub const SP: R = R(31);

/// A condition code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Cond {
    Eq = 0,
    Ne = 1,
    Hs = 2,
    Lo = 3,
    Mi = 4,
    Pl = 5,
    Vs = 6,
    Vc = 7,
    Hi = 8,
    Ls = 9,
    Ge = 10,
    Lt = 11,
    Gt = 12,
    Le = 13,
}

impl Cond {
    /// The opposite condition.
    pub fn invert(self) -> Cond {
        use Cond::*;
        match self {
            Eq => Ne,
            Ne => Eq,
            Hs => Lo,
            Lo => Hs,
            Mi => Pl,
            Pl => Mi,
            Vs => Vc,
            Vc => Vs,
            Hi => Ls,
            Ls => Hi,
            Ge => Lt,
            Lt => Ge,
            Gt => Le,
            Le => Gt,
        }
    }
}

/// A register of a 64-bit Float: `d0` to `d31`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D(pub u8);

/// An operation on two Floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FloatOp {
    Mul = 0,
    Div = 1,
    Add = 2,
    Sub = 3,
}

/// A label: a position in the code bound once, branched to before or after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(pub u32);

#[derive(Clone, Copy, Debug)]
enum Fix {
    /// B, BL: imm26.
    B26,
    /// B.cond, CBZ, CBNZ: imm19 at bit 5.
    B19,
    /// TBZ, TBNZ: imm14 at bit 5.
    B14,
    /// ADR: 21 bits split.
    Adr,
}

/// The encoder: words of code, labels and their pending fixups.
#[derive(Default)]
pub struct Asm {
    /// The instructions emitted so far.
    pub code: Vec<u32>,
    labels: Vec<Option<u32>>,
    fixups: Vec<(u32, Label, Fix)>,
}

fn reg(r: R) -> u32 {
    debug_assert!(r.0 < 32);
    u32::from(r.0)
}

/// The bitmask-immediate encoding `(N, immr, imms)` of `value` for a 64-bit logical
/// instruction, `None` when `value` has none (all zeros, all ones, or no repeating rotated run).
pub fn bitmask_imm(value: u64) -> Option<(u32, u32, u32)> {
    if value == 0 || value == u64::MAX {
        return None;
    }
    // The element size: the smallest power of two whose pattern repeats.
    let mut size = 64u32;
    while size > 2 {
        let half = size / 2;
        let mask = (1u64 << half) - 1;
        if (value & mask) != ((value >> half) & mask) {
            break;
        }
        size = half;
    }
    let mask = if size == 64 {
        u64::MAX
    } else {
        (1u64 << size) - 1
    };
    let elem = value & mask;
    // Rotate the element right until it is a run of ones starting at bit 0.
    let ones = elem.count_ones();
    let run = if ones == 64 {
        u64::MAX
    } else {
        (1u64 << ones) - 1
    };
    let mut rotation = None;
    for r in 0..size {
        let rotated = if r == 0 {
            elem
        } else {
            ((elem >> r) | (elem << (size - r))) & mask
        };
        if rotated == run {
            rotation = Some(r);
            break;
        }
    }
    let r = rotation?;
    // immr is the right rotation that produces `elem` from the run: (size - r) % size.
    let immr = (size - r) % size;
    let n = u32::from(size == 64);
    // imms: the element size's prefix and ones - 1.
    let imms = match size {
        64 => ones - 1,
        32 => ones - 1,
        16 => 0b10_0000 | (ones - 1),
        8 => 0b11_0000 | (ones - 1),
        4 => 0b11_1000 | (ones - 1),
        2 => 0b11_1100 | (ones - 1),
        _ => return None,
    };
    Some((n, immr, imms & 0x3F))
}

impl Asm {
    /// An empty encoder.
    pub fn new() -> Asm {
        Asm::default()
    }

    /// The current position, in instructions.
    pub fn pos(&self) -> u32 {
        self.code.len() as u32
    }

    /// Emits one instruction word.
    pub fn emit(&mut self, word: u32) {
        self.code.push(word);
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
    }

    /// Whether `l` is bound.
    pub fn is_bound(&self, l: Label) -> bool {
        self.labels[l.0 as usize].is_some()
    }

    /// Where `l` was bound, in instructions.
    pub fn offset_of(&self, l: Label) -> Option<u32> {
        self.labels[l.0 as usize]
    }

    fn fixup(&mut self, l: Label, fix: Fix, word: u32) {
        self.fixups.push((self.pos(), l, fix));
        self.emit(word);
    }

    /// Resolves every fixup; `Err` names a label never bound or a branch out of range.
    pub fn finish(&mut self) -> Result<(), &'static str> {
        for &(at, l, fix) in &self.fixups {
            let target = self.labels[l.0 as usize].ok_or("a label never bound")?;
            let delta = i64::from(target) - i64::from(at);
            let word = &mut self.code[at as usize];
            match fix {
                Fix::B26 => {
                    if !(-(1 << 25)..(1 << 25)).contains(&delta) {
                        return Err("branch out of range");
                    }
                    *word |= (delta as u32) & 0x03FF_FFFF;
                }
                Fix::B19 => {
                    if !(-(1 << 18)..(1 << 18)).contains(&delta) {
                        return Err("conditional branch out of range");
                    }
                    *word |= ((delta as u32) & 0x7FFFF) << 5;
                }
                Fix::B14 => {
                    if !(-(1 << 13)..(1 << 13)).contains(&delta) {
                        return Err("test branch out of range");
                    }
                    *word |= ((delta as u32) & 0x3FFF) << 5;
                }
                Fix::Adr => {
                    let bytes = delta * 4;
                    if !(-(1 << 20)..(1 << 20)).contains(&bytes) {
                        return Err("adr out of range");
                    }
                    let b = bytes as u32;
                    *word |= ((b & 3) << 29) | (((b >> 2) & 0x7FFFF) << 5);
                }
            }
        }
        self.fixups.clear();
        Ok(())
    }

    /// The code as little-endian bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.code.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    // ---- moves and immediates ----

    /// `movz xd, #imm16, lsl #(16 * hw)`.
    pub fn movz(&mut self, d: R, imm16: u16, hw: u32) {
        self.emit(0xD280_0000 | (hw << 21) | (u32::from(imm16) << 5) | reg(d));
    }

    /// `movk xd, #imm16, lsl #(16 * hw)`.
    pub fn movk(&mut self, d: R, imm16: u16, hw: u32) {
        self.emit(0xF280_0000 | (hw << 21) | (u32::from(imm16) << 5) | reg(d));
    }

    /// `movn xd, #imm16, lsl #(16 * hw)`.
    pub fn movn(&mut self, d: R, imm16: u16, hw: u32) {
        self.emit(0x9280_0000 | (hw << 21) | (u32::from(imm16) << 5) | reg(d));
    }

    /// `xd := value`, in the fewest `movz`/`movn`/`movk` (or one `orr` of a bitmask immediate).
    pub fn mov_imm(&mut self, d: R, value: u64) {
        let halves: [u16; 4] = [
            value as u16,
            (value >> 16) as u16,
            (value >> 32) as u16,
            (value >> 48) as u16,
        ];
        let zeros = halves.iter().filter(|&&h| h == 0).count();
        let ones = halves.iter().filter(|&&h| h == 0xFFFF).count();
        if zeros == 4 {
            self.movz(d, 0, 0);
            return;
        }
        if ones > zeros {
            let mut first = true;
            for (hw, &h) in halves.iter().enumerate() {
                if h != 0xFFFF {
                    if first {
                        self.movn(d, !h, hw as u32);
                        first = false;
                    } else {
                        self.movk(d, h, hw as u32);
                    }
                }
            }
            if first {
                self.movn(d, 0, 0);
            }
            return;
        }
        let mut first = true;
        for (hw, &h) in halves.iter().enumerate() {
            if h != 0 {
                if first {
                    self.movz(d, h, hw as u32);
                    first = false;
                } else {
                    self.movk(d, h, hw as u32);
                }
            }
        }
    }

    /// `xd := value` in exactly four instructions (a patchable or position-independent length).
    pub fn mov_imm64_fixed(&mut self, d: R, value: u64) {
        self.movz(d, value as u16, 0);
        self.movk(d, (value >> 16) as u16, 1);
        self.movk(d, (value >> 32) as u16, 2);
        self.movk(d, (value >> 48) as u16, 3);
    }

    /// `mov xd, xm` (`orr xd, xzr, xm`).
    pub fn mov(&mut self, d: R, m: R) {
        self.emit(0xAA00_03E0 | (reg(m) << 16) | reg(d));
    }

    /// `mov xd, sp` / `mov sp, xn` (`add xd, xn, #0`).
    pub fn mov_sp(&mut self, d: R, n: R) {
        self.add_imm(d, n, 0);
    }

    // ---- arithmetic ----

    /// One instruction: imm below 4096, or a multiple of 4096 below 2^24.
    fn addsub_imm(&mut self, base: u32, d: R, n: R, imm: u32) {
        if imm < 4096 {
            self.emit(base | (imm << 10) | (reg(n) << 5) | reg(d));
        } else {
            assert!(
                imm & 0xFFF == 0 && imm < (1 << 24),
                "immediate {imm} not encodable"
            );
            self.emit(base | (1 << 22) | ((imm >> 12) << 10) | (reg(n) << 5) | reg(d));
        }
    }

    /// [`addsub_imm`](Self::addsub_imm) for any imm below 2^24, in two instructions where one does not
    /// hold it. Not for the forms that set the flags, which the second one would set again.
    fn addsub_wide(&mut self, base: u32, d: R, n: R, imm: u32) {
        let (high, low) = (imm & !0xFFF, imm & 0xFFF);
        if high == 0 || low == 0 {
            self.addsub_imm(base, d, n, imm);
        } else {
            self.addsub_imm(base, d, n, high);
            self.addsub_imm(base, d, d, low);
        }
    }

    /// `add xd, xn, #imm` (imm below 2^24; two instructions unless it is below 4096 or a multiple of
    /// it).
    pub fn add_imm(&mut self, d: R, n: R, imm: u32) {
        self.addsub_wide(0x9100_0000, d, n, imm);
    }

    /// `adds xd, xn, #imm`.
    pub fn adds_imm(&mut self, d: R, n: R, imm: u32) {
        self.addsub_imm(0xB100_0000, d, n, imm);
    }

    /// `sub xd, xn, #imm` (imm as [`add_imm`](Self::add_imm)'s).
    pub fn sub_imm(&mut self, d: R, n: R, imm: u32) {
        self.addsub_wide(0xD100_0000, d, n, imm);
    }

    /// `subs xd, xn, #imm`.
    pub fn subs_imm(&mut self, d: R, n: R, imm: u32) {
        self.addsub_imm(0xF100_0000, d, n, imm);
    }

    /// `cmp xn, #imm`.
    pub fn cmp_imm(&mut self, n: R, imm: u32) {
        self.subs_imm(XZR, n, imm);
    }

    /// `cmp wn, #imm` (32 bits).
    pub fn cmp_imm_w(&mut self, n: R, imm: u32) {
        assert!(imm < 4096);
        self.emit(0x7100_0000 | (imm << 10) | (reg(n) << 5) | 31);
    }

    /// `add xd, xn, xm, lsl #shift`.
    pub fn add_lsl(&mut self, d: R, n: R, m: R, shift: u32) {
        self.emit(0x8B00_0000 | (reg(m) << 16) | (shift << 10) | (reg(n) << 5) | reg(d));
    }

    /// `add xd, xn, xm`.
    pub fn add(&mut self, d: R, n: R, m: R) {
        self.add_lsl(d, n, m, 0);
    }

    /// `adds xd, xn, xm`.
    pub fn adds(&mut self, d: R, n: R, m: R) {
        self.emit(0xAB00_0000 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `sub xd, xn, xm, lsl #shift`.
    pub fn sub_lsl(&mut self, d: R, n: R, m: R, shift: u32) {
        self.emit(0xCB00_0000 | (reg(m) << 16) | (shift << 10) | (reg(n) << 5) | reg(d));
    }

    /// `sub xd, xn, xm`.
    pub fn sub(&mut self, d: R, n: R, m: R) {
        self.sub_lsl(d, n, m, 0);
    }

    /// `subs xd, xn, xm`.
    pub fn subs(&mut self, d: R, n: R, m: R) {
        self.emit(0xEB00_0000 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `cmp xn, xm`.
    pub fn cmp(&mut self, n: R, m: R) {
        self.subs(XZR, n, m);
    }

    /// `cmp xn, xm, lsl #shift`.
    pub fn cmp_lsl(&mut self, n: R, m: R, shift: u32) {
        self.emit(0xEB00_0000 | (reg(m) << 16) | (shift << 10) | (reg(n) << 5) | 31);
    }

    /// `cmp wn, wm` (32 bits).
    pub fn cmp_w(&mut self, n: R, m: R) {
        self.emit(0x6B00_0000 | (reg(m) << 16) | (reg(n) << 5) | 31);
    }

    /// `mul xd, xn, xm`.
    pub fn mul(&mut self, d: R, n: R, m: R) {
        self.emit(0x9B00_7C00 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `smulh xd, xn, xm`.
    pub fn smulh(&mut self, d: R, n: R, m: R) {
        self.emit(0x9B40_7C00 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `msub xd, xn, xm, xa` (`xa - xn * xm`).
    pub fn msub(&mut self, d: R, n: R, m: R, a: R) {
        self.emit(0x9B00_8000 | (reg(m) << 16) | (reg(a) << 10) | (reg(n) << 5) | reg(d));
    }

    /// `madd xd, xn, xm, xa`: `xa + xn * xm` (slice WS-J1b: a frame record's address).
    pub fn madd(&mut self, d: R, n: R, m: R, a: R) {
        self.emit(0x9B00_0000 | (reg(m) << 16) | (reg(a) << 10) | (reg(n) << 5) | reg(d));
    }

    /// `sdiv xd, xn, xm`.
    pub fn sdiv(&mut self, d: R, n: R, m: R) {
        self.emit(0x9AC0_0C00 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    // ---- logic and shifts ----

    /// `and xd, xn, xm`.
    pub fn and(&mut self, d: R, n: R, m: R) {
        self.emit(0x8A00_0000 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `eor xd, xn, xm`.
    pub fn eor(&mut self, d: R, n: R, m: R) {
        self.emit(0xCA00_0000 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `orr xd, xn, xm`.
    pub fn orr(&mut self, d: R, n: R, m: R) {
        self.emit(0xAA00_0000 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    fn logical_imm(&mut self, base: u32, d: R, n: R, value: u64) {
        let (nn, immr, imms) = bitmask_imm(value).expect("a bitmask immediate");
        self.emit(base | (nn << 22) | (immr << 16) | (imms << 10) | (reg(n) << 5) | reg(d));
    }

    /// `and xd, xn, #value` (a bitmask immediate).
    pub fn and_imm(&mut self, d: R, n: R, value: u64) {
        self.logical_imm(0x9200_0000, d, n, value);
    }

    /// `orr xd, xn, #value` (a bitmask immediate).
    pub fn orr_imm(&mut self, d: R, n: R, value: u64) {
        self.logical_imm(0xB200_0000, d, n, value);
    }

    /// `tst xn, #value` (`ands xzr, xn, #value`).
    pub fn tst_imm(&mut self, n: R, value: u64) {
        self.logical_imm(0xF200_0000, XZR, n, value);
    }

    /// `lsl xd, xn, #s`.
    pub fn lsl_imm(&mut self, d: R, n: R, s: u32) {
        assert!(s > 0 && s < 64);
        let immr = (64 - s) % 64;
        let imms = 63 - s;
        self.emit(0xD340_0000 | (immr << 16) | (imms << 10) | (reg(n) << 5) | reg(d));
    }

    /// `lsr xd, xn, #s`.
    pub fn lsr_imm(&mut self, d: R, n: R, s: u32) {
        assert!(s < 64);
        self.emit(0xD340_0000 | (s << 16) | (63 << 10) | (reg(n) << 5) | reg(d));
    }

    /// `asr xd, xn, #s`.
    pub fn asr_imm(&mut self, d: R, n: R, s: u32) {
        assert!(s < 64);
        self.emit(0x9340_0000 | (s << 16) | (63 << 10) | (reg(n) << 5) | reg(d));
    }

    /// `ubfx xd, xn, #lsb, #width`.
    pub fn ubfx(&mut self, d: R, n: R, lsb: u32, width: u32) {
        assert!(width > 0 && lsb + width <= 64);
        self.emit(0xD340_0000 | (lsb << 16) | ((lsb + width - 1) << 10) | (reg(n) << 5) | reg(d));
    }

    /// `lsrv xd, xn, xm`.
    pub fn lsrv(&mut self, d: R, n: R, m: R) {
        self.emit(0x9AC0_2400 | (reg(m) << 16) | (reg(n) << 5) | reg(d));
    }

    /// `ror xd, xn, #s` (`extr xd, xn, xn, #s`).
    pub fn ror_imm(&mut self, d: R, n: R, s: u32) {
        assert!(s < 64);
        self.emit(0x93C0_0000 | (reg(n) << 16) | (s << 10) | (reg(n) << 5) | reg(d));
    }

    // ---- Floats ----

    /// `fmov dd, xn`: the bits.
    pub fn fmov_to_d(&mut self, d: D, n: R) {
        self.emit(0x9E67_0000 | (reg(n) << 5) | u32::from(d.0));
    }

    /// `fmov xd, dn`: the bits.
    pub fn fmov_from_d(&mut self, d: R, n: D) {
        self.emit(0x9E66_0000 | (u32::from(n.0) << 5) | reg(d));
    }

    /// `scvtf dd, xn`: the Float nearest to the integer, of two the even one.
    pub fn scvtf(&mut self, d: D, n: R) {
        self.emit(0x9E62_0000 | (reg(n) << 5) | u32::from(d.0));
    }

    /// `fmul`, `fdiv`, `fadd` or `fsub dd, dn, dm`.
    pub fn float_op(&mut self, op: FloatOp, d: D, n: D, m: D) {
        let [d, n, m] = [d, n, m].map(|r| u32::from(r.0));
        self.emit(0x1E60_0800 | (m << 16) | ((op as u32) << 12) | (n << 5) | d);
    }

    /// `fcmp dn, dm`.
    pub fn fcmp(&mut self, n: D, m: D) {
        self.emit(0x1E60_2000 | (u32::from(m.0) << 16) | (u32::from(n.0) << 5));
    }

    /// `csel xd, xn, xm, cond`.
    pub fn csel(&mut self, d: R, n: R, m: R, c: Cond) {
        self.emit(0x9A80_0000 | (reg(m) << 16) | ((c as u32) << 12) | (reg(n) << 5) | reg(d));
    }

    /// `cset xd, cond`.
    pub fn cset(&mut self, d: R, c: Cond) {
        self.emit(0x9A9F_07E0 | ((c.invert() as u32) << 12) | reg(d));
    }

    // ---- loads and stores ----

    fn ldst_scaled(&mut self, base: u32, size_log2: u32, t: R, n: R, offset: u32) {
        let scale = 1u32 << size_log2;
        assert!(
            offset.is_multiple_of(scale) && offset / scale < 4096,
            "offset {offset} not encodable at size {scale}"
        );
        self.emit(base | ((offset / scale) << 10) | (reg(n) << 5) | reg(t));
    }

    /// `ldr xt, [xn, #offset]` (offset a multiple of 8 below 32 KiB).
    pub fn ldr(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0xF940_0000, 3, t, n, offset);
    }

    /// `str xt, [xn, #offset]`.
    pub fn str(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0xF900_0000, 3, t, n, offset);
    }

    /// `ldr wt, [xn, #offset]`.
    pub fn ldr_w(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0xB940_0000, 2, t, n, offset);
    }

    /// `str wt, [xn, #offset]`.
    pub fn str_w(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0xB900_0000, 2, t, n, offset);
    }

    /// `ldrh wt, [xn, #offset]`.
    pub fn ldrh(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0x7940_0000, 1, t, n, offset);
    }

    /// `strh wt, [xn, #offset]`.
    pub fn strh(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0x7900_0000, 1, t, n, offset);
    }

    /// `ldrb wt, [xn, #offset]`.
    pub fn ldrb(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0x3940_0000, 0, t, n, offset);
    }

    /// `strb wt, [xn, #offset]`.
    pub fn strb(&mut self, t: R, n: R, offset: u32) {
        self.ldst_scaled(0x3900_0000, 0, t, n, offset);
    }

    /// `ldur xt, [xn, #offset]` (offset in -256..256).
    pub fn ldur(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF840_0000 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `stur xt, [xn, #offset]`.
    pub fn stur(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF800_0000 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `ldr xt, [xn], #offset` (post-index).
    pub fn ldr_post(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF840_0400 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `ldr xt, [xn, #offset]!` (pre-index).
    pub fn ldr_pre(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF840_0C00 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `str xt, [xn], #offset` (post-index).
    pub fn str_post(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF800_0400 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `str xt, [xn, #offset]!` (pre-index).
    pub fn str_pre(&mut self, t: R, n: R, offset: i32) {
        assert!((-256..256).contains(&offset));
        self.emit(0xF800_0C00 | (((offset as u32) & 0x1FF) << 12) | (reg(n) << 5) | reg(t));
    }

    /// `ldr xt, [xn, xm, lsl #3]`.
    pub fn ldr_idx(&mut self, t: R, n: R, m: R) {
        self.emit(0xF860_7800 | (reg(m) << 16) | (reg(n) << 5) | reg(t));
    }

    /// `str xt, [xn, xm, lsl #3]`.
    pub fn str_idx(&mut self, t: R, n: R, m: R) {
        self.emit(0xF820_7800 | (reg(m) << 16) | (reg(n) << 5) | reg(t));
    }

    /// `ldr wt, [xn, xm, lsl #2]`.
    pub fn ldr_w_idx(&mut self, t: R, n: R, m: R) {
        self.emit(0xB860_7800 | (reg(m) << 16) | (reg(n) << 5) | reg(t));
    }

    /// `ldp xt1, xt2, [xn, #offset]`.
    pub fn ldp(&mut self, t1: R, t2: R, n: R, offset: i32) {
        assert!(offset % 8 == 0 && (-512..512).contains(&offset));
        let imm7 = ((offset / 8) as u32) & 0x7F;
        self.emit(0xA940_0000 | (imm7 << 15) | (reg(t2) << 10) | (reg(n) << 5) | reg(t1));
    }

    /// `stp xt1, xt2, [xn, #offset]`.
    pub fn stp(&mut self, t1: R, t2: R, n: R, offset: i32) {
        assert!(offset % 8 == 0 && (-512..512).contains(&offset));
        let imm7 = ((offset / 8) as u32) & 0x7F;
        self.emit(0xA900_0000 | (imm7 << 15) | (reg(t2) << 10) | (reg(n) << 5) | reg(t1));
    }

    /// `stp xt1, xt2, [xn, #offset]!` (pre-index).
    pub fn stp_pre(&mut self, t1: R, t2: R, n: R, offset: i32) {
        assert!(offset % 8 == 0 && (-512..512).contains(&offset));
        let imm7 = ((offset / 8) as u32) & 0x7F;
        self.emit(0xA980_0000 | (imm7 << 15) | (reg(t2) << 10) | (reg(n) << 5) | reg(t1));
    }

    /// `ldp xt1, xt2, [xn], #offset` (post-index).
    pub fn ldp_post(&mut self, t1: R, t2: R, n: R, offset: i32) {
        assert!(offset % 8 == 0 && (-512..512).contains(&offset));
        let imm7 = ((offset / 8) as u32) & 0x7F;
        self.emit(0xA8C0_0000 | (imm7 << 15) | (reg(t2) << 10) | (reg(n) << 5) | reg(t1));
    }

    // ---- branches ----

    /// `b l`.
    pub fn b(&mut self, l: Label) {
        self.fixup(l, Fix::B26, 0x1400_0000);
    }

    /// `b.cond l`.
    pub fn b_cond(&mut self, c: Cond, l: Label) {
        self.fixup(l, Fix::B19, 0x5400_0000 | c as u32);
    }

    /// `cbz xt, l`.
    pub fn cbz(&mut self, t: R, l: Label) {
        self.fixup(l, Fix::B19, 0xB400_0000 | reg(t));
    }

    /// `cbnz xt, l`.
    pub fn cbnz(&mut self, t: R, l: Label) {
        self.fixup(l, Fix::B19, 0xB500_0000 | reg(t));
    }

    /// `cbz wt, l`.
    pub fn cbz_w(&mut self, t: R, l: Label) {
        self.fixup(l, Fix::B19, 0x3400_0000 | reg(t));
    }

    /// `cbnz wt, l`.
    pub fn cbnz_w(&mut self, t: R, l: Label) {
        self.fixup(l, Fix::B19, 0x3500_0000 | reg(t));
    }

    /// `tbz xt, #bit, l`.
    pub fn tbz(&mut self, t: R, bit: u32, l: Label) {
        assert!(bit < 64);
        let word = 0x3600_0000 | ((bit >> 5) << 31) | ((bit & 31) << 19) | reg(t);
        self.fixup(l, Fix::B14, word);
    }

    /// `tbnz xt, #bit, l`.
    pub fn tbnz(&mut self, t: R, bit: u32, l: Label) {
        assert!(bit < 64);
        let word = 0x3700_0000 | ((bit >> 5) << 31) | ((bit & 31) << 19) | reg(t);
        self.fixup(l, Fix::B14, word);
    }

    /// `adr xd, l`.
    pub fn adr(&mut self, d: R, l: Label) {
        self.fixup(l, Fix::Adr, 0x1000_0000 | reg(d));
    }

    /// `br xn`.
    pub fn br(&mut self, n: R) {
        self.emit(0xD61F_0000 | (reg(n) << 5));
    }

    /// `blr xn`.
    pub fn blr(&mut self, n: R) {
        self.emit(0xD63F_0000 | (reg(n) << 5));
    }

    /// `ret`.
    pub fn ret(&mut self) {
        self.emit(0xD65F_03C0);
    }

    /// `ldar xt, [xn]`: a load-acquire (slice WS-J1b: the code-modification epoch an inline
    /// cache's hit compares, read as the interpreter's `Acquire` load reads it).
    pub fn ldar(&mut self, t: R, n: R) {
        self.emit(0xC8DF_FC00 | (reg(n) << 5) | reg(t));
    }

    /// `isb`: the instruction synchronisation barrier (ADR-036 B.6: before a worker's first jump
    /// into code of a generation it has not run).
    pub fn isb(&mut self) {
        self.emit(0xD503_3FDF);
    }

    /// `brk #imm`.
    pub fn brk(&mut self, imm: u16) {
        self.emit(0xD420_0000 | (u32::from(imm) << 5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(f: impl FnOnce(&mut Asm)) -> u32 {
        let mut a = Asm::new();
        f(&mut a);
        a.finish().unwrap();
        assert_eq!(a.code.len(), 1);
        a.code[0]
    }

    /// One golden encoding: `f` emits exactly one instruction whose word is `word`, the
    /// architecture's encoding of the assembly `text` (`tools/a64_golden_check.py` assembles every
    /// `text` of this test with the system's assembler, where one is installed, and compares).
    fn g(text: &str, word: u32, f: impl FnOnce(&mut Asm)) {
        assert_eq!(one(f), word, "{text}");
    }

    /// The golden encodings: each form's bytes as the architecture defines them (the values
    /// were read from LLVM's assembler output for the same text).
    #[test]
    fn golden_encodings() {
        let x = R;
        g("movz x0, #42", 0xD280_0540, |a| a.movz(x(0), 42, 0));
        g("movk x0, #0x1234, lsl #16", 0xF2A2_4680, |a| {
            a.movk(x(0), 0x1234, 1)
        });
        g("movn x0, #0", 0x9280_0000, |a| a.movn(x(0), 0, 0));
        g("mov x0, x1", 0xAA01_03E0, |a| a.mov(x(0), x(1)));
        g("mov x29, sp", 0x9100_03FD, |a| a.mov_sp(x(29), SP));
        g("ret", 0xD65F_03C0, |a| a.ret());
        g("add x0, x1, #1", 0x9100_0420, |a| a.add_imm(x(0), x(1), 1));
        g("add x0, x1, #1, lsl #12", 0x9140_0420, |a| {
            a.add_imm(x(0), x(1), 4096)
        });
        g("adds x0, x1, #1", 0xB100_0420, |a| {
            a.adds_imm(x(0), x(1), 1)
        });
        g("sub sp, sp, #16", 0xD100_43FF, |a| a.sub_imm(SP, SP, 16));
        g("subs x26, x26, #5", 0xF100_175A, |a| {
            a.subs_imm(x(26), x(26), 5)
        });
        g("cmp x1, #3", 0xF100_0C3F, |a| a.cmp_imm(x(1), 3));
        g("cmp w1, #2", 0x7100_083F, |a| a.cmp_imm_w(x(1), 2));
        g("add x0, x1, x2", 0x8B02_0020, |a| a.add(x(0), x(1), x(2)));
        g("add x0, x1, x2, lsl #3", 0x8B02_0C20, |a| {
            a.add_lsl(x(0), x(1), x(2), 3)
        });
        g("adds x0, x1, x2", 0xAB02_0020, |a| a.adds(x(0), x(1), x(2)));
        g("sub x0, x1, x2", 0xCB02_0020, |a| a.sub(x(0), x(1), x(2)));
        g("sub x0, x1, x2, lsl #3", 0xCB02_0C20, |a| {
            a.sub_lsl(x(0), x(1), x(2), 3)
        });
        g("subs x0, x1, x2", 0xEB02_0020, |a| a.subs(x(0), x(1), x(2)));
        g("cmp x0, x1", 0xEB01_001F, |a| a.cmp(x(0), x(1)));
        g("cmp x1, x2, lsl #3", 0xEB02_0C3F, |a| {
            a.cmp_lsl(x(1), x(2), 3)
        });
        g("cmp w5, w1", 0x6B01_00BF, |a| a.cmp_w(x(5), x(1)));
        g("mul x0, x1, x2", 0x9B02_7C20, |a| a.mul(x(0), x(1), x(2)));
        g("smulh x0, x1, x2", 0x9B42_7C20, |a| {
            a.smulh(x(0), x(1), x(2))
        });
        g("msub x0, x1, x2, x3", 0x9B02_8C20, |a| {
            a.msub(x(0), x(1), x(2), x(3))
        });
        g("sdiv x0, x1, x2", 0x9AC2_0C20, |a| a.sdiv(x(0), x(1), x(2)));
        g("and x0, x1, x2", 0x8A02_0020, |a| a.and(x(0), x(1), x(2)));
        g("eor x0, x1, x2", 0xCA02_0020, |a| a.eor(x(0), x(1), x(2)));
        g("orr x0, x1, x2", 0xAA02_0020, |a| a.orr(x(0), x(1), x(2)));
        g("and x0, x1, #0x7", 0x9240_0820, |a| {
            a.and_imm(x(0), x(1), 7)
        });
        g("and x0, x1, #0x3ffffffffff", 0x9240_A420, |a| {
            a.and_imm(x(0), x(1), (1 << 42) - 1)
        });
        g("orr x0, x0, #0x1", 0xB240_0000, |a| {
            a.orr_imm(x(0), x(0), 1)
        });
        g("tst x0, #0x7", 0xF240_081F, |a| a.tst_imm(x(0), 7));
        g("tst x2, #0x8000", 0xF271_005F, |a| a.tst_imm(x(2), 1 << 15));
        g("lsl x0, x1, #1", 0xD37F_F820, |a| a.lsl_imm(x(0), x(1), 1));
        g("lsr x0, x1, #42", 0xD36A_FC20, |a| {
            a.lsr_imm(x(0), x(1), 42)
        });
        g("asr x0, x1, #1", 0x9341_FC20, |a| a.asr_imm(x(0), x(1), 1));
        g("ror x3, x4, #63", 0x93C4_FC83, |a| {
            a.ror_imm(x(3), x(4), 63)
        });
        g("fmov d1, x3", 0x9E67_0061, |a| a.fmov_to_d(D(1), x(3)));
        g("fmov x3, d1", 0x9E66_0023, |a| a.fmov_from_d(x(3), D(1)));
        g("scvtf d1, x3", 0x9E62_0061, |a| a.scvtf(D(1), x(3)));
        g("fadd d0, d1, d2", 0x1E62_2820, |a| {
            a.float_op(FloatOp::Add, D(0), D(1), D(2))
        });
        g("fsub d0, d1, d2", 0x1E62_3820, |a| {
            a.float_op(FloatOp::Sub, D(0), D(1), D(2))
        });
        g("fmul d0, d1, d2", 0x1E62_0820, |a| {
            a.float_op(FloatOp::Mul, D(0), D(1), D(2))
        });
        g("fdiv d0, d1, d2", 0x1E62_1820, |a| {
            a.float_op(FloatOp::Div, D(0), D(1), D(2))
        });
        g("fcmp d0, d1", 0x1E61_2000, |a| a.fcmp(D(0), D(1)));
        g("ubfx x1, x4, #16, #24", 0xD350_9C81, |a| {
            a.ubfx(x(1), x(4), 16, 24)
        });
        g("lsr x0, x1, x2", 0x9AC2_2420, |a| a.lsrv(x(0), x(1), x(2)));
        g("csel x0, x1, x2, eq", 0x9A82_0020, |a| {
            a.csel(x(0), x(1), x(2), Cond::Eq)
        });
        g("cset x0, lt", 0x9A9F_A7E0, |a| a.cset(x(0), Cond::Lt));
        g("ldr x0, [x1, #8]", 0xF940_0420, |a| a.ldr(x(0), x(1), 8));
        g("str x0, [x1, #8]", 0xF900_0420, |a| a.str(x(0), x(1), 8));
        g("ldr w0, [x1, #4]", 0xB940_0420, |a| a.ldr_w(x(0), x(1), 4));
        g("str w0, [x1, #4]", 0xB900_0420, |a| a.str_w(x(0), x(1), 4));
        g("ldrh w0, [x1, #4]", 0x7940_0820, |a| a.ldrh(x(0), x(1), 4));
        g("strh w0, [x1, #4]", 0x7900_0820, |a| a.strh(x(0), x(1), 4));
        g("ldrb w0, [x1, #1]", 0x3940_0420, |a| a.ldrb(x(0), x(1), 1));
        g("strb w0, [x1, #1]", 0x3900_0420, |a| a.strb(x(0), x(1), 1));
        g("ldur x0, [x21, #-8]", 0xF85F_82A0, |a| {
            a.ldur(x(0), x(21), -8)
        });
        g("stur x0, [x21, #-8]", 0xF81F_82A0, |a| {
            a.stur(x(0), x(21), -8)
        });
        g("ldr x0, [x21], #8", 0xF840_86A0, |a| {
            a.ldr_post(x(0), x(21), 8)
        });
        g("ldr x0, [x21, #-8]!", 0xF85F_8EA0, |a| {
            a.ldr_pre(x(0), x(21), -8)
        });
        g("str x2, [x21], #8", 0xF800_86A2, |a| {
            a.str_post(x(2), x(21), 8)
        });
        g("str x2, [x21, #-8]!", 0xF81F_8EA2, |a| {
            a.str_pre(x(2), x(21), -8)
        });
        g("ldr x0, [x1, x2, lsl #3]", 0xF862_7820, |a| {
            a.ldr_idx(x(0), x(1), x(2))
        });
        g("str x0, [x1, x2, lsl #3]", 0xF822_7820, |a| {
            a.str_idx(x(0), x(1), x(2))
        });
        g("ldr w7, [x6, x7, lsl #2]", 0xB867_78C7, |a| {
            a.ldr_w_idx(x(7), x(6), x(7))
        });
        g("ldp x0, x1, [x2, #16]", 0xA941_0440, |a| {
            a.ldp(x(0), x(1), x(2), 16)
        });
        g("stp x0, x1, [x2, #16]", 0xA901_0440, |a| {
            a.stp(x(0), x(1), x(2), 16)
        });
        g("stp x29, x30, [sp, #-16]!", 0xA9BF_7BFD, |a| {
            a.stp_pre(x(29), x(30), SP, -16)
        });
        g("ldp x29, x30, [sp], #16", 0xA8C1_7BFD, |a| {
            a.ldp_post(x(29), x(30), SP, 16)
        });
        g("br x10", 0xD61F_0140, |a| a.br(x(10)));
        g("blr x16", 0xD63F_0200, |a| a.blr(x(16)));
        g("brk #0", 0xD420_0000, |a| a.brk(0));
        // Slice WS-J1b.
        g("madd x15, x14, x9, x15", 0x9B09_3DCF, |a| {
            a.madd(x(15), x(14), x(9), x(15))
        });
        g("ldar x6, [x6]", 0xC8DF_FCC6, |a| a.ldar(x(6), x(6)));
        g("isb", 0xD503_3FDF, |a| a.isb());
        g("cmn x0, #1", 0xB100_041F, |a| a.adds_imm(SP, x(0), 1));
        g("mov sp, x29", 0x9100_03BF, |a| a.mov_sp(SP, x(29)));
        g("str xzr, [x15, #152]", 0xF900_4DFF, |a| {
            a.str(SP, x(15), 152)
        });
        g("stp xzr, xzr, [x15, #80]", 0xA905_7DFF, |a| {
            a.stp(SP, SP, x(15), 80)
        });
        g("strb wzr, [x15, #138]", 0x3902_29FF, |a| {
            a.strb(SP, x(15), 138)
        });
        g("orr x9, x9, #0xffffffff00000000", 0xB260_7D29, |a| {
            a.orr_imm(x(9), x(9), 0xFFFF_FFFF_0000_0000)
        });
        g("orr x4, x4, #0x80000000", 0xB261_0084, |a| {
            a.orr_imm(x(4), x(4), 0x8000_0000)
        });
        g("str x0, [x20, x9, lsl #3]", 0xF829_7A80, |a| {
            a.str_idx(x(0), x(20), x(9))
        });
    }

    /// A number that one instruction does not hold is added or subtracted in two (`sub x12, x12, #1,
    /// lsl #12`, `sub x12, x12, #904` for 5000), the first of which reads the source register.
    #[test]
    fn an_immediate_of_24_bits_takes_two_instructions_where_one_does_not_hold_it() {
        type Emit = fn(&mut Asm, u32);
        let forms: [(u32, Emit); 2] = [
            (0x9100_0000, |a, imm| a.add_imm(R(12), R(3), imm)),
            (0xD100_0000, |a, imm| a.sub_imm(R(12), R(3), imm)),
        ];
        let one = [0, 1, 4095, 4096, 8192, 61_440, 0xFF_F000];
        let two = [4097, 5000, 8191, 65_535, 0xFF_FFFF];
        for (base, emit) in forms {
            for (imm, words) in one.map(|i| (i, 1)).into_iter().chain(two.map(|i| (i, 2))) {
                let mut a = Asm::new();
                emit(&mut a, imm);
                assert_eq!(a.code.len(), words, "{imm}");
                let mut sum = 0;
                for (k, &word) in a.code.iter().enumerate() {
                    let source = if k == 0 { 3 } else { 12 };
                    assert_eq!(word & 0xFF80_03FF, base | (source << 5) | 12, "{imm}");
                    sum += ((word >> 10) & 0xFFF) << (12 * ((word >> 22) & 1));
                }
                assert_eq!(sum, imm);
            }
        }
        let mut a = Asm::new();
        a.sub_imm(R(12), R(12), 5000);
        assert_eq!(a.code, [0xD140_058C, 0xD10E_218C]);
    }

    #[test]
    fn branches_resolve_forward_and_backward() {
        let mut a = Asm::new();
        let back = a.label();
        a.bind(back);
        let fwd = a.label();
        a.b_cond(Cond::Ne, fwd); // +2
        a.cbz(R(0), back); // -1
        a.bind(fwd);
        a.tbnz(R(0), 0, back); // -2
        a.b(back); // -3
        a.adr(R(0), fwd); // -2 words: -8 bytes
        a.finish().unwrap();
        assert_eq!(a.code[0], 0x5400_0041);
        assert_eq!(a.code[1], 0xB4FF_FFE0);
        assert_eq!(a.code[2], 0x3707_FFC0);
        assert_eq!(a.code[3], 0x17FF_FFFD);
        assert_eq!(a.code[4], 0x10FF_FFC0);
    }

    #[test]
    fn bitmask_immediates_round_trip() {
        for value in [
            1u64,
            7,
            0xFF,
            (1 << 42) - 1,
            0x5555_5555_5555_5555,
            0xFFFF_0000_FFFF_0000,
            !7,
            0x8000_0000_0000_0000,
        ] {
            let (n, immr, imms) = bitmask_imm(value).unwrap();
            assert_eq!(decode_bitmask(n, immr, imms), value, "{value:#x}");
        }
        assert!(bitmask_imm(0).is_none());
        assert!(bitmask_imm(u64::MAX).is_none());
        assert!(bitmask_imm(0x1234).is_none());
    }

    /// The architecture's DecodeBitMasks for 64-bit registers.
    fn decode_bitmask(n: u32, immr: u32, imms: u32) -> u64 {
        let combined = (n << 6) | (!imms & 0x3F);
        let len = 31 - combined.leading_zeros();
        let size = 1u32 << len;
        let levels = size - 1;
        let s = imms & levels;
        let r = immr & levels;
        let welem: u64 = if s + 1 == 64 {
            u64::MAX
        } else {
            (1u64 << (s + 1)) - 1
        };
        let mask = if size == 64 {
            u64::MAX
        } else {
            (1u64 << size) - 1
        };
        let rotated = if r == 0 {
            welem
        } else {
            ((welem >> r) | (welem << (size - r))) & mask
        };
        let mut out = 0u64;
        let mut k = 0;
        while k < 64 {
            out |= rotated << k;
            k += size;
        }
        out
    }
}
