//! Reader for the Tonel-compatible package format of ADR-004.
//!
//! One package per directory, one class per file:
//!
//! ```text
//! corpus/Kernel-Values/package.st
//!     "Package comment."
//!     Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }
//!
//! corpus/Kernel-Values/Point.class.st
//!     "A Point is an immutable pair of numbers."
//!     Class {
//!         #name : #Point, #superclass : #ValueObject, #category : 'Kernel-Values',
//!         #kind : #value, #fields : [ #x, #y ], #equalityKey : [ #x, #y ],
//!         #constraints : { #x : #number, #y : #number } }
//!
//!     { #category : #arithmetic }
//!     Point >> + aPoint [ ^ Point x: x + aPoint x y: y + aPoint y ]
//!
//!     Point class >> x: ax y: ay [ ^ self basicNew setX: ax y: ay ]
//!
//! corpus/Kernel-Values/Object.extension.st
//!     Extension { #name : #Object }
//!     Object >> isPoint [ ^ false ]
//! ```
//!
//! # Conventions
//!
//! - A file is an optional leading comment (a Smalltalk comment in double quotes; `""` inside
//!   it stands for one `"`), then a header `Package { ... }`, `Class { ... }` or
//!   `Extension { ... }` written as a STON dictionary, then method definitions.
//! - The STON subset accepted is: dictionaries `{ key : value, ... }`, arrays `[ value, ... ]`,
//!   symbols `#name`, `#name:with:`, `#'quoted'`, strings `'...'` (with `''` escapes),
//!   integers, `nil`, `true` and `false`. Dictionary keys are symbols or strings.
//! - `Package` keys: `#name` (required), `#requires` (array of package names, default none),
//!   `#globals` (the globals the package defines besides its classes: either an array of
//!   names or a dictionary `{ #Processor : #ProcessorScheduler }` mapping each name to the
//!   class whose instance the boot creates for it, or `nil`; default none), `#temporaries`
//!   (the package policy of ADR-012 §6, [`TemporariesPolicy`]: `#immutable`, the default, or
//!   `#classic`), `#classVariables` (the package policy of ADR-014 §6,
//!   [`ClassVariablesPolicy`]: `#immutable`, the default, or `#classic`), `#comment`
//!   (alternative to the leading comment). Unknown keys are kept in [`PackageHeader::extra`].
//! - `Class` keys: `#name` and `#superclass` (required; `nil` for the root; never `WeakArray` or
//!   `Ephemeron`, which take no subclass in M8, [`UNSUBCLASSABLE_CLASSES`]), `#category`,
//!   `#kind` (`#identity` — the default —, `#value` or `#abstract`), `#type` (an instance
//!   shape: `#normal`, `#variable`, `#bytes` (also written `#variableByte`), `#words` (also
//!   `#variableWord`), `#weak`, `#immediate`, `#ephemeron` or `#compiledMethod`; default
//!   `#normal`; `#weak` read since slice WS-W2.1 for an identity class without `#instVars`,
//!   [`WEAK_INSTANCE_VARIABLES_REFUSED`], and `#ephemeron` since slice WS-W2.2 for an identity
//!   class, its first named instance variable the key — both refused for a value class —),
//!   `#instVars`, `#classVars`, `#classInstVars`
//!   (identity classes; an entry of the two class-side lists is a class-side declaration, see
//!   below, read into [`ClassDef::class_side`] with its file position), `#fields`,
//!   `#equalityKey` (default: all fields, inherited ones included), `#constraints`
//!   (a dictionary field → constraint symbol; the corpus vocabulary is `#number`,
//!   `#integer`, `#text`, `#value`, `#identity`), `#domain` (a privileged equality domain
//!   whose descriptor comes from the runtime: `#numeric`, `#text`, `#symbol`, `#bytes` or
//!   `#character`; `#fields` then names only the compiler-visible slots) for value classes,
//!   `#escapeSchema` (exception classes), `#exportProjection` (any class: `{ #fields : { … },
//!   #limits : { … } }`, ADR-016 §3, read into [`ExportProjectionDecl`]), `#exportDescriber`
//!   (a selector Symbol, ADR-016 §4: read and kept as data in [`ClassDef::export_describer`],
//!   never run — describers are an extension ManyTalk leaves out, ADR-021 A.2) and
//!   `#comment`. Every name list
//!   accepts symbols and strings alike. Unknown keys are kept in [`ClassDef::extra`].
//! - `Extension` keys: `#name` (required).
//! - A method is an optional metadata dictionary (`{ #category : #accessing }`), then
//!   `ClassName >> pattern [ body ]` or `ClassName class >> pattern [ body ]`. The pattern is
//!   the text between `>>` and the opening bracket; the body is ordinary Smalltalk method
//!   source (temporaries, pragmas, statements). The closing bracket is found by matching
//!   brackets while respecting strings, comments, character literals, quoted symbols and
//!   literal arrays. [`MethodDef::source`] is `pattern body` exactly as it appears in the
//!   file with the opening bracket replaced by a space, so a [`Span`] of the parsed
//!   [`MethodNode`] maps to the file by adding [`MethodDef::source_offset`].
//! - Methods in a class file must belong to the file's class; methods in an extension file
//!   to the extended class. A selector may be defined once per side per file.
//! - Files are read in file-name order; packages are ordered by their `#requires`
//!   dependencies (alphabetically among independent packages). Cycles and unknown
//!   requirements are errors.
//!
//! # Class-side declarations (ADR-014 §2; ADR-021 F.1, §4.9.1)
//!
//! An entry of `#classVars` or `#classInstVars` — a string or a symbol — and each declaration
//! of the classic definition string (`classVariableNames: 'Count local Cache := [ Dictionary
//! new ]'`, [`parse_variable_names`]) follow one grammar, the form word before the name as in a
//! temporaries bar (`| var y |`, ADR-012) and the rule after it:
//!
//! ```text
//! declaration = [ form ] name [ ':=' rule ]
//! form        = 'var' | 'local' | 'dynamic' | 'once'
//! rule        = block | literal | '(' expression ')'
//! ```
//!
//! A form word is a marker only when a name follows it: `'var'` alone declares a variable named
//! `var`, `'local'` one named `local`, `'var local'` a `var` cell named `local`. Without a form
//! the variable is a constant (bound by the class-side `initialize`, sealed afterwards, unless
//! the package declares `#classVariables : #classic`); `var` declares a shared cell; `local`,
//! `dynamic` and `once` declare a constant binding holding a facility — a `ProcessLocal`, a
//! `DynamicBinding`, a `WriteOnce` — which the compiler reads `value` and stores `value:`
//! behind the plain name (the shortcut's standard form, ADR-021 F.1). The rule is the
//! facility's initialisation, kept as source text ([`DeclaredRule`]): a block, a literal, or a
//! parenthesised expression when it is a message — a bare variable is refused, because in the
//! classic string `local Cache := Transcript foo` cannot be told from the rule `Transcript`
//! followed by the declaration `foo`. The forms read the rule differently: `local Cache := [
//! Dictionary new ]` is a fresh value per process (`ProcessLocal fresh:`) and `local Count := 0`
//! a default (`ProcessLocal default:`, as is `local Count` with `nil`); `dynamic Current := nil`
//! is the default of the dynamic binding (`DynamicBinding default:`), so a block rule is refused
//! there (a block would be the default itself, not evaluated); `once Default := [ self new ]` is
//! the rule a `WriteOnce` evaluates in the reading process, so a `once` rule is a block; `once
//! Settings` declares no rule, and a read before the first store signals `UnboundBinding`
//! (§4.9.4). A rule without a form, a rule on `var` (bind a cell in the class-side `initialize`, as ADR-012
//! refuses `| var x := 1 |`), a form or a rule on an instance variable (`#instVars`), a name
//! declared twice and a malformed rule (one that is not one expression) are errors with the
//! entry's file position. Conservative refusals, recorded in ADR-021's notes of slice WS-B7.1.
//!
//! # Invariants
//!
//! - Every error names a file, a line and a column.
//! - Reading never panics on any input (tested with random strings).
//! - Structural header rules of §1.7.1 are checked here: field names are distinct, equality
//!   keys name declared fields without repetition, constraints name declared fields,
//!   identity classes have no value keys and value classes have no instance variables.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::ast::MethodNode;
use crate::nesting::MOST_HEADER_LEVELS;
use crate::{LineCursor, ParseError, Span, parse_method};

// ----- data model -----------------------------------------------------------------------

/// A value of the STON subset used in headers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StonValue {
    /// `nil`
    Nil,
    /// `true`
    True,
    /// `false`
    False,
    /// An integer.
    Integer(i64),
    /// A string `'...'`.
    String(String),
    /// A symbol `#name` or `#'name'`.
    Symbol(String),
    /// An array `[ ... ]`.
    Array(Vec<StonValue>),
    /// A dictionary `{ key : value, ... }` in source order.
    Dictionary(Vec<(StonValue, StonValue)>),
}

impl StonValue {
    /// The text of a symbol or string value.
    pub fn as_name(&self) -> Option<&str> {
        match self {
            StonValue::Symbol(s) | StonValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// The value for a symbol or string key of a dictionary.
    pub fn get(&self, key: &str) -> Option<&StonValue> {
        match self {
            StonValue::Dictionary(pairs) => pairs
                .iter()
                .find(|(k, _)| k.as_name() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    fn describe(&self) -> &'static str {
        match self {
            StonValue::Nil => "nil",
            StonValue::True | StonValue::False => "a boolean",
            StonValue::Integer(_) => "an integer",
            StonValue::String(_) => "a string",
            StonValue::Symbol(_) => "a symbol",
            StonValue::Array(_) => "an array",
            StonValue::Dictionary(_) => "a dictionary",
        }
    }
}

/// An error with the file position it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonelError {
    /// The file.
    pub path: PathBuf,
    /// One-based line, or 0 when the error concerns the whole file or directory.
    pub line: usize,
    /// One-based column in characters, or 0 with `line` 0.
    pub column: usize,
    /// What went wrong.
    pub message: String,
}

impl TonelError {
    /// An error about a whole file or directory.
    pub fn file(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            line: 0,
            column: 0,
            message: message.into(),
        }
    }
}

impl fmt::Display for TonelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.path.display(), self.message)
        } else {
            write!(
                f,
                "{}:{}:{}: {}",
                self.path.display(),
                self.line,
                self.column,
                self.message
            )
        }
    }
}

impl std::error::Error for TonelError {}

/// The package policy for plain temporaries (ADR-012 §6), the manifest key `#temporaries`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TemporariesPolicy {
    /// `#immutable` (the default): a plain `| x |` is an assign-once binding (ADR-012 §2),
    /// `| var x |` a mutable cell, `| x := expr |` an initialised binding.
    #[default]
    Immutable,
    /// `#classic`: every plain temporary is a mutable cell, as in Smalltalk-80; the `var` and
    /// initialised forms stay accepted. The bridge for unconverted classic code (ADR-009
    /// Decision 3).
    Classic,
}

impl TemporariesPolicy {
    /// The manifest symbol: `immutable` or `classic`.
    pub fn symbol(self) -> &'static str {
        match self {
            TemporariesPolicy::Immutable => "immutable",
            TemporariesPolicy::Classic => "classic",
        }
    }

    /// The policy named by a manifest symbol.
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "immutable" => Some(TemporariesPolicy::Immutable),
            "classic" => Some(TemporariesPolicy::Classic),
            _ => None,
        }
    }
}

/// The package policy for class-side variables (ADR-014 §6), the manifest key
/// `#classVariables`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ClassVariablesPolicy {
    /// `#immutable` (the default): a class variable or class-side instance variable is a
    /// constant — bound by its class's class-side `initialize` and sealed afterwards (the boot
    /// phase for the corpus) — unless its declaration carries the marker `var`.
    #[default]
    Immutable,
    /// `#classic`: every class-side variable the package declares is treated as declared `var`
    /// and is never sealed, as in Smalltalk-80. The bridge for unconverted code (ADR-009
    /// Decision 3; `manytalk convert` marks only the variables that need it).
    Classic,
}

impl ClassVariablesPolicy {
    /// The manifest symbol: `immutable` or `classic`.
    pub fn symbol(self) -> &'static str {
        match self {
            ClassVariablesPolicy::Immutable => "immutable",
            ClassVariablesPolicy::Classic => "classic",
        }
    }

    /// The policy named by a manifest symbol.
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "immutable" => Some(ClassVariablesPolicy::Immutable),
            "classic" => Some(ClassVariablesPolicy::Classic),
            _ => None,
        }
    }
}

/// The header list a class-side declaration belongs to (ADR-014 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClassSideList {
    /// `#classVars`: class variables, one binding shared by the class and its subclasses.
    ClassVars,
    /// `#classInstVars`: class-side instance variables, one slot of every class object of the
    /// hierarchy below the declaring class.
    ClassInstVars,
}

impl ClassSideList {
    /// The header key: `classVars` or `classInstVars`.
    pub fn key(self) -> &'static str {
        match self {
            ClassSideList::ClassVars => "classVars",
            ClassSideList::ClassInstVars => "classInstVars",
        }
    }
}

/// The form of a class-side declaration (ADR-014 §2; ADR-021 F.1, §4.9.1): the word before the
/// name in `#classVars`, `#classInstVars` and the classic definition string, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClassSideForm {
    /// No form word: a constant binding, bound by the class-side `initialize` and sealed
    /// afterwards (ADR-014 §1); every declaration under `#classVariables : #classic` is a cell.
    #[default]
    Constant,
    /// `var`: a mutable class-side binding, a shared cell that sealing leaves alone (ADR-014
    /// §2).
    Var,
    /// `local`: a constant binding holding a `ProcessLocal` (§4.9.1's process-local form, §6.4),
    /// read `value` and stored `value:` behind the name.
    Local,
    /// `dynamic`: a constant binding holding a `DynamicBinding` (§4.9.1's dynamic form, §6.3),
    /// read `value` behind the name; a store is refused (`value:during:` binds an extent).
    Dynamic,
    /// `once`: a constant binding holding a `WriteOnce` (§4.9.1's write-once form; ADR-019
    /// K.1), read `value` and stored `value:` behind the name.
    Once,
}

impl ClassSideForm {
    /// The form words, in the order of §4.9.1's table.
    pub const MARKERS: [&str; 4] = ["var", "local", "dynamic", "once"];

    /// The form a marker word declares; `None` for any other word.
    pub fn from_marker(word: &str) -> Option<Self> {
        match word {
            "var" => Some(ClassSideForm::Var),
            "local" => Some(ClassSideForm::Local),
            "dynamic" => Some(ClassSideForm::Dynamic),
            "once" => Some(ClassSideForm::Once),
            _ => None,
        }
    }

    /// The marker word, `None` for a constant.
    pub fn marker(self) -> Option<&'static str> {
        match self {
            ClassSideForm::Constant => None,
            ClassSideForm::Var => Some("var"),
            ClassSideForm::Local => Some("local"),
            ClassSideForm::Dynamic => Some("dynamic"),
            ClassSideForm::Once => Some("once"),
        }
    }

    /// The form Symbol of the metaclass's declarations record (`{ name. form }` pairs, runtime
    /// layout version 8): `var`, `local`, `dynamic` or `once`; a constant has no entry there and
    /// answers `constant`.
    pub fn symbol(self) -> &'static str {
        self.marker().unwrap_or("constant")
    }

    /// Whether the form is `var`.
    pub fn is_var(self) -> bool {
        self == ClassSideForm::Var
    }

    /// Whether the binding holds a facility the compiler reads `value` and stores `value:` behind
    /// the name (`local`, `dynamic`, `once`; ADR-021 F.1).
    pub fn has_facility(self) -> bool {
        self.facility_class().is_some()
    }

    /// The class of the facility a declaration of this form binds (`ProcessLocal`,
    /// `DynamicBinding`, `WriteOnce`), or `None`.
    pub fn facility_class(self) -> Option<&'static str> {
        match self {
            ClassSideForm::Constant | ClassSideForm::Var => None,
            ClassSideForm::Local => Some("ProcessLocal"),
            ClassSideForm::Dynamic => Some("DynamicBinding"),
            ClassSideForm::Once => Some("WriteOnce"),
        }
    }
}

/// The initialisation rule of a `local`, `dynamic` or `once` declaration, as written after
/// `:=` (ADR-021 F.1): the text the boot and `classDefine` put into the generated
/// `initializeDeclaredBindings`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredRule {
    /// The rule's source text, exactly as written between `:=` and the end of the rule, trimmed:
    /// `[ Dictionary new ]`, `nil`, `(Transcript)`.
    pub source: String,
    /// Whether the rule is a block literal — a deferred rule (`ProcessLocal fresh:`, `WriteOnce
    /// rule:`) rather than a value (`ProcessLocal default:`, `DynamicBinding default:`).
    pub is_block: bool,
}

/// One entry of `#classVars` or `#classInstVars` (ADR-014 §2; ADR-021 F.1): `[ form ] name [ ':='
/// rule ]`, see the module documentation. `#classVars : [ 'Count', 'var Armed', 'local Cache :=
/// [ Dictionary new ]' ]`. A name cannot contain a space, so the entry is unambiguous; `'var'`
/// alone declares a variable named `var`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassSideDeclaration {
    /// The list the entry belongs to.
    pub list: ClassSideList,
    /// The declared name.
    pub name: String,
    /// The form word before the name, or [`ClassSideForm::Constant`].
    pub form: ClassSideForm,
    /// The rule after `:=`, when the entry has one (`local`, `dynamic` and `once` only).
    pub rule: Option<DeclaredRule>,
    /// The entry in the file, quotes and `#` included: `'var Armed'`, `#Count`, `#'var x'`.
    pub span: Span,
    /// The entry's text between its quotes (after the `#` of an unquoted symbol), in file
    /// offsets.
    pub content: Span,
    /// The name inside the entry, in file offsets.
    pub name_span: Span,
    /// The rule's source inside the entry, in file offsets, when the entry has one.
    pub rule_span: Option<Span>,
}

impl ClassSideDeclaration {
    /// Whether the entry carries the marker `var`: a mutable class-side binding, never sealed.
    pub fn is_var(&self) -> bool {
        self.form.is_var()
    }

    /// The form word and the whitespace after it (`var ` in `'var Armed'`, `local ` in `'local
    /// Cache := [ 1 ]'`), in file offsets, when the entry has one.
    pub fn marker_span(&self) -> Option<Span> {
        (self.form != ClassSideForm::Constant)
            .then(|| Span::new(self.content.start, self.name_span.start))
    }

    /// Whether the entry is an unquoted symbol (`#Count`), which cannot hold a marker.
    pub fn is_plain_symbol(&self) -> bool {
        self.content.start == self.span.start + 1 && self.content.end == self.span.end
    }
}

/// Whether `text` is an identifier of the ManyTalk lexer (a letter or `_`, then letters,
/// ASCII digits and `_`) and not a reserved word.
fn is_variable_name(text: &str) -> bool {
    let mut chars = text.chars();
    let first_ok = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic());
    first_ok
        && chars.all(|c| c == '_' || c.is_ascii_digit() || c.is_alphabetic())
        && !matches!(
            text,
            "self" | "super" | "thisContext" | "nil" | "true" | "false"
        )
}

/// One declaration read from a declaration text ([`parse_class_side_entry`],
/// [`parse_variable_names`]): the name with its form and rule, and where they start in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedDeclaration {
    /// The declared name.
    pub name: String,
    /// The form word before it, or [`ClassSideForm::Constant`].
    pub form: ClassSideForm,
    /// The rule after `:=`, when there is one.
    pub rule: Option<DeclaredRule>,
    /// The byte offset of the name in the text.
    pub name_offset: usize,
    /// The byte offset of the rule's source in the text, when there is one.
    pub rule_offset: Option<usize>,
}

/// A problem in a declaration text: what is wrong and the byte offset it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationError {
    /// The byte offset in the text.
    pub offset: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for DeclarationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// The whitespace-delimited word of `text` around `offset`, for messages.
fn word_at(text: &str, offset: usize) -> &str {
    let offset = offset.min(text.len());
    let start = text[..offset]
        .rfind(char::is_whitespace)
        .map_or(0, |i| i + 1);
    let end = text[offset..]
        .find(char::is_whitespace)
        .map_or(text.len(), |i| offset + i);
    &text[start..end]
}

/// Reads the declarations of `text` by the grammar of the module documentation: `[ form ] name
/// [ ':=' rule ]`, repeated, separated by whitespace (the lexer's tokens, so a rule's brackets,
/// strings and comments nest as in a method body).
fn scan_declarations(text: &str) -> std::result::Result<Vec<ParsedDeclaration>, DeclarationError> {
    use crate::lexer::{Lexer, TokenKind as K};
    let (tokens, _) = Lexer::tokenize(text).map_err(|error| DeclarationError {
        offset: error.span.start,
        message: format!("malformed declaration: {}", error.message),
    })?;
    let fail = |offset: usize, message: String| Err(DeclarationError { offset, message });
    let mut declarations = Vec::new();
    let mut i = 0;
    while tokens[i].kind != K::Eof {
        let first = tokens[i];
        if first.kind != K::Identifier {
            return fail(
                first.span.start,
                format!(
                    "{:?} is not a variable name",
                    word_at(text, first.span.start)
                ),
            );
        }
        let (form, name_token) = match ClassSideForm::from_marker(first.text(text)) {
            Some(form) if tokens[i + 1].kind == K::Identifier => {
                i += 2;
                (form, tokens[i - 1])
            }
            _ => {
                i += 1;
                (ClassSideForm::Constant, first)
            }
        };
        let name = name_token.text(text);
        if !is_variable_name(name) {
            return fail(
                name_token.span.start,
                format!("{name:?} is not a variable name"),
            );
        }
        let mut rule = None;
        let mut rule_offset = None;
        if tokens[i].kind == K::Assign {
            let start = tokens[i + 1];
            let end = match start.kind {
                K::LParen => matching(&tokens, i + 1, &[K::LParen, K::LiteralArrayOpen], K::RParen),
                K::LiteralArrayOpen => {
                    matching(&tokens, i + 1, &[K::LParen, K::LiteralArrayOpen], K::RParen)
                }
                K::LBracket | K::ByteArrayOpen => matching(
                    &tokens,
                    i + 1,
                    &[K::LBracket, K::ByteArrayOpen],
                    K::RBracket,
                ),
                K::Integer | K::Float | K::ScaledDecimal | K::String | K::Symbol | K::Character => {
                    Some(i + 1)
                }
                K::Identifier if matches!(start.text(text), "nil" | "true" | "false") => {
                    Some(i + 1)
                }
                K::Binary
                    if start.text(text) == "-"
                        && matches!(
                            tokens[i + 2].kind,
                            K::Integer | K::Float | K::ScaledDecimal
                        )
                        && tokens[i + 2].span.start == start.span.end =>
                {
                    Some(i + 2)
                }
                K::Eof => {
                    return fail(
                        start.span.start,
                        format!("a rule is expected after `{name} :=`"),
                    );
                }
                _ => {
                    return fail(
                        start.span.start,
                        format!(
                            "the rule of {name} must be a block, a literal or a parenthesised expression, found {:?} (write `({})` around a message or a variable)",
                            word_at(text, start.span.start),
                            text[start.span.start..].trim_end()
                        ),
                    );
                }
            };
            let Some(end) = end else {
                return fail(
                    start.span.start,
                    format!(
                        "the rule of {name} is not closed: {:?}",
                        text[start.span.start..].trim_end()
                    ),
                );
            };
            let span = Span::new(start.span.start, tokens[end].span.end);
            let source = span.slice(text);
            match crate::parse_doit(source) {
                Ok(doit) if doit.statements.len() == 1 => {
                    if let crate::ast::Statement::Return { span: at, .. } = doit.statements[0] {
                        return fail(
                            span.start + at.start,
                            format!("the rule of {name} cannot be a return"),
                        );
                    }
                }
                Ok(_) => {
                    return fail(
                        span.start,
                        format!("the rule of {name} must be one expression: {source:?}"),
                    );
                }
                Err(error) => {
                    return fail(
                        span.start + error.span.start,
                        format!("malformed rule of {name}: {}", error.message),
                    );
                }
            }
            rule = Some(DeclaredRule {
                source: source.to_string(),
                is_block: start.kind == K::LBracket,
            });
            rule_offset = Some(span.start);
            i = end + 1;
        }
        // The forms read their rules differently (the module documentation): refuse what has
        // no reading.
        match (form, &rule) {
            (ClassSideForm::Constant, Some(_)) => {
                return fail(
                    rule_offset.unwrap_or(name_token.span.start),
                    format!(
                        // ADR-021 F.1.
                        "a rule needs a form: declare `local {name} := ...`, `dynamic {name} := ...` or `once {name} := ...`"
                    ),
                );
            }
            (ClassSideForm::Var, Some(_)) => {
                return fail(
                    rule_offset.unwrap_or(name_token.span.start),
                    format!(
                        // ADR-014.
                        "a `var` variable takes no rule: give {name} its value in the class-side initialize"
                    ),
                );
            }
            (ClassSideForm::Dynamic, Some(rule)) if rule.is_block => {
                return fail(
                    rule_offset.unwrap_or(name_token.span.start),
                    format!(
                        // ADR-021 F.1.
                        "the rule of the dynamic binding {name} is its default value, not a block: write a literal or a parenthesised expression"
                    ),
                );
            }
            (ClassSideForm::Once, Some(rule)) if !rule.is_block => {
                return fail(
                    rule_offset.unwrap_or(name_token.span.start),
                    format!(
                        // ADR-021 F.1.
                        "the rule of the once binding {name} must be a block, evaluated in the reading process"
                    ),
                );
            }
            _ => {}
        }
        declarations.push(ParsedDeclaration {
            name: name.to_string(),
            form,
            rule,
            name_offset: name_token.span.start,
            rule_offset,
        });
    }
    Ok(declarations)
}

/// The index of the token closing the bracket opened at `open`, counting the `opens` kinds
/// against `close`; `None` when the text ends first.
fn matching(
    tokens: &[crate::lexer::Token],
    open: usize,
    opens: &[crate::lexer::TokenKind],
    close: crate::lexer::TokenKind,
) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.kind == crate::lexer::TokenKind::Eof {
            return None;
        }
        if opens.contains(&token.kind) {
            depth += 1;
        } else if token.kind == close {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// Reads one class-side declaration entry (ADR-014 §2; ADR-021 F.1): `[ form ] name [ ':='
/// rule ]`, with any whitespace around and between the words — the grammar of the module
/// documentation, exactly one declaration. Answers the name with its form, its rule and the byte
/// offsets of the name and the rule in `text`; an error names what is wrong (two names, a word
/// that is not a variable name, an empty entry, a rule without a form, a malformed rule).
pub fn parse_class_side_entry(
    text: &str,
) -> std::result::Result<ParsedDeclaration, DeclarationError> {
    let mut declarations = scan_declarations(text)?;
    match declarations.len() {
        0 => Err(DeclarationError {
            offset: 0,
            message: "the entry is empty".to_string(),
        }),
        1 => Ok(declarations.remove(0)),
        _ => Err(DeclarationError {
            offset: declarations[1].name_offset,
            message: format!(
                "the entry declares more than one variable ({} and {}): one entry per variable",
                declarations[0].name, declarations[1].name
            ),
        }),
    }
}

/// A declaration of the classic class-definition string ([`parse_variable_names`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredVariable {
    /// The declared name.
    pub name: String,
    /// Its form, [`ClassSideForm::Constant`] without a marker.
    pub form: ClassSideForm,
    /// Its rule, when it has one.
    pub rule: Option<DeclaredRule>,
}

impl DeclaredVariable {
    /// Whether the declaration carries the marker `var`.
    pub fn is_var(&self) -> bool {
        self.form.is_var()
    }
}

/// Reads the variable-name string of the classic class-definition message
/// (`instanceVariableNames:`, `classVariableNames: 'Count local Cache := [ Dictionary new ] var
/// Armed'`, ADR-014 §2, ADR-021 F.1): declarations separated by whitespace, each `[ form ] name
/// [ ':=' rule ]` by the grammar of the module documentation — a form word followed by a name
/// marks that name, a form word at the end of the string is a name. Answers the declarations in
/// order, or the first problem as text (`"2b" is not a variable name`).
///
/// The corpus has no class-definition message: classes are Tonel headers, read by
/// [`parse_class`]. This reader is the contract for the protocol that arrives with in-image
/// class definition (ADR-021 C.3) and for definitions imported from chunk files.
pub fn parse_variable_names(text: &str) -> std::result::Result<Vec<DeclaredVariable>, String> {
    scan_declarations(text)
        .map(|declarations| {
            declarations
                .into_iter()
                .map(|d| DeclaredVariable {
                    name: d.name,
                    form: d.form,
                    rule: d.rule,
                })
                .collect()
        })
        .map_err(|error| error.message)
}

/// The header of `package.st`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageHeader {
    /// `#name`
    pub name: String,
    /// `#requires`: the packages that must be loaded first.
    pub requires: Vec<String>,
    /// `#globals`: the globals the package defines besides its classes.
    pub globals: Vec<GlobalDecl>,
    /// `#temporaries`: the policy for plain temporaries (ADR-012 §6).
    pub temporaries: TemporariesPolicy,
    /// `#classVariables`: the policy for class-side variables (ADR-014 §6).
    pub class_variables: ClassVariablesPolicy,
    /// The leading comment or `#comment`.
    pub comment: Option<String>,
    /// Keys this reader does not interpret, in source order.
    pub extra: Vec<(String, StonValue)>,
}

/// A global a package defines besides its classes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalDecl {
    /// The global name.
    pub name: String,
    /// The class whose instance the boot binds to the name (`{ #Processor :
    /// #ProcessorScheduler }`); `None` when the array form or `nil` was used, in which case
    /// the global starts as `nil` and is assigned by initialisation code.
    pub class_name: Option<String>,
}

/// Whether a class describes identity objects, values or an abstract value superclass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassKind {
    /// Ordinary identity objects with instance variables (the default).
    Identity,
    /// A declarative value class (§1.7.1) with fields and an equality key.
    Value,
    /// An abstract superclass of value classes; it may declare fields but has no instances.
    Abstract,
}

/// The instance shape of an identity class (`#type`), as Pharo's Tonel writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum InstanceShape {
    /// Named instance variables only.
    #[default]
    Normal,
    /// Named instance variables followed by indexed object slots.
    Variable,
    /// Indexed bytes.
    Bytes,
    /// Indexed 32-bit words.
    Words,
    /// Indexed weak object slots.
    Weak,
    /// Immediate (tagged) instances.
    Immediate,
    /// Ephemeron.
    Ephemeron,
    /// Compiled-method shape (literals then bytecodes).
    CompiledMethod,
}

/// The classes that take no subclass in M8, recognised by their sealed global names (ADR-023
/// A.6; slice WS-W1.1): `#type` is per class, so a subclass declared while `WeakArray` is
/// `#variable` and `Ephemeron` of the normal shape would keep a strong shape when theirs turn
/// `#weak` (slice WS-W2.1) and `#ephemeron` (WS-W2.2), or carry named slots that a weak object
/// makes weak. Every reader refuses such a class with [`unsubclassable_message`]'s text: this one,
/// the boot planner (`mt_boot::plan`), the in-image `ClassDefinitionReader`
/// (`corpus/Kernel-Compiler`) and the run-time definition (`classDefine`'s `parse_definition` in
/// `mt-interp`, which keeps its own copy of the names). The shells over them,
/// `WeakIdentitySet` and `WeakIdentityKeyDictionary`, may be subclassed.
///
/// Since slice WS-K93 (the administrator's decision D190 (4), about 09:59: "Yes, we should not
/// allow subclasses of UndefinedObject, True and False and we should state why. One can still
/// clone that to another tree.") `UndefinedObject`, `True` and `False` take none either, for
/// ever: nil, true and false are the one instance of their class each, and a subclass's instance
/// would inherit their protocol (`isNil`, `ifTrue:`) while the inlined sites and the identity
/// test take it for another object. `Boolean` stays open.
pub const UNSUBCLASSABLE_CLASSES: [&str; 5] =
    ["WeakArray", "Ephemeron", "UndefinedObject", "True", "False"];

/// ADR-023 A.6's refusal of a class whose superclass is named `superclass`, or `None` when the
/// superclass takes subclasses ([`UNSUBCLASSABLE_CLASSES`]).
pub fn unsubclassable_message(superclass: &str) -> Option<String> {
    if matches!(superclass, "UndefinedObject" | "True" | "False") {
        return Some(format!(
            "{superclass} takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own"
        ));
    }
    let (why, shell, held) = match superclass {
        "WeakArray" => (
            "the elements of a subclass would not be weak",
            "WeakIdentitySet",
            "a WeakArray",
        ),
        "Ephemeron" => (
            "a subclass would hold its key strongly",
            "WeakIdentityKeyDictionary",
            "Ephemerons",
        ),
        _ => return None,
    };
    Some(format!(
        "{superclass} takes no subclass: {why}; keep {held} in an instance variable, as {shell} does"
    ))
}

/// ADR-023 A.6's refusal of named instance variables under `#type : #weak`, the class's own or
/// inherited (slice WS-W2.1): every slot of a weak object is weak — the collector's weak pass
/// visits the whole body —, so a named one would be weak without saying so; the shells
/// (`WeakIdentitySet`) keep their strong state in ordinary instance variables beside a
/// `WeakArray`. The reader refuses a `#weak` header that declares `#instVars`, the boot planner a
/// planned class whose layout has any, and `ClassDefinitionReader` and the run-time definition
/// (`classDefine`) give the same text.
pub const WEAK_INSTANCE_VARIABLES_REFUSED: &str = "#type #weak takes no named instance variable, its own or inherited: every slot of a weak object is weak; keep strong state in a class that holds a WeakArray in an instance variable, as WeakIdentitySet does";

/// A declarative exception escape schema (§19.11.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EscapeSchema {
    /// `#tag`: the schema tag identity.
    pub tag: String,
    /// `#delivery` (for instance `#typed`).
    pub delivery: Option<String>,
    /// `#fields`: payload field → encoding (`#completedValue`, `#immutableText`, ...).
    pub fields: Vec<(String, String)>,
    /// `#omitting`: omitted field → reconstruction default.
    pub omitting: Vec<(String, StonValue)>,
    /// `#causalLimit`.
    pub causal_limit: Option<u32>,
    /// `#resumption`: the representation kind of the resumption value (§19.11.2, §19.12.2), which
    /// lets the standard restart `#resume` be offered beyond the process.
    pub resumption: Option<String>,
    /// `#summary`: payload field → what the failure summary of an offer carries instead of a value
    /// that it may not (§19.12.3).
    pub summary: Vec<(String, String)>,
    /// Keys this reader does not interpret.
    pub extra: Vec<(String, StonValue)>,
}

/// A declarative export projection (ADR-016 §3; ADR-004 amendment): `#exportProjection : {
/// #fields : { #source : #immutableText, #errors : #projection }, #limits : { #depth : 32 } }`.
/// The reader checks the shape; the image builder validates it completely when it establishes
/// the class (the fields resolve, the kinds and limit names are known, the limits are valid,
/// no other key is present).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportProjectionDecl {
    /// `#fields`: described field → representation kind, in header order.
    pub fields: Vec<(String, String)>,
    /// `#limits`: limit name (`#depth`, `#nodes`, `#bytes`, `#sequenceLength`) → value, in
    /// header order.
    pub limits: Vec<(String, i64)>,
    /// Keys this reader does not interpret (the image builder rejects them).
    pub extra: Vec<(String, StonValue)>,
}

/// One method definition.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodDef {
    /// Whether the method is defined on the class side (`Foo class >> bar`).
    pub class_side: bool,
    /// `#category` from the metadata dictionary preceding the method.
    pub category: Option<String>,
    /// The selector, as parsed from the pattern.
    pub selector: String,
    /// `pattern body` as it appears in the file, with the opening bracket replaced by a
    /// space; valid input for [`parse_method`].
    pub source: String,
    /// The parsed method, which copies of the definition share.
    pub node: Arc<MethodNode>,
    /// Byte offset of `source` in the file: `source[i]` is file byte `source_offset + i`.
    pub source_offset: usize,
    /// One-based line of the pattern in the file.
    pub line: usize,
    /// The whole definition in the file, from the class reference to the closing bracket.
    pub span: Span,
}

/// A class definition read from a `.class.st` file.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDef {
    /// `#name`
    pub name: String,
    /// `#superclass`, `None` for the root of the hierarchy.
    pub superclass: Option<String>,
    /// `#kind`
    pub kind: ClassKind,
    /// `#type`
    pub shape: InstanceShape,
    /// `#instVars` (identity classes).
    pub inst_vars: Vec<String>,
    /// `#classVars`: the class-variable names, without `var` markers.
    pub class_vars: Vec<String>,
    /// `#classInstVars`: the class-side instance-variable names, without `var` markers.
    pub class_inst_vars: Vec<String>,
    /// Every entry of `#classVars`, then of `#classInstVars`, with its `var` marker and its
    /// position in the file (ADR-014 §2): what the planner seals and the converter edits.
    pub class_side: Vec<ClassSideDeclaration>,
    /// `#fields` (value classes).
    pub fields: Vec<String>,
    /// `#equalityKey`; `None` when the header leaves it out. The key is then every representation
    /// field in declaration order, the inherited ones first (§1.7.1), which a header does not show:
    /// the boot planner fills it in ([`ClassDef::position`] is where it reports an entry that names
    /// no field).
    pub equality_key: Option<Vec<String>>,
    /// `#constraints`: field → constraint symbol.
    pub constraints: Vec<(String, String)>,
    /// `#domain`: the privileged equality domain of a value class (§1.8), or `None` for a
    /// declared value class with an ordinary nominal domain.
    pub domain: Option<String>,
    /// `#escapeSchema`
    pub escape_schema: Option<EscapeSchema>,
    /// `#exportProjection` (ADR-016 §3)
    pub export_projection: Option<ExportProjectionDecl>,
    /// `#exportDescriber` (ADR-016 §4): the selector of the describer method the class would
    /// name, kept as data and never run — an export uses the projection (ADR-021 A.2's
    /// staged-conformance statement lists describers among what the release leaves out).
    pub export_describer: Option<String>,
    /// The leading comment or `#comment`.
    pub comment: Option<String>,
    /// `#category`
    pub category: Option<String>,
    /// Keys this reader does not interpret, in source order.
    pub extra: Vec<(String, StonValue)>,
    /// The methods, in file order.
    pub methods: Vec<MethodDef>,
    /// The whole text of the file the class was read from (hashed for `manytalk verify`).
    pub source: String,
    /// The file the class was read from.
    pub path: PathBuf,
    /// The one-based line and column of the header dictionary, where the reader reports what is
    /// wrong with a header: for a check that needs the superclasses, which the planner makes.
    pub position: (usize, usize),
}

impl ClassDef {
    /// Whether the class is a value or abstract value class.
    pub fn is_value_class(&self) -> bool {
        matches!(self.kind, ClassKind::Value | ClassKind::Abstract)
    }

    /// Whether the class declares the class-side variable `name` with the marker `var`
    /// (ADR-014 §2).
    pub fn declares_var(&self, name: &str) -> bool {
        self.form_of(name) == Some(ClassSideForm::Var)
    }

    /// The form the class declares the class-side variable `name` with (ADR-014 §2; ADR-021
    /// F.1), `None` when it declares no such variable.
    pub fn form_of(&self, name: &str) -> Option<ClassSideForm> {
        self.class_side
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.form)
    }

    /// The names that make up an instance's own slots: instance variables for identity
    /// classes, fields for value classes.
    pub fn slot_names(&self) -> &[String] {
        if self.is_value_class() {
            &self.fields
        } else {
            &self.inst_vars
        }
    }
}

/// The package that a method's category names: `*Package` or `*Package-protocol`, Tonel's convention
/// for a method on a class of another package. It is the longest name that `is_package` knows, so that
/// with Shop and Shop-Core `*Shop-Core-accessing` names Shop-Core, wherever it stands. `None` for a
/// category without a star and for one that names no package; capitals count. The image decides by the
/// same rule (`Package class >> nameInCategory:known:`).
pub fn extension_package(category: &str, is_package: impl Fn(&str) -> bool) -> Option<&str> {
    let named = category.strip_prefix('*')?;
    let ends = named.match_indices('-').map(|(at, _)| at);
    let mut ends: Vec<usize> = ends.chain([named.len()]).collect();
    ends.reverse();
    ends.into_iter()
        .map(|end| &named[..end])
        .find(|name| is_package(name))
}

/// Extension methods for a class defined in another package (`.extension.st`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionDef {
    /// `#name`: the extended class.
    pub class_name: String,
    /// The methods, in file order.
    pub methods: Vec<MethodDef>,
    /// The whole text of the file the extension was read from.
    pub source: String,
    /// The file the extension was read from.
    pub path: PathBuf,
}

/// One package directory.
#[derive(Clone, Debug, PartialEq)]
pub struct TonelPackage {
    /// `#name`
    pub name: String,
    /// `#requires`
    pub requires: Vec<String>,
    /// `#globals`
    pub globals: Vec<GlobalDecl>,
    /// `#temporaries`: how the package's methods compile plain temporaries (ADR-012 §6).
    pub temporaries: TemporariesPolicy,
    /// `#classVariables`: whether the package's class-side variables are sealed after their
    /// class's initialisation (ADR-014 §6).
    pub class_variables: ClassVariablesPolicy,
    /// The package comment.
    pub comment: Option<String>,
    /// The classes, in file-name order.
    pub classes: Vec<ClassDef>,
    /// The extensions, in file-name order.
    pub extensions: Vec<ExtensionDef>,
    /// The text of `package.st`.
    pub manifest_source: String,
    /// The package directory.
    pub dir: PathBuf,
}

impl TonelPackage {
    /// The number of methods in the package, classes and extensions together.
    pub fn method_count(&self) -> usize {
        self.classes.iter().map(|c| c.methods.len()).sum::<usize>()
            + self
                .extensions
                .iter()
                .map(|e| e.methods.len())
                .sum::<usize>()
    }
}

/// The content of one Tonel file.
#[derive(Clone, Debug, PartialEq)]
pub enum TonelFile {
    /// `package.st`
    Package(PackageHeader),
    /// `*.class.st`
    Class(Box<ClassDef>),
    /// `*.extension.st`
    Extension(ExtensionDef),
}

// ----- scanner ----------------------------------------------------------------------------

struct Scanner<'a> {
    path: &'a Path,
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    /// The arrays and dictionaries around `pos` that are open.
    open: u32,
}

type Result<T> = std::result::Result<T, TonelError>;

impl<'a> Scanner<'a> {
    fn new(path: &'a Path, text: &'a str) -> Self {
        Self {
            path,
            text,
            bytes: text.as_bytes(),
            pos: 0,
            open: 0,
        }
    }

    fn error_at<T>(&self, pos: usize, message: impl Into<String>) -> Result<T> {
        Err(error_at(self.path, self.text, pos, message))
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.bytes.get(at).copied()
    }

    fn at_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn skip_whitespace(&mut self) {
        while self.byte(self.pos).is_some_and(|b| b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    /// Skips whitespace and ordinary `"..."` comments (no escapes, as in method bodies).
    fn skip_whitespace_and_comments(&mut self) -> Result<()> {
        loop {
            self.skip_whitespace();
            if self.byte(self.pos) != Some(b'"') {
                return Ok(());
            }
            let start = self.pos;
            match self.text[start + 1..].find('"') {
                Some(offset) => self.pos = start + 1 + offset + 1,
                None => return self.error_at(start, "unterminated comment"),
            }
        }
    }

    /// Reads a Tonel comment string: `"..."` with `""` standing for one `"`.
    fn comment_string(&mut self) -> Result<String> {
        let start = self.pos;
        debug_assert_eq!(self.byte(start), Some(b'"'));
        self.pos += 1;
        let mut out = String::new();
        let mut segment = self.pos;
        loop {
            match self.byte(self.pos) {
                None => return self.error_at(start, "unterminated comment"),
                Some(b'"') => {
                    out.push_str(&self.text[segment..self.pos]);
                    if self.byte(self.pos + 1) == Some(b'"') {
                        out.push('"');
                        self.pos += 2;
                        segment = self.pos;
                    } else {
                        self.pos += 1;
                        return Ok(out);
                    }
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    /// Reads a `'...'` string with `''` standing for one `'`.
    fn quoted_string(&mut self) -> Result<String> {
        let start = self.pos;
        debug_assert_eq!(self.byte(start), Some(b'\''));
        self.pos += 1;
        let mut out = String::new();
        let mut segment = self.pos;
        loop {
            match self.byte(self.pos) {
                None => return self.error_at(start, "unterminated string"),
                Some(b'\'') => {
                    out.push_str(&self.text[segment..self.pos]);
                    if self.byte(self.pos + 1) == Some(b'\'') {
                        out.push('\'');
                        self.pos += 2;
                        segment = self.pos;
                    } else {
                        self.pos += 1;
                        return Ok(out);
                    }
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    fn is_name_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    /// Reads an identifier (letters, digits, `_`), or fails with `what` in the message.
    fn identifier(&mut self, what: &str) -> Result<&'a str> {
        let start = self.pos;
        if !self
            .byte(start)
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        {
            return self.error_at(start, format!("{what} expected, found {}", self.found()));
        }
        while self.byte(self.pos).is_some_and(Self::is_name_byte) {
            self.pos += 1;
        }
        Ok(&self.text[start..self.pos])
    }

    /// A short description of what is at the current position, for messages.
    fn found(&self) -> String {
        match self.byte(self.pos) {
            None => "end of file".to_string(),
            Some(_) => {
                let rest = &self.text[self.pos..];
                let end = rest
                    .char_indices()
                    .take_while(|(i, c)| *i < 20 && !c.is_whitespace())
                    .last()
                    .map_or(0, |(i, c)| i + c.len_utf8());
                format!(
                    "{:?}",
                    &rest[..end.max(rest.chars().next().map_or(0, char::len_utf8))]
                )
            }
        }
    }

    fn expect(&mut self, byte: u8, what: &str) -> Result<()> {
        if self.byte(self.pos) == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            self.error_at(self.pos, format!("{what} expected, found {}", self.found()))
        }
    }

    // ----- STON -----

    fn ston_value(&mut self) -> Result<StonValue> {
        self.skip_whitespace();
        let start = self.pos;
        match self.byte(start) {
            None => self.error_at(start, "STON value expected, found end of file"),
            Some(b'#') => {
                self.pos += 1;
                if self.byte(self.pos) == Some(b'\'') {
                    return self.quoted_string().map(StonValue::Symbol);
                }
                let name_start = self.pos;
                while self
                    .byte(self.pos)
                    .is_some_and(|b| Self::is_name_byte(b) || b == b':')
                {
                    self.pos += 1;
                }
                if self.pos == name_start {
                    return self.error_at(start, "symbol name expected after '#'");
                }
                Ok(StonValue::Symbol(
                    self.text[name_start..self.pos].to_string(),
                ))
            }
            Some(b'\'') => self.quoted_string().map(StonValue::String),
            Some(b'[' | b'{') if self.open == MOST_HEADER_LEVELS => self.error_at(
                start,
                format!("nested too deep: more than {MOST_HEADER_LEVELS} levels in a header"),
            ),
            Some(b'[') => self.ston_array(None),
            Some(b'{') => self.ston_dictionary(),
            Some(b'-' | b'0'..=b'9') => {
                let mut end = start + 1;
                while self.byte(end).is_some_and(|b| b.is_ascii_digit()) {
                    end += 1;
                }
                let text = &self.text[start..end];
                match text.parse::<i64>() {
                    Ok(value) => {
                        self.pos = end;
                        Ok(StonValue::Integer(value))
                    }
                    Err(_) => self.error_at(start, format!("invalid STON integer {text:?}")),
                }
            }
            Some(b) if b.is_ascii_alphabetic() => {
                let word = self.identifier("STON value")?;
                match word {
                    "nil" => Ok(StonValue::Nil),
                    "true" => Ok(StonValue::True),
                    "false" => Ok(StonValue::False),
                    _ => self.error_at(
                        start,
                        format!("STON value expected, found the word {word:?} (symbols are written #{word})"),
                    ),
                }
            }
            Some(_) => self.error_at(
                start,
                format!("STON value expected, found {}", self.found()),
            ),
        }
    }

    /// An array `[ value, ... ]` at the current position (after whitespace); with `spans`, the
    /// span of every item is recorded in order.
    fn ston_array(&mut self, mut spans: Option<&mut Vec<Span>>) -> Result<StonValue> {
        self.skip_whitespace();
        self.expect(b'[', "'['")?;
        self.open += 1;
        let mut items = Vec::new();
        loop {
            self.skip_whitespace();
            if self.byte(self.pos) == Some(b']') {
                self.pos += 1;
                self.open -= 1;
                return Ok(StonValue::Array(items));
            }
            if !items.is_empty() {
                self.expect(b',', "',' or ']' in STON array")?;
                self.skip_whitespace();
            }
            let start = self.pos;
            items.push(self.ston_value()?);
            if let Some(spans) = spans.as_deref_mut() {
                spans.push(Span::new(start, self.pos));
            }
        }
    }

    fn ston_dictionary(&mut self) -> Result<StonValue> {
        self.ston_dictionary_spanned(None)
    }

    /// A dictionary; with `array_spans`, every value of the dictionary itself that is an array
    /// records the spans of its items under its key (the class-side declarations of a header,
    /// which the converter edits entry by entry, ADR-014 §6).
    fn ston_dictionary_spanned(
        &mut self,
        mut array_spans: Option<&mut Vec<(String, Vec<Span>)>>,
    ) -> Result<StonValue> {
        self.skip_whitespace();
        self.expect(b'{', "'{'")?;
        self.open += 1;
        let mut pairs = Vec::new();
        loop {
            self.skip_whitespace();
            if self.byte(self.pos) == Some(b'}') {
                self.pos += 1;
                self.open -= 1;
                return Ok(StonValue::Dictionary(pairs));
            }
            if !pairs.is_empty() {
                self.expect(b',', "',' or '}' in STON dictionary")?;
                self.skip_whitespace();
            }
            let key_pos = self.pos;
            let key = self.ston_value()?;
            let Some(name) = key.as_name().map(str::to_string) else {
                return self.error_at(key_pos, "dictionary keys must be symbols or strings");
            };
            self.skip_whitespace();
            self.expect(b':', "':' after dictionary key")?;
            self.skip_whitespace();
            let value = match array_spans.as_deref_mut() {
                Some(array_spans) if self.byte(self.pos) == Some(b'[') => {
                    let mut spans = Vec::new();
                    let value = self.ston_array(Some(&mut spans))?;
                    array_spans.push((name, spans));
                    value
                }
                _ => self.ston_value()?,
            };
            pairs.push((key, value));
        }
    }

    /// With `self.pos` at the `{` of a dictionary, goes to the value of its key `key`, and answers whether it
    /// has one: for the place of a value, which the dictionary does not keep.
    fn goes_to_value(&mut self, key: &str) -> bool {
        self.pos += 1;
        loop {
            self.skip_whitespace();
            let Ok(found) = self.ston_value() else {
                return false;
            };
            self.skip_whitespace();
            if self.byte(self.pos) != Some(b':') {
                return false;
            }
            self.pos += 1;
            self.skip_whitespace();
            if found.as_name() == Some(key) {
                return true;
            }
            if self.ston_value().is_err() {
                return false;
            }
            self.skip_whitespace();
            if self.byte(self.pos) != Some(b',') {
                return false;
            }
            self.pos += 1;
        }
    }

    // ----- method bodies -----

    /// With `self.pos` at the `[` opening a method body, returns the position of the
    /// matching `]`.
    fn method_body_end(&self) -> Result<usize> {
        let open = self.pos;
        debug_assert_eq!(self.byte(open), Some(b'['));
        let mut pos = open + 1;
        let mut depth = 1usize;
        while let Some(byte) = self.byte(pos) {
            match byte {
                b'[' => {
                    depth += 1;
                    pos += 1;
                }
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(pos);
                    }
                    pos += 1;
                }
                b'\'' => pos = self.skip_string(pos)?,
                b'"' => pos = self.skip_comment(pos)?,
                b'$' => pos = self.skip_character(pos),
                b'#' => match self.byte(pos + 1) {
                    Some(b'\'') => pos = self.skip_string(pos + 1)?,
                    Some(b'(') => pos = self.skip_literal_array(pos + 1)?,
                    _ => pos += 1,
                },
                _ => pos += 1,
            }
        }
        self.error_at(open, "unterminated method body: no matching ']'")
    }

    fn skip_string(&self, at: usize) -> Result<usize> {
        let mut pos = at + 1;
        loop {
            match self.byte(pos) {
                None => return self.error_at(at, "unterminated string in method body"),
                Some(b'\'') if self.byte(pos + 1) == Some(b'\'') => pos += 2,
                Some(b'\'') => return Ok(pos + 1),
                Some(_) => pos += 1,
            }
        }
    }

    fn skip_comment(&self, at: usize) -> Result<usize> {
        match self.text[at + 1..].find('"') {
            Some(offset) => Ok(at + 1 + offset + 1),
            None => self.error_at(at, "unterminated comment in method body"),
        }
    }

    fn skip_character(&self, at: usize) -> usize {
        match self.text[at + 1..].chars().next() {
            Some(c) => at + 1 + c.len_utf8(),
            None => at + 1,
        }
    }

    /// With `at` at the `(` of a literal array, returns the position after the matching
    /// `)`. Brackets inside a literal array are symbols (Pharo's FFI quirk), so they are
    /// not counted; `#[ ... ]` byte arrays are skipped whole.
    fn skip_literal_array(&self, at: usize) -> Result<usize> {
        let mut pos = at + 1;
        let mut depth = 1usize;
        while let Some(byte) = self.byte(pos) {
            match byte {
                b'(' => {
                    depth += 1;
                    pos += 1;
                }
                b')' => {
                    depth -= 1;
                    pos += 1;
                    if depth == 0 {
                        return Ok(pos);
                    }
                }
                b'\'' => pos = self.skip_string(pos)?,
                b'"' => pos = self.skip_comment(pos)?,
                b'$' => pos = self.skip_character(pos),
                b'#' => match self.byte(pos + 1) {
                    Some(b'\'') => pos = self.skip_string(pos + 1)?,
                    Some(b'[') => match self.text[pos + 2..].find(']') {
                        Some(offset) => pos = pos + 2 + offset + 1,
                        None => {
                            return self.error_at(pos, "unterminated byte array in method body");
                        }
                    },
                    _ => pos += 1,
                },
                _ => pos += 1,
            }
        }
        self.error_at(at, "unterminated literal array in method body")
    }
}

fn error_at(path: &Path, text: &str, pos: usize, message: impl Into<String>) -> TonelError {
    let (line, column) = Span::new(pos, pos).line_column(text);
    TonelError {
        path: path.to_path_buf(),
        line,
        column,
        message: message.into(),
    }
}

// ----- file parsing -----------------------------------------------------------------------

/// Parses the text of any Tonel file; `path` is used for error messages and recorded in
/// the result. The file kind is determined by the header keyword, not by the file name.
pub fn parse_file(path: &Path, text: &str) -> Result<TonelFile> {
    let mut scanner = Scanner::new(path, text);
    scanner.skip_whitespace();
    let comment = if scanner.byte(scanner.pos) == Some(b'"') {
        Some(scanner.comment_string()?)
    } else {
        None
    };
    scanner.skip_whitespace();
    let keyword_pos = scanner.pos;
    let keyword = scanner.identifier("'Package', 'Class' or 'Extension'")?;
    scanner.skip_whitespace();
    let header_pos = scanner.pos;
    let mut array_spans = Vec::new();
    let header = scanner.ston_dictionary_spanned(Some(&mut array_spans))?;
    let mut header = Header::new(path, text, header_pos, header)?;
    header.array_spans = array_spans;
    match keyword {
        "Package" => {
            let package = package_header(header, comment)?;
            scanner.skip_whitespace_and_comments()?;
            if !scanner.at_eof() {
                return scanner.error_at(
                    scanner.pos,
                    "unexpected text after the package header (package.st holds only the header)",
                );
            }
            Ok(TonelFile::Package(package))
        }
        "Class" => {
            let mut class = class_header(header, comment, path, text)?;
            class.methods = parse_methods(&mut scanner, &class.name)?;
            Ok(TonelFile::Class(Box::new(class)))
        }
        "Extension" => {
            let class_name = header.required_name("name")?;
            header.reject_unknown(&["name"])?;
            let methods = parse_methods(&mut scanner, &class_name)?;
            Ok(TonelFile::Extension(ExtensionDef {
                class_name,
                methods,
                source: text.to_string(),
                path: path.to_path_buf(),
            }))
        }
        other => scanner.error_at(
            keyword_pos,
            format!("'Package', 'Class' or 'Extension' expected, found {other:?}"),
        ),
    }
}

/// Parses a `package.st` text.
pub fn parse_package(path: &Path, text: &str) -> Result<PackageHeader> {
    match parse_file(path, text)? {
        TonelFile::Package(header) => Ok(header),
        _ => Err(TonelError::file(path, "a Package header was expected")),
    }
}

/// Parses a `.class.st` text.
pub fn parse_class(path: &Path, text: &str) -> Result<ClassDef> {
    match parse_file(path, text)? {
        TonelFile::Class(class) => Ok(*class),
        _ => Err(TonelError::file(path, "a Class header was expected")),
    }
}

/// Parses an `.extension.st` text.
pub fn parse_extension(path: &Path, text: &str) -> Result<ExtensionDef> {
    match parse_file(path, text)? {
        TonelFile::Extension(extension) => Ok(extension),
        _ => Err(TonelError::file(path, "an Extension header was expected")),
    }
}

/// A header dictionary with typed accessors; errors point at the dictionary.
struct Header<'a> {
    path: &'a Path,
    text: &'a str,
    pos: usize,
    pairs: Vec<(String, StonValue)>,
    /// The item spans of the array values, by key (only for the file's own header).
    array_spans: Vec<(String, Vec<Span>)>,
}

impl<'a> Header<'a> {
    fn new(path: &'a Path, text: &'a str, pos: usize, value: StonValue) -> Result<Self> {
        let StonValue::Dictionary(pairs) = value else {
            return Err(error_at(path, text, pos, "header dictionary expected"));
        };
        let mut seen = BTreeSet::new();
        let mut named = Vec::with_capacity(pairs.len());
        for (key, value) in pairs {
            let name = key.as_name().unwrap_or_default().to_string();
            if !seen.insert(name.clone()) {
                return Err(error_at(
                    path,
                    text,
                    pos,
                    format!("header key #{name} is given twice"),
                ));
            }
            named.push((name, value));
        }
        Ok(Self {
            path,
            text,
            pos,
            pairs: named,
            array_spans: Vec::new(),
        })
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T> {
        Err(error_at(self.path, self.text, self.pos, message))
    }

    fn get(&self, key: &str) -> Option<&StonValue> {
        self.pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn required_name(&self, key: &str) -> Result<String> {
        match self.get(key) {
            Some(value) => match value.as_name() {
                Some(name) if !name.is_empty() => Ok(name.to_string()),
                _ => self.error(format!(
                    "#{key} must be a symbol or string, found {}",
                    value.describe()
                )),
            },
            None => self.error(format!("missing header key #{key}")),
        }
    }

    fn optional_name(&self, key: &str) -> Result<Option<String>> {
        match self.get(key) {
            None | Some(StonValue::Nil) => Ok(None),
            Some(value) => match value.as_name() {
                Some(name) => Ok(Some(name.to_string())),
                None => self.error(format!(
                    "#{key} must be a symbol or string, found {}",
                    value.describe()
                )),
            },
        }
    }

    fn optional_integer(&self, key: &str) -> Result<Option<i64>> {
        match self.get(key) {
            None | Some(StonValue::Nil) => Ok(None),
            Some(StonValue::Integer(value)) => Ok(Some(*value)),
            Some(value) => self.error(format!(
                "#{key} must be an integer, found {}",
                value.describe()
            )),
        }
    }

    /// An array of symbols or strings, empty when absent.
    fn name_list(&self, key: &str) -> Result<Vec<String>> {
        match self.get(key) {
            None | Some(StonValue::Nil) => Ok(Vec::new()),
            Some(StonValue::Array(items)) => items
                .iter()
                .map(|item| match item.as_name() {
                    Some(name) if !name.is_empty() => Ok(name.to_string()),
                    _ => self.error(format!(
                        "#{key} must contain symbols or strings, found {}",
                        item.describe()
                    )),
                })
                .collect(),
            Some(value) => self.error(format!(
                "#{key} must be an array of names, found {}",
                value.describe()
            )),
        }
    }

    /// The class-side declarations of one list (ADR-014 §2; ADR-021 F.1): every entry is
    /// `[ form ] name [ ':=' rule ]` ([`parse_class_side_entry`]); empty when the key is absent.
    fn declarations(&self, list: ClassSideList) -> Result<Vec<ClassSideDeclaration>> {
        let key = list.key();
        let items = match self.get(key) {
            None | Some(StonValue::Nil) => return Ok(Vec::new()),
            Some(StonValue::Array(items)) => items,
            Some(value) => {
                return self.error(format!(
                    "#{key} must be an array of names, found {}",
                    value.describe()
                ));
            }
        };
        let spans = self
            .array_spans
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, spans)| spans.as_slice())
            .unwrap_or_default();
        let bytes = self.text.as_bytes();
        let mut declarations = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let span = spans.get(i).copied().unwrap_or_default();
            let Some(text) = item.as_name() else {
                return self.error(format!(
                    "#{key} must contain symbols or strings, found {}",
                    item.describe()
                ));
            };
            // The entry's text in the file: between the quotes of a string or a quoted
            // symbol, after the `#` of a plain symbol.
            let content = match (bytes.get(span.start), bytes.get(span.start + 1)) {
                _ if span.end <= span.start => span,
                (Some(b'#'), Some(b'\'')) => Span::new(span.start + 2, span.end - 1),
                (Some(b'#'), _) => Span::new(span.start + 1, span.end),
                (Some(b'\''), _) => Span::new(span.start + 1, span.end - 1),
                _ => span,
            };
            let parsed = match parse_class_side_entry(text) {
                Ok(parsed) => parsed,
                Err(problem) => {
                    // The position of the problem inside the entry when the entry's text is in
                    // the file (a string or a quoted symbol); the header otherwise.
                    let position = if span.end > span.start && content.end > content.start {
                        (content.start + problem.offset).min(content.end)
                    } else {
                        self.pos
                    };
                    return Err(error_at(
                        self.path,
                        self.text,
                        position,
                        format!(
                            // ADR-014, ADR-021 F.1.
                            "#{key} entry {text:?} must be a variable name, optionally with a form (`var`, `local`, `dynamic`, `once`) before it and `:= rule` after it: {problem}"
                        ),
                    ));
                }
            };
            let name_start = content.start + parsed.name_offset;
            let rule_span = parsed
                .rule
                .as_ref()
                .zip(parsed.rule_offset)
                .map(|(rule, offset)| {
                    Span::new(
                        content.start + offset,
                        content.start + offset + rule.source.len(),
                    )
                });
            declarations.push(ClassSideDeclaration {
                list,
                name_span: Span::new(name_start, name_start + parsed.name.len()),
                name: parsed.name,
                form: parsed.form,
                rule: parsed.rule,
                span,
                content,
                rule_span,
            });
        }
        Ok(declarations)
    }

    /// A dictionary with symbol or string keys, empty when absent.
    fn pair_list(&self, key: &str) -> Result<Vec<(String, StonValue)>> {
        match self.get(key) {
            None | Some(StonValue::Nil) => Ok(Vec::new()),
            Some(StonValue::Dictionary(pairs)) => Ok(pairs
                .iter()
                .map(|(k, v)| (k.as_name().unwrap_or_default().to_string(), v.clone()))
                .collect()),
            Some(value) => self.error(format!(
                "#{key} must be a dictionary, found {}",
                value.describe()
            )),
        }
    }

    /// A dictionary whose values are all names.
    fn name_pairs(&self, key: &str) -> Result<Vec<(String, String)>> {
        self.pair_list(key)?
            .into_iter()
            .map(|(k, v)| match v.as_name() {
                Some(name) => Ok((k, name.to_string())),
                None => self.error(format!(
                    "#{key} values must be symbols, found {} for #{k}",
                    v.describe()
                )),
            })
            .collect()
    }

    fn reject_unknown(&self, known: &[&str]) -> Result<()> {
        for (key, _) in &self.pairs {
            if !known.contains(&key.as_str()) {
                return self.error(format!("unknown header key #{key}"));
            }
        }
        Ok(())
    }

    /// `#run` of a `project.st`: a string with an expression in it, or what is wrong with the value, at its
    /// place. The rest of the header holds all the same.
    fn run_expression(&self) -> Option<Result<RunExpression>> {
        let value = self.get("run").filter(|value| **value != StonValue::Nil)?;
        let mut scanner = Scanner::new(self.path, self.text);
        scanner.pos = self.pos;
        scanner.goes_to_value("run");
        let start = scanner.pos;
        let wrong = |what: String| Some(scanner.error_at(start, what));
        match value {
            StonValue::String(source) if source.trim().is_empty() => wrong(
                "#run is empty: give the expression to evaluate, as in #run : 'Account demo', or leave the line out"
                    .to_string(),
            ),
            StonValue::String(source) => Some(Ok(RunExpression {
                source: source.clone(),
                text: self.text.to_string(),
                start: start + 1,
            })),
            _ => wrong(format!(
                "#run must be a string with the expression to evaluate, as in #run : 'Account demo', found {}",
                value.describe()
            )),
        }
    }

    fn unknown(&self, known: &[&str]) -> Vec<(String, StonValue)> {
        self.pairs
            .iter()
            .filter(|(key, _)| !known.contains(&key.as_str()))
            .cloned()
            .collect()
    }

    fn comment(&self, leading: Option<String>) -> Result<Option<String>> {
        match (leading, self.optional_name("comment")?) {
            (Some(_), Some(_)) => {
                self.error("the comment is given both before the header and as #comment")
            }
            (leading, header) => Ok(leading.or(header)),
        }
    }
}

const PACKAGE_KEYS: [&str; 6] = [
    "name",
    "requires",
    "globals",
    "temporaries",
    "classVariables",
    "comment",
];

fn package_header(header: Header<'_>, comment: Option<String>) -> Result<PackageHeader> {
    let name = header.required_name("name")?;
    let requires = header.name_list("requires")?;
    if requires.contains(&name) {
        return header.error(format!("package {name} requires itself"));
    }
    let temporaries = match header.optional_name("temporaries")? {
        None => TemporariesPolicy::default(),
        Some(symbol) => match TemporariesPolicy::from_symbol(&symbol) {
            Some(policy) => policy,
            None => {
                return header.error(format!(
                    "#temporaries must be #immutable or #classic, found #{symbol}"
                ));
            }
        },
    };
    let class_variables = match header.optional_name("classVariables")? {
        None => ClassVariablesPolicy::default(),
        Some(symbol) => match ClassVariablesPolicy::from_symbol(&symbol) {
            Some(policy) => policy,
            None => {
                return header.error(format!(
                    "#classVariables must be #immutable or #classic, found #{symbol}"
                ));
            }
        },
    };
    Ok(PackageHeader {
        name,
        requires,
        globals: global_decls(&header)?,
        temporaries,
        class_variables,
        comment: header.comment(comment)?,
        extra: header.unknown(&PACKAGE_KEYS),
    })
}

/// `#globals` as an array of names or a dictionary name → class (or nil).
fn global_decls(header: &Header<'_>) -> Result<Vec<GlobalDecl>> {
    match header.get("globals") {
        None | Some(StonValue::Nil) | Some(StonValue::Array(_)) => Ok(header
            .name_list("globals")?
            .into_iter()
            .map(|name| GlobalDecl {
                name,
                class_name: None,
            })
            .collect()),
        Some(StonValue::Dictionary(_)) => header
            .pair_list("globals")?
            .into_iter()
            .map(|(name, class)| match class {
                StonValue::Nil => Ok(GlobalDecl {
                    name,
                    class_name: None,
                }),
                StonValue::Symbol(class) | StonValue::String(class) => Ok(GlobalDecl {
                    name,
                    class_name: Some(class),
                }),
                other => header.error(format!(
                    "#globals values must be class names or nil, found {} for #{name}",
                    other.describe()
                )),
            })
            .collect(),
        Some(other) => header.error(format!(
            "#globals must be an array of names or a dictionary of name : class, found {}",
            other.describe()
        )),
    }
}

const CLASS_KEYS: [&str; 16] = [
    "name",
    "superclass",
    "category",
    "kind",
    "type",
    "instVars",
    "classVars",
    "classInstVars",
    "fields",
    "equalityKey",
    "constraints",
    "domain",
    "escapeSchema",
    "exportProjection",
    "exportDescriber",
    "comment",
];

fn class_header(
    header: Header<'_>,
    comment: Option<String>,
    path: &Path,
    text: &str,
) -> Result<ClassDef> {
    let name = header.required_name("name")?;
    let superclass = match header.get("superclass") {
        None => return header.error("missing header key #superclass (write nil for the root)"),
        Some(_) => header.optional_name("superclass")?,
    };
    // ADR-023 A.6 (slice WS-W1.1): `WeakArray` and `Ephemeron` take no subclass in M8; since
    // slice WS-K93 (D190 (4)) `UndefinedObject`, `True` and `False` take none.
    if let Some(message) = superclass.as_deref().and_then(unsubclassable_message) {
        return header.error(message);
    }
    let kind = match header.optional_name("kind")?.as_deref() {
        None | Some("identity") => ClassKind::Identity,
        Some("value") => ClassKind::Value,
        Some("abstract") => ClassKind::Abstract,
        Some(other) => {
            return header.error(format!(
                "#kind must be #identity, #value or #abstract, found #{other}"
            ));
        }
    };
    let shape = match header.optional_name("type")?.as_deref() {
        None | Some("normal") => InstanceShape::Normal,
        Some("variable") => InstanceShape::Variable,
        Some("bytes" | "variableByte") => InstanceShape::Bytes,
        Some("words" | "variableWord") => InstanceShape::Words,
        Some("weak") => InstanceShape::Weak,
        Some("immediate") => InstanceShape::Immediate,
        Some("ephemeron") => InstanceShape::Ephemeron,
        Some("compiledMethod") => InstanceShape::CompiledMethod,
        Some(other) => return header.error(format!("unknown instance #type #{other}")),
    };
    let inst_vars = header.name_list("instVars")?;
    if let Some(name) = inst_vars
        .iter()
        .find(|n| n.chars().any(char::is_whitespace))
    {
        return header.error(format!(
            // ADR-014, ADR-021 F.1.
            "#instVars entry {name:?} is not a variable name (an instance variable is always mutable and takes no rule; `var` marks temporaries and class-side variables, `local`, `dynamic` and `once` class-side variables only)"
        ));
    }
    let mut class_side = header.declarations(ClassSideList::ClassVars)?;
    class_side.extend(header.declarations(ClassSideList::ClassInstVars)?);
    let names_of = |list: ClassSideList| -> Vec<String> {
        class_side
            .iter()
            .filter(|d| d.list == list)
            .map(|d| d.name.clone())
            .collect()
    };
    let class_vars = names_of(ClassSideList::ClassVars);
    let class_inst_vars = names_of(ClassSideList::ClassInstVars);
    let fields = header.name_list("fields")?;
    let constraints = header.name_pairs("constraints")?;
    let domain = header.optional_name("domain")?;
    let equality_key = match header.get("equalityKey") {
        None => None,
        Some(_) => Some(header.name_list("equalityKey")?),
    };

    match kind {
        ClassKind::Identity => {
            for key in ["fields", "equalityKey", "constraints", "domain"] {
                if header.get(key).is_some() {
                    return header.error(format!(
                        "#{key} is only allowed with #kind : #value or #abstract"
                    ));
                }
            }
            // ADR-023 A.6: `#weak` and `#ephemeron` are read for an identity class since slices
            // WS-W2.1 and WS-W2.2 gave the collector its weak policy and the heap its ephemeron
            // format (refused until then, slice WS-W1.1); a value class meets the older refusal
            // below. A weak class has no named slot (slice WS-W2.1).
            if shape == InstanceShape::Weak && !inst_vars.is_empty() {
                return header.error(WEAK_INSTANCE_VARIABLES_REFUSED);
            }
            check_distinct(&header, "instVars", &inst_vars)?;
        }
        ClassKind::Value | ClassKind::Abstract => {
            if header.get("instVars").is_some() {
                return header.error("a value class declares #fields, not #instVars");
            }
            // Indexed value representations (String, Symbol, ByteArray: ADR-004 literals)
            // are immutable indexed parts after the fields.
            if matches!(
                shape,
                InstanceShape::Weak | InstanceShape::Ephemeron | InstanceShape::CompiledMethod
            ) {
                return header.error(format!(
                    "a value class cannot have the #type {}",
                    header.optional_name("type")?.unwrap_or_default()
                ));
            }
            check_distinct(&header, "fields", &fields)?;
            let key = equality_key.as_deref().unwrap_or_default();
            check_distinct(&header, "equalityKey", key)?;
            // An entry may name an inherited field (§1.7.1), which this header does not show: with
            // a superclass the planner decides. A root inherits nothing.
            if superclass.is_none()
                && let Some(entry) = key.iter().find(|entry| !fields.contains(entry))
            {
                return header.error(format!(
                    "#equalityKey entry #{entry} is not a declared field"
                ));
            }
            for (field, _) in &constraints {
                if !fields.contains(field) {
                    return header.error(format!(
                        "#constraints entry #{field} is not a declared field"
                    ));
                }
            }
        }
    }
    check_distinct(&header, "classVars", &class_vars)?;
    check_distinct(&header, "classInstVars", &class_inst_vars)?;

    let escape_schema = match header.get("escapeSchema") {
        None | Some(StonValue::Nil) => None,
        Some(value) => Some(escape_schema(&header, value)?),
    };
    let export_projection = match header.get("exportProjection") {
        None | Some(StonValue::Nil) => None,
        Some(value) => Some(export_projection(&header, value)?),
    };
    // ADR-016 §4, ADR-021 A.2: a describer's selector is read and kept as data, never run.
    let export_describer = header.optional_name("exportDescriber")?;

    Ok(ClassDef {
        name,
        superclass,
        kind,
        shape,
        inst_vars,
        class_vars,
        class_inst_vars,
        class_side,
        fields,
        equality_key,
        constraints,
        domain,
        escape_schema,
        export_projection,
        export_describer,
        comment: header.comment(comment)?,
        category: header.optional_name("category")?,
        extra: header.unknown(&CLASS_KEYS),
        methods: Vec::new(),
        source: text.to_string(),
        path: path.to_path_buf(),
        position: Span::new(header.pos, header.pos).line_column(text),
    })
}

fn check_distinct(header: &Header<'_>, key: &str, names: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return header.error(format!("#{key} names #{name} twice"));
        }
    }
    Ok(())
}

const SCHEMA_KEYS: [&str; 7] = [
    "tag",
    "delivery",
    "fields",
    "omitting",
    "causalLimit",
    "resumption",
    "summary",
];

fn escape_schema(outer: &Header<'_>, value: &StonValue) -> Result<EscapeSchema> {
    let schema = Header::new(outer.path, outer.text, outer.pos, value.clone())
        .or_else(|_| outer.error("#escapeSchema must be a dictionary"))?;
    let causal_limit = match schema.optional_integer("causalLimit")? {
        None => None,
        Some(limit) => Some(u32::try_from(limit).or_else(|_| {
            schema.error(format!(
                "#causalLimit must be a non-negative integer, found {limit}"
            ))
        })?),
    };
    Ok(EscapeSchema {
        tag: schema.required_name("tag")?,
        delivery: schema.optional_name("delivery")?,
        fields: schema.name_pairs("fields")?,
        omitting: schema.pair_list("omitting")?,
        causal_limit,
        resumption: schema.optional_name("resumption")?,
        summary: schema.name_pairs("summary")?,
        extra: schema.unknown(&SCHEMA_KEYS),
    })
}

const PROJECTION_KEYS: [&str; 2] = ["fields", "limits"];

fn export_projection(outer: &Header<'_>, value: &StonValue) -> Result<ExportProjectionDecl> {
    let projection = Header::new(outer.path, outer.text, outer.pos, value.clone())
        .or_else(|_| outer.error("#exportProjection must be a dictionary"))?;
    if projection.get("fields").is_none() {
        return projection.error("missing #fields in #exportProjection");
    }
    let limits = projection
        .pair_list("limits")?
        .into_iter()
        .map(|(name, value)| match value {
            StonValue::Integer(limit) => Ok((name, limit)),
            other => projection.error(format!(
                "#limits values must be integers, found {} for #{name}",
                other.describe()
            )),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(ExportProjectionDecl {
        fields: projection.name_pairs("fields")?,
        limits,
        extra: projection.unknown(&PROJECTION_KEYS),
    })
}

/// Parses the method definitions following a class or extension header.
///
/// Each method's line is counted on from the previous method's (a [`LineCursor`] over the file),
/// so the lines of a file's methods cost one pass over it, not one each: counted from the start
/// for every method, a class file of n methods cost n passes, quadratic in a class's size (the
/// size audit's finding F18, slice WS-K78).
fn parse_methods(scanner: &mut Scanner<'_>, class_name: &str) -> Result<Vec<MethodDef>> {
    let mut methods: Vec<MethodDef> = Vec::new();
    let mut seen: BTreeSet<(bool, String)> = BTreeSet::new();
    let mut lines = LineCursor::new(scanner.text);
    loop {
        scanner.skip_whitespace_and_comments()?;
        if scanner.at_eof() {
            return Ok(methods);
        }
        let mut category = None;
        if scanner.byte(scanner.pos) == Some(b'{') {
            let metadata_pos = scanner.pos;
            let metadata = scanner.ston_dictionary()?;
            let metadata = Header::new(scanner.path, scanner.text, metadata_pos, metadata)?;
            category = metadata.optional_name("category")?;
            scanner.skip_whitespace_and_comments()?;
        }
        let def_start = scanner.pos;
        let name = scanner.identifier("class name of a method definition")?;
        scanner.skip_whitespace();
        let mut class_side = false;
        if scanner.text[scanner.pos..].starts_with("class")
            && !scanner
                .byte(scanner.pos + 5)
                .is_some_and(Scanner::is_name_byte)
        {
            class_side = true;
            scanner.pos += 5;
            scanner.skip_whitespace();
        }
        if name != class_name {
            return scanner.error_at(
                def_start,
                format!("method defined for {name} in the file of {class_name}"),
            );
        }
        if !scanner.text[scanner.pos..].starts_with(">>") {
            return scanner.error_at(
                scanner.pos,
                format!(
                    "'>>' expected after the class name, found {}",
                    scanner.found()
                ),
            );
        }
        scanner.pos += 2;
        scanner.skip_whitespace();
        let pattern_start = scanner.pos;
        let Some(offset) = scanner.text[pattern_start..].find('[') else {
            return scanner.error_at(pattern_start, "'[' expected after the method pattern");
        };
        let bracket = pattern_start + offset;
        if scanner.text[pattern_start..bracket].trim().is_empty() {
            return scanner.error_at(pattern_start, "method pattern expected before '['");
        }
        scanner.pos = bracket;
        let body_end = scanner
            .method_body_end()
            .map_err(|error| in_the_body_of(error, scanner.text, def_start, bracket))?;
        let mut source = String::with_capacity(body_end - pattern_start);
        source.push_str(&scanner.text[pattern_start..bracket]);
        source.push(' ');
        source.push_str(&scanner.text[bracket + 1..body_end]);
        let node = parse_method(&source).map_err(|error: ParseError| {
            error_at(
                scanner.path,
                scanner.text,
                pattern_start + error.span.start,
                error.message,
            )
        })?;
        if !seen.insert((class_side, node.selector.clone())) {
            let side = if class_side { " class" } else { "" };
            return scanner.error_at(
                pattern_start,
                format!(
                    "{class_name}{side} >> {} is defined twice in this file",
                    node.selector
                ),
            );
        }
        let (line, _) = lines.line_column(pattern_start);
        scanner.pos = body_end + 1;
        methods.push(MethodDef {
            class_side,
            category,
            selector: node.selector.clone(),
            source,
            node: Arc::new(node),
            source_offset: pattern_start,
            line,
            span: Span::new(def_start, body_end + 1),
        });
    }
}

/// A body that does not end (an unterminated string, comment, literal array or body) names the
/// method whose definition opened it (slice WS-MC5): the error's position is where the scan gave
/// up, often in a later method, so the message adds the definition's line and its text up to its
/// `[` — where a `[` inside a comment of the definition line, as 0.7.0's Tonel writer wrote a
/// source beginning with a comment, shows.
fn in_the_body_of(
    mut error: TonelError,
    text: &str,
    def_start: usize,
    bracket: usize,
) -> TonelError {
    let (line, _) = Span::new(def_start, def_start).line_column(text);
    let definition = &text[def_start..bracket];
    let shown = match definition.find('\n') {
        Some(offset) => format!("{} …", definition[..offset].trim_end()),
        None => format!("{} [", definition.trim_end()),
    };
    error.message = format!(
        "{}, in the body of the method defined at line {line} (`{shown}`)",
        error.message
    );
    error
}

// ----- directories ------------------------------------------------------------------------

/// A file's text, a leading UTF-8 byte-order mark dropped: an editor on Windows may save one, and
/// Unicode reads it as the encoding's signature, no character of the text (slice WS-MC4).
fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .map(|text| match text.strip_prefix('\u{feff}') {
            Some(rest) => rest.to_string(),
            None => text,
        })
        .map_err(|error| TonelError::file(path, format!("cannot read file: {error}")))
}

/// The kernel's root package, which every other one of the kernel requires.
pub const KERNEL_ROOT_PACKAGE: &str = "Kernel-Objects";

/// The file in [`KERNEL_ROOT_PACKAGE`]'s directory that names the runtime layout the kernel's
/// sources are written for ([`read_runtime_layout`]; ADR-005's note on runtime layout 16). It is a
/// `.st` file of its own and no key of `package.st`, because a reader from before it refuses an
/// unknown file and ignores an unknown key: so an older binary does not build these sources either.
pub const RUNTIME_LAYOUT_FILE: &str = "runtime-layout.st";

/// The directory under `root` that holds [`KERNEL_ROOT_PACKAGE`], found by the `#name` in its
/// `package.st` as the reader finds it, whatever the directory is called; `None` when `root` holds no
/// kernel. A manifest that does not parse is passed over: reading the packages reports it.
pub fn kernel_root_package(root: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    entries.filter_map(|e| Some(e.ok()?.path())).find(|dir| {
        let manifest = dir.join("package.st");
        read_text(&manifest)
            .and_then(|text| parse_package(&manifest, &text))
            .is_ok_and(|package| package.name == KERNEL_ROOT_PACKAGE)
    })
}

/// The runtime layout the kernel's sources are written for whose root package is in `package`
/// ([`kernel_root_package`]): `None` when they name none, as those from before layout 16. Whoever
/// builds a kernel compares it with `mt_core::layout::RUNTIME_LAYOUT_VERSION`; reading, checking and
/// converting sources does not.
pub fn read_runtime_layout(package: &Path) -> Result<Option<u16>> {
    let path = package.join(RUNTIME_LAYOUT_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    parse_runtime_layout(&path, &read_text(&path)?).map(Some)
}

/// Parses the text of a [`RUNTIME_LAYOUT_FILE`]: comments, then `RuntimeLayout { #version : 16 }`.
pub fn parse_runtime_layout(path: &Path, text: &str) -> Result<u16> {
    let mut scanner = Scanner::new(path, text);
    scanner.skip_whitespace_and_comments()?;
    let keyword_pos = scanner.pos;
    let keyword = scanner.identifier("'RuntimeLayout'")?;
    if keyword != "RuntimeLayout" {
        return scanner.error_at(
            keyword_pos,
            format!("'RuntimeLayout' expected, found {keyword:?}"),
        );
    }
    scanner.skip_whitespace();
    let header_pos = scanner.pos;
    let header = scanner.ston_dictionary_spanned(None)?;
    let header = Header::new(path, text, header_pos, header)?;
    header.reject_unknown(&["version"])?;
    let version = match header.get("version") {
        Some(StonValue::Integer(version)) => u16::try_from(*version).ok(),
        _ => None,
    };
    let Some(version) = version else {
        return header.error("#version must be the number of a runtime layout");
    };
    scanner.skip_whitespace_and_comments()?;
    if !scanner.at_eof() {
        return scanner.error_at(scanner.pos, "unexpected text after the runtime layout");
    }
    Ok(version)
}

/// That the file `stem` has the class `name`. Where the two differ in capitals alone, a new class was written over
/// the file of another one, as versions up to 0.11.2 did on a disk that takes both names for one file.
fn misnamed(stem: &str, name: &str, kind: &str, suffix: &str) -> String {
    let message = format!("file name does not match the {kind} name {name}");
    if !stem.eq_ignore_ascii_case(name) {
        return message;
    }
    format!(
        "{message}. The two differ in capitals alone, and on a Mac and on Windows that is one file: if there was a class {stem}, an earlier version has written {name} over it. Then get this file back as it was, from your repository for instance, and give {name} another name. If there was none, name the file {name}{suffix}"
    )
}

/// The class that the class file `file_name` has, whose name has to be the class's.
fn class_in(path: &Path, file_name: &str, text: &str) -> Result<ClassDef> {
    let class = parse_class(path, text)?;
    let stem = file_name.trim_end_matches(".class.st");
    if stem != class.name {
        return Err(TonelError::file(
            path,
            misnamed(stem, &class.name, "class", ".class.st"),
        ));
    }
    Ok(class)
}

/// The extension that the extension file `file_name` has, whose name has to be the class's.
fn extension_in(path: &Path, file_name: &str, text: &str) -> Result<ExtensionDef> {
    let extension = parse_extension(path, text)?;
    let stem = file_name.trim_end_matches(".extension.st");
    if stem != extension.class_name {
        return Err(TonelError::file(
            path,
            misnamed(
                stem,
                &extension.class_name,
                "extended class",
                ".extension.st",
            ),
        ));
    }
    Ok(extension)
}

/// What a build says to the file `path` of a package directory, with `text` in it, as far as the file by itself
/// decides: the error with which [`read_package`] ends at it, or nothing where it reads the file.
pub fn check_file(path: &Path, text: &str) -> Result<()> {
    match path.file_name().and_then(|name| name.to_str()) {
        Some("package.st") => parse_package(path, text).map(|_| ()),
        Some(name) if name.ends_with(".class.st") => class_in(path, name, text).map(|_| ()),
        Some(name) if name.ends_with(".extension.st") => extension_in(path, name, text).map(|_| ()),
        _ => Ok(()),
    }
}

/// Reads one package directory: `package.st` plus every `*.class.st` and `*.extension.st`
/// file in file-name order. The kernel's [`RUNTIME_LAYOUT_FILE`] is no part of the package.
pub fn read_package(dir: &Path) -> Result<TonelPackage> {
    let manifest = dir.join("package.st");
    if !manifest.is_file() {
        return Err(TonelError::file(
            dir,
            "not a package directory: package.st is missing",
        ));
    }
    let manifest_source = read_text(&manifest)?;
    let header = parse_package(&manifest, &manifest_source)?;
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| TonelError::file(dir, format!("cannot read directory: {error}")))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect();
    entries.sort();
    let mut classes = Vec::new();
    let mut extensions = Vec::new();
    let mut class_names = BTreeSet::new();
    for path in entries {
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if file_name == "package.st" || !file_name.ends_with(".st") {
            continue;
        }
        if file_name == RUNTIME_LAYOUT_FILE && header.name == KERNEL_ROOT_PACKAGE {
            continue;
        }
        let text = read_text(&path)?;
        if file_name.ends_with(".class.st") {
            let class = class_in(&path, file_name, &text)?;
            if !class_names.insert(class.name.clone()) {
                return Err(TonelError::file(
                    &path,
                    format!(
                        "class {} is defined twice in package {}",
                        class.name, header.name
                    ),
                ));
            }
            classes.push(class);
        } else if file_name.ends_with(".extension.st") {
            extensions.push(extension_in(&path, file_name, &text)?);
        } else {
            return Err(TonelError::file(
                &path,
                "unsupported Tonel file: expected package.st, *.class.st or *.extension.st",
            ));
        }
    }
    Ok(TonelPackage {
        name: header.name,
        requires: header.requires,
        globals: header.globals,
        temporaries: header.temporaries,
        class_variables: header.class_variables,
        comment: header.comment,
        classes,
        extensions,
        manifest_source,
        dir: dir.to_path_buf(),
    })
}

/// Reads every package directory under `root` (a directory containing `package.st`) and
/// returns them in dependency order: a package follows everything it `#requires`; packages
/// that do not depend on each other are ordered by name. Cycles and unknown requirements
/// are errors. Directories without `package.st` are ignored. The one-root case of
/// [`read_roots`].
pub fn read_corpus(root: &Path) -> Result<Vec<TonelPackage>> {
    read_roots(&[root])
}

/// Reads the package directories of several sources roots and orders them all together by
/// their requirements (ADR-035 B.3; slice WS-AP1): a package follows everything it `#requires`,
/// whichever root holds it; among the packages ready at a step the one of the earliest root
/// comes first, then by name. A package of the second root may require one of the first, as an
/// application's packages require the kernel's; a name two roots define is an error, as a name
/// one root defines twice is. With one root this is [`read_corpus`]'s order exactly, and so,
/// since no package of the first root requires one of a later root, the first root's packages
/// keep the order they have alone, as a prefix: the kernel's packages come first in an
/// application's build, in the order of the kernel's own build.
pub fn read_roots(roots: &[&Path]) -> Result<Vec<TonelPackage>> {
    let mut packages = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        for package in read_root(root)? {
            packages.push((index, package));
        }
    }
    order_by_requirements_in_roots(packages)
}

/// The packages of one root, in directory-name order.
fn read_root(root: &Path) -> Result<Vec<TonelPackage>> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map_err(|error| TonelError::file(root, format!("cannot read directory: {error}")))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("package.st").is_file())
        .collect();
    dirs.sort();
    dirs.iter().map(|dir| read_package(dir)).collect()
}

/// The package names of the package directories under `root` (each a directory holding
/// `package.st`), read from their manifests, in directory-name order: an application's package
/// set (ADR-035 B.4), read without reading the class files.
pub fn package_names(root: &Path) -> Result<Vec<String>> {
    package_dirs(root)?
        .iter()
        .map(|dir| package_name(dir))
        .collect()
}

/// The first package directory under `root` that has another name than its package, with the package's:
/// the tools of a running image write a package's files into the directory of its name. Only packages
/// whose names `is_written` takes are asked, those that the tools write: what they refuse goes into no
/// directory. A manifest that doesn't read is the build's to report.
pub fn misnamed_package_dir(
    root: &Path,
    is_written: impl Fn(&str) -> bool,
) -> Result<Option<(PathBuf, String)>> {
    Ok(package_dirs(root)?.into_iter().find_map(|dir| {
        let name = package_name(&dir).ok().filter(|name| is_written(name))?;
        (dir.file_name() != Some(name.as_ref())).then_some((dir, name))
    }))
}

/// The directories under `root` that hold a `package.st`, by their names.
fn package_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map_err(|error| TonelError::file(root, format!("cannot read directory: {error}")))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("package.st").is_file())
        .collect();
    dirs.sort();
    Ok(dirs)
}

/// The name that the manifest in `dir` gives its package.
fn package_name(dir: &Path) -> Result<String> {
    let manifest = dir.join("package.st");
    let text = read_text(&manifest)?;
    Ok(parse_package(&manifest, &text)?.name)
}

/// Orders packages so that every package follows its requirements.
pub fn order_by_requirements(packages: Vec<TonelPackage>) -> Result<Vec<TonelPackage>> {
    order_by_requirements_in_roots(packages.into_iter().map(|p| (0, p)).collect())
}

/// Orders the packages of several roots, each with its root's index, so that every package
/// follows its requirements; among the packages ready at a step the earliest root's first, then
/// by name ([`read_roots`]).
fn order_by_requirements_in_roots(
    packages: Vec<(usize, TonelPackage)>,
) -> Result<Vec<TonelPackage>> {
    let mut by_name: BTreeMap<String, (usize, TonelPackage)> = BTreeMap::new();
    for (root, package) in packages {
        let manifest = package.dir.join("package.st");
        if let Some((other_root, other)) = by_name.get(&package.name) {
            let message = if *other_root == root {
                format!("package {} is defined twice", package.name)
            } else {
                format!(
                    "package {} is defined twice: in two sources roots, here and in {}",
                    package.name,
                    other.dir.display()
                )
            };
            return Err(TonelError::file(manifest, message));
        }
        by_name.insert(package.name.clone(), (root, package));
    }
    for (_, package) in by_name.values() {
        for required in &package.requires {
            if !by_name.contains_key(required) {
                return Err(TonelError::file(
                    package.dir.join("package.st"),
                    format!(
                        "package {} requires {required}, which is not in the corpus",
                        package.name
                    ),
                ));
            }
        }
    }
    let mut ordered = Vec::with_capacity(by_name.len());
    let mut done: BTreeSet<String> = BTreeSet::new();
    while ordered.len() < by_name.len() {
        let ready = by_name
            .values()
            .filter(|(_, p)| !done.contains(&p.name) && p.requires.iter().all(|r| done.contains(r)))
            .min_by(|(a_root, a), (b_root, b)| (a_root, &a.name).cmp(&(b_root, &b.name)));
        match ready {
            Some((_, package)) => {
                done.insert(package.name.clone());
                ordered.push(package.name.clone());
            }
            None => {
                let remaining: Vec<&str> = by_name
                    .keys()
                    .filter(|name| !done.contains(*name))
                    .map(String::as_str)
                    .collect();
                let (_, first) = &by_name[remaining[0]];
                return Err(TonelError::file(
                    first.dir.join("package.st"),
                    format!(
                        "package requirements form a cycle among {}",
                        remaining.join(", ")
                    ),
                ));
            }
        }
    }
    Ok(ordered
        .into_iter()
        .filter_map(|name| by_name.remove(&name).map(|(_, package)| package))
        .collect())
}

// ----- application projects ---------------------------------------------------------------

/// The file at an application project's root (ADR-035 B.2).
pub const PROJECT_FILE: &str = "project.st";

/// The sources root of a project whose `project.st` names none (ADR-035 B.2).
pub const DEFAULT_PROJECT_SOURCES: &str = "src";

/// The keys of a `project.st` header this reader interprets.
pub const PROJECT_KEYS: [&str; 4] = ["name", "sources", "run", "comment"];

/// The header of an application project's `project.st` (ADR-035 B.2; slice WS-AP1), in the STON
/// form `package.st` has:
///
/// ```text
/// "Points and their kin."
/// Project {
///     #name : 'Shapes',
///     #sources : 'src',
///     #run : 'Shapes demo'
/// }
/// ```
///
/// `#name` (required) names the project and its image, `build/<name>.mtimage`: letters, digits,
/// `-`, `_` and `.`, beginning with a letter or a digit, no Windows device name, so that it is a
/// file name on every platform. `#sources` (default [`DEFAULT_PROJECT_SOURCES`]) is the sources
/// root, a relative path below the project's directory — no `..`, no root, no drive, and, once
/// [`read_project`] resolves its symbolic links, still inside the directory —, under which each
/// package is a directory as in `corpus/`. `#run`, a string, is the expression that `manytalk run
/// --project` evaluates when it is given none ([`RunExpression`]; the administrator's decision D273).
/// `#comment`, or the leading comment, describes the project. Unknown keys are kept in
/// [`ProjectHeader::extra`], as `package.st`'s are, and the commands warn of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectHeader {
    /// `#name`
    pub name: String,
    /// `#sources`: the sources root, relative to the project's directory.
    pub sources: String,
    /// `#run`: what the project runs, or what is wrong with the value. That stops no reader: the project can
    /// be built, tested and edited without it.
    pub run: Option<Result<RunExpression>>,
    /// The leading comment or `#comment`.
    pub comment: Option<String>,
    /// Keys this reader does not interpret, in source order.
    pub extra: Vec<(String, StonValue)>,
}

/// The expression of a `project.st`'s `#run`, and where each part of it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunExpression {
    /// The expression, as `manytalk run --eval` takes one.
    pub source: String,
    /// The file's text, and the place in it where the expression begins, after the quote.
    text: String,
    start: usize,
}

impl RunExpression {
    /// The line and the column in `project.st`, both from 1, of the byte `at` of
    /// [`source`](Self::source). A quote of the expression stands twice in the file.
    pub fn position(&self, at: usize) -> (usize, usize) {
        let before = self.source.bytes().take(at);
        let quotes = before.filter(|&byte| byte == b'\'').count();
        let at = self.start + at + quotes;
        Span::new(at, at).line_column(&self.text)
    }

    /// The line and the column in `project.st` of a line and a column of [`source`](Self::source).
    pub fn place(&self, line: usize, column: usize) -> (usize, usize) {
        let mut cursor = LineCursor::new(&self.source);
        let at = (self.source.char_indices())
            .map(|(at, _)| at)
            .find(|&at| cursor.line_column(at) == (line, column));
        self.position(at.unwrap_or(self.source.len()))
    }

    /// `message`, of the reader or the compiler, with each `line L, column C` of the expression in it told
    /// as the place in `project.st`.
    pub fn with_places(&self, message: &str) -> String {
        let mut out = String::new();
        let mut rest = message;
        while let Some(found) = rest.find("line ") {
            let (before, after) = rest.split_at(found + "line ".len());
            out.push_str(before);
            rest = after;
            let digits = |text: &str| text.chars().take_while(char::is_ascii_digit).count();
            let (line, tail) = after.split_at(digits(after));
            let Some(tail) = tail.strip_prefix(", column ") else {
                continue;
            };
            let (column, tail) = tail.split_at(digits(tail));
            if let (Ok(line), Ok(column)) = (line.parse(), column.parse()) {
                let (line, column) = self.place(line, column);
                out.push_str(&format!("{line}, column {column}"));
                rest = tail;
            }
        }
        out + rest
    }
}

/// An application project: its directory and its `project.st` (ADR-035 B.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The project's directory, as given.
    pub dir: PathBuf,
    /// Its `project.st`.
    pub header: ProjectHeader,
}

impl Project {
    /// The project's name.
    pub fn name(&self) -> &str {
        &self.header.name
    }

    /// The sources root, `<dir>/<#sources>`.
    pub fn sources_root(&self) -> PathBuf {
        self.dir.join(&self.header.sources)
    }

    /// Where `build --project` writes the project's image: `<dir>/build/<name>.mtimage`.
    pub fn image_path(&self) -> PathBuf {
        self.dir
            .join("build")
            .join(format!("{}.mtimage", self.header.name))
    }
}

/// Whether `name` may name a project and its image file: letters, digits, `-`, `_` and `.`,
/// beginning with a letter or a digit and not ending with `.`, and no Windows device name (`CON`,
/// `PRN`, `AUX`, `NUL`, `COM1` to `COM9`, `LPT1` to `LPT9`, in any case and before any `.`), which
/// would name a device rather than `build/<name>.mtimage` there.
fn is_project_name(name: &str) -> bool {
    let mut chars = name.chars();
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    chars.next().is_some_and(char::is_alphanumeric)
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.ends_with('.')
        && !device
}

/// Whether `sources` is a relative path below the project's directory: one or more plain
/// components, separated by `/`.
fn is_sources_path(sources: &str) -> bool {
    !sources.is_empty()
        && !sources.contains('\\')
        && !sources.contains(':')
        && sources
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Parses a `project.st` text (ADR-035 B.2): an optional leading comment and a `Project { … }`
/// header, nothing after it.
pub fn parse_project(path: &Path, text: &str) -> Result<ProjectHeader> {
    let mut scanner = Scanner::new(path, text);
    scanner.skip_whitespace();
    let comment = if scanner.byte(scanner.pos) == Some(b'"') {
        Some(scanner.comment_string()?)
    } else {
        None
    };
    scanner.skip_whitespace();
    let keyword_pos = scanner.pos;
    let keyword = scanner.identifier("'Project'")?;
    if keyword != "Project" {
        return scanner.error_at(
            keyword_pos,
            format!("'Project' expected at the start of {PROJECT_FILE}, found {keyword:?}"),
        );
    }
    scanner.skip_whitespace();
    let header_pos = scanner.pos;
    let header = scanner
        .ston_dictionary()
        .map_err(|error| wrong_quotes_of_run(path, text, header_pos).unwrap_or(error))?;
    let header = Header::new(path, text, header_pos, header)?;
    scanner.skip_whitespace_and_comments()?;
    if !scanner.at_eof() {
        return scanner.error_at(
            scanner.pos,
            "unexpected text after the project header (project.st holds only the header)",
        );
    }
    let name = header.required_name("name")?;
    if !is_project_name(&name) {
        return header.error(format!(
            "#name {name:?} is not a project name: letters, digits, '-', '_' and '.', beginning \
             with a letter or a digit (it names the image file)"
        ));
    }
    let sources = match header.optional_name("sources")? {
        None => DEFAULT_PROJECT_SOURCES.to_string(),
        Some(sources) if is_sources_path(&sources) => sources,
        Some(sources) => {
            return header.error(format!(
                "#sources {sources:?} must be a relative path below the project's directory \
                 (components separated by '/', no '..')"
            ));
        }
    };
    Ok(ProjectHeader {
        name,
        sources,
        run: header.run_expression(),
        comment: header.comment(comment)?,
        extra: header.unknown(&PROJECT_KEYS),
    })
}

/// What to say where the string of `#run` ends before its line does, at a quote inside the expression that
/// stands there once: where that is, and the line as it is meant, if its last quote ends the string.
fn wrong_quotes_of_run(path: &Path, text: &str, header: usize) -> Option<TonelError> {
    let mut scanner = Scanner::new(path, text);
    scanner.pos = header;
    if scanner.byte(header) != Some(b'{') || !scanner.goes_to_value("run") {
        return None;
    }
    let start = scanner.pos;
    if scanner.byte(start) != Some(b'\'') {
        return None;
    }
    scanner.quoted_string().ok()?;
    let quote = scanner.pos - 1;
    scanner.skip_whitespace();
    if matches!(scanner.byte(scanner.pos), None | Some(b',' | b'}')) {
        return None;
    }
    let line = text[start + 1..].lines().next().unwrap_or_default();
    let meant = (line.rfind('\'').filter(|&last| start + 1 + last > quote))
        .map(|last| line[..last].replace("''", "'"))
        .filter(|meant| crate::parse_doit(meant).is_ok())
        .map(|meant| format!(": #run : '{}'", meant.replace('\'', "''")));
    Some(error_at(
        path,
        text,
        quote,
        format!(
            "the string of #run ends here: write a quote inside the expression twice{}",
            meant.unwrap_or_default()
        ),
    ))
}

/// The text of a `project.st` that has no `#run`, with the line `#run : '<expression>'` at its header's
/// end: for a message that shows what to write.
pub fn with_run(path: &Path, text: &str, expression: &str) -> Result<String> {
    let mut scanner = Scanner::new(path, text);
    scanner.skip_whitespace_and_comments()?;
    scanner.identifier("'Project'")?;
    scanner.skip_whitespace();
    scanner.ston_dictionary()?;
    // Before the `}` stands the last value, for a header has a name at least.
    let close = scanner.pos - 1;
    let with = format!(
        "{},\n\t#run : '{}'\n{}",
        text[..close].trim_end(),
        expression.replace('\'', "''"),
        &text[close..]
    );
    parse_project(path, &with).map(|_| with)
}

/// Reads the application project at `dir`: its `project.st` (ADR-035 B.2). The sources root
/// must exist and be a directory.
pub fn read_project(dir: &Path) -> Result<Project> {
    let file = dir.join(PROJECT_FILE);
    if !file.is_file() {
        return Err(TonelError::file(
            dir,
            format!("not an application project: {PROJECT_FILE} is missing"),
        ));
    }
    let text = read_text(&file)?;
    let header = parse_project(&file, &text)?;
    let project = Project {
        dir: dir.to_path_buf(),
        header,
    };
    let sources = project.sources_root();
    if !sources.is_dir() {
        return Err(TonelError::file(
            &file,
            format!(
                "the sources root {} is not a directory",
                project.header.sources
            ),
        ));
    }
    // The review's m3 (slice WS-AP1): a symbolic link may not lead the sources root — the write
    // grant of `serve --project` — out of the project's directory.
    let resolved = |path: &Path| {
        path.canonicalize()
            .map_err(|error| TonelError::file(path, format!("cannot resolve: {error}")))
    };
    if !resolved(&sources)?.starts_with(resolved(dir)?) {
        return Err(TonelError::file(
            &file,
            format!(
                "the sources root {} resolves to a directory outside the project's directory (a symbolic link): the sources root lies inside the project",
                project.header.sources
            ),
        ));
    }
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Statement;

    fn path() -> PathBuf {
        PathBuf::from("Test.class.st")
    }

    fn class(text: &str) -> ClassDef {
        parse_class(&path(), text).unwrap_or_else(|e| panic!("{e}"))
    }

    fn class_error(text: &str) -> TonelError {
        match parse_file(&path(), text) {
            Ok(file) => panic!("expected an error, got {file:?}"),
            Err(error) => error,
        }
    }

    const POINT: &str = r#""A Point is an immutable pair of ""numbers"" [x. y]."
Class {
	#name : #Point,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y ],
	#equalityKey : [ #x ],
	#constraints : { #x : #number, #y : #number },
	#category : 'Kernel-Values'
}

{ #category : #accessing }
Point >> x [
	"The x coordinate [not the y one]."
	^ x
]

{ #category : #arithmetic }
Point >> + aPoint [
	^ Point x: x + aPoint x y: y + aPoint y
]

Point class >> x: ax y: ay [
	| p |
	p := self basicNew.
	^ p setX: ax y: ay; yourself
]

{ #category : #printing }
Point >> printOn: aStream [
	aStream nextPutAll: '['; print: x; nextPut: $]; nextPutAll: ' ]''s ]'.
	aStream nextPutAll: #']' ; nextPutAll: #( ] [ #[1 2] #( ] ) ) printString.
	"] trailing comment with a bracket"
	^ $[
]
"#;

    /// The method count of WS-K78's forcing tests: large enough that a line count from the
    /// file's start for each method would scan the file a thousand times over, small enough
    /// for a debug `cargo test`.
    const GENERATED_METHODS: usize = 2_000;

    /// The lines `text` ends, counted apart from the reader: CR, LF and CRLF each end one.
    fn lines_ended(text: &str) -> usize {
        text.matches('\n').count() + text.matches('\r').count() - text.matches("\r\n").count()
    }

    /// A generated class file of `count` methods (slice WS-K78) and the line of each method's
    /// pattern, counted as the text is written. The methods vary in what precedes them —
    /// metadata, a comment, blank lines ended by LF, CRLF or a lone CR — in their side and in
    /// their bodies' lengths; `last_body` replaces the last method's body.
    fn generated_class(count: usize, last_body: Option<&str>) -> (String, Vec<usize>) {
        let mut text = String::from(
            "\"A generated class, ü.\"\nClass {\n\t#name : #Big,\n\t#superclass : #Object,\n\t#category : 'Big'\n}\n",
        );
        let mut line = 1 + lines_ended(&text);
        // Appends a piece and answers the line it starts on.
        let mut push = |text: &mut String, piece: &str| {
            let starts_on = line;
            text.push_str(piece);
            line += lines_ended(piece);
            starts_on
        };
        let mut lines = Vec::with_capacity(count);
        for i in 0..count {
            push(&mut text, ["\n", "\r\n", "\r", "\n\n"][i % 4]);
            if i % 3 == 0 {
                push(&mut text, "{ #category : #generated }\n");
            }
            if i % 11 == 0 {
                push(&mut text, "\"between the methods,\r\nover two lines\"\n");
            }
            let side = if i % 5 == 0 { " class" } else { "" };
            text.push_str(&format!("Big{side} >> "));
            lines.push(push(&mut text, &format!("m{i}: é [\n")));
            match last_body {
                Some(body) if i + 1 == count => push(&mut text, body),
                _ => {
                    for k in 0..i % 4 {
                        push(&mut text, &format!("\t\"é\" {k} printString.\n"));
                    }
                    push(&mut text, &format!("\t^ {i}\n"))
                }
            };
            push(&mut text, "]\n");
        }
        (text, lines)
    }

    #[test]
    fn the_lines_of_a_large_class_cost_one_pass_over_its_file() {
        // The size audit's finding F18 (slice WS-K78): each method's line was counted from the
        // file's start, n methods n passes. The line counting of the whole parse is bounded by
        // one pass over the file; counted from the start for each method it would be about
        // GENERATED_METHODS / 2 passes, and this bound fails.
        let (text, expected) = generated_class(GENERATED_METHODS, None);
        crate::scans::take();
        let class = class(&text);
        let scanned = crate::scans::take();
        assert_eq!(class.methods.len(), GENERATED_METHODS);
        assert!(
            scanned <= text.len(),
            "the parse's line counting scanned {scanned} bytes of a {}-byte file",
            text.len()
        );
        let lines: Vec<usize> = class.methods.iter().map(|m| m.line).collect();
        assert_eq!(lines, expected);
        for index in [0, GENERATED_METHODS / 2, GENERATED_METHODS - 1] {
            let method = &class.methods[index];
            assert_eq!(method.selector, format!("m{index}:"));
            assert_eq!(method.line, expected[index], "method {index}");
            let at = method.source_offset;
            assert_eq!(Span::new(at, at).line_column(&text).0, method.line);
        }
        // Counted by hand: six header lines, a blank line, the metadata, a two-line comment.
        assert_eq!(class.methods[0].line, 11);
    }

    #[test]
    fn an_error_near_the_end_of_a_large_class_file_has_its_line() {
        // A syntax error in the last method's body, at its first line.
        let (text, expected) = generated_class(GENERATED_METHODS, Some("\t^ 1 ) 2\n"));
        crate::scans::take();
        let error = class_error(&text);
        assert!(crate::scans::take() <= 2 * text.len(), "{error}");
        let last = expected[GENERATED_METHODS - 1];
        assert_eq!((error.line, error.column), (last + 1, 6), "{error}");
        // A string that never closes: the scan gives up at the file's end; the error has the
        // string's line and names the definition's.
        let (text, expected) = generated_class(GENERATED_METHODS, Some("\t^ 'open\n"));
        crate::scans::take();
        let error = class_error(&text);
        assert!(crate::scans::take() <= 3 * text.len(), "{error}");
        let last = expected[GENERATED_METHODS - 1];
        assert_eq!((error.line, error.column), (last + 1, 4), "{error}");
        assert!(
            error.message.contains(&format!(
                "in the body of the method defined at line {last} ("
            )),
            "{error}"
        );
    }

    #[test]
    fn reads_a_value_class_with_every_header_key() {
        let class = class(POINT);
        assert_eq!(class.name, "Point");
        assert_eq!(class.superclass.as_deref(), Some("ValueObject"));
        assert_eq!(class.kind, ClassKind::Value);
        assert_eq!(class.shape, InstanceShape::Normal);
        assert_eq!(class.fields, ["x", "y"]);
        assert_eq!(class.equality_key.as_deref(), Some(&["x".to_string()][..]));
        assert_eq!(
            class.constraints,
            [
                ("x".to_string(), "number".to_string()),
                ("y".to_string(), "number".to_string())
            ]
        );
        assert_eq!(class.category.as_deref(), Some("Kernel-Values"));
        assert_eq!(
            class.comment.as_deref(),
            Some("A Point is an immutable pair of \"numbers\" [x. y].")
        );
        assert!(class.inst_vars.is_empty());
        assert!(class.extra.is_empty());
        assert!(class.is_value_class());
        assert_eq!(class.slot_names(), ["x", "y"]);
        assert_eq!(class.path, path());

        let selectors: Vec<(bool, &str, Option<&str>)> = class
            .methods
            .iter()
            .map(|m| (m.class_side, m.selector.as_str(), m.category.as_deref()))
            .collect();
        assert_eq!(
            selectors,
            [
                (false, "x", Some("accessing")),
                (false, "+", Some("arithmetic")),
                (true, "x:y:", None),
                (false, "printOn:", Some("printing")),
            ]
        );
        // The source is `pattern body` with the bracket replaced by a space, mapped 1:1
        // onto the file by `source_offset`.
        let x = &class.methods[0];
        assert_eq!(
            x.source,
            "x  \n\t\"The x coordinate [not the y one].\"\n\t^ x\n"
        );
        assert_eq!(
            &POINT[x.source_offset..x.source_offset + x.source.len()],
            "x [\n\t\"The x coordinate [not the y one].\"\n\t^ x\n"
        );
        assert_eq!(x.line, 13);
        assert_eq!(
            x.span.slice(POINT),
            "Point >> x [\n\t\"The x coordinate [not the y one].\"\n\t^ x\n]"
        );
        assert_eq!(x.node.statements.len(), 1);
        // Spans inside the node map onto the file through source_offset.
        let Statement::Return { span, .. } = &x.node.statements[0] else {
            panic!("{:?}", x.node.statements)
        };
        assert_eq!(
            &POINT[x.source_offset + span.start..x.source_offset + span.end],
            "^ x"
        );
        let plus = &class.methods[1];
        assert_eq!(plus.node.arguments[0].name, "aPoint");
        let ctor = &class.methods[2];
        assert_eq!(ctor.node.arguments.len(), 2);
        assert_eq!(ctor.node.temporaries[0].name(), "p");
        assert_eq!(ctor.line, 23);
        // The bracket matcher survived strings, characters, quoted symbols, literal arrays
        // with bracket symbols and a comment with a bracket.
        let print = &class.methods[3];
        assert_eq!(print.node.statements.len(), 3);
        assert!(print.source.trim_end().ends_with("^ $["));
    }

    #[test]
    fn reads_an_identity_class_with_variables_and_shape() {
        let text = r#"Class {
	#name : #Registry,
	#superclass : #Object,
	#type : #variable,
	#instVars : [ 'entries', 'count' ],
	#classVars : [ 'Default' ],
	#classInstVars : [ 'instanceCount' ],
	#category : 'Kernel-Objects',
	#package : 'Kernel-Objects',
	#comment : 'Comment in the header.'
}
Registry class >> default [ ^ Default ifNil: [ Default := self new ] ]
Registry >> count [ ^ count ]
"#;
        let class = class(text);
        assert_eq!(class.kind, ClassKind::Identity);
        assert_eq!(class.shape, InstanceShape::Variable);
        assert_eq!(class.source, text);
        // `#weak` is read since slice WS-W2.1 and `#ephemeron` since WS-W2.2 (ADR-023 A.6):
        // `the_weak_shapes_are_read_and_the_subclasses_of_the_weak_classes_refused`.
        for (word, shape) in [
            ("bytes", InstanceShape::Bytes),
            ("variableByte", InstanceShape::Bytes),
            ("words", InstanceShape::Words),
            ("variableWord", InstanceShape::Words),
            ("weak", InstanceShape::Weak),
            ("ephemeron", InstanceShape::Ephemeron),
            ("immediate", InstanceShape::Immediate),
            ("compiledMethod", InstanceShape::CompiledMethod),
        ] {
            let shaped = super::parse_class(
                &path(),
                &format!("Class {{ #name : #A, #superclass : nil, #type : #{word} }}"),
            )
            .unwrap();
            assert_eq!(shaped.shape, shape, "{word}");
        }
        assert_eq!(class.inst_vars, ["entries", "count"]);
        assert_eq!(class.class_vars, ["Default"]);
        assert_eq!(class.class_inst_vars, ["instanceCount"]);
        assert_eq!(class.comment.as_deref(), Some("Comment in the header."));
        assert!(class.fields.is_empty() && class.equality_key.is_none());
        assert_eq!(class.slot_names(), ["entries", "count"]);
        assert_eq!(
            class.extra,
            [(
                "package".to_string(),
                StonValue::String("Kernel-Objects".into())
            )]
        );
        assert!(class.methods[0].class_side);
        assert_eq!(class.methods[0].selector, "default");
        assert!(!class.methods[1].class_side);
    }

    #[test]
    fn the_weak_shapes_are_read_and_the_subclasses_of_the_weak_classes_refused() {
        // ADR-023 A.6: `#weak` is read since slice WS-W2.1 gave the collector its weak policy —
        // for an identity class without named instance variables, refused with them and for a
        // value class —, `#ephemeron` since WS-W2.2 gave the heap its ephemeron format — for an
        // identity class, its named instance variables the key and the value part, and refused for
        // a value class with the older text —; a subclass of `WeakArray` or of `Ephemeron`,
        // whatever its shape and kind, refused with the text every reader gives. The error is the
        // header's, as every header error is.
        let weak = class("Class { #name : #A, #superclass : #ArrayedCollection, #type : #weak }");
        assert_eq!(
            (weak.kind, weak.shape),
            (ClassKind::Identity, InstanceShape::Weak)
        );
        let ephemeron = class(
            "Class { #name : #E, #superclass : #IdentityObject, #type : #ephemeron, #instVars : [ 'key', 'value' ] }",
        );
        assert_eq!(
            (ephemeron.kind, ephemeron.shape),
            (ClassKind::Identity, InstanceShape::Ephemeron)
        );
        assert_eq!(ephemeron.slot_names(), ["key", "value"]);
        let named = class_error(
            "Class { #name : #A, #superclass : #IdentityObject, #type : #weak, #instVars : [ 'strong' ] }",
        );
        assert_eq!(named.message, WEAK_INSTANCE_VARIABLES_REFUSED, "{named}");
        assert_eq!((named.line, named.column), (1, 7), "{named}");
        let value = class_error(
            "Class { #name : #A, #superclass : #ValueObject, #kind : #value, #type : #weak }",
        );
        assert!(
            value
                .message
                .contains("a value class cannot have the #type weak"),
            "{value}"
        );
        let value = class_error(
            "Class { #name : #A, #superclass : #ValueObject, #kind : #value, #type : #ephemeron }",
        );
        assert!(
            value
                .message
                .contains("a value class cannot have the #type ephemeron"),
            "{value}"
        );
        for superclass in UNSUBCLASSABLE_CLASSES {
            for rest in ["", ", #type : #variable", ", #instVars : [ 'extra' ]"] {
                let error = class_error(&format!(
                    "Class {{ #name : #Mine, #superclass : #{superclass}{rest} }}"
                ));
                assert_eq!(
                    error.message,
                    unsubclassable_message(superclass).unwrap(),
                    "{superclass}{rest}"
                );
                assert_eq!(error.line, 1, "{error}");
            }
        }
        assert_eq!(
            unsubclassable_message("WeakArray").unwrap(),
            "WeakArray takes no subclass: the elements of a subclass would not be weak; keep a WeakArray in an instance variable, as WeakIdentitySet does"
        );
        assert!(
            unsubclassable_message("Ephemeron")
                .unwrap()
                .contains("a subclass would hold its key strongly")
        );
        // D190 (4), slice WS-K93: nil's, true's and false's classes, with the reason; the
        // run-time definition's twin (`mt-interp`'s `UNSUBCLASSABLE_CLASSES`) and
        // `ClassDefinitionReader class >> unsubclassableMessageFor:` give this text.
        assert_eq!(
            unsubclassable_message("True").unwrap(),
            "True takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own"
        );
        // The shells over them are ordinary collections, and the two classes themselves read.
        for (name, superclass) in [
            ("MyWeakSet", "WeakIdentitySet"),
            ("MyWeakTable", "WeakIdentityKeyDictionary"),
            ("WeakArray", "ArrayedCollection"),
            ("Ephemeron", "IdentityObject"),
            ("MyBoolean", "Boolean"),
            ("UndefinedObject", "ValueObject"),
            ("True", "Boolean"),
        ] {
            let read = class(&format!(
                "Class {{ #name : #{name}, #superclass : #{superclass} }}"
            ));
            assert_eq!(read.superclass.as_deref(), Some(superclass));
            assert_eq!(unsubclassable_message(superclass), None);
        }
    }

    #[test]
    fn reads_root_abstract_and_exception_classes() {
        let root = class("Class { #name : #Object, #superclass : nil }");
        assert_eq!(root.superclass, None);
        assert!(root.methods.is_empty());

        let bytes = class(
            "Class { #name : #ByteArray, #superclass : #ValueSequence, #kind : #value, #domain : #bytes, #type : #variableByte }",
        );

        assert_eq!(
            (bytes.kind, bytes.shape),
            (ClassKind::Value, InstanceShape::Bytes)
        );
        assert_eq!(bytes.domain.as_deref(), Some("bytes"));
        assert!(bytes.extra.is_empty());
        let error = class_error("Class { #name : #A, #superclass : nil, #domain : #numeric }");
        assert!(
            error.message.contains("#domain is only allowed with #kind"),
            "{error}"
        );

        assert!(bytes.fields.is_empty());

        let abstract_value = class(
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract, #fields : [ #tag ] }",
        );
        assert_eq!(abstract_value.kind, ClassKind::Abstract);
        assert_eq!(abstract_value.fields, ["tag"]);
        assert_eq!(abstract_value.equality_key, None);
        assert_eq!(abstract_value.position, (1, 7));

        // The key of a class with a superclass may name an inherited field, which the header does
        // not show; a repeated entry is refused here all the same.
        let inheriting = class(
            "Class { #name : #A, #superclass : #B, #kind : #value, #fields : [ #x ], #equalityKey : [ #tag, #x ] }",
        );
        assert_eq!(inheriting.fields, ["x"]);
        assert_eq!(
            inheriting.equality_key,
            Some(vec!["tag".to_string(), "x".to_string()])
        );
        let error = class_error(
            "Class { #name : #A, #superclass : #B, #kind : #value, #equalityKey : [ #tag, #tag ] }",
        );
        assert!(
            error.message.contains("#equalityKey names #tag twice"),
            "{error}"
        );

        let exception = class(
            r#"Class {
	#name : #ValidationFailure,
	#superclass : #Error,
	#instVars : [ 'code', 'fieldName', 'workingObject' ],
	#escapeSchema : {
		#tag : #ValidationFailure,
		#delivery : #typed,
		#fields : { #code : #completedValue, #fieldName : #immutableText },
		#omitting : { #workingObject : nil },
		#causalLimit : 16,
		#resumption : #scalar,
		#summary : { #code : #typeTag },
		#note : 'kept'
	}
}"#,
        );
        let schema = exception.escape_schema.expect("schema");
        assert_eq!(schema.tag, "ValidationFailure");
        assert_eq!(schema.delivery.as_deref(), Some("typed"));
        assert_eq!(
            schema.fields,
            [
                ("code".to_string(), "completedValue".to_string()),
                ("fieldName".to_string(), "immutableText".to_string())
            ]
        );
        assert_eq!(
            schema.omitting,
            [("workingObject".to_string(), StonValue::Nil)]
        );
        assert_eq!(schema.causal_limit, Some(16));
        assert_eq!(schema.resumption.as_deref(), Some("scalar"));
        assert_eq!(
            schema.summary,
            [("code".to_string(), "typeTag".to_string())]
        );
        assert_eq!(
            schema.extra,
            [("note".to_string(), StonValue::String("kept".into()))]
        );
        assert_eq!(exception.export_projection, None);

        // ADR-016 §3: an export projection, on any class.
        let report = class(
            r#"Class {
	#name : #ParseReport,
	#superclass : #Object,
	#instVars : [ 'source', 'errors', 'tree', 'scratch' ],
	#exportProjection : { #fields : { #source : #immutableText, #errors : #projection, #tree : #projection }, #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } },
	#category : 'Compiler-Diagnostics'
}"#,
        );
        let projection = report.export_projection.expect("projection");
        assert_eq!(
            projection.fields,
            [
                ("source".to_string(), "immutableText".to_string()),
                ("errors".to_string(), "projection".to_string()),
                ("tree".to_string(), "projection".to_string())
            ]
        );
        assert_eq!(
            projection.limits,
            [
                ("depth".to_string(), 32),
                ("nodes".to_string(), 20000),
                ("bytes".to_string(), 1_048_576)
            ]
        );
        assert!(projection.extra.is_empty() && report.extra.is_empty());
        let bare = class(
            "Class { #name : #P, #superclass : nil, #exportProjection : { #fields : { }, #sealed : true } }",
        );
        let bare = bare.export_projection.expect("projection");
        assert!(bare.fields.is_empty() && bare.limits.is_empty());
        assert_eq!(bare.extra, [("sealed".to_string(), StonValue::True)]);
    }

    #[test]
    fn reads_an_export_describer_as_data() {
        // ADR-016 §4, ADR-021 A.2: the describer's selector is a known header key, kept as data
        // and never run; it is not an unknown key, and a non-name value is an error.
        let described = class(
            "Class { #name : #D, #superclass : nil, #instVars : [ 'a' ], #exportDescriber : #describeForExport }",
        );
        assert_eq!(
            described.export_describer.as_deref(),
            Some("describeForExport")
        );
        assert!(described.extra.is_empty());
        let plain = class("Class { #name : #P, #superclass : nil }");
        assert_eq!(plain.export_describer, None);
        let error = class_error("Class { #name : #D, #superclass : nil, #exportDescriber : 3 }");
        assert!(
            error
                .message
                .contains("#exportDescriber must be a symbol or string"),
            "{error}"
        );
    }

    #[test]
    fn reads_var_markers_in_class_side_declarations() {
        // ADR-014 §2: an entry is a name or the contextual marker `var` and a name, in strings
        // and symbols alike; the names lose the marker, the declarations keep it with spans.
        let text = r#"Class {
	#name : #Fixture,
	#superclass : #Object,
	#classVars : [ 'Count', 'var Armed', #Plain, #'var  Quoted', 'var' ],
	#classInstVars : [ 'var cache', 'limit' ]
}
"#;
        let class = class(text);
        assert_eq!(
            class.class_vars,
            ["Count", "Armed", "Plain", "Quoted", "var"]
        );
        assert_eq!(class.class_inst_vars, ["cache", "limit"]);
        let summary: Vec<(ClassSideList, &str, bool, &str, &str)> = class
            .class_side
            .iter()
            .map(|d| {
                (
                    d.list,
                    d.name.as_str(),
                    d.is_var(),
                    d.span.slice(text),
                    d.name_span.slice(text),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (ClassSideList::ClassVars, "Count", false, "'Count'", "Count"),
                (
                    ClassSideList::ClassVars,
                    "Armed",
                    true,
                    "'var Armed'",
                    "Armed"
                ),
                (ClassSideList::ClassVars, "Plain", false, "#Plain", "Plain"),
                (
                    ClassSideList::ClassVars,
                    "Quoted",
                    true,
                    "#'var  Quoted'",
                    "Quoted"
                ),
                (ClassSideList::ClassVars, "var", false, "'var'", "var"),
                (
                    ClassSideList::ClassInstVars,
                    "cache",
                    true,
                    "'var cache'",
                    "cache"
                ),
                (
                    ClassSideList::ClassInstVars,
                    "limit",
                    false,
                    "'limit'",
                    "limit"
                ),
            ]
        );
        assert!(class.class_side.iter().all(|d| d.rule.is_none()));
        let armed = &class.class_side[1];
        assert_eq!(armed.content.slice(text), "var Armed");
        assert_eq!(armed.marker_span().unwrap().slice(text), "var ");
        assert_eq!(armed.form, ClassSideForm::Var);
        assert!(!armed.is_plain_symbol());
        assert_eq!(class.class_side[0].marker_span(), None);
        assert_eq!(class.class_side[0].form, ClassSideForm::Constant);
        assert!(class.class_side[2].is_plain_symbol());
        assert_eq!(
            class.class_side[3].marker_span().unwrap().slice(text),
            "var  "
        );
        assert!(class.declares_var("Armed") && class.declares_var("cache"));
        assert!(!class.declares_var("Count") && !class.declares_var("limit"));
        assert_eq!(class.form_of("Count"), Some(ClassSideForm::Constant));
        assert_eq!(class.form_of("Armed"), Some(ClassSideForm::Var));
        assert_eq!(class.form_of("Missing"), None);
        assert_eq!(ClassSideList::ClassInstVars.key(), "classInstVars");

        for (entry, problem) in [
            ("'a b'", "declares more than one variable (a and b)"),
            ("'var a b'", "declares more than one variable (a and b)"),
            ("'1x'", "\"1x\" is not a variable name"),
            ("'self'", "\"self\" is not a variable name"),
            ("''", "the entry is empty"),
        ] {
            let error = class_error(&format!(
                "Class {{ #name : #A, #superclass : nil, #classVars : [ {entry} ] }}"
            ));
            assert!(error.message.contains(problem), "{entry}: {error}");
            assert!(
                error.message.contains("must be a variable name"),
                "{entry}: {error}"
            );
            assert!(
                error.message.contains("optionally with a form"),
                "{entry}: {error}"
            );
        }
        let twice =
            class_error("Class { #name : #A, #superclass : nil, #classVars : [ 'X', 'var X' ] }");
        assert!(
            twice.message.contains("#classVars names #X twice"),
            "{twice}"
        );
        let marked_instance_variable =
            class_error("Class { #name : #A, #superclass : nil, #instVars : [ 'var x' ] }");
        assert!(
            marked_instance_variable
                .message
                .contains("an instance variable is always mutable"),
            "{marked_instance_variable}"
        );
        let not_a_list = class_error("Class { #name : #A, #superclass : nil, #classVars : 3 }");
        assert!(
            not_a_list.message.contains("#classVars must be an array"),
            "{not_a_list}"
        );
        let not_a_name =
            class_error("Class { #name : #A, #superclass : nil, #classInstVars : [ 3 ] }");
        assert!(
            not_a_name
                .message
                .contains("#classInstVars must contain symbols or strings"),
            "{not_a_name}"
        );
    }

    #[test]
    fn reads_the_forms_and_their_rules_in_class_side_declarations() {
        // ADR-021 F.1 (D37 question 4): the form word before the name, an optional `:= rule`
        // after it — a block, a literal or a parenthesised expression —, in both lists.
        let text = r#"Class {
	#name : #Fixture,
	#superclass : #IdentityObject,
	#classVars : [
		'local Cache := [ Dictionary new ]',
		'dynamic Current := nil',
		'once Default := [ self new ]',
		'local Count',
		'once Settings',
		'local Zero := 0',
		'dynamic Mode := #strict',
		'local Table := (Dictionary new: 4)',
		'local Negative := -1',
		'local Shape := #(1 $] ''x'' (2 3))',
		'local Bytes := #[1 2 3]',
		'local Text := ''a ] b''',
		'once Sizes := [ { #[1 2] size. [ #[3] ] value } ]',
		#'once  Lazy := [ "a ] comment" self name ]' ],
	#classInstVars : [ 'local tally := [ 0 ]', 'dynamic mode', 'var hits', 'origin' ]
}
"#;
        let class = class(text);
        assert_eq!(
            class.class_vars,
            [
                "Cache", "Current", "Default", "Count", "Settings", "Zero", "Mode", "Table",
                "Negative", "Shape", "Bytes", "Text", "Sizes", "Lazy"
            ]
        );
        assert_eq!(class.class_inst_vars, ["tally", "mode", "hits", "origin"]);
        /// A declaration's name, form and rule (source, whether a block).
        type Summary<'t> = (&'t str, ClassSideForm, Option<(&'t str, bool)>);
        let summary: Vec<Summary<'_>> = class
            .class_side
            .iter()
            .map(|d| {
                (
                    d.name.as_str(),
                    d.form,
                    d.rule.as_ref().map(|r| (r.source.as_str(), r.is_block)),
                )
            })
            .collect();
        use ClassSideForm::*;
        assert_eq!(
            summary,
            [
                ("Cache", Local, Some(("[ Dictionary new ]", true))),
                ("Current", Dynamic, Some(("nil", false))),
                ("Default", Once, Some(("[ self new ]", true))),
                ("Count", Local, None),
                ("Settings", Once, None),
                ("Zero", Local, Some(("0", false))),
                ("Mode", Dynamic, Some(("#strict", false))),
                ("Table", Local, Some(("(Dictionary new: 4)", false))),
                ("Negative", Local, Some(("-1", false))),
                ("Shape", Local, Some(("#(1 $] 'x' (2 3))", false))),
                ("Bytes", Local, Some(("#[1 2 3]", false))),
                ("Text", Local, Some(("'a ] b'", false))),
                (
                    "Sizes",
                    Once,
                    Some(("[ { #[1 2] size. [ #[3] ] value } ]", true)),
                ),
                ("Lazy", Once, Some(("[ \"a ] comment\" self name ]", true))),
                ("tally", Local, Some(("[ 0 ]", true))),
                ("mode", Dynamic, None),
                ("hits", Var, None),
                ("origin", Constant, None),
            ]
        );
        // Spans: the marker, the name and the rule, in file offsets.
        let cache = &class.class_side[0];
        assert_eq!(cache.marker_span().unwrap().slice(text), "local ");
        assert_eq!(cache.name_span.slice(text), "Cache");
        assert_eq!(cache.rule_span.unwrap().slice(text), "[ Dictionary new ]");
        assert_eq!(
            cache.content.slice(text),
            "local Cache := [ Dictionary new ]"
        );
        let lazy = &class.class_side[13];
        assert_eq!(lazy.marker_span().unwrap().slice(text), "once  ");
        assert_eq!(
            lazy.rule_span.unwrap().slice(text),
            "[ \"a ] comment\" self name ]"
        );
        assert!(class.class_side[3].rule_span.is_none());
        assert_eq!(class.form_of("tally"), Some(Local));
        assert_eq!(class.form_of("origin"), Some(Constant));
        assert!(!class.declares_var("Cache") && class.declares_var("hits"));
        assert!(Local.has_facility() && Dynamic.has_facility() && Once.has_facility());
        assert!(!Var.has_facility() && !Constant.has_facility());
        assert_eq!(Local.facility_class(), Some("ProcessLocal"));
        assert_eq!(Dynamic.facility_class(), Some("DynamicBinding"));
        assert_eq!(Once.facility_class(), Some("WriteOnce"));
        assert_eq!(Once.symbol(), "once");
        assert_eq!(Constant.symbol(), "constant");
        assert_eq!(ClassSideForm::MARKERS, ["var", "local", "dynamic", "once"]);

        // What is refused, with the reader's position inside the entry.
        for (entry, problem) in [
            ("'Cache := [ 1 ]'", "a rule needs a form"),
            ("'var Hits := 0'", "a `var` variable takes no rule"),
            (
                "'dynamic Current := [ nil ]'",
                "is its default value, not a block",
            ),
            (
                "'once Default := 3'",
                "must be a block, evaluated in the reading process",
            ),
            (
                "'local Cache := Transcript'",
                "parenthesised expression, found \"Transcript\"",
            ),
            (
                "'local Cache := Transcript foo'",
                "write `(Transcript foo)`",
            ),
            ("'local Cache := [ 1'", "is not closed"),
            ("'local Cache := ( 1'", "is not closed"),
            ("'local Cache := #(1 2'", "is not closed"),
            (
                "'local Cache := [ 1 ] extra'",
                "declares more than one variable (Cache and extra)",
            ),
            ("'local Cache := 1 2'", "\"2\" is not a variable name"),
            (
                "'local Cache := ^ 1'",
                "must be a block, a literal or a parenthesised expression",
            ),
            ("'local Cache := ( 1. 2 )'", "malformed rule of Cache"),
            ("'local Cache := ''unterminated'", "malformed declaration"),
            ("'local Cache :='", "a rule is expected after `Cache :=`"),
            ("'local nil := 1'", "\"nil\" is not a variable name"),
        ] {
            let error = class_error(&format!(
                "Class {{ #name : #A, #superclass : nil, #classVars : [ {entry} ] }}"
            ));
            assert!(error.message.contains(problem), "{entry}: {error}");
            let form = "must be a variable name, optionally with a form";
            assert!(error.message.contains(form), "{entry}: {error}");
        }
        // The position points at the problem inside the entry: the rule of `Cache` here.
        let source =
            "Class {\n\t#name : #A,\n\t#superclass : nil,\n\t#classVars : [ 'Cache := [ 1 ]' ]\n}";
        let error = class_error(source);
        assert_eq!(error.line, 4, "{error}");
        assert_eq!(
            error.column,
            source.lines().nth(3).unwrap().find("[ 1 ]").unwrap() + 1,
            "{error}"
        );
        let form_on_an_instance_variable =
            class_error("Class { #name : #A, #superclass : nil, #instVars : [ 'local x' ] }");
        assert!(
            form_on_an_instance_variable
                .message
                .contains("an instance variable is always mutable and takes no rule"),
            "{form_on_an_instance_variable}"
        );
        let twice = class_error(
            "Class { #name : #A, #superclass : nil, #classVars : [ 'local X := [ 1 ]', 'once X := [ 2 ]' ] }",
        );
        assert!(
            twice.message.contains("#classVars names #X twice"),
            "{twice}"
        );
    }

    #[test]
    fn reads_the_classic_variable_name_string() {
        // ADR-014 §2, ADR-021 F.1: the classic definition message carries the markers and the
        // rules inside the string.
        let plain = |name: &str, form: ClassSideForm| DeclaredVariable {
            name: name.to_string(),
            form,
            rule: None,
        };
        let ruled =
            |name: &str, form: ClassSideForm, source: &str, is_block: bool| DeclaredVariable {
                name: name.to_string(),
                form,
                rule: Some(DeclaredRule {
                    source: source.to_string(),
                    is_block,
                }),
            };
        assert_eq!(
            parse_variable_names("Count var Armed").unwrap(),
            [
                plain("Count", ClassSideForm::Constant),
                plain("Armed", ClassSideForm::Var)
            ]
        );
        assert_eq!(
            parse_variable_names("  var a\n\tvar  b c var").unwrap(),
            [
                plain("a", ClassSideForm::Var),
                plain("b", ClassSideForm::Var),
                plain("c", ClassSideForm::Constant),
                plain("var", ClassSideForm::Constant)
            ]
        );
        assert_eq!(
            parse_variable_names("var var").unwrap(),
            [plain("var", ClassSideForm::Var)]
        );
        assert_eq!(
            parse_variable_names("local once").unwrap(),
            [plain("once", ClassSideForm::Local)]
        );
        assert_eq!(
            parse_variable_names(
                "Count local Cache := [ Dictionary new ] var Armed dynamic Current := nil once Default := [ self new ] local Zero := 0"
            )
            .unwrap(),
            [
                plain("Count", ClassSideForm::Constant),
                ruled("Cache", ClassSideForm::Local, "[ Dictionary new ]", true),
                plain("Armed", ClassSideForm::Var),
                ruled("Current", ClassSideForm::Dynamic, "nil", false),
                ruled("Default", ClassSideForm::Once, "[ self new ]", true),
                ruled("Zero", ClassSideForm::Local, "0", false),
            ]
        );
        assert!(parse_variable_names("var Armed").unwrap()[0].is_var());
        assert!(parse_variable_names("").unwrap().is_empty());
        assert_eq!(
            parse_variable_names("a 2b").unwrap_err(),
            "\"2b\" is not a variable name"
        );
        assert!(parse_variable_names("var nil").is_err());
        // A bare variable as a rule would be ambiguous here: `Transcript` the rule and `foo` the
        // next declaration, or the message `Transcript foo`? Refused; parenthesise it.
        let ambiguous = parse_variable_names("local Cache := Transcript foo").unwrap_err();
        assert!(
            ambiguous.contains("write `(Transcript foo)`"),
            "{ambiguous}"
        );
        assert!(
            parse_variable_names("Cache := [ 1 ]")
                .unwrap_err()
                .contains("a rule needs a form")
        );
        let entry = parse_class_side_entry(" var  x ").unwrap();
        assert_eq!(
            (
                entry.name.as_str(),
                entry.form,
                entry.name_offset,
                entry.rule_offset
            ),
            ("x", ClassSideForm::Var, 6, None)
        );
        let entry = parse_class_side_entry("x").unwrap();
        assert_eq!(
            (entry.name.as_str(), entry.form),
            ("x", ClassSideForm::Constant)
        );
        let entry = parse_class_side_entry("local x := [ 1 ]").unwrap();
        assert_eq!(entry.rule_offset, Some(11));
        assert_eq!(entry.rule.unwrap().source, "[ 1 ]");
        assert!(parse_class_side_entry("var x y").is_err());
        assert_eq!(parse_class_side_entry("über").unwrap().name, "über");
        assert_eq!(
            parse_class_side_entry("").unwrap_err().message,
            "the entry is empty"
        );
    }

    #[test]
    fn reads_the_class_variables_policy_of_a_package() {
        // ADR-014 §6: #immutable is the default, #classic treats every class-side variable as
        // declared `var`.
        let default = parse_package(Path::new("package.st"), "Package { #name : #P }").unwrap();
        assert_eq!(default.class_variables, ClassVariablesPolicy::Immutable);
        let classic = parse_package(
            Path::new("package.st"),
            "Package { #name : #P, #temporaries : #classic, #classVariables : #classic }",
        )
        .unwrap();
        assert_eq!(classic.class_variables, ClassVariablesPolicy::Classic);
        assert_eq!(classic.temporaries, TemporariesPolicy::Classic);
        assert!(classic.extra.is_empty(), "{:?}", classic.extra);
        let error = parse_package(
            Path::new("package.st"),
            "Package { #name : #P, #classVariables : #sealed }",
        )
        .unwrap_err();
        assert!(
            error
                .message
                .contains("#classVariables must be #immutable or #classic, found #sealed"),
            "{error}"
        );
        assert_eq!(ClassVariablesPolicy::Classic.symbol(), "classic");
        assert_eq!(ClassVariablesPolicy::Immutable.symbol(), "immutable");
        assert_eq!(
            ClassVariablesPolicy::from_symbol("immutable"),
            Some(ClassVariablesPolicy::Immutable)
        );
        assert_eq!(ClassVariablesPolicy::from_symbol("other"), None);
    }

    #[test]
    fn reads_the_temporaries_policy_of_a_package() {
        // ADR-012 §6: #immutable is the default, #classic the bridge for unconverted code.
        let default = parse_package(Path::new("package.st"), "Package { #name : #P }").unwrap();
        assert_eq!(default.temporaries, TemporariesPolicy::Immutable);
        let classic = parse_package(
            Path::new("package.st"),
            "Package { #name : #'Legacy-Thing', #requires : [ ], #temporaries : #classic }",
        )
        .unwrap();
        assert_eq!(classic.temporaries, TemporariesPolicy::Classic);
        assert!(classic.extra.is_empty(), "{:?}", classic.extra);
        let explicit = parse_package(
            Path::new("package.st"),
            "Package { #name : #P, #temporaries : 'immutable' }",
        )
        .unwrap();
        assert_eq!(explicit.temporaries, TemporariesPolicy::Immutable);
        let error = parse_package(
            Path::new("package.st"),
            "Package { #name : #P, #temporaries : #mutable }",
        )
        .unwrap_err();
        assert!(
            error
                .message
                .contains("#temporaries must be #immutable or #classic, found #mutable"),
            "{error}"
        );
        assert_eq!(TemporariesPolicy::Classic.symbol(), "classic");
        assert_eq!(
            TemporariesPolicy::from_symbol("immutable"),
            Some(TemporariesPolicy::Immutable)
        );
        assert_eq!(TemporariesPolicy::from_symbol("other"), None);
    }

    #[test]
    fn a_category_names_the_longest_package_there_is() {
        // The same table is `PackageCategoryTest`'s in the corpus.
        let packages = ["Shop", "Shop-Core", "Shop-Core-Tests", "Kernel-Objects"];
        let named = |category| extension_package(category, |name| packages.contains(&name));
        for (category, package) in [
            ("*Shop", Some("Shop")),
            ("*Shop-accessing", Some("Shop")),
            ("*Shop-Core", Some("Shop-Core")),
            ("*Shop-Core-accessing", Some("Shop-Core")),
            ("*Shop-Core-Tests-a-b", Some("Shop-Core-Tests")),
            ("*Shop-Cores", Some("Shop")),
            ("*Shop-", Some("Shop")),
            ("*Shops", None),
            ("*shop-core", None),
            ("*Nowhere-Shop", None),
            ("*", None),
            ("", None),
            ("accessing", None),
            ("Shop-Core", None),
        ] {
            assert_eq!(named(category), package, "{category:?}");
        }
    }

    #[test]
    fn reads_extensions_and_packages() {
        let extension = parse_extension(
            Path::new("Object.extension.st"),
            "Extension { #name : #Object }\n\n{ #category : #'*Kernel-Values' }\nObject >> isPoint [ ^ false ]\nObject class >> pointClass [ ^ Point ]\n",
        )
        .unwrap();
        assert_eq!(extension.class_name, "Object");
        assert_eq!(extension.methods.len(), 2);
        assert_eq!(
            extension.methods[0].category.as_deref(),
            Some("*Kernel-Values")
        );
        assert!(extension.methods[1].class_side);

        let package = parse_package(
            Path::new("package.st"),
            "\"Values of the kernel.\"\nPackage { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects', 'Kernel-Numbers' ], #globals : [ #Transcript ], #author : 'ts' }\n",
        )
        .unwrap();
        assert_eq!(package.name, "Kernel-Values");
        assert_eq!(package.requires, ["Kernel-Objects", "Kernel-Numbers"]);
        assert_eq!(
            package.globals,
            [GlobalDecl {
                name: "Transcript".into(),
                class_name: None
            }]
        );
        assert_eq!(package.comment.as_deref(), Some("Values of the kernel."));
        let with_classes = parse_package(
            Path::new("package.st"),
            "Package { #name : #System, #globals : { #Smalltalk : #SystemDictionary, #Transcript : 'TranscriptStream', #Later : nil } }",
        )
        .unwrap();
        assert_eq!(
            with_classes.globals,
            [
                GlobalDecl {
                    name: "Smalltalk".into(),
                    class_name: Some("SystemDictionary".into())
                },
                GlobalDecl {
                    name: "Transcript".into(),
                    class_name: Some("TranscriptStream".into())
                },
                GlobalDecl {
                    name: "Later".into(),
                    class_name: None
                },
            ]
        );
        let error = parse_package(
            Path::new("x"),
            "Package { #name : #P, #globals : { #G : 3 } }",
        )
        .unwrap_err();
        assert!(
            error
                .message
                .contains("#globals values must be class names or nil"),
            "{error}"
        );
        let error =
            parse_package(Path::new("x"), "Package { #name : #P, #globals : 'G' }").unwrap_err();
        assert!(
            error
                .message
                .contains("#globals must be an array of names or a dictionary"),
            "{error}"
        );
        assert_eq!(
            package.extra,
            [("author".to_string(), StonValue::String("ts".into()))]
        );
        let minimal = parse_package(Path::new("package.st"), "Package { #name : #Core }").unwrap();
        assert!(minimal.requires.is_empty() && minimal.comment.is_none());
        // The general entry point reports the kind.
        assert!(matches!(
            parse_file(Path::new("package.st"), "Package { #name : #Core }"),
            Ok(TonelFile::Package(_))
        ));
        assert!(matches!(
            parse_file(Path::new("x"), "Extension { #name : #Object }"),
            Ok(TonelFile::Extension(_))
        ));
        let err = parse_class(Path::new("x"), "Package { #name : #Core }").unwrap_err();
        assert_eq!(err.to_string(), "x: a Class header was expected");
        let err = parse_package(Path::new("x"), "Extension { #name : #Object }").unwrap_err();
        assert!(err.message.contains("Package header"));
        let err = parse_extension(Path::new("x"), "Package { #name : #Core }").unwrap_err();
        assert!(err.message.contains("Extension header"));
    }

    #[test]
    fn ston_subset() {
        let mut scanner = Scanner::new(
            Path::new("x"),
            " { #a : [ 1, -2, 'it''s', #'q s', #at:put:, nil, true, false, [ ], { } ], 'b' : #c }",
        );
        let value = scanner.ston_value().unwrap();
        assert_eq!(
            value,
            StonValue::Dictionary(vec![
                (
                    StonValue::Symbol("a".into()),
                    StonValue::Array(vec![
                        StonValue::Integer(1),
                        StonValue::Integer(-2),
                        StonValue::String("it's".into()),
                        StonValue::Symbol("q s".into()),
                        StonValue::Symbol("at:put:".into()),
                        StonValue::Nil,
                        StonValue::True,
                        StonValue::False,
                        StonValue::Array(vec![]),
                        StonValue::Dictionary(vec![]),
                    ])
                ),
                (StonValue::String("b".into()), StonValue::Symbol("c".into())),
            ])
        );
        assert_eq!(value.get("b"), Some(&StonValue::Symbol("c".into())));
        assert_eq!(value.get("zzz"), None);
        assert_eq!(StonValue::Nil.get("a"), None);
        assert_eq!(StonValue::Symbol("s".into()).as_name(), Some("s"));
        assert_eq!(StonValue::Integer(1).as_name(), None);
        for bad in [
            "{ #a : }",
            "{ #a }",
            "{ 1 : 2 }",
            "[ 1 2 ]",
            "{ #a : foo }",
            "{ #a : # }",
            "{ #a : 99999999999999999999 }",
            "{ #a : 'unterminated }",
            "{ #a : #'unterminated }",
            "{ #a : [ 1, ",
            "{ #a : 1",
            "{ #a : @ }",
            "",
        ] {
            let mut scanner = Scanner::new(Path::new("x"), bad);
            assert!(scanner.ston_dictionary().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn header_errors_name_file_line_and_column() {
        let cases: [(&str, &str); 29] = [
            ("Class { #superclass : nil }", "missing header key #name"),
            ("Class { #name : #A }", "missing header key #superclass"),
            (
                "Class { #name : 1, #superclass : nil }",
                "#name must be a symbol or string",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #weird }",
                "#kind must be",
            ),
            (
                "Class { #name : #A, #superclass : nil, #type : #odd }",
                "unknown instance #type",
            ),
            (
                "Class { #name : #A, #superclass : nil, #fields : [ #x ] }",
                "only allowed with #kind",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #instVars : [ 'x' ] }",
                "declares #fields, not #instVars",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #type : #weak }",
                "a value class cannot have the #type weak",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x, #x ] }",
                "#fields names #x twice",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #equalityKey : [ #y ] }",
                "#equalityKey entry #y is not a declared field",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #equalityKey : [ #x, #x ] }",
                "#equalityKey names #x twice",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #constraints : { #y : #number } }",
                "#constraints entry #y is not a declared field",
            ),
            (
                "Class { #name : #A, #superclass : nil, #kind : #value, #fields : [ #x ], #constraints : { #x : 1 } }",
                "#constraints values must be symbols",
            ),
            (
                "Class { #name : #A, #superclass : nil, #instVars : [ 'a', 'a' ] }",
                "#instVars names #a twice",
            ),
            (
                "Class { #name : #A, #superclass : nil, #instVars : 'a' }",
                "#instVars must be an array of names",
            ),
            (
                "Class { #name : #A, #superclass : nil, #instVars : [ 1 ] }",
                "#instVars must contain symbols or strings",
            ),
            (
                "Class { #name : #A, #superclass : nil, #name : #B }",
                "header key #name is given twice",
            ),
            (
                "\"c\" Class { #name : #A, #superclass : nil, #comment : 'c' }",
                "given both before the header and as #comment",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : { #delivery : #typed } }",
                "missing header key #tag",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #causalLimit : -1 } }",
                "#causalLimit must be a non-negative integer",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : 5 }",
                "#escapeSchema must be a dictionary",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #causalLimit : #x } }",
                "#causalLimit must be an integer",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #resumption : 3 } }",
                "#resumption must be a symbol or string",
            ),
            (
                "Class { #name : #A, #superclass : nil, #escapeSchema : { #tag : #T, #summary : { #code : 3 } } }",
                "#summary values must be symbols",
            ),
            (
                "Class { #name : #A, #superclass : nil, #exportProjection : 3 }",
                "#exportProjection must be a dictionary",
            ),
            (
                "Class { #name : #A, #superclass : nil, #exportProjection : { #limits : { } } }",
                "missing #fields in #exportProjection",
            ),
            (
                "Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { #a : 3 } } }",
                "#fields values must be symbols",
            ),
            (
                "Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { }, #limits : { #depth : #deep } } }",
                "#limits values must be integers",
            ),
            (
                "Class { #name : #A, #superclass : nil, #exportProjection : { #fields : { }, #limits : [ 1 ] } }",
                "#limits must be a dictionary",
            ),
        ];
        for (text, expected) in cases {
            let error = class_error(text);
            assert!(
                error.message.contains(expected),
                "{text}\n  got: {}\n  expected: {expected}",
                error.message
            );
            assert_eq!(error.line, 1, "{text}");
            assert!(error.column >= 1, "{text}");
            assert_eq!(error.path, path());
        }
        let error = class_error("\n\n  Trait { #name : #T }");
        assert_eq!((error.line, error.column), (3, 3));
        assert!(
            error
                .message
                .contains("'Package', 'Class' or 'Extension' expected, found \"Trait\"")
        );
        assert_eq!(
            error.to_string(),
            "Test.class.st:3:3: 'Package', 'Class' or 'Extension' expected, found \"Trait\""
        );
        let error = class_error("\"unterminated comment");
        assert!(error.message.contains("unterminated comment"));
        let error = class_error("Class");
        assert!(error.message.contains("'{' expected"));
        let error = class_error("Class 5");
        assert!(error.message.contains("'{' expected, found \"5\""));
        let error = class_error("Package { #name : #P } Object >> foo [ ]");
        assert!(
            error
                .message
                .contains("unexpected text after the package header")
        );
        let error = class_error("Package { #name : #P, #requires : [ #P ] }");
        assert!(error.message.contains("requires itself"));
        let error = class_error("Extension { #name : #O, #category : #x }");
        assert!(error.message.contains("unknown header key #category"));
        let error = class_error("Extension { }");
        assert!(error.message.contains("missing header key #name"));
    }

    #[test]
    fn a_body_that_does_not_end_names_the_definition_that_opened_it() {
        // Slice WS-MC5: 0.7.0's Tonel writer split a source beginning with a comment after its
        // first two words, so the definition line held the comment's `[` and the scan of that
        // body gave up in a later method; the error names the definition at fault.
        let text = "Class { #name : #A, #superclass : nil }\n\n\
                    A >> \"Edited in [\n\tthe browser.\"\nbid: aName\n\t^ 'Bye, ' , aName\n]\n\n\
                    A >> bidAll: aCollection [\n\t\"Each name's farewell.\"\n\t^ aCollection\n]\n";
        let error = class_error(text);
        assert!(
            error.message.contains("unterminated string in method body")
                && error
                    .message
                    .contains("in the body of the method defined at line 3 (`A >> \"Edited in [`)"),
            "{error}"
        );
        assert_eq!(error.line, 10, "{error}");
        let error =
            class_error("Class { #name : #A, #superclass : nil }\nA >> at: i\n\tput: v [ ^ 'v ]");
        assert!(
            error
                .message
                .contains("in the body of the method defined at line 2 (`A >> at: i …`)"),
            "{error}"
        );
    }

    #[test]
    fn method_errors_name_file_line_and_column() {
        let prefix = "Class { #name : #A, #superclass : nil }\n";
        let cases: [(&str, &str, usize); 10] = [
            (
                "B >> foo [ ^ 1 ]",
                "method defined for B in the file of A",
                2,
            ),
            (
                "A >> foo [ ^ 1 ]\nA >> foo [ ^ 2 ]",
                "A >> foo is defined twice",
                3,
            ),
            (
                "A class >> foo [ ^ 1 ]\n\nA class >> foo [ ^ 2 ]",
                "A class >> foo is defined twice",
                4,
            ),
            ("A >> foo [ ^ 1 ", "unterminated method body", 2),
            (
                "A >> foo [ ^ 'oops ]",
                "unterminated string in method body",
                2,
            ),
            (
                "A >> foo [ ^ #( 1 ]",
                "unterminated literal array in method body",
                2,
            ),
            (
                "A >> foo [ \"oops ]",
                "unterminated comment in method body",
                2,
            ),
            ("A >> foo ^ 1", "'[' expected after the method pattern", 2),
            ("A >> [ ^ 1 ]", "method pattern expected before '['", 2),
            ("A foo [ ^ 1 ]", "'>>' expected after the class name", 2),
        ];
        for (text, expected, line) in cases {
            let error = class_error(&format!("{prefix}{text}"));
            assert!(
                error.message.contains(expected),
                "{text}\n  got: {}\n  expected: {expected}",
                error.message
            );
            assert_eq!(error.line, line, "{text}: {error}");
        }
        // A syntax error inside a body is reported at its position in the file: the
        // missing operand is noticed at the end of the body, where the `]` is.
        let error = class_error(&format!("{prefix}\nA >> foo [\n\t^ 1 +\n]"));
        assert_eq!((error.line, error.column), (5, 1), "{error}");
        assert!(error.message.contains("expression expected"), "{error}");
        let error = class_error(&format!("{prefix}\nA >> foo [\n\t^ 1 + ) ]"));
        assert_eq!((error.line, error.column), (4, 8), "{error}");
        // Metadata that is not a dictionary of names.
        let error = class_error(&format!("{prefix}{{ #category : 5 }}\nA >> foo [ ]"));
        assert!(
            error
                .message
                .contains("#category must be a symbol or string")
        );
        // A stray `{` with no method.
        let error = class_error(&format!("{prefix}{{ #category : #x }}"));
        assert!(
            error
                .message
                .contains("class name of a method definition expected, found end of file")
        );
    }

    #[test]
    fn bracket_matcher_respects_all_lexical_forms() {
        let body = "A >> foo [ ^ { $]. $[. $'. $\". '[['. '''['. #']'. #'[\"'. \"]\". \"'\". #( ] [ #[ 1 ] #( ] ) foo:bar: ) . #[ 1 2 ] . [ :x | x ] }\n]\nA >> bar [ ^ 2 ]";
        let parsed = class(&format!(
            "Class {{ #name : #A, #superclass : nil }}\n{body}"
        ));
        assert_eq!(parsed.methods.len(), 2);
        assert_eq!(parsed.methods[0].selector, "foo");
        assert_eq!(parsed.methods[1].selector, "bar");
        // A character literal at the end of the file does not panic.
        assert!(
            class_error("Class { #name : #A, #superclass : nil }\nA >> foo [ $")
                .message
                .contains("unterminated")
        );
        // Comments between methods are skipped.
        let parsed = class(
            "Class { #name : #A, #superclass : nil }\n\"between\"\nA >> foo [ ]\n\"after\"\n",
        );
        assert_eq!(parsed.methods.len(), 1);
    }

    #[test]
    fn random_input_never_panics() {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let alphabet: &[u8] = b"Class{}#:,'\"[]()$ >>name superclass nil\n\t1aA";
        for _ in 0..3_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 64) as usize;
            let bytes: Vec<u8> = (0..len)
                .map(|i| {
                    let r = state.rotate_left((i % 61) as u32);
                    alphabet[(r % alphabet.len() as u64) as usize]
                })
                .collect();
            let text = String::from_utf8_lossy(&bytes);
            let _ = parse_file(Path::new("r"), &text);
            let _ = parse_file(
                Path::new("r"),
                &format!("Class {{ #name : #A, #superclass : nil }}\nA >> foo [ {text} ]"),
            );
        }
        // Non-ASCII text in every position.
        let _ = parse_file(
            Path::new("r"),
            "\"é\" Class { #name : #'é', #superclass : nil }\né >> foo [ $é ]",
        );
        let _ = parse_file(
            Path::new("r"),
            "Class { #name : #A, #superclass : nil }\nA >> foo [ \"é",
        );
        let _ = parse_file(
            Path::new("r"),
            "Class { #name : #A, #superclass : nil }\nA >> foo [ 'é",
        );
    }

    // ----- directories -----

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Self(mt_scratch::directory(&format!(
                "mt-syntax-tonel-{label}-{n}"
            )))
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// Slice WS-MC4: a file saved with a UTF-8 byte-order mark, and with CRLF line ends, as a
    /// Windows editor may save it, reads as the same file without them.
    #[test]
    fn a_byte_order_mark_is_no_part_of_a_file() {
        let plain = TempDir::new("bom-plain");
        write_corpus(&plain);
        let marked = TempDir::new("bom-marked");
        write_corpus(&marked);
        marked.write("Kernel-Values/Point.class.st", &format!("\u{feff}{POINT}"));
        marked.write(
            "Kernel-Values/package.st",
            "\u{feff}Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }\r\n",
        );
        let read = |dir: &TempDir| {
            let package = read_package(&dir.0.join("Kernel-Values")).unwrap();
            let point = package
                .classes
                .iter()
                .find(|class| class.name == "Point")
                .unwrap();
            (
                package.requires.clone(),
                point.methods.len(),
                point.comment.clone(),
            )
        };
        assert_eq!(read(&marked), read(&plain));
    }

    fn write_corpus(dir: &TempDir) {
        dir.write(
            "Kernel-Values/package.st",
            "Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }",
        );
        dir.write("Kernel-Values/Point.class.st", POINT);
        dir.write(
            "Kernel-Values/Object.extension.st",
            "Extension { #name : #Object }\nObject >> isPoint [ ^ false ]",
        );
        dir.write("Kernel-Values/README.md", "ignored");
        dir.write(
            "Kernel-Objects/package.st",
            "\"The root package.\"\nPackage { #name : #'Kernel-Objects' }",
        );
        dir.write(
            "Kernel-Objects/Object.class.st",
            "Class { #name : #Object, #superclass : nil }\nObject >> yourself [ ^ self ]",
        );
        dir.write(
            "Kernel-Objects/ValueObject.class.st",
            "Class { #name : #ValueObject, #superclass : #Object, #kind : #abstract }",
        );
        dir.write(
            "Web-Tools/package.st",
            "Package { #name : #'Web-Tools', #requires : [ #'Kernel-Values', #'Kernel-Objects' ] }",
        );
        dir.write("not-a-package/notes.txt", "ignored directory");
    }

    #[test]
    fn reads_packages_and_orders_a_corpus() {
        let dir = TempDir::new("corpus");
        write_corpus(&dir);
        let package = read_package(&dir.0.join("Kernel-Values")).unwrap();
        assert_eq!(package.name, "Kernel-Values");
        assert_eq!(package.requires, ["Kernel-Objects"]);
        assert_eq!(package.classes.len(), 1);
        assert_eq!(package.extensions.len(), 1);
        assert_eq!(package.method_count(), 5);
        assert_eq!(package.dir, dir.0.join("Kernel-Values"));
        assert!(package.manifest_source.starts_with("Package {"));
        assert_eq!(package.classes[0].source, POINT);
        assert!(package.extensions[0].source.starts_with("Extension {"));

        let corpus = read_corpus(&dir.0).unwrap();
        let names: Vec<&str> = corpus.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Kernel-Objects", "Kernel-Values", "Web-Tools"]);
        assert_eq!(corpus[0].comment.as_deref(), Some("The root package."));
        assert_eq!(corpus[0].classes.len(), 2);
        assert_eq!(corpus[0].classes[0].name, "Object");
        assert_eq!(corpus[0].classes[1].name, "ValueObject");

        // Errors.
        let error = read_package(&dir.0.join("not-a-package")).unwrap_err();
        assert!(error.message.contains("package.st is missing"));
        assert_eq!(error.line, 0);
        assert!(
            error
                .to_string()
                .ends_with("not a package directory: package.st is missing")
        );
        let error = read_package(&dir.0.join("does-not-exist")).unwrap_err();
        assert!(error.message.contains("package.st is missing"));

        dir.write(
            "Kernel-Values/Wrong.class.st",
            "Class { #name : #Right, #superclass : nil }",
        );
        let error = read_package(&dir.0.join("Kernel-Values")).unwrap_err();
        assert!(
            error
                .message
                .contains("file name does not match the class name Right")
        );
        assert!(
            !error.message.contains("capitals"),
            "another name: {}",
            error.message
        );
        // What a new class ORDER left where the disk took its file for Order's.
        for (file, text, expected) in [
            (
                "Order.class.st",
                "Class { #name : #ORDER, #superclass : nil }",
                "file name does not match the class name ORDER. The two differ in capitals alone, and on a Mac and on Windows that is one file: if there was a class Order, an earlier version has written ORDER over it.",
            ),
            (
                "Order.extension.st",
                "Extension { #name : #ORDER }",
                "If there was none, name the file ORDER.extension.st",
            ),
        ] {
            let path = format!("Capitals/{file}");
            dir.write("Capitals/package.st", "Package { #name : #Capitals }");
            dir.write(&path, text);
            let error = read_package(&dir.0.join("Capitals")).unwrap_err();
            assert!(error.message.contains(expected), "{}", error.message);
            std::fs::remove_file(dir.0.join(path)).unwrap();
        }
        std::fs::remove_file(dir.0.join("Kernel-Values/Wrong.class.st")).unwrap();

        dir.write(
            "Kernel-Values/Wrong.extension.st",
            "Extension { #name : #Object }",
        );
        let error = read_package(&dir.0.join("Kernel-Values")).unwrap_err();
        assert!(
            error
                .message
                .contains("file name does not match the extended class name Object")
        );
        std::fs::remove_file(dir.0.join("Kernel-Values/Wrong.extension.st")).unwrap();

        dir.write(
            "Kernel-Values/Odd.st",
            "Class { #name : #Odd, #superclass : nil }",
        );
        let error = read_package(&dir.0.join("Kernel-Values")).unwrap_err();
        assert!(error.message.contains("unsupported Tonel file"));
        std::fs::remove_file(dir.0.join("Kernel-Values/Odd.st")).unwrap();

        // The runtime layout is the kernel's root package's alone to name.
        dir.write(
            "Kernel-Values/runtime-layout.st",
            "RuntimeLayout { #version : 16 }",
        );
        let error = read_package(&dir.0.join("Kernel-Values")).unwrap_err();
        assert!(error.message.contains("unsupported Tonel file"));
        std::fs::remove_file(dir.0.join("Kernel-Values/runtime-layout.st")).unwrap();

        dir.write(
            "Kernel-Values/Point.extension.st",
            "Extension { #name : #Point }\nPoint >> z [ ^ 0 ]",
        );
        let package = read_package(&dir.0.join("Kernel-Values")).unwrap();
        assert_eq!(package.extensions.len(), 2);

        dir.write(
            "Broken/package.st",
            "Package { #name : #Broken, #requires : [ #Missing ] }",
        );
        let error = read_corpus(&dir.0).unwrap_err();
        assert!(
            error
                .message
                .contains("requires Missing, which is not in the corpus")
        );
        dir.write(
            "Broken/package.st",
            "Package { #name : #Broken, #requires : [ #Cyclic ] }",
        );
        dir.write(
            "Cyclic/package.st",
            "Package { #name : #Cyclic, #requires : [ #Broken ] }",
        );
        let error = read_corpus(&dir.0).unwrap_err();
        assert!(
            error.message.contains("form a cycle among Broken, Cyclic"),
            "{error}"
        );
        dir.write("Cyclic/package.st", "Package { #name : #Broken }");
        let error = read_corpus(&dir.0).unwrap_err();
        assert!(
            error.message.contains("package Broken is defined twice"),
            "{error}"
        );
        dir.write("Cyclic/package.st", "Package { #name : #Cyclic ");
        let error = read_corpus(&dir.0).unwrap_err();
        assert!(error.path.ends_with("Cyclic/package.st"));
        assert_eq!(error.line, 1);
    }

    /// ADR-035 B.3 (slice WS-AP1): several roots are ordered together by their requirements, the
    /// earlier root's packages first among those ready, so that one root keeps its own order as
    /// a prefix; a name two roots define is an error naming both.
    #[test]
    fn several_roots_are_ordered_together_the_first_one_first() {
        let kernel = TempDir::new("roots-kernel");
        write_corpus(&kernel);
        let alone: Vec<String> = read_corpus(&kernel.0)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        let application = TempDir::new("roots-application");
        application.write(
            "Apps/package.st",
            "Package { #name : #Apps, #requires : [ #'Kernel-Objects' ] }",
        );
        application.write(
            "Apps/Object.extension.st",
            "Extension { #name : #Object }\nObject >> isApp [ ^ false ]",
        );
        application.write(
            "Apps-Tests/package.st",
            "Package { #name : #'Apps-Tests', #requires : [ #Apps ] }",
        );
        let both: Vec<String> = read_roots(&[&kernel.0, &application.0])
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        // Alone, by name among the ready ones, `Apps` (which requires only `Kernel-Objects`)
        // would come before `Kernel-Values`; the root decides first.
        let mut expected = alone.clone();
        expected.extend(["Apps".to_string(), "Apps-Tests".to_string()]);
        assert_eq!(both, expected);
        assert_eq!(
            read_roots(&[&kernel.0]).unwrap(),
            read_corpus(&kernel.0).unwrap()
        );
        assert_eq!(
            package_names(&application.0).unwrap(),
            vec!["Apps".to_string(), "Apps-Tests".to_string()]
        );
        // The application's packages ordered by name alone would differ.
        let flat = order_by_requirements(read_roots(&[&kernel.0, &application.0]).unwrap())
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect::<Vec<_>>();
        assert_ne!(
            flat, expected,
            "the case must tell the root order from the name order"
        );

        application.write("Clash/package.st", "Package { #name : #'Kernel-Values' }");
        let error = read_roots(&[&kernel.0, &application.0]).unwrap_err();
        assert!(
            error
                .message
                .contains("package Kernel-Values is defined twice: in two sources roots"),
            "{error}"
        );
        std::fs::remove_dir_all(application.0.join("Clash")).unwrap();
        application.write(
            "Apps-Tests/package.st",
            "Package { #name : #'Apps-Tests', #requires : [ #Missing ] }",
        );
        let error = read_roots(&[&kernel.0, &application.0]).unwrap_err();
        assert!(
            error
                .message
                .contains("requires Missing, which is not in the corpus")
        );
    }

    /// D273: `#run` of a `project.st`, the place of each part of it in the file, its refusals, and the
    /// file with the line put into it.
    #[test]
    fn reads_what_a_project_runs() {
        let path = Path::new("project.st");
        let read = |run: &str| {
            let text = format!("\"Übungen.\"\nProject {{\n\t#name : 'S',\n\t#run : {run}\n}}\n");
            parse_project(path, &text)
        };
        let good = |run: &str| read(run).unwrap().run.unwrap().unwrap();
        let plain = good("'Account demo'");
        assert_eq!(plain.source, "Account demo");
        assert_eq!((plain.position(0), plain.position(8)), ((4, 10), (4, 18)));
        // A quote stands twice in the file, a letter of two bytes is one column, and the expression may have
        // lines of its own.
        let source = "'Transcript show: ''Über''. Zork new.\n\tYork new'";
        let long = good(source);
        assert_eq!(
            long.source,
            "Transcript show: 'Über'. Zork new.\n\tYork new"
        );
        let at = |name: &str| long.position(long.source.find(name).unwrap());
        assert_eq!(
            (at("Über"), at("Zork"), at("York")),
            ((4, 29), (4, 37), (5, 2))
        );
        // The same places from the lines and columns of the expression, in a message too.
        assert_eq!((long.place(1, 26), long.place(2, 2)), ((4, 37), (5, 2)));
        assert_eq!(
            long.with_places(
                "the block opened at line 1, column 26 on a line 3, and line 2, column 2"
            ),
            "the block opened at line 4, column 37 on a line 3, and line 5, column 2"
        );
        assert_eq!(read("nil").unwrap().run, None);
        // A wrong value has its place, and the rest of the header holds.
        for (run, expected) in [
            ("#demo", "#run must be a string with the expression"),
            ("3", "#run must be a string with the expression"),
            ("[ 'a' ]", "#run must be a string with the expression"),
            ("'  '", "#run is empty"),
            ("''", "#run is empty"),
        ] {
            let header = read(run).unwrap();
            assert_eq!(header.name, "S");
            let error = header.run.unwrap().unwrap_err();
            assert!(error.message.contains(expected), "{run}: {error}");
            assert_eq!((error.line, error.column), (4, 9), "{run}: {error}");
        }
        // A quote that stands there once ends the string: what is meant is shown where it can be told.
        for (run, place, line) in [
            (
                "'Transcript show: 'hi''",
                27,
                ": #run : 'Transcript show: ''hi'''",
            ),
            (
                "'Shop at: ''a'' put: 'b'',\n\t#sources : 'src'",
                30,
                ": #run : 'Shop at: ''a'' put: ''b'''",
            ),
            ("'Transcript show: 'hi'", 27, ""),
            ("'3' 4", 11, ""),
        ] {
            let error = read(run).unwrap_err();
            assert_eq!(
                error.message,
                format!(
                    "the string of #run ends here: write a quote inside the expression twice{line}"
                )
            );
            assert_eq!((error.line, error.column), (4, place), "{run}");
        }
        // Any other fault of the header stays what it is.
        let other = parse_project(path, "Project { #name : 'S' 3, #run : 'a 'b'' }").unwrap_err();
        assert!(other.message.contains("',' or '}'"), "{other}");

        for text in [
            "\"A }.\"\nProject {\n\t#name : 'S',\n\t#sources : 'st'\n}\n",
            "Project { #name : 'S' }",
        ] {
            let with = with_run(path, text, "Transcript show: 'it''s'").unwrap();
            let header = parse_project(path, &with).unwrap();
            let run = header.run.unwrap().unwrap();
            assert_eq!(run.source, "Transcript show: 'it''s'");
            assert_eq!(header.sources, parse_project(path, text).unwrap().sources);
            assert!(with.contains(",\n\t#run : '"), "{with}");
        }
        // `#run : nil` is none, and the line would be there twice.
        let none = "Project { #name : 'S', #run : nil }";
        assert!(with_run(path, none, "3 + 4").is_err());
    }

    /// ADR-035 B.2 (slice WS-AP1): `project.st`'s header, its default sources root and its
    /// refusals.
    #[test]
    fn reads_a_project_file() {
        let path = Path::new("project.st");
        let header = parse_project(
            path,
            "\"Points and their kin.\"\nProject {\n\t#name : 'Shapes',\n\t#sources : 'src',\n\t#start : 'later'\n}\n",
        )
        .unwrap();
        assert_eq!(header.name, "Shapes");
        assert_eq!(header.sources, "src");
        assert_eq!(header.comment.as_deref(), Some("Points and their kin."));
        assert_eq!(header.run, None);
        assert_eq!(header.extra.len(), 1);
        assert_eq!(header.extra[0].0, "start");
        let header =
            parse_project(path, "Project { #name : #'Shape-Kit', #comment : 'Kit.' }").unwrap();
        assert_eq!(header.sources, DEFAULT_PROJECT_SOURCES);
        assert_eq!(header.comment.as_deref(), Some("Kit."));
        assert_eq!(
            parse_project(path, "Project { #name : 'S', #sources : 'source/st' }")
                .unwrap()
                .sources,
            "source/st"
        );
        for (text, expected) in [
            ("Project { #sources : 'src' }", "missing header key #name"),
            ("Project { #name : '../x' }", "is not a project name"),
            ("Project { #name : '.hidden' }", "is not a project name"),
            ("Project { #name : 'a/b' }", "is not a project name"),
            (
                "Project { #name : 'S', #sources : '../src' }",
                "must be a relative path",
            ),
            (
                "Project { #name : 'S', #sources : '/abs' }",
                "must be a relative path",
            ),
            (
                "Project { #name : 'S', #sources : 'C:src' }",
                "must be a relative path",
            ),
            (
                "Project { #name : 'S', #sources : 'a\\b' }",
                "must be a relative path",
            ),
            (
                "Project { #name : 'S', #sources : '.' }",
                "must be a relative path",
            ),
            (
                "Project { #name : 'S', #sources : 3 }",
                "must be a symbol or string",
            ),
            ("Package { #name : 'S' }", "'Project' expected"),
            (
                "Project { #name : 'S' } Package",
                "unexpected text after the project header",
            ),
            (
                "\"a\" Project { #name : 'S', #comment : 'b' }",
                "the comment is given both",
            ),
        ] {
            let error = parse_project(path, text).unwrap_err();
            assert!(error.message.contains(expected), "{text}: {error}");
            assert!(error.line > 0, "{text}: {error}");
        }

        let dir = TempDir::new("project");
        let error = read_project(&dir.0).unwrap_err();
        assert!(error.message.contains("project.st is missing"), "{error}");
        dir.write("project.st", "Project { #name : 'Shapes' }");
        let error = read_project(&dir.0).unwrap_err();
        assert!(
            error
                .message
                .contains("the sources root src is not a directory"),
            "{error}"
        );
        dir.write("src/Shapes/package.st", "Package { #name : #Shapes }");
        let project = read_project(&dir.0).unwrap();
        assert_eq!(project.name(), "Shapes");
        assert_eq!(project.sources_root(), dir.0.join("src"));
        assert_eq!(
            project.image_path(),
            dir.0.join("build").join("Shapes.mtimage")
        );
        // Windows device names and a final dot name no file there (the review's n6).
        for name in ["CON", "lpt1.app", "Nul", "S.", "aux"] {
            let text = format!("Project {{ #name : '{name}' }}");
            let error = parse_project(path, &text).unwrap_err();
            assert!(
                error.message.contains("is not a project name"),
                "{name}: {error}"
            );
        }
        for name in ["CONSOLE", "COM0", "Com10", "Nuller"] {
            let text = format!("Project {{ #name : '{name}' }}");
            assert!(parse_project(path, &text).is_ok(), "{name}");
        }
        // A symbolic link out of the project is refused (the review's m3).
        #[cfg(unix)]
        {
            let outside = TempDir::new("project-outside");
            outside.write("Shapes/package.st", "Package { #name : #Shapes }");
            let linked = TempDir::new("project-linked");
            linked.write("project.st", "Project { #name : 'Shapes' }");
            std::os::unix::fs::symlink(&outside.0, linked.0.join("src")).unwrap();
            let error = read_project(&linked.0).unwrap_err();
            assert!(
                error.message.contains("outside the project's directory"),
                "{error}"
            );
        }
    }

    /// Reads the repository corpus when it has packages; prints counts.
    #[test]
    fn reads_the_repository_corpus_when_present() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        if !root.is_dir() {
            println!("skipped: {} is not a directory", root.display());
            return;
        }
        // Acceptance: the whole corpus reads (the corpus is the fixed side).
        let packages = read_corpus(&root).unwrap_or_else(|error| panic!("{error}"));
        if packages.is_empty() {
            println!("skipped: no packages under {}", root.display());
            return;
        }
        let classes: usize = packages.iter().map(|p| p.classes.len()).sum();
        let extensions: usize = packages.iter().map(|p| p.extensions.len()).sum();
        let methods: usize = packages.iter().map(TonelPackage::method_count).sum();
        println!(
            "{}: {} packages, {classes} classes, {extensions} extensions, {methods} methods",
            root.display(),
            packages.len()
        );
        for package in &packages {
            println!("  {} requires {:?}", package.name, package.requires);
        }
    }

    /// Arrays and dictionaries of a header nest to a bound of their own, on any stack.
    #[test]
    fn a_header_nests_to_its_bound() {
        let class = |levels: usize| {
            // The header itself is the first level.
            let value = format!("{}{}", "[".repeat(levels - 1), "]".repeat(levels - 1));
            format!(
                "Class {{ #name : #Foo, #superclass : #Object, #category : 'T', #x : {value} }}"
            )
        };
        let most = MOST_HEADER_LEVELS as usize;
        let small = std::thread::Builder::new().stack_size(512 << 10);
        let done = small.spawn(move || {
            let path = Path::new("Foo.class.st");
            assert_eq!(super::parse_class(path, &class(most)).unwrap().name, "Foo");
            for levels in [most + 1, 100_000] {
                let error = super::parse_class(path, &class(levels)).unwrap_err();
                assert_eq!(
                    error.message,
                    "nested too deep: more than 256 levels in a header"
                );
            }
        });
        done.unwrap().join().unwrap();
    }

    /// A deep method and a deep rule in a file are read on any stack, and dropped on it.
    #[test]
    fn a_file_with_deep_sources_is_read_on_any_stack() {
        let nested = |levels: usize| format!("{}1{}", "(".repeat(levels), " + 1)".repeat(levels));
        let small = std::thread::Builder::new().stack_size(512 << 10);
        let done = small.spawn(move || {
            let text = format!(
                "Class {{ #name : #Foo, #superclass : #Object, #category : 'T', #classVars : [ 'dynamic Deep := {}' ] }}\n\n{{ #category : #a }}\nFoo >> deep [\n\t^ {}\n]\n",
                nested(10_000),
                nested(20_000)
            );
            let class = super::parse_class(Path::new("Foo.class.st"), &text).unwrap();
            assert_eq!(class.methods[0].node.levels, 20_001);
            let text = text.replacen("+ 1)", "+ )", 1);
            assert!(super::parse_class(Path::new("Foo.class.st"), &text).is_err());
        });
        done.unwrap().join().unwrap();
    }
}
