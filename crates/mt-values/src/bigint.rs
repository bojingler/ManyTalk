//! Arbitrary-precision signed integers for the `LargeInteger` representation of the privileged
//! numeric domain (§1.8; `corpus/PRIMITIVES.md` "Numbers").
//!
//! An [`Integer`] is a sign and a little-endian magnitude of 32-bit limbs without trailing zero
//! limbs; zero is the empty magnitude with a positive sign, so structural equality is value
//! equality. The heap representation of a `LargeInteger` is the *minimal* little-endian two's
//! complement byte string ([`Integer::to_le_twos_complement`]), which this module produces and
//! parses; [`Integer::fits_small_integer`] decides when a result normalises back to the
//! SmallInteger immediate (63-bit two's complement, `mt_core::Oop`).
//!
//! Division follows the two Smalltalk conventions: [`Integer::div_rem_floor`] (`//` and `\\`,
//! quotient toward negative infinity, remainder with the divisor's sign) and
//! [`Integer::div_rem_trunc`] (`quo:` and `rem:`, toward zero). Bit operations act on the
//! infinite two's complement expansion, so `-1 bitAnd: x = x`. Conversion to `f64` rounds to
//! nearest even and overflows to infinity (`integerAsFloat`).

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, BitAnd, BitOr, BitXor, Mul, Neg, Shl, Shr, Sub};

use mt_core::Oop;

/// A signed integer of unbounded size.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Integer {
    neg: bool,
    mag: Vec<u32>,
}

const LIMB_BITS: u64 = 32;

fn normalize(mut v: Vec<u32>) -> Vec<u32> {
    while v.last() == Some(&0) {
        v.pop();
    }
    v
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let sum = x as u64 + short.get(i).copied().unwrap_or(0) as u64 + carry;
        out.push(sum as u32);
        carry = sum >> LIMB_BITS;
    }
    if carry != 0 {
        out.push(carry as u32);
    }
    out
}

/// `a - b` for `a >= b`.
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    debug_assert!(cmp_mag(a, b) != Ordering::Less);
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    for (i, &x) in a.iter().enumerate() {
        let diff = x as i64 - b.get(i).copied().unwrap_or(0) as i64 - borrow;
        out.push(diff as u32);
        borrow = i64::from(diff < 0);
    }
    debug_assert_eq!(borrow, 0);
    normalize(out)
}

fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u64;
        for (j, &y) in b.iter().enumerate() {
            let t = x as u64 * y as u64 + out[i + j] as u64 + carry;
            out[i + j] = t as u32;
            carry = t >> LIMB_BITS;
        }
        out[i + b.len()] = carry as u32;
    }
    normalize(out)
}

/// `(a / d, a % d)` for a single-limb divisor.
fn divrem_small(a: &[u32], d: u32) -> (Vec<u32>, u32) {
    let mut q = vec![0u32; a.len()];
    let mut rem = 0u64;
    for i in (0..a.len()).rev() {
        let cur = (rem << LIMB_BITS) | a[i] as u64;
        q[i] = (cur / d as u64) as u32;
        rem = cur % d as u64;
    }
    (normalize(q), rem as u32)
}

/// Magnitude shifted left by `s < 32` bits into exactly `len` limbs.
fn shl_small(a: &[u32], s: u32, len: usize) -> Vec<u32> {
    let mut out = vec![0u32; len];
    if s == 0 {
        out[..a.len()].copy_from_slice(a);
    } else {
        let mut carry = 0u32;
        for (i, &x) in a.iter().enumerate() {
            out[i] = (x << s) | carry;
            carry = x >> (32 - s);
        }
        if carry != 0 {
            out[a.len()] = carry;
        }
    }
    out
}

/// Magnitude shifted right by `s < 32` bits.
fn shr_small(a: &[u32], s: u32) -> Vec<u32> {
    if s == 0 {
        return normalize(a.to_vec());
    }
    let mut out = vec![0u32; a.len()];
    for i in 0..a.len() {
        let hi = a.get(i + 1).copied().unwrap_or(0);
        out[i] = (a[i] >> s) | (hi << (32 - s));
    }
    normalize(out)
}

/// Knuth's algorithm D: `(u / v, u % v)` on magnitudes, `v` non-empty.
fn divrem_mag(u: &[u32], v: &[u32]) -> (Vec<u32>, Vec<u32>) {
    debug_assert!(!v.is_empty());
    if cmp_mag(u, v) == Ordering::Less {
        return (Vec::new(), u.to_vec());
    }
    if v.len() == 1 {
        let (q, r) = divrem_small(u, v[0]);
        return (q, normalize(vec![r]));
    }
    let n = v.len();
    let m = u.len() - n;
    let s = v[n - 1].leading_zeros();
    let vn = shl_small(v, s, n);
    let mut un = shl_small(u, s, m + n + 1);
    let mut q = vec![0u32; m + 1];
    let base = 1u64 << LIMB_BITS;
    for j in (0..=m).rev() {
        let num = ((un[j + n] as u64) << LIMB_BITS) | un[j + n - 1] as u64;
        let mut qhat = num / vn[n - 1] as u64;
        let mut rhat = num % vn[n - 1] as u64;
        while qhat >= base || qhat * vn[n - 2] as u64 > ((rhat << LIMB_BITS) | un[j + n - 2] as u64)
        {
            qhat -= 1;
            rhat += vn[n - 1] as u64;
            if rhat >= base {
                break;
            }
        }
        let mut borrow = 0i64;
        let mut carry = 0u64;
        for i in 0..n {
            let p = qhat * vn[i] as u64 + carry;
            carry = p >> LIMB_BITS;
            let t = un[i + j] as i64 - borrow - (p & 0xFFFF_FFFF) as i64;
            un[i + j] = t as u32;
            borrow = i64::from(t < 0);
        }
        let t = un[j + n] as i64 - borrow - carry as i64;
        un[j + n] = t as u32;
        q[j] = qhat as u32;
        if t < 0 {
            q[j] = q[j].wrapping_sub(1);
            let mut c = 0u64;
            for i in 0..n {
                let t = un[i + j] as u64 + vn[i] as u64 + c;
                un[i + j] = t as u32;
                c = t >> LIMB_BITS;
            }
            un[j + n] = un[j + n].wrapping_add(c as u32);
        }
    }
    (normalize(q), shr_small(&un[..n], s))
}

fn negate_twos(v: &mut [u32]) {
    let mut carry = 1u64;
    for x in v.iter_mut() {
        let t = (!*x) as u64 + carry;
        *x = t as u32;
        carry = t >> LIMB_BITS;
    }
}

/// The number of bits of the magnitude of the integer whose little-endian two's complement is
/// `bytes`: [`Integer::bit_length`] of it, without making the [`Integer`]. Zero for zero.
pub(crate) fn magnitude_bits(bytes: &[u8]) -> u64 {
    // Up to the highest bit that differs from the sign: the bits of `x`, or of `!x = |x| - 1`.
    let sign = match bytes.last() {
        Some(top) if top & 0x80 != 0 => 0xFF,
        _ => 0,
    };
    let below = bytes.iter().rposition(|&byte| byte != sign).map_or(0, |i| {
        i as u64 * 8 + u64::from(8 - (bytes[i] ^ sign).leading_zeros())
    });
    if sign == 0 {
        return below;
    }
    // `|x|` has one bit more than `|x| - 1` exactly when it is a power of two: when `x` has no bit
    // set below.
    let (whole, rest) = ((below / 8) as usize, below % 8);
    let power = bytes[..whole].iter().all(|&byte| byte == 0)
        && (rest == 0 || bytes[whole] & ((1 << rest) - 1) == 0);
    below + u64::from(power)
}

impl Integer {
    /// Zero.
    pub fn zero() -> Integer {
        Integer::default()
    }

    /// One.
    pub fn one() -> Integer {
        Integer::from_u64(1)
    }

    fn from_mag(neg: bool, mag: Vec<u32>) -> Integer {
        let mag = normalize(mag);
        Integer {
            neg: neg && !mag.is_empty(),
            mag,
        }
    }

    /// The integer `v`.
    pub fn from_u64(v: u64) -> Integer {
        Integer::from_mag(false, vec![v as u32, (v >> LIMB_BITS) as u32])
    }

    /// The integer `v`.
    pub fn from_i64(v: i64) -> Integer {
        Integer::from_mag(v < 0, {
            let m = v.unsigned_abs();
            vec![m as u32, (m >> LIMB_BITS) as u32]
        })
    }

    /// The integer `v`.
    pub fn from_u128(v: u128) -> Integer {
        Integer::from_mag(
            false,
            (0..4).map(|i| (v >> (32 * i)) as u32).collect::<Vec<_>>(),
        )
    }

    /// The integer `v`.
    pub fn from_i128(v: i128) -> Integer {
        let m = v.unsigned_abs();
        Integer::from_mag(
            v < 0,
            (0..4).map(|i| (m >> (32 * i)) as u32).collect::<Vec<_>>(),
        )
    }

    /// 2 to the power `n`.
    pub fn pow2(n: u64) -> Integer {
        &Integer::one() << n
    }

    fn mag_u128(&self) -> Option<u128> {
        if self.mag.len() > 4 {
            return None;
        }
        Some(
            self.mag
                .iter()
                .enumerate()
                .fold(0u128, |acc, (i, &l)| acc | ((l as u128) << (32 * i))),
        )
    }

    /// The value as an `i128`, or `None` when it does not fit.
    pub fn to_i128(&self) -> Option<i128> {
        let m = self.mag_u128()?;
        if self.neg {
            if m <= 1u128 << 127 {
                Some((m as i128).wrapping_neg())
            } else {
                None
            }
        } else {
            i128::try_from(m).ok()
        }
    }

    /// The value as an `i64`, or `None` when it does not fit.
    pub fn to_i64(&self) -> Option<i64> {
        self.to_i128().and_then(|v| i64::try_from(v).ok())
    }

    /// Whether the value is representable as a SmallInteger immediate (63-bit range).
    pub fn fits_small_integer(&self) -> bool {
        self.to_i64().is_some_and(Oop::fits_small_integer)
    }

    /// The SmallInteger immediate when the value fits.
    pub fn to_small_integer(&self) -> Option<Oop> {
        self.to_i64().and_then(Oop::small_integer)
    }

    /// `true` for zero.
    pub fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }

    /// `true` below zero.
    pub fn is_negative(&self) -> bool {
        self.neg
    }

    /// `true` above zero.
    pub fn is_positive(&self) -> bool {
        !self.neg && !self.mag.is_empty()
    }

    /// `true` for an odd value.
    pub fn is_odd(&self) -> bool {
        self.mag.first().is_some_and(|l| l & 1 == 1)
    }

    /// −1, 0 or 1.
    pub fn signum(&self) -> i32 {
        if self.neg {
            -1
        } else {
            i32::from(!self.mag.is_empty())
        }
    }

    /// Number of bits of the magnitude (0 for zero).
    pub fn bit_length(&self) -> u64 {
        match self.mag.last() {
            None => 0,
            Some(&top) => {
                (self.mag.len() as u64 - 1) * LIMB_BITS + (32 - top.leading_zeros()) as u64
            }
        }
    }

    /// Number of trailing zero bits of the magnitude; `None` for zero.
    pub fn trailing_zeros(&self) -> Option<u64> {
        let i = self.mag.iter().position(|&l| l != 0)?;
        Some(i as u64 * LIMB_BITS + self.mag[i].trailing_zeros() as u64)
    }

    /// The absolute value.
    pub fn abs(&self) -> Integer {
        Integer {
            neg: false,
            mag: self.mag.clone(),
        }
    }

    /// Parses little-endian two's complement bytes (the `LargeInteger` representation); the
    /// empty string is zero. Non-minimal encodings are accepted here and rejected by
    /// [`Integer::is_minimal_twos_complement`] where minimality matters.
    pub fn from_le_twos_complement(bytes: &[u8]) -> Integer {
        let Some(&last) = bytes.last() else {
            return Integer::zero();
        };
        let neg = last & 0x80 != 0;
        let fill = if neg { 0xFF } else { 0 };
        let mut limbs = Vec::with_capacity(bytes.len() / 4 + 1);
        for chunk in bytes.chunks(4) {
            let mut w = [fill; 4];
            w[..chunk.len()].copy_from_slice(chunk);
            limbs.push(u32::from_le_bytes(w));
        }
        if neg {
            negate_twos(&mut limbs);
        }
        Integer::from_mag(neg, limbs)
    }

    /// The minimal little-endian two's complement encoding: as few bytes as reproduce the value
    /// with the top bit as sign (zero is the empty string, −1 is `[0xFF]`, 128 is `[0x80, 0]`).
    pub fn to_le_twos_complement(&self) -> Vec<u8> {
        // Each of its length and no longer, for a number may be as long as the heap has room.
        let mut limbs = Vec::with_capacity(self.mag.len() + 1);
        limbs.extend_from_slice(&self.mag);
        limbs.push(0);
        if self.neg {
            negate_twos(&mut limbs);
        }
        let mut bytes = Vec::with_capacity(limbs.len() * 4);
        for limb in &limbs {
            bytes.extend_from_slice(&limb.to_le_bytes());
        }
        while bytes.len() >= 2 {
            let last = bytes[bytes.len() - 1];
            let prev_sign = bytes[bytes.len() - 2] & 0x80 != 0;
            if (last == 0x00 && !prev_sign) || (last == 0xFF && prev_sign) {
                bytes.pop();
            } else {
                break;
            }
        }
        if bytes == [0] {
            bytes.clear();
        }
        bytes
    }

    /// `true` when `bytes` is the minimal encoding of the value it denotes.
    pub fn is_minimal_twos_complement(bytes: &[u8]) -> bool {
        match bytes {
            [] => true,
            [only] => *only != 0,
            // The last byte is needed where the one below it has another sign.
            [.., below, last] => {
                let sign = if below & 0x80 == 0 { 0x00 } else { 0xFF };
                *last != sign
            }
        }
    }

    /// Two's complement limbs sign-extended to `len` limbs (`len > self.mag.len()`).
    fn to_twos(&self, len: usize) -> Vec<u32> {
        let mut v = self.mag.clone();
        v.resize(len, 0);
        if self.neg {
            negate_twos(&mut v);
        }
        v
    }

    fn from_twos(mut v: Vec<u32>) -> Integer {
        let neg = v.last().is_some_and(|&l| l & 0x8000_0000 != 0);
        if neg {
            negate_twos(&mut v);
        }
        Integer::from_mag(neg, v)
    }

    fn bitwise(&self, other: &Integer, op: impl Fn(u32, u32) -> u32) -> Integer {
        let len = self.mag.len().max(other.mag.len()) + 1;
        let a = self.to_twos(len);
        let b = other.to_twos(len);
        Integer::from_twos(a.iter().zip(&b).map(|(&x, &y)| op(x, y)).collect())
    }

    /// Quotient and remainder rounded toward zero (`quo:` and `rem:`); `None` for a zero
    /// divisor.
    pub fn div_rem_trunc(&self, other: &Integer) -> Option<(Integer, Integer)> {
        if other.is_zero() {
            return None;
        }
        let (q, r) = divrem_mag(&self.mag, &other.mag);
        Some((
            Integer::from_mag(self.neg != other.neg, q),
            Integer::from_mag(self.neg, r),
        ))
    }

    /// Quotient rounded toward negative infinity and the remainder with the divisor's sign
    /// (`//` and `\\`); `None` for a zero divisor.
    pub fn div_rem_floor(&self, other: &Integer) -> Option<(Integer, Integer)> {
        let (q, r) = self.div_rem_trunc(other)?;
        if !r.is_zero() && r.neg != other.neg {
            Some((&q - &Integer::one(), &r + other))
        } else {
            Some((q, r))
        }
    }

    /// The greatest common divisor (non-negative; `gcd(0, 0) = 0`).
    pub fn gcd(&self, other: &Integer) -> Integer {
        let mut a = self.abs();
        let mut b = other.abs();
        if a.is_zero() {
            return b;
        }
        if b.is_zero() {
            return a;
        }
        let za = a.trailing_zeros().unwrap_or(0);
        let zb = b.trailing_zeros().unwrap_or(0);
        let shift = za.min(zb);
        a = &a >> za;
        b = &b >> zb;
        // The loop takes a few bits off the greater number at a time. Where one is much longer than
        // the other, one division brings both to the same length.
        if a < b {
            std::mem::swap(&mut a, &mut b);
        }
        if a.mag.len() > b.mag.len() + 1 {
            a = a.div_rem_trunc(&b).expect("b > 0").1;
            if a.is_zero() {
                return &b << shift;
            }
            a = &a >> a.trailing_zeros().unwrap_or(0);
        }
        loop {
            #[cfg(test)]
            tests::ROUNDS.set(tests::ROUNDS.get() + 1);
            b = &b >> b.trailing_zeros().unwrap_or(0);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            b = &b - &a;
            if b.is_zero() {
                break;
            }
        }
        &a << shift
    }

    /// Arithmetic shift: left for positive `n`, right (toward negative infinity) for negative.
    pub fn bit_shift(&self, n: i64) -> Integer {
        if n >= 0 {
            self << n.unsigned_abs()
        } else {
            self >> n.unsigned_abs()
        }
    }

    /// The nearest `f64` (round to nearest, ties to even); ±infinity when out of range.
    pub fn to_f64(&self) -> f64 {
        let bl = self.bit_length();
        let magnitude = if bl <= 64 {
            self.mag_u128().expect("at most 64 bits") as u64 as f64
        } else {
            let shift = bl - 64;
            let shifted = &self.abs() >> shift;
            let mut top = shifted.mag_u128().expect("exactly 64 bits") as u64;
            if self.trailing_zeros().unwrap_or(0) < shift {
                top |= 1;
            }
            mul_pow2(top as f64, shift as i64)
        };
        if self.neg { -magnitude } else { magnitude }
    }

    /// The integer part of `f` toward zero; `None` for NaN and the infinities
    /// (`floatTruncated`).
    pub fn from_f64_trunc(f: f64) -> Option<Integer> {
        if !f.is_finite() {
            return None;
        }
        let t = f.trunc();
        if t.abs() < 9_223_372_036_854_775_808.0 {
            return Some(Integer::from_i64(t as i64));
        }
        let bits = t.abs().to_bits();
        let exponent = ((bits >> 52) & 0x7FF) as i64 - 1075;
        let mantissa = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
        debug_assert!(exponent > 0);
        let magnitude = &Integer::from_u64(mantissa) << exponent as u64;
        Some(if t < 0.0 { -&magnitude } else { magnitude })
    }

    /// The decimal digits of the magnitude.
    fn decimal_magnitude(&self) -> String {
        if self.mag.is_empty() {
            return "0".to_string();
        }
        let mut chunks = Vec::new();
        let mut rest = self.mag.clone();
        while !rest.is_empty() {
            let (q, r) = divrem_small(&rest, 1_000_000_000);
            chunks.push(r);
            rest = q;
        }
        let mut s = chunks.last().expect("non-empty").to_string();
        for c in chunks.iter().rev().skip(1) {
            s.push_str(&format!("{c:09}"));
        }
        s
    }
}

/// `x · 2^e` without intermediate overflow of the scale factor.
pub(crate) fn mul_pow2(mut x: f64, mut e: i64) -> f64 {
    while e > 1023 {
        x *= f64::from_bits(2046u64 << 52);
        e -= 1023;
        if x.is_infinite() {
            return x;
        }
    }
    while e < -1022 {
        x *= f64::from_bits(1u64 << 52);
        e += 1022;
        if x == 0.0 {
            return x;
        }
    }
    x * f64::from_bits(((1023 + e) as u64) << 52)
}

impl PartialOrd for Integer {
    fn partial_cmp(&self, other: &Integer) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Integer {
    fn cmp(&self, other: &Integer) -> Ordering {
        match (self.neg, other.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &other.mag),
            (true, true) => cmp_mag(&other.mag, &self.mag),
        }
    }
}

impl Add<&Integer> for &Integer {
    type Output = Integer;

    fn add(self, other: &Integer) -> Integer {
        if self.neg == other.neg {
            return Integer::from_mag(self.neg, add_mag(&self.mag, &other.mag));
        }
        match cmp_mag(&self.mag, &other.mag) {
            Ordering::Equal => Integer::zero(),
            Ordering::Greater => Integer::from_mag(self.neg, sub_mag(&self.mag, &other.mag)),
            Ordering::Less => Integer::from_mag(other.neg, sub_mag(&other.mag, &self.mag)),
        }
    }
}

impl Sub<&Integer> for &Integer {
    type Output = Integer;

    fn sub(self, other: &Integer) -> Integer {
        self + &-other
    }
}

impl Mul<&Integer> for &Integer {
    type Output = Integer;

    fn mul(self, other: &Integer) -> Integer {
        Integer::from_mag(self.neg != other.neg, mul_mag(&self.mag, &other.mag))
    }
}

impl Neg for &Integer {
    type Output = Integer;

    fn neg(self) -> Integer {
        Integer::from_mag(!self.neg, self.mag.clone())
    }
}

impl Shl<u64> for &Integer {
    type Output = Integer;

    fn shl(self, n: u64) -> Integer {
        if self.is_zero() {
            return Integer::zero();
        }
        let limbs = (n / LIMB_BITS) as usize;
        let bits = (n % LIMB_BITS) as u32;
        let high = shl_small(&self.mag, bits, self.mag.len() + 1);
        // Of its length at once: a vector that grows takes twice as much.
        let mut mag = vec![0u32; limbs + high.len()];
        mag[limbs..].copy_from_slice(&high);
        Integer::from_mag(self.neg, mag)
    }
}

impl Shr<u64> for &Integer {
    type Output = Integer;

    /// Arithmetic shift: the floor of the division by `2^n`.
    fn shr(self, n: u64) -> Integer {
        let limbs = (n / LIMB_BITS) as usize;
        let bits = (n % LIMB_BITS) as u32;
        let shifted = |mag: &[u32]| -> Vec<u32> {
            if limbs >= mag.len() {
                Vec::new()
            } else {
                shr_small(&mag[limbs..], bits)
            }
        };
        if !self.neg {
            return Integer::from_mag(false, shifted(&self.mag));
        }
        // floor(-m / 2^n) = -(((m - 1) >> n) + 1)
        let m1 = sub_mag(&self.mag, &[1]);
        let q = Integer::from_mag(false, shifted(&m1));
        -&(&q + &Integer::one())
    }
}

impl BitAnd<&Integer> for &Integer {
    type Output = Integer;

    fn bitand(self, other: &Integer) -> Integer {
        self.bitwise(other, |x, y| x & y)
    }
}

impl BitOr<&Integer> for &Integer {
    type Output = Integer;

    fn bitor(self, other: &Integer) -> Integer {
        self.bitwise(other, |x, y| x | y)
    }
}

impl BitXor<&Integer> for &Integer {
    type Output = Integer;

    fn bitxor(self, other: &Integer) -> Integer {
        self.bitwise(other, |x, y| x ^ y)
    }
}

impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.neg {
            f.write_str("-")?;
        }
        f.write_str(&self.decimal_magnitude())
    }
}

impl fmt::Debug for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Integer({self})")
    }
}

impl From<i64> for Integer {
    fn from(v: i64) -> Integer {
        Integer::from_i64(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// How often a greatest common divisor has subtracted.
        pub(super) static ROUNDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn rng(seed: u64) -> impl FnMut() -> u64 {
        let mut s = seed;
        move || {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            mt_heap::mix64(s)
        }
    }

    /// Operands shaped to hit every path: small, limb boundaries, wide, negative.
    fn operand(next: &mut impl FnMut() -> u64) -> i128 {
        let r = next();
        let v = match r % 6 {
            0 => (next() % 20) as i128 - 10,
            1 => next() as i64 as i128,
            2 => ((next() as u128) << 64 | next() as u128) as i128 >> (next() % 64),
            3 => (1i128 << (next() % 126)) + (next() % 3) as i128 - 1,
            4 => -(((next() as u128) << 64 | next() as u128) as i128 >> (next() % 60)),
            _ => (next() as u32) as i128 * if next().is_multiple_of(2) { 1 } else { -1 },
        };
        v.clamp(i128::MIN / 2 + 1, i128::MAX / 2)
    }

    #[test]
    fn arithmetic_matches_i128_oracle() {
        let mut next = rng(7);
        for _ in 0..4000 {
            let (a, b) = (operand(&mut next), operand(&mut next));
            let (x, y) = (Integer::from_i128(a), Integer::from_i128(b));
            assert_eq!((&x + &y).to_i128(), Some(a + b), "{a} + {b}");
            assert_eq!((&x - &y).to_i128(), Some(a - b), "{a} - {b}");
            if let Some(p) = a.checked_mul(b) {
                assert_eq!((&x * &y).to_i128(), Some(p), "{a} * {b}");
            } else {
                assert_eq!((&x * &y).to_i128(), None);
                assert_eq!((&x * &y).div_rem_trunc(&y).unwrap().0, x);
            }
            assert_eq!(x.cmp(&y), a.cmp(&b));
            assert_eq!((&x & &y).to_i128(), Some(a & b), "{a} & {b}");
            assert_eq!((&x | &y).to_i128(), Some(a | b), "{a} | {b}");
            assert_eq!((&x ^ &y).to_i128(), Some(a ^ b), "{a} ^ {b}");
            if b != 0 {
                let (q, r) = x.div_rem_trunc(&y).unwrap();
                assert_eq!(
                    (q.to_i128(), r.to_i128()),
                    (Some(a / b), Some(a % b)),
                    "{a} quo {b}"
                );
                let (q, r) = x.div_rem_floor(&y).unwrap();
                let mut fq = a / b;
                if a % b != 0 && ((a < 0) != (b < 0)) {
                    fq -= 1;
                }
                assert_eq!(
                    (q.to_i128(), r.to_i128()),
                    (Some(fq), Some(a - fq * b)),
                    "{a} // {b}"
                );
                assert_eq!(&(&q * &y) + &r, x);
            } else {
                assert_eq!(x.div_rem_floor(&y), None);
            }
            let s = next() % 70;
            if a.checked_shl(s as u32).is_some_and(|v| v >> s == a) {
                assert_eq!((&x << s).to_i128(), Some(a << s), "{a} << {s}");
            }
            assert_eq!((&x >> s).to_i128(), Some(a >> s), "{a} >> {s}");
            assert_eq!(x.bit_shift(-(s as i64)), &x >> s);
            let g = x.gcd(&y);
            let (mut p, mut q) = (a.unsigned_abs(), b.unsigned_abs());
            while q != 0 {
                (p, q) = (q, p % q);
            }
            assert_eq!(g.to_i128(), Some(p as i128), "gcd {a} {b}");
            let bytes = x.to_le_twos_complement();
            assert!(Integer::is_minimal_twos_complement(&bytes));
            assert_eq!(Integer::from_le_twos_complement(&bytes), x);
            assert_eq!(x.to_string(), a.to_string());
        }
    }

    #[test]
    fn wide_division_and_multiplication_are_consistent() {
        let mut next = rng(99);
        for _ in 0..800 {
            let wide = |next: &mut dyn FnMut() -> u64| {
                let limbs = 1 + (next() % 9) as usize;
                let bytes: Vec<u8> = (0..limbs * 4).map(|_| next() as u8).collect();
                Integer::from_le_twos_complement(&bytes)
            };
            let (a, b) = (wide(&mut next), wide(&mut next));
            if b.is_zero() {
                continue;
            }
            let (q, r) = a.div_rem_trunc(&b).unwrap();
            assert_eq!(&(&q * &b) + &r, a, "{a} / {b}");
            assert!(r.abs() < b.abs());
            assert!(r.is_zero() || r.is_negative() == a.is_negative());
            let (fq, fr) = a.div_rem_floor(&b).unwrap();
            assert_eq!(&(&fq * &b) + &fr, a);
            assert!(fr.is_zero() || fr.is_negative() == b.is_negative());
            let g = a.gcd(&b);
            assert!(a.div_rem_trunc(&g).unwrap().1.is_zero());
            assert!(b.div_rem_trunc(&g).unwrap().1.is_zero());
            let bytes = a.to_le_twos_complement();
            assert_eq!(Integer::from_le_twos_complement(&bytes), a);
            assert!(Integer::is_minimal_twos_complement(&bytes));
        }
    }

    /// Numbers of any two lengths, held against Euclid's divisions.
    #[test]
    fn the_greatest_common_divisor_of_a_long_and_a_short_number() {
        let mut next = rng(4711);
        let mut wide = |limbs: usize, twos: u64| {
            let bytes: Vec<u8> = (0..limbs * 4).map(|_| next() as u8).collect();
            &Integer::from_le_twos_complement(&bytes) << twos
        };
        for case in 0..400 {
            let common = wide(1 + case % 3, (case % 40) as u64);
            let (a, b) = (
                wide(1 + case % 60, 0),
                wide(1 + case % 4, (case % 33) as u64),
            );
            let (a, b) = (&a * &common, &b * &common);
            let (mut p, mut q) = (a.abs(), b.abs());
            while !q.is_zero() {
                let r = p.div_rem_trunc(&q).unwrap().1;
                (p, q) = (q, r);
            }
            assert_eq!(a.gcd(&b), p);
            assert_eq!(b.gcd(&a), p);
        }
    }

    /// A long number over a short power of ten, as a scaled decimal's literal has them: the rounds
    /// go by the short one.
    #[test]
    fn the_rounds_go_by_the_shorter_number() {
        let long = &Integer::pow2(1_000_000) - &Integer::one();
        let short = Integer::from_u64(1_000_000_000_000);
        ROUNDS.set(0);
        long.gcd(&short);
        assert!(ROUNDS.get() < 100, "{} rounds", ROUNDS.get());
    }

    #[test]
    fn minimal_encodings() {
        let cases: [(i64, &[u8]); 9] = [
            (0, &[]),
            (1, &[1]),
            (-1, &[0xFF]),
            (127, &[0x7F]),
            (128, &[0x80, 0]),
            (-128, &[0x80]),
            (-129, &[0x7F, 0xFF]),
            (255, &[0xFF, 0]),
            (i64::MIN, &[0, 0, 0, 0, 0, 0, 0, 0x80]),
        ];
        for (v, bytes) in cases {
            assert_eq!(Integer::from_i64(v).to_le_twos_complement(), bytes, "{v}");
            assert_eq!(
                Integer::from_le_twos_complement(bytes),
                Integer::from_i64(v)
            );
        }
        assert!(!Integer::is_minimal_twos_complement(&[0]));
        assert!(!Integer::is_minimal_twos_complement(&[1, 0]));
        assert!(!Integer::is_minimal_twos_complement(&[0xFF, 0xFF]));
        // Every pair of last bytes, alone and above another: minimal is what is written back the same.
        for (last, below) in (0..=255u8).flat_map(|a| (0..=255u8).map(move |b| (a, b))) {
            for bytes in [&[last][..], &[below, last], &[7, below, last]] {
                let written = Integer::from_le_twos_complement(bytes).to_le_twos_complement();
                assert_eq!(
                    Integer::is_minimal_twos_complement(bytes),
                    written == bytes,
                    "{bytes:?}"
                );
            }
        }
        assert_eq!(
            Integer::from_le_twos_complement(&[0xFF, 0xFF]),
            Integer::from_i64(-1)
        );
        assert_eq!(
            Integer::pow2(64).to_le_twos_complement(),
            [0, 0, 0, 0, 0, 0, 0, 0, 1]
        );
        assert_eq!(Integer::pow2(64).to_string(), "18446744073709551616");
        assert_eq!((-&Integer::pow2(64)).to_string(), "-18446744073709551616");
    }

    #[test]
    fn small_integer_boundaries() {
        assert!(Integer::from_i64(Oop::SMALL_INTEGER_MAX).fits_small_integer());
        assert!(Integer::from_i64(Oop::SMALL_INTEGER_MIN).fits_small_integer());
        assert!(!Integer::from_i64(Oop::SMALL_INTEGER_MAX + 1).fits_small_integer());
        assert!(!Integer::from_i64(Oop::SMALL_INTEGER_MIN - 1).fits_small_integer());
        assert!(!Integer::pow2(64).fits_small_integer());
        assert_eq!(Integer::pow2(64).to_i64(), None);
        assert_eq!(Integer::from_i128(i128::MIN).to_i128(), Some(i128::MIN));
        assert_eq!(Integer::from_u128(u128::MAX).to_i128(), None);
        assert_eq!(
            Integer::from_i64(-5).to_small_integer(),
            Oop::small_integer(-5)
        );
        assert_eq!(Integer::from_i64(5).signum(), 1);
        assert_eq!(Integer::zero().signum(), 0);
        assert_eq!(Integer::from_i64(-5).signum(), -1);
        assert_eq!(Integer::from_i64(12).trailing_zeros(), Some(2));
        assert_eq!(Integer::zero().trailing_zeros(), None);
        assert_eq!(Integer::pow2(100).bit_length(), 101);
        assert!(Integer::from_i64(-3).is_odd() && !Integer::from_i64(-4).is_odd());
    }

    #[test]
    fn float_conversion_rounds_to_nearest_even() {
        let mut next = rng(3);
        for _ in 0..4000 {
            let v = operand(&mut next);
            assert_eq!(Integer::from_i128(v).to_f64(), v as f64, "{v}");
        }
        for v in [
            i128::MAX,
            i128::MIN,
            (1i128 << 100) + 1,
            (1i128 << 53) + 1,
            (1i128 << 54) + 2,
            (1i128 << 54) + 6,
            (1i128 << 64) + (1i128 << 11),
            (1i128 << 64) + (1i128 << 11) + 1,
            (1i128 << 64) + (3i128 << 11),
        ] {
            assert_eq!(Integer::from_i128(v).to_f64(), v as f64, "{v}");
        }
        assert_eq!(Integer::pow2(1023).to_f64(), 2f64.powi(1023));
        assert_eq!(Integer::pow2(1024).to_f64(), f64::INFINITY);
        assert_eq!((-&Integer::pow2(1030)).to_f64(), f64::NEG_INFINITY);
        // Just below 2^1024: rounds up to infinity when within half an ulp of 2^1024.
        let max = Integer::from_f64_trunc(f64::MAX).unwrap();
        assert_eq!(max.to_f64(), f64::MAX);
        assert_eq!((&max + &Integer::pow2(970)).to_f64(), f64::INFINITY);
        assert_eq!(
            (&max + &(&Integer::pow2(970) - &Integer::one())).to_f64(),
            f64::MAX
        );
        for f in [
            0.0,
            -0.0,
            1.5,
            -1.5,
            1e20,
            -1e20,
            2f64.powi(63),
            -(2f64.powi(63)),
            1e300,
            f64::MAX,
        ] {
            let t = Integer::from_f64_trunc(f).unwrap();
            assert_eq!(t.to_f64(), f.trunc(), "{f}");
            if f.abs() < 1e38 {
                assert_eq!(t.to_i128(), Some(f.trunc() as i128));
            }
        }
        assert_eq!(Integer::from_f64_trunc(f64::NAN), None);
        assert_eq!(Integer::from_f64_trunc(f64::INFINITY), None);
        assert_eq!(Integer::from_f64_trunc(-0.9), Some(Integer::zero()));
        assert_eq!(mul_pow2(1.0, -1074), f64::from_bits(1));
        assert_eq!(mul_pow2(1.0, -1075), 0.0);
        assert_eq!(mul_pow2(1.5, 2000), f64::INFINITY);
    }
}
