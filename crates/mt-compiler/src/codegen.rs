//! Scope analysis and code generation from the AST to ADR-005 bytecode.
//!
//! One `Compiler` compiles one method or doit. It keeps a stack of *real scopes* (the
//! method and every block that becomes a closure); each real scope owns a temporary-slot
//! table, a literal frame, a code buffer, the stack-depth bookkeeping and the capture
//! bookkeeping for its manifest. Inlined blocks (`ifTrue:` and friends, binding blocks,
//! loop bodies) do not open a real scope: their parameters and temporaries become slots of
//! the enclosing real scope and their names are visible through a *frame* pushed for the
//! duration of the inlined body.
//!
//! Variable resolution walks frames innermost-first and real scopes innermost-first; a hit
//! `level` real scopes out is an outer access, and every real block scope between the use
//! and the owner records the dependency in its manifest (§6.8.3: nested dependencies
//! propagate outward).
//!
//! Which sends compile to control flow (ADR-004) is decided by their shape alone
//! (`Compiler::inline_form`):
//!
//! - `ifTrue:`, `ifFalse:`, `ifTrue:ifFalse:`, `ifFalse:ifTrue:`, `and:`, `or:` with
//!   literal zero-argument block arguments; `whileTrue:`, `whileFalse:`, `whileTrue`,
//!   `whileFalse`, `repeat` with literal zero-argument block receivers (and arguments);
//!   `to:do:` with a literal one-argument block; `to:by:do:` with such a block, a literal step
//!   other than zero and a receiver other than `super`.
//! - `ifNil:`, `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:` with literal block
//!   arguments — the nil arm without parameters, the not-nil arm without or with one — and a
//!   receiver other than `super` (ADR-004's amendment of slice WS-K90): the receiver is tested
//!   with `== nil` (`dup pushNil sendSpecial ==` and a conditional jump) and no message is sent.
//!   The not-nil arm's parameter binds the receiver as a [`TempKind::Binding`] slot, the standard
//!   form being `(x == nil) ifTrue: [ nil ] ifFalse: [ [ :y | body ] value: x ]` with `x`
//!   evaluated once; a missing arm answers the receiver, as `Object >> ifNil:` and
//!   `UndefinedObject >> ifNotNil:` do.
//! - A literal block receiver sent `value`, `value:` … `value:value:value:value:` or
//!   `valueWithArguments:` of a literal array, with matching arity, is a *binding block*:
//!   its parameters become immutable [`TempKind::Binding`] slots of the enclosing scope
//!   initialised by `popBindTemporary`.
//!
//! Inlining must not be seen. Each evaluation of a block is an activation with variables of its own
//! (§4.12.4), and a block of an inline form is merged into the real scope around it, its variables
//! slots of that scope. The temporaries among them are set to `nil` whenever the merged body is
//! entered, so it sees fresh ones as a real block would. That is enough until a closure keeps one
//! beyond the evaluation. So one rule holds for all forms (`Compiler::stays_a_closure`, which the
//! capture analysis uses too, so that "is this block a closure?" has one answer): **a block of an
//! inline form stays a closure when a closure in it captures a parameter or a temporary that it
//! declares, and a loop evaluates it** — it is the body or the condition of a loop, or lies inside
//! one. It is evaluated in its place, by `value` or `value:`, and the form around it is control flow
//! as before. For a binding block that is the send as written. A loop makes the closure once, before
//! its first round.
//!
//! # Temporaries as bindings (ADR-012)
//!
//! [`crate::bindings`] decides per declaration whether a temporary is a mutable cell
//! (`TempKind::Temporary`) or an immutable binding (`TempKind::Binding`). Code generation
//! follows the binding-block desugaring of ADR-012 §3 instruction for instruction:
//!
//! - the one assignment statement of an assign-once binding is `<expr> popBindTemporary`
//!   (`[:x | rest] value: expr`), followed by `pushTemporary` when the statement's value is the
//!   value of its block or doit (`[:x | x] value: expr`);
//! - an initialised binding is `<expr> popBindTemporary` at the start of its scope, in
//!   declaration order; an inlined block first resets its other temporaries to `nil`, so an
//!   initialiser sees fresh cells as in a real block's new frame;
//! - the `nil` reset of an inlined block's binding on entry is a `popBindTemporary` too, so the
//!   bytecode of a converted method equals its classic compile except for the `TEMPS` kinds,
//!   the manifest classification and `popStoreTemporary` → `popBindTemporary`.
//!
//! A captured binding must never be rebound (§6.8.4), which the rule above sees to. The inlining
//! decisions do not ask whether a temporary is a binding or a cell, so they are the same under
//! `#classic` and `#immutable`, and a converted method keeps its code.
//!
//! # Literal plans (ADR-022 J row 3, slice WS-B8.1)
//!
//! An operation takes its capture plan as its one `under:` argument (ADR-013 §1), and a literal
//! Symbol array there is the snapshot shorthand (ADR-013 §2). The standard form builds the plan
//! when it runs:
//!
//! ```smalltalk
//! [ total ] futureUnder: (CapturePlan snapshotting: #(total))
//! ```
//!
//! and the shortcut `[ total ] futureUnder: #(total)` means that plan — the façade's `asCapturePlan`
//! made it from the Array at every evaluation. The compiler builds it once instead: the plan
//! argument of an `under:` form (the last keyword `under:` after at least one other, or the one
//! keyword `<operation>Under:`, as [`crate::plans`]' checks read the selector; a private selector
//! is no operation) that is a literal array of Symbols compiles to a [`Literal::CapturePlan`]
//! pushed by `pushLiteral`, which the lowering makes the completed `CapturePlan` value the standard
//! form answers. The names are merged as `CapturePlan` merges them, first occurrence kept, and
//! equal plans of one frame share its slot as every equal literal does. A literal array with any
//! element that is not a Symbol, an argument that is not a literal (a variable, `CapturePlan
//! snapshotting: #(total)` itself, `#(a) asCapturePlan , other`) and every other position keep
//! their code: the standard form stays a send evaluated when it runs, since folding a send would
//! hide a later code modification of `CapturePlan` from the methods compiled before it (§28.3).
//! The in-image compiler (`Kernel-Compiler`'s `CodeGenerator`) makes the same decision and the
//! bootstrap fixpoint compares the two (ADR-021 B.4).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use mt_bytecode::{
    CaptureEntry, CaptureKind, CaptureManifest, CompiledBlock, CompiledMethod, EffectCategory,
    HomeDescriptor, Instruction, Literal, NO_PART_OF_A_NAME, PragmaDecl, PrimitiveDecl, SourceSpan,
    SpecialSelector, TempDecl, TempKind, VerifyOptions, is_plain_name, verify_method_with,
};
use std::collections::BTreeSet;

use mt_syntax::ast::{
    self, BlockNode, DoItNode, Expression, MessageKind, MethodNode, Pragma, Statement, Temporary,
    Variable,
};
use mt_syntax::lexer::is_reserved_word;
use mt_syntax::{ClassSideForm, Span, TemporariesPolicy};

use crate::DECLARED_BINDINGS_SELECTOR;
use crate::bindings::{BindingAnalysis, Verdict, doit_analysis, method_analysis};
use crate::error::{CompileError, CompileErrorKind, PolicyRule};
use crate::scope::{ClassContext, GlobalScope};

type Result<T> = std::result::Result<T, CompileError>;

/// The one message a class-side name declared `dynamic` receives as the facility rather than
/// as its value (ADR-021 F.1): `Current value: x during: [ ... ]` binds an extent.
const DYNAMIC_EXTENT_SELECTOR: &str = "value:during:";

/// The protected selectors of every class (§1.7.4): operations of the runtime, which answers each
/// before any lookup, and the methods of no class ([`PolicyRule::IdentityDefinition`]).
const PROTECTED_SELECTORS: [&str; 4] = ["==", "~~", "~=", "identityHash"];

/// Slots and literals are addressed with `u16` operands.
const MAX_SLOTS: usize = u16::MAX as usize;
const MAX_LITERALS: usize = u16::MAX as usize;
const MAX_JUMP: usize = u16::MAX as usize;

/// The most entries that the manifests of a method have together for its variables. A variable has
/// an entry in every block between its use and its scope (§6.8.3), so blocks one in another, whose
/// innermost uses the variables of all of them, have as many as the square of the depth.
const MAX_CAPTURES: usize = 1 << 20;

/// The most bytes of names that the code of a method keeps beside those in its source, counting each
/// name longer than [`SHORT_NAME`] wherever it is kept: that of a variable in every block that
/// captures it, the class's and the selector in every block, and that of the class that declares a
/// class variable in every literal frame with the variable. A source has a long name once, and room
/// for very many blocks beside it.
const MAX_NAMES: usize = 32 << 20;

/// A name of up to so many bytes takes no more than the entry that holds it.
const SHORT_NAME: usize = 64;

/// Whether an expression left one value on the stack or control never continues past it
/// (every path returned or loops forever).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Value,
    Diverges,
}

/// Names visible in one inlined region, mapped to slots of the enclosing real scope.
#[derive(Default)]
struct Frame {
    names: Vec<(String, u16)>,
}

impl Frame {
    fn lookup(&self, name: &str) -> Option<u16> {
        self.names
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, slot)| *slot)
    }
}

/// A method or closure scope under construction.
struct Scope {
    is_block: bool,
    temps: Vec<TempDecl>,
    frames: Vec<Frame>,
    code: Vec<u8>,
    literals: Vec<Literal>,
    /// Debug rendering of each non-block literal → its index, for deduplication.
    literal_keys: HashMap<String, u16>,
    depth: i32,
    max_depth: i32,
    /// Outer dependencies `(level, slot)` → kind, relative to this scope (§6.8.3).
    captures: BTreeMap<(u16, u16), CaptureKind>,
    uses_self: bool,
    has_nlr: bool,
    /// Whether the code emitted so far has a non-local return, here or in a nested block.
    returns_home: bool,
    /// Nesting of inlined loop bodies being compiled in this scope.
    loop_depth: Cell<u32>,
    hidden: u32,
    /// Slots of assign-once bindings (ADR-012): their one assignment statement binds them.
    assign_once: BTreeSet<u16>,
}

impl Scope {
    fn new(is_block: bool) -> Self {
        Self {
            is_block,
            temps: Vec::new(),
            frames: vec![Frame::default()],
            code: Vec::new(),
            literals: Vec::new(),
            literal_keys: HashMap::new(),
            depth: 0,
            max_depth: 0,
            captures: BTreeMap::new(),
            uses_self: false,
            has_nlr: false,
            returns_home: false,
            loop_depth: Cell::new(0),
            hidden: 0,
            assign_once: BTreeSet::new(),
        }
    }

    fn lookup(&self, name: &str) -> Option<u16> {
        self.frames.iter().rev().find_map(|f| f.lookup(name))
    }
}

/// How a variable name resolved.
enum Binding {
    Temp {
        level: u16,
        slot: u16,
        kind: TempKind,
    },
    InstanceVariable(u16),
    Global(Literal),
    SelfRef,
    Super,
    ThisContext,
    Constant(Instruction),
}

/// Arguments of an inlined binding block.
pub(crate) enum BindingArgs<'a> {
    Expressions(&'a [Expression]),
    Literals(&'a [ast::Literal], Span),
}

/// A send that compiles to control flow instead of a message.
pub(crate) enum InlineForm<'a> {
    IfTrue {
        cond: &'a Expression,
        then: &'a BlockNode,
    },
    IfFalse {
        cond: &'a Expression,
        otherwise: &'a BlockNode,
    },
    IfTrueIfFalse {
        cond: &'a Expression,
        then: &'a BlockNode,
        otherwise: &'a BlockNode,
    },
    And {
        cond: &'a Expression,
        then: &'a BlockNode,
    },
    Or {
        cond: &'a Expression,
        otherwise: &'a BlockNode,
    },
    While {
        cond: &'a BlockNode,
        body: Option<&'a BlockNode>,
        while_true: bool,
    },
    Repeat {
        body: &'a BlockNode,
    },
    /// `to:do:`, and `to:by:do:` with a literal step.
    ToDo {
        start: &'a Expression,
        limit: &'a Expression,
        step: Option<Step<'a>>,
        body: &'a BlockNode,
    },
    BindingBlock {
        block: &'a BlockNode,
        args: BindingArgs<'a>,
    },
    /// `ifNil:`, `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:`: an identity test of the
    /// receiver with nil (`== nil`), never a send of the message; the arms in source order.
    IfNil {
        receiver: &'a Expression,
        first: NilArm<'a>,
        second: Option<NilArm<'a>>,
    },
}

/// The literal step of an inlined `to:by:do:`. Its sign, which the method looks at when it runs,
/// is known to the compiler and decides which comparison ends the loop.
#[derive(Clone, Copy)]
pub(crate) struct Step<'a> {
    literal: &'a ast::Literal,
    span: Span,
    down: bool,
}

/// The step that `expression` is: an Integer that is a SmallInteger, or a Float. Zero, for which the
/// method signals an error, is none.
fn literal_step(expression: &Expression) -> Option<Step<'_>> {
    let Expression::Literal {
        value: literal,
        span,
    } = expression
    else {
        return None;
    };
    let sign = match literal {
        ast::Literal::Integer {
            value: Some(value), ..
        } if (-(1 << 62)..1 << 62).contains(value) => value.cmp(&0),
        ast::Literal::Float { value, .. } => value.partial_cmp(&0.0)?,
        _ => return None,
    };
    (sign != Ordering::Equal).then_some(Step {
        literal,
        span: *span,
        down: sign == Ordering::Less,
    })
}

/// One arm of an inlined `ifNil:` form: the block and whether it runs when the receiver is nil.
/// A not-nil arm's parameter, if it has one, is bound to the receiver.
#[derive(Clone, Copy)]
pub(crate) struct NilArm<'a> {
    pub(crate) block: &'a BlockNode,
    when_nil: bool,
}

/// Slots introduced by an inlined block.
struct InlinedFrame {
    params: Vec<u16>,
    temps: Vec<u16>,
}

/// How `to:do:` evaluates its block in each round.
enum Round {
    /// Its body lies in the loop, with the frame opened for it.
    Merged(InlinedFrame),
    /// It stays a closure, which the hidden slot holds.
    Evaluated(u16),
}

/// Whether each block looked at so far that a loop evaluates stays a closure, by its address in the
/// tree, which stays where it is while its unit is compiled.
type Decisions = HashMap<*const BlockNode, bool>;

/// Compiles one method or doit.
pub(crate) struct Compiler<'a> {
    class: &'a ClassContext,
    globals: &'a dyn GlobalScope,
    class_name: String,
    selector: String,
    scopes: Vec<Scope>,
    policy: TemporariesPolicy,
    /// How many entries the unit's manifests have so far ([`MAX_CAPTURES`]).
    captures: usize,
    /// How many bytes of names the unit's code keeps so far ([`MAX_NAMES`]).
    names: usize,
    /// The ADR-012 analysis of the unit being compiled.
    analysis: BindingAnalysis,
    /// What [`Self::stays_a_closure`] decided for the unit's blocks.
    closures: RefCell<Decisions>,
    /// What [`Self::names_this_context`] found in the unit's blocks.
    context_namers: RefCell<Decisions>,
    /// Whether a class-side name declared `local`, `dynamic` or `once` compiles as the plain
    /// binding instead of the facility's `value`/`value:` (ADR-021 F.1): true only for the
    /// class-side [`DECLARED_BINDINGS_SELECTOR`], which binds the facilities themselves.
    binds_facilities: bool,
}

fn literal_block(expression: &Expression, params: usize) -> Option<&BlockNode> {
    match expression {
        Expression::Block(block) if block.arguments.len() == params => Some(block),
        _ => None,
    }
}

fn is_super(expression: &Expression) -> bool {
    matches!(expression, Expression::Variable(v) if v.name == "super")
}

/// The inline form that a send has by its shape.
pub(crate) fn inline_shape<'b>(
    receiver: &'b Expression,
    selector: &str,
    arguments: &'b [Expression],
) -> Option<InlineForm<'b>> {
    let argument_block = |i: usize| literal_block(&arguments[i], 0);
    Some(match (selector, arguments.len()) {
        ("ifTrue:", 1) => InlineForm::IfTrue {
            cond: receiver,
            then: argument_block(0)?,
        },
        ("ifFalse:", 1) => InlineForm::IfFalse {
            cond: receiver,
            otherwise: argument_block(0)?,
        },
        ("ifTrue:ifFalse:", 2) => InlineForm::IfTrueIfFalse {
            cond: receiver,
            then: argument_block(0)?,
            otherwise: argument_block(1)?,
        },
        ("ifFalse:ifTrue:", 2) => InlineForm::IfTrueIfFalse {
            cond: receiver,
            then: argument_block(1)?,
            otherwise: argument_block(0)?,
        },
        ("and:", 1) => InlineForm::And {
            cond: receiver,
            then: argument_block(0)?,
        },
        ("or:", 1) => InlineForm::Or {
            cond: receiver,
            otherwise: argument_block(0)?,
        },
        ("whileTrue:" | "whileFalse:", 1) => InlineForm::While {
            cond: literal_block(receiver, 0)?,
            body: Some(argument_block(0)?),
            while_true: selector == "whileTrue:",
        },
        ("whileTrue" | "whileFalse", 0) => InlineForm::While {
            cond: literal_block(receiver, 0)?,
            body: None,
            while_true: selector == "whileTrue",
        },
        ("repeat", 0) => InlineForm::Repeat {
            body: literal_block(receiver, 0)?,
        },
        ("to:do:", 2) => {
            let body = literal_block(&arguments[1], 1)?;
            InlineForm::ToDo {
                start: receiver,
                limit: &arguments[0],
                step: None,
                body,
            }
        }
        // `super to: 9 by: 2 do: [ … ]` stays a super send, as `super ifNil: [ … ]` does.
        ("to:by:do:", 3) if !is_super(receiver) => {
            let body = literal_block(&arguments[2], 1)?;
            InlineForm::ToDo {
                start: receiver,
                limit: &arguments[0],
                step: Some(literal_step(&arguments[1])?),
                body,
            }
        }
        (
            "value" | "value:" | "value:value:" | "value:value:value:" | "value:value:value:value:",
            n,
        ) => {
            let block = literal_block(receiver, n)?;
            InlineForm::BindingBlock {
                block,
                args: BindingArgs::Expressions(arguments),
            }
        }
        ("valueWithArguments:", 1) => {
            let Expression::Literal {
                value: ast::Literal::Array(items),
                span,
            } = &arguments[0]
            else {
                return None;
            };
            let block = literal_block(receiver, items.len())?;
            InlineForm::BindingBlock {
                block,
                args: BindingArgs::Literals(items, *span),
            }
        }
        // `super ifNil: [ … ]` stays a super send: inlined, `super` would be a value.
        ("ifNil:", 1) if !is_super(receiver) => InlineForm::IfNil {
            receiver,
            first: nil_arm(&arguments[0])?,
            second: None,
        },
        ("ifNotNil:", 1) if !is_super(receiver) => InlineForm::IfNil {
            receiver,
            first: not_nil_arm(&arguments[0])?,
            second: None,
        },
        ("ifNil:ifNotNil:", 2) if !is_super(receiver) => InlineForm::IfNil {
            receiver,
            first: nil_arm(&arguments[0])?,
            second: Some(not_nil_arm(&arguments[1])?),
        },
        ("ifNotNil:ifNil:", 2) if !is_super(receiver) => InlineForm::IfNil {
            receiver,
            first: not_nil_arm(&arguments[0])?,
            second: Some(nil_arm(&arguments[1])?),
        },
        _ => return None,
    })
}

/// The nil arm of an `ifNil:` form: a literal block without parameters.
fn nil_arm<'b>(argument: &'b Expression) -> Option<NilArm<'b>> {
    Some(NilArm {
        block: literal_block(argument, 0)?,
        when_nil: true,
    })
}

/// The not-nil arm of an `ifNil:` form: a literal block without parameters or with one, the
/// receiver's binding — `x ifNotNil: [ :y | body ]` is `[ :y | body ] value: x` when `x` is
/// not nil, so the parameter follows the binding-block rule (inside a loop, a parameter a
/// closure captures makes the form a send).
fn not_nil_arm<'b>(argument: &'b Expression) -> Option<NilArm<'b>> {
    let block = match argument {
        Expression::Block(block) if block.arguments.len() <= 1 => block,
        _ => return None,
    };
    Some(NilArm {
        block,
        when_nil: false,
    })
}

/// The capture-plan literal the argument `index` of a message `selector` compiles to (ADR-022
/// J row 3; see the module documentation): `Some` for the plan argument of an `under:` form
/// written as a literal array of Symbols, its names merged in first-occurrence order.
pub(crate) fn plan_literal(selector: &str, index: usize, argument: &Expression) -> Option<Literal> {
    if !selector.ends_with(':') {
        return None;
    }
    let keywords: Vec<&str> = selector.split_inclusive(':').collect();
    if crate::plans::under_index(&keywords)? != index {
        return None;
    }
    let Expression::Literal {
        value: ast::Literal::Array(items),
        ..
    } = argument
    else {
        return None;
    };
    let mut names: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        let ast::Literal::Symbol(name) = item else {
            return None;
        };
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    Some(Literal::CapturePlan(names))
}

/// The literal a compiled method's literal frame holds for the parsed literal `literal`, exactly
/// as the code generator converts it (`PushLiteral`; `nil`, `true` and `false` are pushed by
/// their own instructions and never reach the frame). `mt_boot` finds a declared rule's value in
/// the generated `initializeDeclaredBindings` with it (ADR-021 C.8 (a′); slice WS-A11.1).
pub fn literal_of(literal: &ast::Literal) -> Literal {
    convert_literal(literal)
}

fn convert_literal(literal: &ast::Literal) -> Literal {
    match literal {
        ast::Literal::Integer { text, value } => Literal::Integer {
            text: text.clone(),
            value: *value,
        },
        ast::Literal::Float { text, value } => Literal::Float {
            text: text.clone(),
            value: *value,
        },
        ast::Literal::ScaledDecimal { text, scale } => Literal::ScaledDecimal {
            text: text.clone(),
            scale: *scale,
        },
        ast::Literal::String(s) => Literal::String(s.clone()),
        ast::Literal::Symbol(s) => Literal::Symbol(s.clone()),
        ast::Literal::Character(c) => Literal::Character(*c),
        ast::Literal::Array(items) => Literal::Array(items.iter().map(convert_literal).collect()),
        ast::Literal::ByteArray(bytes) => Literal::ByteArray(bytes.clone()),
        ast::Literal::True => Literal::True,
        ast::Literal::False => Literal::False,
        ast::Literal::Nil => Literal::Nil,
    }
}

fn span_of(span: Span) -> SourceSpan {
    SourceSpan::new(span.start, span.end)
}

impl<'a> Compiler<'a> {
    pub(crate) fn new(
        class: &'a ClassContext,
        globals: &'a dyn GlobalScope,
        selector: &str,
        policy: TemporariesPolicy,
    ) -> Self {
        Self {
            class,
            globals,
            class_name: class.method_class_name(),
            selector: selector.to_string(),
            scopes: Vec::new(),
            policy,
            captures: 0,
            names: 0,
            analysis: BindingAnalysis::default(),
            closures: RefCell::default(),
            context_namers: RefCell::default(),
            binds_facilities: class.is_meta && selector == DECLARED_BINDINGS_SELECTOR,
        }
    }

    // ----- entry points -----------------------------------------------------------------

    /// Compiles a method; a violation of the binding rule (ADR-012 §2) is reported once the
    /// rest of the method compiled, so other errors come first.
    pub(crate) fn compile_method(&mut self, node: &MethodNode) -> Result<CompiledMethod> {
        self.check_identity_definition(node)?;
        self.analysis = method_analysis(node, self.policy);
        self.closures.get_mut().clear();
        self.captures = 0;
        self.names = 0;
        let method = self.method(node)?;
        self.check_bindings()?;
        Ok(method)
    }

    /// §1.7.4: `==`, `~~`, `~=` and `identityHash` are operations of the runtime, answered before
    /// any lookup for every receiver, so a method of one of them is refused in every class —
    /// `Object` and the metaclasses included —, before anything else of the method is looked at, at
    /// the pattern's span (`Kernel-Compiler`'s `CodeGenerator >> checkIdentityDefinition:` refuses
    /// it alike). `=` and `hash` of a class of the value branch are refused where the branch is
    /// known: by the boot planner and by the method installation.
    fn check_identity_definition(&self, node: &MethodNode) -> Result<()> {
        if !PROTECTED_SELECTORS.contains(&node.selector.as_str()) {
            return Ok(());
        }
        let selector_end = node.span.start + node.selector.len();
        let end = node.arguments.last().map_or(selector_end, |a| a.span.end);
        Err(CompileError::policy(
            PolicyRule::IdentityDefinition,
            format!(
                "{} cannot be defined in {}: ==, ~~, ~= and identityHash are operations of the \
                 runtime, answered before any lookup, and no class defines them",
                node.selector, self.class_name
            ),
            Span {
                start: node.span.start,
                end,
            },
        ))
    }

    fn check_bindings(&self) -> Result<()> {
        match self.analysis.first_violation() {
            Some(violation) => Err(CompileError::policy(
                violation.rule,
                violation.message.clone(),
                violation.span,
            )),
            None => Ok(()),
        }
    }

    fn method(&mut self, node: &MethodNode) -> Result<CompiledMethod> {
        let (primitive, pragmas) = self.pragmas(&node.pragmas)?;
        self.scopes.push(Scope::new(false));
        self.declare(&node.arguments, TempKind::Argument)?;
        self.declare_temporaries(&node.temporaries)?;
        if let Some(primitive) = &primitive
            && let Some(error_variable) = &primitive.error_variable
            && self.scope().lookup(error_variable).is_none()
        {
            self.add_slot(error_variable, TempKind::Temporary, node.span)?;
        }
        self.initialise(&node.temporaries)?;
        self.method_body(&node.statements)?;
        let scope = self.scopes.pop().expect("method scope");
        let method = CompiledMethod {
            selector: self.selector.clone(),
            class_name: self.class_name.clone(),
            num_args: node.arguments.len() as u16,
            num_temps: scope.temps.len() as u16,
            max_stack: scope.max_depth as u16,
            temps: scope.temps,
            literals: scope.literals,
            bytecodes: scope.code,
            primitive,
            pragmas,
            source_span: span_of(node.span),
        };
        self.verify(method, node.span)
    }

    pub(crate) fn compile_doit(&mut self, node: &DoItNode) -> Result<CompiledMethod> {
        self.analysis = doit_analysis(node, self.policy);
        self.closures.get_mut().clear();
        self.captures = 0;
        self.names = 0;
        let method = self.doit(node)?;
        self.check_bindings()?;
        Ok(method)
    }

    fn doit(&mut self, node: &DoItNode) -> Result<CompiledMethod> {
        self.scopes.push(Scope::new(false));
        self.declare_temporaries(&node.temporaries)?;
        self.initialise(&node.temporaries)?;
        self.doit_body(&node.statements)?;
        let scope = self.scopes.pop().expect("doit scope");
        let method = CompiledMethod {
            selector: self.selector.clone(),
            class_name: self.class_name.clone(),
            num_args: 0,
            num_temps: scope.temps.len() as u16,
            max_stack: scope.max_depth as u16,
            temps: scope.temps,
            literals: scope.literals,
            bytecodes: scope.code,
            primitive: None,
            pragmas: Vec::new(),
            source_span: span_of(node.span),
        };
        self.verify(method, node.span)
    }

    fn verify(&self, method: CompiledMethod, span: Span) -> Result<CompiledMethod> {
        let options = VerifyOptions {
            instance_variables: Some(self.class.instance_variables.len() as u16),
        };
        match verify_method_with(&method, options) {
            Ok(()) => Ok(method),
            Err(error) => Err(CompileError::new(
                CompileErrorKind::Verifier(error.kind),
                format!("generated code failed verification: {error}"),
                span,
            )),
        }
    }

    // ----- pragmas ----------------------------------------------------------------------

    fn pragmas(&self, pragmas: &[Pragma]) -> Result<(Option<PrimitiveDecl>, Vec<PragmaDecl>)> {
        let mut primitive: Option<PrimitiveDecl> = None;
        let mut others = Vec::new();
        for pragma in pragmas {
            if !pragma.selector.starts_with("primitive:") {
                others.push(PragmaDecl {
                    selector: pragma.selector.clone(),
                    arguments: pragma.arguments.iter().map(convert_literal).collect(),
                });
                continue;
            }
            if primitive.is_some() {
                return Err(CompileError::new(
                    CompileErrorKind::InvalidPragma,
                    "a method declares at most one primitive",
                    pragma.span,
                ));
            }
            primitive = Some(self.primitive(pragma)?);
        }
        Ok((primitive, others))
    }

    fn primitive(&self, pragma: &Pragma) -> Result<PrimitiveDecl> {
        let invalid = |message: String| {
            CompileError::new(CompileErrorKind::InvalidPragma, message, pragma.span)
        };
        // The disassembly writes the three names without quotes.
        let plain = |name: &str, keyword: &str| {
            if is_plain_name(name, NO_PART_OF_A_NAME) {
                return Ok(name.to_string());
            }
            Err(invalid(format!(
                "{keyword} expects a name without white space, control characters and \
                 {NO_PART_OF_A_NAME}"
            )))
        };
        let name_of = |literal: &ast::Literal, keyword: &str| match literal {
            ast::Literal::Symbol(s) | ast::Literal::String(s) if !s.is_empty() => plain(s, keyword),
            other => Err(invalid(format!(
                "{keyword} expects a symbol, found {other:?}"
            ))),
        };
        let keywords: Vec<&str> = pragma.selector.split_inclusive(':').collect();
        let mut arguments = pragma.arguments.iter();
        let name = match arguments.next() {
            Some(ast::Literal::Integer { text, .. }) => {
                return Err(CompileError::policy(
                    PolicyRule::NumberedPrimitive,
                    format!(
                        "primitive {text} is numbered; ManyTalk primitives are named (<primitive: #name module: #Module>)"
                    ),
                    pragma.span,
                ));
            }
            Some(literal) => name_of(literal, "primitive:")?,
            None => return Err(invalid("primitive: needs a name".to_string())),
        };
        let mut module = None;
        let mut declared_effect = None;
        let mut error_variable = None;
        for (keyword, argument) in keywords.iter().skip(1).zip(arguments) {
            match *keyword {
                // Pharo writes `module: ''` for a primitive of the VM itself.
                "module:" => match argument {
                    ast::Literal::String(s) if s.is_empty() => module = None,
                    _ => module = Some(name_of(argument, keyword)?),
                },
                "effect:" => {
                    let symbol = name_of(argument, keyword)?;
                    declared_effect =
                        Some(EffectCategory::from_symbol(&symbol).ok_or_else(|| {
                            let known: Vec<&str> =
                                EffectCategory::ALL.iter().map(|c| c.symbol()).collect();
                            invalid(format!(
                                "unknown effect category #{symbol}; expected one of {}",
                                known.join(", ")
                            ))
                        })?);
                }
                "error:" => match argument {
                    ast::Literal::Symbol(name) if !name.is_empty() => {
                        error_variable = Some(plain(name, keyword)?);
                    }
                    other => {
                        return Err(invalid(format!(
                            "error: expects a variable name, found {other:?}"
                        )));
                    }
                },
                other => {
                    return Err(invalid(format!(
                        "unknown primitive pragma keyword {other} (expected module:, effect: or error:)"
                    )));
                }
            }
        }
        let known_effect = self.globals.primitive_effect(&name);
        let effect = match (declared_effect, known_effect) {
            (Some(declared), Some(known)) if declared != known => {
                return Err(invalid(format!(
                    "primitive {name} is declared #{} but the primitive table says #{}",
                    declared.symbol(),
                    known.symbol()
                )));
            }
            (Some(effect), _) | (None, Some(effect)) => effect,
            (None, None) => EffectCategory::Unclassified,
        };
        Ok(PrimitiveDecl {
            name,
            module,
            effect,
            error_variable,
        })
    }

    // ----- scopes, slots, literals, emission --------------------------------------------

    fn scope(&self) -> &Scope {
        self.scopes.last().expect("a scope is open")
    }

    fn scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("a scope is open")
    }

    fn depth(&self) -> i32 {
        self.scope().depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.scope_mut().depth = depth;
    }

    fn pc(&self) -> usize {
        self.scope().code.len()
    }

    fn add_slot(&mut self, name: &str, kind: TempKind, span: Span) -> Result<u16> {
        let scope = self.scope_mut();
        if scope.temps.len() >= MAX_SLOTS {
            return Err(CompileError::new(
                CompileErrorKind::Limit,
                format!("too many temporaries (at most {MAX_SLOTS})"),
                span,
            ));
        }
        let slot = scope.temps.len() as u16;
        scope.temps.push(TempDecl::new(name, kind));
        scope
            .frames
            .last_mut()
            .expect("a frame is open")
            .names
            .push((name.to_string(), slot));
        Ok(slot)
    }

    fn hidden_slot(&mut self, base: &str, span: Span) -> Result<u16> {
        let scope = self.scope_mut();
        scope.hidden += 1;
        let name = format!("{base}#{}", scope.hidden);
        self.add_slot(&name, TempKind::Temporary, span)
    }

    /// Declares variables in the current frame, rejecting duplicates within the frame.
    fn declare(&mut self, variables: &[Variable], kind: TempKind) -> Result<()> {
        for variable in variables {
            if is_reserved_word(&variable.name) {
                return Err(CompileError::policy(
                    PolicyRule::CannotStoreIntoReservedWord,
                    format!("{} cannot be declared as a variable", variable.name),
                    variable.span,
                ));
            }
            let frame = self.scope().frames.last().expect("a frame is open");
            if frame.lookup(&variable.name).is_some() {
                return Err(CompileError::new(
                    CompileErrorKind::DuplicateVariable,
                    format!("{} is already declared in this scope", variable.name),
                    variable.span,
                ));
            }
            self.add_slot(&variable.name, kind, variable.span)?;
        }
        Ok(())
    }

    /// The slot kind of a declared temporary: a binding when the analysis says so (ADR-012),
    /// otherwise a mutable cell (a `var`, a `#classic` plain temporary, or a violation, which
    /// the compiler reports after code generation).
    fn temporary_kind(&self, temporary: &Temporary) -> TempKind {
        match self.analysis.verdict(temporary.variable.span) {
            Some(verdict) if verdict.is_binding() => TempKind::Binding,
            _ => TempKind::Temporary,
        }
    }

    /// Declares a temporaries bar in the current frame with the kinds the analysis decided.
    fn declare_temporaries(&mut self, temporaries: &[Temporary]) -> Result<()> {
        for temporary in temporaries {
            let kind = self.temporary_kind(temporary);
            self.declare(std::slice::from_ref(&temporary.variable), kind)?;
            if matches!(
                self.analysis.verdict(temporary.variable.span),
                Some(Verdict::Bound { .. })
            ) {
                let slot = self
                    .scope()
                    .lookup(temporary.name())
                    .expect("just declared");
                self.scope_mut().assign_once.insert(slot);
            }
        }
        Ok(())
    }

    /// Stores the value on top of the stack into `slot` of the current frame: a bind for a
    /// binding slot, a store for a cell.
    fn pop_into(&mut self, slot: u16) {
        let kind = self.scope().temps[usize::from(slot)].kind;
        self.emit(if kind == TempKind::Binding {
            Instruction::PopBindTemporary(slot)
        } else {
            Instruction::PopStoreTemporary(slot)
        });
    }

    /// Runs the initialisers of a real scope's temporaries in declaration order (ADR-012 §3:
    /// `| x := e | rest` is `[:x | rest] value: e`).
    fn initialise(&mut self, temporaries: &[Temporary]) -> Result<()> {
        for temporary in temporaries {
            if let Some(initialiser) = temporary.initialiser() {
                let slot = self
                    .scope()
                    .lookup(temporary.name())
                    .expect("declared before the initialisers");
                self.initialise_slot(slot, initialiser)?;
            }
        }
        Ok(())
    }

    fn initialise_slot(&mut self, slot: u16, initialiser: &Expression) -> Result<()> {
        let depth = self.depth();
        if self.expression(initialiser)? == Flow::Value {
            self.pop_into(slot);
        } else {
            self.set_depth(depth);
        }
        Ok(())
    }

    /// The index of `literal` in the current literal frame, adding it when new. Equal
    /// literals share one slot; blocks are never shared.
    fn literal_index(&mut self, literal: Literal, span: Span) -> Result<u16> {
        let scope = self.scope_mut();
        let key = match literal {
            Literal::Block(_) => None,
            ref other => Some(format!("{other:?}")),
        };
        if let Some(key) = &key
            && let Some(index) = scope.literal_keys.get(key)
        {
            return Ok(*index);
        }
        if scope.literals.len() >= MAX_LITERALS {
            return Err(CompileError::new(
                CompileErrorKind::Limit,
                format!("too many literals (at most {MAX_LITERALS})"),
                span,
            ));
        }
        if let Literal::ClassVariable { class_name, .. } = &literal {
            self.keep_name(class_name.len(), 1, span)?;
        }
        let scope = self.scope_mut();
        let index = scope.literals.len() as u16;
        scope.literals.push(literal);
        if let Some(key) = key {
            scope.literal_keys.insert(key, index);
        }
        Ok(index)
    }

    fn emit(&mut self, instruction: Instruction) {
        let (pops, pushes) = instruction.stack_effect();
        let scope = self.scope_mut();
        scope.depth -= i32::from(pops);
        debug_assert!(scope.depth >= 0, "stack underflow emitting {instruction}");
        scope.depth += i32::from(pushes);
        scope.max_depth = scope.max_depth.max(scope.depth);
        instruction.encode(&mut scope.code);
    }

    /// Emits a forward jump with a placeholder distance; returns its pc for patching.
    fn emit_jump(&mut self, make: fn(u16) -> Instruction) -> usize {
        let pc = self.pc();
        self.emit(make(0));
        pc
    }

    /// Makes the forward jump at `jump_pc` target the current pc.
    fn patch_jump(&mut self, jump_pc: usize, span: Span) -> Result<()> {
        let distance = self.pc() - (jump_pc + 3);
        if distance > MAX_JUMP {
            return Err(CompileError::new(
                CompileErrorKind::Limit,
                format!("jump of {distance} bytes exceeds the {MAX_JUMP}-byte limit"),
                span,
            ));
        }
        let bytes = (distance as u16).to_le_bytes();
        let code = &mut self.scope_mut().code;
        code[jump_pc + 1] = bytes[0];
        code[jump_pc + 2] = bytes[1];
        Ok(())
    }

    fn emit_jump_backward(&mut self, target: usize, span: Span) -> Result<()> {
        let distance = self.pc() + 3 - target;
        if distance > MAX_JUMP {
            return Err(CompileError::new(
                CompileErrorKind::Limit,
                format!("backward jump of {distance} bytes exceeds the {MAX_JUMP}-byte limit"),
                span,
            ));
        }
        self.emit(Instruction::JumpBackward(distance as u16));
        Ok(())
    }

    fn mark_self_use(&mut self) {
        for scope in &mut self.scopes {
            if scope.is_block {
                scope.uses_self = true;
            }
        }
    }

    fn mark_non_local_return(&mut self) {
        for scope in &mut self.scopes {
            if scope.is_block {
                scope.has_nlr = true;
            }
        }
    }

    fn in_loop(&self) -> bool {
        self.scope().loop_depth.get() > 0
    }

    /// What `look` finds in a block that a loop evaluates: the analysis is there where code
    /// generation will be when it comes to the block.
    fn within_loop(&self, look: impl FnOnce() -> bool) -> bool {
        let depth = &self.scope().loop_depth;
        depth.set(depth.get() + 1);
        let found = look();
        depth.set(depth.get() - 1);
        found
    }

    /// Counts a name of `bytes` bytes that the code keeps `times` times ([`MAX_NAMES`]).
    fn keep_name(&mut self, bytes: usize, times: usize, span: Span) -> Result<()> {
        if bytes <= SHORT_NAME {
            return Ok(());
        }
        self.names = self.names.saturating_add(bytes.saturating_mul(times));
        if self.names > MAX_NAMES {
            return Err(CompileError::new(
                CompileErrorKind::Limit,
                format!(
                    "names too long (at most {MAX_NAMES} bytes together, one of more than \
                     {SHORT_NAME} counted in every block that keeps it)"
                ),
                span,
            ));
        }
        Ok(())
    }

    // ----- variables --------------------------------------------------------------------

    fn resolve(&mut self, variable: &Variable) -> Result<Binding> {
        let name = variable.name.as_str();
        match name {
            "self" => return Ok(Binding::SelfRef),
            "super" => return Ok(Binding::Super),
            "thisContext" => return Ok(Binding::ThisContext),
            "nil" => return Ok(Binding::Constant(Instruction::PushNil)),
            "true" => return Ok(Binding::Constant(Instruction::PushTrue)),
            "false" => return Ok(Binding::Constant(Instruction::PushFalse)),
            _ => {}
        }
        let innermost = self.scopes.len() - 1;
        for owner in (0..=innermost).rev() {
            let Some(slot) = self.scopes[owner].lookup(name) else {
                continue;
            };
            let kind = self.scopes[owner].temps[usize::from(slot)].kind;
            let level = (innermost - owner) as u16;
            // Every block between the use and the owner depends on the slot (§6.8.3). Where one
            // does already, so do those around it.
            let mut captured = 0;
            for (distance, scope) in self.scopes[owner + 1..].iter_mut().rev().enumerate() {
                let entry = (level - distance as u16, slot);
                if scope.captures.insert(entry, kind.capture_kind()).is_some() {
                    break;
                }
                self.captures += 1;
                captured += 1;
            }
            if self.captures > MAX_CAPTURES {
                return Err(CompileError::new(
                    CompileErrorKind::Limit,
                    format!(
                        "too many captured variables (at most {MAX_CAPTURES}, each counted in \
                         every block that captures it)"
                    ),
                    variable.span,
                ));
            }
            self.keep_name(name.len(), captured, variable.span)?;
            return Ok(Binding::Temp { level, slot, kind });
        }
        if let Some(index) = self.class.instance_variables.iter().position(|v| v == name) {
            return Ok(Binding::InstanceVariable(index as u16));
        }
        if let Some(class_variable) = self.class.class_variables.iter().find(|v| v.name == name) {
            return Ok(Binding::Global(Literal::ClassVariable {
                class_name: class_variable.declaring_class.clone(),
                name: class_variable.name.clone(),
            }));
        }
        if self.globals.is_global(name) {
            return Ok(Binding::Global(Literal::Global(name.to_string())));
        }
        Err(CompileError::new(
            CompileErrorKind::UndeclaredVariable,
            format!("undeclared variable {name}"),
            variable.span,
        ))
    }

    /// The facility form of a resolved class-side name (ADR-021 F.1): `local`, `dynamic` or
    /// `once` when the name is a class variable or, on the class side, a class-side instance
    /// variable declared so — and the method is not the generated `initializeDeclaredBindings`,
    /// which binds the facilities themselves. `None` for everything else.
    fn facility_form(&self, binding: &Binding) -> Option<ClassSideForm> {
        if self.binds_facilities {
            return None;
        }
        let form = match binding {
            Binding::Global(Literal::ClassVariable { name, .. }) => {
                self.class.class_side_form(name)
            }
            Binding::InstanceVariable(index) if self.class.is_meta => self
                .class
                .instance_variables
                .get(usize::from(*index))
                .and_then(|name| self.class.class_side_form(name)),
            _ => None,
        };
        form.filter(|form| form.has_facility())
    }

    /// Pushes the binding or slot a facility lives in (`Cache` itself, the receiver of its
    /// `value` and `value:`).
    fn push_facility(&mut self, binding: &Binding, span: Span) -> Result<()> {
        match binding {
            Binding::Global(literal) => {
                let index = self.literal_index(literal.clone(), span)?;
                self.emit(Instruction::PushGlobal(index));
            }
            Binding::InstanceVariable(index) => {
                self.mark_self_use();
                self.emit(Instruction::PushReceiverVariable(*index));
            }
            _ => unreachable!("a facility is a class variable or a class-side slot"),
        }
        Ok(())
    }

    fn push_variable(&mut self, variable: &Variable) -> Result<()> {
        let binding = self.resolve(variable)?;
        if self.facility_form(&binding).is_some() {
            // The shortcut's read: `Cache` is `Cache value` (ADR-021 F.1).
            self.push_facility(&binding, variable.span)?;
            return self.emit_send("value", 0, false, variable.span);
        }
        match binding {
            Binding::Temp { level: 0, slot, .. } => self.emit(Instruction::PushTemporary(slot)),
            Binding::Temp { level, slot, .. } => {
                self.emit(Instruction::PushOuterTemporary { level, index: slot })
            }
            Binding::InstanceVariable(index) => {
                self.mark_self_use();
                self.emit(Instruction::PushReceiverVariable(index));
            }
            Binding::Global(literal) => {
                let index = self.literal_index(literal, variable.span)?;
                self.emit(Instruction::PushGlobal(index));
            }
            Binding::SelfRef => {
                self.mark_self_use();
                self.emit(Instruction::PushSelf);
            }
            Binding::Super => {
                return Err(CompileError::policy(
                    PolicyRule::SuperAsValue,
                    // ADR-004.
                    "super can only be the receiver of a message; write self for the object",
                    variable.span,
                ));
            }
            Binding::ThisContext => self.emit(Instruction::PushThisContext),
            Binding::Constant(instruction) => self.emit(instruction),
        }
        Ok(())
    }

    /// Compiles `target := value`. With `for_effect` nothing is left on the stack; otherwise
    /// the assigned value is. Returns `Flow::Diverges` when the value expression diverges.
    fn assignment(
        &mut self,
        target: &Variable,
        value: &Expression,
        for_effect: bool,
    ) -> Result<Flow> {
        if is_reserved_word(&target.name) {
            return Err(CompileError::policy(
                PolicyRule::CannotStoreIntoReservedWord,
                format!("cannot store into {}", target.name),
                target.span,
            ));
        }
        let binding = self.resolve(target)?;
        if let Some(form) = self.facility_form(&binding) {
            if form == ClassSideForm::Dynamic {
                return Err(CompileError::policy(
                    PolicyRule::StoreIntoDynamicBinding,
                    format!(
                        // ADR-021 F.1.
                        "cannot store into {name}: it is a dynamic binding, bound for an extent with `{name} value: x during: [ ... ]`, never stored into",
                        name = target.name
                    ),
                    target.span,
                ));
            }
            // The shortcut's store: `Cache := e` is `Cache value: e` (ADR-021 F.1), the
            // facility's answer being the value of the expression.
            let depth = self.depth();
            self.push_facility(&binding, target.span)?;
            if self.expression(value)? == Flow::Diverges {
                self.set_depth(depth);
                return Ok(Flow::Diverges);
            }
            self.emit_send("value:", 1, false, target.span)?;
            if for_effect {
                self.emit(Instruction::Pop);
            }
            return Ok(Flow::Value);
        }
        if let Binding::Temp {
            level: 0,
            slot,
            kind: TempKind::Binding,
        } = binding
            && self.scope().assign_once.contains(&slot)
        {
            // The binding statement of an assign-once temporary (ADR-012 §3): `x := e. rest`
            // is `[:x | rest] value: e`, and as the value of its block `[:x | x] value: e`.
            let depth = self.depth();
            if self.expression(value)? == Flow::Diverges {
                self.set_depth(depth);
                return Ok(Flow::Diverges);
            }
            self.emit(Instruction::PopBindTemporary(slot));
            if !for_effect {
                self.emit(Instruction::PushTemporary(slot));
            }
            return Ok(Flow::Value);
        }
        if let Binding::Temp { kind, .. } = binding
            && !kind.is_mutable()
        {
            let what = match kind {
                TempKind::Argument => "argument",
                _ => {
                    "binding (a binding-block parameter, an ifNotNil: parameter or a loop variable)"
                }
            };
            return Err(CompileError::policy(
                PolicyRule::CannotStoreIntoArgument,
                format!(
                    // ADR-004.
                    "cannot store into {what} {}: it keeps its value; use a temporary of your own",
                    target.name
                ),
                target.span,
            ));
        }
        let depth = self.depth();
        use Instruction as I;
        if self.expression(value)? == Flow::Diverges {
            self.set_depth(depth);
            // Nothing reaches the store, but the block captures the variable that its source names,
            // as it does with a statement that nothing reaches; left out, the store would
            // contradict the manifest.
            if let Binding::Temp { level, slot, .. } = binding
                && level > 0
            {
                self.emit(I::PushNil);
                self.emit(I::PopStoreOuterTemporary { level, index: slot });
            }
            return Ok(Flow::Diverges);
        }
        match binding {
            Binding::Temp { level: 0, slot, .. } => self.emit(if for_effect {
                I::PopStoreTemporary(slot)
            } else {
                I::StoreTemporary(slot)
            }),
            Binding::Temp { level, slot, .. } => self.emit(if for_effect {
                I::PopStoreOuterTemporary { level, index: slot }
            } else {
                I::StoreOuterTemporary { level, index: slot }
            }),
            Binding::InstanceVariable(index) => {
                self.mark_self_use();
                self.emit(if for_effect {
                    I::PopStoreReceiverVariable(index)
                } else {
                    I::StoreReceiverVariable(index)
                });
            }
            Binding::Global(literal) => {
                let index = self.literal_index(literal, target.span)?;
                self.emit(if for_effect {
                    I::PopStoreGlobal(index)
                } else {
                    I::StoreGlobal(index)
                });
            }
            Binding::SelfRef | Binding::Super | Binding::ThisContext | Binding::Constant(_) => {
                unreachable!("reserved words were rejected above")
            }
        }
        Ok(Flow::Value)
    }

    // ----- statement sequences ----------------------------------------------------------

    /// ManyTalk policy: nothing follows a `^` in a statement sequence (ADR-004).
    fn check_returns(statements: &[Statement]) -> Result<()> {
        for pair in statements.windows(2) {
            if let Statement::Return { .. } = pair[0] {
                return Err(CompileError::policy(
                    PolicyRule::StatementAfterReturn,
                    "statement after ^ is unreachable: ^ ends the method; remove the statement or the ^",
                    pair[1].span(),
                ));
            }
        }
        Ok(())
    }

    /// Compiles an expression statement, leaving nothing on the stack.
    fn effect(&mut self, expression: &Expression) -> Result<()> {
        if let Expression::Assignment { target, value, .. } = expression {
            self.assignment(target, value, true)?;
            return Ok(());
        }
        if self.expression(expression)? == Flow::Value {
            self.emit(Instruction::Pop);
        }
        Ok(())
    }

    fn method_body(&mut self, statements: &[Statement]) -> Result<()> {
        Self::check_returns(statements)?;
        for statement in statements {
            match statement {
                Statement::Return { value, .. } => {
                    if self.expression(value)? == Flow::Value {
                        self.emit(Instruction::ReturnMethod);
                    }
                    return Ok(());
                }
                Statement::Expression(expression) => self.effect(expression)?,
            }
        }
        self.emit(Instruction::PushSelf);
        self.emit(Instruction::ReturnMethod);
        Ok(())
    }

    /// A doit answers the value of its last statement.
    fn doit_body(&mut self, statements: &[Statement]) -> Result<()> {
        Self::check_returns(statements)?;
        let Some((last, rest)) = statements.split_last() else {
            self.emit(Instruction::PushNil);
            self.emit(Instruction::ReturnMethod);
            return Ok(());
        };
        for statement in rest {
            match statement {
                Statement::Expression(expression) => self.effect(expression)?,
                Statement::Return { .. } => unreachable!("rejected by check_returns"),
            }
        }
        let value = match last {
            Statement::Return { value, .. } | Statement::Expression(value) => value,
        };
        if self.expression(value)? == Flow::Value {
            self.emit(Instruction::ReturnMethod);
        }
        Ok(())
    }

    /// The body of a real block: its last statement's value is the block value.
    fn block_body(&mut self, statements: &[Statement]) -> Result<()> {
        Self::check_returns(statements)?;
        let Some((last, rest)) = statements.split_last() else {
            self.emit(Instruction::PushNil);
            self.emit(Instruction::ReturnBlock);
            return Ok(());
        };
        for statement in rest {
            match statement {
                Statement::Expression(expression) => self.effect(expression)?,
                Statement::Return { .. } => unreachable!("rejected by check_returns"),
            }
        }
        match last {
            Statement::Return { value, .. } => self.non_local_return(value)?,
            Statement::Expression(expression) => {
                if self.expression(expression)? == Flow::Value {
                    self.emit(Instruction::ReturnBlock);
                }
            }
        }
        Ok(())
    }

    /// The statements of an inlined block whose value is discarded; `Flow::Value` means
    /// that control continues past the block.
    fn inlined_statements_for_effect(&mut self, statements: &[Statement]) -> Result<Flow> {
        Self::check_returns(statements)?;
        for statement in statements {
            match statement {
                Statement::Return { value, .. } => {
                    self.inlined_return(value)?;
                    return Ok(Flow::Diverges);
                }
                Statement::Expression(expression) => self.effect(expression)?,
            }
        }
        Ok(Flow::Value)
    }

    /// `^ value` inside an inlined block: a method return at method level, otherwise a
    /// non-local return of the enclosing real block.
    fn inlined_return(&mut self, value: &Expression) -> Result<()> {
        if self.scopes.len() > 1 {
            return self.non_local_return(value);
        }
        if self.expression(value)? == Flow::Value {
            self.emit(Instruction::ReturnMethod);
        }
        Ok(())
    }

    /// `^ value` in a real block. The block contains the return as its source does (§6.9.6), also
    /// where the value is a loop without an end and nothing reaches the instruction: left out, it
    /// would contradict the block's flag.
    fn non_local_return(&mut self, value: &Expression) -> Result<()> {
        self.mark_non_local_return();
        let depth = self.depth();
        if self.expression(value)? == Flow::Diverges {
            if self.scope().returns_home {
                return Ok(());
            }
            self.set_depth(depth);
            self.emit(Instruction::PushNil);
        }
        self.scope_mut().returns_home = true;
        self.emit(Instruction::ReturnNonLocal);
        Ok(())
    }

    /// The statements of an inlined block: the value of the last one stays on the stack.
    fn inlined_statements(&mut self, statements: &[Statement]) -> Result<Flow> {
        Self::check_returns(statements)?;
        let Some((last, rest)) = statements.split_last() else {
            self.emit(Instruction::PushNil);
            return Ok(Flow::Value);
        };
        for statement in rest {
            match statement {
                Statement::Expression(expression) => self.effect(expression)?,
                Statement::Return { .. } => unreachable!("rejected by check_returns"),
            }
        }
        match last {
            Statement::Return { value, .. } => {
                self.inlined_return(value)?;
                Ok(Flow::Diverges)
            }
            Statement::Expression(expression) => self.expression(expression),
        }
    }

    // ----- expressions ------------------------------------------------------------------

    fn expression(&mut self, expression: &Expression) -> Result<Flow> {
        match expression {
            Expression::Literal { value, span } => {
                match value {
                    ast::Literal::Nil => self.emit(Instruction::PushNil),
                    ast::Literal::True => self.emit(Instruction::PushTrue),
                    ast::Literal::False => self.emit(Instruction::PushFalse),
                    other => {
                        let index = self.literal_index(convert_literal(other), *span)?;
                        self.emit(Instruction::PushLiteral(index));
                    }
                }
                Ok(Flow::Value)
            }
            Expression::Variable(variable) => {
                self.push_variable(variable)?;
                Ok(Flow::Value)
            }
            Expression::Assignment { target, value, .. } => self.assignment(target, value, false),
            Expression::Send {
                receiver,
                selector,
                arguments,
                kind,
                span,
            } => self.send(receiver, selector, arguments, *kind, *span),
            Expression::Cascade {
                receiver, messages, ..
            } => self.cascade(receiver, messages),
            Expression::Block(block) => self.closure(block),
            Expression::BraceArray { elements, span } => self.brace_array(elements, *span),
        }
    }

    fn check_selector(&self, selector: &str, kind: MessageKind, span: Span) -> Result<()> {
        if kind == MessageKind::Unary && matches!(selector, "true" | "false" | "nil") {
            return Err(CompileError::policy(
                PolicyRule::ReservedWordSelector,
                // ADR-004.
                format!("{selector} is a literal, not a selector"),
                span,
            ));
        }
        Ok(())
    }

    fn emit_send(
        &mut self,
        selector: &str,
        arity: usize,
        is_super: bool,
        span: Span,
    ) -> Result<()> {
        if !is_super
            && arity == 1
            && let Some(special) = SpecialSelector::from_selector(selector)
        {
            self.emit(Instruction::SendSpecial(special));
            return Ok(());
        }
        let index = self.literal_index(Literal::Symbol(selector.to_string()), span)?;
        let arity = arity as u16;
        self.emit(if is_super {
            Instruction::SuperSend {
                selector: index,
                arity,
            }
        } else {
            Instruction::Send {
                selector: index,
                arity,
            }
        });
        Ok(())
    }

    fn send(
        &mut self,
        receiver: &Expression,
        selector: &str,
        arguments: &[Expression],
        kind: MessageKind,
        span: Span,
    ) -> Result<Flow> {
        self.check_selector(selector, kind, span)?;
        if let Some(form) = self.inline_form(receiver, selector, arguments) {
            return self.inline(form, span);
        }
        let depth = self.depth();
        let is_super = is_super(receiver);
        if is_super {
            self.mark_self_use();
            self.emit(Instruction::PushSelf);
        } else if self.receiver(receiver, |_| selector == DYNAMIC_EXTENT_SELECTOR)?
            == Flow::Diverges
        {
            return Ok(Flow::Diverges);
        }
        for (index, argument) in arguments.iter().enumerate() {
            if self.argument(selector, index, argument)? == Flow::Diverges {
                self.set_depth(depth);
                return Ok(Flow::Diverges);
            }
        }
        self.emit_send(selector, arguments.len(), is_super, span)?;
        Ok(Flow::Value)
    }

    /// Pushes the argument `index` of a message `selector`: the plan argument of an `under:` form
    /// written as a literal Symbol array as its [`Literal::CapturePlan`] (ADR-022 J row 3; see the
    /// module documentation), every other argument as the expression it is.
    fn argument(&mut self, selector: &str, index: usize, argument: &Expression) -> Result<Flow> {
        if let Some(plan) = plan_literal(selector, index, argument) {
            let literal = self.literal_index(plan, argument.span())?;
            self.emit(Instruction::PushLiteral(literal));
            return Ok(Flow::Value);
        }
        self.expression(argument)
    }

    /// Pushes the receiver of a send. A class-side name declared `dynamic` is the facility
    /// itself, not its value, when `binds_extent` holds for the message: `Current value: x
    /// during: [ ... ]` binds an extent of the dynamic binding (ADR-021 F.1: "unchanged"),
    /// everything else sent to `Current` is sent to `Current value`.
    fn receiver(
        &mut self,
        receiver: &Expression,
        binds_extent: impl Fn(&Expression) -> bool,
    ) -> Result<Flow> {
        if let Expression::Variable(variable) = receiver
            && binds_extent(receiver)
            && !is_reserved_word(&variable.name)
        {
            let binding = self.resolve(variable)?;
            if self.facility_form(&binding) == Some(ClassSideForm::Dynamic) {
                self.push_facility(&binding, variable.span)?;
                return Ok(Flow::Value);
            }
        }
        self.expression(receiver)
    }

    fn cascade(&mut self, receiver: &Expression, messages: &[ast::Message]) -> Result<Flow> {
        let depth = self.depth();
        let is_super = is_super(receiver);
        if is_super {
            self.mark_self_use();
            self.emit(Instruction::PushSelf);
        } else if self.receiver(receiver, |_| {
            messages
                .iter()
                .all(|message| message.selector == DYNAMIC_EXTENT_SELECTOR)
        })? == Flow::Diverges
        {
            return Ok(Flow::Diverges);
        }
        for (i, message) in messages.iter().enumerate() {
            self.check_selector(&message.selector, message.kind, message.span)?;
            let last = i + 1 == messages.len();
            if !last {
                self.emit(Instruction::Dup);
            }
            for (index, argument) in message.arguments.iter().enumerate() {
                if self.argument(&message.selector, index, argument)? == Flow::Diverges {
                    self.set_depth(depth);
                    return Ok(Flow::Diverges);
                }
            }
            self.emit_send(
                &message.selector,
                message.arguments.len(),
                is_super,
                message.span,
            )?;
            if !last {
                self.emit(Instruction::Pop);
            }
        }
        Ok(Flow::Value)
    }

    /// `{ a. b }` compiles to `Array with: a with: b` (up to six elements) or to
    /// `Array new: n` followed by `at:put:` sends (ADR-004: sugar for a standard form).
    fn brace_array(&mut self, elements: &[Statement], span: Span) -> Result<Flow> {
        for element in elements {
            if let Statement::Return { span, .. } = element {
                return Err(CompileError::policy(
                    PolicyRule::ReturnInBraceArray,
                    "^ cannot be an element of a brace array",
                    *span,
                ));
            }
        }
        let expressions: Vec<&Expression> = elements
            .iter()
            .map(|element| match element {
                Statement::Expression(expression) => expression,
                Statement::Return { .. } => unreachable!("rejected above"),
            })
            .collect();
        let depth = self.depth();
        let array = self.literal_index(Literal::Global("Array".to_string()), span)?;
        self.emit(Instruction::PushGlobal(array));
        let count = expressions.len();
        if count == 0 {
            self.emit_send("new", 0, false, span)?;
        } else if count <= 6 {
            for expression in &expressions {
                if self.expression(expression)? == Flow::Diverges {
                    self.set_depth(depth);
                    return Ok(Flow::Diverges);
                }
            }
            self.emit_send(&"with:".repeat(count), count, false, span)?;
        } else {
            let size = self.integer_literal(count, span)?;
            self.emit(Instruction::PushLiteral(size));
            self.emit_send("new:", 1, false, span)?;
            for (i, expression) in expressions.iter().enumerate() {
                self.emit(Instruction::Dup);
                let index = self.integer_literal(i + 1, span)?;
                self.emit(Instruction::PushLiteral(index));
                if self.expression(expression)? == Flow::Diverges {
                    self.set_depth(depth);
                    return Ok(Flow::Diverges);
                }
                self.emit_send("at:put:", 2, false, span)?;
                self.emit(Instruction::Pop);
            }
        }
        Ok(Flow::Value)
    }

    fn integer_literal(&mut self, value: usize, span: Span) -> Result<u16> {
        self.literal_index(
            Literal::Integer {
                text: value.to_string(),
                value: Some(value as i64),
            },
            span,
        )
    }

    // ----- closures ---------------------------------------------------------------------

    fn closure(&mut self, block: &BlockNode) -> Result<Flow> {
        self.scopes.push(Scope::new(true));
        self.declare(&block.arguments, TempKind::Argument)?;
        self.declare_temporaries(&block.temporaries)?;
        self.initialise(&block.temporaries)?;
        self.block_body(&block.statements)?;
        let scope = self.scopes.pop().expect("block scope");
        self.scope_mut().returns_home |= scope.has_nlr;
        let depth = self.scopes.len() as u16;
        self.keep_name(self.class_name.len(), 1, block.span)?;
        self.keep_name(self.selector.len(), 1, block.span)?;
        let mut entries: Vec<CaptureEntry> = scope
            .captures
            .iter()
            .map(|((level, slot), kind)| {
                let owner = &self.scopes[self.scopes.len() - usize::from(*level)];
                CaptureEntry {
                    name: owner.temps[usize::from(*slot)].name.clone(),
                    kind: *kind,
                    scope_level: *level,
                    index: *slot,
                }
            })
            .collect();
        if scope.uses_self {
            entries.push(CaptureEntry::self_reference());
        }
        let compiled = CompiledBlock {
            num_args: block.arguments.len() as u16,
            num_temps: scope.temps.len() as u16,
            max_stack: scope.max_depth as u16,
            temps: scope.temps,
            literals: scope.literals,
            bytecodes: scope.code,
            manifest: CaptureManifest {
                entries,
                home_descriptor: HomeDescriptor {
                    class_name: self.class_name.clone(),
                    selector: self.selector.clone(),
                    depth,
                    has_non_local_return: scope.has_nlr,
                },
            },
            contains_lexical_nlr: scope.has_nlr,
            home_depth: depth,
            source_span: span_of(block.span),
        };
        let index = self.literal_index(Literal::Block(Box::new(compiled)), block.span)?;
        self.emit(Instruction::CreateBlock {
            block: index,
            copied: 0,
        });
        Ok(Flow::Value)
    }

    // ----- inlining ---------------------------------------------------------------------

    /// Whether a send compiles to control flow; see the module documentation. Its shape alone decides,
    /// so a program can say from the text which messages are sent. A block that stays a closure is
    /// evaluated in its place there; for a binding block that is the send itself.
    fn inline_form<'b>(
        &self,
        receiver: &'b Expression,
        selector: &str,
        arguments: &'b [Expression],
    ) -> Option<InlineForm<'b>> {
        let form = inline_shape(receiver, selector, arguments)?;
        match form {
            InlineForm::BindingBlock { block, .. }
                if self.stays_a_closure(block) || self.names_this_context(block) =>
            {
                None
            }
            form => Some(form),
        }
    }

    /// Whether `thisContext` stands in `block`, a block in it included. A literal block that is sent
    /// `value` is a closure then: `thisContext` answers the activation that evaluates it (§28.1), which is the
    /// block's, and merged into the method there would be none. The blocks of the control messages, as
    /// `ifTrue:`'s, have no activation of their own, and it answers the method's there.
    fn names_this_context(&self, block: &BlockNode) -> bool {
        let key = std::ptr::from_ref(block);
        let decided = self.context_namers.borrow().get(&key).copied();
        decided.unwrap_or_else(|| {
            let found = self.body_captures(block, &["thisContext"], true);
            self.context_namers.borrow_mut().insert(block, found);
            found
        })
    }

    /// Whether the `block` of an inline form is a closure nevertheless: a loop evaluates it, and a
    /// closure in it captures something that it declares, a parameter or a temporary of any kind.
    /// Asked where the block will be evaluated ([`Self::within_loop`]).
    ///
    /// Each evaluation of a block has variables of its own (§4.12.4). Merged into the scope around
    /// it, a block has one slot for each as long as that scope is active, set anew at every entry, and
    /// a closure that is kept beyond its round would find the last round's. No other closure can tell.
    ///
    /// The capture analysis asks this for every such block that it walks over, and the answer walks
    /// over the block in its turn. So an answer is kept: found anew each time, it would take twice the
    /// work, or more, for every level that inlined blocks nest.
    fn stays_a_closure(&self, block: &BlockNode) -> bool {
        if !self.in_loop() {
            return false;
        }
        let decided = self
            .closures
            .borrow()
            .get(&std::ptr::from_ref(block))
            .copied();
        decided.unwrap_or_else(|| {
            let parameters = block
                .arguments
                .iter()
                .map(|variable| variable.name.as_str());
            let temporaries = block.temporaries.iter().map(Temporary::name);
            let names: Vec<&str> = parameters.chain(temporaries).collect();
            // The names are the block's own, so its body is examined directly (`block_captures`
            // would treat them as shadowed).
            let captured = !names.is_empty() && self.body_captures(block, &names, false);
            self.closures.borrow_mut().insert(block, captured);
            captured
        })
    }

    /// Whether code in `block`'s own body — the initialisers of its temporaries and its
    /// statements — references one of `names` from within a closure; the names are taken to
    /// be visible in the body (the block's own parameters or temporaries, or outer names).
    fn body_captures(&self, block: &BlockNode, names: &[&str], in_closure: bool) -> bool {
        block
            .temporaries
            .iter()
            .filter_map(Temporary::initialiser)
            .any(|initialiser| self.expression_captures(initialiser, names, in_closure))
            || self.statements_capture(&block.statements, names, in_closure)
    }

    /// Whether code in `block` (seen from inside a closure when `in_closure`) references one
    /// of `names` from within a closure, honouring shadowing and inlining.
    fn block_captures(&self, block: &BlockNode, names: &[&str], in_closure: bool) -> bool {
        let visible: Vec<&str> = names
            .iter()
            .copied()
            .filter(|name| {
                !block.arguments.iter().any(|v| v.name == *name)
                    && !block.temporaries.iter().any(|t| t.name() == *name)
            })
            .collect();
        if visible.is_empty() {
            return false;
        }
        self.body_captures(block, &visible, in_closure)
    }

    fn statements_capture(
        &self,
        statements: &[Statement],
        names: &[&str],
        in_closure: bool,
    ) -> bool {
        statements.iter().any(|statement| match statement {
            Statement::Return { value, .. } | Statement::Expression(value) => {
                self.expression_captures(value, names, in_closure)
            }
        })
    }

    fn expression_captures(
        &self,
        expression: &Expression,
        names: &[&str],
        in_closure: bool,
    ) -> bool {
        #[cfg(test)]
        tests::LOOKED_AT.set(tests::LOOKED_AT.get() + 1);
        match expression {
            Expression::Literal { .. } => false,
            Expression::Variable(v) => in_closure && names.contains(&v.name.as_str()),
            Expression::Assignment { target, value, .. } => {
                (in_closure && names.contains(&target.name.as_str()))
                    || self.expression_captures(value, names, in_closure)
            }
            Expression::Send {
                receiver,
                selector,
                arguments,
                ..
            } => match self.inline_form(receiver, selector, arguments) {
                Some(form) => self.form_captures(&form, names, in_closure),
                None => {
                    self.expression_captures(receiver, names, in_closure)
                        || arguments
                            .iter()
                            .any(|a| self.expression_captures(a, names, in_closure))
                }
            },
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression_captures(receiver, names, in_closure)
                    || messages.iter().any(|m| {
                        m.arguments
                            .iter()
                            .any(|a| self.expression_captures(a, names, in_closure))
                    })
            }
            Expression::Block(block) => self.block_captures(block, names, true),
            Expression::BraceArray { elements, .. } => {
                self.statements_capture(elements, names, in_closure)
            }
        }
    }

    fn form_captures(&self, form: &InlineForm<'_>, names: &[&str], in_closure: bool) -> bool {
        let expr = |e: &Expression| self.expression_captures(e, names, in_closure);
        let block =
            |b: &BlockNode| self.block_captures(b, names, in_closure || self.stays_a_closure(b));
        match form {
            InlineForm::IfTrue { cond, then } | InlineForm::And { cond, then } => {
                expr(cond) || block(then)
            }
            InlineForm::IfFalse { cond, otherwise } | InlineForm::Or { cond, otherwise } => {
                expr(cond) || block(otherwise)
            }
            InlineForm::IfTrueIfFalse {
                cond,
                then,
                otherwise,
            } => expr(cond) || block(then) || block(otherwise),
            InlineForm::While { cond, body, .. } => {
                self.within_loop(|| block(cond) || body.is_some_and(block))
            }
            InlineForm::Repeat { body } => self.within_loop(|| block(body)),
            InlineForm::ToDo {
                start, limit, body, ..
            } => expr(start) || expr(limit) || self.within_loop(|| block(body)),
            InlineForm::BindingBlock { block: b, args } => {
                let args_capture = match args {
                    BindingArgs::Expressions(expressions) => expressions.iter().any(expr),
                    BindingArgs::Literals(..) => false,
                };
                args_capture || block(b)
            }
            InlineForm::IfNil {
                receiver,
                first,
                second,
            } => expr(receiver) || block(first.block) || second.is_some_and(|arm| block(arm.block)),
        }
    }

    /// Opens a frame for an inlined block: parameters become `param_kind` slots,
    /// temporaries become slots of the kind the analysis decided (ADR-012).
    fn begin_inlined(&mut self, block: &BlockNode, param_kind: TempKind) -> Result<InlinedFrame> {
        self.scope_mut().frames.push(Frame::default());
        let mut params = Vec::with_capacity(block.arguments.len());
        for argument in &block.arguments {
            self.declare(std::slice::from_ref(argument), param_kind)?;
            params.push(self.scope().lookup(&argument.name).expect("just declared"));
        }
        self.declare_temporaries(&block.temporaries)?;
        let temps = block
            .temporaries
            .iter()
            .map(|temporary| {
                self.scope()
                    .lookup(temporary.name())
                    .expect("just declared")
            })
            .collect();
        Ok(InlinedFrame { params, temps })
    }

    /// Compiles an inlined block's body: on entry every temporary without an initialiser is set
    /// to nil, then the initialisers run in declaration order (a bind for a binding slot,
    /// ADR-012), then the statements. With `for_effect` nothing is left on the stack and `Flow::Value`
    /// means that control continues; otherwise the last value is left on the stack.
    fn inlined_body(
        &mut self,
        block: &BlockNode,
        frame: &InlinedFrame,
        for_effect: bool,
    ) -> Result<Flow> {
        // Every temporary without an initialiser is fresh (nil) before any initialiser runs,
        // as in a real block's new frame; then the initialisers run in declaration order.
        for (temporary, slot) in block.temporaries.iter().zip(&frame.temps) {
            if temporary.initialiser().is_none() {
                self.emit(Instruction::PushNil);
                self.pop_into(*slot);
            }
        }
        for (temporary, slot) in block.temporaries.iter().zip(&frame.temps) {
            if let Some(initialiser) = temporary.initialiser() {
                self.initialise_slot(*slot, initialiser)?;
            }
        }
        if for_effect {
            self.inlined_statements_for_effect(&block.statements)
        } else {
            self.inlined_statements(&block.statements)
        }
    }

    fn end_inlined(&mut self) {
        self.scope_mut().frames.pop();
    }

    /// Evaluates a zero-argument block of an inline form: its body in this place, or the closure that
    /// it stays.
    fn inlined_block(&mut self, block: &BlockNode) -> Result<Flow> {
        if self.stays_a_closure(block) {
            self.closure(block)?;
            self.emit_send("value", 0, false, block.span)?;
            return Ok(Flow::Value);
        }
        let frame = self.begin_inlined(block, TempKind::Binding)?;
        let flow = self.inlined_body(block, &frame, false)?;
        self.end_inlined();
        Ok(flow)
    }

    /// The closure that the block of a loop form stays, made once before the loop, in a hidden slot;
    /// `None` for a block whose body goes into the loop.
    fn loop_closure(&mut self, block: &BlockNode) -> Result<Option<u16>> {
        if !self.within_loop(|| self.stays_a_closure(block)) {
            return Ok(None);
        }
        self.closure(block)?;
        let slot = self.hidden_slot("block", block.span)?;
        self.emit(Instruction::PopStoreTemporary(slot));
        Ok(Some(slot))
    }

    /// Evaluates the closure of a loop form's block for one round, with the loop variable that the
    /// slot `argument` holds, if it takes one.
    fn evaluate_round(&mut self, closure: u16, argument: Option<u16>, span: Span) -> Result<()> {
        self.emit(Instruction::PushTemporary(closure));
        let Some(argument) = argument else {
            return self.emit_send("value", 0, false, span);
        };
        self.emit(Instruction::PushTemporary(argument));
        self.emit_send("value:", 1, false, span)
    }

    /// One round of a loop's zero-argument body, whose value is discarded: the body in this place, or
    /// its `closure` evaluated.
    fn round_for_effect(&mut self, block: &BlockNode, closure: Option<u16>) -> Result<Flow> {
        if let Some(closure) = closure {
            self.evaluate_round(closure, None, block.span)?;
            self.emit(Instruction::Pop);
            return Ok(Flow::Value);
        }
        let frame = self.begin_inlined(block, TempKind::Binding)?;
        let flow = self.inlined_body(block, &frame, true)?;
        self.end_inlined();
        Ok(flow)
    }

    fn inline(&mut self, form: InlineForm<'_>, span: Span) -> Result<Flow> {
        match form {
            InlineForm::IfTrue { cond, then } => self.conditional(cond, Some(then), None, span),
            InlineForm::IfFalse { cond, otherwise } => {
                self.conditional(cond, None, Some(otherwise), span)
            }
            InlineForm::IfTrueIfFalse {
                cond,
                then,
                otherwise,
            } => self.conditional(cond, Some(then), Some(otherwise), span),
            InlineForm::And { cond, then } => self.short_circuit(cond, then, true, span),
            InlineForm::Or { cond, otherwise } => self.short_circuit(cond, otherwise, false, span),
            InlineForm::While {
                cond,
                body,
                while_true,
            } => self.while_loop(cond, body, while_true, span),
            InlineForm::Repeat { body } => self.repeat(body, span),
            InlineForm::ToDo {
                start,
                limit,
                step,
                body,
            } => self.compile_to_do(start, limit, step, body, span),
            InlineForm::BindingBlock { block, args } => self.bind(block, args, span),
            InlineForm::IfNil {
                receiver,
                first,
                second,
            } => self.nil_test(receiver, first, second, span),
        }
    }

    /// `x ifNil: [a]`, `x ifNotNil: [:y | b]` and the two-armed forms, the arms in source order:
    ///
    /// ```text
    /// <x> dup pushNil sendSpecial == jumpIfFalse L  (jumpIfTrue: the first arm is not-nil's)
    ///     <first arm>  jump E                      (the jump only with a second arm)
    /// L:  <second arm>
    /// E:
    /// ```
    ///
    /// A nil arm pops the receiver and leaves its block's value; a not-nil arm binds the receiver
    /// to its parameter (`popBindTemporary`) or pops it, and leaves its block's value; a missing
    /// arm leaves the receiver itself, as `Object >> ifNil:` and `UndefinedObject >> ifNotNil:`
    /// answer `self`. The test is the `==` special selector, so it answers what `x == nil`
    /// answers — the identity the corpus's own methods dispatch on — and sends no message.
    fn nil_test(
        &mut self,
        receiver: &Expression,
        first: NilArm<'_>,
        second: Option<NilArm<'_>>,
        span: Span,
    ) -> Result<Flow> {
        if self.expression(receiver)? == Flow::Diverges {
            return Ok(Flow::Diverges);
        }
        self.emit(Instruction::Dup);
        self.emit(Instruction::PushNil);
        self.emit(Instruction::SendSpecial(SpecialSelector::Identical));
        let jump = self.emit_jump(if first.when_nil {
            Instruction::JumpIfFalse
        } else {
            Instruction::JumpIfTrue
        });
        // The receiver is on the stack at both arms' entry.
        let depth = self.depth();
        let first_flow = self.nil_test_arm(first)?;
        let jump_to_end = match second {
            Some(_) if first_flow == Flow::Value => Some(self.emit_jump(Instruction::Jump)),
            _ => None,
        };
        self.set_depth(depth);
        self.patch_jump(jump, span)?;
        let second_flow = match second {
            Some(arm) => self.nil_test_arm(arm)?,
            None => Flow::Value,
        };
        if let Some(jump_to_end) = jump_to_end {
            self.patch_jump(jump_to_end, span)?;
        }
        if first_flow == Flow::Value || second_flow == Flow::Value {
            self.set_depth(depth);
            Ok(Flow::Value)
        } else {
            self.set_depth(depth - 1);
            Ok(Flow::Diverges)
        }
    }

    /// One arm of [`Compiler::nil_test`], entered with the receiver on the stack.
    fn nil_test_arm(&mut self, arm: NilArm<'_>) -> Result<Flow> {
        if self.stays_a_closure(arm.block) {
            let span = arm.block.span;
            if arm.block.arguments.is_empty() {
                self.emit(Instruction::Pop);
                return self.inlined_block(arm.block);
            }
            let receiver = self.hidden_slot("receiver", span)?;
            self.emit(Instruction::PopStoreTemporary(receiver));
            self.closure(arm.block)?;
            self.emit(Instruction::PushTemporary(receiver));
            // The program holds the receiver no longer than the arm does.
            self.emit(Instruction::PushNil);
            self.emit(Instruction::PopStoreTemporary(receiver));
            self.emit_send("value:", 1, false, span)?;
            return Ok(Flow::Value);
        }
        let frame = self.begin_inlined(arm.block, TempKind::Binding)?;
        match frame.params.first() {
            Some(slot) => self.emit(Instruction::PopBindTemporary(*slot)),
            None => self.emit(Instruction::Pop),
        }
        let flow = self.inlined_body(arm.block, &frame, false);
        self.end_inlined();
        flow
    }

    /// `cond ifTrue: [then] ifFalse: [otherwise]` and the one-armed forms (the missing arm
    /// answers nil).
    fn conditional(
        &mut self,
        cond: &Expression,
        then: Option<&BlockNode>,
        otherwise: Option<&BlockNode>,
        span: Span,
    ) -> Result<Flow> {
        if self.expression(cond)? == Flow::Diverges {
            return Ok(Flow::Diverges);
        }
        // With only an else arm, jump over it when the condition is true.
        let jump = self.emit_jump(if then.is_some() {
            Instruction::JumpIfFalse
        } else {
            Instruction::JumpIfTrue
        });
        let depth = self.depth();
        let (first, second) = if then.is_some() {
            (then, otherwise)
        } else {
            (otherwise, None)
        };
        let first_flow = match first {
            Some(block) => self.inlined_block(block)?,
            None => unreachable!("a conditional has at least one arm"),
        };
        let jump_to_end = (first_flow == Flow::Value).then(|| self.emit_jump(Instruction::Jump));
        self.set_depth(depth);
        self.patch_jump(jump, span)?;
        let second_flow = match second {
            Some(block) => self.inlined_block(block)?,
            None => {
                self.emit(Instruction::PushNil);
                Flow::Value
            }
        };
        if let Some(jump_to_end) = jump_to_end {
            self.patch_jump(jump_to_end, span)?;
        }
        if first_flow == Flow::Value || second_flow == Flow::Value {
            self.set_depth(depth + 1);
            Ok(Flow::Value)
        } else {
            self.set_depth(depth);
            Ok(Flow::Diverges)
        }
    }

    /// `cond and: [then]` / `cond or: [otherwise]`.
    fn short_circuit(
        &mut self,
        cond: &Expression,
        block: &BlockNode,
        is_and: bool,
        span: Span,
    ) -> Result<Flow> {
        if self.expression(cond)? == Flow::Diverges {
            return Ok(Flow::Diverges);
        }
        let jump = self.emit_jump(if is_and {
            Instruction::JumpIfFalse
        } else {
            Instruction::JumpIfTrue
        });
        let depth = self.depth();
        let flow = self.inlined_block(block)?;
        let jump_to_end = (flow == Flow::Value).then(|| self.emit_jump(Instruction::Jump));
        self.set_depth(depth);
        self.patch_jump(jump, span)?;
        self.emit(if is_and {
            Instruction::PushFalse
        } else {
            Instruction::PushTrue
        });
        if let Some(jump_to_end) = jump_to_end {
            self.patch_jump(jump_to_end, span)?;
        }
        Ok(Flow::Value)
    }

    /// `[cond] whileTrue: [body]`, `[cond] whileFalse: [body]`, `[cond] whileTrue`,
    /// `[cond] whileFalse`; answers nil.
    fn while_loop(
        &mut self,
        cond: &BlockNode,
        body: Option<&BlockNode>,
        while_true: bool,
        span: Span,
    ) -> Result<Flow> {
        let depth = self.depth();
        let closures = (
            self.loop_closure(cond)?,
            body.map_or(Ok(None), |body| self.loop_closure(body))?,
        );
        let start = self.pc();
        *self.scope_mut().loop_depth.get_mut() += 1;
        let result = self.while_loop_inner((cond, body), closures, while_true, span, start, depth);
        *self.scope_mut().loop_depth.get_mut() -= 1;
        result
    }

    fn while_loop_inner(
        &mut self,
        (cond, body): (&BlockNode, Option<&BlockNode>),
        closures: (Option<u16>, Option<u16>),
        while_true: bool,
        span: Span,
        start: usize,
        depth: i32,
    ) -> Result<Flow> {
        if let Some(closure) = closures.0 {
            self.evaluate_round(closure, None, span)?;
        } else if self.inlined_block(cond)? == Flow::Diverges {
            return Ok(Flow::Diverges);
        }
        let exit = self.emit_jump(if while_true {
            Instruction::JumpIfFalse
        } else {
            Instruction::JumpIfTrue
        });
        let mut continues = true;
        if let Some(body) = body
            && self.round_for_effect(body, closures.1)? == Flow::Diverges
        {
            continues = false;
        }
        if continues {
            self.emit_jump_backward(start, span)?;
        }
        self.set_depth(depth);
        self.patch_jump(exit, span)?;
        self.emit(Instruction::PushNil);
        Ok(Flow::Value)
    }

    /// `[body] repeat`: never completes normally.
    fn repeat(&mut self, body: &BlockNode, span: Span) -> Result<Flow> {
        let depth = self.depth();
        let closure = self.loop_closure(body)?;
        let start = self.pc();
        *self.scope_mut().loop_depth.get_mut() += 1;
        let flow = self.round_for_effect(body, closure);
        *self.scope_mut().loop_depth.get_mut() -= 1;
        if flow? == Flow::Value {
            self.emit_jump_backward(start, span)?;
        }
        self.set_depth(depth);
        Ok(Flow::Diverges)
    }

    /// `start to: limit do: [:i | body]` and `start to: limit by: step do: [:i | body]` with a
    /// literal step; answers the receiver like `Number>>to:do:`. The loop variable is a binding slot
    /// bound once per iteration, or, where the block stays a closure, a hidden slot that each round
    /// hands to it; the limit is evaluated once into a hidden temporary unless it is a literal. The
    /// two forms differ in what is added, and in the comparison when the step is negative.
    fn compile_to_do(
        &mut self,
        start: &Expression,
        limit: &Expression,
        step: Option<Step<'_>>,
        body: &BlockNode,
        span: Span,
    ) -> Result<Flow> {
        let depth = self.depth();
        if self.expression(start)? == Flow::Diverges {
            return Ok(Flow::Diverges);
        }
        // Evaluate the limit before binding the loop variable (its name is not yet visible).
        let limit_literal = match limit {
            Expression::Literal { value, span } if !matches!(value, ast::Literal::Array(_)) => {
                Some((convert_literal(value), *span))
            }
            _ => None,
        };
        let limit_slot = match &limit_literal {
            Some(_) => None,
            None => {
                if self.expression(limit)? == Flow::Diverges {
                    self.set_depth(depth);
                    return Ok(Flow::Diverges);
                }
                let slot = self.hidden_slot("limit", span)?;
                self.emit(Instruction::PopStoreTemporary(slot));
                Some(slot)
            }
        };
        let (variable, round) = match self.loop_closure(body)? {
            Some(closure) => (self.hidden_slot("index", span)?, Round::Evaluated(closure)),
            None => {
                let frame = self.begin_inlined(body, TempKind::Binding)?;
                (frame.params[0], Round::Merged(frame))
            }
        };
        self.emit(Instruction::Dup);
        self.pop_into(variable);
        let start_pc = self.pc();
        self.emit(Instruction::PushTemporary(variable));
        match (&limit_literal, limit_slot) {
            (Some((literal, literal_span)), _) => {
                let index = self.literal_index(literal.clone(), *literal_span)?;
                self.emit(Instruction::PushLiteral(index));
            }
            (None, Some(slot)) => self.emit(Instruction::PushTemporary(slot)),
            (None, None) => unreachable!("the limit is a literal or a hidden temporary"),
        }
        let within = if step.is_some_and(|step| step.down) {
            SpecialSelector::GreaterOrEqual
        } else {
            SpecialSelector::LessOrEqual
        };
        self.emit(Instruction::SendSpecial(within));
        let exit = self.emit_jump(Instruction::JumpIfFalse);
        let flow = match &round {
            Round::Evaluated(closure) => {
                self.evaluate_round(*closure, Some(variable), body.span)?;
                self.emit(Instruction::Pop);
                Ok(Flow::Value)
            }
            Round::Merged(frame) => {
                *self.scope_mut().loop_depth.get_mut() += 1;
                let flow = self.inlined_body(body, frame, true);
                *self.scope_mut().loop_depth.get_mut() -= 1;
                self.end_inlined();
                flow
            }
        };
        if flow? == Flow::Value {
            self.emit(Instruction::PushTemporary(variable));
            let step = match step {
                Some(step) => self.literal_index(convert_literal(step.literal), step.span)?,
                None => self.integer_literal(1, span)?,
            };
            self.emit(Instruction::PushLiteral(step));
            self.emit(Instruction::SendSpecial(SpecialSelector::Plus));
            self.pop_into(variable);
            self.emit_jump_backward(start_pc, span)?;
        }
        self.set_depth(depth + 1);
        self.patch_jump(exit, span)?;
        Ok(Flow::Value)
    }

    /// A binding block: `[:a :b | body] value: x value: y` evaluates the arguments, binds
    /// them to immutable slots and runs the body inline.
    fn bind(&mut self, block: &BlockNode, args: BindingArgs<'_>, _span: Span) -> Result<Flow> {
        let depth = self.depth();
        match args {
            BindingArgs::Expressions(expressions) => {
                for expression in expressions {
                    if self.expression(expression)? == Flow::Diverges {
                        self.set_depth(depth);
                        return Ok(Flow::Diverges);
                    }
                }
            }
            BindingArgs::Literals(literals, span) => {
                for literal in literals {
                    match literal {
                        ast::Literal::Nil => self.emit(Instruction::PushNil),
                        ast::Literal::True => self.emit(Instruction::PushTrue),
                        ast::Literal::False => self.emit(Instruction::PushFalse),
                        other => {
                            let index = self.literal_index(convert_literal(other), span)?;
                            self.emit(Instruction::PushLiteral(index));
                        }
                    }
                }
            }
        }
        let frame = self.begin_inlined(block, TempKind::Binding)?;
        for slot in frame.params.iter().rev() {
            self.emit(Instruction::PopBindTemporary(*slot));
        }
        let flow = self.inlined_body(block, &frame, false);
        self.end_inlined();
        flow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scope::PermissiveGlobals;
    use mt_syntax::parse_method;
    use std::cell::Cell;

    thread_local! {
        /// How many expressions the capture analysis has looked at.
        pub(super) static LOOKED_AT: Cell<usize> = const { Cell::new(0) };
    }

    /// How many expressions the capture analysis looks at to compile `source`.
    fn looked_at(source: &str) -> usize {
        let node = parse_method(source).unwrap();
        let class = ClassContext::empty("T", false);
        let policy = TemporariesPolicy::Immutable;
        LOOKED_AT.set(0);
        Compiler::new(&class, &PermissiveGlobals, &node.selector, policy)
            .compile_method(&node)
            .unwrap_or_else(|error| panic!("{source}: {error}"));
        LOOKED_AT.get()
    }

    /// Whether an inlined block is a closure after all depends on the blocks in it, so the analysis
    /// of a block looks through all of them. Every level names its variables anew: a name declared
    /// again further in would end the search there.
    #[test]
    fn the_capture_analysis_does_not_look_at_a_block_again_for_every_level_around_it() {
        type Opening = fn(usize) -> String;
        let ways: [(&str, Opening); 9] = [
            ("loops", |k| format!("1 to: 2 do: [ :i{k} | ")),
            ("loops with a temporary", |k| {
                format!("1 to: 2 do: [ :i{k} | | t{k} | t{k} := i{k}. ")
            }),
            ("while loops with a temporary", |k| {
                format!("[ self foo ] whileTrue: [ | t{k} | t{k} := self. ")
            }),
            ("binding blocks in a loop", |k| {
                let outer = if k == 0 {
                    "[ self foo ] whileTrue: [ "
                } else {
                    ""
                };
                format!("{outer}self foo ifNotNil: [ :x{k} | ")
            }),
            ("conditionals with a temporary in a loop", |k| {
                let outer = if k == 0 {
                    "[ self foo ] whileTrue: [ "
                } else {
                    ""
                };
                format!("{outer}self foo ifTrue: [ | t{k} | t{k} := self. ")
            }),
            (
                "loops that are sends, for their variable is captured",
                |k| format!("1 to: 2 do: [ :i{k} | [ i{k} ] foo. "),
            ),
            ("loops with a step", |k| {
                format!("2 to: 1 by: -1 do: [ :i{k} | ")
            }),
            ("loops around loops with a step", |k| {
                format!(
                    "1 to: 2 do: [ :i{k} | | t{k} | t{k} := i{k}. 2 to: t{k} by: -1 do: [ :j{k} | "
                )
            }),
            ("loops with a step around a closure", |k| {
                format!("[ self foo ] whileTrue: [ 2 to: 1 by: -1 do: [ :i{k} | [ i{k} ] foo. ")
            }),
        ];
        for (what, opening) in ways {
            let source = |levels: usize| {
                let openings: String = (0..levels).map(opening).collect();
                let closings =
                    " ]".repeat(openings.matches('[').count() - openings.matches(']').count());
                format!("foo {openings}self{closings}")
            };
            let (some, twice) = (looked_at(&source(12)), looked_at(&source(24)));
            // Twice the levels take at most four times the work, and a little more for the ends.
            assert!(
                some > 0 && twice <= 5 * some,
                "{what}: {some} expressions for 12 levels, {twice} for 24"
            );
        }
    }

    fn captures(source: &str, names: &[&str]) -> bool {
        let node = parse_method(source).unwrap();
        let class = ClassContext::empty("T", false);
        let mut compiler = Compiler::new(
            &class,
            &PermissiveGlobals,
            &node.selector,
            TemporariesPolicy::Classic,
        );
        compiler.scopes.push(Scope::new(false));
        compiler.statements_capture(&node.statements, names, false)
    }

    #[test]
    fn capture_analysis_sees_through_inlining_and_shadowing() {
        assert!(!captures("foo: x ^ x", &["x"]));
        assert!(captures("foo: x ^ [ x ]", &["x"]));
        assert!(captures("foo: x ^ [ x := 3 ]", &["x"]));
        assert!(!captures("foo: x ^ y ifTrue: [ x ]", &["x"]));
        assert!(captures("foo: x ^ y ifTrue: [ [ x ] ]", &["x"]));
        assert!(captures("foo: x ^ [ y ifTrue: [ x ] ]", &["x"]));
        assert!(!captures("foo: x ^ [ :x | x ]", &["x"]));
        assert!(!captures("foo: x ^ [ | x | x ]", &["x"]));
        assert!(captures("foo: x ^ [ :y | x ]", &["x"]));
        assert!(!captures("foo: x ^ 1 to: 3 do: [ :i | x ]", &["x"]));
        assert!(captures("foo: x ^ 1 to: 3 do: [ :i | [ x ] ]", &["x"]));
        assert!(!captures("foo: x ^ [ :a | a + x ] value: 2", &["x"]));
        assert!(captures("foo: x ^ [ :a | [ a + x ] ] value: 2", &["x"]));
        assert!(!captures("foo: x ^ [ x ] whileTrue: [ x ]", &["x"]));
        assert!(captures(
            "foo: x ^ [ x ] whileTrue: [ y do: [ :e | x ] ]",
            &["x"]
        ));
        assert!(captures("foo: x ^ { 1. [ x ] }", &["x"]));
        assert!(captures("foo: x ^ y foo: 1; bar: [ x ]", &["x"]));
        assert!(!captures(
            "foo: x ^ [ :a | a ] valueWithArguments: #(1)",
            &["x"]
        ));
        assert!(captures(
            "foo: x ^ [ :a | [ x ] ] valueWithArguments: #(1)",
            &["x"]
        ));
        assert!(!captures("foo: x ^ 'x' , #x", &["x"]));
    }
}
