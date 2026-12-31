//! The baseline numeric domain (§1.5, §1.8.4; `Number` class comment; `corpus/PRIMITIVES.md`
//! "Numbers"): one domain-wide equality relation, hash and total order over the five admitted
//! representations (SmallInteger and LargeInteger, Fraction, ScaledDecimal, Float), plus the pure arithmetic the interpreter's `integerArithmetic`,
//! `integerCompare`, `numberCompare`, `integerAsFloat`, `numberAsFloat`, `floatTruncated` and
//! `floatPrintString` primitives call, and — since TESSERA's slice tessera-hood-tx-float (ADR-T01 F
//! row H9, T12) — a Float's eight IEEE 754 bytes for `floatIeeeBytes` and `floatFromIeeeBytes`
//! ([`float_ieee_bytes`], [`float_from_ieee_bytes`]).
//!
//! # Domain contract (§1.8.4)
//!
//! - **Representations.** An Integer has one representation; a Fraction is `p/q` in lowest
//!   terms with `q >= 1` — `Fraction numerator: 1 denominator: 1` is a Fraction of its own
//!   (§1.5), while arithmetic answers an Integer when it is exact ([`Number::rational`]); a
//!   ScaledDecimal is an exact rational in lowest terms and its scale, the fraction digits it
//!   prints, which belongs to the representation and not to the value (the administrator's
//!   decision D175, §1.8.4 as revised by it); a Float is its binary64 datum, every NaN the one
//!   canonical NaN ([`canonical_float_bits`]).
//! - **Exactness.** Every finite number denotes an exact rational: an Integer is `n/1`, a
//!   Fraction `p/q`, a ScaledDecimal its rational whatever its scale, and a Float the dyadic
//!   rational its bits hold. Equality is equality of that rational, so `1 = 1.0`,
//!   `(1/2) = 0.5`, `1 = (Fraction numerator: 1 denominator: 1)`, `0s2 = 0`, `1.5s1 = (3/2)`,
//!   `1.5s1 = 1.5`, `1.5s1 = 1.50s2`,
//!   `(2 raisedTo: 64) = (2 raisedTo: 64) asFloat`, but `(1/3) ~= (1/3) asFloat` and
//!   `0.1 ~= (1/10)`.
//! - **Signed zero.** `0.0` and `-0.0` denote the same rational: equal, same hash.
//! - **NaN.** Every NaN equals every NaN and nothing else, so `=` stays reflexive (§1.5); the
//!   IEEE relation is [`ieee_equal`]. Each infinity equals only itself.
//! - **Hashing.** From the canonical exact value ([`Exact`]): equal numbers of different
//!   representations hash alike; NaN and the infinities hash from their kind.
//! - **Ordering.** [`numeric_compare`] is one total order consistent with `=`: finite numbers
//!   by exact value, the infinities below and above them, and every NaN above every other
//!   number and equal to every NaN. The IEEE comparisons are a separate protocol (§1.5).
//!
//! The canonical-key construction ([`Number::exact`]) is what §1.8.2 asks of a domain: the laws
//! (reflexivity, symmetry, transitivity, hash consistency) follow from the laws of `Exact`'s
//! structural equality, not from pairwise bridges.

use std::cmp::Ordering;
use std::fmt;

use crate::bigint::{Integer, mul_pow2};
use crate::domain::DomainId;
use crate::hash::Mixer;

/// A fraction in lowest terms with a positive denominator (the `Fraction` representation; a
/// denominator of one is a representation of its own, §1.5).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Rational {
    num: Integer,
    den: Integer,
}

impl Rational {
    /// Builds from parts already known to be in lowest terms with `den >= 1` (a completed
    /// Fraction).
    pub(crate) fn from_normalized(num: Integer, den: Integer) -> Rational {
        debug_assert!(den >= Integer::one());
        debug_assert!(num.gcd(&den) == Integer::one());
        Rational { num, den }
    }

    /// The numerator (carries the sign).
    pub fn numerator(&self) -> &Integer {
        &self.num
    }

    /// The denominator (positive).
    pub fn denominator(&self) -> &Integer {
        &self.den
    }
}

/// A member of the numeric domain in one of its representations.
#[derive(Clone, Debug)]
pub enum Number {
    /// A SmallInteger or LargeInteger.
    Integer(Integer),
    /// A Fraction in lowest terms.
    Fraction(Rational),
    /// A ScaledDecimal (§1.8.4 as the administrator's decision D175 revises it): its exact value,
    /// in lowest terms with denominator 1 for an integral value, and its scale, the number of
    /// fraction digits it prints. The scale takes no part in equality, hashing or order
    /// ([`Number::exact`] drops it); [`Number::scaled_decimal`] builds one.
    ScaledDecimal(Rational, u64),
    /// A Float (IEEE 754 binary64).
    Float(f64),
}

/// The canonical exact value of a number: the key of the numeric domain (§1.8.2).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Exact {
    /// `num / den`, reduced, `den >= 1` (`den = 1` for an integer).
    Rational(Integer, Integer),
    /// Any NaN.
    NaN,
    /// `+∞`.
    PositiveInfinity,
    /// `−∞`.
    NegativeInfinity,
}

/// Failures of exact arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithmeticError {
    /// Division by zero (`ZeroDivide`).
    ZeroDivide,
    /// A shift count beyond what any representation could hold.
    ShiftOutOfRange,
}

impl fmt::Display for ArithmeticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ArithmeticError::ZeroDivide => "division by zero",
            ArithmeticError::ShiftOutOfRange => "shift count out of range",
        })
    }
}

impl std::error::Error for ArithmeticError {}

/// The exact dyadic rational, NaN or infinity a Float denotes.
pub fn float_exact(f: f64) -> Exact {
    if f.is_nan() {
        return Exact::NaN;
    }
    if f.is_infinite() {
        return if f > 0.0 {
            Exact::PositiveInfinity
        } else {
            Exact::NegativeInfinity
        };
    }
    if f == 0.0 {
        return Exact::Rational(Integer::zero(), Integer::one());
    }
    let bits = f.abs().to_bits();
    let biased = (bits >> 52) & 0x7FF;
    let mut mantissa = bits & ((1u64 << 52) - 1);
    let mut exponent: i64 = if biased == 0 {
        -1074
    } else {
        mantissa |= 1u64 << 52;
        biased as i64 - 1075
    };
    let tz = mantissa.trailing_zeros() as i64;
    mantissa >>= tz;
    exponent += tz;
    let m = Integer::from_u64(mantissa);
    let m = if f < 0.0 { -&m } else { m };
    if exponent >= 0 {
        Exact::Rational(&m << exponent as u64, Integer::one())
    } else {
        Exact::Rational(m, Integer::pow2(exponent.unsigned_abs()))
    }
}

/// The nearest Float to `num / den` (`den > 0`), round to nearest even: ±infinity beyond the range,
/// a subnormal or zero below it. The quotient is taken to 55 or 56 bits, a remainder kept in the
/// lowest, but to no finer unit than 2^-1076, a quarter of the least subnormal: with those two bits
/// beyond the result's last, rounding first to a Float's 53 bits and then to the subnormals' unit
/// answers what one rounding does.
fn rational_to_f64(num: &Integer, den: &Integer) -> f64 {
    if num.is_zero() {
        return 0.0;
    }
    let a = num.abs();
    let shift = (55 + den.bit_length() as i64 - a.bit_length() as i64).min(1076);
    let (a2, b2) = if shift >= 0 {
        (&a << shift as u64, den.clone())
    } else {
        (a, den << shift.unsigned_abs())
    };
    let (q, r) = a2.div_rem_trunc(&b2).expect("den > 0");
    let mut quotient = q.to_i64().expect("at most 56 bits") as u64;
    if !r.is_zero() {
        quotient |= 1;
    }
    let magnitude = mul_pow2(quotient as f64, -shift);
    if num.is_negative() {
        -magnitude
    } else {
        magnitude
    }
}

impl Number {
    /// The canonical rational `num / den` as a Number: an Integer when `den` divides `num`,
    /// otherwise a reduced Fraction with positive denominator — what arithmetic and
    /// `Integer >> /` answer (§1.5).
    pub fn rational(num: Integer, den: Integer) -> Result<Number, ArithmeticError> {
        if den.is_zero() {
            return Err(ArithmeticError::ZeroDivide);
        }
        let g = num.gcd(&den);
        let (mut n, mut d) = (
            num.div_rem_trunc(&g).expect("gcd > 0").0,
            den.div_rem_trunc(&g).expect("gcd > 0").0,
        );
        if d.is_negative() {
            n = -&n;
            d = -&d;
        }
        Ok(if d == Integer::one() {
            Number::Integer(n)
        } else {
            Number::Fraction(Rational { num: n, den: d })
        })
    }

    /// The ScaledDecimal of the rational `num / den` and `scale` (`num / den` reduced, its
    /// denominator made positive; a denominator of 1 for an integral value).
    pub fn scaled_decimal(
        num: Integer,
        den: Integer,
        scale: u64,
    ) -> Result<Number, ArithmeticError> {
        let value = match Number::rational(num, den)? {
            Number::Integer(n) => Rational {
                num: n,
                den: Integer::one(),
            },
            Number::Fraction(r) => r,
            _ => unreachable!("Number::rational answers an Integer or a Fraction"),
        };
        Ok(Number::ScaledDecimal(value, scale))
    }

    /// The greatest scale a ScaledDecimal has: 1000 fraction digits, far beyond any decimal
    /// fixed-point use and few enough that printing a value at its scale, which computes ten to
    /// the power of the scale, stays cheap (§1.8.4 asks for a bound of at least 1000; D175). The
    /// literal and completion (and so every constructor, `asScaledDecimal:` and every arithmetic
    /// result) refuse a greater one; an object a crafted image holds with one is no number to
    /// `Values::number_of`, and `ScaledDecimal >> printOn:base:` prints it without its digits.
    /// `ScaledDecimal class >> maxScale` is the image's copy.
    pub const MAX_SCALE: u64 = 1000;

    /// A ScaledDecimal's literal text: its value with the fewest fraction digits that hold it
    /// exactly, then `s` and its scale (`1.5s2`, `-3.25s2`, `3s0`, `0s2`), which the lowering
    /// reads back to the same value and scale (its scale is the greater of the written one and
    /// the fraction digits, the administrator's decision D176). The digit count is the greater
    /// of the denominator's exponents of 2 and 5, found by at most a scale's worth of
    /// divisions, so no power of ten beyond the value's own digits is computed. `None` for any other number, for
    /// a scale above [`Number::MAX_SCALE`], and for a value no literal of its scale denotes: one
    /// whose denominator has another prime factor (`1s2 / 3`) or that needs more fraction
    /// digits than its scale (`1/8` with the scale 2).
    pub fn scaled_decimal_text(&self) -> Option<String> {
        let Number::ScaledDecimal(value, scale) = self else {
            return None;
        };
        let scale = *scale;
        if scale > Number::MAX_SCALE {
            return None;
        }
        let twos = value.den.trailing_zeros()?;
        if twos > scale {
            return None;
        }
        let five = Integer::from_u64(5);
        let mut rest = value.den.bit_shift(-i64::try_from(twos).ok()?);
        let mut fives = 0;
        while rest != Integer::one() {
            let (quotient, remainder) = rest.div_rem_trunc(&five)?;
            if !remainder.is_zero() || fives == scale {
                return None;
            }
            rest = quotient;
            fives += 1;
        }
        let digits = twos.max(fives);
        // num * 10^digits / den = num * 2^(digits - twos) * 5^(digits - fives).
        let mut units = value.num.bit_shift(i64::try_from(digits - twos).ok()?);
        for _ in fives..digits {
            units = &units * &five;
        }
        let digits = usize::try_from(digits).ok()?;
        let text = units.abs().to_string();
        let text = format!("{text:0>width$}", width = digits + 1);
        let (whole, fraction) = text.split_at(text.len() - digits);
        let sign = if units.is_negative() { "-" } else { "" };
        let point = if digits == 0 { "" } else { "." };
        Some(format!("{sign}{whole}{point}{fraction}s{scale}"))
    }

    /// The canonical exact value: a ScaledDecimal's without its scale.
    pub fn exact(&self) -> Exact {
        match self {
            Number::Integer(i) => Exact::Rational(i.clone(), Integer::one()),
            Number::Fraction(r) | Number::ScaledDecimal(r, _) => {
                Exact::Rational(r.num.clone(), r.den.clone())
            }
            Number::Float(f) => float_exact(*f),
        }
    }

    /// The nearest Float (`asFloat`): exact for Floats, round-to-nearest-even otherwise.
    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Integer(i) => i.to_f64(),
            Number::Fraction(r) | Number::ScaledDecimal(r, _) => rational_to_f64(&r.num, &r.den),
            Number::Float(f) => *f,
        }
    }

    /// `true` for a Float NaN.
    pub fn is_nan(&self) -> bool {
        matches!(self, Number::Float(f) if f.is_nan())
    }
}

/// IEEE `==`: `0.0 ieeeEquals: -0.0` is true, NaN is never equal (`floatCompare`).
pub fn ieee_equal(a: f64, b: f64) -> bool {
    a == b
}

/// The bits a Float holds (§1.8.4): the datum's own, except that every NaN becomes the one
/// canonical quiet NaN, so representation identity never depends on a NaN's payload.
pub fn canonical_float_bits(f: f64) -> u64 {
    if f.is_nan() {
        f64::NAN.to_bits()
    } else {
        f.to_bits()
    }
}

/// The eight IEEE 754 binary64 bytes of a Float, most significant first (`floatIeeeBytes`;
/// ADR-T01 E.2, F row H9; TESSERA's decision T12): the sign bit, the eleven exponent bits,
/// the 52 fraction bits, as TESSERA's float item — CBOR's binary64, major type 7, additional
/// information 27 — carries them. Every NaN has the canonical NaN's bytes, `7ff8000000000000`
/// ([`canonical_float_bits`], T12's NaN); `-0.0` keeps its sign bit.
pub fn float_ieee_bytes(f: f64) -> [u8; 8] {
    canonical_float_bits(f).to_be_bytes()
}

/// The Float whose IEEE 754 binary64 bytes, most significant first, `bytes` holds
/// (`floatFromIeeeBytes`; the inverse of [`float_ieee_bytes`]): the bits of any NaN — either
/// sign, quiet or signalling, any payload — give the canonical NaN, every other pattern its own
/// datum, so the bytes of every non-NaN Float round-trip.
pub fn float_from_ieee_bytes(bytes: [u8; 8]) -> f64 {
    let datum = f64::from_bits(u64::from_be_bytes(bytes));
    f64::from_bits(canonical_float_bits(datum))
}

/// Nearest binary64 of an Integer, round to nearest even, ±infinity when out of range
/// (`integerAsFloat`).
pub fn integer_as_float(i: &Integer) -> f64 {
    i.to_f64()
}

/// The Integer part toward zero; `None` for NaN and the infinities (`floatTruncated`).
pub fn float_truncated(f: f64) -> Option<Integer> {
    Integer::from_f64_trunc(f)
}

/// The domain equality relation: exact mathematical value across representations, every NaN
/// equal to every NaN, infinities equal to their own sign, `0.0 = -0.0`.
pub fn numeric_equal(a: &Number, b: &Number) -> bool {
    match (a, b) {
        (Number::Integer(x), Number::Integer(y)) => x == y,
        (Number::Float(x), Number::Float(y)) => (x.is_nan() && y.is_nan()) || x == y,
        (Number::Fraction(x), Number::Fraction(y))
        | (Number::Fraction(x), Number::ScaledDecimal(y, _))
        | (Number::ScaledDecimal(x, _), Number::Fraction(y))
        | (Number::ScaledDecimal(x, _), Number::ScaledDecimal(y, _)) => x == y,
        (Number::Integer(i), Number::Float(f)) | (Number::Float(f), Number::Integer(i)) => {
            f.is_finite() && f.fract() == 0.0 && Integer::from_f64_trunc(*f).as_ref() == Some(i)
        }
        // A Fraction or a ScaledDecimal against an Integer or a Float: by exact value, a
        // denominator-1 Fraction or an integral ScaledDecimal equal to its Integer and to an
        // integral Float, a ScaledDecimal whatever its scale (§1.5, §1.8.4).
        _ => a.exact() == b.exact(),
    }
}

/// The total order of the domain (§1.8.4), consistent with [`numeric_equal`]: finite numbers by
/// exact value, `-0.0` equal to `0.0`, negative infinity below and positive infinity above every
/// finite number, and every NaN above every other number and equal to every NaN. The IEEE
/// comparisons (`ieeeLessThan:` and its kin, §1.5) are a separate protocol.
pub fn numeric_compare(a: &Number, b: &Number) -> Ordering {
    match (a, b) {
        (Number::Integer(x), Number::Integer(y)) => x.cmp(y),
        (Number::Float(x), Number::Float(y)) if !x.is_nan() && !y.is_nan() => {
            x.partial_cmp(y).expect("two non-NaN floats are ordered")
        }
        _ => match (a.exact(), b.exact()) {
            (Exact::NaN, Exact::NaN) => Ordering::Equal,
            (Exact::NaN, _) => Ordering::Greater,
            (_, Exact::NaN) => Ordering::Less,
            (Exact::Rational(p1, q1), Exact::Rational(p2, q2)) => (&p1 * &q2).cmp(&(&p2 * &q1)),
            (x, y) if x == y => Ordering::Equal,
            (Exact::NegativeInfinity, _) | (_, Exact::PositiveInfinity) => Ordering::Less,
            _ => Ordering::Greater,
        },
    }
}

/// The domain hash: from the canonical exact value and the image salt, so that equal numbers
/// of any representation hash alike (§1.7.5, §1.8.2).
///
/// What it answers is defined by [`Number::exact`]: the bytes of the numerator and of the
/// denominator in lowest terms, or the kind of a NaN or an infinity. Each representation gives
/// them without building that value. Images and the frozen region hold these hashes, so no way
/// here may answer another.
pub fn numeric_hash(n: &Number, salt: u64) -> u32 {
    match n {
        Number::Integer(i) => integer_hash(&i.to_le_twos_complement(), salt),
        Number::Fraction(r) | Number::ScaledDecimal(r, _) => {
            let mut m = Mixer::new(salt, DomainId::NUMERIC);
            m.word(RATIONAL);
            m.bytes(&r.num.to_le_twos_complement());
            m.bytes(&r.den.to_le_twos_complement());
            m.finish()
        }
        Number::Float(f) => float_hash(*f, salt),
    }
}

/// The first word of a number's hash: the kind of its exact value ([`Exact`]).
const RATIONAL: u64 = 0;
const NAN: u64 = 1;
const POSITIVE_INFINITY: u64 = 2;
const NEGATIVE_INFINITY: u64 = 3;

/// [`numeric_hash`] of a Float, from its 64 bits. Every Float that a program computes is hashed when
/// it is completed, so this is on the path of all floating-point arithmetic.
///
/// The exact value of a finite Float is `m · 2^e` with an odd `m` of at most 53 bits, or zero: in
/// lowest terms `m · 2^e / 1`, or `m / 2^-e` for a negative `e`.
pub(crate) fn float_hash(f: f64, salt: u64) -> u32 {
    let mut m = Mixer::new(salt, DomainId::NUMERIC);
    let bits = f.to_bits();
    let fraction = bits & ((1u64 << 52) - 1);
    let biased = (bits >> 52) as i32 & 0x7FF;
    if biased == 0x7FF {
        m.word(match (fraction, f.is_sign_negative()) {
            (0, false) => POSITIVE_INFINITY,
            (0, true) => NEGATIVE_INFINITY,
            _ => NAN,
        });
        return m.finish();
    }
    m.word(RATIONAL);
    // A subnormal has the least exponent and no leading one.
    let (mantissa, exponent) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | 1 << 52, biased - 1075)
    };
    if mantissa == 0 {
        m.integer(0, 0);
        m.integer(1, 0);
        return m.finish();
    }
    let twos = mantissa.trailing_zeros();
    let odd = (mantissa >> twos) as i64;
    let odd = if f.is_sign_negative() { -odd } else { odd };
    let exponent = exponent + twos as i32;
    m.integer(odd, exponent.max(0) as u32);
    m.integer(1, exponent.min(0).unsigned_abs());
    m.finish()
}

/// [`numeric_hash`] of the Integer `value`.
pub(crate) fn small_integer_hash(value: i64, salt: u64) -> u32 {
    let mut m = Mixer::new(salt, DomainId::NUMERIC);
    m.word(RATIONAL);
    m.integer(value, 0);
    m.integer(1, 0);
    m.finish()
}

/// [`numeric_hash`] of the Integer whose minimal two's complement `bytes` holds, least significant byte first.
pub(crate) fn integer_hash(bytes: &[u8], salt: u64) -> u32 {
    let mut m = Mixer::new(salt, DomainId::NUMERIC);
    m.word(RATIONAL);
    m.bytes(bytes);
    m.integer(1, 0);
    m.finish()
}

/// The selectors of `integerArithmetic` (`corpus/PRIMITIVES.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntegerOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `//`: quotient toward negative infinity.
    FloorDiv,
    /// `\\`: remainder with the divisor's sign.
    FloorMod,
    /// `quo:`: quotient toward zero.
    Quo,
    /// `rem:`: remainder with the receiver's sign.
    Rem,
    /// `bitAnd:`
    BitAnd,
    /// `bitOr:`
    BitOr,
    /// `bitXor:`
    BitXor,
    /// `bitShift:`: left for a positive argument, arithmetic right for a negative one.
    BitShift,
}

/// The bits that `bitShift: count` shifts by, or `None` where they are more than 2^40 to the left or
/// beyond an `i64`: more than any representation could hold.
pub fn shift_count(count: &Integer) -> Option<i64> {
    count.to_i64().filter(|&bits| bits <= 1 << 40)
}

/// Exact Integer arithmetic on any two Integers (`integerArithmetic`). The result is an
/// [`Integer`]; the caller normalises it to a SmallInteger when it fits
/// ([`Integer::to_small_integer`]). It is built in memory, whatever its length: for a shift to the
/// left that follows from a number, so the primitive asks the heap first
/// ([`Values::alloc_shifted`](crate::Values::alloc_shifted)).
pub fn integer_arithmetic(
    op: IntegerOp,
    a: &Integer,
    b: &Integer,
) -> Result<Integer, ArithmeticError> {
    Ok(match op {
        IntegerOp::Add => a + b,
        IntegerOp::Sub => a - b,
        IntegerOp::Mul => a * b,
        IntegerOp::FloorDiv => a.div_rem_floor(b).ok_or(ArithmeticError::ZeroDivide)?.0,
        IntegerOp::FloorMod => a.div_rem_floor(b).ok_or(ArithmeticError::ZeroDivide)?.1,
        IntegerOp::Quo => a.div_rem_trunc(b).ok_or(ArithmeticError::ZeroDivide)?.0,
        IntegerOp::Rem => a.div_rem_trunc(b).ok_or(ArithmeticError::ZeroDivide)?.1,
        IntegerOp::BitAnd => a & b,
        IntegerOp::BitOr => a | b,
        IntegerOp::BitXor => a ^ b,
        IntegerOp::BitShift => {
            let n = shift_count(b).ok_or(ArithmeticError::ShiftOutOfRange)?;
            a.bit_shift(n)
        }
    })
}

/// Exact ordering of two Integers (`integerCompare`).
pub fn integer_compare(a: &Integer, b: &Integer) -> Ordering {
    a.cmp(b)
}

/// The shortest decimal that reads back as `f` (`floatPrintString`): positional notation for
/// `1e-4 <= |f| < 1e16`, otherwise `d.ddde±N`; always with a fractional part; the special values
/// print as `-0.0`, `Infinity`, `-Infinity` and `NaN`.
pub fn float_print_string(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    let scientific = format!("{:e}", f.abs());
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("LowerExp has an exponent");
    let exponent: i32 = exponent.parse().expect("decimal exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let mut out = String::new();
    if f < 0.0 {
        out.push('-');
    }
    if (-4..16).contains(&exponent) {
        if exponent >= 0 {
            let int_len = exponent as usize + 1;
            if digits.len() <= int_len {
                out.push_str(&digits);
                out.extend(std::iter::repeat_n('0', int_len - digits.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits[..int_len]);
                out.push('.');
                out.push_str(&digits[int_len..]);
            }
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
            out.push_str(&digits);
        }
    } else {
        out.push_str(&digits[..1]);
        out.push('.');
        if digits.len() > 1 {
            out.push_str(&digits[1..]);
        } else {
            out.push('0');
        }
        out.push('e');
        out.push_str(&exponent.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(v: i64) -> Number {
        Number::Integer(Integer::from_i64(v))
    }

    fn frac(n: i64, d: i64) -> Number {
        Number::rational(Integer::from_i64(n), Integer::from_i64(d)).unwrap()
    }

    fn fl(f: f64) -> Number {
        Number::Float(f)
    }

    /// A Fraction kept in lowest terms with whatever denominator, `n/1` included (§1.5:
    /// `Fraction numerator: 1 denominator: 1`).
    fn unreduced(n: i64, d: i64) -> Number {
        Number::Fraction(Rational::from_normalized(
            Integer::from_i64(n),
            Integer::from_i64(d),
        ))
    }

    #[test]
    fn exact_cross_representation_equality() {
        assert!(numeric_equal(&int(1), &fl(1.0)));
        assert!(numeric_equal(&frac(1, 2), &fl(0.5)));
        assert!(!numeric_equal(&frac(1, 3), &fl(1.0 / 3.0)));
        assert!(!numeric_equal(&fl(0.1), &frac(1, 10)));
        assert!(numeric_equal(&fl(0.0), &fl(-0.0)));
        assert!(numeric_equal(&fl(-0.0), &int(0)));
        assert!(numeric_equal(&fl(f64::NAN), &fl(f64::NAN)));
        assert!(numeric_equal(&fl(f64::NAN), &fl(-f64::NAN)));
        assert!(!numeric_equal(&fl(f64::NAN), &fl(1.0)));
        assert!(!numeric_equal(&fl(f64::NAN), &int(0)));
        assert!(numeric_equal(&fl(f64::INFINITY), &fl(f64::INFINITY)));
        assert!(!numeric_equal(&fl(f64::INFINITY), &fl(f64::NEG_INFINITY)));
        assert!(!numeric_equal(&fl(f64::INFINITY), &int(1)));
        let large = Number::Integer(Integer::pow2(64));
        assert!(numeric_equal(&large, &fl(18_446_744_073_709_551_616.0)));
        assert!(!numeric_equal(
            &large,
            &fl(18_446_744_073_709_551_616.0 * 2.0)
        ));
        assert!(numeric_equal(&frac(-3, 4), &fl(-0.75)));
        assert!(!numeric_equal(&frac(3, 4), &int(0)));
        assert!(!numeric_equal(&int(2), &frac(5, 2)));
        assert!(numeric_equal(&frac(5, 2), &frac(10, 4)));
        assert!(!ieee_equal(f64::NAN, f64::NAN));
        assert!(ieee_equal(0.0, -0.0));
        // The smallest subnormal and huge floats are exact rationals too.
        let tiny = f64::from_bits(1);
        assert_eq!(
            float_exact(tiny),
            Exact::Rational(Integer::one(), Integer::pow2(1074))
        );
        assert_eq!(
            float_exact(f64::MAX),
            Exact::Rational(
                &(&Integer::pow2(53) - &Integer::one()) << 971,
                Integer::one()
            )
        );
        assert_eq!(
            float_exact(-0.0),
            Exact::Rational(Integer::zero(), Integer::one())
        );
        assert_eq!(
            float_exact(-0.75),
            Exact::Rational(Integer::from_i64(-3), Integer::from_i64(4))
        );
    }

    #[test]
    fn equal_numbers_hash_alike_and_specials_differ() {
        let salt = 0xABCD;
        let pairs = [
            (int(4), fl(4.0)),
            (frac(1, 2), fl(0.5)),
            (fl(0.0), fl(-0.0)),
            (fl(0.0), int(0)),
            (fl(f64::NAN), fl(-f64::NAN)),
            (
                Number::Integer(Integer::pow2(64)),
                fl(18_446_744_073_709_551_616.0),
            ),
            (frac(-7, 8), fl(-0.875)),
        ];
        for (a, b) in &pairs {
            assert!(numeric_equal(a, b), "{a:?} = {b:?}");
            assert_eq!(
                numeric_hash(a, salt),
                numeric_hash(b, salt),
                "{a:?} hash {b:?}"
            );
        }
        let distinct = [
            int(0),
            int(1),
            int(-1),
            frac(1, 2),
            frac(1, 3),
            fl(0.1),
            fl(f64::NAN),
            fl(f64::INFINITY),
            fl(f64::NEG_INFINITY),
            Number::Integer(Integer::pow2(64)),
        ];
        for (i, a) in distinct.iter().enumerate() {
            for b in &distinct[i + 1..] {
                assert!(!numeric_equal(a, b), "{a:?} ~= {b:?}");
                assert_ne!(
                    numeric_hash(a, salt),
                    numeric_hash(b, salt),
                    "{a:?} vs {b:?}"
                );
            }
        }
        assert_ne!(numeric_hash(&int(1), 1), numeric_hash(&int(1), 2), "salted");
        for bits in [1, 7, 8, 9, 62, 63, 64, 65, 200, 4096] {
            for number in [
                Integer::pow2(bits),
                -&Integer::pow2(bits),
                &Integer::pow2(bits) - &Integer::one(),
                &Integer::from_i64(-1) - &Integer::pow2(bits),
            ] {
                let bytes = number.to_le_twos_complement();
                let hash = numeric_hash(&Number::Integer(number), salt);
                assert_eq!(integer_hash(&bytes, salt), hash, "{bits}");
            }
        }
    }

    /// The definition of [`numeric_hash`], from the exact value as [`Number::exact`] builds it.
    fn hash_of_exact(exact: &Exact, salt: u64) -> u32 {
        let mut m = Mixer::new(salt, DomainId::NUMERIC);
        match exact {
            Exact::Rational(num, den) => {
                m.word(0);
                m.bytes(&num.to_le_twos_complement());
                m.bytes(&den.to_le_twos_complement());
            }
            Exact::NaN => m.word(1),
            Exact::PositiveInfinity => m.word(2),
            Exact::NegativeInfinity => m.word(3),
        }
        m.finish()
    }

    /// Images hold these hashes, so the way from a Float's bits must answer what its exact value
    /// does: every exponent with the least, the greatest and each single bit of the fraction, which
    /// are all lengths of the odd part, and some fractions at random.
    #[test]
    fn a_float_hashes_as_its_exact_value_does() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let top = (1u64 << 52) - 1;
        for biased in 0..=0x7FF_u64 {
            let mut fractions = vec![0, top];
            for bit in 0..52 {
                // A single bit; it and all above it; it, and what is random above it.
                let above = top >> bit << bit;
                fractions.extend([1 << bit, above, random() & above | 1 << bit]);
            }
            for fraction in fractions {
                for sign in [0, 1 << 63] {
                    let f = f64::from_bits(sign | biased << 52 | fraction);
                    let salt = random();
                    let expected = hash_of_exact(&float_exact(f), salt);
                    assert_eq!(float_hash(f, salt), expected, "{:#x}", f.to_bits());
                    assert_eq!(numeric_hash(&fl(f), salt), expected, "{:#x}", f.to_bits());
                }
            }
        }
    }

    #[test]
    fn every_other_number_hashes_as_its_exact_value_does() {
        let salt = 0x1234_5678_9ABC_DEF0;
        for value in [0, 1, -1, 127, 128, -128, -129, 1 << 53, i64::MAX, i64::MIN] {
            let expected = hash_of_exact(&int(value).exact(), salt);
            assert_eq!(small_integer_hash(value, salt), expected, "{value}");
            assert_eq!(numeric_hash(&int(value), salt), expected, "{value}");
        }
        let long = &Integer::pow2(700) + &Integer::one();
        for number in [
            Number::Integer(long.clone()),
            Number::rational(-&long, Integer::pow2(90)).unwrap(),
            Number::scaled_decimal(long, Integer::from_i64(1000), 3).unwrap(),
            unreduced(5, 1),
            sd(-3, 2, 1),
        ] {
            let expected = hash_of_exact(&number.exact(), salt);
            assert_eq!(numeric_hash(&number, salt), expected, "{number:?}");
        }
    }

    #[test]
    fn ordering_is_exact_total_and_puts_nan_last() {
        use Ordering::{Equal, Greater, Less};
        assert_eq!(numeric_compare(&int(1), &fl(1.5)), Less);
        // The double nearest to one third lies below it; 2/3 rounds down as well; 1/10 rounds up
        // (0.1 > 1/10).
        assert_eq!(numeric_compare(&frac(1, 3), &fl(1.0 / 3.0)), Greater);
        assert_eq!(numeric_compare(&frac(2, 3), &fl(2.0 / 3.0)), Greater);
        assert_eq!(numeric_compare(&frac(1, 10), &fl(0.1)), Less);
        assert_eq!(numeric_compare(&fl(0.1), &frac(1, 10)), Greater);
        assert_eq!(numeric_compare(&fl(0.5), &frac(1, 2)), Equal);
        assert_eq!(numeric_compare(&fl(-0.0), &fl(0.0)), Equal);
        assert_eq!(numeric_compare(&fl(-0.0), &int(0)), Equal);
        // NaN is above every other number and equal to every NaN (§1.8.4).
        assert_eq!(numeric_compare(&fl(f64::NAN), &int(1)), Greater);
        assert_eq!(numeric_compare(&int(1), &fl(f64::NAN)), Less);
        assert_eq!(numeric_compare(&fl(f64::INFINITY), &fl(f64::NAN)), Less);
        assert_eq!(numeric_compare(&fl(f64::NAN), &fl(-f64::NAN)), Equal);
        assert_eq!(numeric_compare(&fl(f64::NEG_INFINITY), &int(1)), Less);
        assert_eq!(numeric_compare(&fl(f64::INFINITY), &frac(1, 2)), Greater);
        assert_eq!(numeric_compare(&frac(1, 2), &fl(f64::INFINITY)), Less);
        assert_eq!(
            numeric_compare(&fl(f64::INFINITY), &fl(f64::INFINITY)),
            Equal
        );
        assert_eq!(
            numeric_compare(&Number::Integer(Integer::pow2(64)), &fl(1e19)),
            Greater
        );
        // Integers beyond the floating-point range stay between the infinities.
        let huge = Number::Integer(Integer::pow2(2000));
        assert_eq!(numeric_compare(&fl(f64::INFINITY), &huge), Greater);
        assert_eq!(numeric_compare(&huge, &fl(f64::INFINITY)), Less);
        assert_eq!(numeric_compare(&fl(f64::NEG_INFINITY), &huge), Less);
        assert_eq!(
            numeric_compare(&fl(f64::NEG_INFINITY), &fl(f64::NEG_INFINITY)),
            Equal
        );
        assert_eq!(
            numeric_compare(&fl(f64::NEG_INFINITY), &fl(f64::INFINITY)),
            Less
        );
        // Consistent with equality and total: exactly one of <, =, > for every pair.
        let numbers = [
            int(0),
            int(1),
            int(-1),
            frac(1, 3),
            fl(1.0 / 3.0),
            fl(0.0),
            fl(-0.0),
            fl(f64::NAN),
            fl(f64::INFINITY),
            fl(f64::NEG_INFINITY),
            huge.clone(),
            unreduced(1, 1),
        ];
        for a in &numbers {
            for b in &numbers {
                let order = numeric_compare(a, b);
                assert_eq!(order == Equal, numeric_equal(a, b), "{a:?} vs {b:?}");
                assert_eq!(order.reverse(), numeric_compare(b, a), "{a:?} vs {b:?}");
            }
        }
    }

    fn sd(n: i64, d: i64, scale: u64) -> Number {
        Number::scaled_decimal(Integer::from_i64(n), Integer::from_i64(d), scale).unwrap()
    }

    /// D175 (§1.8.4 as revised): a ScaledDecimal is its exact value to equality, hashing and
    /// order, whatever its scale (F-34.3-231, F-34.3-232, F-34.3-233).
    #[test]
    fn a_scaled_decimal_is_its_exact_value_whatever_its_scale() {
        use Ordering::{Equal, Greater, Less};
        let salt = 0x5EED;
        // 0s2 = 0, 1.5s1 = (3/2), 1.5s1 = 1.5, 1.5s1 = 1.50s2, 0s2 = -0.0, 1s2 = (1/1).
        let pairs = [
            (sd(0, 1, 2), int(0)),
            (sd(15, 10, 1), frac(3, 2)),
            (sd(15, 10, 1), fl(1.5)),
            (sd(15, 10, 1), sd(150, 100, 2)),
            (sd(0, 1, 2), fl(-0.0)),
            (sd(1, 1, 2), unreduced(1, 1)),
            (sd(-325, 100, 2), frac(-13, 4)),
        ];
        for (a, b) in &pairs {
            assert!(numeric_equal(a, b) && numeric_equal(b, a), "{a:?} = {b:?}");
            assert_eq!(
                numeric_hash(a, salt),
                numeric_hash(b, salt),
                "{a:?} hash {b:?}"
            );
            assert_eq!(numeric_compare(a, b), Equal, "{a:?} vs {b:?}");
        }
        assert!(!numeric_equal(&sd(1, 3, 2), &fl(1.0 / 3.0)));
        assert!(!numeric_equal(&sd(1, 10, 1), &fl(0.1)));
        assert_eq!(numeric_compare(&sd(15, 10, 1), &int(2)), Less);
        assert_eq!(numeric_compare(&int(2), &sd(15, 10, 1)), Greater);
        assert_eq!(numeric_compare(&sd(1, 10, 1), &fl(0.1)), Less);
        assert_eq!(numeric_compare(&sd(1, 3, 2), &frac(1, 3)), Equal);
        // The scale is the representation's alone, however large: no digits are computed.
        let huge_scale = sd(15, 10, u64::MAX >> 4);
        assert!(numeric_equal(&huge_scale, &sd(3, 2, 0)));
        assert_eq!(
            numeric_hash(&huge_scale, salt),
            numeric_hash(&fl(1.5), salt)
        );
        assert_eq!(huge_scale.to_f64(), 1.5);
        // Huge values: beyond the floating-point range, still between the infinities.
        let beyond = Number::scaled_decimal(Integer::pow2(2000), Integer::one(), 2).unwrap();
        assert_eq!(numeric_compare(&beyond, &fl(f64::INFINITY)), Less);
        assert_eq!(numeric_compare(&fl(f64::NEG_INFINITY), &beyond), Less);
        assert_eq!(
            numeric_compare(&beyond, &Number::Integer(Integer::pow2(2000))),
            Equal
        );
        // NaN against a ScaledDecimal: unequal, above it, hashed apart.
        assert!(!numeric_equal(&fl(f64::NAN), &sd(0, 1, 2)));
        assert_eq!(numeric_compare(&fl(f64::NAN), &sd(15, 10, 1)), Greater);
        assert_eq!(numeric_compare(&sd(15, 10, 1), &fl(f64::NAN)), Less);
        assert_ne!(
            numeric_hash(&fl(f64::NAN), salt),
            numeric_hash(&sd(0, 1, 2), salt)
        );
        // Normalised on construction: lowest terms, a positive denominator, 1 for an integer.
        assert!(matches!(sd(150, -100, 2), Number::ScaledDecimal(r, 2)
            if r.numerator() == &Integer::from_i64(-3) && r.denominator() == &Integer::from_i64(2)));
        assert!(matches!(sd(300, 100, 2), Number::ScaledDecimal(r, 2)
            if r.numerator() == &Integer::from_i64(3) && r.denominator() == &Integer::one()));
        assert_eq!(
            Number::scaled_decimal(Integer::one(), Integer::zero(), 2).err(),
            Some(ArithmeticError::ZeroDivide)
        );
        assert!(!sd(1, 2, 1).is_nan());
        // The trichotomy across all five representations.
        let numbers = [
            int(0),
            int(2),
            frac(3, 2),
            fl(1.5),
            fl(-0.0),
            fl(f64::NAN),
            fl(f64::INFINITY),
            fl(f64::NEG_INFINITY),
            unreduced(2, 1),
            sd(0, 1, 2),
            sd(15, 10, 1),
            sd(150, 100, 2),
            sd(2, 1, 3),
            sd(1, 3, 2),
            huge_scale.clone(),
            beyond,
        ];
        for a in &numbers {
            for b in &numbers {
                let order = numeric_compare(a, b);
                assert_eq!(order == Equal, numeric_equal(a, b), "{a:?} vs {b:?}");
                assert_eq!(order.reverse(), numeric_compare(b, a), "{a:?} vs {b:?}");
                if numeric_equal(a, b) {
                    assert_eq!(
                        numeric_hash(a, salt),
                        numeric_hash(b, salt),
                        "{a:?} vs {b:?}"
                    );
                }
            }
        }
        // The literal text reads back: the fewest fraction digits, then the scale; nothing for
        // a value finer than its scale or with a scale beyond the bound.
        let text = |n: i64, d: i64, scale| sd(n, d, scale).scaled_decimal_text();
        assert_eq!(text(3, 2, 2).as_deref(), Some("1.5s2"));
        assert_eq!(text(3, 2, 1).as_deref(), Some("1.5s1"));
        assert_eq!(text(-13, 4, 2).as_deref(), Some("-3.25s2"));
        assert_eq!(text(3, 1, 0).as_deref(), Some("3s0"));
        assert_eq!(text(0, 1, 2).as_deref(), Some("0s2"));
        assert_eq!(text(-1, 100, 3).as_deref(), Some("-0.01s3"));
        assert_eq!(text(1, 80, 4).as_deref(), Some("0.0125s4"));
        assert_eq!(text(7, 5, 1000).as_deref(), Some("1.4s1000"));
        assert_eq!(text(1, 3, 2), None, "one third has no literal");
        assert_eq!(text(1, 8, 2), None, "0.125 needs three digits");
        assert_eq!(text(1, 25, 1), None, "0.04 needs two digits");
        assert_eq!(text(3, 2, Number::MAX_SCALE + 1), None, "beyond the bound");
        assert_eq!(
            huge_scale.scaled_decimal_text(),
            None,
            "beyond the bound, not computed"
        );
        let finest = Number::scaled_decimal(Integer::one(), Integer::pow2(1000), 1000).unwrap();
        let finest = finest
            .scaled_decimal_text()
            .expect("1000 digits at the scale 1000");
        assert!(
            finest.starts_with("0.000") && finest.ends_with("5s1000"),
            "{finest}"
        );
        assert_eq!(finest.len(), "0.".len() + 1000 + "s1000".len());
        let coarser = Number::scaled_decimal(Integer::one(), Integer::pow2(1000), 999).unwrap();
        assert_eq!(coarser.scaled_decimal_text(), None);
        assert_eq!(
            Number::Fraction(Rational::from_normalized(
                Integer::one(),
                Integer::from_u64(2)
            ))
            .scaled_decimal_text(),
            None
        );
    }

    #[test]
    fn a_denominator_one_fraction_is_its_integer_by_value() {
        let one = unreduced(1, 1);
        assert!(numeric_equal(&one, &int(1)) && numeric_equal(&int(1), &one));
        assert!(numeric_equal(&one, &fl(1.0)) && numeric_equal(&fl(1.0), &one));
        assert!(!numeric_equal(&one, &int(2)) && !numeric_equal(&one, &frac(1, 2)));
        assert_eq!(numeric_hash(&one, 7), numeric_hash(&int(1), 7));
        assert_eq!(numeric_hash(&one, 7), numeric_hash(&fl(1.0), 7));
    }

    #[test]
    fn every_nan_has_one_representation() {
        assert_eq!(
            canonical_float_bits(f64::NAN),
            canonical_float_bits(-f64::NAN)
        );
        assert_eq!(
            canonical_float_bits(f64::NAN),
            canonical_float_bits(f64::from_bits(0x7FF0_0000_0000_0001))
        );
        assert_ne!(canonical_float_bits(0.0), canonical_float_bits(-0.0));
        assert_eq!(canonical_float_bits(1.5), 1.5f64.to_bits());
    }

    #[test]
    fn fraction_normalisation() {
        assert!(
            matches!(frac(2, 4), Number::Fraction(r) if r.numerator() == &Integer::from_i64(1) && r.denominator() == &Integer::from_i64(2))
        );
        assert!(matches!(frac(4, 2), Number::Integer(i) if i == Integer::from_i64(2)));
        assert!(
            matches!(frac(-1, -2), Number::Fraction(r) if r.numerator() == &Integer::from_i64(1))
        );
        assert!(
            matches!(frac(1, -2), Number::Fraction(r) if r.numerator() == &Integer::from_i64(-1) && r.denominator() == &Integer::from_i64(2))
        );
        assert!(matches!(frac(0, 5), Number::Integer(i) if i.is_zero()));
        assert!(matches!(frac(-6, 3), Number::Integer(i) if i == Integer::from_i64(-2)));
        assert_eq!(
            Number::rational(Integer::one(), Integer::zero()).err(),
            Some(ArithmeticError::ZeroDivide)
        );
        assert_eq!(frac(1, 2).to_f64(), 0.5);
        assert_eq!(frac(1, 3).to_f64(), 1.0 / 3.0);
        assert_eq!(frac(-2, 3).to_f64(), -2.0 / 3.0);
        assert_eq!(frac(1, 10).to_f64(), 0.1);
        assert_eq!(frac(22, 7).to_f64(), 22.0 / 7.0);
        let huge = Number::rational(Integer::pow2(1100), Integer::from_i64(3)).unwrap();
        assert_eq!(huge.to_f64(), f64::INFINITY);
        let tiny = Number::rational(Integer::one(), Integer::pow2(1100)).unwrap();
        assert_eq!(tiny.to_f64(), 0.0);
        assert_eq!(int(7).to_f64(), 7.0);
        assert!(fl(f64::NAN).is_nan() && !int(1).is_nan());
        assert_eq!(ArithmeticError::ZeroDivide.to_string(), "division by zero");
    }

    /// `asFloat` rounds once, to nearest even, over the whole range: decimal fractions of every
    /// magnitude against the parser of `f64`, which is correctly rounded, and the ends themselves.
    #[test]
    fn a_rational_converts_to_the_nearest_float_at_both_ends_of_the_range() {
        let ten = Integer::from_i64(10);
        let mut powers = vec![Integer::one()];
        while powers.len() <= 400 {
            powers.push(powers.last().unwrap() * &ten);
        }
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for round in 0..20_000usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let mantissa = state >> (round % 60);
            let num = Integer::from_u64(mantissa);
            // Every exponent from below the least subnormal to beyond the greatest Float.
            let e = (round * 7919 % 680) as i64 - 350;
            let expected: f64 = format!("{mantissa}e{e}").parse().unwrap();
            let up = (e + 350).unsigned_abs() as usize;
            let (num, den) = if up >= 350 {
                (&num * &powers[up - 350 + 7], powers[7].clone())
            } else {
                (num, powers[350 - up].clone())
            };
            assert_eq!(rational_to_f64(&num, &den), expected, "{mantissa}e{e}");
            assert_eq!(rational_to_f64(&-&num, &den), -expected, "-{mantissa}e{e}");
        }

        let least = f64::from_bits(1);
        let unit = |bits: i64| &Integer::from_i64(bits) << 60;
        let of = |num: &Integer, power: u64| rational_to_f64(num, &Integer::pow2(power + 60));
        let one = Integer::one();
        // Ties and their neighbours at the least subnormal: 1/2, 3/2 and 5/2 of it.
        assert_eq!(of(&unit(1), 1075), 0.0);
        assert_eq!(of(&(&unit(1) + &one), 1075), least);
        assert_eq!(of(&(&unit(3) - &one), 1075), least, "rounded once");
        assert_eq!(of(&unit(3), 1075), 2.0 * least);
        assert_eq!(of(&unit(5), 1075), 2.0 * least);
        assert_eq!(of(&(&unit(5) + &one), 1075), 3.0 * least, "rounded once");
        assert_eq!(rational_to_f64(&one, &Integer::pow2(5000)), 0.0);
        // The least normal Float and the tie beneath it.
        let normal = &Integer::pow2(54) - &one;
        assert_eq!(
            rational_to_f64(&normal, &Integer::pow2(1076)),
            f64::MIN_POSITIVE
        );
        assert_eq!(
            rational_to_f64(&one, &Integer::pow2(1022)),
            f64::MIN_POSITIVE
        );
        // The greatest Float: half a unit beyond it is infinity, anything less is it.
        let three = Integer::from_i64(3);
        let tie = &Integer::pow2(1024) - &Integer::pow2(970);
        assert_eq!(rational_to_f64(&(&tie * &three), &three), f64::INFINITY);
        assert_eq!(
            rational_to_f64(&(&(&tie * &three) - &one), &three),
            f64::MAX
        );
        assert_eq!(
            rational_to_f64(&-&(&tie * &three), &three),
            f64::NEG_INFINITY
        );
        // Both parts beyond the range, and a quotient within it.
        let beyond = Integer::pow2(3000);
        assert_eq!(rational_to_f64(&(&beyond + &one), &beyond), 1.0);
        assert_eq!(
            rational_to_f64(&(&beyond + &one), &(&beyond * &three)),
            1.0 / 3.0
        );
    }

    #[test]
    fn integer_ops_by_selector() {
        let (a, b) = (Integer::from_i64(-7), Integer::from_i64(2));
        let run = |op| integer_arithmetic(op, &a, &b).unwrap().to_i64().unwrap();
        assert_eq!(run(IntegerOp::Add), -5);
        assert_eq!(run(IntegerOp::Sub), -9);
        assert_eq!(run(IntegerOp::Mul), -14);
        assert_eq!(run(IntegerOp::FloorDiv), -4);
        assert_eq!(run(IntegerOp::FloorMod), 1);
        assert_eq!(run(IntegerOp::Quo), -3);
        assert_eq!(run(IntegerOp::Rem), -1);
        assert_eq!(run(IntegerOp::BitAnd), 0);
        assert_eq!(run(IntegerOp::BitOr), -5);
        assert_eq!(run(IntegerOp::BitXor), -5);
        assert_eq!(run(IntegerOp::BitShift), -28);
        assert_eq!(
            integer_arithmetic(IntegerOp::BitShift, &a, &Integer::from_i64(-1)).unwrap(),
            Integer::from_i64(-4)
        );
        for op in [
            IntegerOp::FloorDiv,
            IntegerOp::FloorMod,
            IntegerOp::Quo,
            IntegerOp::Rem,
        ] {
            assert_eq!(
                integer_arithmetic(op, &a, &Integer::zero()),
                Err(ArithmeticError::ZeroDivide)
            );
        }
        assert_eq!(
            integer_arithmetic(IntegerOp::BitShift, &a, &Integer::pow2(70)),
            Err(ArithmeticError::ShiftOutOfRange)
        );
        let count = |bits: i64| shift_count(&Integer::from_i64(bits));
        assert_eq!(count(1 << 40), Some(1 << 40));
        assert_eq!(count((1 << 40) + 1), None);
        assert_eq!(count(i64::MIN), Some(i64::MIN));
        assert_eq!(integer_compare(&a, &b), Ordering::Less);
        assert_eq!(
            integer_as_float(&Integer::pow2(64)),
            18_446_744_073_709_551_616.0
        );
        assert_eq!(float_truncated(-2.5), Some(Integer::from_i64(-2)));
        assert_eq!(float_truncated(f64::INFINITY), None);
    }

    #[test]
    fn float_printing_is_shortest_and_round_trips() {
        let cases = [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e100, "1.0e100"),
            (-0.0, "-0.0"),
            (0.0, "0.0"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::NAN, "NaN"),
            (123.456, "123.456"),
            (100.0, "100.0"),
            (1e15, "1000000000000000.0"),
            (1e16, "1.0e16"),
            (0.0001, "0.0001"),
            (0.00001, "1.0e-5"),
            (-1.5e-7, "-1.5e-7"),
            (18_446_744_073_709_551_616.0, "1.8446744073709552e19"),
            (2.5, "2.5"),
            (1.0 / 3.0, "0.3333333333333333"),
            (f64::MAX, "1.7976931348623157e308"),
            (f64::from_bits(1), "5.0e-324"),
            (-42.0, "-42.0"),
        ];
        for (f, s) in cases {
            assert_eq!(float_print_string(f), s, "{f}");
        }
        let mut s = 0x1234_5678_u64;
        for _ in 0..20_000 {
            s = mt_heap::mix64(s.wrapping_add(0x9E37_79B9_7F4A_7C15));
            let f = f64::from_bits(s);
            let text = float_print_string(f);
            let back: f64 = text.parse().unwrap_or_else(|_| panic!("{text}"));
            if f.is_nan() {
                assert!(back.is_nan());
            } else {
                assert_eq!(back.to_bits(), f.to_bits(), "{text}");
            }
            assert!(
                text.contains('.') || f.is_nan() || f.is_infinite(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_floats_ieee_bytes_are_big_endian_and_every_nan_is_the_canonical_one() {
        // ADR-T01 E.2, F row H9 (TESSERA's decision T12): the bytes of 0.0, -0.0, 1.5, the
        // largest and the smallest normal, the smallest subnormal and both infinities, most
        // significant first, and each back to its datum; T12's one NaN is 7ff8000000000000, and
        // the bytes of every other NaN build it.
        let cases: [(f64, u64); 8] = [
            (0.0, 0x0000_0000_0000_0000),
            (-0.0, 0x8000_0000_0000_0000),
            (1.5, 0x3FF8_0000_0000_0000),
            (f64::MAX, 0x7FEF_FFFF_FFFF_FFFF),
            (f64::MIN_POSITIVE, 0x0010_0000_0000_0000),
            (f64::from_bits(1), 0x0000_0000_0000_0001),
            (f64::INFINITY, 0x7FF0_0000_0000_0000),
            (f64::NEG_INFINITY, 0xFFF0_0000_0000_0000),
        ];
        for (f, bits) in cases {
            let bytes = float_ieee_bytes(f);
            assert_eq!(bytes, bits.to_be_bytes(), "{f}");
            assert_eq!(float_from_ieee_bytes(bytes).to_bits(), f.to_bits(), "{f}");
        }
        assert_eq!(float_ieee_bytes(-0.0)[0], 0x80, "the sign bit comes first");
        assert_eq!(
            float_ieee_bytes(f64::NAN),
            [0x7F, 0xF8, 0, 0, 0, 0, 0, 0],
            "T12's NaN"
        );
        for nan in [
            0x7FF8_0000_0000_0000_u64,
            0xFFF8_0000_0000_0000,
            0x7FF0_0000_0000_0001,
            0xFFFF_FFFF_FFFF_FFFF,
            0x7FF4_0000_0000_0000,
        ] {
            let built = float_from_ieee_bytes(nan.to_be_bytes());
            assert_eq!(built.to_bits(), 0x7FF8_0000_0000_0000, "{nan:#x}");
            assert_eq!(
                float_ieee_bytes(f64::from_bits(nan)),
                float_ieee_bytes(f64::NAN)
            );
        }
        let mut s = 0x9E37_79B9_u64;
        for _ in 0..20_000 {
            s = mt_heap::mix64(s.wrapping_add(0x9E37_79B9_7F4A_7C15));
            let f = f64::from_bits(s);
            let back = float_from_ieee_bytes(float_ieee_bytes(f));
            assert_eq!(back.to_bits(), canonical_float_bits(f), "{s:#x}");
        }
    }
}
