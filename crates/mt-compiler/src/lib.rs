//! Scope analysis, capture manifests, non-local-return analysis, declarative-form
//! validation and bytecode generation: from the [`mt_syntax`] AST to [`mt_bytecode`]
//! methods.
//!
//! Specification: §6.8.3–6.8.6 (capture manifests: immutable bindings, mutable cells,
//! `self`, nested dependencies), §6.8.4 (enforced immutable-binding form), §6.9.6 (lexical
//! non-local returns), §5.4; ADR-004 (syntax policy, binding blocks, literal policy,
//! brace arrays), ADR-005 (bytecode), ADR-006 hooks 4 and 9 (every store is a store
//! instruction; every primitive is declared with an effect category).
//!
//! # Entry points
//!
//! - [`compile_method`] compiles a parsed method for a [`ClassContext`] (instance variables
//!   in layout order, class variables, class side or not) against a [`GlobalScope`].
//! - [`compile_doit`] compiles an expression sequence into a `DoIt` method answering the
//!   value of its last statement.
//! - [`compile_method_source`] parses and compiles in one step.
//!
//! Every result has passed [`mt_bytecode::verify_method`]; a verifier rejection is
//! reported as [`CompileErrorKind::Verifier`] and indicates a compiler defect.
//!
//! # ManyTalk policy on top of the permissive parser (ADR-004, Consequences)
//!
//! The parser accepts the Pharo-era conventions found in the acceptance corpus; the
//! compiler rejects what ManyTalk does not accept, each with a [`PolicyRule`]:
//!
//! | Source | Error |
//! |---|---|
//! | `^ x. y` | [`PolicyRule::StatementAfterReturn`] |
//! | `{ 1. ^ 2 }` | [`PolicyRule::ReturnInBraceArray`] |
//! | `x true`, `x nil`, `x false` | [`PolicyRule::ReservedWordSelector`] |
//! | `arg := 1`, store into a binding-block parameter or loop variable | [`PolicyRule::CannotStoreIntoArgument`] |
//! | `self := 1` (also from hand-built ASTs) | [`PolicyRule::CannotStoreIntoReservedWord`] |
//! | `<primitive: 60>` | [`PolicyRule::NumberedPrimitive`] |
//! | `t := super` | [`PolicyRule::SuperAsValue`] |
//!
//! Undeclared variables ([`CompileErrorKind::UndeclaredVariable`]), duplicate declarations
//! and malformed primitive pragmas are errors as well.
//!
//! # Code shape
//!
//! - Arguments occupy the first temporary slots; declared temporaries follow; inlined
//!   blocks append their parameters (as [`mt_bytecode::TempKind::Binding`] slots) and
//!   temporaries to the enclosing real scope.
//! - `ifTrue:`, `ifFalse:`, `ifTrue:ifFalse:`, `ifFalse:ifTrue:`, `and:`, `or:`,
//!   `whileTrue:`, `whileFalse:`, `whileTrue`, `whileFalse`, `repeat` and `to:do:` with
//!   literal blocks compile to jumps, as in every classic Smalltalk compiler; `to:do:`
//!   answers its receiver, the `while` forms answer nil, `repeat` never completes.
//! - Binding blocks (`[:x | ...] value: e`, the `value:`-family up to four arguments and
//!   `valueWithArguments:` of a literal array) are inlined with their parameters as
//!   immutable bindings of the enclosing scope, initialised by `popBindTemporary`.
//!   Non-literal receivers and arity mismatches are ordinary sends. A binding block or a
//!   `to:do:` whose parameter a closure captures inside a loop is also an ordinary send, so
//!   that a captured immutable binding is never rebound (§6.8.4).
//! - `{ a. b }` compiles to `Array with: a with: b` (up to six elements) or `Array new: n`
//!   plus `at:put:`; `#( )` is a read-only identity array literal (ADR-004).
//! - Arithmetic and comparison selectors use `sendSpecial`; `super` sends use `superSend`.
//! - Globals and class variables are binding literals read and written with the global
//!   instructions.
//! - Every closure carries a capture manifest listing the outer slots it or a nested block
//!   uses, classified by slot kind, plus `self` when the receiver, an instance variable or
//!   `super` is used; `contains_lexical_nlr` is set when a `^` occurs lexically inside.
//!
//! # Invariants
//!
//! - Compilation never panics on any parseable input (property-tested against the Pharo 12
//!   sources, see `tests/pharo_sources.rs`).
//! - Every compiled method verifies; the verifier runs on every result.
//! - A store into an argument, binding or reserved word is a compile error, never code.

pub mod codegen;
pub mod error;
pub mod scope;

pub use error::{CompileError, CompileErrorKind, PolicyRule};
pub use scope::{ClassContext, ClassVariable, GlobalNames, GlobalScope, PermissiveGlobals};

pub use mt_bytecode::{CompiledBlock, CompiledMethod, disassemble_method};

use mt_syntax::ast::{DoItNode, MethodNode};

use codegen::Compiler;

/// Compiles a parsed method.
pub fn compile_method(
    node: &MethodNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    Compiler::new(class, globals, &node.selector).compile_method(node)
}

/// Compiles a doit into a `DoIt` method without arguments that answers the value of its
/// last statement (or nil when empty).
pub fn compile_doit(
    node: &DoItNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    Compiler::new(class, globals, "DoIt").compile_doit(node)
}

/// Parses and compiles a method; a parse error becomes a [`CompileErrorKind::Syntax`]
/// error with the parser's span and message.
pub fn compile_method_source(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    let node = mt_syntax::parse_method(source)
        .map_err(|e| CompileError::new(CompileErrorKind::Syntax, e.message, e.span))?;
    compile_method(&node, class, globals)
}

/// Parses and compiles a doit; see [`compile_method_source`].
pub fn compile_doit_source(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    let node = mt_syntax::parse_doit(source)
        .map_err(|e| CompileError::new(CompileErrorKind::Syntax, e.message, e.span))?;
    compile_doit(&node, class, globals)
}
