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
//! - Every node carries a byte-offset [`Span`] into the source it was parsed from.
//! - Parsing never panics on any input (tested with random byte strings).
//! - Tokens borrow the source; the AST owns its strings so it may outlive the source text.

pub mod ast;
pub mod chunk;
pub mod lexer;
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
    /// `\r\n` as line terminators.
    pub fn line_column(&self, source: &str) -> (usize, usize) {
        let upto = self.slice_prefix(source);
        let mut line = 1;
        let mut col = 1;
        let mut prev = '\0';
        for c in upto.chars() {
            match c {
                '\n' if prev == '\r' => {}
                '\n' | '\r' => {
                    line += 1;
                    col = 1;
                }
                _ => col += 1,
            }
            prev = c;
        }
        (line, col)
    }

    fn slice_prefix<'a>(&self, source: &'a str) -> &'a str {
        Span::new(0, self.start).slice(source)
    }
}

/// A lexical or syntactic error with the source range it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// Human-readable description of what went wrong.
    pub message: String,
    /// Where it went wrong; empty spans point at a position (for instance end of input).
    pub span: Span,
}

impl ParseError {
    /// Creates an error.
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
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
