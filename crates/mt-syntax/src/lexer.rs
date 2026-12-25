//! Lexical analysis: turns source text into [`Token`]s with byte-offset spans.
//!
//! Tokens never copy source text; a token's text is `token.text(source)`. Comments are skipped
//! and their spans recorded (see [`Lexer::comments`]). The lexer is context-free: `|` is always
//! a [`TokenKind::Binary`] token and `<`/`>` are binary selectors; the parser decides when they
//! delimit temporaries or pragmas. Likewise `-` is always a binary selector; the parser fuses a
//! lone `-` with an adjacent number where a primary is expected (see the crate docs).
//!
//! Numbers are scanned by [`NumberParts::scan`], which is also exposed for the compiler so
//! that large integers, scaled decimals and radix floats can be converted exactly from the
//! literal text.

use crate::{ParseError, Span};

/// The ASCII characters that may form a binary selector.
pub const BINARY_CHARS: &[u8] = b"+-*/\\<>=~@%|&?,!";

/// The non-ASCII characters that may form a binary selector (Pharo's `Character
/// specialCharacters`): `·` `×` `÷` `±`.
pub const UNICODE_BINARY_CHARS: [char; 4] = ['\u{b7}', '\u{d7}', '\u{f7}', '\u{b1}'];

/// The reserved words: pseudo-variables and the three literal constants.
pub const RESERVED_WORDS: [&str; 6] = ["self", "super", "thisContext", "nil", "true", "false"];

/// The greatest magnitude of an integer literal's exponent (§1.11, which asks for 1000 at least).
/// The value is exact, so a short text could name a number of two billion digits. The exponent counts
/// in the literal's radix: `2r1e4096` is 2⁴⁰⁹⁶. `NumberParts class >> maxIntegerExponent` is the
/// image's.
pub const MAX_INTEGER_EXPONENT: u32 = 10_000;

/// Whether `c` may be part of a binary selector.
pub fn is_binary_char(c: char) -> bool {
    if c.is_ascii() {
        BINARY_CHARS.contains(&(c as u8))
    } else {
        UNICODE_BINARY_CHARS.contains(&c)
    }
}

/// Whether `name` is one of [`RESERVED_WORDS`].
pub fn is_reserved_word(name: &str) -> bool {
    RESERVED_WORDS.contains(&name)
}

fn is_separator(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0)
}

fn is_ascii_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Digit value of `byte` for radix literals: `0-9`, `A-Z` and `a-z` (10–35).
fn digit_value(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'A'..=b'Z' => Some(u32::from(byte - b'A') + 10),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 10),
        _ => None,
    }
}

fn scan_digits(bytes: &[u8], mut pos: usize, radix: u32) -> usize {
    while pos < bytes.len() && digit_value(bytes[pos]).is_some_and(|d| d < radix) {
        pos += 1;
    }
    pos
}

/// The kind of a [`Token`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// A name such as `foo`, `Object`, `_x`; includes the reserved words.
    Identifier,
    /// One keyword part such as `at:`; the parser joins `at:put:`.
    Keyword,
    /// A binary selector such as `+`, `->`, `<=`, `|`, `--`, `!=`.
    Binary,
    /// An integer: `42`, `16rFF`, `1e3`, `2r-101`.
    Integer,
    /// A float: `1.5`, `1.0e-5`, `2r1.1e2`, `1e-3`.
    Float,
    /// A scaled decimal: `1.5s2`, `3s`, `3s2`.
    ScaledDecimal,
    /// A string literal including its quotes: `'it''s'`.
    String,
    /// A symbol literal including the `#`: `#foo`, `#at:put:`, `#+`, `#'quoted'`, `##foo`.
    Symbol,
    /// A character literal including the `$`: `$a`, `$ `, `$'`.
    Character,
    /// `:=`
    Assign,
    /// `^`
    Caret,
    /// `.`
    Period,
    /// `;`
    Semicolon,
    /// `:` (block parameter marker)
    Colon,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `#(`
    LiteralArrayOpen,
    /// `#[`
    ByteArrayOpen,
    /// End of input (an empty span at the source length).
    Eof,
}

/// A token: its kind and the bytes it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// What kind of token this is.
    pub kind: TokenKind,
    /// The bytes covered in the source.
    pub span: Span,
}

impl Token {
    /// The token's text in `source`.
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        self.span.slice(source)
    }
}

/// The classification of a numeric literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberKind {
    /// An integer, possibly outside `i64` (see [`NumberParts::integer_value`]).
    Integer,
    /// A floating-point number.
    Float,
    /// A scaled decimal with an explicit or implied scale.
    ScaledDecimal,
}

/// A numeric literal decomposed into its textual parts.
///
/// All digit strings are in `radix`. The exponent (when present) is a power of `radix`
/// applied to the mantissa, as in `2r1.1e2` = 1.5 × 2² = 6.0. The scale is `Some` when an
/// `s` suffix is present: the explicit digits, or the number of fraction digits when omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberParts<'a> {
    /// The complete literal text.
    pub text: &'a str,
    /// Whether the value is negative (a leading `-` or a `-` after `r`).
    pub negative: bool,
    /// The radix (2–36), 10 unless written with `r`.
    pub radix: u32,
    /// The integer digits.
    pub integer_digits: &'a str,
    /// The digits after the decimal point, if any.
    pub fraction_digits: Option<&'a str>,
    /// The exponent, if written.
    pub exponent: Option<i32>,
    /// The scale, if an `s` suffix is present.
    pub scale: Option<u32>,
}

impl<'a> NumberParts<'a> {
    /// Decomposes a complete literal (optionally starting with `-`); `None` if `text` is not
    /// exactly one numeric literal.
    pub fn parse(text: &'a str) -> Option<Self> {
        match Self::scan(text, 0) {
            Ok((parts, end)) if end == text.len() => Some(parts),
            _ => None,
        }
    }

    /// Scans the literal starting at byte `start` of `source` (an optional `-` followed by a
    /// digit) and returns the parts together with the end offset.
    pub fn scan(source: &'a str, start: usize) -> Result<(Self, usize), ParseError> {
        let bytes = source.as_bytes();
        let mut pos = start;
        let mut negative = bytes.get(pos) == Some(&b'-');
        if negative {
            pos += 1;
        }
        let int_start = pos;
        pos = scan_digits(bytes, pos, 10);
        if pos == int_start {
            return Err(ParseError::new("digit expected", Span::new(start, pos)));
        }
        let mut radix = 10;
        let mut integer_digits = &source[int_start..pos];
        if bytes.get(pos) == Some(&b'r') {
            radix = integer_digits
                .parse::<u32>()
                .ok()
                .filter(|r| (2..=36).contains(r))
                .ok_or_else(|| {
                    ParseError::new(
                        format!("invalid radix '{integer_digits}' (2 to 36 allowed)"),
                        Span::new(start, pos + 1),
                    )
                })?;
            pos += 1;
            if bytes.get(pos) == Some(&b'-') {
                negative = !negative;
                pos += 1;
            }
            let digits_start = pos;
            pos = scan_digits(bytes, pos, radix);
            if pos == digits_start {
                return Err(ParseError::new(
                    format!("digit in base {radix} expected after 'r'"),
                    Span::new(start, pos),
                ));
            }
            integer_digits = &source[digits_start..pos];
        }
        let mut fraction_digits = None;
        if bytes.get(pos) == Some(&b'.')
            && bytes
                .get(pos + 1)
                .is_some_and(|&b| digit_value(b).is_some_and(|d| d < radix))
        {
            let fraction_start = pos + 1;
            pos = scan_digits(bytes, fraction_start, radix);
            fraction_digits = Some(&source[fraction_start..pos]);
        }
        let mut exponent = None;
        if let Some(b'e' | b'd' | b'q') = bytes.get(pos) {
            let mut p = pos + 1;
            let exponent_negative = bytes.get(p) == Some(&b'-');
            if exponent_negative {
                p += 1;
            }
            let digits_start = p;
            p = scan_digits(bytes, p, 10);
            if p > digits_start {
                let magnitude: i32 = source[digits_start..p]
                    .parse()
                    .map_err(|_| ParseError::new("exponent too large", Span::new(start, p)))?;
                exponent = Some(if exponent_negative {
                    -magnitude
                } else {
                    magnitude
                });
                pos = p;
            }
        }
        let mut scale = None;
        if exponent.is_none() && bytes.get(pos) == Some(&b's') {
            let digits_start = pos + 1;
            let p = scan_digits(bytes, digits_start, 10);
            if p > digits_start {
                scale = Some(
                    source[digits_start..p]
                        .parse()
                        .map_err(|_| ParseError::new("scale too large", Span::new(start, p)))?,
                );
                pos = p;
            } else if !source[digits_start..]
                .chars()
                .next()
                .is_some_and(char::is_alphabetic)
            {
                // `3s` is a scaled decimal, but `3sqrt` is `3 sqrt`.
                scale = Some(fraction_digits.map_or(0, |f| f.len() as u32));
                pos = digits_start;
            }
        }
        let parts = Self {
            text: &source[start..pos],
            negative,
            radix,
            integer_digits,
            fraction_digits,
            exponent,
            scale,
        };
        if parts.kind() == NumberKind::Integer
            && exponent.is_some_and(|e| e.unsigned_abs() > MAX_INTEGER_EXPONENT)
        {
            return Err(ParseError::new(
                format!("exponent too large (at most {MAX_INTEGER_EXPONENT} in an Integer)"),
                Span::new(start, pos),
            ));
        }
        Ok((parts, pos))
    }

    /// Classifies the literal. An integer mantissa with a negative exponent is an
    /// [`NumberKind::Integer`] only when the result is integral (`100e-2`), as in Pharo.
    pub fn kind(&self) -> NumberKind {
        if self.scale.is_some() {
            NumberKind::ScaledDecimal
        } else if self.fraction_digits.is_some() {
            NumberKind::Float
        } else {
            match self.exponent {
                Some(e) if e < 0 => {
                    let trailing_zeros = self
                        .integer_digits
                        .bytes()
                        .rev()
                        .take_while(|&b| b == b'0')
                        .count();
                    if trailing_zeros >= e.unsigned_abs() as usize {
                        NumberKind::Integer
                    } else {
                        NumberKind::Float
                    }
                }
                _ => NumberKind::Integer,
            }
        }
    }

    /// The exact value of an integer literal, or `None` when it does not fit in `i64`
    /// (or the literal is not an integer).
    pub fn integer_value(&self) -> Option<i64> {
        if self.kind() != NumberKind::Integer {
            return None;
        }
        let radix = i64::from(self.radix);
        let mut value: i64 = 0;
        for byte in self.integer_digits.bytes() {
            let digit = i64::from(digit_value(byte)?);
            value = value.checked_mul(radix)?.checked_add(digit)?;
        }
        match self.exponent.unwrap_or(0) {
            0 => {}
            e if e > 0 => {
                for _ in 0..e {
                    value = value.checked_mul(radix)?;
                }
            }
            e => {
                for _ in 0..e.unsigned_abs() {
                    value /= radix;
                }
            }
        }
        if self.negative {
            value.checked_neg()
        } else {
            Some(value)
        }
    }

    /// The value as a float (an approximation for integers beyond 2⁵³ and for scaled decimals).
    pub fn float_value(&self) -> f64 {
        let value = if self.radix == 10 {
            let mut text = String::with_capacity(self.text.len() + 4);
            text.push_str(self.integer_digits);
            if let Some(fraction) = self.fraction_digits {
                text.push('.');
                text.push_str(fraction);
            }
            if let Some(exponent) = self.exponent {
                text.push('e');
                text.push_str(&exponent.to_string());
            }
            text.parse::<f64>().unwrap_or(f64::NAN)
        } else {
            let radix = f64::from(self.radix);
            let mut value = 0.0;
            for byte in self.integer_digits.bytes() {
                value = value * radix + f64::from(digit_value(byte).unwrap_or(0));
            }
            let mut place = 1.0;
            for byte in self.fraction_digits.unwrap_or("").bytes() {
                place /= radix;
                value += place * f64::from(digit_value(byte).unwrap_or(0));
            }
            value * radix.powi(self.exponent.unwrap_or(0))
        };
        if self.negative { -value } else { value }
    }
}

/// A streaming lexer over one source string.
#[derive(Debug)]
pub struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    comments: Vec<Span>,
}

impl<'a> Lexer<'a> {
    /// Creates a lexer positioned at the start of `source`.
    pub fn new(source: &'a str) -> Self {
        Self {
            src: source,
            pos: 0,
            comments: Vec::new(),
        }
    }

    /// The source being lexed.
    pub fn source(&self) -> &'a str {
        self.src
    }

    /// The spans of all comments skipped so far, in source order.
    pub fn comments(&self) -> &[Span] {
        &self.comments
    }

    /// Takes the recorded comment spans, leaving the list empty.
    pub fn take_comments(&mut self) -> Vec<Span> {
        std::mem::take(&mut self.comments)
    }

    /// Lexes a whole source, returning the tokens (ending with [`TokenKind::Eof`]) and the
    /// comment spans.
    pub fn tokenize(source: &'a str) -> Result<(Vec<Token>, Vec<Span>), ParseError> {
        let mut lexer = Lexer::new(source);
        let mut tokens = Vec::new();
        loop {
            let token = lexer.next_token()?;
            tokens.push(token);
            if token.kind == TokenKind::Eof {
                return Ok((tokens, lexer.comments));
            }
        }
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.src.as_bytes().get(at).copied()
    }

    fn char_at(&self, at: usize) -> Option<char> {
        self.src.get(at..)?.chars().next()
    }

    fn error<T>(
        &self,
        message: impl Into<String>,
        start: usize,
        end: usize,
    ) -> Result<T, ParseError> {
        Err(ParseError::new(message, Span::new(start, end)))
    }

    /// Returns the next token, or [`TokenKind::Eof`] (repeatedly) at the end of the source.
    pub fn next_token(&mut self) -> Result<Token, ParseError> {
        self.skip_separators_and_comments()?;
        let start = self.pos;
        let Some(byte) = self.byte(start) else {
            return Ok(Token {
                kind: TokenKind::Eof,
                span: Span::new(start, start),
            });
        };
        let kind = match byte {
            b'\'' => {
                self.scan_string(start)?;
                TokenKind::String
            }
            b'$' => self.scan_character(start)?,
            b'#' => self.scan_hash(start)?,
            b':' => {
                if self.byte(start + 1) == Some(b'=') {
                    self.pos += 2;
                    TokenKind::Assign
                } else {
                    self.pos += 1;
                    TokenKind::Colon
                }
            }
            b'^' => self.single(TokenKind::Caret),
            b'.' => self.single(TokenKind::Period),
            b';' => self.single(TokenKind::Semicolon),
            b'(' => self.single(TokenKind::LParen),
            b')' => self.single(TokenKind::RParen),
            b'[' => self.single(TokenKind::LBracket),
            b']' => self.single(TokenKind::RBracket),
            b'{' => self.single(TokenKind::LBrace),
            b'}' => self.single(TokenKind::RBrace),
            b'0'..=b'9' => self.scan_number(start)?,
            _ if self.binary_char_at(start).is_some() => {
                self.scan_binary_run();
                TokenKind::Binary
            }
            _ if self.name_start_at(start) => self.scan_identifier_or_keyword(),
            _ => {
                let c = self.char_at(start).unwrap_or('\u{fffd}');
                return self.error(
                    format!("unexpected character {c:?}"),
                    start,
                    start + c.len_utf8(),
                );
            }
        };
        Ok(Token {
            kind,
            span: Span::new(start, self.pos),
        })
    }

    fn single(&mut self, kind: TokenKind) -> TokenKind {
        self.pos += 1;
        kind
    }

    fn skip_separators_and_comments(&mut self) -> Result<(), ParseError> {
        loop {
            while self.byte(self.pos).is_some_and(is_separator) {
                self.pos += 1;
            }
            if self.byte(self.pos) != Some(b'"') {
                return Ok(());
            }
            let start = self.pos;
            match self.src[start + 1..].find('"') {
                Some(offset) => {
                    self.pos = start + 1 + offset + 1;
                    self.comments.push(Span::new(start, self.pos));
                }
                None => {
                    return self.error("unterminated comment", start, self.src.len());
                }
            }
        }
    }

    /// Whether an identifier may start at `at`: an ASCII letter, `_`, or a non-ASCII letter.
    fn name_start_at(&self, at: usize) -> bool {
        match self.byte(at) {
            Some(b) if b < 0x80 => is_ascii_name_start(b),
            Some(_) => self.char_at(at).is_some_and(char::is_alphabetic),
            None => false,
        }
    }

    /// Advances over identifier characters: letters, digits and `_`.
    fn scan_name(&mut self) {
        while let Some(b) = self.byte(self.pos) {
            if b < 0x80 {
                if is_ascii_name_start(b) || b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    return;
                }
            } else {
                match self.char_at(self.pos) {
                    Some(c) if c.is_alphabetic() => self.pos += c.len_utf8(),
                    _ => return,
                }
            }
        }
    }

    fn scan_identifier_or_keyword(&mut self) -> TokenKind {
        self.scan_name();
        if self.byte(self.pos) == Some(b':') && self.byte(self.pos + 1) != Some(b'=') {
            self.pos += 1;
            TokenKind::Keyword
        } else {
            TokenKind::Identifier
        }
    }

    /// The byte length of the binary-selector character at `at`, if there is one.
    fn binary_char_at(&self, at: usize) -> Option<usize> {
        match self.byte(at)? {
            b if b < 0x80 => is_binary_char(char::from(b)).then_some(1),
            _ => self
                .char_at(at)
                .filter(|&c| is_binary_char(c))
                .map(char::len_utf8),
        }
    }

    /// Advances over a maximal run of binary-selector characters.
    fn scan_binary_run(&mut self) {
        while let Some(len) = self.binary_char_at(self.pos) {
            self.pos += len;
        }
    }

    /// Scans a quoted string starting at the opening quote at `start`; `''` is an escape.
    fn scan_string(&mut self, start: usize) -> Result<(), ParseError> {
        self.pos = start + 1;
        loop {
            match self.src[self.pos..].find('\'') {
                Some(offset) => {
                    self.pos += offset + 1;
                    if self.byte(self.pos) == Some(b'\'') {
                        self.pos += 1;
                    } else {
                        return Ok(());
                    }
                }
                None => return self.error("unterminated string literal", start, self.src.len()),
            }
        }
    }

    fn scan_character(&mut self, start: usize) -> Result<TokenKind, ParseError> {
        match self.char_at(start + 1) {
            Some(c) => {
                self.pos = start + 1 + c.len_utf8();
                Ok(TokenKind::Character)
            }
            None => self.error("character expected after '$'", start, start + 1),
        }
    }

    /// Scans a literal introduced by `#` at `start`. Repeated hashes (`##foo`) are accepted,
    /// as in Pharo; `#(` and `#[` are only recognised after a single hash.
    fn scan_hash(&mut self, start: usize) -> Result<TokenKind, ParseError> {
        let mut after = start + 1;
        while self.byte(after) == Some(b'#') {
            after += 1;
        }
        match self.byte(after) {
            Some(b'(') if after == start + 1 => {
                self.pos = start + 2;
                Ok(TokenKind::LiteralArrayOpen)
            }
            Some(b'[') if after == start + 1 => {
                self.pos = start + 2;
                Ok(TokenKind::ByteArrayOpen)
            }
            Some(b'\'') => {
                self.scan_string(after)?;
                Ok(TokenKind::Symbol)
            }
            _ if self.binary_char_at(after).is_some() => {
                self.pos = after;
                self.scan_binary_run();
                Ok(TokenKind::Symbol)
            }
            _ if self.name_start_at(after) => {
                self.pos = after;
                loop {
                    self.scan_name();
                    if self.byte(self.pos) == Some(b':') {
                        self.pos += 1;
                    } else {
                        return Ok(TokenKind::Symbol);
                    }
                }
            }
            _ => self.error("literal expected after '#'", start, after),
        }
    }

    fn scan_number(&mut self, start: usize) -> Result<TokenKind, ParseError> {
        let (parts, end) = NumberParts::scan(self.src, start)?;
        self.pos = end;
        Ok(match parts.kind() {
            NumberKind::Integer => TokenKind::Integer,
            NumberKind::Float => TokenKind::Float,
            NumberKind::ScaledDecimal => TokenKind::ScaledDecimal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::TokenKind::*;
    use super::*;

    fn kinds(src: &str) -> Vec<(TokenKind, &str)> {
        let (tokens, _) = Lexer::tokenize(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
        tokens.iter().map(|t| (t.kind, t.text(src))).collect()
    }

    fn lex_error(src: &str) -> ParseError {
        Lexer::tokenize(src).expect_err(src)
    }

    #[test]
    fn identifiers_keywords_and_reserved_words() {
        assert_eq!(
            kinds("foo _bar baz2 at:put: x:=y Ünïcödé thisContext"),
            vec![
                (Identifier, "foo"),
                (Identifier, "_bar"),
                (Identifier, "baz2"),
                (Keyword, "at:"),
                (Keyword, "put:"),
                (Identifier, "x"),
                (Assign, ":="),
                (Identifier, "y"),
                (Identifier, "Ünïcödé"),
                (Identifier, "thisContext"),
                (Eof, ""),
            ]
        );
        assert!(RESERVED_WORDS.iter().all(|w| is_reserved_word(w)));
        assert!(!is_reserved_word("selfish"));
    }

    #[test]
    fn binary_selectors_are_greedy_runs() {
        assert_eq!(
            kinds("a+b -- c<=d x>-1 e|f g,h ~~ -> != !== a±b ·×÷"),
            vec![
                (Identifier, "a"),
                (Binary, "+"),
                (Identifier, "b"),
                (Binary, "--"),
                (Identifier, "c"),
                (Binary, "<="),
                (Identifier, "d"),
                (Identifier, "x"),
                (Binary, ">-"),
                (Integer, "1"),
                (Identifier, "e"),
                (Binary, "|"),
                (Identifier, "f"),
                (Identifier, "g"),
                (Binary, ","),
                (Identifier, "h"),
                (Binary, "~~"),
                (Binary, "->"),
                (Binary, "!="),
                (Binary, "!=="),
                (Identifier, "a"),
                (Binary, "±"),
                (Identifier, "b"),
                (Binary, "·×÷"),
                (Eof, ""),
            ]
        );
        assert!(is_binary_char('!') && is_binary_char('±') && !is_binary_char('→'));
    }

    #[test]
    fn numbers() {
        assert_eq!(
            kinds(
                "42 16rFF 16rff 2r-101 1e3 1e-3 100e-2 1.5 1.0e-5 2r1.1e2 1.5s2 3s 3s2 1.5s 3sqrt 1. 1.e5 12345678901234567890"
            ),
            vec![
                (Integer, "42"),
                (Integer, "16rFF"),
                (Integer, "16rff"),
                (Integer, "2r-101"),
                (Integer, "1e3"),
                (Float, "1e-3"),
                (Integer, "100e-2"),
                (Float, "1.5"),
                (Float, "1.0e-5"),
                (Float, "2r1.1e2"),
                (ScaledDecimal, "1.5s2"),
                (ScaledDecimal, "3s"),
                (ScaledDecimal, "3s2"),
                (ScaledDecimal, "1.5s"),
                (Integer, "3"),
                (Identifier, "sqrt"),
                (Integer, "1"),
                (Period, "."),
                (Integer, "1"),
                (Period, "."),
                (Identifier, "e5"),
                (Integer, "12345678901234567890"),
                (Eof, ""),
            ]
        );
        assert_eq!(
            kinds("1.0d2 1.0q-2 1d 1e"),
            vec![
                (Float, "1.0d2"),
                (Float, "1.0q-2"),
                (Integer, "1"),
                (Identifier, "d"),
                (Integer, "1"),
                (Identifier, "e"),
                (Eof, ""),
            ]
        );
        // No literal has both an exponent and a scale (D175): `1.5e2s2` is the Float `1.5e2`
        // followed by the identifier `s2`, a unary send, as ANSI's grammar and Pharo read it.
        assert_eq!(
            kinds("1.5e2s2 1e2s"),
            vec![
                (Float, "1.5e2"),
                (Identifier, "s2"),
                (Integer, "1e2"),
                (Identifier, "s"),
                (Eof, ""),
            ]
        );
        assert!(lex_error("16r").message.contains("digit in base 16"));
        assert!(lex_error("1r0").message.contains("invalid radix"));
        assert!(lex_error("37r1").message.contains("invalid radix"));
        assert!(
            lex_error("1e99999999999")
                .message
                .contains("exponent too large")
        );
    }

    #[test]
    fn an_integer_literals_exponent_has_a_limit() {
        // §1.11: the magnitude of the exponent, whatever the radix and the digits before it.
        for text in ["1e10000", "-13rC1e10000", "0e10000", "2r1e4096"] {
            let parts = NumberParts::parse(text).unwrap();
            assert_eq!(parts.kind(), NumberKind::Integer, "{text}");
            assert!(parts.exponent.is_some(), "{text}");
        }
        for text in ["1e10001", "0e10001", "2r1e2147483647", "-7d99999"] {
            let error = lex_error(text);
            assert!(
                error.message.contains("at most 10000"),
                "{text}: {}",
                error.message
            );
        }
        let zeros = |n| format!("1{}e-{n}", "0".repeat(n));
        assert_eq!(
            NumberParts::parse(&zeros(10_000)).unwrap().kind(),
            NumberKind::Integer
        );
        assert!(lex_error(&zeros(10_001)).message.contains("at most 10000"));
        // A Float needs none: beyond its range it is infinite or 0.
        assert_eq!(
            NumberParts::parse("1.0e10001").unwrap().float_value(),
            f64::INFINITY
        );
        assert_eq!(NumberParts::parse("1e-10001").unwrap().float_value(), 0.0);
    }

    #[test]
    fn number_parts_values() {
        let p = NumberParts::parse("16rFF").unwrap();
        assert_eq!(
            (p.radix, p.integer_digits, p.integer_value()),
            (16, "FF", Some(255))
        );
        assert_eq!(
            NumberParts::parse("-16r8000").unwrap().integer_value(),
            Some(-32768)
        );
        assert_eq!(
            NumberParts::parse("16r-10").unwrap().integer_value(),
            Some(-16)
        );
        assert_eq!(
            NumberParts::parse("1e3").unwrap().integer_value(),
            Some(1000)
        );
        assert_eq!(
            NumberParts::parse("100e-2").unwrap().integer_value(),
            Some(1)
        );
        assert_eq!(
            NumberParts::parse("2r100e-2").unwrap().integer_value(),
            Some(1)
        );
        assert_eq!(
            NumberParts::parse("1e-3").unwrap().kind(),
            NumberKind::Float
        );
        assert_eq!(NumberParts::parse("1e-3").unwrap().float_value(), 0.001);
        assert_eq!(
            NumberParts::parse("12345678901234567890")
                .unwrap()
                .integer_value(),
            None
        );
        assert_eq!(
            NumberParts::parse("9223372036854775807")
                .unwrap()
                .integer_value(),
            Some(i64::MAX)
        );
        assert_eq!(NumberParts::parse("1e100").unwrap().integer_value(), None);
        assert_eq!(NumberParts::parse("2r1.1e2").unwrap().float_value(), 6.0);
        assert_eq!(NumberParts::parse("-1.5e1").unwrap().float_value(), -15.0);
        assert_eq!(
            NumberParts::parse("3r20.2").unwrap().float_value(),
            6.0 + 2.0 / 3.0
        );
        let s = NumberParts::parse("1.5s2").unwrap();
        assert_eq!(
            (s.kind(), s.scale, s.fraction_digits),
            (NumberKind::ScaledDecimal, Some(2), Some("5"))
        );
        assert_eq!(NumberParts::parse("1.25s").unwrap().scale, Some(2));
        assert_eq!(NumberParts::parse("3s").unwrap().scale, Some(0));
        assert_eq!(NumberParts::parse("1.5s2").unwrap().integer_value(), None);
        assert!(NumberParts::parse("3 ").is_none());
        assert!(NumberParts::parse("-").is_none());
        assert!(NumberParts::parse("abc").is_none());
        assert!(NumberParts::parse("").is_none());
    }

    #[test]
    fn strings_symbols_characters() {
        assert_eq!(
            kinds(
                "'it''s' '' #foo #at:put: #foo:bar #+ #-> #'quoted''s' #( #[ $a $  $' $$ $é ##foo ###'q' ##+"
            ),
            vec![
                (String, "'it''s'"),
                (String, "''"),
                (Symbol, "#foo"),
                (Symbol, "#at:put:"),
                (Symbol, "#foo:bar"),
                (Symbol, "#+"),
                (Symbol, "#->"),
                (Symbol, "#'quoted''s'"),
                (LiteralArrayOpen, "#("),
                (ByteArrayOpen, "#["),
                (Character, "$a"),
                (Character, "$ "),
                (Character, "$'"),
                (Character, "$$"),
                (Character, "$é"),
                (Symbol, "##foo"),
                (Symbol, "###'q'"),
                (Symbol, "##+"),
                (Eof, ""),
            ]
        );
        assert!(lex_error("'abc").message.contains("unterminated string"));
        assert!(lex_error("#'abc").message.contains("unterminated string"));
        assert!(lex_error("$").message.contains("character expected"));
        assert!(lex_error("#1").message.contains("literal expected"));
        assert!(lex_error("# foo").message.contains("literal expected"));
        assert!(lex_error("#{").message.contains("literal expected"));
        assert!(lex_error("##(").message.contains("literal expected"));
        assert!(lex_error("##").message.contains("literal expected"));
    }

    #[test]
    fn punctuation() {
        assert_eq!(
            kinds("^ . ; : := ( ) [ ] { } :x"),
            vec![
                (Caret, "^"),
                (Period, "."),
                (Semicolon, ";"),
                (Colon, ":"),
                (Assign, ":="),
                (LParen, "("),
                (RParen, ")"),
                (LBracket, "["),
                (RBracket, "]"),
                (LBrace, "{"),
                (RBrace, "}"),
                (Colon, ":"),
                (Identifier, "x"),
                (Eof, ""),
            ]
        );
    }

    #[test]
    fn comments_are_skipped_and_recorded() {
        let src = "foo \"first\" bar\"second\"\r\t\"third\" ^ 1";
        let (tokens, comments) = Lexer::tokenize(src).unwrap();
        let texts: Vec<_> = tokens.iter().map(|t| t.text(src)).collect();
        assert_eq!(texts, vec!["foo", "bar", "^", "1", ""]);
        let comment_texts: Vec<_> = comments.iter().map(|s| s.slice(src)).collect();
        assert_eq!(comment_texts, vec!["\"first\"", "\"second\"", "\"third\""]);
        assert!(
            lex_error("foo \"unterminated")
                .message
                .contains("unterminated comment")
        );
        // A comment can appear between any two tokens, including inside a keyword message.
        assert_eq!(kinds("a\"c\"at:\"c\"1").len(), 4);
    }

    #[test]
    fn eof_is_sticky_and_spans_are_offsets() {
        let mut lexer = Lexer::new("  x ");
        let t = lexer.next_token().unwrap();
        assert_eq!((t.kind, t.span), (Identifier, Span::new(2, 3)));
        assert_eq!(lexer.next_token().unwrap().kind, Eof);
        assert_eq!(lexer.next_token().unwrap().span, Span::new(4, 4));
        assert_eq!(lexer.source(), "  x ");
    }

    #[test]
    fn non_letter_unicode_is_rejected() {
        let err = lex_error("x → y");
        assert!(err.message.contains("unexpected character"), "{err}");
        assert_eq!(err.span, Span::new(2, 5));
        // Non-breaking space is not a separator either.
        assert!(
            lex_error("x\u{a0}y")
                .message
                .contains("unexpected character")
        );
    }
}
