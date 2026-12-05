//! A strict JSON reader and writer for the change journal (ADR-035 J.3; slice WS-RJ1), standard
//! library only (ADR-007): what the journal's reader needs to treat `journal.jsonl` and the
//! manifests as data an attacker with the user's files could have written, and what the host
//! writes — the manifests, the answers of the journal's primitives.
//!
//! Strict where RFC 8259 lets a reader choose: numbers are integers that fit an `i64` (the journal
//! writes no other: sequence numbers, times, epochs, units, counts), an object names a key once,
//! nesting stops at [`MAX_DEPTH`], and nothing but whitespace may follow the value. A string is
//! UTF-8 with its escapes resolved, a lone surrogate refused.
//!
//! [`parse_message`] reads a JSON-RPC message of the client's or the image's for the supervisor,
//! which must read the messages the endpoint's reader (`Json`, RFC 8259) reads, and none it
//! refuses (slice WS-K63's re-review): every RFC 8259 number (an integer that fits an `i64` as
//! [`Value::Int`], any other as [`Value::Number`], its text kept), a key named twice (the last one
//! counts, as in `Json`'s `Dictionary`), nesting to [`MESSAGE_MAX_DEPTH`], bytes in a string that
//! are not UTF-8 read as U+FFFD, as the image's standard input decodes them (`SystemStdio`); a
//! lone surrogate is refused, as `Json` refuses it.

use std::fmt::Write as _;

/// How deep arrays and objects may nest: a journal line nests four levels.
pub const MAX_DEPTH: usize = 16;

/// How deep a message [`parse_message`] reads may nest.
pub const MESSAGE_MAX_DEPTH: usize = 128;

/// A JSON value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// Any other number, as written: a fraction, an exponent or an integer beyond an `i64`. Only
    /// [`parse_message`] reads one; [`render`] writes the text back.
    Number(String),
    /// A string.
    Str(String),
    /// An array.
    Array(Vec<Value>),
    /// An object, its members in their order.
    Object(Vec<(String, Value)>),
}

impl Value {
    /// The member `key` of an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The string, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The integer, if this is one.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// The elements, if this is an array.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The members, if this is an object.
    pub fn as_object(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Object(members) => Some(members),
            _ => None,
        }
    }

    /// A string value.
    pub fn str(text: impl Into<String>) -> Value {
        Value::Str(text.into())
    }

    /// An integer value from an unsigned count, saturated at `i64::MAX`.
    pub fn count(n: impl TryInto<i64>) -> Value {
        Value::Int(n.try_into().unwrap_or(i64::MAX))
    }

    /// An object from `(key, value)` pairs.
    pub fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
        Value::Object(
            members
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }
}

/// Why a text is not JSON, with the byte offset where reading stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    /// The offset into the text.
    pub at: usize,
    /// What was wrong.
    pub reason: &'static str,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.reason, self.at)
    }
}

/// Parses `text`, one value and nothing but whitespace after it.
pub fn parse(text: &[u8]) -> Result<Value, JsonError> {
    read(text, false)
}

/// Parses a JSON-RPC message as leniently as RFC 8259 allows (the module documentation): what
/// fails here is no JSON text.
pub fn parse_message(text: &[u8]) -> Result<Value, JsonError> {
    read(text, true)
}

fn read(text: &[u8], lenient: bool) -> Result<Value, JsonError> {
    let mut reader = Reader {
        text,
        at: 0,
        lenient,
    };
    reader.space();
    let value = reader.value(0)?;
    reader.space();
    if reader.at != text.len() {
        return Err(reader.error("text after the value"));
    }
    Ok(value)
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    /// [`parse_message`]'s reading.
    lenient: bool,
}

impl Reader<'_> {
    fn error(&self, reason: &'static str) -> JsonError {
        JsonError {
            at: self.at,
            reason,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn literal(&mut self, word: &[u8], value: Value) -> Result<Value, JsonError> {
        if self.text[self.at..].starts_with(word) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(self.error("not a JSON value"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, JsonError> {
        match self.peek() {
            None => Err(self.error("the text ends before a value")),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'"') => self.string().map(Value::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[') => {
                if depth >= self.max_depth() {
                    return Err(self.error("nested too deep"));
                }
                self.at += 1;
                let mut items = Vec::new();
                self.space();
                if self.peek() == Some(b']') {
                    self.at += 1;
                    return Ok(Value::Array(items));
                }
                loop {
                    self.space();
                    items.push(self.value(depth + 1)?);
                    self.space();
                    match self.peek() {
                        Some(b',') => self.at += 1,
                        Some(b']') => {
                            self.at += 1;
                            return Ok(Value::Array(items));
                        }
                        _ => return Err(self.error("an array's elements are not separated")),
                    }
                }
            }
            Some(b'{') => {
                if depth >= self.max_depth() {
                    return Err(self.error("nested too deep"));
                }
                self.at += 1;
                let mut members: Vec<(String, Value)> = Vec::new();
                // The review's n3: a key looked up once, not against every key before it.
                let mut keys: std::collections::BTreeSet<String> =
                    std::collections::BTreeSet::new();
                self.space();
                if self.peek() == Some(b'}') {
                    self.at += 1;
                    return Ok(Value::Object(members));
                }
                loop {
                    self.space();
                    if self.peek() != Some(b'"') {
                        return Err(self.error("an object's key is not a string"));
                    }
                    let key = self.string()?;
                    let again = !keys.insert(key.clone());
                    if again && !self.lenient {
                        return Err(self.error("an object names a key twice"));
                    }
                    self.space();
                    if self.peek() != Some(b':') {
                        return Err(self.error("a key without its value"));
                    }
                    self.at += 1;
                    self.space();
                    let value = self.value(depth + 1)?;
                    if again {
                        // A message's key named again: the last one counts.
                        members.retain(|(k, _)| *k != key);
                    }
                    members.push((key, value));
                    self.space();
                    match self.peek() {
                        Some(b',') => self.at += 1,
                        Some(b'}') => {
                            self.at += 1;
                            return Ok(Value::Object(members));
                        }
                        _ => return Err(self.error("an object's members are not separated")),
                    }
                }
            }
            Some(_) => Err(self.error("not a JSON value")),
        }
    }

    fn max_depth(&self) -> usize {
        if self.lenient {
            MESSAGE_MAX_DEPTH
        } else {
            MAX_DEPTH
        }
    }

    fn number(&mut self) -> Result<Value, JsonError> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        let digits = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        if self.at == digits || (self.text[digits] == b'0' && self.at - digits > 1) {
            return Err(self.error("not a JSON number"));
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            if !self.lenient {
                return Err(self.error("a number that is no integer"));
            }
            if self.peek() == Some(b'.') {
                self.at += 1;
                self.digits()?;
            }
            if matches!(self.peek(), Some(b'e' | b'E')) {
                self.at += 1;
                if matches!(self.peek(), Some(b'+' | b'-')) {
                    self.at += 1;
                }
                self.digits()?;
            }
            return Ok(Value::Number(self.text_since(start)));
        }
        let text = self.text_since(start);
        match text.parse::<i64>() {
            Ok(n) => Ok(Value::Int(n)),
            Err(_) if self.lenient => Ok(Value::Number(text)),
            Err(_) => Err(self.error("an integer out of range")),
        }
    }

    /// One or more digits, as a fraction or an exponent needs them.
    fn digits(&mut self) -> Result<(), JsonError> {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        if self.at == from {
            return Err(self.error("not a JSON number"));
        }
        Ok(())
    }

    /// The text read since `start`, which is ASCII.
    fn text_since(&self, start: usize) -> String {
        String::from_utf8_lossy(&self.text[start..self.at]).into_owned()
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let Some(digits) = self.text.get(self.at..self.at + 4) else {
            return Err(self.error("a \\u escape is cut"));
        };
        let text = std::str::from_utf8(digits).map_err(|_| self.error("a bad \\u escape"))?;
        let code = u32::from_str_radix(text, 16).map_err(|_| self.error("a bad \\u escape"))?;
        self.at += 4;
        Ok(code)
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.at += 1;
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.error("a string is not closed"));
            };
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let Some(escape) = self.peek() else {
                        return Err(self.error("a string is not closed"));
                    };
                    self.at += 1;
                    let simple = match escape {
                        b'"' => Some(b'"'),
                        b'\\' => Some(b'\\'),
                        b'/' => Some(b'/'),
                        b'b' => Some(8),
                        b'f' => Some(12),
                        b'n' => Some(b'\n'),
                        b'r' => Some(b'\r'),
                        b't' => Some(b'\t'),
                        b'u' => None,
                        _ => return Err(self.error("an unknown escape")),
                    };
                    if let Some(simple) = simple {
                        bytes.push(simple);
                        continue;
                    }
                    let first = self.hex4()?;
                    let code = if (0xd800..0xdc00).contains(&first) {
                        if !self.text[self.at..].starts_with(b"\\u") {
                            return Err(self.error("a lone surrogate"));
                        }
                        self.at += 2;
                        let second = self.hex4()?;
                        if !(0xdc00..0xe000).contains(&second) {
                            return Err(self.error("a lone surrogate"));
                        }
                        0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00)
                    } else if (0xdc00..0xe000).contains(&first) {
                        return Err(self.error("a lone surrogate"));
                    } else {
                        first
                    };
                    let character = char::from_u32(code).ok_or_else(|| self.error("a bad code"))?;
                    let mut buffer = [0u8; 4];
                    bytes.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
                }
                0..=31 => return Err(self.error("a control character in a string")),
                _ => bytes.push(byte),
            }
        }
        if self.lenient {
            // A message's bytes that are not UTF-8 read as U+FFFD, as the image reads them (slice
            // WS-K63's third review).
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }
        String::from_utf8(bytes).map_err(|_| self.error("a string that is not UTF-8"))
    }
}

/// `value` as JSON text without whitespace, members in their order.
pub fn render(value: &Value) -> String {
    let mut out = String::new();
    render_into(value, &mut out);
    out
}

fn render_into(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(n) => {
            let _ = write!(out, "{n}");
        }
        Value::Number(text) => out.push_str(text),
        Value::Str(text) => render_string(text, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                render_into(item, out);
            }
            out.push(']');
        }
        Value::Object(members) => {
            out.push('{');
            for (i, (key, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                render_string(key, out);
                out.push(':');
                render_into(item, out);
            }
            out.push('}');
        }
    }
}

fn render_string(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_journal_writes() {
        let value = parse(br#" {"seq":12,"kind":"codeChange","ws":null,"ok":true,"no":false,"files":["A/B.class.st"],"n":-3} "#).unwrap();
        assert_eq!(value.get("seq"), Some(&Value::Int(12)));
        assert_eq!(
            value.get("kind").and_then(Value::as_str),
            Some("codeChange")
        );
        assert_eq!(value.get("ws"), Some(&Value::Null));
        assert_eq!(value.get("ok"), Some(&Value::Bool(true)));
        assert_eq!(value.get("n"), Some(&Value::Int(-3)));
        assert_eq!(
            value
                .get("files")
                .and_then(Value::as_array)
                .map(<[Value]>::len),
            Some(1)
        );
        assert_eq!(
            render(&value),
            r#"{"seq":12,"kind":"codeChange","ws":null,"ok":true,"no":false,"files":["A/B.class.st"],"n":-3}"#
        );
    }

    #[test]
    fn strings_round_trip_with_their_escapes() {
        let text = "a \"quote\", a \\, a line\nand a tab\t, \u{1} and é and 😀";
        let rendered = render(&Value::str(text));
        assert_eq!(parse(rendered.as_bytes()).unwrap(), Value::str(text));
        assert_eq!(
            parse(br#""\u00e9\ud83d\ude00\/""#).unwrap(),
            Value::str("é😀/")
        );
    }

    #[test]
    fn everything_else_is_refused() {
        for bad in [
            &b""[..],
            b"nul",
            b"{\"a\":1,\"a\":2}",
            b"{\"a\" 1}",
            b"[1 2]",
            b"1.5",
            b"1e3",
            b"01",
            b"-",
            b"99999999999999999999",
            b"\"\\ud800\"",
            b"\"\\udc00\"",
            b"\"\\x\"",
            b"\"a\nb\"",
            b"\"open",
            b"{} x",
            b"\"\xff\"",
            b"{1:2}",
        ] {
            assert!(parse(bad).is_err(), "{:?}", String::from_utf8_lossy(bad));
        }
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert!(parse(deep.as_bytes()).is_err());
        let fine = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(parse(fine.as_bytes()).is_ok());
    }

    /// Slice WS-K63's re-review: the supervisor reads the messages the endpoint's `Json` reads — a
    /// float in a client's `_meta` left a call untracked —, numbers kept as written, and refuses
    /// what `Json` refuses.
    #[test]
    fn a_message_reads_every_json_text() {
        let line = br#"{"id":7,"_meta":{"k63":1.5,"big":99999999999999999999,"e":-2E+3,"n":0.25e-1},"a":1,"a":2}"#;
        let value = parse_message(line).unwrap();
        assert_eq!(value.get("id"), Some(&Value::Int(7)));
        assert_eq!(value.get("a"), Some(&Value::Int(2)), "the last key counts");
        let meta = value.get("_meta").unwrap();
        for (key, text) in [
            ("k63", "1.5"),
            ("big", "99999999999999999999"),
            ("e", "-2E+3"),
            ("n", "0.25e-1"),
        ] {
            assert_eq!(meta.get(key), Some(&Value::Number(text.to_string())));
        }
        assert_eq!(
            render(meta),
            r#"{"k63":1.5,"big":99999999999999999999,"e":-2E+3,"n":0.25e-1}"#
        );
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert!(parse_message(deep.as_bytes()).is_ok());
        assert_eq!(
            parse_message(b"\"a\xffb\"").unwrap(),
            Value::str("a\u{fffd}b"),
            "bytes that are not UTF-8 read as the image reads them"
        );
        for bad in [
            &b""[..],
            b"{not json",
            b"1.",
            b".5",
            b"1e",
            b"01",
            b"[1 2]",
            b"{} x",
            b"\"\\ud800\"",
        ] {
            assert!(
                parse_message(bad).is_err(),
                "{:?}",
                String::from_utf8_lossy(bad)
            );
        }
        assert!(
            parse(br#"{"k63":1.5}"#).is_err(),
            "the journal's reader stays strict"
        );
    }
}
