//! Scope analysis, capture manifests, non-local-return analysis, declarative-form
//! validation and bytecode generation: from the [`mt_syntax`] AST to [`mt_bytecode`]
//! methods.
//!
//! Specification: §6.8.3–6.8.6 (capture manifests: immutable bindings, mutable cells,
//! `self`, nested dependencies), §6.8.4 (enforced immutable-binding form), §6.9.6 (lexical
//! non-local returns), §5.4; ADR-004 (syntax policy, binding blocks, literal policy,
//! brace arrays), ADR-005 (bytecode), ADR-006 hooks 4 and 9 (every store is a store
//! instruction; every primitive is declared with an effect category), ADR-012 (temporaries
//! are assign-once bindings by default, `var` cells, initialised bindings, the package policy
//! and the converter).
//!
//! # Entry points
//!
//! - [`compile_method`] compiles a parsed method for a [`ClassContext`] (instance variables
//!   in layout order, class variables, class side or not) against a [`GlobalScope`].
//! - [`compile_doit`] compiles an expression sequence into a `DoIt` method answering the
//!   value of its last statement.
//! - [`compile_method_source`] parses and compiles in one step.
//! - The `_with` variants take [`CompileOptions`]: the package policy for plain temporaries
//!   ([`TemporariesPolicy`], ADR-012 §6). The default is `#immutable`; doits always compile
//!   under it (`Compiler evaluate:`, the workspace).
//! - [`bindings`] is the ADR-012 rule analysis, [`convert`] the method-level converter behind
//!   `manytalk convert`, [`class_side`] its class-side half (ADR-014 §6: `var` on class-side
//!   variables assigned outside a class-side `initialize`) and [`plans`] the capture-plan checks
//!   behind `manytalk lint` (redundant and unknown snapshot names, keyword-per-facet selectors and
//!   their rewrite into the `under:` forms of ADR-013).
//! - [`boundaries`] warns about a block literal sent to a boundary operation that captures a
//!   `var` cell without a snapshot or a process-owned `self` (slice A13; the operations are
//!   declared in the corpus with `<boundaryBlock:kind:>`). Compilation never fails for it.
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
//! | `\| x \| x := 1. x := 2` (under `#immutable`) | [`PolicyRule::ReassignedBinding`] |
//! | `\| x \| c ifTrue: [ x := 1 ]` | [`PolicyRule::AssignmentInsideBlock`] |
//! | `\| x \| ^ x := 1` | [`PolicyRule::AssignmentInExpression`] |
//! | `\| x \| x foo. x := 1` | [`PolicyRule::UseBeforeAssignment`] |
//! | `\| x \| b := [ x ]. x := 1` | [`PolicyRule::CaptureBeforeAssignment`] |
//! | `\| x \| ^ 1` | [`PolicyRule::UnassignedBinding`] |
//! | `Current := 3` for a class-side `dynamic` binding | [`PolicyRule::StoreIntoDynamicBinding`] |
//! | `== x`, `~~ x`, `~= x`, `identityHash` defined in any class (§1.7.4) | [`PolicyRule::IdentityDefinition`] |
//!
//! Undeclared variables ([`CompileErrorKind::UndeclaredVariable`]), duplicate declarations
//! and malformed primitive pragmas are errors as well.
//!
//! # The class-side forms (ADR-021 F.1, §4.9.1; ADR-014 §2)
//!
//! A class variable or class-side instance variable declared `local`, `dynamic` or `once`
//! ([`ClassSideForm`], carried by [`ClassVariable::form`] and [`ClassContext::slot_forms`]) is a
//! constant binding holding a facility — a `ProcessLocal`, a `DynamicBinding`, a `WriteOnce` —
//! and the plain name is a shortcut the compiler desugars to the facility's protocol, the
//! standard form (D6):
//!
//! ```text
//! Cache at: key          Cache value at: key         "a read is the binding, then `value`"
//! Cache := aDictionary   Cache value: aDictionary    "a store is the binding, the value, `value:`"
//! Current                Current value
//! Current := x           (refused: StoreIntoDynamicBinding; `Current value: x during: [ ... ]`)
//! Default                Default value
//! Default := x           Default value: x
//! ```
//!
//! The shortcut and the standard form compile to the same bytecode and literals
//! (`tests/forms.rs`). The one method compiled without the desugaring is the class-side
//! [`DECLARED_BINDINGS_SELECTOR`] (`initializeDeclaredBindings`), which the boot and `classDefine`
//! generate to bind the facilities themselves (`Cache := ProcessLocal fresh: [ Dictionary new ]`):
//! its stores reach the bindings. `var` cells and constants compile as before.
//!
//! # Code shape
//!
//! - Arguments occupy the first temporary slots; declared temporaries follow; inlined
//!   blocks append their parameters (as [`mt_bytecode::TempKind::Binding`] slots) and
//!   temporaries to the enclosing real scope. An assign-once or initialised temporary is a
//!   `Binding` slot written only by `popBindTemporary` (ADR-012 §3, §5); a `var` cell (and,
//!   under `#classic`, every plain temporary) is a `Temporary` slot.
//! - `ifTrue:`, `ifFalse:`, `ifTrue:ifFalse:`, `ifFalse:ifTrue:`, `and:`, `or:`,
//!   `whileTrue:`, `whileFalse:`, `whileTrue`, `whileFalse`, `repeat` and `to:do:` with
//!   literal blocks compile to jumps, as in every classic Smalltalk compiler; `to:do:`
//!   answers its receiver, the `while` forms answer nil, `repeat` never completes. So does
//!   `to:by:do:` with a literal step, an Integer or a Float other than zero, when its block makes no
//!   closure; with one, it is an ordinary send.
//! - `ifNil:`, `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:` with literal blocks (the
//!   not-nil arm without a parameter or with one, the receiver's binding) and a receiver other
//!   than `super` compile to `dup pushNil sendSpecial ==` and jumps, as in Pharo and VisualWorks
//!   (ADR-004's amendment of slice WS-K90): an identity test with nil, no message sent, so an
//!   override of these selectors is not reached from such a site; a missing arm answers the
//!   receiver. Non-literal arguments and other arities are ordinary sends.
//! - Binding blocks (`[:x | ...] value: e`, the `value:`-family up to four arguments and
//!   `valueWithArguments:` of a literal array) are inlined with their parameters as
//!   immutable bindings of the enclosing scope, initialised by `popBindTemporary`.
//!   Non-literal receivers and arity mismatches are ordinary sends. A binding block or a
//!   `to:do:` whose parameter a closure captures inside a loop is also an ordinary send, so
//!   that a captured immutable binding is never rebound (§6.8.4); so is any inline form whose
//!   re-executed block declares a binding temporary that a closure captures (ADR-012).
//! - `{ a. b }` compiles to `Array with: a with: b` (up to six elements) or `Array new: n`
//!   plus `at:put:`; `#( )` is a value, never constructed at run time (§1.11, ADR-042).
//! - Arithmetic and comparison selectors use `sendSpecial`; `super` sends use `superSend`.
//! - Globals and class variables are binding literals read and written with the global
//!   instructions; a class-side name declared `local`, `dynamic` or `once` is followed by a
//!   `value` send on a read and compiled as `value:` on a store (above).
//! - Every closure carries a capture manifest listing the outer slots it or a nested block
//!   uses, classified by slot kind, plus `self` when the receiver, an instance variable or
//!   `super` is used; `contains_lexical_nlr` is set when a `^` occurs lexically inside.
//!
//! # Invariants
//!
//! - Compilation never panics on any parseable input (property-tested against the Pharo 12
//!   sources, see `tests/pharo_sources.rs`).
//! - A tree is walked on a stack that is for its height ([`mt_syntax::nesting`]): every public
//!   function here that takes a node sees to it. An analysis for which the system gives no such stack
//!   finds nothing; the compilation reports it.
//! - Every compiled method verifies; the verifier runs on every result.
//! - A store into an argument, binding or reserved word is a compile error, never code.
//! - Under `#immutable`, every temporary the compiler accepts satisfies ADR-012 §2; under
//!   `#classic` the output is that of the pre-ADR-012 compiler.

pub mod bindings;
pub mod boundaries;
pub mod class_side;
pub mod codegen;
pub mod convert;
pub mod error;
pub mod plans;
pub mod scope;

pub use error::{CompileError, CompileErrorKind, PolicyRule};
pub use mt_syntax::{ClassSideForm, TemporariesPolicy};
pub use scope::{ClassContext, ClassVariable, GlobalNames, GlobalScope, PermissiveGlobals};

/// The class-side method the boot and `classDefine` generate from a class's `local`, `dynamic`
/// and `once` declarations (ADR-021 F.1): `initializeDeclaredBindings`, category `class
/// initialization`, run before the class-side `initialize`. Compiled on the class side under
/// this selector, a store into a declared name binds the facility itself instead of sending
/// `value:` to it — the one place the forms' desugaring does not apply.
pub const DECLARED_BINDINGS_SELECTOR: &str = "initializeDeclaredBindings";

pub use mt_bytecode::{CompiledBlock, CompiledMethod, disassemble_method};

use std::collections::BTreeSet;

use mt_syntax::Span;
use mt_syntax::ast::{self, DoItNode, Expression, MethodNode, Pragma, Statement, Temporary};
use mt_syntax::nesting::{NoStack, levels_here, on_own_stack};

use codegen::Compiler;

/// How to compile: the package policy for plain temporaries (ADR-012 §6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompileOptions {
    /// `#immutable` (the default) or `#classic`.
    pub temporaries: TemporariesPolicy,
}

impl CompileOptions {
    /// Options with the given policy.
    pub fn with_temporaries(temporaries: TemporariesPolicy) -> Self {
        Self { temporaries }
    }
}

/// Compiles a parsed method under the default policy (`#immutable`).
pub fn compile_method(
    node: &MethodNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    compile_method_with(node, class, globals, CompileOptions::default())
}

/// Compiles a parsed method under `options`.
pub fn compile_method_with(
    node: &MethodNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
    options: CompileOptions,
) -> Result<CompiledMethod, CompileError> {
    let unit = Unit::of_method(node);
    unit.compile(globals, |globals| {
        Compiler::new(class, globals, &node.selector, options.temporaries).compile_method(node)
    })
}

/// Compiles a doit into a `DoIt` method without arguments that answers the value of its
/// last statement (or nil when empty). Doits compile under `#immutable` (ADR-012 §6).
pub fn compile_doit(
    node: &DoItNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    compile_doit_with(node, class, globals, CompileOptions::default())
}

/// Compiles a doit under `options`; see [`compile_doit`].
pub fn compile_doit_with(
    node: &DoItNode,
    class: &ClassContext,
    globals: &dyn GlobalScope,
    options: CompileOptions,
) -> Result<CompiledMethod, CompileError> {
    let unit = Unit {
        temporaries: &node.temporaries,
        statements: &node.statements,
        pragmas: &[],
        span: node.span,
        levels: node.levels,
    };
    unit.compile(globals, |globals| {
        Compiler::new(class, globals, "DoIt", options.temporaries).compile_doit(node)
    })
}

/// What a method and a doit have in common for a compilation: the tree, and how high it is.
struct Unit<'n> {
    temporaries: &'n [Temporary],
    statements: &'n [Statement],
    pragmas: &'n [Pragma],
    span: Span,
    levels: u32,
}

impl<'n> Unit<'n> {
    fn of_method(node: &'n MethodNode) -> Self {
        Self {
            temporaries: &node.temporaries,
            statements: &node.statements,
            pragmas: &node.pragmas,
            span: node.span,
            levels: node.levels,
        }
    }

    /// Runs `compile` on a stack that is for the tree. `globals` may be a scope that only this
    /// thread can ask, an image's globals table, so what a compilation on another thread will ask
    /// it, the names in the tree, is asked here before.
    fn compile<T: Send>(
        &self,
        globals: &dyn GlobalScope,
        compile: impl FnOnce(&dyn GlobalScope) -> Result<T, CompileError> + Send,
    ) -> Result<T, CompileError> {
        if self.levels <= levels_here() {
            return compile(globals);
        }
        let no_stack = |no_stack: NoStack| {
            CompileError::new(CompileErrorKind::Limit, no_stack.to_string(), self.span)
        };
        let names = on_own_stack(|| self.names()).map_err(no_stack)?;
        let mut known = GlobalNames::new(names.into_iter().filter(|name| globals.is_global(name)));
        for argument in self.pragmas.iter().flat_map(|pragma| &pragma.arguments) {
            if let ast::Literal::Symbol(name) | ast::Literal::String(name) = argument
                && let Some(effect) = globals.primitive_effect(name)
            {
                known.declare_primitive(name.clone(), effect);
            }
        }
        on_own_stack(|| compile(&known)).map_err(no_stack)?
    }

    /// Every variable name used in the tree.
    fn names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for initialiser in self.temporaries.iter().filter_map(Temporary::initialiser) {
            collect_names(initialiser, &mut names);
        }
        collect_names_of(self.statements, &mut names);
        names
    }
}

fn syntax_error(error: mt_syntax::ParseError) -> CompileError {
    CompileError::new(CompileErrorKind::Syntax, error.message, error.span)
}

/// Parses and compiles a method under the default policy; a parse error becomes a
/// [`CompileErrorKind::Syntax`] error with the parser's span and message.
pub fn compile_method_source(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    compile_method_source_with(source, class, globals, CompileOptions::default())
}

/// Parses and compiles a method under `options`; see [`compile_method_source`].
pub fn compile_method_source_with(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
    options: CompileOptions,
) -> Result<CompiledMethod, CompileError> {
    let node = mt_syntax::parse_method(source).map_err(syntax_error)?;
    compile_method_with(&node, class, globals, options)
}

/// Parses and compiles a doit; see [`compile_method_source`].
pub fn compile_doit_source(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
) -> Result<CompiledMethod, CompileError> {
    compile_doit_source_with(source, class, globals, CompileOptions::default())
}

/// Parses and compiles a doit under `options`; see [`compile_doit_source`].
pub fn compile_doit_source_with(
    source: &str,
    class: &ClassContext,
    globals: &dyn GlobalScope,
    options: CompileOptions,
) -> Result<CompiledMethod, CompileError> {
    let node = mt_syntax::parse_doit(source).map_err(syntax_error)?;
    compile_doit_with(&node, class, globals, options)
}

/// The temporaries of `node` that the classic compile shares between evaluations of a
/// re-executed inlined block (a loop body or condition, or an inlined block inside one) while
/// a closure captures them: the converter keeps them `var`, because as bindings they would
/// make the block a real closure with one binding per evaluation (ADR-012, codegen module
/// documentation). Each is reported by the span of its name in the declaration.
///
/// The method is compiled under `#classic` against a context in which every name it uses
/// without declaring it is an instance variable (capitalised names are globals), so no class
/// context is needed; a method that does not compile under `#classic` for another reason
/// returns that error.
pub fn loop_shared_temporaries(node: &MethodNode) -> Result<Vec<Span>, CompileError> {
    let unit = Unit::of_method(node);
    unit.compile(&PermissiveGlobals, |_| {
        // Declared or not: a declared name shadows the instance variable of the same name, so
        // declared ones do no harm.
        let names = unit.names();
        let variable = |name: &&str| {
            let lower = name.chars().next().is_some_and(|c| !c.is_uppercase());
            lower && !mt_syntax::lexer::is_reserved_word(name)
        };
        let names: Vec<&str> = names.iter().map(String::as_str).filter(variable).collect();
        let class = ClassContext::new("Converted", &names, &[], false);
        let mut compiler = Compiler::new(
            &class,
            &PermissiveGlobals,
            &node.selector,
            TemporariesPolicy::Classic,
        );
        compiler.record_findings = true;
        compiler.compile_method(node)?;
        Ok(compiler.findings.loop_shared)
    })
}

/// Every variable name used in `statements`.
fn collect_names_of(statements: &[Statement], names: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            Statement::Expression(value) | Statement::Return { value, .. } => {
                collect_names(value, names)
            }
        }
    }
}

fn collect_names(expression: &Expression, names: &mut BTreeSet<String>) {
    let mut add = |name: &str| {
        if !names.contains(name) {
            names.insert(name.to_string());
        }
    };
    match expression {
        Expression::Literal { .. } => {}
        Expression::Variable(variable) => add(&variable.name),
        Expression::Assignment { target, value, .. } => {
            add(&target.name);
            collect_names(value, names);
        }
        Expression::Send {
            receiver,
            arguments,
            ..
        } => {
            collect_names(receiver, names);
            arguments.iter().for_each(|a| collect_names(a, names));
        }
        Expression::Cascade {
            receiver, messages, ..
        } => {
            collect_names(receiver, names);
            for message in messages {
                message
                    .arguments
                    .iter()
                    .for_each(|a| collect_names(a, names));
            }
        }
        Expression::Block(block) => {
            for temporary in &block.temporaries {
                if let Some(initialiser) = temporary.initialiser() {
                    collect_names(initialiser, names);
                }
            }
            collect_names_of(&block.statements, names);
        }
        Expression::BraceArray { elements, .. } => collect_names_of(elements, names),
    }
}
