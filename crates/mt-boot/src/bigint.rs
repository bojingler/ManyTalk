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
        let mut n = Self::zero();
        for byte in parts.integer_digits.bytes() {
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'A'..=b'Z' => byte - b'A' + 10,
                b'a'..=b'z' => byte - b'a' + 10,
                _ => return None,
            };
            if u32::from(digit) >= parts.radix {
                return None;
            }
            n.mul_small(parts.radix);
            n.add_small(u32::from(digit));
        }
        match parts.exponent.unwrap_or(0) {
            e if e > 0 => (0..e).for_each(|_| n.mul_small(parts.radix)),
            e if e < 0 => {
                for _ in 0..e.unsigned_abs() {
                    if n.div_small(parts.radix) != 0 {
                        return None;
                    }
                }
            }
            _ => {}
        }
        n.negative = parts.negative && !n.magnitude.is_empty();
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

    fn mul_small(&mut self, m: u32) {
        let mut carry: u64 = 0;
        for limb in &mut self.magnitude {
            let product = u64::from(*limb) * u64::from(m) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }
        if carry != 0 {
            self.magnitude.push(carry as u32);
        }
    }

    fn add_small(&mut self, a: u32) {
        let mut carry = u64::from(a);
        for limb in &mut self.magnitude {
            if carry == 0 {
                return;
            }
            let sum = u64::from(*limb) + carry;
            *limb = sum as u32;
            carry = sum >> 32;
        }
        if carry != 0 {
            self.magnitude.push(carry as u32);
        }
    }

    /// Divides by `d`, answering the remainder.
    fn div_small(&mut self, d: u32) -> u32 {
        let mut remainder: u64 = 0;
        for limb in self.magnitude.iter_mut().rev() {
            let current = (remainder << 32) | u64::from(*limb);
            *limb = (current / u64::from(d)) as u32;
            remainder = current % u64::from(d);
        }
        while self.magnitude.last() == Some(&0) {
            self.magnitude.pop();
        }
        remainder as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
