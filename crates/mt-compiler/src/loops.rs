//! The loops that may answer otherwise since each round has variables of its own (ADR-004's
//! amendment of slice WS-FL), for `manytalk lint --loop-variables`.
//!
//! The compiler of 0.11 gave a `var` cell of an inlined loop's block one slot for all rounds, unless
//! a closure captured a parameter or a binding of a round: then the loop was a send, and each round
//! had its own. [`cells_once_shared`] decides as that compiler did and names the cells that all
//! rounds shared while a closure captured them. Whether the closure outlives its round, and so
//! whether the program answers otherwise, it does not know.

use std::cell::RefCell;
use std::collections::HashMap;

use mt_syntax::ast::{BlockNode, Expression, Literal, MethodNode, Statement, Temporary};
use mt_syntax::nesting::{NoStack, for_levels};
use mt_syntax::{Span, TemporariesPolicy};

use crate::bindings::{BindingAnalysis, method_analysis};
use crate::codegen::{InlineForm, inline_form};

/// A `var` cell that all rounds of a loop shared up to 0.11, by its name and the span of the name in
/// its declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCell {
    /// The name.
    pub name: String,
    /// Where it is declared.
    pub declaration: Span,
}

/// The cells of the method that all rounds of a loop shared up to 0.11 while a closure captured
/// them, in the order of the source, under the temporaries policy of its package.
pub fn cells_once_shared(
    node: &MethodNode,
    policy: TemporariesPolicy,
) -> Result<Vec<SharedCell>, NoStack> {
    for_levels(node.levels, || {
        let mut walk = Walk {
            analysis: method_analysis(node, policy),
            sent: RefCell::default(),
            cells: Vec::new(),
        };
        walk.body(&node.temporaries, &node.statements, false);
        walk.cells
    })
}

/// What 0.11 merged into the scope around a send.
struct Merged<'b> {
    blocks: Vec<&'b BlockNode>,
    /// Whether the scope runs the blocks again and again.
    is_loop: bool,
    /// Whether the send is a `to:by:do:`, which was no inline form then.
    has_step: bool,
}

/// The blocks that the send has for 0.11 to merge, by its shape: those of an inline form, and a literal block
/// that is sent `value` with the arguments that it takes, which is a closure now.
fn merged_in_0_11<'b>(
    receiver: &'b Expression,
    selector: &str,
    arguments: &'b [Expression],
) -> Option<Merged<'b>> {
    let merged = |blocks, is_loop| Merged {
        blocks,
        is_loop,
        has_step: false,
    };
    if let Expression::Block(block) = receiver {
        let count = match (selector, arguments) {
            ("value", []) => Some(0),
            (
                "valueWithArguments:",
                [
                    Expression::Literal {
                        value: Literal::Array(items),
                        ..
                    },
                ],
            ) => Some(items.len()),
            (_, [_, ..]) if selector == "value:".repeat(arguments.len()) => {
                Some(arguments.len()).filter(|count| *count <= 4)
            }
            _ => None,
        };
        if count == Some(block.arguments.len()) {
            return Some(merged(vec![block], false));
        }
    }
    Some(match inline_form(receiver, selector, arguments)? {
        InlineForm::IfTrue { then, .. } | InlineForm::And { then, .. } => merged(vec![then], false),
        InlineForm::IfFalse { otherwise, .. } | InlineForm::Or { otherwise, .. } => {
            merged(vec![otherwise], false)
        }
        InlineForm::IfTrueIfFalse {
            then, otherwise, ..
        } => merged(vec![then, otherwise], false),
        InlineForm::While { cond, body, .. } => {
            merged(std::iter::once(cond).chain(body).collect(), true)
        }
        InlineForm::Repeat { body } => merged(vec![body], true),
        InlineForm::ToDo { body, step, .. } => Merged {
            has_step: step.is_some(),
            ..merged(vec![body], true)
        },
        InlineForm::IfNil { first, second, .. } => {
            let second = second.map(|arm| arm.block);
            merged(std::iter::once(first.block).chain(second).collect(), false)
        }
    })
}

struct Walk {
    analysis: BindingAnalysis,
    /// What [`Walk::was_sent`] decided, by the send's receiver and whether it was asked in a loop.
    sent: RefCell<HashMap<(*const Expression, bool), bool>>,
    cells: Vec<SharedCell>,
}

impl Walk {
    fn is_binding(&self, temporary: &Temporary) -> bool {
        let verdict = self.analysis.verdict(temporary.variable.span);
        verdict.is_some_and(|verdict| verdict.is_binding())
    }

    /// Whether 0.11 compiled the inline form as a send: `to:by:do:` always, any other when a closure
    /// captured a parameter or a binding of a block that ran more than once.
    fn was_sent(&self, receiver: &Expression, form: &Merged<'_>, in_loop: bool) -> bool {
        if form.has_step {
            return true;
        }
        if !form.is_loop && !in_loop {
            return false;
        }
        let key = (std::ptr::from_ref(receiver), in_loop);
        let decided = self.sent.borrow().get(&key).copied();
        decided.unwrap_or_else(|| {
            let sent = form.blocks.iter().any(|block| {
                let parameters = block.arguments.iter().map(|a| a.name.as_str());
                let bindings = block.temporaries.iter().filter(|t| self.is_binding(t));
                let names: Vec<&str> = parameters.chain(bindings.map(Temporary::name)).collect();
                self.captured(
                    &block.temporaries,
                    &block.statements,
                    &names,
                    false,
                    in_loop,
                )
            });
            self.sent.borrow_mut().insert(key, sent);
            sent
        })
    }

    /// Whether a closure in the body refers to one of the names, which are visible in it.
    fn captured(
        &self,
        temporaries: &[Temporary],
        statements: &[Statement],
        names: &[&str],
        in_closure: bool,
        in_loop: bool,
    ) -> bool {
        !names.is_empty()
            && parts_of(temporaries, statements)
                .any(|part| self.captured_in(part, names, in_closure, in_loop))
    }

    fn captured_in(
        &self,
        expression: &Expression,
        names: &[&str],
        in_closure: bool,
        in_loop: bool,
    ) -> bool {
        let part = |e: &Expression| self.captured_in(e, names, in_closure, in_loop);
        match expression {
            Expression::Literal { .. } => false,
            Expression::Variable(v) => in_closure && names.contains(&v.name.as_str()),
            Expression::Assignment { target, value, .. } => {
                (in_closure && names.contains(&target.name.as_str())) || part(value)
            }
            Expression::Send {
                receiver,
                selector,
                arguments,
                ..
            } => {
                let form = merged_in_0_11(receiver, selector, arguments)
                    .filter(|form| !self.was_sent(receiver, form, in_loop));
                let merged = form.map_or(Vec::new(), |form| form.blocks);
                std::iter::once(&**receiver)
                    .chain(arguments)
                    .any(|e| match e {
                        Expression::Block(b) if merged.iter().any(|m| std::ptr::eq(*m, b)) => {
                            self.captured_in_block(b, names, in_closure, in_loop)
                        }
                        e => part(e),
                    })
            }
            Expression::Cascade {
                receiver, messages, ..
            } => part(receiver) || messages.iter().any(|m| m.arguments.iter().any(part)),
            Expression::Block(block) => self.captured_in_block(block, names, true, in_loop),
            Expression::BraceArray { elements, .. } => {
                self.captured(&[], elements, names, in_closure, in_loop)
            }
        }
    }

    fn captured_in_block(
        &self,
        block: &BlockNode,
        names: &[&str],
        in_closure: bool,
        in_loop: bool,
    ) -> bool {
        let declared = |name: &str| {
            block.arguments.iter().any(|a| a.name == name)
                || block.temporaries.iter().any(|t| t.name() == name)
        };
        let visible: Vec<&str> = names.iter().copied().filter(|n| !declared(n)).collect();
        let (temporaries, statements) = (&block.temporaries, &block.statements);
        self.captured(temporaries, statements, &visible, in_closure, in_loop)
    }

    /// Walks a body that its scope runs again and again when `in_loop`.
    fn body(&mut self, temporaries: &[Temporary], statements: &[Statement], in_loop: bool) {
        for part in parts_of(temporaries, statements) {
            self.expression(part, in_loop);
        }
    }

    fn expression(&mut self, expression: &Expression, in_loop: bool) {
        match expression {
            Expression::Literal { .. } | Expression::Variable(_) => {}
            Expression::Assignment { value, .. } => self.expression(value, in_loop),
            Expression::Send {
                receiver,
                selector,
                arguments,
                ..
            } => {
                let form = merged_in_0_11(receiver, selector, arguments)
                    .filter(|form| !self.was_sent(receiver, form, in_loop));
                let (merged, is_loop) =
                    form.map_or((Vec::new(), false), |form| (form.blocks, form.is_loop));
                for part in std::iter::once(&**receiver).chain(arguments) {
                    match part {
                        Expression::Block(b) if merged.iter().any(|m| std::ptr::eq(*m, b)) => {
                            self.merged_block(b, in_loop || is_loop);
                        }
                        part => self.expression(part, in_loop),
                    }
                }
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver, in_loop);
                for argument in messages.iter().flat_map(|m| &m.arguments) {
                    self.expression(argument, in_loop);
                }
            }
            Expression::Block(block) => self.body(&block.temporaries, &block.statements, false),
            Expression::BraceArray { elements, .. } => self.body(&[], elements, in_loop),
        }
    }

    /// A block that 0.11 merged into the scope around it.
    fn merged_block(&mut self, block: &BlockNode, in_loop: bool) {
        let (temporaries, statements) = (&block.temporaries, &block.statements);
        for temporary in temporaries {
            if in_loop
                && !self.is_binding(temporary)
                && self.captured(temporaries, statements, &[temporary.name()], false, true)
            {
                self.cells.push(SharedCell {
                    name: temporary.name().to_string(),
                    declaration: temporary.variable.span,
                });
            }
        }
        self.body(temporaries, statements, in_loop);
    }
}

/// The initialisers and the statements of a body.
fn parts_of<'n>(
    temporaries: &'n [Temporary],
    statements: &'n [Statement],
) -> impl Iterator<Item = &'n Expression> {
    let initialisers = temporaries.iter().filter_map(Temporary::initialiser);
    initialisers.chain(statements.iter().map(|statement| match statement {
        Statement::Expression(value) | Statement::Return { value, .. } => value,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(source: &str) -> Vec<String> {
        let node = mt_syntax::parse_method(source).unwrap();
        let cells = cells_once_shared(&node, TemporariesPolicy::Immutable).unwrap();
        cells.into_iter().map(|cell| cell.name).collect()
    }

    #[test]
    fn the_cells_that_all_rounds_of_a_loop_shared() {
        for (source, expected) in [
            (
                "foo 1 to: 3 do: [ :i | | var t | t := i. x add: [ t ] ]",
                "t",
            ),
            (
                "foo [ | var t | t := y. x add: [ t ]. t ] whileTrue: [ | var u | u := y. x add: [ u ] ]",
                "t u",
            ),
            (
                "foo [ y ifTrue: [ | var t | t := y. x add: [ t ] ] ] repeat",
                "t",
            ),
            // Not kept, or kept of a block that ran once.
            ("foo 1 to: 3 do: [ :i | | var t | t := i. x add: t ]", ""),
            ("foo y ifTrue: [ | var t | t := y. x add: [ t ] ]", ""),
            ("foo x do: [ :i | | var t | t := i. y add: [ t ] ]", ""),
            // A send in 0.11: a closure captured the parameter or a binding, or it was to:by:do:.
            (
                "foo 1 to: 3 do: [ :i | | var t | t := i. x add: [ t + i ] ]",
                "",
            ),
            (
                "foo 1 to: 3 do: [ :i | | t var u | t := i. u := t. x add: [ t ]. x add: [ u ] ]",
                "",
            ),
            (
                "foo 3 to: 1 by: -1 do: [ :i | | var t | t := i. x add: [ t ] ]",
                "",
            ),
            (
                "foo 1 to: 3 do: [ :i | | var t | t := 0. 2 to: 1 by: -1 do: [ :j | t := t + i ]. x add: [ t ] ]",
                "",
            ),
        ] {
            assert_eq!(cells(source).join(" "), expected, "{source}");
        }
    }
}
