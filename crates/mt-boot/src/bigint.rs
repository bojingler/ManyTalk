//! Minimal arbitrary-precision integers for lowering integer literals outside the
//! SmallInteger range into `LargeInteger` byte values: two's complement, little-endian,
//! minimal length (`mt_core::layout::value_representation`).

use mt_syntax::lexer::{NumberKind, NumberParts};

/// A signed integer of any size: a sign and little-endian 32-bit limbs without trailing zero
/// limbs (zero is the empty, non-negative magnitude).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigInt {
    negative: bool,
    magnitude: Vec<u32>,
}

impl BigInt {
    /// Zero.
    pub fn zero() -> Self {
        Self {
            negative: false,
            magnitude: Vec::new(),
        }
    }

    /// The value of an `i64`.
    pub fn from_i64(value: i64) -> Self {
        let mut n = Self::zero();
        n.negative = value < 0;
        let mut m = value.unsigned_abs();
        while m != 0 {
            n.magnitude.push(m as u32);
            m >>= 32;
        }
        n
    }

    /// Parses the text of an integer literal (`42`, `-42`, `16rFF`, `1e3`, `100e-2`); `None`
    /// when the text is not an integer literal.
    pub fn parse_literal(text: &str) -> Option<Self> {
        let parts = NumberParts::parse(text)?;
        if parts.kind() != NumberKind::Integer {
            return None;
        }
        let exponent = parts.exponent.unwrap_or(0);
        // An exponent below zero takes zeros away, which an Integer has: else it is a Float.
        let zeros = exponent.min(0).unsigned_abs() as usize;
        let kept = parts.integer_digits.len().checked_sub(zeros)?;
        let mut n = Self::from_digits(parts.integer_digits[..kept].bytes(), parts.radix)?;
        let mut left = u32::try_from(exponent).unwrap_or(0);
        while left > 0 {
            let step = left.min(digits_of_a_limb(parts.radix));
            n.mul_add(parts.radix.pow(step), 0);
            left -= step;
        }
        n.negative = parts.negative && !n.magnitude.is_empty();
        Some(n)
    }

    /// The number that `digits` write in `radix`; `None` if one of them is no digit of it.
    ///
    /// The work grows with the square of the length, and nobody can interrupt it, so as many digits
    /// are taken at a time as a limb holds: nine in radix 10. A number of n digits takes n² / 173
    /// steps of one limb then, nearly six billion for a million digits. In a radix that is a power
    /// of two the digits are the bits, and the work is that of reading them.
    pub fn from_digits(digits: impl Iterator<Item = u8>, radix: u32) -> Option<Self> {
        let digits = digits
            .map(|byte| char::from(byte).to_digit(36).filter(|digit| *digit < radix))
            .collect::<Option<Vec<u32>>>()?;
        let mut n = Self::zero();
        if radix.is_power_of_two() {
            let (mut bits, mut held) = (0u64, 0);
            for digit in digits.iter().rev() {
                bits |= u64::from(*digit) << held;
                held += radix.ilog2();
                if held >= 32 {
                    n.magnitude.push(bits as u32);
                    bits >>= 32;
                    held -= 32;
                }
            }
            n.magnitude.push(bits as u32);
            while n.magnitude.last() == Some(&0) {
                n.magnitude.pop();
            }
            return Some(n);
        }
        for group in digits.chunks(digits_of_a_limb(radix) as usize) {
            let value = group.iter().fold(0, |value, digit| value * radix + digit);
            n.mul_add(radix.pow(group.len() as u32), value);
        }
        Some(n)
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.magnitude.is_empty()
    }

    /// Whether the value is negative.
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// The value as an `i64`, when it fits.
    pub fn to_i64(&self) -> Option<i64> {
        i64::try_from(self.to_i128()?).ok()
    }

    /// The value as an `i128`, when it fits.
    pub fn to_i128(&self) -> Option<i128> {
        if self.magnitude.len() > 4 {
            return None;
        }
        let mut m: u128 = 0;
        for limb in self.magnitude.iter().rev() {
            m = (m << 32) | u128::from(*limb);
        }
        if self.negative {
            if m > (1u128 << 127) {
                return None;
            }
            Some((m as i128).wrapping_neg())
        } else {
            i128::try_from(m).ok()
        }
    }

    /// The two's complement little-endian encoding of minimal length: no redundant sign
    /// bytes, at least one byte.
    pub fn to_twos_complement_le(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = self
            .magnitude
            .iter()
            .flat_map(|limb| limb.to_le_bytes())
            .collect();
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        if bytes.is_empty() {
            return vec![0];
        }
        if !self.negative {
            if bytes.last().is_some_and(|b| b & 0x80 != 0) {
                bytes.push(0);
            }
            return bytes;
        }
        // Negative: invert and add one, then sign-extend or trim to the minimal length.
        let mut carry = true;
        for b in &mut bytes {
            let inverted = !*b;
            let (sum, overflow) = inverted.overflowing_add(u8::from(carry));
            *b = sum;
            carry = overflow;
        }
        if bytes.last().is_some_and(|b| b & 0x80 == 0) {
            bytes.push(0xFF);
        }
        while bytes.len() > 1
            && bytes[bytes.len() - 1] == 0xFF
            && bytes[bytes.len() - 2] & 0x80 != 0
        {
            bytes.pop();
        }
        bytes
    }

    /// Decodes a two's complement little-endian encoding (any length).
    pub fn from_twos_complement_le(bytes: &[u8]) -> Self {
        let negative = bytes.last().is_some_and(|b| b & 0x80 != 0);
        let mut magnitude_bytes: Vec<u8> = bytes.to_vec();
        if negative {
            let mut carry = true;
            for b in &mut magnitude_bytes {
                let inverted = !*b;
                let (sum, overflow) = inverted.overflowing_add(u8::from(carry));
                *b = sum;
                carry = overflow;
            }
        }
        let mut magnitude: Vec<u32> = magnitude_bytes
            .chunks(4)
            .map(|chunk| {
                let mut limb = [0u8; 4];
                limb[..chunk.len()].copy_from_slice(chunk);
                u32::from_le_bytes(limb)
            })
            .collect();
        while magnitude.last() == Some(&0) {
            magnitude.pop();
        }
        Self {
            negative: negative && !magnitude.is_empty(),
            magnitude,
        }
    }

    /// The magnitude times `m`, and `a` more.
    fn mul_add(&mut self, m: u32, a: u32) {
        #[cfg(test)]
        tests::STEPS.set(tests::STEPS.get() + self.magnitude.len());
        let mut carry = u64::from(a);
        for limb in &mut self.magnitude {
            let product = u64::from(*limb) * u64::from(m) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }
        if carry != 0 {
            self.magnitude.push(carry as u32);
        }
    }
}

/// How many digits of `radix` a limb holds, whatever they are.
fn digits_of_a_limb(radix: u32) -> u32 {
    u32::MAX.ilog(radix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// The limbs that the arithmetic has gone over.
        pub(super) static STEPS: Cell<usize> = const { Cell::new(0) };
    }

    /// One digit at a time.
    fn digit_by_digit(text: &str, radix: u32) -> BigInt {
        let mut n = BigInt::zero();
        for digit in text.chars() {
            n.mul_add(radix, digit.to_digit(radix).unwrap());
        }
        n
    }

    #[test]
    fn long_literals_are_read_a_limb_at_a_time() {
        for radix in 2..=36 {
            let limb = digits_of_a_limb(radix);
            assert!(
                u64::from(radix).pow(limb) <= 1 << 32 && u64::from(radix).pow(limb + 1) >= 1 << 32
            );
            // Lengths around those at which a limb is full, digits of every value, and only the
            // greatest and only zeros at either end.
            for length in (1..=70).chain([500, 1001]) {
                let digit = |i: u32| char::from_digit((i * 7 + length) % radix, radix).unwrap();
                let mixed: String = (0..length).map(digit).collect();
                let nines = char::from_digit(radix - 1, radix).unwrap().to_string();
                let zeros = format!("1{}", "0".repeat(length as usize));
                for text in [mixed, nines.repeat(length as usize), zeros] {
                    let text = text.to_uppercase();
                    let expected = digit_by_digit(&text, radix);
                    let literal = format!("{radix}r{text}");
                    assert_eq!(BigInt::parse_literal(&literal), Some(expected), "{literal}");
                }
            }
        }
        for (text, zeros) in [("7e25", 25), ("7e10000", 10_000), ("7e9", 9), ("7e1", 1)] {
            let written_out = format!("7{}", "0".repeat(zeros));
            assert_eq!(
                BigInt::parse_literal(text),
                Some(digit_by_digit(&written_out, 10))
            );
            assert_eq!(
                BigInt::parse_literal(&format!("{written_out}e-{zeros}"))
                    .unwrap()
                    .to_i64(),
                Some(7)
            );
        }
        assert_eq!(BigInt::parse_literal("0e-1"), Some(BigInt::zero()));
        assert_eq!(BigInt::from_digits("12a".bytes(), 10), None);
        assert_eq!(BigInt::from_digits("".bytes(), 10), Some(BigInt::zero()));
    }

    /// The steps, counted: a ninth of those that each digit by itself takes.
    #[test]
    fn a_long_literal_takes_a_ninth_of_the_steps() {
        let steps = |work: &dyn Fn()| {
            STEPS.set(0);
            work();
            STEPS.get()
        };
        for digits in [1_000, 10_000, 40_000] {
            let text = "9".repeat(digits);
            let one = steps(&|| drop(digit_by_digit(&text, 10)));
            let nine = steps(&|| drop(BigInt::parse_literal(&text)));
            assert!(
                nine <= digits * digits / 173 + digits,
                "{digits} digits: {nine} steps"
            );
            assert!(
                8 * nine < one && one < 10 * nine,
                "{digits} digits: {nine} for {one}"
            );
            assert_eq!(
                steps(&|| drop(BigInt::parse_literal(&format!("16r{text}")))),
                0
            );
        }
    }

    #[test]
    fn parses_literals_in_every_form() {
        assert_eq!(BigInt::parse_literal("42").unwrap().to_i64(), Some(42));
        assert_eq!(BigInt::parse_literal("-42").unwrap().to_i64(), Some(-42));
        assert_eq!(BigInt::parse_literal("16rFF").unwrap().to_i64(), Some(255));
        assert_eq!(
            BigInt::parse_literal("16r-FF").unwrap().to_i64(),
            Some(-255)
        );
        assert_eq!(BigInt::parse_literal("2r1010").unwrap().to_i64(), Some(10));
        assert_eq!(BigInt::parse_literal("1e3").unwrap().to_i64(), Some(1000));
        assert_eq!(BigInt::parse_literal("100e-2").unwrap().to_i64(), Some(1));
        assert_eq!(
            BigInt::parse_literal("36rZZ").unwrap().to_i64(),
            Some(36 * 36 - 1)
        );
        assert_eq!(BigInt::parse_literal("0").unwrap(), BigInt::zero());
        assert_eq!(BigInt::parse_literal("-0").unwrap(), BigInt::zero());
        assert_eq!(BigInt::parse_literal("1.5"), None);
        assert_eq!(BigInt::parse_literal("3s2"), None);
        assert_eq!(BigInt::parse_literal("abc"), None);
        let big = BigInt::parse_literal(
            "0123456701234567012345670123456701234567012345670123456701234567",
        )
        .unwrap();
        assert_eq!(big.to_i128(), None);
        assert!(!big.is_negative() && !big.is_zero());
        assert_eq!(
            BigInt::parse_literal("170141183460469231731687303715884105727")
                .unwrap()
                .to_i128(),
            Some(i128::MAX)
        );
        assert_eq!(
            BigInt::parse_literal("-170141183460469231731687303715884105728")
                .unwrap()
                .to_i128(),
            Some(i128::MIN)
        );
        assert_eq!(
            BigInt::parse_literal("170141183460469231731687303715884105728")
                .unwrap()
                .to_i128(),
            None
        );
        assert_eq!(
            BigInt::parse_literal("16r0708090A0B0C0D0E")
                .unwrap()
                .to_i64(),
            Some(0x0708_090A_0B0C_0D0E)
        );
    }

    #[test]
    fn twos_complement_is_minimal_and_round_trips() {
        let cases: Vec<(i128, Vec<u8>)> = vec![
            (0, vec![0x00]),
            (1, vec![0x01]),
            (-1, vec![0xFF]),
            (127, vec![0x7F]),
            (128, vec![0x80, 0x00]),
            (-128, vec![0x80]),
            (-129, vec![0x7F, 0xFF]),
            (255, vec![0xFF, 0x00]),
            (256, vec![0x00, 0x01]),
            (-256, vec![0x00, 0xFF]),
            (1 << 62, vec![0, 0, 0, 0, 0, 0, 0, 0x40]),
            (-(1i128 << 62), vec![0, 0, 0, 0, 0, 0, 0, 0xC0]),
            (1 << 63, vec![0, 0, 0, 0, 0, 0, 0, 0x80, 0x00]),
            (-(1i128 << 63), vec![0, 0, 0, 0, 0, 0, 0, 0x80]),
            (1 << 64, vec![0, 0, 0, 0, 0, 0, 0, 0, 0x01]),
        ];
        for (value, expected) in cases {
            let n = if let Ok(v) = i64::try_from(value) {
                BigInt::from_i64(v)
            } else {
                BigInt::parse_literal(&value.to_string()).unwrap()
            };
            assert_eq!(n.to_i128(), Some(value));
            let bytes = n.to_twos_complement_le();
            assert_eq!(bytes, expected, "{value}");
            assert_eq!(BigInt::from_twos_complement_le(&bytes), n, "{value}");
        }
        assert_eq!(BigInt::from_i64(i64::MIN).to_i64(), Some(i64::MIN));
        assert_eq!(BigInt::from_i64(i64::MAX).to_i64(), Some(i64::MAX));
        // Redundant sign bytes decode to the same value.
        assert_eq!(
            BigInt::from_twos_complement_le(&[0xFF, 0xFF, 0xFF]),
            BigInt::from_i64(-1)
        );
        assert_eq!(
            BigInt::from_twos_complement_le(&[0x05, 0x00, 0x00]),
            BigInt::from_i64(5)
        );
        assert_eq!(BigInt::from_twos_complement_le(&[]), BigInt::zero());
        let huge = BigInt::parse_literal(
            "0123456701234567012345670123456701234567012345670123456701234567",
        )
        .unwrap();
        let bytes = huge.to_twos_complement_le();
        assert!(bytes.len() > 16 && bytes.last().is_some_and(|b| b & 0x80 == 0));
        assert_eq!(BigInt::from_twos_complement_le(&bytes), huge);
    }
}
