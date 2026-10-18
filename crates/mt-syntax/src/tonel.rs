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
//! - `Class` keys: `#name` and `#superclass` (required; `nil` for the root), `#category`,
//!   `#kind` (`#identity` — the default —, `#value` or `#abstract`), `#type` (an instance
//!   shape: `#normal`, `#variable`, `#bytes` (also written `#variableByte`), `#words` (also
//!   `#variableWord`), `#weak`, `#immediate`, `#ephemeron` or `#compiledMethod`; default
//!   `#normal`), `#instVars`, `#classVars`, `#classInstVars`
//!   (identity classes; an entry of the two class-side lists is a name or the contextual
//!   marker `var` and a name, `'var Armed'`, ADR-014 §2, read into [`ClassDef::class_side`]
//!   with its file position), `#fields`, `#equalityKey` (default: all fields), `#constraints`
//!   (a dictionary field → constraint symbol; the corpus vocabulary is `#number`,
//!   `#integer`, `#text`, `#value`, `#identity`), `#domain` (a privileged equality domain
//!   whose descriptor comes from the runtime: `#numeric`, `#text`, `#symbol`, `#bytes` or
//!   `#character`; `#fields` then names only the compiler-visible slots) for value classes,
//!   `#escapeSchema` (exception classes), `#exportProjection` (any class: `{ #fields : { … },
//!   #limits : { … } }`, ADR-016 §3, read into [`ExportProjectionDecl`]) and `#comment`. Every
//!   name list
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

use crate::ast::MethodNode;
use crate::{ParseError, Span, parse_method};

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

/// One entry of `#classVars` or `#classInstVars` (ADR-014 §2): a name, optionally preceded by
/// the contextual marker `var` exactly as in a temporaries bar (`| var y |`, ADR-012):
/// `#classVars : [ 'Count', 'var Armed' ]`. A name cannot contain a space, so the entry is
/// unambiguous; `'var'` alone declares a variable named `var`. Without the marker the variable
/// is a constant: bound by the class-side `initialize` and sealed afterwards (unless the package
/// declares `#classVariables : #classic`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassSideDeclaration {
    /// The list the entry belongs to.
    pub list: ClassSideList,
    /// The declared name.
    pub name: String,
    /// Whether the entry carries the marker `var`: a mutable class-side binding, never sealed.
    pub var: bool,
    /// The entry in the file, quotes and `#` included: `'var Armed'`, `#Count`, `#'var x'`.
    pub span: Span,
    /// The entry's text between its quotes (after the `#` of an unquoted symbol), in file
    /// offsets.
    pub content: Span,
    /// The name inside the entry, in file offsets.
    pub name_span: Span,
}

impl ClassSideDeclaration {
    /// The marker and the whitespace after it (`var ` in `'var Armed'`), in file offsets, when
    /// the entry has one.
    pub fn marker_span(&self) -> Option<Span> {
        self.var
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

/// Reads one class-side declaration entry (ADR-014 §2): `name` or `var name`, with any
/// whitespace around and between the two words. Answers the name, whether the marker is
/// present and the byte offset of the name in `text`; `None` for anything else (two names, a
/// word that is not a variable name, an empty entry).
pub fn parse_class_side_entry(text: &str) -> Option<(String, bool, usize)> {
    let words: Vec<(usize, &str)> = text
        .split_whitespace()
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
        .collect();
    match words.as_slice() {
        [(offset, name)] if is_variable_name(name) => Some((name.to_string(), false, *offset)),
        [(_, "var"), (offset, name)] if is_variable_name(name) => {
            Some((name.to_string(), true, *offset))
        }
        _ => None,
    }
}

/// Reads the variable-name string of the classic class-definition message
/// (`instanceVariableNames:`, `classVariableNames: 'Count var Armed'`, ADR-014 §2): names
/// separated by whitespace, each optionally preceded by the marker `var`, as in a temporaries
/// bar — `var` followed by a name marks that name, `var` at the end of the string is a name.
/// Answers the names in order with their markers, or the word that is not a variable name.
///
/// The corpus has no class-definition message: classes are Tonel headers, read by
/// [`parse_class`]. This reader is the contract for the protocol that arrives with in-image
/// class definition (M7) and for definitions imported from chunk files.
pub fn parse_variable_names(text: &str) -> std::result::Result<Vec<(String, bool)>, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut names = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (name, var) = if words[i] == "var" && i + 1 < words.len() {
            (words[i + 1], true)
        } else {
            (words[i], false)
        };
        if !is_variable_name(name) {
            return Err(format!("{name:?} is not a variable name"));
        }
        names.push((name.to_string(), var));
        i += if var { 2 } else { 1 };
    }
    Ok(names)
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
    /// The parsed method.
    pub node: MethodNode,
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
    /// `#equalityKey`, defaulting to all fields in declaration order.
    pub equality_key: Vec<String>,
    /// `#constraints`: field → constraint symbol.
    pub constraints: Vec<(String, String)>,
    /// `#domain`: the privileged equality domain of a value class (§1.8), or `None` for a
    /// declared value class with an ordinary nominal domain.
    pub domain: Option<String>,
    /// `#escapeSchema`
    pub escape_schema: Option<EscapeSchema>,
    /// `#exportProjection` (ADR-016 §3)
    pub export_projection: Option<ExportProjectionDecl>,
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
}

impl ClassDef {
    /// Whether the class is a value or abstract value class.
    pub fn is_value_class(&self) -> bool {
        matches!(self.kind, ClassKind::Value | ClassKind::Abstract)
    }

    /// Whether the class declares the class-side variable `name` with the marker `var`
    /// (ADR-014 §2).
    pub fn declares_var(&self, name: &str) -> bool {
        self.class_side.iter().any(|d| d.var && d.name == name)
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
}

type Result<T> = std::result::Result<T, TonelError>;

impl<'a> Scanner<'a> {
    fn new(path: &'a Path, text: &'a str) -> Self {
        Self {
            path,
            text,
            bytes: text.as_bytes(),
            pos: 0,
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
        let mut items = Vec::new();
        loop {
            self.skip_whitespace();
            if self.byte(self.pos) == Some(b']') {
                self.pos += 1;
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
        let mut pairs = Vec::new();
        loop {
            self.skip_whitespace();
            if self.byte(self.pos) == Some(b'}') {
                self.pos += 1;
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

    /// The class-side declarations of one list (ADR-014 §2): every entry is a name or `var`
    /// and a name; empty when the key is absent.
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
            let Some((name, var, offset)) = parse_class_side_entry(text) else {
                return Err(error_at(
                    self.path,
                    self.text,
                    if span.end > span.start {
                        span.start
                    } else {
                        self.pos
                    },
                    format!(
                        "#{key} entry {text:?} must be a variable name, or `var` and a variable name (ADR-014 §2)"
                    ),
                ));
            };
            let name_start = content.start + offset;
            declarations.push(ClassSideDeclaration {
                list,
                name_span: Span::new(name_start, name_start + name.len()),
                name,
                var,
                span,
                content,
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

const CLASS_KEYS: [&str; 15] = [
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
            "#instVars entry {name:?} is not a variable name (an instance variable is always mutable; `var` marks temporaries and class-side variables, ADR-012, ADR-014)"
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
        None => fields.clone(),
        Some(_) => header.name_list("equalityKey")?,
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
            check_distinct(&header, "equalityKey", &equality_key)?;
            for key in &equality_key {
                if !fields.contains(key) {
                    return header
                        .error(format!("#equalityKey entry #{key} is not a declared field"));
                }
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
        comment: header.comment(comment)?,
        category: header.optional_name("category")?,
        extra: header.unknown(&CLASS_KEYS),
        methods: Vec::new(),
        source: text.to_string(),
        path: path.to_path_buf(),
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

const SCHEMA_KEYS: [&str; 5] = ["tag", "delivery", "fields", "omitting", "causalLimit"];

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
fn parse_methods(scanner: &mut Scanner<'_>, class_name: &str) -> Result<Vec<MethodDef>> {
    let mut methods: Vec<MethodDef> = Vec::new();
    let mut seen: BTreeSet<(bool, String)> = BTreeSet::new();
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
        let body_end = scanner.method_body_end()?;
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
        let (line, _) = Span::new(pattern_start, pattern_start).line_column(scanner.text);
        scanner.pos = body_end + 1;
        methods.push(MethodDef {
            class_side,
            category,
            selector: node.selector.clone(),
            source,
            node,
            source_offset: pattern_start,
            line,
            span: Span::new(def_start, body_end + 1),
        });
    }
}

// ----- directories ------------------------------------------------------------------------

fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .map_err(|error| TonelError::file(path, format!("cannot read file: {error}")))
}

/// Reads one package directory: `package.st` plus every `*.class.st` and `*.extension.st`
/// file in file-name order.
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
        let text = read_text(&path)?;
        if file_name.ends_with(".class.st") {
            let class = parse_class(&path, &text)?;
            if !class_names.insert(class.name.clone()) {
                return Err(TonelError::file(
                    &path,
                    format!(
                        "class {} is defined twice in package {}",
                        class.name, header.name
                    ),
                ));
            }
            let stem = file_name.trim_end_matches(".class.st");
            if stem != class.name {
                return Err(TonelError::file(
                    &path,
                    format!("file name does not match the class name {}", class.name),
                ));
            }
            classes.push(class);
        } else if file_name.ends_with(".extension.st") {
            let extension = parse_extension(&path, &text)?;
            let stem = file_name.trim_end_matches(".extension.st");
            if stem != extension.class_name {
                return Err(TonelError::file(
                    &path,
                    format!(
                        "file name does not match the extended class name {}",
                        extension.class_name
                    ),
                ));
            }
            extensions.push(extension);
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
/// are errors. Directories without `package.st` are ignored.
pub fn read_corpus(root: &Path) -> Result<Vec<TonelPackage>> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map_err(|error| TonelError::file(root, format!("cannot read directory: {error}")))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("package.st").is_file())
        .collect();
    dirs.sort();
    let mut packages = Vec::with_capacity(dirs.len());
    for dir in &dirs {
        packages.push(read_package(dir)?);
    }
    order_by_requirements(packages)
}

/// Orders packages so that every package follows its requirements.
pub fn order_by_requirements(packages: Vec<TonelPackage>) -> Result<Vec<TonelPackage>> {
    let mut by_name: BTreeMap<String, TonelPackage> = BTreeMap::new();
    for package in packages {
        let manifest = package.dir.join("package.st");
        if by_name.contains_key(&package.name) {
            return Err(TonelError::file(
                manifest,
                format!("package {} is defined twice", package.name),
            ));
        }
        by_name.insert(package.name.clone(), package);
    }
    for package in by_name.values() {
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
            .find(|p| !done.contains(&p.name) && p.requires.iter().all(|r| done.contains(r)));
        match ready {
            Some(package) => {
                done.insert(package.name.clone());
                ordered.push(package.name.clone());
            }
            None => {
                let remaining: Vec<&str> = by_name
                    .keys()
                    .filter(|name| !done.contains(*name))
                    .map(String::as_str)
                    .collect();
                let first = &by_name[remaining[0]];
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
        .filter_map(|name| by_name.remove(&name))
        .collect())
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

    #[test]
    fn reads_a_value_class_with_every_header_key() {
        let class = class(POINT);
        assert_eq!(class.name, "Point");
        assert_eq!(class.superclass.as_deref(), Some("ValueObject"));
        assert_eq!(class.kind, ClassKind::Value);
        assert_eq!(class.shape, InstanceShape::Normal);
        assert_eq!(class.fields, ["x", "y"]);
        assert_eq!(class.equality_key, ["x"]);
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
        for (word, shape) in [
            ("bytes", InstanceShape::Bytes),
            ("variableByte", InstanceShape::Bytes),
            ("words", InstanceShape::Words),
            ("variableWord", InstanceShape::Words),
            ("weak", InstanceShape::Weak),
            ("immediate", InstanceShape::Immediate),
            ("ephemeron", InstanceShape::Ephemeron),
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
        assert!(class.fields.is_empty() && class.equality_key.is_empty());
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
        assert_eq!(abstract_value.equality_key, ["tag"]);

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
                    d.var,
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
        let armed = &class.class_side[1];
        assert_eq!(armed.content.slice(text), "var Armed");
        assert_eq!(armed.marker_span().unwrap().slice(text), "var ");
        assert!(!armed.is_plain_symbol());
        assert_eq!(class.class_side[0].marker_span(), None);
        assert!(class.class_side[2].is_plain_symbol());
        assert_eq!(
            class.class_side[3].marker_span().unwrap().slice(text),
            "var  "
        );
        assert!(class.declares_var("Armed") && class.declares_var("cache"));
        assert!(!class.declares_var("Count") && !class.declares_var("limit"));
        assert_eq!(ClassSideList::ClassInstVars.key(), "classInstVars");

        for (entry, problem) in [
            (
                "'a b'",
                "must be a variable name, or `var` and a variable name",
            ),
            ("'var a b'", "must be a variable name"),
            ("'1x'", "must be a variable name"),
            ("'self'", "must be a variable name"),
            ("''", "must be a variable name"),
        ] {
            let error = class_error(&format!(
                "Class {{ #name : #A, #superclass : nil, #classVars : [ {entry} ] }}"
            ));
            assert!(error.message.contains(problem), "{entry}: {error}");
            assert!(error.message.contains("ADR-014"), "{entry}: {error}");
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
    fn reads_the_classic_variable_name_string() {
        // ADR-014 §2: the classic definition message carries the marker inside the string.
        assert_eq!(
            parse_variable_names("Count var Armed").unwrap(),
            [("Count".to_string(), false), ("Armed".to_string(), true)]
        );
        assert_eq!(
            parse_variable_names("  var a\n\tvar  b c var").unwrap(),
            [
                ("a".to_string(), true),
                ("b".to_string(), true),
                ("c".to_string(), false),
                ("var".to_string(), false)
            ]
        );
        assert_eq!(
            parse_variable_names("var var").unwrap(),
            [("var".to_string(), true)]
        );
        assert!(parse_variable_names("").unwrap().is_empty());
        assert_eq!(
            parse_variable_names("a 2b").unwrap_err(),
            "\"2b\" is not a variable name"
        );
        assert!(parse_variable_names("var nil").is_err());
        assert_eq!(
            parse_class_side_entry(" var  x "),
            Some(("x".to_string(), true, 6))
        );
        assert_eq!(
            parse_class_side_entry("x"),
            Some(("x".to_string(), false, 0))
        );
        assert_eq!(parse_class_side_entry("var x y"), None);
        assert_eq!(
            parse_class_side_entry("über"),
            Some(("über".to_string(), false, 0))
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
        let cases: [(&str, &str); 27] = [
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
            let dir = std::env::temp_dir().join(format!(
                "mt-syntax-tonel-{label}-{}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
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
}
