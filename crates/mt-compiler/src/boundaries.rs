//! Boundary-capture warnings (slice A13; ADR-013 amendment "boundary-capture warnings";
//! §6.8.2–6.8.7): a literal block sent to an operation that runs it in another logical process,
//! or makes it a safe callable, whose capture manifest holds what the boundary will reject.
//!
//! The specification decides admissibility at boundary setup, before acceptance (§6.8.5,
//! §6.8.7), and so does the runtime: a captured `var` cell without a snapshot is
//! `InvalidCapture`, a captured binding or `self` that may not cross is `BoundaryViolation`.
//! Whether `self` may cross is a property of the receiver, not of the source — a value, a class,
//! an object of a shared region (§4.14.5) crosses, a process-owned object does not — so the
//! compiler warns and never rejects: a method that would fail only for some receivers, or that
//! never runs, still compiles. The warnings name the fix instead of leaving the programmer with
//! the run-time failure of `[ self compute ] future`.
//!
//! # Which sends
//!
//! The corpus declares its boundary operations with a method pragma, standard Smalltalk (D6):
//!
//! ```smalltalk
//! BlockClosure >> future [
//!     <boundaryBlock: 0 kind: #independent>
//!     ...
//! ]
//! Collection >> parallelCollect: aBlock under: aPlan [
//!     <boundaryBlock: 1 kind: #structured>
//!     ...
//! ]
//! ```
//!
//! Position 0 is the receiver, *n* the *n*-th argument; an argument that is a brace array of
//! blocks (`forkAll:`) has each literal block checked. `#independent` is a future, a task, a
//! generator or a safe callable, whose plan only snapshots; `#structured` is a fork or a
//! collection or reduction callback, whose `under:` plan may lend the receiver's storage.
//! [`BoundaryTable::from_pragmas`] collects the declarations of a corpus or an image. Sends are
//! matched by selector, as the receiver's class is unknown at compile time, and only a block
//! literal is checked: a block held in a variable is the runtime's.
//!
//! # What is reported
//!
//! From the compiled capture manifest of the block — exactly what the runtime resolves, nested
//! blocks included (§6.8.3):
//!
//! - **A `var` cell** that no literal `under:` plan names (§6.8.5). A plan that is not a literal
//!   Symbol array (or `CapturePlan snapshotting:` of one) is not judged.
//! - **`self`** — written, or reached through an instance variable or `super` — when the
//!   method's receiver is an identity object ([`ReceiverKind::Owned`]): always for an
//!   independent operation (snapshotting `self` does not make it admissible, §6.8.5), and for a
//!   structured one only without an `under:` plan (a borrow may lend it, §6.8.7). A class-side
//!   method's `self` is a class, and a value class's is a value: neither is reported.
//!
//! A method declaring `<expectsBoundaryRejection>` — a test of the rejection itself — is not
//! checked. Immutable bindings are not judged: what they refer to is known only at run time,
//! where the failure names the binding.

use std::collections::{BTreeMap, BTreeSet};

use mt_bytecode::{CaptureKind, CompiledBlock, CompiledMethod, Literal as CodeLiteral};
use mt_syntax::Span;
use mt_syntax::ast::{
    BlockNode, DoItNode, Expression, Literal, MethodNode, Pragma, Statement, Temporary,
};
use mt_syntax::nesting::{NoStack, for_levels};

use crate::plans::{literal_names, under_index};

/// The pragma declaring a boundary operation: `<boundaryBlock: position kind: #kind>`.
pub const BOUNDARY_PRAGMA: &str = "boundaryBlock:kind:";

/// The pragma of a method that exercises a rejected capture on purpose.
pub const SILENCING_PRAGMA: &str = "expectsBoundaryRejection";

/// What a boundary operation does with its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundaryKind {
    /// A future, a task, a generator or a safe callable: snapshot plans only.
    Independent,
    /// A fork, or a collection or reduction callback: the plan may borrow.
    Structured,
}

impl BoundaryKind {
    /// The kind named by a pragma's Symbol.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "independent" => Some(Self::Independent),
            "structured" => Some(Self::Structured),
            _ => None,
        }
    }
}

/// Where a boundary operation takes its block and what it does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoundarySpec {
    /// 0 for the receiver, *n* for the *n*-th argument.
    pub position: usize,
    /// What happens to the block.
    pub kind: BoundaryKind,
}

impl BoundarySpec {
    /// The spec a pragma declares, if it is a well-formed `<boundaryBlock:kind:>`.
    pub fn from_pragma(selector: &str, arguments: &[Literal]) -> Option<Self> {
        if selector != BOUNDARY_PRAGMA {
            return None;
        }
        let position = match arguments.first()? {
            Literal::Integer {
                value: Some(value), ..
            } => usize::try_from(*value).ok()?,
            _ => return None,
        };
        let kind = match arguments.get(1)? {
            Literal::Symbol(name) => BoundaryKind::named(name)?,
            _ => return None,
        };
        Some(Self { position, kind })
    }
}

/// The boundary operations by selector.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoundaryTable {
    by_selector: BTreeMap<String, BoundarySpec>,
}

impl BoundaryTable {
    /// An empty table: nothing is checked.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares `selector`; a later declaration of the same selector replaces the earlier one.
    pub fn declare(&mut self, selector: impl Into<String>, spec: BoundarySpec) {
        self.by_selector.insert(selector.into(), spec);
    }

    /// The table of every method among `methods` (selector and pragmas) that declares
    /// `<boundaryBlock:kind:>`.
    pub fn from_pragmas<'p>(methods: impl IntoIterator<Item = (&'p str, &'p [Pragma])>) -> Self {
        let mut table = Self::new();
        for (selector, pragmas) in methods {
            for pragma in pragmas {
                if let Some(spec) = BoundarySpec::from_pragma(&pragma.selector, &pragma.arguments) {
                    table.declare(selector, spec);
                }
            }
        }
        table
    }

    /// The spec of `selector`.
    pub fn get(&self, selector: &str) -> Option<BoundarySpec> {
        self.by_selector.get(selector).copied()
    }

    /// Whether nothing is declared.
    pub fn is_empty(&self) -> bool {
        self.by_selector.is_empty()
    }

    /// The number of declared selectors.
    pub fn len(&self) -> usize {
        self.by_selector.len()
    }
}

/// What the compiler knows about `self` of the method or doit being compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverKind {
    /// A value, `nil`, a class: crosses a boundary as data.
    Shareable,
    /// An identity object: owned by a process or an actor unless it lives in a shared region —
    /// a remote object's resident too, in its home's region (ADR-T01 B.1–B.2).
    Owned,
    /// Not known (a method of an abstract root that both branches inherit).
    Unknown,
}

impl ReceiverKind {
    /// The kind of `self` in a method of the class whose superclass chain is `chain` (the class
    /// itself first): a class-side method's receiver is a class; below `ValueObject` a value;
    /// below `Behavior` a class; below `IdentityObject` an identity object; since slice
    /// tessera-hood-standin (ADR-T01 B.1, D.1; the decision T10) below `RemoteStandIn` a
    /// stand-in, which crosses every boundary as an `ActorReference` does, and below the third
    /// root `RemoteObject` a resident, an identity object of its home's region.
    pub fn of_chain<'c>(is_meta: bool, chain: impl IntoIterator<Item = &'c str>) -> Self {
        if is_meta {
            return Self::Shareable;
        }
        for name in chain {
            match name {
                "ValueObject" | "Behavior" | "RemoteStandIn" => return Self::Shareable,
                "IdentityObject" | "RemoteObject" => return Self::Owned,
                _ => {}
            }
        }
        Self::Unknown
    }
}

/// What a warning reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundaryCheck {
    /// `var` cells no literal plan names.
    MutableCells(Vec<String>),
    /// `self`, with the instance variables through which the block reaches it.
    SelfReference(Vec<String>),
}

/// One warning: a block literal sent to a boundary operation captures what the boundary
/// rejects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryWarning {
    /// The block literal.
    pub span: Span,
    /// The operation's selector.
    pub selector: String,
    /// What was found.
    pub check: BoundaryCheck,
    /// The text to show: what is captured, why it fails and what to write instead.
    pub message: String,
}

/// What the checks need besides the source and its compiled form.
#[derive(Clone, Copy, Debug)]
pub struct BoundaryContext<'a> {
    /// The boundary operations.
    pub table: &'a BoundaryTable,
    /// What `self` is.
    pub receiver: ReceiverKind,
    /// The receiver's class name, for the messages.
    pub class_name: &'a str,
    /// The receiver's instance variables (whole chain).
    pub instance_variables: &'a [String],
}

/// The warnings of a compiled method (none when it declares `<expectsBoundaryRejection>`).
pub fn method_warnings(
    node: &MethodNode,
    method: &CompiledMethod,
    context: &BoundaryContext<'_>,
) -> Result<Vec<BoundaryWarning>, NoStack> {
    if context.table.is_empty() || node.pragmas.iter().any(|p| p.selector == SILENCING_PRAGMA) {
        return Ok(Vec::new());
    }
    let declared = node.arguments.iter().map(|a| a.name.as_str()).collect();
    let (temporaries, statements) = (&node.temporaries, &node.statements);
    let check = || check(temporaries, statements, method, context, declared);
    for_levels(node.levels, check)
}

/// The warnings of a compiled doit.
pub fn doit_warnings(
    node: &DoItNode,
    method: &CompiledMethod,
    context: &BoundaryContext<'_>,
) -> Result<Vec<BoundaryWarning>, NoStack> {
    if context.table.is_empty() {
        return Ok(Vec::new());
    }
    let (temporaries, statements) = (&node.temporaries, &node.statements);
    let check = || check(temporaries, statements, method, context, BTreeSet::new());
    for_levels(node.levels, check)
}

/// The warnings of a unit whose arguments are `declared`.
fn check<'n>(
    temporaries: &'n [Temporary],
    statements: &'n [Statement],
    method: &CompiledMethod,
    context: &BoundaryContext<'_>,
    mut declared: BTreeSet<&'n str>,
) -> Vec<BoundaryWarning> {
    collect_declared(temporaries, statements, &mut declared);
    let mut blocks = BTreeMap::new();
    collect_blocks(&method.literals, &mut blocks);
    let mut checker = Checker {
        context,
        blocks,
        declared: &declared,
        warnings: Vec::new(),
    };
    for temporary in temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            checker.expression(initialiser);
        }
    }
    checker.statements(statements);
    checker.warnings
}

/// Every compiled block of a literal frame, nested ones included, by source span.
fn collect_blocks<'m>(
    literals: &'m [CodeLiteral],
    blocks: &mut BTreeMap<(usize, usize), &'m CompiledBlock>,
) {
    for literal in literals {
        if let Some(block) = literal.as_block() {
            blocks.insert((block.source_span.start, block.source_span.end), block);
            collect_blocks(&block.literals, blocks);
        }
    }
}

/// Every name the method or doit declares (arguments, temporaries, block parameters and
/// temporaries): an instance variable of the same name is shadowed somewhere, so the report
/// does not name it.
fn collect_declared<'n>(
    temporaries: &'n [Temporary],
    statements: &'n [Statement],
    declared: &mut BTreeSet<&'n str>,
) {
    for temporary in temporaries {
        declared.insert(temporary.variable.name.as_str());
        if let Some(initialiser) = temporary.initialiser() {
            declared_in(initialiser, declared);
        }
    }
    for statement in statements {
        declared_in(statement_value(statement), declared);
    }
}

fn declared_in<'n>(expression: &'n Expression, declared: &mut BTreeSet<&'n str>) {
    visit(expression, &mut |e| {
        if let Expression::Block(block) = e {
            declared.extend(block.arguments.iter().map(|a| a.name.as_str()));
            declared.extend(block.temporaries.iter().map(|t| t.variable.name.as_str()));
        }
    });
}

fn statement_value(statement: &Statement) -> &Expression {
    match statement {
        Statement::Expression(value) | Statement::Return { value, .. } => value,
    }
}

/// Calls `f` on `expression` and every expression inside it, blocks included.
fn visit<'n>(expression: &'n Expression, f: &mut dyn FnMut(&'n Expression)) {
    f(expression);
    match expression {
        Expression::Literal { .. } | Expression::Variable(_) => {}
        Expression::Assignment { value, .. } => visit(value, f),
        Expression::Send {
            receiver,
            arguments,
            ..
        } => {
            visit(receiver, f);
            arguments.iter().for_each(|a| visit(a, f));
        }
        Expression::Cascade {
            receiver, messages, ..
        } => {
            visit(receiver, f);
            for message in messages {
                message.arguments.iter().for_each(|a| visit(a, f));
            }
        }
        Expression::Block(block) => visit_block(block, f),
        Expression::BraceArray { elements, .. } => {
            elements.iter().for_each(|s| visit(statement_value(s), f))
        }
    }
}

/// Calls `f` on every expression inside `block`.
pub(crate) fn visit_block<'n>(block: &'n BlockNode, f: &mut dyn FnMut(&'n Expression)) {
    for temporary in &block.temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            visit(initialiser, f);
        }
    }
    for statement in &block.statements {
        visit(statement_value(statement), f);
    }
}

struct Checker<'c, 'm, 'd> {
    context: &'c BoundaryContext<'c>,
    blocks: BTreeMap<(usize, usize), &'m CompiledBlock>,
    declared: &'d BTreeSet<&'d str>,
    warnings: Vec<BoundaryWarning>,
}

impl Checker<'_, '_, '_> {
    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.expression(statement_value(statement));
        }
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Literal { .. } | Expression::Variable(_) => {}
            Expression::Assignment { value, .. } => self.expression(value),
            Expression::Send {
                receiver,
                selector,
                arguments,
                ..
            } => {
                self.site(receiver, selector, arguments);
                self.expression(receiver);
                arguments.iter().for_each(|a| self.expression(a));
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver);
                for message in messages {
                    self.site(receiver, &message.selector, &message.arguments);
                    message.arguments.iter().for_each(|a| self.expression(a));
                }
            }
            Expression::Block(block) => {
                for temporary in &block.temporaries {
                    if let Some(initialiser) = temporary.initialiser() {
                        self.expression(initialiser);
                    }
                }
                self.statements(&block.statements);
            }
            Expression::BraceArray { elements, .. } => self.statements(elements),
        }
    }

    /// Checks one message.
    fn site(&mut self, receiver: &Expression, selector: &str, arguments: &[Expression]) {
        let Some(spec) = self.context.table.get(selector) else {
            return;
        };
        let operand = match spec.position {
            0 => receiver,
            n => match arguments.get(n - 1) {
                Some(argument) => argument,
                None => return,
            },
        };
        let keywords: Vec<&str> = selector.split_inclusive(':').collect();
        let plan = if selector.ends_with(':') && keywords.len() == arguments.len() {
            under_index(&keywords).map(|i| &arguments[i])
        } else {
            None
        };
        match operand {
            Expression::Block(block) => self.block(block, selector, spec.kind, plan),
            Expression::BraceArray { elements, .. } => {
                for element in elements {
                    if let Expression::Block(block) = statement_value(element) {
                        self.block(block, selector, spec.kind, plan);
                    }
                }
            }
            _ => {}
        }
    }

    fn block(
        &mut self,
        block: &BlockNode,
        selector: &str,
        kind: BoundaryKind,
        plan: Option<&Expression>,
    ) {
        let Some(compiled) = self.blocks.get(&(block.span.start, block.span.end)) else {
            return;
        };
        let entries = &compiled.manifest.entries;
        // The names a literal plan snapshots; `None` for a plan the compiler cannot read.
        let snapshots: Option<Vec<String>> = match plan {
            None => Some(Vec::new()),
            Some(argument) => literal_names(argument, false).map(|n| n.names),
        };
        if let Some(snapshots) = &snapshots {
            let mut cells: Vec<String> = entries
                .iter()
                .filter(|e| e.kind == CaptureKind::MutableCell && !snapshots.contains(&e.name))
                .map(|e| e.name.clone())
                .collect();
            cells.dedup();
            if !cells.is_empty() {
                let message = cells_message(selector, &cells);
                self.warnings.push(BoundaryWarning {
                    span: block.span,
                    selector: selector.to_string(),
                    check: BoundaryCheck::MutableCells(cells),
                    message,
                });
            }
        }
        let captures_self = entries.iter().any(|e| e.kind == CaptureKind::SelfReference);
        let lendable = kind == BoundaryKind::Structured && plan.is_some();
        if captures_self && self.context.receiver == ReceiverKind::Owned && !lendable {
            let through = self.instance_variables_in(block);
            let message = self_message(selector, kind, self.context.class_name, &through);
            self.warnings.push(BoundaryWarning {
                span: block.span,
                selector: selector.to_string(),
                check: BoundaryCheck::SelfReference(through),
                message,
            });
        }
    }

    /// The instance variables `block` (nested blocks included) uses, in order of first use,
    /// leaving out names the method declares as well.
    fn instance_variables_in(&self, block: &BlockNode) -> Vec<String> {
        let mut names = Vec::new();
        visit_block(block, &mut |e| {
            let name = match e {
                Expression::Variable(v) => &v.name,
                Expression::Assignment { target, .. } => &target.name,
                _ => return,
            };
            if self.context.instance_variables.iter().any(|i| i == name)
                && !self.declared.contains(name.as_str())
                && !names.contains(name)
            {
                names.push(name.clone());
            }
        });
        names
    }
}

/// `a`, `a and b`, `a, b and c`.
fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

fn article(name: &str) -> &'static str {
    if name.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

fn cells_message(selector: &str, cells: &[String]) -> String {
    let (noun, pronoun) = if cells.len() == 1 {
        ("cell", "it")
    } else {
        ("cells", "them")
    };
    format!(
        "the block of #{selector} captures the var {noun} {} without a snapshot \
         (InvalidCapture at run time): name {pronoun} in the operation's under: plan \
         (#({})), or bind the value to a temporary before the block",
        joined(cells),
        cells.join(" ")
    )
}

fn self_message(
    selector: &str,
    kind: BoundaryKind,
    class_name: &str,
    through: &[String],
) -> String {
    let reached = if through.is_empty() {
        String::new()
    } else {
        format!(" (through {})", joined(through))
    };
    let instead = match kind {
        BoundaryKind::Independent => format!(
            "bind the values the block needs to temporaries before it, or make {class_name} an \
             actor and send it requests (inside a turn, capture Actor current rather than self)"
        ),
        BoundaryKind::Structured => {
            "bind the values the block needs to temporaries before the operation, or lend the \
             receiver's state with an under: plan (BorrowRequest readOnly: aFootprint of its \
             region)"
                .to_string()
        }
    };
    format!(
        "the block of #{selector} captures self{reached}; {} {class_name} owned by a process or \
         an actor cannot cross the boundary (BoundaryViolation at run time): {instead}",
        article(class_name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClassContext, PermissiveGlobals, compile_doit, compile_method};

    fn table() -> BoundaryTable {
        let mut table = BoundaryTable::new();
        let independent = BoundarySpec {
            position: 0,
            kind: BoundaryKind::Independent,
        };
        table.declare("future", independent);
        table.declare("futureUnder:", independent);
        table.declare(
            "execute:",
            BoundarySpec {
                position: 1,
                kind: BoundaryKind::Independent,
            },
        );
        let structured = BoundarySpec {
            position: 1,
            kind: BoundaryKind::Structured,
        };
        table.declare("parallelCollect:", structured);
        table.declare("parallelCollect:under:", structured);
        table.declare("forkAll:", structured);
        table
    }

    fn warnings(source: &str, receiver: ReceiverKind) -> Vec<BoundaryWarning> {
        let node = mt_syntax::parse_method(source).expect("parses");
        let class = ClassContext::new("Account", &["balance", "rate"], &[], false);
        let method = compile_method(&node, &class, &PermissiveGlobals).expect("compiles");
        let table = table();
        let variables = class.instance_variables.clone();
        let context = BoundaryContext {
            table: &table,
            receiver,
            class_name: "Account",
            instance_variables: &variables,
        };
        method_warnings(&node, &method, &context).unwrap()
    }

    #[test]
    fn self_reached_through_instance_variables_is_reported_for_a_future() {
        let found = warnings(
            "projection ^ [ balance * rate ] future",
            ReceiverKind::Owned,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].check,
            BoundaryCheck::SelfReference(vec!["balance".into(), "rate".into()])
        );
        assert!(
            found[0]
                .message
                .contains("captures self (through balance and rate)")
        );
        assert!(
            found[0]
                .message
                .contains("an Account owned by a process or an actor cannot cross")
        );
        assert!(found[0].message.contains("make Account an actor"));
    }

    #[test]
    fn a_nested_use_of_self_is_reported_and_a_value_receiver_is_not() {
        let source = "run ^ [ #(1 2) collect: [ :x | self scale: x ] ] future";
        assert_eq!(warnings(source, ReceiverKind::Owned).len(), 1);
        assert!(warnings(source, ReceiverKind::Shareable).is_empty());
        assert!(warnings(source, ReceiverKind::Unknown).is_empty());
    }

    #[test]
    fn values_bound_before_the_block_are_not_reported() {
        let source = "projection | b r | b := balance. r := rate. ^ [ b * r ] future";
        assert!(warnings(source, ReceiverKind::Owned).is_empty());
    }

    #[test]
    fn a_var_cell_is_reported_unless_a_literal_plan_names_it() {
        let found = warnings(
            "count | var n | n := 1. ^ [ n + 1 ] future",
            ReceiverKind::Owned,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].check,
            BoundaryCheck::MutableCells(vec!["n".into()])
        );
        assert!(found[0].message.contains("under: plan (#(n))"));
        let covered = "count | var n | n := 1. ^ [ n + 1 ] futureUnder: #(n)";
        assert!(warnings(covered, ReceiverKind::Owned).is_empty());
        let unknown = "count: p | var n | n := 1. ^ [ n + 1 ] futureUnder: p";
        assert!(warnings(unknown, ReceiverKind::Owned).is_empty());
    }

    #[test]
    fn a_structured_operation_reports_self_only_without_a_plan() {
        let plain = "all ^ #(1 2) parallelCollect: [ :x | x * rate ]";
        assert_eq!(warnings(plain, ReceiverKind::Owned).len(), 1);
        assert!(
            warnings(plain, ReceiverKind::Owned)[0]
                .message
                .contains("lend the receiver's state")
        );
        let planned = "all: p ^ #(1 2) parallelCollect: [ :x | x * rate ] under: p";
        assert!(warnings(planned, ReceiverKind::Owned).is_empty());
    }

    #[test]
    fn an_argument_position_and_a_brace_array_of_blocks_are_checked() {
        assert_eq!(
            warnings("go ^ Task execute: [ self go ]", ReceiverKind::Owned).len(),
            1
        );
        assert_eq!(
            warnings(
                "go: s ^ s forkAll: { [ 1 ]. [ self go ]. [ rate ] }",
                ReceiverKind::Owned
            )
            .len(),
            2
        );
    }

    #[test]
    fn a_block_in_a_variable_and_a_silenced_method_are_not_checked() {
        assert!(warnings("go | b | b := [ self go ]. ^ b future", ReceiverKind::Owned).is_empty());
        assert!(
            warnings(
                "go <expectsBoundaryRejection> ^ [ self go ] future",
                ReceiverKind::Owned
            )
            .is_empty()
        );
    }

    #[test]
    fn a_doit_reports_its_var_cells() {
        let node = mt_syntax::parse_doit("| var t | t := 1. [ t ] future").expect("parses");
        let class = ClassContext::empty("UndefinedObject", false);
        let method = compile_doit(&node, &class, &PermissiveGlobals).expect("compiles");
        let table = table();
        let context = BoundaryContext {
            table: &table,
            receiver: ReceiverKind::Shareable,
            class_name: "UndefinedObject",
            instance_variables: &[],
        };
        let found = doit_warnings(&node, &method, &context).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].check,
            BoundaryCheck::MutableCells(vec!["t".into()])
        );
    }

    #[test]
    fn pragmas_declare_the_table_and_chains_classify_the_receiver() {
        let node = mt_syntax::parse_method("future <boundaryBlock: 0 kind: #independent> ^ self")
            .expect("parses");
        let table =
            BoundaryTable::from_pragmas([(node.selector.as_str(), node.pragmas.as_slice())]);
        assert_eq!(
            table.get("future"),
            Some(BoundarySpec {
                position: 0,
                kind: BoundaryKind::Independent
            })
        );
        let chain = ["Account", "IdentityObject", "Object"];
        assert_eq!(ReceiverKind::of_chain(false, chain), ReceiverKind::Owned);
        assert_eq!(ReceiverKind::of_chain(true, chain), ReceiverKind::Shareable);
        let value = ["Money", "ValueObject", "Object"];
        assert_eq!(
            ReceiverKind::of_chain(false, value),
            ReceiverKind::Shareable
        );
        let class = ["Class", "Behavior", "IdentityObject", "Object"];
        assert_eq!(
            ReceiverKind::of_chain(false, class),
            ReceiverKind::Shareable
        );
        assert_eq!(
            ReceiverKind::of_chain(false, ["Object"]),
            ReceiverKind::Unknown
        );
        // ADR-T01 B.1, D.1 (slice tessera-hood-standin): below the third root a resident is
        // owned; the stand-ins' protocol runs on stand-ins, which cross every boundary.
        let remote = ["Stock", "RemoteObject", "Object"];
        assert_eq!(ReceiverKind::of_chain(false, remote), ReceiverKind::Owned);
        assert_eq!(
            ReceiverKind::of_chain(true, remote),
            ReceiverKind::Shareable
        );
        let protocol = ["RemoteStandIn", "RemoteObject", "Object"];
        assert_eq!(
            ReceiverKind::of_chain(false, protocol),
            ReceiverKind::Shareable
        );
    }
}
