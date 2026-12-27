//! Lexer, parser and AST for ManyTalk sources (ADR-004), the Tonel package reader
//! ([`tonel`]) and a reader for the Squeak/Pharo chunk format used by the acceptance test.
//!
//! Specification: ADR-004 (syntax policy: standard Smalltalk-80/ANSI, unextended; Tonel
//! sources with declarations as header data).
//!
//! # Accepted grammar
//!
//! The parser accepts Smalltalk-80 method definitions ([`parse_method`]) and expression
//! sequences for doits ([`parse_doit`], [`parse_expressions`]). In EBNF-ish notation
//! (`{ x }` is repetition, `[ x ]` is optional):
//!
//! ```text
//! method        = pattern [pragmas] [temporaries] [pragmas] statements
//! doit          = [temporaries] statements
//! pattern       = identifier | binary-selector identifier | { keyword identifier }+
//! pragmas       = { '<' ( identifier | binary-selector literal | { keyword literal }+ ) '>' }
//! temporaries   = '|' { declaration } '|'
//! declaration   = identifier | 'var' identifier | identifier ':=' primary
//! statements    = { statement '.' } [ statement ] [ '.' ]
//! statement     = '^' expression | expression
//! expression    = identifier ':=' expression | cascade
//! cascade       = keyword-expr { ';' message }
//! message       = identifier | binary-selector unary-expr | { keyword binary-expr }+
//! keyword-expr  = binary-expr { keyword binary-expr }
//! binary-expr   = unary-expr { binary-selector unary-expr }
//! unary-expr    = primary { identifier }
//! primary       = identifier | literal | block | '(' expression ')' | '{' statements '}'
//! block         = '[' { ':' identifier } [ '|' ] [temporaries] statements ']'
//! literal       = number | string | symbol | character | 'nil' | 'true' | 'false'
//!               | '#(' { array-element } ')' | '#[' { integer } ']'
//! array-element = literal | identifier | keyword+ | binary-selector | '(' { array-element } ')'
//! number        = ['-'] digits [ 'r' ['-'] radix-digits ] [ '.' radix-digits ]
//!                 [ ('e'|'d'|'q') ['-'] digits | 's' [digits] ]
//! ```
//!
//! Identifiers start with a letter or `_` and continue with letters, digits and `_`; a keyword
//! is an identifier immediately followed by `:` (but `x:=` is `x` followed by `:=`). Binary
//! selectors are maximal runs of `+ - * / \ < > = ~ @ % | & ? , !` (in chunk files `!` is
//! written `!!`; the chunk reader unescapes it before the lexer sees the source). Comments
//! `"..."` are skipped and their spans recorded on the resulting node. The reserved words
//! `self`, `super`, `thisContext`, `nil`, `true` and `false` cannot be assigned to or declared
//! as variables.
//!
//! Inside a temporaries bar (ADR-012 §1), `var` followed by an identifier is a contextual
//! marker declaring a mutable lexical cell (`| var total |`); anywhere else, and in `| var |`,
//! it is an ordinary identifier. `name := primary` declares an initialised binding; the
//! initialiser is a *primary* (a literal, a variable, a block, a brace array or a parenthesised
//! expression) because the declaration list has no separators: `| count := 0  var total  item |`
//! declares three temporaries, and `| x := self foo |` declares `x := self` and a temporary
//! `foo` — write `| x := (self foo) |`. An initialiser followed by anything but a declaration
//! or the closing bar is rejected with that hint; `var x := 1` is rejected (a cell takes no
//! initialiser). The forms are recorded in [`ast::Temporary`]; what they mean (assign-once
//! bindings, the package policy `#temporaries`) is the compiler's scope analysis.
//!
//! A `-` immediately followed by a digit is a negative number literal only where a primary
//! is expected (`x := -1`, `3 - -4`, `#(1 -2)`); where an operator is expected it is binary
//! minus (`3-4`, `x-1`, `3 -4` all parse as `3 - 4`). This is exactly the result Pharo's
//! scanner/parser pair produces.
//!
//! # Smalltalk-80 baseline and Pharo-era additions
//!
//! Everything in the Blue Book is accepted. The following later conventions, all present in
//! the Pharo 12 sources used as the acceptance corpus, are accepted as well and must be
//! handled by the compiler:
//!
//! - **Brace arrays** `{ a. b. c }` ([`ast::Expression::BraceArray`]).
//! - **Byte arrays** `#[1 2 255]` ([`ast::Literal::ByteArray`]), also nested inside `#( )`.
//! - **Scaled decimals** `1.5s2`, `3s`, `1s2` ([`ast::Literal::ScaledDecimal`]).
//! - **Radix floats and exponents** `2r1.1e2`, `16r1F`, `1e3` (an `Integer`), `1e-3` (a
//!   `Float`, because the value is not integral — Pharo's rule), `1.0d-5`, `1.0q2`.
//! - **Pragmas** `<primitive: 60>`, `<primitive: 'name' module: 'm' error: ec>`, `<foo>`,
//!   `<foo: #(a b)>`; an identifier argument is only accepted in a `primitive:` pragma and is
//!   recorded as a [`ast::Literal::Symbol`].
//! - **`||` after block parameters** (`[:x || t | ... ]`) opens the temporaries list.
//! - **Literal-array punctuation**: inside `#( )` the tokens `. ; ^ : := [ ] { }` become
//!   symbols, as in Pharo (its FFI structure descriptors rely on `#( double x; double y; )`).
//! - **Repeated periods** between statements (`foo.. bar`) are tolerated, as in Pharo.
//! - **Statements after a return** (`^ self. foo`) are kept; the compiler should report them
//!   as unreachable. A `^` may also appear as a brace-array element (`{ 1. ^ 2 }`), which is
//!   why [`ast::Expression::BraceArray`] holds statements.
//! - **`true`, `false`, `nil` as unary selectors** (`RBCondition true`) are message sends; as
//!   primaries they remain literals, and they are not accepted in cascades.
//! - **`##foo`**: repeated hashes before a symbol are accepted (`##foo` is `#foo`).
//! - **Unicode operators** `· × ÷ ±` are binary-selector characters, as in Pharo.
//! - **Cascades** accept any message send as receiver expression, including a parenthesised
//!   one; `3; foo` is rejected.
//!
//! `thisContext` is treated as a reserved pseudo-variable like `self` and `super`; the
//! compiler decides what it means. Pharo's `#{ }` form is rejected.
//!
//! # Invariants
//!
//! - A source nests as deep as [`nesting`] allows, whatever stack the calling thread has.
//! - Every node carries a byte-offset [`Span`] into the source it was parsed from.
//! - Parsing never panics on any input (tested with random byte strings).
//! - Tokens borrow the source; the AST owns its strings so it may outlive the source text.

pub mod ast;
pub mod chunk;
pub mod lexer;
pub mod nesting;
pub mod parser;
pub mod tonel;

pub use parser::{parse_doit, parse_expressions, parse_method};
pub use tonel::{
    ClassSideForm, ClassVariablesPolicy, DeclaredRule, GlobalDecl, Project, ProjectHeader,
    TemporariesPolicy, TonelError, TonelPackage, read_corpus, read_package, read_project,
    read_roots,
};

use std::fmt;

/// A half-open byte range `start..end` into a source string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    /// Byte offset of the first byte.
    pub start: usize,
    /// Byte offset one past the last byte.
    pub end: usize,
}

impl Span {
    /// Creates a span; `end` is clamped to be at least `start`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end: if end < start { start } else { end },
        }
    }

    /// Number of bytes covered.
    pub const fn len(&self) -> usize {
        self.end - self.start
    }

    /// Whether the span covers no bytes.
    pub const fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// The smallest span covering both `self` and `other`.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    /// The covered text, clamped to the source and to character boundaries.
    pub fn slice<'a>(&self, source: &'a str) -> &'a str {
        let mut start = self.start.min(source.len());
        let mut end = self.end.min(source.len());
        while !source.is_char_boundary(start) {
            start -= 1;
        }
        while !source.is_char_boundary(end) {
            end += 1;
        }
        &source[start..end]
    }

    /// One-based line and column (in characters) of the span start, treating `\r`, `\n` and
    /// `\r\n` as line terminators. A start past the source counts to its end, one inside a
    /// character counts that character.
    ///
    /// This counts from the start of `source` at each call: a caller asking for many positions
    /// of one source keeps a [`LineCursor`] or calls [`line_columns`], which count each byte
    /// once (the size audit's finding F18, slice WS-K78).
    pub fn line_column(&self, source: &str) -> (usize, usize) {
        LineCursor::new(source).line_column(self.start)
    }
}

/// The one-based line and column of byte offsets of one source, carried forward from the last
/// offset asked for (the size audit's finding F18, slice WS-K78): asked in increasing order,
/// the positions of a whole file cost one pass over it, where [`Span::line_column`] counts from
/// the start each time and n positions cost n passes. An offset before the last one starts the
/// count again from the source's start; the answers are always [`Span::line_column`]'s.
#[derive(Clone, Debug)]
pub struct LineCursor<'a> {
    source: &'a str,
    /// The byte offset counted up to, a character boundary.
    at: usize,
    line: usize,
    column: usize,
    /// Whether the byte before `at` is `\r`: a `\n` right after it ends no second line.
    after_cr: bool,
}

impl<'a> LineCursor<'a> {
    /// A cursor at the start of `source`.
    pub const fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            line: 1,
            column: 1,
            after_cr: false,
        }
    }

    /// The one-based line and column (in characters) of the byte offset `offset`, as
    /// `Span::new(offset, offset).line_column(source)` answers them.
    pub fn line_column(&mut self, offset: usize) -> (usize, usize) {
        let mut target = offset.min(self.source.len());
        while !self.source.is_char_boundary(target) {
            target += 1;
        }
        if target < self.at {
            *self = Self::new(self.source);
        }
        #[cfg(test)]
        scans::add(target - self.at);
        // CR and LF are ASCII and never part of a multi-byte character, so a byte scan counts
        // the lines as a character scan does; a column counts the bytes that start a character.
        for &byte in &self.source.as_bytes()[self.at..target] {
            match byte {
                b'\n' if self.after_cr => {}
                b'\n' | b'\r' => {
                    self.line += 1;
                    self.column = 1;
                }
                _ if (byte & 0xC0) != 0x80 => self.column += 1,
                _ => {}
            }
            self.after_cr = byte == b'\r';
        }
        self.at = target;
        (self.line, self.column)
    }
}

/// The one-based lines and columns of `offsets` in `source`, in the order given, counted in
/// one pass over the source whatever that order (a [`LineCursor`] over the offsets sorted):
/// what the warnings of one method or doit report, where a position each from the start of the
/// source would cost the number of warnings times its size (slice WS-K78).
pub fn line_columns(source: &str, offsets: &[usize]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..offsets.len()).collect();
    order.sort_by_key(|&index| offsets[index]);
    let mut cursor = LineCursor::new(source);
    let mut positions = vec![(1, 1); offsets.len()];
    for index in order {
        positions[index] = cursor.line_column(offsets[index]);
    }
    positions
}

/// The test hook of WS-K78's forcing tests: the bytes every [`LineCursor`] of this thread has
/// scanned, so that a test can bound the line counting of a parse by the file's size — a count
/// from the start for each method shows as a multiple of it.
#[cfg(test)]
pub(crate) mod scans {
    use std::cell::Cell;

    thread_local! {
        static SCANNED: Cell<usize> = const { Cell::new(0) };
    }

    pub(crate) fn add(bytes: usize) {
        SCANNED.with(|scanned| scanned.set(scanned.get() + bytes));
    }

    /// The bytes scanned on this thread since the last call, and the count reset.
    pub(crate) fn take() -> usize {
        SCANNED.with(|scanned| scanned.replace(0))
    }
}

/// A lexical or syntactic error with the source range it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// Human-readable description of what went wrong.
    pub message: String,
    /// Where it went wrong; empty spans point at a position (for instance end of input).
    pub span: Span,
    /// Whether the source nests deeper than the parsing thread's stack is for ([`nesting`]).
    pub(crate) too_deep: bool,
}

impl ParseError {
    /// Creates an error.
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
            too_deep: false,
        }
    }

    /// The error of a source that nests more than `most` levels or blocks.
    pub(crate) fn too_deep(most: u32, what: &str, span: Span) -> Self {
        Self {
            too_deep: true,
            ..Self::new(format!("nested too deep: more than {most} {what}"), span)
        }
    }

    /// A one-line description with line and column, followed by the offending source line.
    pub fn describe(&self, source: &str) -> String {
        let (line, column) = self.span.line_column(source);
        let line_text = lines(source).nth(line - 1).unwrap_or("").trim();
        format!("{}:{}: {}\n    {}", line, column, self.message, line_text)
    }
}

/// Splits `source` into lines, treating `\r`, `\n` and `\r\n` as terminators (as
/// [`Span::line_column`] does).
fn lines(source: &str) -> impl Iterator<Item = &str> {
    source.split_inclusive(['\r', '\n']).filter_map({
        let mut previous_was_cr = false;
        move |piece| {
            let is_lone_lf = piece == "\n" && previous_was_cr;
            previous_was_cr = piece.ends_with('\r');
            (!is_lone_lf).then(|| piece.trim_end_matches(['\r', '\n']))
        }
    })
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at {}..{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for ParseError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_merges_and_slices() {
        let a = Span::new(2, 4);
        let b = Span::new(6, 9);
        assert_eq!(a.to(b), Span::new(2, 9));
        assert_eq!(Span::new(5, 3), Span::new(5, 5));
        assert!(Span::new(5, 3).is_empty());
        assert_eq!(Span::new(0, 3).slice("hello"), "hel");
        assert_eq!(Span::new(3, 99).slice("hello"), "lo");
        // Clamped to character boundaries: "é" is two bytes.
        assert_eq!(Span::new(1, 2).slice("é"), "é");
    }

    #[test]
    fn line_column_counts_all_terminators() {
        let src = "a\rb\nc\r\nd";
        assert_eq!(Span::new(0, 1).line_column(src), (1, 1));
        assert_eq!(Span::new(2, 3).line_column(src), (2, 1));
        assert_eq!(Span::new(4, 5).line_column(src), (3, 1));
        assert_eq!(Span::new(7, 8).line_column(src), (4, 1));
        assert_eq!(Span::new(8, 8).line_column(src), (4, 2));
    }

    /// `Span::line_column` before slice WS-K78, kept as the oracle of the cursor: a character
    /// scan from the start of the source.
    fn line_column_from_the_start(source: &str, offset: usize) -> (usize, usize) {
        let upto = Span::new(0, offset).slice(source);
        let (mut line, mut column, mut previous) = (1, 1, '\0');
        for c in upto.chars() {
            match c {
                '\n' if previous == '\r' => {}
                '\n' | '\r' => {
                    line += 1;
                    column = 1;
                }
                _ => column += 1,
            }
            previous = c;
        }
        (line, column)
    }

    #[test]
    fn the_line_cursor_answers_what_a_count_from_the_start_answers() {
        // Every terminator, a CRLF split by the offsets, multi-byte characters (offsets inside
        // them count the character), a terminator first and last, offsets past the end.
        let sources = [
            "",
            "\n",
            "\r\n",
            "a\rb\nc\r\nd",
            "\r\r\n\n\r",
            "é\r\nü€x\n\rß𝄞y\r",
            "line one\nzwei é\r\ndrei\rvier\n\nfünf",
        ];
        for source in sources {
            let offsets: Vec<usize> = (0..=source.len() + 2).collect();
            let expected: Vec<_> = offsets
                .iter()
                .map(|&offset| line_column_from_the_start(source, offset))
                .collect();
            // Increasing: the cursor carries its count forward.
            let mut cursor = LineCursor::new(source);
            let forward: Vec<_> = offsets.iter().map(|&o| cursor.line_column(o)).collect();
            assert_eq!(forward, expected, "{source:?} forward");
            // Decreasing: each step back starts again from the start.
            let mut cursor = LineCursor::new(source);
            let mut backward: Vec<_> = offsets
                .iter()
                .rev()
                .map(|&o| cursor.line_column(o))
                .collect();
            backward.reverse();
            assert_eq!(backward, expected, "{source:?} backward");
            // `Span::line_column` and `line_columns` in a shuffled order.
            let shuffled: Vec<usize> = (0..offsets.len())
                .map(|i| offsets[(i * 7 + 3) % offsets.len()])
                .collect();
            let positions = line_columns(source, &shuffled);
            for (offset, position) in shuffled.iter().zip(&positions) {
                assert_eq!(
                    *position,
                    line_column_from_the_start(source, *offset),
                    "{source:?} at {offset}"
                );
                assert_eq!(Span::new(*offset, *offset).line_column(source), *position);
            }
        }
    }

    #[test]
    fn the_line_cursor_scans_each_byte_once_going_forward() {
        // WS-K78's bound: positions asked in increasing order cost one pass over the source.
        let source = "x := 1.\n".repeat(1_000);
        scans::take();
        let mut cursor = LineCursor::new(&source);
        for offset in (0..source.len()).step_by(8) {
            assert_eq!(cursor.line_column(offset), (offset / 8 + 1, 1));
        }
        assert!(scans::take() <= source.len());
        let offsets: Vec<usize> = (0..source.len()).step_by(8).rev().collect();
        let positions = line_columns(&source, &offsets);
        assert_eq!(positions.first(), Some(&(1_000, 1)));
        assert!(scans::take() <= source.len());
    }

    #[test]
    fn error_describe_shows_line() {
        let src = "foo\r\t^ 1 +";
        let err = ParseError::new("expression expected", Span::new(10, 10));
        let text = err.describe(src);
        assert!(text.starts_with("2:7: expression expected"), "{text}");
        assert!(text.ends_with("^ 1 +"), "{text}");
        assert_eq!(err.to_string(), "expression expected at 10..10");
        // CRLF, CR and LF terminators all count as one line break.
        let src = "a\r\nb\rc\nd";
        assert_eq!(lines(src).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
        let err = ParseError::new("x", Span::new(7, 8));
        assert_eq!(err.describe(src), "4:1: x\n    d");
    }
}
