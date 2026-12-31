//! The enforced immutable-binding form of §6.8.4 as decided by ADR-012: which declared
//! temporaries are assign-once bindings, initialised bindings or mutable cells, and which
//! plain temporaries break the rule.
//!
//! Specification: §6.8.4 ("the corpus must provide an enforced immutable-binding form;
//! ordinary assignable Smalltalk temporaries remain mutable cells unless such a form or an
//! equivalent enforced rule applies"), §6.8.3 (manifests classify the result), ADR-012 §1–§3.
//!
//! # The rule (ADR-012 §2, version one: syntactic, local to one method)
//!
//! Under the `#immutable` package policy (the default; doits always) a plain temporary `x`
//! declared in a scope — a method body, a doit or a block body, inlined or not — must satisfy:
//!
//! 1. **Exactly one assignment statement** `x := expr` among the scope's own statements, and no
//!    other assignment anywhere: a second statement is [`PolicyRule::ReassignedBinding`], an
//!    assignment inside any block nested in the scope (`ifTrue:`, `whileTrue:`, `to:do:` and
//!    `value:` bodies included) [`PolicyRule::AssignmentInsideBlock`], and an assignment that is
//!    not a statement of its own — `(x := e) foo`, `^ x := e`, the inner target of
//!    `a := x := e`, a brace-array element — [`PolicyRule::AssignmentInExpression`] (the
//!    binding-block desugaring `[:x | rest] value: e` of ADR-012 §3 needs a statement).
//! 2. **Assignment before use**: every read of `x`, in the scope or in a nested block, starts
//!    after the end of the assignment statement; otherwise
//!    [`PolicyRule::UseBeforeAssignment`], or [`PolicyRule::CaptureBeforeAssignment`] when the
//!    read is inside a nested block (that block would capture `nil`).
//! 3. **No unassigned bindings**: a plain temporary without any assignment is
//!    [`PolicyRule::UnassignedBinding`].
//!
//! An initialised binding `| x := expr |` is bound at the end of its initialiser, in
//! declaration order, under both policies: any assignment to it is
//! [`PolicyRule::ReassignedBinding`] (or [`PolicyRule::AssignmentInsideBlock`]), and a read in
//! its own or an earlier initialiser is a use before assignment. A `| var x |` cell has no
//! restriction; under the `#classic` policy every plain temporary is such a cell. The variable
//! named by a primitive's `error:` keyword is written by the primitive failure, so a declared
//! one is a cell as well.
//!
//! Every message names the fix (declare `| var x |`). The value of an assignment statement
//! that ends a block or a doit is the bound value (`[:x | x] value: e`).
//!
//! The analysis resolves names lexically with shadowing (a nested block's own parameters and
//! temporaries hide outer ones) and reports per declaration; [`crate::compile_method`] reports
//! the first violation in source order after code generation succeeded, so a duplicate or
//! undeclared variable is reported first, and the converter ([`crate::convert`]) marks every
//! violating temporary `var`.

use std::collections::BTreeMap;

use mt_syntax::ast::{
    BlockNode, DoItNode, Expression, Literal, MethodNode, Pragma, Statement, Temporary,
    TemporaryForm, Variable,
};
use mt_syntax::nesting::{NoStack, for_levels};
use mt_syntax::{Span, TemporariesPolicy};

use crate::error::PolicyRule;

/// The declaration form of a temporary, without its initialiser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeclarationForm {
    /// `| x |`
    Plain,
    /// `| var x |`
    Var,
    /// `| x := expr |`
    Initialised,
}

impl DeclarationForm {
    fn of(temporary: &Temporary) -> Self {
        match temporary.form {
            TemporaryForm::Plain => DeclarationForm::Plain,
            TemporaryForm::Var { .. } => DeclarationForm::Var,
            TemporaryForm::Initialised { .. } => DeclarationForm::Initialised,
        }
    }
}

/// A violation of the rule, as the compiler reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingViolation {
    /// The rule broken: one of [`PolicyRule::BINDING_RULES`].
    pub rule: PolicyRule,
    /// Where: the offending assignment or read, or the declaration of an unassigned binding.
    pub span: Span,
    /// The message, naming the fix.
    pub message: String,
}

/// What a declared temporary is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A mutable lexical cell (`TempKind::Temporary`, `#mutableCell` in manifests): a `var`
    /// declaration, a plain temporary under `#classic`, or a primitive's error variable.
    Cell,
    /// An assign-once binding (`TempKind::Binding`, `#immutableBinding`) bound by the
    /// assignment statement whose span is given.
    Bound {
        /// The span of the binding statement `x := expr`.
        statement: Span,
    },
    /// An initialised binding (`TempKind::Binding`, `#immutableBinding`).
    Initialised,
    /// A temporary that breaks the rule; the compiler rejects the method and the converter
    /// marks the temporary `var`.
    Violation(BindingViolation),
}

impl Verdict {
    /// Whether the temporary compiles to an immutable binding slot.
    pub fn is_binding(&self) -> bool {
        matches!(self, Verdict::Bound { .. } | Verdict::Initialised)
    }
}

/// The analysis result for one declared temporary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporaryReport {
    /// The name.
    pub name: String,
    /// The span of the name in its declaration (the key [`BindingAnalysis::verdict`] uses).
    pub declaration: Span,
    /// The declaration form.
    pub form: DeclarationForm,
    /// Whether the temporary is read anywhere.
    pub read: bool,
    /// What the analysis decided.
    pub verdict: Verdict,
}

/// The analysis of one method or doit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BindingAnalysis {
    /// Every declared temporary, in declaration (source) order.
    pub temporaries: Vec<TemporaryReport>,
    by_declaration: BTreeMap<Span, usize>,
}

impl BindingAnalysis {
    /// The verdict for the temporary declared at `declaration` (its name's span).
    pub fn verdict(&self, declaration: Span) -> Option<&Verdict> {
        self.by_declaration
            .get(&declaration)
            .map(|&index| &self.temporaries[index].verdict)
    }

    /// Every violation, in source order of the offending span.
    pub fn violations(&self) -> Vec<&BindingViolation> {
        let mut violations: Vec<&BindingViolation> = self
            .temporaries
            .iter()
            .filter_map(|report| match &report.verdict {
                Verdict::Violation(violation) => Some(violation),
                _ => None,
            })
            .collect();
        violations.sort_by_key(|violation| (violation.span.start, violation.span.end));
        violations
    }

    /// The violation the compiler reports: the first in source order.
    pub fn first_violation(&self) -> Option<&BindingViolation> {
        self.violations().into_iter().next()
    }
}

/// Analyses a method's temporaries under `policy`.
pub fn analyse_method(
    node: &MethodNode,
    policy: TemporariesPolicy,
) -> Result<BindingAnalysis, NoStack> {
    for_levels(node.levels, || method_analysis(node, policy))
}

/// Analyses a doit's temporaries under `policy` (doits compile under `#immutable`).
pub fn analyse_doit(
    node: &DoItNode,
    policy: TemporariesPolicy,
) -> Result<BindingAnalysis, NoStack> {
    for_levels(node.levels, || doit_analysis(node, policy))
}

/// [`analyse_method`] on a stack that is for the tree.
pub(crate) fn method_analysis(node: &MethodNode, policy: TemporariesPolicy) -> BindingAnalysis {
    let mut walker = Walker::new(policy);
    let exempt = primitive_error_variable(&node.pragmas);
    walker.scope(
        &node.arguments,
        &node.temporaries,
        &node.statements,
        exempt.as_deref(),
    );
    walker.finish()
}

/// [`analyse_doit`] on a stack that is for the tree.
pub(crate) fn doit_analysis(node: &DoItNode, policy: TemporariesPolicy) -> BindingAnalysis {
    let mut walker = Walker::new(policy);
    walker.scope(&[], &node.temporaries, &node.statements, None);
    walker.finish()
}

/// The variable named by the `error:` keyword of a `primitive:` pragma.
pub fn primitive_error_variable(pragmas: &[Pragma]) -> Option<String> {
    let pragma = pragmas
        .iter()
        .find(|pragma| pragma.selector.starts_with("primitive:"))?;
    pragma
        .selector
        .split_inclusive(':')
        .zip(&pragma.arguments)
        .find_map(|(keyword, argument)| match (keyword, argument) {
            ("error:", Literal::Symbol(name)) if !name.is_empty() => Some(name.clone()),
            _ => None,
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EventKind {
    Read,
    Assignment { statement: bool },
}

#[derive(Clone, Copy, Debug)]
struct Event {
    kind: EventKind,
    span: Span,
    /// Inside a block nested in the declaring scope.
    nested: bool,
}

struct Declaration {
    name: String,
    declaration: Span,
    form: DeclarationForm,
    /// A plain temporary subject to the rule (`#immutable`, not an error variable).
    candidate: bool,
    /// For an initialised binding, where its initialiser ends.
    bound_at: Option<usize>,
    /// The previous declaration of the same bar was initialised (for the misparse hint).
    follows_initialiser: bool,
    /// The frame (scope nesting depth) that declares it.
    frame: usize,
    events: Vec<Event>,
}

struct Walker {
    policy: TemporariesPolicy,
    declarations: Vec<Declaration>,
    /// Per open scope, the visible names: `Some(index)` for a declared temporary, `None` for
    /// a parameter (which shadows but is not analysed).
    frames: Vec<Vec<(String, Option<usize>)>>,
}

impl Walker {
    fn new(policy: TemporariesPolicy) -> Self {
        Self {
            policy,
            declarations: Vec::new(),
            frames: Vec::new(),
        }
    }

    fn resolve(&self, name: &str) -> Option<usize> {
        self.frames.iter().rev().find_map(|frame| {
            frame
                .iter()
                .rev()
                .find(|(declared, _)| declared == name)
                .map(|(_, index)| *index)
        })?
    }

    fn current_frame(&self) -> usize {
        self.frames.len() - 1
    }

    fn record(&mut self, variable: &Variable, kind: EventKind, span: Span) {
        let Some(index) = self.resolve(&variable.name) else {
            return;
        };
        let nested = self.current_frame() > self.declarations[index].frame;
        self.declarations[index]
            .events
            .push(Event { kind, span, nested });
    }

    /// A scope: parameters, the temporaries bar (initialisers in declaration order, all names
    /// visible), then the statements.
    fn scope(
        &mut self,
        parameters: &[Variable],
        temporaries: &[Temporary],
        statements: &[Statement],
        exempt: Option<&str>,
    ) {
        let frame = self.frames.len();
        let mut names: Vec<(String, Option<usize>)> = parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), None))
            .collect();
        let mut follows_initialiser = false;
        for temporary in temporaries {
            let form = DeclarationForm::of(temporary);
            let candidate = form == DeclarationForm::Plain
                && self.policy == TemporariesPolicy::Immutable
                && exempt != Some(temporary.name());
            names.push((temporary.name().to_string(), Some(self.declarations.len())));
            self.declarations.push(Declaration {
                name: temporary.name().to_string(),
                declaration: temporary.variable.span,
                form,
                candidate,
                bound_at: temporary.initialiser().map(|e| e.span().end),
                follows_initialiser,
                frame,
                events: Vec::new(),
            });
            follows_initialiser = form == DeclarationForm::Initialised;
        }
        self.frames.push(names);
        for temporary in temporaries {
            if let Some(initialiser) = temporary.initialiser() {
                self.expression(initialiser);
            }
        }
        for statement in statements {
            match statement {
                Statement::Expression(Expression::Assignment {
                    target,
                    value,
                    span,
                }) => {
                    self.expression(value);
                    self.record(target, EventKind::Assignment { statement: true }, *span);
                }
                Statement::Expression(expression) => self.expression(expression),
                Statement::Return { value, .. } => self.expression(value),
            }
        }
        self.frames.pop();
    }

    fn block(&mut self, block: &BlockNode) {
        self.scope(
            &block.arguments,
            &block.temporaries,
            &block.statements,
            None,
        );
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Literal { .. } => {}
            Expression::Variable(variable) => self.record(variable, EventKind::Read, variable.span),
            Expression::Assignment {
                target,
                value,
                span,
            } => {
                self.expression(value);
                self.record(target, EventKind::Assignment { statement: false }, *span);
            }
            Expression::Send {
                receiver,
                arguments,
                ..
            } => {
                self.expression(receiver);
                arguments
                    .iter()
                    .for_each(|argument| self.expression(argument));
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver);
                for message in messages {
                    message
                        .arguments
                        .iter()
                        .for_each(|argument| self.expression(argument));
                }
            }
            Expression::Block(block) => self.block(block),
            Expression::BraceArray { elements, .. } => {
                for element in elements {
                    match element {
                        Statement::Expression(value) | Statement::Return { value, .. } => {
                            self.expression(value)
                        }
                    }
                }
            }
        }
    }

    fn finish(self) -> BindingAnalysis {
        let mut analysis = BindingAnalysis::default();
        for declaration in self.declarations {
            let verdict = verdict(&declaration);
            analysis
                .by_declaration
                .insert(declaration.declaration, analysis.temporaries.len());
            analysis.temporaries.push(TemporaryReport {
                read: declaration
                    .events
                    .iter()
                    .any(|event| event.kind == EventKind::Read),
                name: declaration.name,
                declaration: declaration.declaration,
                form: declaration.form,
                verdict,
            });
        }
        analysis
    }
}

fn violation(rule: PolicyRule, span: Span, message: String) -> Verdict {
    Verdict::Violation(BindingViolation {
        rule,
        span,
        message,
    })
}

fn verdict(declaration: &Declaration) -> Verdict {
    let name = &declaration.name;
    let mut events = declaration.events.clone();
    events.sort_by_key(|event| (event.span.start, event.span.end));
    let assignments: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::Assignment { .. }))
        .collect();
    let reads = events.iter().filter(|event| event.kind == EventKind::Read);
    match declaration.form {
        DeclarationForm::Var => Verdict::Cell,
        DeclarationForm::Plain if !declaration.candidate => Verdict::Cell,
        DeclarationForm::Initialised => {
            if let Some(assignment) = assignments.first() {
                return if assignment.nested {
                    violation(
                        PolicyRule::AssignmentInsideBlock,
                        assignment.span,
                        format!(
                            // ADR-012.
                            "`{name}` has its value from its declaration and cannot be assigned, here inside a block: declare `| var {name} |` and assign it in a statement"
                        ),
                    )
                } else {
                    violation(
                        PolicyRule::ReassignedBinding,
                        assignment.span,
                        format!(
                            // ADR-012.
                            "`{name}` has its value from its declaration and cannot be assigned: declare `| var {name} |` and assign it in a statement"
                        ),
                    )
                };
            }
            let bound_at = declaration.bound_at.unwrap_or(declaration.declaration.end);
            if let Some(read) = reads.clone().find(|read| read.span.start < bound_at) {
                return early_read(name, read, true);
            }
            Verdict::Initialised
        }
        DeclarationForm::Plain => {
            if assignments.is_empty() {
                let hint = if declaration.follows_initialiser {
                    format!(
                        "; an initialiser is a primary, so `| x := self {name} |` declares `x := self` and a temporary `{name}`: write `| x := (self {name}) |`"
                    )
                } else {
                    String::new()
                };
                return violation(
                    PolicyRule::UnassignedBinding,
                    declaration.declaration,
                    format!(
                        // ADR-012.
                        "`{name}` is never assigned, but a temporary without `var` needs its value: assign it, give it one where it is declared (`| {name} := expr |`) or declare `| var {name} |`, which begins with nil{hint}"
                    ),
                );
            }
            for (position, assignment) in assignments.iter().enumerate() {
                let EventKind::Assignment { statement } = assignment.kind else {
                    unreachable!("assignments only")
                };
                if assignment.nested {
                    return violation(
                        PolicyRule::AssignmentInsideBlock,
                        assignment.span,
                        format!(
                            // ADR-012.
                            "`{name}` is assigned inside a block, but a temporary without `var` gets its value in a statement of its own scope: declare `| var {name} |` if its value changes"
                        ),
                    );
                }
                if !statement {
                    return violation(
                        PolicyRule::AssignmentInExpression,
                        assignment.span,
                        format!(
                            // ADR-012.
                            "`{name}` is assigned inside an expression, but a temporary without `var` gets its value in a statement of its own (`{name} := expr.`): make the assignment a statement or declare `| var {name} |`"
                        ),
                    );
                }
                if position > 0 {
                    return violation(
                        PolicyRule::ReassignedBinding,
                        assignment.span,
                        format!(
                            // ADR-012.
                            "`{name}` is assigned more than once, but a temporary without `var` gets its value once: declare `| var {name} |` if its value changes"
                        ),
                    );
                }
            }
            let statement = assignments[0].span;
            if let Some(read) = reads.clone().find(|read| read.span.start < statement.end) {
                return early_read(name, read, false);
            }
            Verdict::Bound { statement }
        }
    }
}

fn early_read(name: &str, read: &Event, initialised: bool) -> Verdict {
    let (what, fix) = if initialised {
        (
            "its initialiser has run",
            "initialisers run in declaration order".to_string(),
        )
    } else {
        (
            "its assignment statement",
            format!("assign it first or declare `| var {name} |`"),
        )
    };
    if read.nested {
        violation(
            PolicyRule::CaptureBeforeAssignment,
            read.span,
            format!(
                // ADR-012.
                "a block references `{name}` before {what} and would capture nil: {fix}"
            ),
        )
    } else {
        violation(
            PolicyRule::UseBeforeAssignment,
            read.span,
            format!(
                // ADR-012.
                "`{name}` is read before {what}, when it has no value yet: {fix}"
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_syntax::parse_method;

    fn analyse(source: &str) -> BindingAnalysis {
        let node = parse_method(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        analyse_method(&node, TemporariesPolicy::Immutable).unwrap()
    }

    fn verdicts(source: &str) -> Vec<(String, String)> {
        analyse(source)
            .temporaries
            .iter()
            .map(|report| {
                let verdict = match &report.verdict {
                    Verdict::Cell => "cell".to_string(),
                    Verdict::Bound { .. } => "bound".to_string(),
                    Verdict::Initialised => "initialised".to_string(),
                    Verdict::Violation(violation) => violation.rule.name().to_string(),
                };
                (report.name.clone(), verdict)
            })
            .collect()
    }

    fn one(source: &str) -> String {
        let verdicts = verdicts(source);
        assert_eq!(verdicts.len(), 1, "{source}: {verdicts:?}");
        verdicts[0].1.clone()
    }

    #[test]
    fn plain_temporaries_follow_the_three_rules() {
        assert_eq!(one("foo | x | x := 3. ^ x"), "bound");
        assert_eq!(one("foo | x | self bar. x := 3. ^ [ x ]"), "bound");
        assert_eq!(one("foo | x | x := 3. x := 4. ^ x"), "reassigned binding");
        assert_eq!(one("foo | x | x := 3. x := x + 1"), "reassigned binding");
        assert_eq!(
            one("foo | x | true ifTrue: [ x := 3 ]. ^ x"),
            "assignment inside block"
        );
        assert_eq!(
            one("foo | x | #(1) do: [ :e | x := e ]. ^ x"),
            "assignment inside block"
        );
        assert_eq!(
            one("foo | x | 1 to: 3 do: [ :i | x := i ]. ^ x"),
            "assignment inside block"
        );
        assert_eq!(
            one("foo | x | [ :a | x := a ] value: 1. ^ x"),
            "assignment inside block"
        );
        assert_eq!(one("foo | x | ^ x := 3"), "assignment in expression");
        assert_eq!(
            one("foo | x | (x := self bar) isNil ifTrue: [ ^ 1 ]. ^ x"),
            "assignment in expression"
        );
        assert_eq!(
            one("foo | x | self bar: (x := 3). ^ x"),
            "assignment in expression"
        );
        assert_eq!(one("foo | x | ^ { x := 3 }"), "assignment in expression");
        assert_eq!(one("foo | x | x := x"), "use before assignment");
        assert_eq!(
            one("foo | x | self bar: x. x := 3"),
            "use before assignment"
        );
        assert_eq!(
            one("foo | x | x := [ x ]. ^ x"),
            "capture before assignment"
        );
        assert_eq!(
            verdicts("foo | x b | b := [ x ]. x := 3. ^ b")[0].1,
            "capture before assignment"
        );
        assert_eq!(
            one("foo | x | true ifTrue: [ self bar: x ]. x := 3"),
            "capture before assignment"
        );
        assert_eq!(one("foo | x | ^ x"), "unassigned binding");
        assert_eq!(one("foo | x | ^ 1"), "unassigned binding");
    }

    #[test]
    fn chained_assignments_bind_the_outer_target_only() {
        assert_eq!(
            verdicts("foo | a b | a := b := 3. ^ a"),
            [
                ("a".to_string(), "bound".to_string()),
                ("b".to_string(), "assignment in expression".to_string())
            ]
        );
    }

    #[test]
    fn block_temporaries_are_scopes_of_their_own() {
        // A block's own temporary is bound by a statement of the block, once per activation,
        // inlined or not.
        assert_eq!(one("foo ^ [ :a | | t | t := a + 1. t ]"), "bound");
        assert_eq!(
            one("foo 1 to: 3 do: [ :i | | t | t := i. self bar: t ]"),
            "bound"
        );
        assert_eq!(one("foo ^ true ifTrue: [ | t | t := 1. t ]"), "bound");
        // The value of a final assignment statement is the bound value.
        assert_eq!(one("foo ^ [ | t | t := 1 ]"), "bound");
        assert_eq!(
            one("foo ^ [ :a | | t | a > 0 ifTrue: [ t := a ]. t ]"),
            "assignment inside block"
        );
        // Shadowing: the inner declaration hides the outer one.
        assert_eq!(
            verdicts("foo | x | x := 1. ^ [ :x | x ]"),
            [("x".to_string(), "bound".to_string())]
        );
        assert_eq!(
            verdicts("foo | x | x := 1. ^ [ | x | x := 2. x ]"),
            [
                ("x".to_string(), "bound".to_string()),
                ("x".to_string(), "bound".to_string())
            ]
        );
    }

    #[test]
    fn var_cells_and_initialised_bindings() {
        assert_eq!(one("foo | var x | x := 1. x := 2. ^ [ x := 3 ]"), "cell");
        assert_eq!(one("foo | var x | ^ x"), "cell");
        assert_eq!(one("foo | x := 3 | ^ x"), "initialised");
        assert_eq!(one("foo | x := 3 | x := 4. ^ x"), "reassigned binding");
        assert_eq!(
            one("foo | x := 3 | ^ [ x := 4 ]"),
            "assignment inside block"
        );
        assert_eq!(one("foo | x := x | ^ x"), "use before assignment");
        assert_eq!(
            verdicts("foo | a := 1 b := (a + 1) | ^ b"),
            [
                ("a".to_string(), "initialised".to_string()),
                ("b".to_string(), "initialised".to_string())
            ]
        );
        assert_eq!(
            verdicts("foo | a := b b := 1 | ^ a"),
            [
                ("a".to_string(), "initialised".to_string()),
                ("b".to_string(), "use before assignment".to_string())
            ]
        );
        assert_eq!(
            verdicts("foo | f := [ b ] b := 1 | ^ f"),
            [
                ("f".to_string(), "initialised".to_string()),
                ("b".to_string(), "capture before assignment".to_string())
            ]
        );
        // A plain temporary read in an initialiser is read before its statement.
        assert_eq!(
            verdicts("foo | a b := a | a := 1. ^ b"),
            [
                ("a".to_string(), "use before assignment".to_string()),
                ("b".to_string(), "initialised".to_string())
            ]
        );
    }

    #[test]
    fn classic_policy_and_error_variables_make_cells() {
        let node = parse_method("foo | x y := 1 | x := 1. x := 2. ^ y").unwrap();
        let analysis = analyse_method(&node, TemporariesPolicy::Classic).unwrap();
        assert_eq!(analysis.temporaries[0].verdict, Verdict::Cell);
        assert_eq!(analysis.temporaries[1].verdict, Verdict::Initialised);
        assert!(analysis.first_violation().is_none());
        // Initialised bindings keep their rule under #classic.
        let node = parse_method("foo | y := 1 | y := 2").unwrap();
        let analysis = analyse_method(&node, TemporariesPolicy::Classic).unwrap();
        assert_eq!(
            analysis.first_violation().map(|v| v.rule),
            Some(PolicyRule::ReassignedBinding)
        );
        // The primitive error variable is written by the primitive failure.
        assert_eq!(one("foo | ec | <primitive: #p error: ec> ^ ec"), "cell");
        assert_eq!(
            primitive_error_variable(
                &parse_method("foo <primitive: #p module: #M error: ec> ^ ec")
                    .unwrap()
                    .pragmas
            ),
            Some("ec".to_string())
        );
        assert_eq!(
            primitive_error_variable(&parse_method("foo <primitive: #p> ^ 1").unwrap().pragmas),
            None
        );
    }

    #[test]
    fn violations_are_reported_in_source_order_with_the_fix() {
        let source = "foo | a b | b := 1. b := 2. a := 1. a := 2. ^ a";
        let analysis = analyse(source);
        let violations = analysis.violations();
        assert_eq!(violations.len(), 2);
        assert_eq!(violations[0].span.slice(source), "b := 2");
        assert_eq!(violations[1].span.slice(source), "a := 2");
        let first = analysis.first_violation().unwrap();
        assert_eq!(first.rule, PolicyRule::ReassignedBinding);
        assert!(
            first.message.contains("declare `| var b |`"),
            "{}",
            first.message
        );
        let source = "foo | x | ^ 1";
        let violation = analyse(source).first_violation().cloned().unwrap();
        assert_eq!(violation.span.slice(source), "x");
        assert!(
            violation.message.contains("| var x |"),
            "{}",
            violation.message
        );
        // The misparse hint after an initialiser.
        let source = "foo | x := self foo | ^ x";
        let violation = analyse(source).first_violation().cloned().unwrap();
        assert_eq!(violation.rule, PolicyRule::UnassignedBinding);
        assert!(
            violation.message.contains("write `| x := (self foo) |`"),
            "{}",
            violation.message
        );
        for rule in PolicyRule::BINDING_RULES {
            assert!(rule.is_binding_rule());
        }
        assert!(!PolicyRule::SuperAsValue.is_binding_rule());
    }

    #[test]
    fn doits_are_analysed_like_methods() {
        let doit = mt_syntax::parse_doit("| a var b | a := 3. b := a. b := b + 1. b").unwrap();
        let analysis = analyse_doit(&doit, TemporariesPolicy::Immutable).unwrap();
        assert!(analysis.temporaries[0].verdict.is_binding());
        assert_eq!(analysis.temporaries[1].verdict, Verdict::Cell);
        assert!(analysis.first_violation().is_none());
        assert!(analysis.temporaries[0].read);
        let declaration = analysis.temporaries[0].declaration;
        assert!(
            analysis
                .verdict(declaration)
                .is_some_and(Verdict::is_binding)
        );
        assert_eq!(analysis.verdict(Span::new(999, 1000)), None);
    }
}
