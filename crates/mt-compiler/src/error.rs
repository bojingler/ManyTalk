//! Compile errors: ManyTalk policy violations (ADR-004), undeclared variables, standard
//! Smalltalk rule violations, resource limits and verifier rejections, each with a span
//! into the method source.

use std::fmt;

use mt_bytecode::VerifyErrorKind;
use mt_syntax::Span;

/// A rule of the ManyTalk policy that the permissive parser does not enforce (ADR-004,
/// Consequences).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PolicyRule {
    /// A statement follows a `^` return in the same sequence.
    StatementAfterReturn,
    /// A `^` return is an element of a brace array.
    ReturnInBraceArray,
    /// `true`, `false` or `nil` used as a unary selector.
    ReservedWordSelector,
    /// A store into a method argument, block argument, binding-block parameter or inlined
    /// loop variable: arguments and bindings are enforced immutable bindings (§6.8.4).
    CannotStoreIntoArgument,
    /// A store into `self`, `super`, `thisContext`, `nil`, `true` or `false`.
    CannotStoreIntoReservedWord,
    /// `<primitive: 60>`: ManyTalk primitives are named and declared, never numbered.
    NumberedPrimitive,
    /// `super` used as a value rather than as the receiver of a message (Pharo accepts
    /// `t := super`; ManyTalk keeps the Smalltalk-80 rule).
    SuperAsValue,
    /// A plain temporary (an assign-once binding under the `#immutable` policy) assigned by
    /// more than one statement, or an initialised binding assigned at all (ADR-012 §2 rule 1).
    ReassignedBinding,
    /// A plain temporary or initialised binding assigned inside a block nested in its
    /// declaring scope, inlined or not (ADR-012 §2 rule 1).
    AssignmentInsideBlock,
    /// A plain temporary assigned inside an expression (`(x := e) foo`, `^ x := e`, the
    /// inner target of `a := x := e`) instead of by an assignment statement of its own: the
    /// binding-block desugaring `[:x | rest] value: e` of ADR-012 §3 needs a statement.
    AssignmentInExpression,
    /// A binding read before its assignment statement or initialiser (ADR-012 §2 rule 2).
    UseBeforeAssignment,
    /// A block that references a binding before its assignment statement or initialiser; the
    /// capture would copy `nil` silently (ADR-012 §2 rule 2).
    CaptureBeforeAssignment,
    /// A plain temporary that is never assigned (ADR-012 §2 rule 3).
    UnassignedBinding,
    /// A store into a class-side binding declared `dynamic` (ADR-021 F.1, §6.3): the binding is
    /// a constant holding a `DynamicBinding`, bound for an extent with `value:during:`, never
    /// stored into.
    StoreIntoDynamicBinding,
    /// A method `==` or `~~` in a class other than `Object`, a metaclass included (the
    /// administrator's decision D190): identity is the runtime's, which answers both before any
    /// lookup, so no other class defines them.
    IdentityDefinition,
}

impl PolicyRule {
    /// The rules of the enforced immutable-binding form (ADR-012 §2).
    pub const BINDING_RULES: [PolicyRule; 6] = [
        PolicyRule::ReassignedBinding,
        PolicyRule::AssignmentInsideBlock,
        PolicyRule::AssignmentInExpression,
        PolicyRule::UseBeforeAssignment,
        PolicyRule::CaptureBeforeAssignment,
        PolicyRule::UnassignedBinding,
    ];

    /// Whether the rule is one of [`PolicyRule::BINDING_RULES`].
    pub fn is_binding_rule(self) -> bool {
        PolicyRule::BINDING_RULES.contains(&self)
    }

    /// A short name for reports.
    pub fn name(self) -> &'static str {
        match self {
            PolicyRule::StatementAfterReturn => "statement after return",
            PolicyRule::ReturnInBraceArray => "return in brace array",
            PolicyRule::ReservedWordSelector => "reserved word as selector",
            PolicyRule::CannotStoreIntoArgument => "store into argument",
            PolicyRule::CannotStoreIntoReservedWord => "store into reserved word",
            PolicyRule::NumberedPrimitive => "numbered primitive",
            PolicyRule::SuperAsValue => "super as value",
            PolicyRule::ReassignedBinding => "reassigned binding",
            PolicyRule::AssignmentInsideBlock => "assignment inside block",
            PolicyRule::AssignmentInExpression => "assignment in expression",
            PolicyRule::UseBeforeAssignment => "use before assignment",
            PolicyRule::CaptureBeforeAssignment => "capture before assignment",
            PolicyRule::UnassignedBinding => "unassigned binding",
            PolicyRule::StoreIntoDynamicBinding => "store into dynamic binding",
            PolicyRule::IdentityDefinition => "identity definition",
        }
    }
}

/// The category of a compile error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompileErrorKind {
    /// A ManyTalk policy violation.
    Policy(PolicyRule),
    /// A variable that is neither a temporary, an instance or class variable nor a global.
    UndeclaredVariable,
    /// A name declared twice in one method pattern, temporary list or block header.
    DuplicateVariable,
    /// A malformed `primitive:` pragma (unknown keyword, wrong argument type, unknown effect
    /// category, or two primitive pragmas).
    InvalidPragma,
    /// Too many literals, temporaries or bytecodes, or a jump too far.
    Limit,
    /// The verifier rejected the generated code (a compiler defect).
    Verifier(VerifyErrorKind),
    /// The source did not parse (only from the `*_source` entry points).
    Syntax,
}

/// A compile error with the source range it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileError {
    /// The category.
    pub kind: CompileErrorKind,
    /// What went wrong.
    pub message: String,
    /// Where, in the method source.
    pub span: Span,
}

impl CompileError {
    /// Creates an error.
    pub fn new(kind: CompileErrorKind, message: impl Into<String>, span: Span) -> Self {
        Self {
            kind,
            message: message.into(),
            span,
        }
    }

    /// A policy error.
    pub fn policy(rule: PolicyRule, message: impl Into<String>, span: Span) -> Self {
        Self::new(CompileErrorKind::Policy(rule), message, span)
    }

    /// Whether the error is a policy violation.
    pub fn is_policy(&self) -> bool {
        matches!(self.kind, CompileErrorKind::Policy(_))
    }

    /// Whether the error is a violation of the immutable-binding rule of ADR-012 §2.
    pub fn is_binding_rule(&self) -> bool {
        matches!(self.kind, CompileErrorKind::Policy(rule) if rule.is_binding_rule())
    }

    /// A one-line description with line and column, followed by the offending source line.
    pub fn describe(&self, source: &str) -> String {
        let (line, column) = self.span.line_column(source);
        let line_text = lines(source)
            .nth(line.saturating_sub(1))
            .unwrap_or("")
            .trim();
        format!("{line}:{column}: {}\n    {line_text}", self.message)
    }
}

/// Splits `source` into lines, treating `\r`, `\n` and `\r\n` as terminators (as
/// [`Span::line_column`] does).
fn lines(source: &str) -> impl Iterator<Item = &str> {
    source.split_inclusive(['\r', '\n']).filter_map({
        let mut previous_was_cr = false;
        move |piece| {
            let is_lone_lf = piece == "\n" && previous_was_cr;
            previous_was_cr = piece.ends_with('\r');
            (!is_lone_lf).then(|| piece.trim_end_matches(['\r', '\n']))
        }
    })
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at {}..{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for CompileError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_describe_themselves() {
        let error = CompileError::policy(
            PolicyRule::StatementAfterReturn,
            "statement after ^ is unreachable",
            Span::new(11, 14),
        );
        assert!(error.is_policy());
        assert_eq!(
            error.to_string(),
            "statement after ^ is unreachable at 11..14"
        );
        let described = error.describe("foo\n\t^ 1.\n\tbar");
        assert!(
            described.starts_with("3:2: statement after ^ is unreachable"),
            "{described}"
        );
        assert!(described.ends_with("bar"), "{described}");
        let crlf = CompileError::policy(
            PolicyRule::StatementAfterReturn,
            "statement after ^ is unreachable",
            Span::new(13, 16),
        );
        let described = crlf.describe("foo\r\n\t^ 1.\r\n\tbar");
        assert_eq!(described, "3:2: statement after ^ is unreachable\n    bar");
        assert_eq!(PolicyRule::NumberedPrimitive.name(), "numbered primitive");
        let other = CompileError::new(CompileErrorKind::UndeclaredVariable, "x", Span::new(0, 1));
        assert!(!other.is_policy());
        assert_eq!(other.kind, CompileErrorKind::UndeclaredVariable);
    }
}
