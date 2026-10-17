//! Snapshot-plan entries that name immutable bindings: the check `redundant-snapshot` behind
//! `manytalk lint` (ADR-012 §4, §7).
//!
//! A capture plan names the mutable cells a boundary snapshots (§6.8.5, §6.8.6). A name that
//! resolves to an immutable binding — an argument, a binding-block parameter, an assign-once or
//! initialised temporary — is accepted by the runtime (the copy it asks for is the import of
//! the binding anyway, ADR-011 D.1), so a migration never breaks a build, but the entry is
//! redundant. This module finds such entries in the plan messages of one compiled method:
//! every send whose selector has a keyword part `snapshotting:` or `…Snapshotting:`
//! (`futureSnapshotting:`, `asSafeCallableSnapshotting:`, `execute:snapshotting:`,
//! `on:snapshotting:`, `futureSnapshotting:transferTo:`, …) with a literal array of symbols as
//! that argument, applied to a literal block: the receiver for `…Snapshotting:`, otherwise the
//! block argument before `snapshotting:`. The block's capture manifest decides, exactly as at
//! run time; a plan message on a block held in a variable, or a free-standing
//! `CapturePlan snapshotting: #(…)`, is not checked.
//!
//! Each finding carries the edit that removes the redundant names: a shorter array, or — when
//! no name remains — the plain message the plan form specialises, for the forms whose plain
//! message the corpus defines as the plan message with an empty plan:
//!
//! | Plan message | Plain message |
//! |---|---|
//! | `b futureSnapshotting: #()` | `b future` |
//! | `b futureSnapshotting: #() transferTo: r` | `b futureTransferTo: r` |
//! | `b asSafeCallableSnapshotting: #()` | `b asSafeCallable` |
//! | `Task execute: b snapshotting: #()` | `Task execute: b` |
//! | `Task execute: b snapshotting: #() transferTo: r` | `Task execute: b transferTo: r` |
//! | `Generator on: b snapshotting: #()` | `Generator on: b` |
//!
//! Any other plan message keeps an empty `#()`.

use std::collections::BTreeMap;

use mt_bytecode::{CaptureKind, CompiledBlock, CompiledMethod, Literal as CodeLiteral};
use mt_syntax::Span;
use mt_syntax::ast::{BlockNode, Expression, Literal, MethodNode, Statement};

use crate::convert::{TextEdit, skip_trivia};

/// A plan whose entries name immutable bindings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedundantSnapshot {
    /// The plan message's selector (`futureSnapshotting:`).
    pub selector: String,
    /// The span of the plan argument (`#(log)`) in the method source.
    pub plan: Span,
    /// The names that resolve to immutable bindings of the block's manifest.
    pub redundant: Vec<String>,
    /// The names that stay (mutable cells, or names the block does not reference).
    pub remaining: Vec<String>,
    /// The edit removing the redundant names.
    pub fix: TextEdit,
    /// A short description of the fix (`futureSnapshotting: #(log)` → `future`).
    pub replacement: String,
}

/// The redundant snapshot entries of `method`, compiled from `node`, whose source is `source`.
pub fn redundant_snapshots(
    node: &MethodNode,
    source: &str,
    method: &CompiledMethod,
) -> Vec<RedundantSnapshot> {
    let mut blocks = BTreeMap::new();
    collect_blocks(&method.literals, &mut blocks);
    let mut finder = Finder {
        source,
        blocks,
        findings: Vec::new(),
    };
    for temporary in &node.temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            finder.expression(initialiser);
        }
    }
    finder.statements(&node.statements);
    finder.findings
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

struct Finder<'m, 's> {
    source: &'s str,
    blocks: BTreeMap<(usize, usize), &'m CompiledBlock>,
    findings: Vec<RedundantSnapshot>,
}

impl Finder<'_, '_> {
    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Expression(value) | Statement::Return { value, .. } => {
                    self.expression(value)
                }
            }
        }
    }

    fn block(&mut self, block: &BlockNode) {
        for temporary in &block.temporaries {
            if let Some(initialiser) = temporary.initialiser() {
                self.expression(initialiser);
            }
        }
        self.statements(&block.statements);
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
                self.plan_message(receiver, selector, arguments, false);
                self.expression(receiver);
                arguments.iter().for_each(|a| self.expression(a));
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver);
                for message in messages {
                    self.plan_message(receiver, &message.selector, &message.arguments, true);
                    message.arguments.iter().for_each(|a| self.expression(a));
                }
            }
            Expression::Block(block) => self.block(block),
            Expression::BraceArray { elements, .. } => self.statements(elements),
        }
    }

    /// Checks one message; in a cascade the receiver precedes the first message only, so the
    /// plain-message rewrite is not offered there.
    fn plan_message(
        &mut self,
        receiver: &Expression,
        selector: &str,
        arguments: &[Expression],
        cascade: bool,
    ) {
        let parts: Vec<&str> = selector.split_inclusive(':').collect();
        let Some(index) = parts
            .iter()
            .position(|part| *part == "snapshotting:" || part.ends_with("Snapshotting:"))
        else {
            return;
        };
        if parts.len() != arguments.len() {
            return;
        }
        let Expression::Literal {
            value: Literal::Array(items),
            span: plan,
        } = &arguments[index]
        else {
            return;
        };
        let names: Option<Vec<&str>> = items
            .iter()
            .map(|item| match item {
                Literal::Symbol(name) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let Some(names) = names else {
            return;
        };
        let block = if parts[index] == "snapshotting:" && index > 0 {
            match &arguments[index - 1] {
                Expression::Block(block) => Some(block),
                _ => match receiver {
                    Expression::Block(block) => Some(block),
                    _ => None,
                },
            }
        } else if index == 0 {
            match receiver {
                Expression::Block(block) => Some(block),
                _ => None,
            }
        } else {
            None
        };
        let Some(block) = block else {
            return;
        };
        let Some(compiled) = self.blocks.get(&(block.span.start, block.span.end)) else {
            return;
        };
        let immutable = |name: &str| {
            compiled
                .manifest
                .entries
                .iter()
                .any(|entry| entry.name == name && entry.kind == CaptureKind::ImmutableBinding)
        };
        let (redundant, remaining): (Vec<&str>, Vec<&str>) =
            names.iter().partition(|name| immutable(name));
        if redundant.is_empty() {
            return;
        }
        let plain = if cascade {
            None
        } else {
            self.plain_form(receiver, selector, arguments, index, *plan)
        };
        let (fix, replacement) = if remaining.is_empty() {
            plain.unwrap_or_else(|| {
                (
                    TextEdit {
                        span: *plan,
                        text: "#()".to_string(),
                    },
                    format!("{selector} #()"),
                )
            })
        } else {
            let text = format!("#({})", remaining.join(" "));
            (
                TextEdit {
                    span: *plan,
                    text: text.clone(),
                },
                format!("{selector} {text}"),
            )
        };
        self.findings.push(RedundantSnapshot {
            selector: selector.to_string(),
            plan: *plan,
            redundant: redundant.iter().map(|s| s.to_string()).collect(),
            remaining: remaining.iter().map(|s| s.to_string()).collect(),
            fix,
            replacement,
        });
    }

    /// The edit turning an empty plan message into its plain message (see the module table).
    fn plain_form(
        &self,
        receiver: &Expression,
        selector: &str,
        arguments: &[Expression],
        index: usize,
        plan: Span,
    ) -> Option<(TextEdit, String)> {
        let keyword_start = |after: usize| skip_trivia(self.source, after);
        match (selector, index) {
            ("futureSnapshotting:", 0) | ("asSafeCallableSnapshotting:", 0) => {
                let plain = selector.trim_end_matches("Snapshotting:");
                let start = keyword_start(receiver.span().end);
                Some((
                    TextEdit {
                        span: Span::new(start, plan.end),
                        text: plain.to_string(),
                    },
                    plain.to_string(),
                ))
            }
            ("futureSnapshotting:transferTo:", 0) => {
                let start = keyword_start(receiver.span().end);
                let second = keyword_start(plan.end);
                let end = second + "transferTo:".len();
                (self.source.get(second..end) == Some("transferTo:")).then(|| {
                    (
                        TextEdit {
                            span: Span::new(start, end),
                            text: "futureTransferTo:".to_string(),
                        },
                        "futureTransferTo:".to_string(),
                    )
                })
            }
            (
                "execute:snapshotting:" | "execute:snapshotting:transferTo:" | "on:snapshotting:",
                1,
            ) => {
                let plain = selector.replace("snapshotting:", "");
                Some((
                    TextEdit {
                        span: Span::new(arguments[0].span().end, plan.end),
                        text: String::new(),
                    },
                    plain,
                ))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::apply_edits;
    use crate::{ClassContext, PermissiveGlobals, compile_method};

    fn check(source: &str) -> (Vec<RedundantSnapshot>, String) {
        let node = mt_syntax::parse_method(source).unwrap();
        let class = ClassContext::new("T", &["ivar"], &[], false);
        let method = compile_method(&node, &class, &PermissiveGlobals)
            .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
        let findings = redundant_snapshots(&node, source, &method);
        let mut edits: Vec<TextEdit> = findings.iter().map(|f| f.fix.clone()).collect();
        edits.sort_by_key(|e| (e.span.start, e.span.end));
        let fixed = apply_edits(source, &edits);
        (findings, fixed)
    }

    #[test]
    fn plans_naming_bindings_are_redundant() {
        let (findings, fixed) = check("foo | x | x := 3. ^ [ x + 1 ] futureSnapshotting: #(x)");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].redundant, ["x"]);
        assert!(findings[0].remaining.is_empty());
        assert_eq!(findings[0].replacement, "future");
        assert_eq!(fixed, "foo | x | x := 3. ^ [ x + 1 ] future");
        // A cell stays in the plan; the binding goes.
        let (findings, fixed) =
            check("foo | x var y | x := 3. y := 4. ^ [ x + y ] asSafeCallableSnapshotting: #(x y)");
        assert_eq!(findings[0].remaining, ["y"]);
        assert_eq!(
            fixed,
            "foo | x var y | x := 3. y := 4. ^ [ x + y ] asSafeCallableSnapshotting: #(y)"
        );
        // Arguments and binding-block parameters are bindings too.
        let (_, fixed) = check("foo: a ^ [ a ] asSafeCallableSnapshotting: #(a)");
        assert_eq!(fixed, "foo: a ^ [ a ] asSafeCallable");
        // Nothing to report for cells, unknown names or blocks in variables.
        assert!(
            check("foo | var y | y := 4. ^ [ y ] futureSnapshotting: #(y)")
                .0
                .is_empty()
        );
        assert!(
            check("foo | x | x := 4. ^ [ 1 ] futureSnapshotting: #(nope)")
                .0
                .is_empty()
        );
        assert!(check("foo: b ^ b futureSnapshotting: #(b)").0.is_empty());
        assert!(check("foo ^ CapturePlan snapshotting: #(x)").0.is_empty());
    }

    #[test]
    fn empty_plans_become_the_plain_message() {
        let (_, fixed) = check(
            "foo: r | log | log := Array new: 2. ^ Task\n\t\texecute: [ log at: 1 put: 2 ]\n\t\tsnapshotting: #(log)",
        );
        assert_eq!(
            fixed,
            "foo: r | log | log := Array new: 2. ^ Task\n\t\texecute: [ log at: 1 put: 2 ]"
        );
        let (_, fixed) = check(
            "foo: r | log | log := 1. ^ Task execute: [ log ] snapshotting: #(log) transferTo: r",
        );
        assert_eq!(
            fixed,
            "foo: r | log | log := 1. ^ Task execute: [ log ] transferTo: r"
        );
        let (_, fixed) =
            check("foo: r | log | log := 1. ^ [ log ] futureSnapshotting: #(log) transferTo: r");
        assert_eq!(
            fixed,
            "foo: r | log | log := 1. ^ [ log ] futureTransferTo: r"
        );
        let (_, fixed) =
            check("foo | n | n := 1. ^ Generator on: [ :y | y yield: n ] snapshotting: #(n)");
        assert_eq!(
            fixed,
            "foo | n | n := 1. ^ Generator on: [ :y | y yield: n ]"
        );
        // Without a plain form the plan stays, empty.
        let (findings, fixed) = check(
            "foo | n | n := 1. ^ Generator on: [ :y | y yield: n ] snapshotting: #(n) capacity: 2",
        );
        assert_eq!(findings[0].replacement, "on:snapshotting:capacity: #()");
        assert_eq!(
            fixed,
            "foo | n | n := 1. ^ Generator on: [ :y | y yield: n ] snapshotting: #() capacity: 2"
        );
        // Line breaks before the keyword are kept.
        let (_, fixed) = check("foo | x | x := 1. ^ [ x ]\n\t\tfutureSnapshotting: #(x)");
        assert_eq!(fixed, "foo | x | x := 1. ^ [ x ]\n\t\tfuture");
    }

    #[test]
    fn nested_blocks_and_cascades_are_checked() {
        let (findings, _) = check(
            "foo | x | x := 1. ^ #(1) collect: [ :e | [ e + x ] futureSnapshotting: #(e x) ]",
        );
        assert_eq!(findings[0].redundant, ["e", "x"]);
        let (findings, fixed) = check("foo | x | x := 1. [ x ] future; futureSnapshotting: #(x)");
        assert_eq!(findings.len(), 1);
        assert_eq!(
            fixed,
            "foo | x | x := 1. [ x ] future; futureSnapshotting: #()"
        );
    }
}
