//! The privileged numeric domain (§1.5, §1.8; `Number` class comment; `corpus/PRIMITIVES.md`
//! "Numbers"): one domain-wide equality relation and hash over the four admitted
//! representations, plus the pure arithmetic the interpreter's `integerArithmetic`,
//! `integerCompare`, `integerAsFloat`, `floatTruncated` and `floatPrintString` primitives call.
//!
//! # Domain contract
//!
//! - **Exactness.** Every finite number denotes an exact rational: an Integer is `n/1`, a
//!   Fraction is a reduced `p/q` with `q > 1`, and a Float denotes the dyadic rational its bits
//!   hold. Equality is equality of that rational, so `1 = 1.0`, `(1/2) = 0.5`,
//!   `(2 raisedTo: 64) = (2 raisedTo: 64) asFloat`, but `(1/3) ~= (1/3) asFloat` and
//!   `0.1 ~= (1/10)`.
//! - **Signed zero.** `0.0` and `-0.0` denote the same rational: equal, same hash.
//! - **NaN.** Every NaN equals every NaN and nothing else, so `=` stays reflexive (§1.5); the
//!   IEEE relation is [`ieee_equal`]. Each infinity equals only itself.
//! - **Hashing.** From the canonical exact value ([`Exact`]): equal numbers of different
//!   representations hash alike; NaN and the infinities hash from their kind.
//! - **Ordering.** [`numeric_compare`] is exact for finite numbers and answers `None` when a
//!   NaN is involved (every comparison with NaN is false).
//!
//! The canonical-key construction ([`Number::exact`]) is what §1.8.2 asks of a domain: the laws
//! (reflexivity, symmetry, transitivity, hash consistency) follow from the laws of `Exact`'s
//! structural equality, not from pairwise bridges.

use std::cmp::Ordering;
use std::fmt;

use crate::bigint::{Integer, mul_pow2};
use crate::domain::DomainId;
use crate::hash::Mixer;

/// A reduced fraction with denominator above one (the `Fraction` representation).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Rational {
    num: Integer,
    den: Integer,
}

impl Rational {
    /// Builds from parts already known to be reduced with `den > 1` (a completed Fraction).
    pub(crate) fn from_normalized(num: Integer, den: Integer) -> Rational {
        debug_assert!(den > Integer::one());
        debug_assert!(num.gcd(&den) == Integer::one());
        Rational { num, den }
    }

    /// The numerator (carries the sign).
    pub fn numerator(&self) -> &Integer {
        &self.num
    }

    /// The denominator (above one).
    pub fn denominator(&self) -> &Integer {
        &self.den
    }
}

/// A member of the numeric domain in one of its representations.
#[derive(Clone, Debug)]
pub enum Number {
    /// A SmallInteger or LargeInteger.
    Integer(Integer),
    /// A reduced Fraction.
    Fraction(Rational),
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

/// Correctly rounded `num / den` for a normal result (`den > 0`).
fn rational_to_f64(num: &Integer, den: &Integer) -> f64 {
    if num.is_zero() {
        return 0.0;
    }
    let a = num.abs();
    let shift = 55 + den.bit_length() as i64 - a.bit_length() as i64;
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
    /// otherwise a reduced Fraction with positive denominator (Fraction normalisation).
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

    /// The canonical exact value.
    pub fn exact(&self) -> Exact {
        match self {
            Number::Integer(i) => Exact::Rational(i.clone(), Integer::one()),
            Number::Fraction(r) => Exact::Rational(r.num.clone(), r.den.clone()),
            Number::Float(f) => float_exact(*f),
        }
    }

    /// The nearest Float (`asFloat`): exact for Floats, round-to-nearest-even otherwise.
    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Integer(i) => i.to_f64(),
            Number::Fraction(r) => rational_to_f64(&r.num, &r.den),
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
        (Number::Fraction(x), Number::Fraction(y)) => x == y,
        (Number::Integer(_), Number::Fraction(_)) | (Number::Fraction(_), Number::Integer(_)) => {
            false
        }
        (Number::Integer(i), Number::Float(f)) | (Number::Float(f), Number::Integer(i)) => {
            f.is_finite() && f.fract() == 0.0 && Integer::from_f64_trunc(*f).as_ref() == Some(i)
        }
        (Number::Fraction(_), Number::Float(f)) | (Number::Float(f), Number::Fraction(_)) => {
            f.is_finite() && f.fract() != 0.0 && a.exact() == b.exact()
        }
    }
}

/// Exact ordering; `None` when either operand is NaN.
pub fn numeric_compare(a: &Number, b: &Number) -> Option<Ordering> {
    match (a, b) {
        (Number::Integer(x), Number::Integer(y)) => Some(x.cmp(y)),
        (Number::Float(x), Number::Float(y)) => x.partial_cmp(y),
        _ => match (a.exact(), b.exact()) {
            (Exact::NaN, _) | (_, Exact::NaN) => None,
            (Exact::Rational(p1, q1), Exact::Rational(p2, q2)) => {
                Some((&p1 * &q2).cmp(&(&p2 * &q1)))
            }
            (x, y) if x == y => Some(Ordering::Equal),
            (Exact::NegativeInfinity, _) | (_, Exact::PositiveInfinity) => Some(Ordering::Less),
            _ => Some(Ordering::Greater),
        },
    }
}

/// The domain hash: from the canonical exact value and the image salt, so that equal numbers
/// of any representation hash alike (§1.7.5, §1.8.2).
pub fn numeric_hash(n: &Number, salt: u64) -> u32 {
    let mut m = Mixer::new(salt, DomainId::NUMERIC);
    match n.exact() {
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

/// Exact Integer arithmetic on any two Integers (`integerArithmetic`). The result is an
/// [`Integer`]; the caller normalises it to a SmallInteger when it fits
/// ([`Integer::to_small_integer`]).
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
            let n = b.to_i64().ok_or(ArithmeticError::ShiftOutOfRange)?;
            if n > (1 << 40) {
                return Err(ArithmeticError::ShiftOutOfRange);
            }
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
    }

    #[test]
    fn ordering_is_exact_and_nan_is_unordered() {
        assert_eq!(numeric_compare(&int(1), &fl(1.5)), Some(Ordering::Less));
        // The double nearest to one third lies below it.
        assert_eq!(
            numeric_compare(&frac(1, 3), &fl(1.0 / 3.0)),
            Some(Ordering::Greater)
        );
        // 2/3 rounds down as well; 1/10 rounds up (0.1 > 1/10).
        assert_eq!(
            numeric_compare(&frac(2, 3), &fl(2.0 / 3.0)),
            Some(Ordering::Greater)
        );
        assert_eq!(
            numeric_compare(&frac(1, 10), &fl(0.1)),
            Some(Ordering::Less)
        );
        assert_eq!(
            numeric_compare(&fl(0.1), &frac(1, 10)),
            Some(Ordering::Greater)
        );
        assert_eq!(
            numeric_compare(&fl(0.5), &frac(1, 2)),
            Some(Ordering::Equal)
        );
        assert_eq!(numeric_compare(&fl(f64::NAN), &int(1)), None);
        assert_eq!(numeric_compare(&int(1), &fl(f64::NAN)), None);
        assert_eq!(
            numeric_compare(&fl(f64::NEG_INFINITY), &int(1)),
            Some(Ordering::Less)
        );
        assert_eq!(
            numeric_compare(&fl(f64::INFINITY), &frac(1, 2)),
            Some(Ordering::Greater)
        );
        assert_eq!(
            numeric_compare(&frac(1, 2), &fl(f64::INFINITY)),
            Some(Ordering::Less)
        );
        assert_eq!(
            numeric_compare(&fl(f64::INFINITY), &fl(f64::INFINITY)),
            Some(Ordering::Equal)
        );
        assert_eq!(
            numeric_compare(&Number::Integer(Integer::pow2(64)), &fl(1e19)),
            Some(Ordering::Greater)
        );
        assert_eq!(
            numeric_compare(&fl(f64::NEG_INFINITY), &fl(f64::NEG_INFINITY)),
            Some(Ordering::Equal)
        );
        assert_eq!(
            numeric_compare(&fl(f64::NEG_INFINITY), &fl(f64::INFINITY)),
            Some(Ordering::Less)
        );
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
}
