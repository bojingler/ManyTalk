//! The heap-independent representation of compiled code: methods, blocks, literals,
//! temporaries, primitive declarations and capture manifests.
//!
//! The compiler produces these structures, the image builder lowers them into heap objects
//! and the verifier checks them. Nothing here refers to a heap, an oop or a class object;
//! classes and globals are named.

use std::fmt;

/// A half-open byte range into the source a method was compiled from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceSpan {
    /// First byte.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
}

impl SourceSpan {
    /// Creates a span.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// The effect categories of §30.1, plus [`EffectCategory::Unclassified`] for a primitive
/// whose declaration names none (the runtime treats it conservatively per §30.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectCategory {
    /// Pure computation.
    Pure,
    /// Reads of immutable data.
    ImmutableRead,
    /// Managed reads and writes.
    ManagedReadWrite,
    /// Logical-process state.
    ProcessState,
    /// Authority operations (ownership, grants, leases).
    Authority,
    /// May suspend the logical process.
    Suspension,
    /// Creates independent execution (futures, tasks, actors).
    IndependentCreation,
    /// External effects (I/O, clocks, entropy; §30.4).
    External,
    /// Reflective modification (method installation, class changes).
    ReflectiveModification,
    /// Diagnostics (§31).
    Diagnostics,
    /// No category declared or known.
    Unclassified,
}

impl EffectCategory {
    /// All categories, in declaration order.
    pub const ALL: [EffectCategory; 11] = [
        EffectCategory::Pure,
        EffectCategory::ImmutableRead,
        EffectCategory::ManagedReadWrite,
        EffectCategory::ProcessState,
        EffectCategory::Authority,
        EffectCategory::Suspension,
        EffectCategory::IndependentCreation,
        EffectCategory::External,
        EffectCategory::ReflectiveModification,
        EffectCategory::Diagnostics,
        EffectCategory::Unclassified,
    ];

    /// The symbol used in `<primitive: ... effect: #symbol>` pragmas.
    pub fn symbol(self) -> &'static str {
        match self {
            EffectCategory::Pure => "pure",
            EffectCategory::ImmutableRead => "immutableRead",
            EffectCategory::ManagedReadWrite => "managedReadWrite",
            EffectCategory::ProcessState => "processState",
            EffectCategory::Authority => "authority",
            EffectCategory::Suspension => "suspension",
            EffectCategory::IndependentCreation => "independentCreation",
            EffectCategory::External => "external",
            EffectCategory::ReflectiveModification => "reflectiveModification",
            EffectCategory::Diagnostics => "diagnostics",
            EffectCategory::Unclassified => "unclassified",
        }
    }

    /// The category for a pragma symbol.
    pub fn from_symbol(symbol: &str) -> Option<EffectCategory> {
        EffectCategory::ALL
            .iter()
            .copied()
            .find(|c| c.symbol() == symbol)
    }
}

/// A primitive declaration from a `<primitive: #name module: #Module effect: #pure>` pragma.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimitiveDecl {
    /// The primitive name.
    pub name: String,
    /// `module:`, when given.
    pub module: Option<String>,
    /// The effect category (ADR-006 hook 9).
    pub effect: EffectCategory,
    /// `error:` variable receiving the failure code; declared as a temporary.
    pub error_variable: Option<String>,
}

/// A pragma other than `primitive:`, kept as data.
#[derive(Clone, Debug, PartialEq)]
pub struct PragmaDecl {
    /// The pragma selector.
    pub selector: String,
    /// The literal arguments.
    pub arguments: Vec<Literal>,
}

/// The kind of a temporary slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TempKind {
    /// A method or block argument: bound by the send, never stored (ADR-004).
    Argument,
    /// An ordinary `| x |` temporary: a mutable cell (§6.8.4).
    Temporary,
    /// An inlined binding-block parameter or inlined loop variable: initialised once per
    /// evaluation by `popBindTemporary`, never stored.
    Binding,
}

impl TempKind {
    /// Whether code may store into a slot of this kind.
    pub fn is_mutable(self) -> bool {
        self == TempKind::Temporary
    }

    /// How a block that reads the slot from an inner scope classifies it.
    pub fn capture_kind(self) -> CaptureKind {
        if self.is_mutable() {
            CaptureKind::MutableCell
        } else {
            CaptureKind::ImmutableBinding
        }
    }

    /// The word used in disassembly.
    pub fn label(self) -> &'static str {
        match self {
            TempKind::Argument => "argument",
            TempKind::Temporary => "temporary",
            TempKind::Binding => "binding",
        }
    }
}

/// One temporary slot of a method or block frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempDecl {
    /// The source name (compiler-generated slots have names that are not identifiers).
    pub name: String,
    /// The kind.
    pub kind: TempKind,
}

impl TempDecl {
    /// Creates a slot declaration.
    pub fn new(name: impl Into<String>, kind: TempKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// A literal of a method or block.
///
/// Literal policy (ADR-004): `String`, `Symbol` and `ByteArray` are values; a literal
/// `Array` is an array literal, a value (§1.11; not a construction); `CapturePlan` is the
/// completed `CapturePlan` value of a literal plan argument (ADR-022 J row 3, slice WS-B8.1),
/// pushed like any other plain literal; `Block` is the nested `CompiledBlock` instantiated by
/// `createBlock`; `Global` and `ClassVariable` are binding references accessed through the
/// global instructions.
#[derive(Debug, PartialEq)]
pub enum Literal {
    /// An integer kept as text with its value when it fits in `i64`.
    Integer {
        /// The literal text (may be `16rFF` or `1e3`; a leading `-` for negatives).
        text: String,
        /// The value when it fits.
        value: Option<i64>,
    },
    /// A float.
    Float {
        /// The literal text.
        text: String,
        /// The value.
        value: f64,
    },
    /// A scaled decimal.
    ScaledDecimal {
        /// The literal text.
        text: String,
        /// The scale.
        scale: u32,
    },
    /// A string value.
    String(String),
    /// A symbol value.
    Symbol(String),
    /// A character.
    Character(char),
    /// An array literal, a value of the class `LiteralArray` (§1.11; ADR-042).
    Array(Vec<Literal>),
    /// A capture plan of snapshot names, built once (ADR-013 §2; ADR-022 J row 3, slice
    /// WS-B8.1): the plan argument of an `under:` form written as a literal Symbol array —
    /// `[ … ] futureUnder: #(total)`, whose standard form is `[ … ] futureUnder: (CapturePlan
    /// snapshotting: #(total))` — compiles to this literal, which the lowering builds into the
    /// completed `CapturePlan` value that standard form answers: the names as its read-only
    /// `snapshotting` Array, empty `borrowing` and `allocating` facets, its `snapshotKey` String
    /// and no `requestKey`. The names are the plan's distinct snapshot names in first-occurrence
    /// order (the compiler merges a repeated name, as `CapturePlan` does); the verifier admits
    /// the literal wherever it admits a plain literal (`pushLiteral`), so bytecode version 2 is
    /// unchanged.
    CapturePlan(Vec<String>),
    /// A byte array value.
    ByteArray(Vec<u8>),
    /// `nil`
    Nil,
    /// `true`
    True,
    /// `false`
    False,
    /// A nested compiled block.
    Block(Box<CompiledBlock>),
    /// A global binding, referenced by name.
    Global(String),
    /// A class-variable binding of a class, referenced by names.
    ClassVariable {
        /// The class that declares the variable.
        class_name: String,
        /// The variable name.
        name: String,
    },
}

impl Literal {
    /// Whether the literal is a binding reference (`Global` or `ClassVariable`).
    pub fn is_binding(&self) -> bool {
        matches!(self, Literal::Global(_) | Literal::ClassVariable { .. })
    }

    /// The literals that nest in this one: an array's elements, a block's literal frame.
    fn nested(&mut self) -> Option<&mut Vec<Literal>> {
        match self {
            Literal::Array(items) => Some(items),
            Literal::Block(block) => Some(&mut block.literals),
            _ => None,
        }
    }

    /// The compiled block of a `Block` literal.
    pub fn as_block(&self) -> Option<&CompiledBlock> {
        match self {
            Literal::Block(block) => Some(block),
            _ => None,
        }
    }
}

/// What nests is copied in a loop, as it is dropped.
impl Clone for Literal {
    fn clone(&self) -> Self {
        // Each literal in which literals nest, those left to copy and the copies.
        let mut open: Vec<(&Literal, std::slice::Iter<'_, Literal>, Vec<Literal>)> = Vec::new();
        let mut next = self;
        loop {
            let mut copy = match next {
                Literal::Array(items) => {
                    open.push((next, items.iter(), Vec::with_capacity(items.len())));
                    None
                }
                Literal::Block(block) => {
                    let literals = &block.literals;
                    open.push((next, literals.iter(), Vec::with_capacity(literals.len())));
                    None
                }
                Literal::Integer { text, value } => Some(Literal::Integer {
                    text: text.clone(),
                    value: *value,
                }),
                Literal::Float { text, value } => Some(Literal::Float {
                    text: text.clone(),
                    value: *value,
                }),
                Literal::ScaledDecimal { text, scale } => Some(Literal::ScaledDecimal {
                    text: text.clone(),
                    scale: *scale,
                }),
                Literal::String(text) => Some(Literal::String(text.clone())),
                Literal::Symbol(name) => Some(Literal::Symbol(name.clone())),
                Literal::Character(c) => Some(Literal::Character(*c)),
                Literal::CapturePlan(names) => Some(Literal::CapturePlan(names.clone())),
                Literal::ByteArray(bytes) => Some(Literal::ByteArray(bytes.clone())),
                Literal::Nil => Some(Literal::Nil),
                Literal::True => Some(Literal::True),
                Literal::False => Some(Literal::False),
                Literal::Global(name) => Some(Literal::Global(name.clone())),
                Literal::ClassVariable { class_name, name } => Some(Literal::ClassVariable {
                    class_name: class_name.clone(),
                    name: name.clone(),
                }),
            };
            next = loop {
                let Some((of, left, copies)) = open.last_mut() else {
                    match copy {
                        Some(copy) => return copy,
                        None => unreachable!("a literal closes with its copy"),
                    }
                };
                copies.extend(copy.take());
                if let Some(literal) = left.next() {
                    break literal;
                }
                let literals = std::mem::take(copies);
                copy = Some(match of {
                    Literal::Block(block) => Literal::Block(Box::new(CompiledBlock {
                        num_args: block.num_args,
                        num_temps: block.num_temps,
                        max_stack: block.max_stack,
                        temps: block.temps.clone(),
                        literals,
                        bytecodes: block.bytecodes.clone(),
                        manifest: block.manifest.clone(),
                        contains_lexical_nlr: block.contains_lexical_nlr,
                        home_depth: block.home_depth,
                        source_span: block.source_span,
                    })),
                    _ => Literal::Array(literals),
                });
                open.pop();
            };
        }
    }
}

/// How deep literal arrays and blocks nest is the source's choice, how much native stack a thread
/// has is not: what nests is dropped in a loop.
impl Drop for Literal {
    fn drop(&mut self) {
        let Some(literals) = self.nested() else {
            return;
        };
        let nests = |l: &Literal| matches!(l, Literal::Array(_) | Literal::Block(_));
        if !literals.iter().any(nests) {
            return;
        }
        let mut left = std::mem::take(literals);
        while let Some(mut literal) = left.pop() {
            if let Some(literals) = literal.nested() {
                left.append(literals);
            }
        }
    }
}

/// The number of arguments a selector takes, by its characters alone: as many as it has
/// colons when it begins with a letter or `_`, one when it begins with anything else, none for the
/// empty Symbol. The one rule of the runtime — `perform:`, the installation, a request to an actor —
/// and of the verifiers; the image's is `String >> numArgs`.
///
/// Every Symbol has a count, so a `#'a b'` that no source can send is counted too. A character
/// outside ASCII counts as a letter but for the four operators ± · × ÷: the in-image `Scanner`
/// begins a name with each of them, `mt_syntax::lexer` with those `char::is_alphabetic` names, so
/// every selector either compiler makes has here the count its source gives it.
pub fn selector_arity(selector: &[u8]) -> usize {
    match selector {
        [] => 0,
        [b'a'..=b'z' | b'A'..=b'Z' | b'_', ..] => colons(selector),
        // ± and ·, × and ÷ in UTF-8.
        [0xC2, 0xB1 | 0xB7, ..] | [0xC3, 0x97 | 0xB7, ..] | [..0x80, ..] => 1,
        _ => colons(selector),
    }
}

fn colons(selector: &[u8]) -> usize {
    selector.iter().filter(|&&b| b == b':').count()
}

/// Whether a symbol prints without quotes: an identifier, a keyword sequence or a binary
/// selector.
fn symbol_is_plain(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let is_binary = text.chars().all(|c| "+-*/\\<>=~@%|&?,!·×÷±".contains(c));
    if is_binary {
        return true;
    }
    let mut chars = text.chars().peekable();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_alphabetic() || first == '_') {
        return false;
    }
    let mut after_colon = false;
    for c in chars {
        if c == ':' {
            after_colon = true;
        } else if c.is_alphanumeric() || c == '_' {
            if after_colon {
                after_colon = false;
            }
        } else {
            return false;
        }
    }
    true
}

/// A symbol as the disassembler prints it: `#name` when plain, `#'…'` otherwise.
fn write_symbol(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    if symbol_is_plain(s) {
        write!(f, "#{s}")
    } else {
        write!(f, "#'{}'", s.replace('\'', "''"))
    }
}

impl fmt::Display for Literal {
    /// Smalltalk-like print form used by the disassembler; a capture plan prints as the value's
    /// `printOn:` does, `CapturePlan(#counter #total)`. Nested arrays take no native stack.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Integer { text, .. }
            | Literal::Float { text, .. }
            | Literal::ScaledDecimal { text, .. } => f.write_str(text),
            Literal::String(s) => write!(f, "'{}'", s.replace('\'', "''")),
            Literal::Symbol(s) => write_symbol(f, s),
            Literal::CapturePlan(names) => {
                f.write_str("CapturePlan(")?;
                for (i, name) in names.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write_symbol(f, name)?;
                }
                f.write_str(")")
            }
            Literal::Character(' ') => f.write_str("Character space"),
            Literal::Character('\t') => f.write_str("Character tab"),
            Literal::Character('\r') => f.write_str("Character cr"),
            Literal::Character('\n') => f.write_str("Character lf"),
            Literal::Character(c) if c.is_control() || c.is_whitespace() => {
                write!(f, "Character value: {}", u32::from(*c))
            }
            Literal::Character(c) => write!(f, "${c}"),
            Literal::Array(items) => {
                f.write_str("#(")?;
                let mut first = true;
                let mut open = vec![items.iter()];
                while let Some(items) = open.last_mut() {
                    let Some(item) = items.next() else {
                        f.write_str(")")?;
                        open.pop();
                        first = false;
                        continue;
                    };
                    if !first {
                        f.write_str(" ")?;
                    }
                    if let Literal::Array(inner) = item {
                        f.write_str("#(")?;
                        first = true;
                        open.push(inner.iter());
                    } else {
                        write!(f, "{item}")?;
                        first = false;
                    }
                }
                Ok(())
            }
            Literal::ByteArray(bytes) => {
                f.write_str("#[")?;
                for (i, byte) in bytes.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{byte}")?;
                }
                f.write_str("]")
            }
            Literal::Nil => f.write_str("nil"),
            Literal::True => f.write_str("true"),
            Literal::False => f.write_str("false"),
            Literal::Block(_) => f.write_str("<block>"),
            Literal::Global(name) => write!(f, "{name} (global)"),
            Literal::ClassVariable { class_name, name } => {
                write!(f, "{class_name}.{name} (class variable)")
            }
        }
    }
}

/// How a block depends on one binding of an enclosing scope (§6.8.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CaptureKind {
    /// An argument or binding: imported by copying its value (§6.8.4).
    ImmutableBinding,
    /// A `| x |` temporary: a logical cell that needs a capture policy at a boundary
    /// (§6.8.5).
    MutableCell,
    /// Lexical `self` (also needed for `super` sends and instance-variable access); an
    /// immutable binding to the receiver.
    SelfReference,
}

impl CaptureKind {
    /// The words used in disassembly.
    pub fn label(self) -> &'static str {
        match self {
            CaptureKind::ImmutableBinding => "immutable binding",
            CaptureKind::MutableCell => "mutable cell",
            CaptureKind::SelfReference => "self",
        }
    }
}

/// One entry of a capture manifest.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CaptureEntry {
    /// The source name of the binding (`self` for the receiver).
    pub name: String,
    /// The kind.
    pub kind: CaptureKind,
    /// Scopes out from the block (1 = the block's immediately enclosing scope); 0 for
    /// `self`.
    pub scope_level: u16,
    /// Temporary slot in that scope; 0 for `self`.
    pub index: u16,
}

impl CaptureEntry {
    /// The `self` entry.
    pub fn self_reference() -> Self {
        Self {
            name: "self".to_string(),
            kind: CaptureKind::SelfReference,
            scope_level: 0,
            index: 0,
        }
    }
}

/// The non-authorizing home descriptor of a block (§6.8.8): what is needed to identify the
/// lexical non-local-return home and decide whether a return is legal, nothing more. The
/// runtime adds the home activation's identity when the closure is created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct HomeDescriptor {
    /// The home method's class (`Foo` or `Foo class`).
    pub class_name: String,
    /// The home method's selector.
    pub selector: String,
    /// Lexical depth of the block (1 for a block written directly in the method).
    pub depth: u16,
    /// Whether a `^` occurs lexically in the block or any nested block, so that the home
    /// must be live and owned by the executing process for the block to complete (§5.4,
    /// §6.9.6).
    pub has_non_local_return: bool,
}

/// The capture manifest of a block (§6.8.3): every lexical dependency of its code and of
/// nested code, and the home descriptor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureManifest {
    /// The dependencies, sorted by `(scope_level, index, kind)`; `self` last.
    pub entries: Vec<CaptureEntry>,
    /// The home descriptor.
    pub home_descriptor: HomeDescriptor,
}

impl CaptureManifest {
    /// The entry for an outer temporary.
    pub fn entry(&self, scope_level: u16, index: u16) -> Option<&CaptureEntry> {
        self.entries.iter().find(|e| {
            e.kind != CaptureKind::SelfReference && e.scope_level == scope_level && e.index == index
        })
    }

    /// Whether the block needs the receiver.
    pub fn references_self(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.kind == CaptureKind::SelfReference)
    }
}

/// A compiled block.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledBlock {
    /// Number of arguments; they occupy temporary slots `0..num_args`.
    pub num_args: u16,
    /// Number of temporary slots including the arguments (`temps.len()`).
    pub num_temps: u16,
    /// Maximum operand-stack depth.
    pub max_stack: u16,
    /// The slot declarations.
    pub temps: Vec<TempDecl>,
    /// The literal frame.
    pub literals: Vec<Literal>,
    /// The bytecodes.
    pub bytecodes: Vec<u8>,
    /// The capture manifest.
    pub manifest: CaptureManifest,
    /// Whether a `^` occurs lexically in this block or a nested one (§6.9.6).
    pub contains_lexical_nlr: bool,
    /// Lexical depth (1 for a block written directly in the method).
    pub home_depth: u16,
    /// The block's source range in the method source.
    pub source_span: SourceSpan,
}

/// A compiled method.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledMethod {
    /// The selector.
    pub selector: String,
    /// The class the method is compiled for (`Foo` or `Foo class`).
    pub class_name: String,
    /// Number of arguments; they occupy temporary slots `0..num_args`.
    pub num_args: u16,
    /// Number of temporary slots including the arguments (`temps.len()`).
    pub num_temps: u16,
    /// Maximum operand-stack depth.
    pub max_stack: u16,
    /// The slot declarations.
    pub temps: Vec<TempDecl>,
    /// The literal frame.
    pub literals: Vec<Literal>,
    /// The bytecodes.
    pub bytecodes: Vec<u8>,
    /// The primitive declaration, if any (a header field, not an instruction).
    pub primitive: Option<PrimitiveDecl>,
    /// The other pragmas.
    pub pragmas: Vec<PragmaDecl>,
    /// The method's range in its source.
    pub source_span: SourceSpan,
}

impl CompiledMethod {
    /// `Class>>selector`
    pub fn reference(&self) -> String {
        format!("{}>>{}", self.class_name, self.selector)
    }

    /// The nested blocks, depth first in literal order.
    pub fn blocks(&self) -> Vec<&CompiledBlock> {
        let mut out = Vec::new();
        let mut open = vec![self.literals.iter()];
        while let Some(literals) = open.last_mut() {
            match literals.next() {
                Some(Literal::Block(block)) => {
                    out.push(&**block);
                    open.push(block.literals.iter());
                }
                Some(_) => {}
                None => {
                    open.pop();
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selectors_arity_is_its_characters() {
        for (selector, arity) in [
            ("änder", 0),
            ("ändere:", 1),
            ("ändere:zu:", 2),
            ("größe", 0),
            ("数える", 0),
            ("数える:から:", 2),
            ("_x", 0),
            ("_x:", 1),
            ("size", 0),
            ("at:put:", 2),
            ("+", 1),
            ("->", 1),
            ("±", 1),
            ("·", 1),
            ("×", 1),
            ("÷", 1),
            // No source can send these; each has one count all the same.
            ("", 0),
            ("a b", 0),
            ("1x", 1),
            ("::", 1),
        ] {
            assert_eq!(selector_arity(selector.as_bytes()), arity, "{selector:?}");
        }
        // A Symbol may hold bytes that are no UTF-8.
        assert_eq!(selector_arity(&[0xC2]), 0);
        assert_eq!(selector_arity(&[0xFF, b':']), 1);
    }

    #[test]
    fn literal_display_is_smalltalk_like() {
        let cases: Vec<(Literal, &str)> = vec![
            (
                Literal::Integer {
                    text: "16rFF".into(),
                    value: Some(255),
                },
                "16rFF",
            ),
            (
                Literal::Float {
                    text: "1.5e3".into(),
                    value: 1500.0,
                },
                "1.5e3",
            ),
            (
                Literal::ScaledDecimal {
                    text: "1.5s2".into(),
                    scale: 2,
                },
                "1.5s2",
            ),
            (Literal::String("it's".into()), "'it''s'"),
            (Literal::Symbol("at:put:".into()), "#at:put:"),
            (Literal::Symbol("+".into()), "#+"),
            (Literal::Symbol("hello world".into()), "#'hello world'"),
            (Literal::Symbol("it's".into()), "#'it''s'"),
            (Literal::Symbol("".into()), "#''"),
            (Literal::Symbol("1abc".into()), "#'1abc'"),
            (Literal::Symbol("a:b".into()), "#a:b"),
            (Literal::Character('a'), "$a"),
            (Literal::Character(' '), "Character space"),
            (Literal::Character('\t'), "Character tab"),
            (Literal::Character('\r'), "Character cr"),
            (Literal::Character('\n'), "Character lf"),
            (Literal::Character('\u{7}'), "Character value: 7"),
            (Literal::Character('\u{a0}'), "Character value: 160"),
            (
                Literal::Array(vec![
                    Literal::Integer {
                        text: "1".into(),
                        value: Some(1),
                    },
                    Literal::Symbol("x".into()),
                    Literal::Array(vec![Literal::Nil, Literal::True, Literal::False]),
                    Literal::ByteArray(vec![1, 2]),
                ]),
                "#(1 #x #(nil true false) #[1 2])",
            ),
            (Literal::ByteArray(vec![]), "#[]"),
            // A capture plan prints as `CapturePlan >> printOn:` prints the value (WS-B8.1).
            (Literal::CapturePlan(vec![]), "CapturePlan()"),
            (
                Literal::CapturePlan(vec!["total".into()]),
                "CapturePlan(#total)",
            ),
            (
                Literal::CapturePlan(vec!["counter".into(), "a b".into()]),
                "CapturePlan(#counter #'a b')",
            ),
            (Literal::Global("Array".into()), "Array (global)"),
            (
                Literal::ClassVariable {
                    class_name: "Point".into(),
                    name: "Registry".into(),
                },
                "Point.Registry (class variable)",
            ),
        ];
        for (literal, expected) in cases {
            assert_eq!(literal.to_string(), expected);
        }
        assert!(Literal::Global("X".into()).is_binding());
        assert!(!Literal::Nil.is_binding());
        assert!(!Literal::CapturePlan(vec![]).is_binding());
        assert!(Literal::CapturePlan(vec![]).as_block().is_none());
        assert!(Literal::Nil.as_block().is_none());
    }

    #[test]
    fn effect_categories_round_trip() {
        for category in EffectCategory::ALL {
            assert_eq!(
                EffectCategory::from_symbol(category.symbol()),
                Some(category)
            );
        }
        assert_eq!(EffectCategory::from_symbol("weird"), None);
    }

    #[test]
    fn temp_kinds_and_manifests() {
        assert!(TempKind::Temporary.is_mutable());
        assert!(!TempKind::Argument.is_mutable());
        assert!(!TempKind::Binding.is_mutable());
        assert_eq!(
            TempKind::Argument.capture_kind(),
            CaptureKind::ImmutableBinding
        );
        assert_eq!(
            TempKind::Binding.capture_kind(),
            CaptureKind::ImmutableBinding
        );
        assert_eq!(TempKind::Temporary.capture_kind(), CaptureKind::MutableCell);
        assert_eq!(TempKind::Binding.label(), "binding");
        assert_eq!(CaptureKind::MutableCell.label(), "mutable cell");
        let manifest = CaptureManifest {
            entries: vec![
                CaptureEntry {
                    name: "x".into(),
                    kind: CaptureKind::MutableCell,
                    scope_level: 1,
                    index: 2,
                },
                CaptureEntry::self_reference(),
            ],
            home_descriptor: HomeDescriptor::default(),
        };
        assert_eq!(manifest.entry(1, 2).map(|e| e.name.as_str()), Some("x"));
        assert_eq!(manifest.entry(0, 0), None);
        assert!(manifest.references_self());
        assert!(!CaptureManifest::default().references_self());
    }

    #[test]
    fn method_reference_and_blocks() {
        let inner = CompiledBlock {
            num_args: 0,
            num_temps: 0,
            max_stack: 1,
            temps: vec![],
            literals: vec![],
            bytecodes: vec![],
            manifest: CaptureManifest::default(),
            contains_lexical_nlr: false,
            home_depth: 2,
            source_span: SourceSpan::new(0, 0),
        };
        let outer = CompiledBlock {
            literals: vec![Literal::Nil, Literal::Block(Box::new(inner.clone()))],
            home_depth: 1,
            ..inner.clone()
        };
        let method = CompiledMethod {
            selector: "foo".into(),
            class_name: "Foo class".into(),
            num_args: 0,
            num_temps: 0,
            max_stack: 0,
            temps: vec![],
            literals: vec![Literal::Block(Box::new(outer))],
            bytecodes: vec![],
            primitive: None,
            pragmas: vec![],
            source_span: SourceSpan::default(),
        };
        assert_eq!(method.reference(), "Foo class>>foo");
        assert_eq!(method.clone(), method);
        let blocks = method.blocks();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].home_depth, 1);
        assert_eq!(blocks[1].home_depth, 2);
        assert_eq!(method.literals[0].as_block().unwrap().home_depth, 1);
    }

    /// Printing, copying and dropping what nests costs no native stack, whether arrays nest or
    /// blocks.
    #[test]
    fn a_million_nested_literals_need_no_native_stack() {
        const LEVELS: usize = 1_000_000;
        let nested = |wrap: &dyn Fn(Literal) -> Literal| {
            (0..LEVELS).fold(Literal::Nil, |inner, _| wrap(inner))
        };
        let array = nested(&|inner| Literal::Array(vec![Literal::True, inner, Literal::False]));
        let block = nested(&|inner| {
            Literal::Block(Box::new(CompiledBlock {
                num_args: 0,
                num_temps: 0,
                max_stack: 0,
                temps: vec![],
                literals: vec![inner],
                bytecodes: vec![],
                manifest: CaptureManifest::default(),
                contains_lexical_nlr: false,
                home_depth: 0,
                source_span: SourceSpan::default(),
            }))
        });
        let small = std::thread::Builder::new().stack_size(128 << 10);
        let done = small.spawn(move || {
            let text = array.to_string();
            assert!(text.starts_with("#(true #(true #("), "{}", &text[..40]);
            assert!(text.ends_with(" false) false) false)"));
            assert_eq!(text.len(), "#(true  false)".len() * LEVELS + "nil".len());
            assert_eq!(array.clone().to_string(), text);
            let pragma = PragmaDecl {
                selector: "p:".into(),
                arguments: vec![array],
            };
            drop(pragma);
            let method = CompiledMethod {
                selector: "foo".into(),
                class_name: "Foo".into(),
                num_args: 0,
                num_temps: 0,
                max_stack: 0,
                temps: vec![],
                literals: vec![block],
                bytecodes: vec![],
                primitive: None,
                pragmas: vec![],
                source_span: SourceSpan::default(),
            };
            assert_eq!(method.blocks().len(), LEVELS);
            assert_eq!(method.clone().blocks().len(), LEVELS);
            drop(method);
        });
        done.unwrap().join().unwrap();
    }
}
