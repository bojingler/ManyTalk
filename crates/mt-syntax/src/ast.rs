//! The abstract syntax tree produced by [`crate::parser`].
//!
//! A tree is as high as its source nests; whoever walks one takes a stack for its `levels`
//! ([`crate::nesting`]).
//!
//! The tree is owned (names are `String`s) so it may outlive the source text; every node
//! records the byte [`Span`] it was parsed from. Notes for the compiler:
//!
//! - Pseudo-variables `self`, `super` and `thisContext` are [`Expression::Variable`]s with
//!   those names; `nil`, `true` and `false` are [`Literal`]s. The parser guarantees that no
//!   reserved word is ever an assignment target, argument or temporary.
//! - A [`Expression::Send`] with receiver `Variable("super")` is a super send.
//! - A [`Expression::Cascade`] holds the receiver *of the first message* and all messages,
//!   so `Transcript show: 'a'; cr` has receiver `Transcript` and two messages.
//! - Keyword selectors are stored joined (`at:put:`); the message kind tells how many
//!   arguments to expect (`Unary` 0, `Binary` 1, `Keyword` = number of colons).
//! - Integer literals keep their text; `value` is `None` when the value does not fit in
//!   `i64`, in which case [`crate::lexer::NumberParts::parse`] on the text gives the radix
//!   and digits for building a large integer. Radix floats and `1e-3` are `Float`s.
//! - Inside a `primitive:` pragma a bare identifier argument (`error: ec`) is recorded as
//!   [`Literal::Symbol`].
//! - Statements after a `^` return are kept (Pharo accepts them with a warning); the
//!   compiler should report them as unreachable.
//! - `true`, `false` and `nil` may appear as *unary selectors* (`RBCondition true`), in
//!   which case they are ordinary [`Expression::Send`]s.
//! - Temporaries are [`Temporary`] declarations carrying their form (ADR-012 §1): `| x |`
//!   ([`TemporaryForm::Plain`]: an assign-once binding under the default `#immutable` package
//!   policy, a mutable cell under `#classic`), `| var x |` ([`TemporaryForm::Var`]: a mutable
//!   lexical cell) and `| x := expr |` ([`TemporaryForm::Initialised`]: a binding bound to
//!   `expr` before the first statement, in declaration order). The parser records forms only;
//!   what they mean is the compiler's scope analysis.

use crate::Span;
use crate::nesting::{ORDINARY_LEVELS, for_levels};

/// A method definition: pattern, declarations and body.
#[derive(Debug, PartialEq)]
pub struct MethodNode {
    /// The selector (`foo`, `+`, `at:put:`).
    pub selector: String,
    /// The argument names, one per keyword part or one for a binary selector.
    pub arguments: Vec<Variable>,
    /// The declared temporaries.
    pub temporaries: Vec<Temporary>,
    /// Pragmas, in source order, whether written before or after the temporaries.
    pub pragmas: Vec<Pragma>,
    /// The body.
    pub statements: Vec<Statement>,
    /// Spans of all comments in the method, in source order.
    pub comments: Vec<Span>,
    /// From the first token of the pattern to the last token of the body.
    pub span: Span,
    /// The height of the tree, by which a walk takes a stack ([`crate::nesting`]).
    pub levels: u32,
}

/// A copy descends into the tree, so it is made on a stack that is for it.
impl Clone for MethodNode {
    fn clone(&self) -> Self {
        let copy = || Self {
            selector: self.selector.clone(),
            arguments: self.arguments.clone(),
            temporaries: self.temporaries.clone(),
            pragmas: self.pragmas.clone(),
            statements: self.statements.clone(),
            comments: self.comments.clone(),
            span: self.span,
            levels: self.levels,
        };
        for_levels(self.levels, copy).expect("a stack for a copy of the tree")
    }
}

impl Drop for MethodNode {
    fn drop(&mut self) {
        if self.levels > ORDINARY_LEVELS {
            let mut parts = Parts::default();
            parts.statements(&mut self.statements);
            parts.temporaries(&mut self.temporaries);
            for pragma in &mut self.pragmas {
                parts.literals.append(&mut pragma.arguments);
            }
            parts.dismantle();
        }
    }
}

/// An expression sequence evaluated on its own (a doit); see [`crate::parse_doit`].
#[derive(Debug, PartialEq)]
pub struct DoItNode {
    /// The declared temporaries.
    pub temporaries: Vec<Temporary>,
    /// The statements.
    pub statements: Vec<Statement>,
    /// Spans of all comments, in source order.
    pub comments: Vec<Span>,
    /// From the first to the last token.
    pub span: Span,
    /// The height of the tree, by which a walk takes a stack ([`crate::nesting`]).
    pub levels: u32,
}

/// A copy descends into the tree, so it is made on a stack that is for it.
impl Clone for DoItNode {
    fn clone(&self) -> Self {
        let copy = || Self {
            temporaries: self.temporaries.clone(),
            statements: self.statements.clone(),
            comments: self.comments.clone(),
            span: self.span,
            levels: self.levels,
        };
        for_levels(self.levels, copy).expect("a stack for a copy of the tree")
    }
}

impl Drop for DoItNode {
    fn drop(&mut self) {
        if self.levels > ORDINARY_LEVELS {
            let mut parts = Parts::default();
            parts.statements(&mut self.statements);
            parts.temporaries(&mut self.temporaries);
            parts.dismantle();
        }
    }
}

/// The parts of a high tree that is dropped: each is taken apart before it goes, so that a level
/// costs a turn of a loop and no native frame.
#[derive(Default)]
struct Parts {
    expressions: Vec<Expression>,
    literals: Vec<Literal>,
}

impl Parts {
    fn statements(&mut self, statements: &mut Vec<Statement>) {
        let values = statements.drain(..).map(|statement| match statement {
            Statement::Expression(value) | Statement::Return { value, .. } => value,
        });
        self.expressions.extend(values);
    }

    fn temporaries(&mut self, temporaries: &mut Vec<Temporary>) {
        for temporary in temporaries.drain(..) {
            if let TemporaryForm::Initialised { initialiser } = temporary.form {
                self.expressions.push(initialiser);
            }
        }
    }

    fn dismantle(mut self) {
        while let Some(expression) = self.expressions.pop() {
            match expression {
                Expression::Literal { value, .. } => self.literals.push(value),
                Expression::Variable(_) => {}
                Expression::Assignment { value, .. } => self.expressions.push(*value),
                Expression::Send {
                    receiver,
                    arguments,
                    ..
                } => {
                    self.expressions.push(*receiver);
                    self.expressions.extend(arguments);
                }
                Expression::Cascade {
                    receiver, messages, ..
                } => {
                    self.expressions.push(*receiver);
                    for message in messages {
                        self.expressions.extend(message.arguments);
                    }
                }
                Expression::Block(mut block) => {
                    self.statements(&mut block.statements);
                    self.temporaries(&mut block.temporaries);
                }
                Expression::BraceArray { mut elements, .. } => self.statements(&mut elements),
            }
        }
        while let Some(literal) = self.literals.pop() {
            if let Literal::Array(items) = literal {
                self.literals.extend(items);
            }
        }
    }
}

/// A block closure literal.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockNode {
    /// The block parameters (`:x`).
    pub arguments: Vec<Variable>,
    /// The declared temporaries.
    pub temporaries: Vec<Temporary>,
    /// The body.
    pub statements: Vec<Statement>,
    /// From `[` to `]` inclusive.
    pub span: Span,
}

/// A variable occurrence or declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    /// The name.
    pub name: String,
    /// The span of the name.
    pub span: Span,
}

/// One declaration inside a temporaries bar (ADR-012 §1).
#[derive(Clone, Debug, PartialEq)]
pub struct Temporary {
    /// The declared name and the span of the name.
    pub variable: Variable,
    /// How the temporary is declared.
    pub form: TemporaryForm,
    /// The whole declaration: from the `var` marker or the name to the end of the name or of
    /// the initialiser.
    pub span: Span,
}

impl Temporary {
    /// A plain declaration `x` covering `variable`'s span.
    pub fn plain(variable: Variable) -> Self {
        let span = variable.span;
        Self {
            variable,
            form: TemporaryForm::Plain,
            span,
        }
    }

    /// The declared name.
    pub fn name(&self) -> &str {
        &self.variable.name
    }

    /// The initialiser of an initialised declaration.
    pub fn initialiser(&self) -> Option<&Expression> {
        match &self.form {
            TemporaryForm::Initialised { initialiser } => Some(initialiser),
            _ => None,
        }
    }
}

/// The form of a temporary declaration (ADR-012 §1). Each form is defined by its binding-block
/// desugaring (ADR-012 §3): a plain temporary bound by its one assignment statement is
/// `[:x | rest] value: expr` at that statement, an initialised one is the same at the start of
/// the body, and a `var` cell is the classic Smalltalk-80 temporary.
#[derive(Clone, Debug, PartialEq)]
pub enum TemporaryForm {
    /// `| x |`: an assign-once binding (a mutable cell under the `#classic` package policy).
    Plain,
    /// `| var x |`: a mutable lexical cell; `marker` is the span of the word `var`.
    Var {
        /// The span of the contextual marker `var`.
        marker: Span,
    },
    /// `| x := expr |`: an immutable binding initialised before the first statement. The
    /// initialiser is a primary — a literal, a variable, a block, a brace array or a
    /// parenthesised expression — so that the next declaration cannot be mistaken for a
    /// unary message (`| a := 0 b |` declares `a` and `b`).
    Initialised {
        /// The initialiser expression.
        initialiser: Expression,
    },
}

/// A method pragma such as `<primitive: 60>`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pragma {
    /// The selector (`primitive:`, `primitive:module:`, `foo`, `+`).
    pub selector: String,
    /// One literal per keyword part (none for a unary pragma).
    pub arguments: Vec<Literal>,
    /// From `<` to `>` inclusive.
    pub span: Span,
}

/// One statement of a body.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    /// An expression evaluated for effect or as the block value.
    Expression(Expression),
    /// `^ expression` — a method return, non-local when inside a block.
    Return {
        /// The returned expression.
        value: Expression,
        /// From `^` to the end of the expression.
        span: Span,
    },
}

impl Statement {
    /// The span of the statement.
    pub fn span(&self) -> Span {
        match self {
            Statement::Expression(e) => e.span(),
            Statement::Return { span, .. } => *span,
        }
    }
}

/// How a message is written, which fixes its arity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageKind {
    /// `receiver foo`
    Unary,
    /// `receiver + argument`
    Binary,
    /// `receiver at: i put: v`
    Keyword,
}

/// One message of a cascade.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    /// The selector.
    pub selector: String,
    /// The arguments.
    pub arguments: Vec<Expression>,
    /// Unary, binary or keyword.
    pub kind: MessageKind,
    /// From the selector to the end of the last argument.
    pub span: Span,
}

/// An expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    /// A literal constant.
    Literal {
        /// The value.
        value: Literal,
        /// The literal's span (for a negative number this includes the `-`).
        span: Span,
    },
    /// A variable reference, including the pseudo-variables.
    Variable(Variable),
    /// `target := value`
    Assignment {
        /// The assigned variable.
        target: Variable,
        /// The assigned expression.
        value: Box<Expression>,
        /// From the target to the end of the value.
        span: Span,
    },
    /// A message send.
    Send {
        /// The receiver.
        receiver: Box<Expression>,
        /// The selector.
        selector: String,
        /// The arguments.
        arguments: Vec<Expression>,
        /// Unary, binary or keyword.
        kind: MessageKind,
        /// From the receiver to the end of the last argument (or the unary selector).
        span: Span,
    },
    /// `receiver m1; m2; m3` — every message is sent to the same receiver.
    Cascade {
        /// The receiver of all messages.
        receiver: Box<Expression>,
        /// The messages, at least two.
        messages: Vec<Message>,
        /// From the receiver to the end of the last message.
        span: Span,
    },
    /// A block literal.
    Block(BlockNode),
    /// `{ e1. e2 }` — an `Array` built at run time.
    BraceArray {
        /// The elements; normally all [`Statement::Expression`], but Pharo accepts a `^`
        /// return as an element (`{ 1. ^ 2 }`) and so does the parser.
        elements: Vec<Statement>,
        /// From `{` to `}` inclusive.
        span: Span,
    },
}

impl Expression {
    /// The span of the expression.
    pub fn span(&self) -> Span {
        match self {
            Expression::Literal { span, .. }
            | Expression::Assignment { span, .. }
            | Expression::Send { span, .. }
            | Expression::Cascade { span, .. }
            | Expression::BraceArray { span, .. } => *span,
            Expression::Variable(v) => v.span,
            Expression::Block(b) => b.span,
        }
    }
}

/// A literal constant.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// An integer in any radix, possibly with a non-negative exponent (`42`, `16rFF`, `1e3`).
    Integer {
        /// The literal text, including a leading `-` for negative literals.
        text: String,
        /// The value when it fits in `i64`.
        value: Option<i64>,
    },
    /// A float (`1.5`, `1.0e-5`, `2r1.1e2`, `1e-3`).
    Float {
        /// The literal text.
        text: String,
        /// The value.
        value: f64,
    },
    /// A scaled decimal (`1.5s2`, `3s`).
    ScaledDecimal {
        /// The literal text.
        text: String,
        /// The scale: the digits after `s`, or the number of fraction digits when omitted.
        scale: u32,
    },
    /// A string with quote escapes resolved.
    String(String),
    /// A symbol without the `#` (`foo`, `at:put:`, `+`, or any text from `#'...'`).
    Symbol(String),
    /// A character.
    Character(char),
    /// A literal array `#( ... )`, including nested `( ... )`.
    Array(Vec<Literal>),
    /// A byte array `#[ ... ]`.
    ByteArray(Vec<u8>),
    /// `true`
    True,
    /// `false`
    False,
    /// `nil`
    Nil,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_reported_for_every_node_kind() {
        let var = Variable {
            name: "x".into(),
            span: Span::new(0, 1),
        };
        let lit = Expression::Literal {
            value: Literal::Nil,
            span: Span::new(5, 8),
        };
        assert_eq!(Expression::Variable(var.clone()).span(), Span::new(0, 1));
        assert_eq!(lit.span(), Span::new(5, 8));
        let assign = Expression::Assignment {
            target: var.clone(),
            value: Box::new(lit.clone()),
            span: Span::new(0, 8),
        };
        assert_eq!(assign.span(), Span::new(0, 8));
        let send = Expression::Send {
            receiver: Box::new(lit.clone()),
            selector: "foo".into(),
            arguments: vec![],
            kind: MessageKind::Unary,
            span: Span::new(5, 12),
        };
        assert_eq!(send.span(), Span::new(5, 12));
        let cascade = Expression::Cascade {
            receiver: Box::new(lit.clone()),
            messages: vec![],
            span: Span::new(5, 20),
        };
        assert_eq!(cascade.span(), Span::new(5, 20));
        let block = Expression::Block(BlockNode {
            arguments: vec![],
            temporaries: vec![],
            statements: vec![],
            span: Span::new(1, 3),
        });
        assert_eq!(block.span(), Span::new(1, 3));
        let brace = Expression::BraceArray {
            elements: vec![],
            span: Span::new(2, 4),
        };
        assert_eq!(brace.span(), Span::new(2, 4));
        assert_eq!(Statement::Expression(lit.clone()).span(), Span::new(5, 8));
        assert_eq!(
            Statement::Return {
                value: lit,
                span: Span::new(3, 8)
            }
            .span(),
            Span::new(3, 8)
        );
    }
}
