//! The method-level converter of ADR-012 §7, behind `manytalk convert`: rewrites the source of
//! one method as textual edits computed from the span-carrying AST and the compiler's own
//! analysis ([`crate::bindings`]), never by pattern matching on the text.
//!
//! # To `#immutable` (the default direction)
//!
//! The input is read as classic code: every plain temporary is a mutable cell. A plain
//! temporary is marked `var` (the text `var ` is inserted before its name) when
//!
//! - it breaks a rule of ADR-012 §2 (reassigned, assigned inside a block or inside an
//!   expression, read or captured before its assignment, or never assigned — an unassigned or
//!   unused temporary keeps the classic `nil` cell rather than being removed, so the conversion
//!   stays reversible), or
//! - it is declared in an inlined block that runs more than once per activation of its real
//!   scope (a loop body or condition, or an inlined block inside one) and a closure captures it
//!   ([`crate::loop_shared_temporaries`]): the classic compile shares that cell between
//!   evaluations, a binding would get one per evaluation, so only `var` keeps the behaviour.
//!
//! A conforming temporary is left alone; nothing else changes. The result compiles under
//! `#immutable` with the behaviour it had under `#classic` — `var` is exactly the classic cell
//! and a conforming temporary is never written after a capture — and with the same bytecode
//! apart from the `TEMPS` kinds, the manifest classification and the store instructions of
//! the reclassified slots (`popStoreTemporary` → `popBindTemporary`; `storeTemporary` →
//! `popBindTemporary pushTemporary` for a block's final statement). Converting converted code
//! changes nothing.
//!
//! With `initialised`, the first statement of a scope that binds a conforming plain temporary
//! of that scope (`| x | x := e. rest`) is folded into its declaration (`| x := e | rest`,
//! parenthesising `e` unless it is a primary), when the bar declares no initialised temporary
//! yet and `e` reads no temporary of the same bar; the statement and the whitespace after its
//! period are removed.
//!
//! # To classic (`--to-classic`)
//!
//! `var` markers are removed (with the whitespace after them) and every initialised
//! declaration `x := e` becomes `x`, with the statement `x := e.` inserted before the scope's
//! first statement (or after the bar of an empty scope), separated by the whitespace that
//! precedes that statement when it contains a line break and by a space otherwise; a
//! parenthesised initialiser loses its parentheses. Without `initialised`, converting and
//! converting back restores the original text exactly; with it, the round trip is exact for
//! one statement per line and otherwise equal up to whitespace.

use mt_bytecode::{
    CaptureKind, CompiledBlock, CompiledMethod, Instruction, Literal as CodeLiteral, TempDecl,
    TempKind,
};
use mt_syntax::Span;
use mt_syntax::TemporariesPolicy;
use mt_syntax::ast::{BlockNode, Expression, MethodNode, Statement, Temporary, TemporaryForm};
use mt_syntax::nesting::{NoStack, for_levels};

use crate::bindings::{BindingAnalysis, DeclarationForm, Verdict, method_analysis};
use crate::error::PolicyRule;
use crate::loop_shared_temporaries;

/// The direction of a conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertMode {
    /// Classic code to `#immutable` code: mark `var` where the rule fails.
    ToImmutable {
        /// Fold a scope's first binding statement into an initialised declaration.
        initialised: bool,
    },
    /// `#immutable` code to classic code: drop markers, expand initialisers.
    ToClassic,
}

/// One textual edit: replace `span` of the method source with `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    /// The replaced range (empty for an insertion).
    pub span: Span,
    /// The replacement.
    pub text: String,
}

impl TextEdit {
    fn insert(at: usize, text: impl Into<String>) -> Self {
        Self {
            span: Span::new(at, at),
            text: text.into(),
        }
    }

    fn delete(span: Span) -> Self {
        Self {
            span,
            text: String::new(),
        }
    }
}

/// Why a temporary was marked `var`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkReason {
    /// It breaks this rule of ADR-012 §2.
    Rule(PolicyRule),
    /// A closure captures it in a re-executed inlined block (see the module documentation).
    LoopShared,
}

/// A temporary the conversion marked `var`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    /// The name.
    pub name: String,
    /// The span of the name in its declaration.
    pub declaration: Span,
    /// Why.
    pub reason: MarkReason,
    /// Whether the method reads it (an unread, unassigned temporary is unused).
    pub read: bool,
}

/// The conversion of one method.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MethodConversion {
    /// The edits, sorted and non-overlapping; empty when nothing changes.
    pub edits: Vec<TextEdit>,
    /// The temporaries marked `var` (to `#immutable`).
    pub marked: Vec<Marked>,
    /// Plain temporaries left as assign-once bindings (to `#immutable`).
    pub conforming: usize,
    /// First statements folded into initialised declarations (`initialised`).
    pub folded: usize,
    /// `var` markers removed (to classic).
    pub unmarked: usize,
    /// Initialised declarations expanded into statements (to classic).
    pub expanded: usize,
    /// Whether the classic compile needed for the loop-shared check failed (the method does
    /// not compile under `#classic` either; only the rules of ADR-012 §2 were applied).
    pub classic_compile_failed: bool,
}

impl MethodConversion {
    /// Whether the conversion changes the source.
    pub fn changes(&self) -> bool {
        !self.edits.is_empty()
    }
}

/// Converts one parsed method; `source` is the text `node` was parsed from.
pub fn convert_method(
    node: &MethodNode,
    source: &str,
    mode: ConvertMode,
) -> Result<MethodConversion, NoStack> {
    for_levels(node.levels, || conversion_of(node, source, mode))
}

fn conversion_of(node: &MethodNode, source: &str, mode: ConvertMode) -> MethodConversion {
    let mut conversion = MethodConversion::default();
    match mode {
        ConvertMode::ToImmutable { initialised } => {
            to_immutable(node, source, initialised, &mut conversion)
        }
        ConvertMode::ToClassic => to_classic(node, source, &mut conversion),
    }
    conversion
        .edits
        .sort_by_key(|edit| (edit.span.start, edit.span.end));
    conversion
}

/// Applies sorted, non-overlapping edits to `source`.
pub fn apply_edits(source: &str, edits: &[TextEdit]) -> String {
    let mut out = String::with_capacity(source.len() + edits.len() * 4);
    let mut at = 0;
    for edit in edits {
        debug_assert!(edit.span.start >= at, "overlapping edits");
        out.push_str(&source[at..edit.span.start]);
        out.push_str(&edit.text);
        at = edit.span.end;
    }
    out.push_str(&source[at..]);
    out
}

/// Parses `source`, converts it and answers the new text with the conversion; a source that
/// does not parse is returned as the parse error.
pub fn convert_method_source(
    source: &str,
    mode: ConvertMode,
) -> Result<(String, MethodConversion), mt_syntax::ParseError> {
    let node = mt_syntax::parse_method(source)?;
    let conversion = convert_method(&node, source, mode)
        .map_err(|no_stack| mt_syntax::ParseError::new(no_stack.to_string(), node.span))?;
    Ok((apply_edits(source, &conversion.edits), conversion))
}

// ----- to #immutable -------------------------------------------------------------------------

fn to_immutable(
    node: &MethodNode,
    source: &str,
    initialised: bool,
    conversion: &mut MethodConversion,
) {
    let analysis = method_analysis(node, TemporariesPolicy::Immutable);
    let loop_shared = match loop_shared_temporaries(node) {
        Ok(spans) => spans,
        Err(_) => {
            conversion.classic_compile_failed = true;
            Vec::new()
        }
    };
    for report in &analysis.temporaries {
        if report.form != DeclarationForm::Plain {
            continue;
        }
        let reason = match &report.verdict {
            Verdict::Violation(violation) => Some(MarkReason::Rule(violation.rule)),
            _ if loop_shared.contains(&report.declaration) => Some(MarkReason::LoopShared),
            Verdict::Bound { .. } => None,
            Verdict::Cell | Verdict::Initialised => None,
        };
        match reason {
            Some(reason) => {
                conversion
                    .edits
                    .push(TextEdit::insert(report.declaration.start, "var "));
                conversion.marked.push(Marked {
                    name: report.name.clone(),
                    declaration: report.declaration,
                    reason,
                    read: report.read,
                });
            }
            None => {
                if matches!(report.verdict, Verdict::Bound { .. }) {
                    conversion.conforming += 1;
                }
            }
        }
    }
    if initialised {
        let marked: Vec<Span> = conversion.marked.iter().map(|m| m.declaration).collect();
        let mut folds = Vec::new();
        for_each_scope(node, &mut |temporaries, statements| {
            folds.extend(fold(source, &analysis, &marked, temporaries, statements));
        });
        conversion.folded = folds.len();
        folds.sort_by_key(|fold| fold.statement.start);
        conversion.edits.extend(fold_edits(source, &folds));
    }
}

/// A scope's first statement that becomes an initialised declaration.
struct Fold {
    /// Where the initialiser goes: behind the temporary's name in its bar.
    declaration: usize,
    /// The statement with the full stop and the white space after it.
    statement: Span,
    /// The value it assigns, which moves.
    value: Span,
    /// Whether the value is a primary, which needs no parentheses.
    primary: bool,
}

/// The edits of `folds`, sorted by their statements. A value that moves takes along the folds of the
/// scopes within it, applied to its text, so that no two edits meet.
fn fold_edits(source: &str, folds: &[Fold]) -> Vec<TextEdit> {
    let mut edits = Vec::new();
    let mut rest = folds;
    while let [fold, others @ ..] = rest {
        let within = others.partition_point(|other| other.statement.start < fold.value.end);
        let (inner, after) = others.split_at(within);
        let mut moved = fold_edits(source, inner);
        moved.sort_by_key(|edit| (edit.span.start, edit.span.end));
        for edit in &mut moved {
            let from = fold.value.start;
            edit.span = Span::new(edit.span.start - from, edit.span.end - from);
        }
        let value = apply_edits(fold.value.slice(source), &moved);
        edits.push(TextEdit::insert(
            fold.declaration,
            if fold.primary {
                format!(" := {value}")
            } else {
                format!(" := ({value})")
            },
        ));
        edits.push(TextEdit::delete(fold.statement));
        rest = after;
    }
    edits
}

/// The fold of a scope's first statement into an initialised declaration, if it binds a
/// conforming plain temporary of the scope and the bar has no initialised declaration.
fn fold(
    source: &str,
    analysis: &BindingAnalysis,
    marked: &[Span],
    temporaries: &[Temporary],
    statements: &[Statement],
) -> Option<Fold> {
    if temporaries
        .iter()
        .any(|t| matches!(t.form, TemporaryForm::Initialised { .. }))
    {
        return None;
    }
    let Some(Statement::Expression(Expression::Assignment {
        target,
        value,
        span,
    })) = statements.first()
    else {
        return None;
    };
    let temporary = temporaries.iter().find(|t| {
        t.name() == target.name
            && matches!(t.form, TemporaryForm::Plain)
            && !marked.contains(&t.variable.span)
    })?;
    match analysis.verdict(temporary.variable.span) {
        Some(Verdict::Bound { statement }) if statement == span => {}
        _ => return None,
    }
    if marked
        .iter()
        .any(|m| m.start >= value.span().start && m.start < value.span().end)
    {
        // A `var` inserted inside the value would be moved with it.
        return None;
    }
    let bar: Vec<&str> = temporaries.iter().map(Temporary::name).collect();
    if mentions(value, &bar) {
        // The value reads a temporary of the same bar: as an initialiser it would run before
        // that temporary's statement (or, in a loop body, before its reset); keep the statement.
        return None;
    }
    let removal_end = skip_whitespace(source, statement_end(source, span.end));
    Some(Fold {
        declaration: temporary.variable.span.end,
        statement: Span::new(span.start, removal_end),
        value: value.span(),
        primary: is_primary(value),
    })
}

/// Whether `expression` mentions one of `names` (as a variable or an assignment target,
/// nested blocks included, without regard to shadowing — a conservative answer).
fn mentions(expression: &Expression, names: &[&str]) -> bool {
    let statements = |statements: &[Statement]| {
        statements.iter().any(|statement| match statement {
            Statement::Expression(value) | Statement::Return { value, .. } => {
                mentions(value, names)
            }
        })
    };
    match expression {
        Expression::Literal { .. } => false,
        Expression::Variable(variable) => names.contains(&variable.name.as_str()),
        Expression::Assignment { target, value, .. } => {
            names.contains(&target.name.as_str()) || mentions(value, names)
        }
        Expression::Send {
            receiver,
            arguments,
            ..
        } => mentions(receiver, names) || arguments.iter().any(|a| mentions(a, names)),
        Expression::Cascade {
            receiver, messages, ..
        } => {
            mentions(receiver, names)
                || messages
                    .iter()
                    .any(|m| m.arguments.iter().any(|a| mentions(a, names)))
        }
        Expression::Block(block) => {
            block
                .temporaries
                .iter()
                .filter_map(Temporary::initialiser)
                .any(|e| mentions(e, names))
                || statements(&block.statements)
        }
        Expression::BraceArray { elements, .. } => statements(elements),
    }
}

/// Whether an expression is a primary as written (so it can be an initialiser as is).
fn is_primary(expression: &Expression) -> bool {
    match expression {
        Expression::Literal { .. }
        | Expression::Variable(_)
        | Expression::Block(_)
        | Expression::BraceArray { .. } => true,
        // A parenthesised expression's span includes its parentheses (the parser re-spans it),
        // so it starts before the expression's own first part.
        Expression::Send { receiver, span, .. } | Expression::Cascade { receiver, span, .. } => {
            span.start < receiver.span().start
        }
        Expression::Assignment { target, span, .. } => span.start < target.span.start,
    }
}

// ----- to classic -----------------------------------------------------------------------------

fn to_classic(node: &MethodNode, source: &str, conversion: &mut MethodConversion) {
    let mut classic = Classic {
        source,
        edits: Vec::new(),
        unmarked: 0,
        expanded: 0,
    };
    classic.scope(&node.temporaries, &node.statements, node.span.end);
    conversion.edits = classic.edits;
    conversion.unmarked = classic.unmarked;
    conversion.expanded = classic.expanded;
}

/// The classic direction. An initialiser's text moves into a statement, so the edits of the
/// scopes nested in it are applied to the moved text instead of the method text.
struct Classic<'s> {
    source: &'s str,
    edits: Vec<TextEdit>,
    unmarked: usize,
    expanded: usize,
}

impl Classic<'_> {
    fn scope(&mut self, temporaries: &[Temporary], statements: &[Statement], scope_end: usize) {
        let mut moved: Vec<String> = Vec::new();
        for temporary in temporaries {
            match &temporary.form {
                TemporaryForm::Plain => {}
                TemporaryForm::Var { marker } => {
                    self.edits.push(TextEdit::delete(Span::new(
                        marker.start,
                        temporary.variable.span.start,
                    )));
                    self.unmarked += 1;
                }
                TemporaryForm::Initialised { initialiser } => {
                    self.edits.push(TextEdit::delete(Span::new(
                        temporary.variable.span.end,
                        temporary.span.end,
                    )));
                    let text = self.moved_text(initialiser);
                    let text = match text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
                        // The initialiser is a primary, so a leading parenthesis encloses it.
                        Some(inner) => inner.trim().to_string(),
                        None => text,
                    };
                    moved.push(format!("{} := {text}.", temporary.name()));
                    self.expanded += 1;
                }
            }
        }
        if !moved.is_empty() {
            match statements.first() {
                Some(first) => {
                    let start = first.span().start;
                    let separator = preceding_line_break(self.source, start).unwrap_or(" ");
                    let mut text = moved.join(separator);
                    text.push_str(separator);
                    self.edits.push(TextEdit::insert(start, text));
                }
                None => {
                    let last = temporaries
                        .last()
                        .expect("an initialised temporary")
                        .span
                        .end;
                    let at = bar_end(self.source, last, scope_end);
                    self.edits
                        .push(TextEdit::insert(at, format!(" {}", moved.join(" "))));
                }
            }
        }
        for statement in statements {
            match statement {
                Statement::Expression(value) | Statement::Return { value, .. } => {
                    self.expression(value)
                }
            }
        }
    }

    /// The classic text of an initialiser: its own text with the edits of the scopes nested
    /// in it applied.
    fn moved_text(&mut self, initialiser: &Expression) -> String {
        let mut inner = Classic {
            source: self.source,
            edits: Vec::new(),
            unmarked: 0,
            expanded: 0,
        };
        inner.expression(initialiser);
        self.unmarked += inner.unmarked;
        self.expanded += inner.expanded;
        let span = initialiser.span();
        inner
            .edits
            .sort_by_key(|edit| (edit.span.start, edit.span.end));
        let relative: Vec<TextEdit> = inner
            .edits
            .into_iter()
            .map(|edit| TextEdit {
                span: Span::new(edit.span.start - span.start, edit.span.end - span.start),
                text: edit.text,
            })
            .collect();
        apply_edits(span.slice(self.source), &relative)
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Literal { .. } | Expression::Variable(_) => {}
            Expression::Assignment { value, .. } => self.expression(value),
            Expression::Send {
                receiver,
                arguments,
                ..
            } => {
                self.expression(receiver);
                arguments.iter().for_each(|a| self.expression(a));
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver);
                for message in messages {
                    message.arguments.iter().for_each(|a| self.expression(a));
                }
            }
            Expression::Block(block) => {
                self.scope(&block.temporaries, &block.statements, block.span.end)
            }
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
}

// ----- scopes and text helpers ---------------------------------------------------------------

/// What [`for_each_scope`] calls: `visit(temporaries, statements)` of one scope.
type ScopeVisitor<'v> = dyn FnMut(&[Temporary], &[Statement]) + 'v;

/// Calls `visit(temporaries, statements)` for the method and every block, in source order of
/// their openings.
fn for_each_scope(node: &MethodNode, visit: &mut ScopeVisitor<'_>) {
    visit(&node.temporaries, &node.statements);
    for temporary in &node.temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            expression_scopes(initialiser, visit);
        }
    }
    statements_scopes(&node.statements, visit);
}

fn statements_scopes(statements: &[Statement], visit: &mut ScopeVisitor<'_>) {
    for statement in statements {
        match statement {
            Statement::Expression(value) | Statement::Return { value, .. } => {
                expression_scopes(value, visit)
            }
        }
    }
}

fn block_scopes(block: &BlockNode, visit: &mut ScopeVisitor<'_>) {
    visit(&block.temporaries, &block.statements);
    for temporary in &block.temporaries {
        if let Some(initialiser) = temporary.initialiser() {
            expression_scopes(initialiser, visit);
        }
    }
    statements_scopes(&block.statements, visit);
}

fn expression_scopes(expression: &Expression, visit: &mut ScopeVisitor<'_>) {
    match expression {
        Expression::Literal { .. } | Expression::Variable(_) => {}
        Expression::Assignment { value, .. } => expression_scopes(value, visit),
        Expression::Send {
            receiver,
            arguments,
            ..
        } => {
            expression_scopes(receiver, visit);
            arguments.iter().for_each(|a| expression_scopes(a, visit));
        }
        Expression::Cascade {
            receiver, messages, ..
        } => {
            expression_scopes(receiver, visit);
            for message in messages {
                message
                    .arguments
                    .iter()
                    .for_each(|a| expression_scopes(a, visit));
            }
        }
        Expression::Block(block) => block_scopes(block, visit),
        Expression::BraceArray { elements, .. } => statements_scopes(elements, visit),
    }
}

/// Skips whitespace and comments from `at`; answers the position of the next token.
pub(crate) fn skip_trivia(source: &str, mut at: usize) -> usize {
    let bytes = source.as_bytes();
    loop {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at < bytes.len() && bytes[at] == b'"' {
            match source[at + 1..].find('"') {
                Some(offset) => at += offset + 2,
                None => return source.len(),
            }
        } else {
            return at;
        }
    }
}

fn skip_whitespace(source: &str, mut at: usize) -> usize {
    let bytes = source.as_bytes();
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// The end of a statement ending at `end`: after its terminating period(s) when there are
/// any (comments between are skipped), otherwise `end`.
fn statement_end(source: &str, end: usize) -> usize {
    let mut at = skip_trivia(source, end);
    if source.as_bytes().get(at) != Some(&b'.') {
        return end;
    }
    while source.as_bytes().get(at) == Some(&b'.') {
        at += 1;
        let next = skip_trivia(source, at);
        if source.as_bytes().get(next) == Some(&b'.') {
            at = next;
        }
    }
    at
}

/// The whitespace run that ends at `at`, when it contains a line break.
fn preceding_line_break(source: &str, at: usize) -> Option<&str> {
    let bytes = source.as_bytes();
    let mut start = at;
    while start > 0 && bytes[start - 1].is_ascii_whitespace() {
        start -= 1;
    }
    let run = &source[start..at];
    run.contains(['\n', '\r']).then_some(run)
}

/// The position after the `|` that closes a temporaries bar whose last declaration ends at
/// `after`; `limit` bounds the search (the scope end).
fn bar_end(source: &str, after: usize, limit: usize) -> usize {
    let at = skip_trivia(source, after);
    if at < limit.min(source.len()) && source.as_bytes()[at] == b'|' {
        at + 1
    } else {
        after
    }
}

// ----- equivalence --------------------------------------------------------------------------

/// Checks the property of ADR-012 §8: `immutable` (a converted method compiled under
/// `#immutable`) is `classic` (the classic method compiled under `#classic`) except for the
/// reclassification of temporaries from `#temporary` to `#binding`, the manifest entries that
/// capture them (`#mutableCell` → `#immutableBinding`) and their store instructions
/// (`popStoreTemporary n` → `popBindTemporary n`, `storeTemporary n` → `popBindTemporary n
/// pushTemporary n`, the binding-block desugaring of ADR-012 §3). Jumps are compared by target
/// instruction; source spans are not compared. Answers the first difference.
pub fn equivalent_modulo_bindings(
    classic: &CompiledMethod,
    immutable: &CompiledMethod,
) -> Result<(), String> {
    if classic.selector != immutable.selector
        || classic.num_args != immutable.num_args
        || classic.num_temps != immutable.num_temps
        || classic.max_stack != immutable.max_stack
        || classic.primitive != immutable.primitive
        || classic.pragmas != immutable.pragmas
    {
        return Err("method header".to_string());
    }
    compare_code(
        &[&classic.temps],
        &[&immutable.temps],
        (&classic.temps, &classic.literals, &classic.bytecodes),
        (&immutable.temps, &immutable.literals, &immutable.bytecodes),
    )
}

type Code<'a> = (&'a [TempDecl], &'a [CodeLiteral], &'a [u8]);

fn compare_code(
    classic_chain: &[&[TempDecl]],
    immutable_chain: &[&[TempDecl]],
    classic: Code<'_>,
    immutable: Code<'_>,
) -> Result<(), String> {
    let (classic_temps, classic_literals, classic_code) = classic;
    let (immutable_temps, immutable_literals, immutable_code) = immutable;
    if classic_temps.len() != immutable_temps.len() {
        return Err("temporary count".to_string());
    }
    let mut reclassified = Vec::new();
    for (index, (a, b)) in classic_temps.iter().zip(immutable_temps).enumerate() {
        if a.name != b.name {
            return Err(format!("temporary {index}: {} vs {}", a.name, b.name));
        }
        match (a.kind, b.kind) {
            (x, y) if x == y => {}
            (TempKind::Temporary, TempKind::Binding) => reclassified.push(index as u16),
            (x, y) => return Err(format!("temporary {}: {x:?} vs {y:?}", a.name)),
        }
    }
    let a = normalise(classic_code, &reclassified)?;
    let b = normalise(immutable_code, &[])?;
    if a != b {
        let at = a
            .iter()
            .zip(&b)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(b.len()));
        return Err(format!(
            "instruction {at}: {:?} vs {:?}",
            a.get(at),
            b.get(at)
        ));
    }
    if classic_literals.len() != immutable_literals.len() {
        return Err("literal count".to_string());
    }
    for (x, y) in classic_literals.iter().zip(immutable_literals) {
        match (x.as_block(), y.as_block()) {
            (Some(x), Some(y)) => {
                let mut classic_chain = classic_chain.to_vec();
                classic_chain.push(&x.temps);
                let mut immutable_chain = immutable_chain.to_vec();
                immutable_chain.push(&y.temps);
                compare_block(&classic_chain, &immutable_chain, x, y)?;
            }
            (None, None) if x == y => {}
            _ => return Err(format!("literal {x:?} vs {y:?}")),
        }
    }
    Ok(())
}

fn compare_block(
    classic_chain: &[&[TempDecl]],
    immutable_chain: &[&[TempDecl]],
    classic: &CompiledBlock,
    immutable: &CompiledBlock,
) -> Result<(), String> {
    if classic.num_args != immutable.num_args
        || classic.num_temps != immutable.num_temps
        || classic.max_stack != immutable.max_stack
        || classic.contains_lexical_nlr != immutable.contains_lexical_nlr
        || classic.home_depth != immutable.home_depth
        || classic.manifest.home_descriptor != immutable.manifest.home_descriptor
        || classic.manifest.entries.len() != immutable.manifest.entries.len()
    {
        return Err("block header".to_string());
    }
    for (x, y) in classic
        .manifest
        .entries
        .iter()
        .zip(&immutable.manifest.entries)
    {
        if x.name != y.name || x.scope_level != y.scope_level || x.index != y.index {
            return Err(format!("manifest entry {} vs {}", x.name, y.name));
        }
        if x.kind != y.kind {
            // Only the capture of a reclassified slot may change, and only to an immutable
            // binding (the chains end with the block's own temporaries).
            let owner = classic_chain
                .len()
                .checked_sub(1 + usize::from(x.scope_level))
                .ok_or_else(|| format!("manifest level of {}", x.name))?;
            let slot = usize::from(x.index);
            let was = classic_chain[owner].get(slot).map(|t| t.kind);
            let is = immutable_chain[owner].get(slot).map(|t| t.kind);
            if !(x.kind == CaptureKind::MutableCell
                && y.kind == CaptureKind::ImmutableBinding
                && was == Some(TempKind::Temporary)
                && is == Some(TempKind::Binding))
            {
                return Err(format!("manifest kind of {}", x.name));
            }
        }
    }
    compare_code(
        classic_chain,
        immutable_chain,
        (&classic.temps, &classic.literals, &classic.bytecodes),
        (&immutable.temps, &immutable.literals, &immutable.bytecodes),
    )
}

/// Decodes `code`, rewriting the stores of the `reclassified` slots as the binding-block
/// desugaring compiles them and jumps as target instruction indices.
fn normalise(code: &[u8], reclassified: &[u16]) -> Result<Vec<String>, String> {
    let decoded = Instruction::decode_all(code).map_err(|e| format!("decode: {e:?}"))?;
    let mut index_of_pc = std::collections::BTreeMap::new();
    let mut next = 0usize;
    for (pc, instruction) in &decoded {
        index_of_pc.insert(*pc, next);
        next += match instruction {
            Instruction::StoreTemporary(n) if reclassified.contains(n) => 2,
            _ => 1,
        };
    }
    index_of_pc.insert(code.len(), next);
    let mut out = Vec::with_capacity(next);
    for (position, (_, instruction)) in decoded.iter().enumerate() {
        let end = decoded.get(position + 1).map_or(code.len(), |(pc, _)| *pc);
        let target = |forward: bool, distance: u16| {
            let target_pc = if forward {
                end + usize::from(distance)
            } else {
                end.saturating_sub(usize::from(distance))
            };
            index_of_pc
                .get(&target_pc)
                .map_or_else(|| format!("pc{target_pc}"), |i| i.to_string())
        };
        match instruction {
            Instruction::PopStoreTemporary(n) if reclassified.contains(n) => {
                out.push(format!("{:?}", Instruction::PopBindTemporary(*n)));
            }
            Instruction::StoreTemporary(n) if reclassified.contains(n) => {
                out.push(format!("{:?}", Instruction::PopBindTemporary(*n)));
                out.push(format!("{:?}", Instruction::PushTemporary(*n)));
            }
            Instruction::Jump(d) => out.push(format!("Jump -> {}", target(true, *d))),
            Instruction::JumpIfTrue(d) => out.push(format!("JumpIfTrue -> {}", target(true, *d))),
            Instruction::JumpIfFalse(d) => out.push(format!("JumpIfFalse -> {}", target(true, *d))),
            Instruction::JumpBackward(d) => {
                out.push(format!("JumpBackward -> {}", target(false, *d)))
            }
            other => out.push(format!("{other:?}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_immutable(source: &str) -> String {
        convert_method_source(source, ConvertMode::ToImmutable { initialised: false })
            .unwrap()
            .0
    }

    fn folded(source: &str) -> String {
        convert_method_source(source, ConvertMode::ToImmutable { initialised: true })
            .unwrap()
            .0
    }

    fn to_classic(source: &str) -> String {
        convert_method_source(source, ConvertMode::ToClassic)
            .unwrap()
            .0
    }

    #[test]
    fn marks_var_where_the_rule_fails_and_nothing_else() {
        assert_eq!(
            to_immutable("foo | x | x := 3. ^ x"),
            "foo | x | x := 3. ^ x"
        );
        assert_eq!(
            to_immutable("foo | x y | x := 3. y := 0. y := y + x. ^ y"),
            "foo | x var y | x := 3. y := 0. y := y + x. ^ y"
        );
        assert_eq!(
            to_immutable("foo | a b c d e | a := 1. b := 2. [ c := 3 ] value. (d := 4) foo. ^ e"),
            "foo | a b var c var d var e | a := 1. b := 2. [ c := 3 ] value. (d := 4) foo. ^ e"
        );
        // Block temporaries and inlined-block temporaries are converted in their scope.
        assert_eq!(
            to_immutable("foo ^ [ :x | | s | s := 0. x do: [ :e | s := s + e ]. s ]"),
            "foo ^ [ :x | | var s | s := 0. x do: [ :e | s := s + e ]. s ]"
        );
        // Unused and never-assigned temporaries keep the classic nil cell.
        let (text, conversion) = convert_method_source(
            "foo | unused | ^ 1",
            ConvertMode::ToImmutable { initialised: false },
        )
        .unwrap();
        assert_eq!(text, "foo | var unused | ^ 1");
        assert_eq!(
            conversion.marked,
            [Marked {
                name: "unused".into(),
                declaration: Span::new(6, 12),
                reason: MarkReason::Rule(PolicyRule::UnassignedBinding),
                read: false,
            }]
        );
        assert_eq!(conversion.conforming, 0);
    }

    #[test]
    fn loop_shared_captures_keep_their_cell() {
        // Classic code shares `t` between iterations: each closure sees the last value.
        let source = "foo | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | | t | t := i. blocks add: [ t ] ]. ^ blocks";
        let (text, conversion) =
            convert_method_source(source, ConvertMode::ToImmutable { initialised: false }).unwrap();
        assert!(text.contains("| var t |"), "{text}");
        assert_eq!(conversion.marked[0].reason, MarkReason::LoopShared);
        // A loop body temporary no closure captures, or one captured outside a loop, stays.
        assert_eq!(
            to_immutable("foo 1 to: 3 do: [ :i | | t | t := i. self bar: t ]"),
            "foo 1 to: 3 do: [ :i | | t | t := i. self bar: t ]"
        );
        assert_eq!(
            to_immutable("foo ^ true ifTrue: [ | t | t := 1. [ t ] ]"),
            "foo ^ true ifTrue: [ | t | t := 1. [ t ] ]"
        );
        assert_eq!(
            to_immutable("foo [ x ] whileTrue: [ | t | t := 1. y add: [ t ] ]"),
            "foo [ x ] whileTrue: [ | var t | t := 1. y add: [ t ] ]"
        );
        // Inside a real block the activation is fresh: no sharing.
        assert_eq!(
            to_immutable("foo #(1 2) do: [ :e | | t | t := e. y add: [ t ] ]"),
            "foo #(1 2) do: [ :e | | t | t := e. y add: [ t ] ]"
        );
        // The block of a `to:by:do:` is a closure to the analysis, with one in it or without.
        for source in [
            "foo 3 to: 1 by: -1 do: [ :i | | t | t := i. y add: [ t ] ]",
            "foo 1 to: 5 by: 2 do: [ :i | | t | t := i. self bar: t ]",
        ] {
            assert_eq!(to_immutable(source), source);
        }
        assert_eq!(
            to_immutable(
                "foo 1 to: 3 do: [ :i | | t | t := i. 2 to: 1 by: -1 do: [ :j | self bar: t ] ]"
            ),
            "foo 1 to: 3 do: [ :i | | var t | t := i. 2 to: 1 by: -1 do: [ :j | self bar: t ] ]"
        );
        // As a binding, `t` would make the inner loop a send to the analysis. Its block would capture
        // `i`, the outer loop would be a send as well, and `u` would be shared no more.
        assert_eq!(
            to_immutable(
                "foo 1 to: 3 do: [ :i | | u | u := i. 1 to: 1 do: [ :k | | t | t := i. 2 to: 1 by: -1 do: [ :j | t even ] ]. y add: [ u ] ]"
            ),
            "foo 1 to: 3 do: [ :i | | var u | u := i. 1 to: 1 do: [ :k | | var t | t := i. 2 to: 1 by: -1 do: [ :j | t even ] ]. y add: [ u ] ]"
        );
    }

    #[test]
    fn conversion_is_idempotent_and_round_trips() {
        for source in [
            "foo | x y | x := 3. y := 0. y := y + x. ^ y",
            "foo\n\t| a b |\n\ta := 1.\n\tb := 2.\n\tb := b + a.\n\t^ [ :e | | t | t := e. a + t ]",
            "foo | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | | t | t := i. blocks add: [ t ] ]. ^ blocks",
            "foo | unused | ^ 1",
        ] {
            let converted = to_immutable(source);
            assert_eq!(to_immutable(&converted), converted, "idempotent: {source}");
            assert_eq!(to_classic(&converted), source, "round trip: {source}");
        }
    }

    #[test]
    fn folds_first_statements_into_initialised_declarations() {
        assert_eq!(
            folded("foo\n\t| x |\n\tx := self bar.\n\t^ x"),
            "foo\n\t| x := (self bar) |\n\t^ x"
        );
        assert_eq!(folded("foo | x | x := 3. ^ x"), "foo | x := 3 | ^ x");
        assert_eq!(
            folded("foo | x | x := (3 + 4). ^ x"),
            "foo | x := (3 + 4) | ^ x"
        );
        assert_eq!(
            folded("foo ^ [ :e | | t | t := e + 1. t * 2 ]"),
            "foo ^ [ :e | | t := (e + 1) | t * 2 ]"
        );
        // Only a conforming temporary's first statement; `var` ones stay statements.
        assert_eq!(
            folded("foo | x | x := 1. x := 2. ^ x"),
            "foo | var x | x := 1. x := 2. ^ x"
        );
        assert_eq!(
            folded("foo | x | self bar. x := 1. ^ x"),
            "foo | x | self bar. x := 1. ^ x"
        );
        // A value that reads a temporary of the same bar stays a statement.
        assert_eq!(
            folded("foo | var y x | x := y. y := 2. ^ x"),
            "foo | var y x | x := y. y := 2. ^ x"
        );
        // A value that moves takes along what is folded within it, however deep; what comes after the
        // statement is folded in its place, and converting again changes nothing.
        for (source, expected) in [
            (
                "foo | a | a := [ | b | b := 1. b ] value. ^ a",
                "foo | a := ([ | b := 1 | b ] value) | ^ a",
            ),
            (
                "foo | a | a := [ | b | b := [ | c | c := 1 + 2. c ]. b value ]. ^ [ | d | d := a. d value ]",
                "foo | a := [ | b := [ | c := (1 + 2) | c ] | b value ] | ^ [ | d := a | d value ]",
            ),
        ] {
            assert_eq!(folded(source), expected);
            assert_eq!(folded(expected), expected);
            assert_eq!(to_classic(expected), source);
        }
        // The round trip through the classic form is exact for one statement per line.
        for source in [
            "foo\n\t| x |\n\tx := self bar.\n\t^ x",
            "foo\n\t| x y |\n\tx := 3 + 4.\n\ty := x.\n\t^ y",
        ] {
            let converted = folded(source);
            assert_eq!(to_classic(&converted), source, "{converted}");
        }
    }

    #[test]
    fn to_classic_drops_markers_and_expands_initialisers() {
        assert_eq!(
            to_classic("foo | count := 0  var total  item | ^ item"),
            "foo | count  total  item | count := 0. ^ item"
        );
        assert_eq!(to_classic("foo | x := 3 |"), "foo | x | x := 3.");
        assert_eq!(
            to_classic("foo ^ [ | x := 3 | ]"),
            "foo ^ [ | x | x := 3. ]"
        );
        assert_eq!(
            to_classic("foo\n\t| a := 1 b := (a + 1) |\n\t^ b"),
            "foo\n\t| a b |\n\ta := 1.\n\tb := a + 1.\n\t^ b"
        );
        let (_, conversion) =
            convert_method_source("foo | var a b := 1 | ^ b", ConvertMode::ToClassic).unwrap();
        assert_eq!((conversion.unmarked, conversion.expanded), (1, 1));
        // Scopes nested in a moved initialiser are converted inside the moved text.
        let (text, conversion) = convert_method_source(
            "foo | f := [ :e | | var t u := 2 | t := e. t + u ] | ^ f",
            ConvertMode::ToClassic,
        )
        .unwrap();
        assert_eq!(
            text,
            "foo | f | f := [ :e | | t u | u := 2. t := e. t + u ]. ^ f"
        );
        assert_eq!((conversion.unmarked, conversion.expanded), (1, 2));
    }

    #[test]
    fn converted_code_equals_classic_code_modulo_bindings() {
        use crate::{ClassContext, CompileOptions, PermissiveGlobals, compile_method_source_with};
        let class = ClassContext::new("T", &["ivar"], &[], false);
        let classic_options = CompileOptions::with_temporaries(TemporariesPolicy::Classic);
        for source in [
            "foo | x y | x := 3. y := 0. y := y + x. ^ [ x + y ]",
            "foo ^ [ :e | | t | t := e. t ]",
            "foo: a ^ a ifTrue: [ | t | t := 1. [ t ] ] ifFalse: [ 2 ]",
            "foo | blocks | blocks := OrderedCollection new. 1 to: 3 do: [ :i | | t | t := i. blocks add: [ t ] ]. ^ blocks",
        ] {
            let classic =
                compile_method_source_with(source, &class, &PermissiveGlobals, classic_options)
                    .unwrap();
            let (converted, _) =
                convert_method_source(source, ConvertMode::ToImmutable { initialised: false })
                    .unwrap();
            let immutable = compile_method_source_with(
                &converted,
                &class,
                &PermissiveGlobals,
                CompileOptions::default(),
            )
            .unwrap();
            equivalent_modulo_bindings(&classic, &immutable)
                .unwrap_or_else(|difference| panic!("{source}: {difference}"));
        }
        // A real difference is reported.
        let a = compile_method_source_with("foo ^ 1", &class, &PermissiveGlobals, classic_options)
            .unwrap();
        let b = compile_method_source_with("foo ^ 2", &class, &PermissiveGlobals, classic_options)
            .unwrap();
        assert!(equivalent_modulo_bindings(&a, &b).is_err());
    }

    #[test]
    fn primaries_are_recognised_by_their_spans() {
        let node =
            mt_syntax::parse_method("foo ^ (a + b) foo: a + b bar: (a) baz: (a foo; bar)").unwrap();
        let Statement::Return { value, .. } = &node.statements[0] else {
            panic!()
        };
        let Expression::Send {
            receiver,
            arguments,
            ..
        } = value
        else {
            panic!()
        };
        assert!(is_primary(receiver));
        assert!(!is_primary(&arguments[0]));
        assert!(is_primary(&arguments[1]));
        assert!(is_primary(&arguments[2]));
        assert!(!is_primary(value));
    }
}
