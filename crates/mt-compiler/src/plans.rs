//! The capture-plan checks behind `manytalk lint` (ADR-012 §4, §7, amended by ADR-013): which
//! plan entries are redundant or unknown, and which sends still put a plan facet in the
//! selector.
//!
//! A capture plan names the mutable cells a boundary snapshots (§6.8.5, §6.8.6). Since ADR-013
//! an operation takes its plan as one `under:` argument (`[ … ] futureUnder: #(total)`,
//! `Task execute: b transferTo: r under: plan`, `asSafeCallableUnder:`, `Generator on:under:`;
//! from M4 `fork:under:` and the parallel collection operations); the argument is anything that
//! answers `asCapturePlan`, and a literal Symbol array is the snapshot shorthand that keeps the
//! compile-time resolution of ADR-004. Three checks run over every compiled method:
//!
//! - **`redundant-snapshot`**: a name of a literal plan — the `under:` argument `#(…)`, or
//!   `CapturePlan snapshotting: #(…)` as that argument — that resolves to an immutable binding
//!   of the block's manifest (an argument, a binding-block parameter, an assign-once or
//!   initialised temporary). The runtime accepts it (the copy it asks for is the import of the
//!   binding anyway, ADR-011 D.1), so a migration never breaks a build, but the entry is
//!   redundant. A literal plan that is empty (`futureUnder: #()`) is redundant as a whole: the
//!   operation's plain form does the same.
//! - **`unknown-snapshot`**: a name of a literal plan that the block's manifest does not have at
//!   all — a cell the block does not reference, `self`, a typo. The runtime rejects it with
//!   `InvalidCapture` (`UnknownName`, ADR-011 D.1); the lint reports it and leaves it alone.
//! - **`plan-selector`**: a send of a keyword-per-facet plan selector, the M2 façades and the
//!   specification's illustrative forms (ADR-013 §4, compatibility row 31): a selector with a
//!   `snapshotting:` keyword after an operation keyword (`execute:snapshotting:`,
//!   `fork:snapshotting:borrowing:allocating:`, `parallelCollect:snapshotting:`), whose
//!   `borrowing:` and `allocating:` parts are then facets too, or one of the merged first
//!   keywords `futureSnapshotting:`, `asSafeCallableSnapshotting:` and
//!   `privateSpawnSnapshotting:`. A selector whose first keyword is a facet keyword
//!   (`CapturePlan snapshotting:`) builds a plan; `borrowing:` or `allocating:` without a
//!   snapshot facet are ordinary keywords (`TreeBuilder build: plan allocating: growth`, §4.22);
//!   the M4 forms without one (`fork:borrowing:`, §4.15.3) and facet keywords M4 has still to
//!   define (`borrowingDisjoint:`, `allocatingFrom:`, §11) are left to M4's record.
//!
//! The names are decided by the compiled capture manifest of the block the plan applies to,
//! exactly as the runtime resolves the plan: the receiver when it is a block literal
//! (`[ … ] futureUnder:`), otherwise the first block-literal argument (`Task execute: [ … ]
//! under:`). A plan on a block held in a variable, a plan that is not a literal and a
//! free-standing `CapturePlan snapshotting: #(…)` are not checked; the selector rewrite applies
//! to every send of a keyword-per-facet selector.
//!
//! # The fix
//!
//! Every finding carries the edits of one combined fix, computed from the span-carrying AST
//! (never by pattern matching on the text): redundant names leave the literal array, a
//! keyword-per-facet selector becomes the `under:` form, and a plan left empty becomes the plain
//! message the `under:` form specialises (ADR-013 §1: every operation has a plain form and one
//! `under:` form):
//!
//! | Before | After |
//! |---|---|
//! | `b futureSnapshotting: n` | `b futureUnder: n` |
//! | `b futureSnapshotting: n transferTo: r` | `b futureTransferTo: r under: n` |
//! | `b asSafeCallableSnapshotting: n` | `b asSafeCallableUnder: n` |
//! | `Task execute: b snapshotting: n` | `Task execute: b under: n` |
//! | `Task execute: b snapshotting: n transferTo: r` | `Task execute: b transferTo: r under: n` |
//! | `Generator on: b snapshotting: n` | `Generator on: b under: n` |
//! | `Generator on: b snapshotting: n capacity: c` | `(Generator on: b under: n) capacity: c` |
//! | `scope fork: b snapshotting: n borrowing: q allocating: a` | `scope fork: b under: (CapturePlan snapshotting: n borrowing: q allocating: a)` |
//! | `b futureUnder: #()`, `Task execute: b under: #()`, … | `b future`, `Task execute: b`, … |
//!
//! The private façade `privateSpawnSnapshotting:transferTo:on:controlled:` becomes
//! `privateSpawnUnder:transferTo:on:controlled:` in place. The layout is kept: a moved keyword
//! part takes the line break and indentation of the position it moves to, comments travel with
//! their keyword part, and a `nil` or literal-empty facet counts as absent. No fix is offered —
//! the finding is reported for a rewrite by hand — when the rewrite would change the order in
//! which two arguments with possible effects are evaluated, when `capacity:` would have to be
//! taken out of a cascade or follows an argument with possible effects, or when the source
//! between the keyword parts is not plain trivia.

use std::collections::BTreeMap;

use mt_bytecode::{CaptureKind, CompiledBlock, CompiledMethod, Literal as CodeLiteral};
use mt_syntax::Span;
use mt_syntax::ast::{BlockNode, Expression, Literal, MethodNode, Statement};

use crate::convert::{TextEdit, skip_trivia};

/// One of the checks of `manytalk lint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlanCheck {
    /// A literal plan names immutable bindings, or is empty.
    RedundantSnapshot,
    /// A literal plan names bindings the block's manifest does not have.
    UnknownSnapshot,
    /// A keyword-per-facet plan selector.
    PlanSelector,
}

impl PlanCheck {
    /// The check's name in reports.
    pub fn name(self) -> &'static str {
        match self {
            PlanCheck::RedundantSnapshot => "redundant-snapshot",
            PlanCheck::UnknownSnapshot => "unknown-snapshot",
            PlanCheck::PlanSelector => "plan-selector",
        }
    }
}

/// One message carrying a capture plan, with what the checks found and the combined fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanFinding {
    /// The message's selector as written (`futureSnapshotting:transferTo:`, `futureUnder:`).
    pub selector: String,
    /// The literal plan array (`#(log)`), when the plan is one; where redundant and unknown
    /// names are reported.
    pub plan: Option<Span>,
    /// The first keyword part that carries the plan (`futureSnapshotting:`, `snapshotting:`,
    /// `under:`); where a keyword-per-facet selector is reported.
    pub keyword: Span,
    /// The selector puts a plan facet in the selector (check `plan-selector`).
    pub legacy: bool,
    /// The literal plan is empty as written (`futureUnder: #()`).
    pub empty: bool,
    /// Names of the literal plan that resolve to immutable bindings.
    pub redundant: Vec<String>,
    /// Names of the literal plan the block's manifest does not have.
    pub unknown: Vec<String>,
    /// The names the fix keeps (mutable cells and unknown names).
    pub remaining: Vec<String>,
    /// The edits of the combined fix, sorted and non-overlapping; empty when none is offered.
    pub fix: Vec<TextEdit>,
    /// The message after the fix (`futureTransferTo:under: #(y)`, `future`).
    pub replacement: String,
    /// Why no fix is offered although the message should change.
    pub unfixable: Option<&'static str>,
}

impl PlanFinding {
    /// The checks this message fails, in report order.
    pub fn checks(&self) -> Vec<PlanCheck> {
        let mut checks = Vec::new();
        if !self.redundant.is_empty() || self.empty {
            checks.push(PlanCheck::RedundantSnapshot);
        }
        if !self.unknown.is_empty() {
            checks.push(PlanCheck::UnknownSnapshot);
        }
        if self.legacy {
            checks.push(PlanCheck::PlanSelector);
        }
        checks
    }

    /// Whether the plan names immutable bindings or is empty (check `redundant-snapshot`).
    pub fn is_redundant(&self) -> bool {
        !self.redundant.is_empty() || self.empty
    }
}

/// Every message of `method` (compiled from `node`, whose source is `source`) that fails one
/// of the checks.
pub fn plan_findings(node: &MethodNode, source: &str, method: &CompiledMethod) -> Vec<PlanFinding> {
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

/// The findings of `method` whose literal plan names immutable bindings or is empty (check
/// `redundant-snapshot`, ADR-012 §4).
pub fn redundant_snapshots(
    node: &MethodNode,
    source: &str,
    method: &CompiledMethod,
) -> Vec<PlanFinding> {
    plan_findings(node, source, method)
        .into_iter()
        .filter(PlanFinding::is_redundant)
        .collect()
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

/// The plan facets of a keyword-per-facet selector.
const FACETS: [&str; 3] = ["snapshotting:", "borrowing:", "allocating:"];

/// The merged first keyword of the unary operations (`futureSnapshotting:`).
const MERGED_FACET: &str = "Snapshotting:";

/// The unary operations whose plan facet is merged into the first keyword: the M2 façades
/// and the specification's illustrative forms (§6.8.6, §6.9.1). Only these count, so that a
/// setter such as `setSnapshotting:` is no plan selector.
const MERGED: [&str; 3] = [
    "futureSnapshotting:",
    "asSafeCallableSnapshotting:",
    "privateSpawnSnapshotting:",
];

/// The private façade renamed in place (ADR-013, Consequences).
const PRIVATE_SPAWN: (&str, &str) = ("privateSpawnSnapshotting:", "privateSpawnUnder:");

/// A queue parameter taken out of the plan form: `(Generator on: b under: n) capacity: c`.
const CAPACITY: &str = "capacity:";

/// One keyword part of a message in the source.
#[derive(Clone, Copy, Debug)]
struct Part {
    /// From the end of the previous argument (or the keyword itself for the first part) to the
    /// keyword: whitespace and comments.
    lead: Span,
    /// The keyword token.
    keyword: Span,
    /// Between the keyword and its argument.
    gap: Span,
}

/// An argument of the rewritten message.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Arg {
    /// The original argument at this index, unchanged.
    Original(usize),
    /// New text (a shortened plan, or the merged facets) standing where the original argument
    /// at this index stood (its gap is kept).
    Text(usize, String),
}

/// The rewritten message: either a unary selector or keyword parts, optionally followed by a
/// kept `capacity:` part after a closing parenthesis.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    Unary(String),
    Keywords(Vec<(String, Arg)>),
}

/// What the literal plan of a message names.
struct Names {
    /// The literal Symbol array.
    span: Span,
    /// Whether it is the argument of `CapturePlan snapshotting:` rather than the plan itself.
    wrapped: bool,
    /// The names in order.
    names: Vec<String>,
}

struct Finder<'m, 's> {
    source: &'s str,
    blocks: BTreeMap<(usize, usize), &'m CompiledBlock>,
    findings: Vec<PlanFinding>,
}

/// A message as the checks see it: a send, or one message of a cascade.
struct Site<'e> {
    receiver: &'e Expression,
    selector: &'e str,
    arguments: &'e [Expression],
    /// The first keyword's start.
    start: usize,
    cascade: bool,
}

impl<'m> Finder<'m, '_> {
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
                let start = skip_trivia(self.source, receiver.span().end);
                self.site(&Site {
                    receiver,
                    selector,
                    arguments,
                    start,
                    cascade: false,
                });
                self.expression(receiver);
                arguments.iter().for_each(|a| self.expression(a));
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                self.expression(receiver);
                for message in messages {
                    self.site(&Site {
                        receiver,
                        selector: &message.selector,
                        arguments: &message.arguments,
                        start: message.span.start,
                        cascade: true,
                    });
                    message.arguments.iter().for_each(|a| self.expression(a));
                }
            }
            Expression::Block(block) => self.block(block),
            Expression::BraceArray { elements, .. } => self.statements(elements),
        }
    }

    /// Checks one message.
    fn site(&mut self, site: &Site<'_>) {
        let keywords: Vec<&str> = site.selector.split_inclusive(':').collect();
        if keywords.len() != site.arguments.len() || site.arguments.is_empty() {
            return;
        }
        if !site.selector.ends_with(':') {
            return;
        }
        let legacy = is_legacy(&keywords);
        let plan_index = if legacy { None } else { under_index(&keywords) };
        if !legacy && plan_index.is_none() {
            return;
        }
        let Some(parts) = self.parts(site, &keywords) else {
            return;
        };
        // The facet arguments of a keyword-per-facet selector, or the one `under:` argument.
        let facets: Vec<(usize, &str)> = if legacy {
            keywords
                .iter()
                .enumerate()
                .filter_map(|(i, k)| facet_of(i, k).map(|facet| (i, facet)))
                .collect()
        } else {
            vec![(plan_index.unwrap_or_default(), "snapshotting:")]
        };
        let snapshot_index = facets
            .iter()
            .find(|(_, facet)| *facet == "snapshotting:")
            .map(|(i, _)| *i);
        let block = self.block_of(site, &facets);
        // A literal plan of an `under:` form is checked only against a known block.
        if !legacy && block.is_none() {
            return;
        }
        // An absent facet of a keyword-per-facet selector: `nil` (which the M2 façades took as
        // no names) or an empty literal or brace array. An `under:` argument is a plan, so
        // only an empty literal plan is empty there (`nil asCapturePlan` fails).
        let absent = |i: usize| legacy && is_absent(&site.arguments[i]);
        let names = snapshot_index.and_then(|i| literal_names(&site.arguments[i], legacy));
        let (mut redundant, mut unknown, mut remaining) = (Vec::new(), Vec::new(), Vec::new());
        if let (Some(names), Some(block)) = (&names, block) {
            for name in &names.names {
                match block
                    .manifest
                    .entries
                    .iter()
                    .find(|entry| entry.name == *name)
                    .map(|entry| entry.kind)
                {
                    Some(CaptureKind::ImmutableBinding) => redundant.push(name.clone()),
                    Some(CaptureKind::MutableCell) => remaining.push(name.clone()),
                    Some(CaptureKind::SelfReference) | None => {
                        unknown.push(name.clone());
                        remaining.push(name.clone());
                    }
                }
            }
        } else if let Some(names) = &names {
            remaining = names.names.clone();
        }
        let empty_as_written = names.as_ref().is_some_and(|n| n.names.is_empty());
        let requests: Vec<usize> = facets
            .iter()
            .filter(|(i, facet)| *facet != "snapshotting:" && !absent(*i))
            .map(|(i, _)| *i)
            .collect();
        // The snapshot facet after the fix: absent, the original argument, or a shortened array.
        let snapshot = match (snapshot_index, &names) {
            (None, _) => None,
            (Some(i), _) if absent(i) => None,
            (Some(_), Some(names)) if names.names.is_empty() => None,
            (Some(_), Some(_)) if !redundant.is_empty() && remaining.is_empty() => None,
            (Some(i), Some(names)) if !redundant.is_empty() => Some(Arg::Text(
                i,
                self.shortened(&site.arguments[i], names, &remaining),
            )),
            (Some(i), _) => Some(Arg::Original(i)),
        };
        let empty = !legacy && empty_as_written;
        if !legacy && redundant.is_empty() && unknown.is_empty() && !empty {
            return;
        }
        // `Generator on: b snapshotting: n capacity: c`: the queue parameter leaves the plan
        // form and becomes a message to its result.
        let last = keywords.len() - 1;
        let capacity = legacy
            && last > 0
            && keywords[last] == CAPACITY
            && facets.iter().all(|(i, _)| *i > 0 && *i < last);
        // The arguments in their evaluation order after the fix: the operation's own, then the
        // facets in the order of the plan (snapshot, borrow, allocation requests).
        let mut order: Vec<usize> = (0..keywords.len())
            .filter(|i| !facets.iter().any(|(f, _)| f == i))
            .filter(|i| !(capacity && *i == last))
            .collect();
        for facet in FACETS {
            order.extend(
                facets
                    .iter()
                    .filter(|(i, f)| *f == facet && !absent(*i))
                    .map(|(i, _)| *i),
            );
        }
        if keywords[0] == PRIVATE_SPAWN.0 {
            order = (0..keywords.len()).collect();
        }
        let plan = plan_argument(snapshot, &requests, &facets, site, self.source);
        let shape = rewrite(&keywords, &facets, plan.clone(), capacity);
        let mut finding = PlanFinding {
            selector: site.selector.to_string(),
            plan: names.as_ref().map(|n| n.span),
            keyword: parts[facets[0].0].keyword,
            legacy,
            empty,
            redundant,
            unknown,
            remaining,
            fix: Vec::new(),
            replacement: String::new(),
            unfixable: None,
        };
        let Some(shape) = shape else {
            finding.unfixable = Some("no `under:` form for this selector");
            finding.replacement = site.selector.to_string();
            self.findings.push(finding);
            return;
        };
        if legacy
            && keywords
                .iter()
                .enumerate()
                .any(|(i, k)| unknown_facet(i, k))
        {
            finding.unfixable = Some("a facet keyword whose plan element arrives with M4");
            finding.replacement = site.selector.to_string();
            self.findings.push(finding);
            return;
        }
        finding.replacement = describe(&shape, capacity, self.source, site.arguments);
        let changes_message = legacy || plan.is_none() || matches!(plan, Some(Arg::Text(..)));
        if !changes_message {
            // Only unknown names: nothing to fix.
            self.findings.push(finding);
            return;
        }
        match self.edits(site, &keywords, &parts, &shape, &order, capacity) {
            Ok(edits) => finding.fix = edits,
            Err(reason) => finding.unfixable = Some(reason),
        }
        self.findings.push(finding);
    }

    /// The keyword parts of `site` in the source, or `None` when a keyword is not where the
    /// AST says or something other than trivia separates the parts.
    fn parts(&self, site: &Site<'_>, keywords: &[&str]) -> Option<Vec<Part>> {
        let mut parts = Vec::with_capacity(keywords.len());
        let mut previous_end = site.start;
        for (i, keyword) in keywords.iter().enumerate() {
            let start = if i == 0 {
                site.start
            } else {
                skip_trivia(self.source, previous_end)
            };
            let end = start + keyword.len();
            if self.source.get(start..end) != Some(*keyword) {
                return None;
            }
            let argument = site.arguments[i].span();
            if skip_trivia(self.source, end) != argument.start {
                return None;
            }
            parts.push(Part {
                lead: Span::new(if i == 0 { start } else { previous_end }, start),
                keyword: Span::new(start, end),
                gap: Span::new(end, argument.start),
            });
            previous_end = argument.end;
        }
        Some(parts)
    }

    /// The compiled block the plan applies to: the receiver when it is a block literal,
    /// otherwise the first block-literal argument that is not a facet.
    fn block_of(&self, site: &Site<'_>, facets: &[(usize, &str)]) -> Option<&'m CompiledBlock> {
        let literal = match site.receiver {
            Expression::Block(block) => Some(block),
            _ => site
                .arguments
                .iter()
                .enumerate()
                .filter(|(i, _)| !facets.iter().any(|(f, _)| f == i))
                .find_map(|(_, argument)| match argument {
                    Expression::Block(block) => Some(block),
                    _ => None,
                }),
        }?;
        self.blocks
            .get(&(literal.span.start, literal.span.end))
            .copied()
    }

    /// The text of the plan argument with the literal array shortened to `remaining`.
    fn shortened(&self, argument: &Expression, names: &Names, remaining: &[String]) -> String {
        let span = argument.span();
        let array = format!("#({})", remaining.join(" "));
        if !names.wrapped {
            return array;
        }
        format!(
            "{}{array}{}",
            &self.source[span.start..names.span.start],
            &self.source[names.span.end..span.end]
        )
    }

    /// The edits turning the message into `shape`; `order` lists the original arguments in
    /// their evaluation order after the rewrite.
    fn edits(
        &self,
        site: &Site<'_>,
        keywords: &[&str],
        parts: &[Part],
        shape: &Shape,
        order: &[usize],
        capacity: bool,
    ) -> Result<Vec<TextEdit>, &'static str> {
        let arguments = site.arguments;
        let last = arguments.len() - 1;
        // The original parts that the replaced range covers; with `capacity:` the last part
        // stays where it is, after the closing parenthesis.
        let covered = if capacity { last } else { last + 1 };
        if capacity {
            if site.cascade {
                return Err("`capacity:` cannot be taken out of a cascade");
            }
            if !is_variable(&arguments[last]) && !is_constant(&arguments[last]) {
                return Err("the `capacity:` argument would be evaluated after the generator");
            }
        }
        // Evaluation order: no two arguments with possible effects change places.
        for (a, &first) in order.iter().enumerate() {
            for &second in &order[a + 1..] {
                if second < first && !reorderable(&arguments[first], &arguments[second]) {
                    return Err(
                        "the rewrite would change the order in which two arguments are evaluated",
                    );
                }
            }
        }
        // The kept prefix: identical keyword parts with their original arguments.
        let kept = match shape {
            Shape::Unary(_) => 0,
            Shape::Keywords(targets) => targets
                .iter()
                .zip(keywords)
                .enumerate()
                .take_while(|(i, ((keyword, arg), original))| {
                    *i < covered && keyword == **original && *arg == Arg::Original(*i)
                })
                .count(),
        };
        let mut text = String::new();
        let start = match shape {
            Shape::Unary(selector) => {
                text.push_str(selector);
                parts[0].keyword.start
            }
            Shape::Keywords(targets) if targets.len() == kept => arguments[kept - 1].span().end,
            Shape::Keywords(targets) => {
                for (j, (keyword, arg)) in targets.iter().enumerate().skip(kept) {
                    if j > kept {
                        let lead = parts.get(j).filter(|_| j < covered).map(|p| p.lead);
                        text.push_str(lead.map_or(" ", |span| self.text(span)));
                    }
                    text.push_str(keyword);
                    match arg {
                        Arg::Original(i) => {
                            text.push_str(self.text(parts[*i].gap));
                            text.push_str(self.text(arguments[*i].span()));
                        }
                        Arg::Text(i, new) => {
                            text.push_str(self.text(parts[*i].gap));
                            text.push_str(new);
                        }
                    }
                }
                parts[kept].keyword.start
            }
        };
        if capacity {
            text.push(')');
        }
        let end = arguments[covered - 1].span().end;
        let mut edits = Vec::new();
        if capacity {
            edits.push(TextEdit {
                span: Span::new(site.receiver.span().start, site.receiver.span().start),
                text: "(".to_string(),
            });
        }
        // A plan shortened in place keeps everything around the literal array.
        if let (Shape::Keywords(targets), false) = (shape, capacity)
            && targets.len() == keywords.len()
            && kept + 1 == targets.len()
            && targets[kept].0 == keywords[kept]
            && let Arg::Text(i, new) = &targets[kept].1
        {
            let span = arguments[*i].span();
            edits.push(TextEdit {
                span,
                text: new.clone(),
            });
            return Ok(edits);
        }
        edits.push(TextEdit {
            span: Span::new(start, end),
            text,
        });
        Ok(edits)
    }

    fn text(&self, span: Span) -> &str {
        &self.source[span.start..span.end]
    }
}

/// Whether a selector puts a plan facet in the selector (ADR-013 §4): a merged first keyword
/// (`futureSnapshotting:`) or a `snapshotting:` part after an operation keyword. A selector
/// that starts with a facet keyword (`CapturePlan snapshotting:borrowing:allocating:`) builds
/// a plan; `borrowing:` or `allocating:` alone are ordinary keywords too
/// (`TreeBuilder build: plan allocating: growth`, §4.22).
fn is_legacy(keywords: &[&str]) -> bool {
    MERGED.contains(&keywords[0]) || keywords[1..].contains(&"snapshotting:")
}

/// The facet a keyword part of a keyword-per-facet selector carries.
fn facet_of(index: usize, keyword: &str) -> Option<&'static str> {
    if index == 0 && MERGED.contains(&keyword) {
        return Some("snapshotting:");
    }
    if index > 0 {
        return FACETS.iter().copied().find(|facet| *facet == keyword);
    }
    None
}

/// A keyword of a keyword-per-facet selector that looks like a facet the rewrite does not know
/// (`borrowingDisjoint:`, `allocatingFrom:`, §11): its plan element is M4's to define.
fn unknown_facet(index: usize, keyword: &str) -> bool {
    index > 0
        && facet_of(index, keyword).is_none()
        && ["snapshotting", "borrowing", "allocating"]
            .iter()
            .any(|prefix| keyword.starts_with(prefix))
}

/// The index of the plan argument of an `under:` form: the last keyword `under:`, or the one
/// keyword `<operation>Under:` (`futureUnder:`). Private selectors are not operations.
fn under_index(keywords: &[&str]) -> Option<usize> {
    if keywords[0].starts_with("private") {
        return None;
    }
    let last = keywords.len() - 1;
    if keywords[last] == "under:" && last > 0 {
        return Some(last);
    }
    (keywords.len() == 1 && keywords[0].len() > "Under:".len() && keywords[0].ends_with("Under:"))
        .then_some(0)
}

/// The names of a literal plan: a Symbol array, or `CapturePlan snapshotting:` with one (the
/// latter for `under:` forms; a keyword-per-facet selector takes the names themselves).
fn literal_names(argument: &Expression, legacy: bool) -> Option<Names> {
    let (array, wrapped) = match argument {
        Expression::Send {
            receiver,
            selector,
            arguments,
            ..
        } if !legacy
            && selector == "snapshotting:"
            && matches!(receiver.as_ref(), Expression::Variable(v) if v.name == "CapturePlan") =>
        {
            (&arguments[0], true)
        }
        other => (other, false),
    };
    let Expression::Literal {
        value: Literal::Array(items),
        span,
    } = array
    else {
        return None;
    };
    let names = items
        .iter()
        .map(|item| match item {
            Literal::Symbol(name) => Some(name.clone()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Names {
        span: *span,
        wrapped,
        names,
    })
}

/// Whether a facet argument is absent: `nil`, or a literal or brace array with no element.
fn is_absent(argument: &Expression) -> bool {
    match argument {
        Expression::Literal {
            value: Literal::Nil,
            ..
        } => true,
        Expression::Literal {
            value: Literal::Array(items),
            ..
        } => items.is_empty(),
        Expression::BraceArray { elements, .. } => elements.is_empty(),
        _ => false,
    }
}

/// The plan argument after the fix: `None` for an empty plan, the snapshot names alone, or
/// `CapturePlan snapshotting:borrowing:allocating:` over the facets.
fn plan_argument(
    snapshot: Option<Arg>,
    requests: &[usize],
    facets: &[(usize, &str)],
    site: &Site<'_>,
    source: &str,
) -> Option<Arg> {
    if requests.is_empty() {
        return snapshot;
    }
    let text_of = |facet: &str| -> String {
        if facet == "snapshotting:" {
            return match &snapshot {
                Some(Arg::Original(i)) => {
                    let span = site.arguments[*i].span();
                    source[span.start..span.end].to_string()
                }
                Some(Arg::Text(_, text)) => text.clone(),
                None => "#()".to_string(),
            };
        }
        facets
            .iter()
            .find(|(i, f)| *f == facet && requests.contains(i))
            .map_or_else(
                || "#()".to_string(),
                |(i, _)| {
                    let span = site.arguments[*i].span();
                    source[span.start..span.end].to_string()
                },
            )
    };
    let text = format!(
        "(CapturePlan snapshotting: {} borrowing: {} allocating: {})",
        text_of("snapshotting:"),
        text_of("borrowing:"),
        text_of("allocating:")
    );
    Some(Arg::Text(facets[0].0, text))
}

/// The rewritten message for a plan argument (`None`: the plain form), or `None` when the
/// selector has no `under:` form. With `capacity`, the last keyword part stays outside.
fn rewrite(
    keywords: &[&str],
    facets: &[(usize, &str)],
    plan: Option<Arg>,
    capacity: bool,
) -> Option<Shape> {
    let facet_indices: Vec<usize> = facets.iter().map(|(i, _)| *i).collect();
    if keywords[0] == PRIVATE_SPAWN.0 {
        // The façade is renamed in place; its plan stays the first argument.
        let mut targets: Vec<(String, Arg)> = keywords
            .iter()
            .enumerate()
            .map(|(i, k)| (k.to_string(), Arg::Original(i)))
            .collect();
        targets[0] = (
            PRIVATE_SPAWN.1.to_string(),
            plan.unwrap_or_else(|| Arg::Text(0, "#()".to_string())),
        );
        return Some(Shape::Keywords(targets));
    }
    // The operation's own keyword parts, in order (`capacity:` stays outside the plan form).
    let operation: Vec<(String, usize)> = keywords
        .iter()
        .enumerate()
        .filter(|(i, _)| !facet_indices.contains(i))
        .filter(|(i, _)| !(capacity && *i == keywords.len() - 1))
        .map(|(i, k)| (k.to_string(), i))
        .collect();
    let merged = keywords[0].len() > MERGED_FACET.len()
        && keywords[0].ends_with(MERGED_FACET)
        && facet_indices.contains(&0);
    let under_keyword = keywords[keywords.len() - 1] == "under:" || keywords[0].ends_with("Under:");
    let mut targets: Vec<(String, Arg)> = Vec::new();
    if merged {
        // `futureSnapshotting: n transferTo: r` → `futureTransferTo: r under: n`.
        let unary = &keywords[0][..keywords[0].len() - MERGED_FACET.len()];
        match (operation.first(), &plan) {
            (None, None) => return Some(Shape::Unary(unary.to_string())),
            (None, Some(plan)) => {
                targets.push((format!("{unary}Under:"), plan.clone()));
                return Some(Shape::Keywords(targets));
            }
            (Some((first, index)), _) => {
                let mut capitalised = first.clone();
                if let Some(c) = capitalised.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                targets.push((format!("{unary}{capitalised}"), Arg::Original(*index)));
                targets.extend(
                    operation[1..]
                        .iter()
                        .map(|(k, i)| (k.clone(), Arg::Original(*i))),
                );
            }
        }
    } else if under_keyword && facets.len() == 1 && facets[0].0 == 0 {
        // `futureUnder: plan` with an empty plan → `future`.
        let unary = &keywords[0][..keywords[0].len() - "Under:".len()];
        return Some(match plan {
            None => Shape::Unary(unary.to_string()),
            Some(plan) => Shape::Keywords(vec![(keywords[0].to_string(), plan)]),
        });
    } else {
        if operation.is_empty() {
            return None;
        }
        targets.extend(
            operation
                .iter()
                .map(|(k, i)| (k.clone(), Arg::Original(*i))),
        );
    }
    if let Some(plan) = plan {
        targets.push(("under:".to_string(), plan));
    }
    Some(Shape::Keywords(targets))
}

/// A short description of the rewritten message for the report.
fn describe(shape: &Shape, capacity: bool, source: &str, arguments: &[Expression]) -> String {
    let message = match shape {
        Shape::Unary(selector) => selector.clone(),
        Shape::Keywords(targets) => {
            let selector: String = targets.iter().map(|(k, _)| k.as_str()).collect();
            match targets.iter().find(|(k, _)| k.ends_with("nder:")) {
                Some((_, Arg::Text(_, text))) => format!("{selector} {text}"),
                Some((_, Arg::Original(i))) => {
                    let span = arguments[*i].span();
                    format!("{selector} {}", &source[span.start..span.end])
                }
                None => selector,
            }
        }
    };
    if capacity {
        format!("({message}) capacity:")
    } else {
        message
    }
}

/// Whether evaluating `a` before `b` and `b` before `a` cannot be told apart: one of them is
/// a constant, or both only read variables.
fn reorderable(a: &Expression, b: &Expression) -> bool {
    is_constant(a) || is_constant(b) || (is_variable(a) && is_variable(b))
}

/// A literal or a block literal: evaluating it reads and changes nothing.
fn is_constant(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Literal { .. } | Expression::Block(_)
    )
}

/// A variable read: it changes nothing.
fn is_variable(expression: &Expression) -> bool {
    matches!(expression, Expression::Variable(v) if v.name != "thisContext")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::apply_edits;
    use crate::{ClassContext, PermissiveGlobals, compile_method};

    fn check(source: &str) -> (Vec<PlanFinding>, String) {
        let node = mt_syntax::parse_method(source).unwrap();
        let class = ClassContext::new("T", &["ivar"], &[], false);
        let method = compile_method(&node, &class, &PermissiveGlobals)
            .unwrap_or_else(|e| panic!("{source}: {}", e.describe(source)));
        let findings = plan_findings(&node, source, &method);
        let mut edits: Vec<TextEdit> = findings.iter().flat_map(|f| f.fix.clone()).collect();
        edits.sort_by_key(|e| (e.span.start, e.span.end));
        let fixed = apply_edits(source, &edits);
        if fixed != source {
            // The fixed source parses and compiles.
            let node = mt_syntax::parse_method(&fixed)
                .unwrap_or_else(|e| panic!("{fixed}: {}", e.describe(&fixed)));
            compile_method(&node, &class, &PermissiveGlobals)
                .unwrap_or_else(|e| panic!("{fixed}: {}", e.describe(&fixed)));
        }
        (findings, fixed)
    }

    fn rewritten(source: &str) -> String {
        check(source).1
    }

    #[test]
    fn under_plans_naming_bindings_are_redundant() {
        let (findings, fixed) = check("foo | x | x := 3. ^ [ x + 1 ] futureUnder: #(x)");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].redundant, ["x"]);
        assert!(findings[0].remaining.is_empty());
        assert_eq!(findings[0].checks(), [PlanCheck::RedundantSnapshot]);
        assert_eq!(findings[0].replacement, "future");
        assert_eq!(fixed, "foo | x | x := 3. ^ [ x + 1 ] future");
        // A cell stays in the plan; the binding goes.
        let (findings, fixed) =
            check("foo | x var y | x := 3. y := 4. ^ [ x + y ] asSafeCallableUnder: #(x y)");
        assert_eq!(findings[0].remaining, ["y"]);
        assert_eq!(findings[0].replacement, "asSafeCallableUnder: #(y)");
        assert_eq!(
            fixed,
            "foo | x var y | x := 3. y := 4. ^ [ x + y ] asSafeCallableUnder: #(y)"
        );
        // Arguments and binding-block parameters are bindings too.
        assert_eq!(
            rewritten("foo: a ^ [ a ] asSafeCallableUnder: #(a)"),
            "foo: a ^ [ a ] asSafeCallable"
        );
        // Inside CapturePlan snapshotting: as the plan.
        assert_eq!(
            rewritten(
                "foo | x var y | x := 3. y := 4. ^ [ x + y ] futureUnder: (CapturePlan snapshotting: #(x y))"
            ),
            "foo | x var y | x := 3. y := 4. ^ [ x + y ] futureUnder: (CapturePlan snapshotting: #(y))"
        );
        assert_eq!(
            rewritten("foo | x | x := 3. ^ [ x ] futureUnder: (CapturePlan snapshotting: #(x))"),
            "foo | x | x := 3. ^ [ x ] future"
        );
        // Nothing to report for cells, blocks in variables and free-standing plans.
        assert!(
            check("foo | var y | y := 4. ^ [ y ] futureUnder: #(y)")
                .0
                .is_empty()
        );
        assert!(check("foo: b ^ b futureUnder: #(b)").0.is_empty());
        assert!(check("foo: b ^ b futureUnder: #()").0.is_empty());
        assert!(check("foo ^ CapturePlan snapshotting: #(x)").0.is_empty());
        assert!(
            check("foo ^ self privateSafeCallableUnder: #()")
                .0
                .is_empty()
        );
    }

    #[test]
    fn unknown_names_are_reported_and_kept() {
        let (findings, fixed) = check("foo | var y | y := 4. ^ [ y ] futureUnder: #(y nope)");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].unknown, ["nope"]);
        assert_eq!(findings[0].checks(), [PlanCheck::UnknownSnapshot]);
        assert!(findings[0].fix.is_empty());
        assert_eq!(
            fixed,
            "foo | var y | y := 4. ^ [ y ] futureUnder: #(y nope)"
        );
        // `self` is no plan name; a cell the block does not use is unknown to its manifest.
        let (findings, _) = check("foo | var y | y := 4. ^ [ self ] futureUnder: #(self y)");
        assert_eq!(findings[0].unknown, ["self", "y"]);
        // Redundant and unknown together: the binding goes, the unknown name stays.
        let (findings, fixed) = check("foo | x | x := 4. ^ Task execute: [ x ] under: #(x nope)");
        assert_eq!(
            findings[0].checks(),
            [PlanCheck::RedundantSnapshot, PlanCheck::UnknownSnapshot]
        );
        assert_eq!(
            fixed,
            "foo | x | x := 4. ^ Task execute: [ x ] under: #(nope)"
        );
    }

    #[test]
    fn empty_plans_become_the_plain_message() {
        assert_eq!(
            rewritten("foo ^ [ 1 ] futureUnder: #()"),
            "foo ^ [ 1 ] future"
        );
        assert_eq!(
            rewritten("foo: r ^ [ 1 ] futureTransferTo: r under: #()"),
            "foo: r ^ [ 1 ] futureTransferTo: r"
        );
        assert_eq!(
            rewritten("foo ^ Task\n\t\texecute: [ 1 ]\n\t\tunder: #()"),
            "foo ^ Task\n\t\texecute: [ 1 ]"
        );
        assert_eq!(
            rewritten(
                "foo: r | log | log := 1. ^ Task execute: [ log ] transferTo: r under: #(log)"
            ),
            "foo: r | log | log := 1. ^ Task execute: [ log ] transferTo: r"
        );
        assert_eq!(
            rewritten(
                "foo | n | n := 1. ^ (Generator on: [ :y | y yield: n ] under: #(n)) capacity: 2"
            ),
            "foo | n | n := 1. ^ (Generator on: [ :y | y yield: n ]) capacity: 2"
        );
        let (findings, _) = check("foo ^ [ 1 ] asSafeCallableUnder: #()");
        assert!(findings[0].empty);
        assert_eq!(findings[0].checks(), [PlanCheck::RedundantSnapshot]);
    }

    #[test]
    fn keyword_per_facet_selectors_become_under_forms() {
        let (findings, fixed) = check("foo | var x | x := 1. ^ [ x ] futureSnapshotting: #(x)");
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert_eq!(findings[0].replacement, "futureUnder: #(x)");
        assert_eq!(fixed, "foo | var x | x := 1. ^ [ x ] futureUnder: #(x)");
        assert_eq!(
            rewritten("foo: r | var x | x := 1. ^ [ x ] futureSnapshotting: #(x) transferTo: r"),
            "foo: r | var x | x := 1. ^ [ x ] futureTransferTo: r under: #(x)"
        );
        assert_eq!(
            rewritten("foo | var x | x := 1. ^ [ x ] asSafeCallableSnapshotting: #(x)"),
            "foo | var x | x := 1. ^ [ x ] asSafeCallableUnder: #(x)"
        );
        assert_eq!(
            rewritten("foo | var x | x := 1. ^ Task execute: [ x ] snapshotting: #(x)"),
            "foo | var x | x := 1. ^ Task execute: [ x ] under: #(x)"
        );
        // The layout of a multi-line message is kept; the parts move.
        assert_eq!(
            rewritten(
                "foo: r | var x | x := 1. ^ Task\n\t\texecute: [ x ]\n\t\tsnapshotting: #(x)\n\t\ttransferTo: r"
            ),
            "foo: r | var x | x := 1. ^ Task\n\t\texecute: [ x ]\n\t\ttransferTo: r\n\t\tunder: #(x)"
        );
        assert_eq!(
            rewritten(
                "foo | var n | n := 1. ^ Generator on: [ :y | y yield: n ] snapshotting: #(n)"
            ),
            "foo | var n | n := 1. ^ Generator on: [ :y | y yield: n ] under: #(n)"
        );
        assert_eq!(
            rewritten(
                "foo | var n | n := 1. ^ Generator on: [ :y | y yield: n ] snapshotting: #(n) capacity: 2"
            ),
            "foo | var n | n := 1. ^ (Generator on: [ :y | y yield: n ] under: #(n)) capacity: 2"
        );
        // Blocks in variables and names that are not literal are rewritten too.
        assert_eq!(
            rewritten("foo: b with: names ^ b futureSnapshotting: names"),
            "foo: b with: names ^ b futureUnder: names"
        );
        // The private façade keeps its argument order.
        assert_eq!(
            rewritten(
                "foo: n ^ self privateSpawnSnapshotting: n transferTo: nil on: nil controlled: false"
            ),
            "foo: n ^ self privateSpawnUnder: n transferTo: nil on: nil controlled: false"
        );
        // Plan constructors, setters and keywords that only look like facets are not plan
        // selectors.
        assert!(
            check("foo ^ CapturePlan snapshotting: #(x) borrowing: #() allocating: nil")
                .0
                .is_empty()
        );
        assert!(
            check("foo: n ^ self setSnapshotting: n key: 3")
                .0
                .is_empty()
        );
        assert!(check("foo: p ^ self build: p allocating: 3").0.is_empty());
        assert!(check("foo: s ^ s fork: [ 1 ] borrowing: #()").0.is_empty());
    }

    #[test]
    fn redundant_names_and_selectors_are_fixed_together() {
        let (findings, fixed) =
            check("foo: r | log | log := 1. ^ [ log ] futureSnapshotting: #(log) transferTo: r");
        assert_eq!(
            findings[0].checks(),
            [PlanCheck::RedundantSnapshot, PlanCheck::PlanSelector]
        );
        assert_eq!(findings[0].replacement, "futureTransferTo:");
        assert_eq!(
            fixed,
            "foo: r | log | log := 1. ^ [ log ] futureTransferTo: r"
        );
        assert_eq!(
            rewritten("foo | x | x := 3. ^ [ x + 1 ] futureSnapshotting: #(x)"),
            "foo | x | x := 3. ^ [ x + 1 ] future"
        );
        assert_eq!(
            rewritten(
                "foo | x var y | x := 1. y := 2. ^ Task execute: [ x + y ] snapshotting: #(x y)"
            ),
            "foo | x var y | x := 1. y := 2. ^ Task execute: [ x + y ] under: #(y)"
        );
        assert_eq!(
            rewritten(
                "foo | log | log := Array new: 2. ^ Task\n\t\texecute: [ log at: 1 put: 2 ]\n\t\tsnapshotting: #(log)"
            ),
            "foo | log | log := Array new: 2. ^ Task\n\t\texecute: [ log at: 1 put: 2 ]"
        );
        assert_eq!(
            rewritten(
                "foo: r | log | log := 1. ^ Task execute: [ log ] snapshotting: #(log) transferTo: r"
            ),
            "foo: r | log | log := 1. ^ Task execute: [ log ] transferTo: r"
        );
        // An empty plan as written.
        assert_eq!(
            rewritten("foo ^ [ 1 ] asSafeCallableSnapshotting: #()"),
            "foo ^ [ 1 ] asSafeCallable"
        );
        assert_eq!(
            rewritten(
                "foo ^ (Generator on: [ :y | y yield: 1 ] snapshotting: #() capacity: 4) next"
            ),
            "foo ^ ((Generator on: [ :y | y yield: 1 ]) capacity: 4) next"
        );
        // Line breaks before the keyword are kept.
        assert_eq!(
            rewritten("foo | x | x := 1. ^ [ x ]\n\t\tfutureSnapshotting: #(x)"),
            "foo | x | x := 1. ^ [ x ]\n\t\tfuture"
        );
    }

    #[test]
    fn illustrative_forms_build_the_plan() {
        assert_eq!(
            rewritten(
                "foo: s | var n | n := 1. ^ s fork: [ n ] snapshotting: #(n) borrowing: { 1 } allocating: { 2 }"
            ),
            "foo: s | var n | n := 1. ^ s fork: [ n ] under: (CapturePlan snapshotting: #(n) borrowing: { 1 } allocating: { 2 })"
        );
        assert_eq!(
            rewritten("foo: s ^ s fork: [ 1 ] snapshotting: #() borrowing: { 1 }"),
            "foo: s ^ s fork: [ 1 ] under: (CapturePlan snapshotting: #() borrowing: { 1 } allocating: #())"
        );
        // A facet M4 has still to define is reported without a fix.
        let (findings, _) = check(
            "foo: items | var n | n := 1. ^ items parallelDo: [ :i | n ] snapshotting: #(n) borrowingDisjoint: #()",
        );
        assert!(findings[0].fix.is_empty());
        assert!(findings[0].unfixable.is_some());
        assert_eq!(
            rewritten("foo: s ^ s fork: [ 1 ] snapshotting: #() borrowing: {} allocating: nil"),
            "foo: s ^ s fork: [ 1 ]"
        );
        assert_eq!(
            rewritten(
                "foo: items | var n | n := 1. ^ items parallelCollect: [ :i | i + n ] snapshotting: #(n)"
            ),
            "foo: items | var n | n := 1. ^ items parallelCollect: [ :i | i + n ] under: #(n)"
        );
    }

    #[test]
    fn unsafe_rewrites_are_reported_without_a_fix() {
        // Both arguments may have effects: their order would change.
        let (findings, fixed) = check(
            "foo | var x | x := 1. ^ [ x ] futureSnapshotting: self names transferTo: self receiver",
        );
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert!(findings[0].fix.is_empty());
        assert!(findings[0].unfixable.is_some());
        assert!(fixed.contains("futureSnapshotting:"));
        // A literal on either side keeps the order unobservable.
        assert_eq!(
            rewritten(
                "foo | var x | x := 1. ^ [ x ] futureSnapshotting: #(x) transferTo: self receiver"
            ),
            "foo | var x | x := 1. ^ [ x ] futureTransferTo: self receiver under: #(x)"
        );
        // capacity: in a cascade, or after a send.
        let (findings, _) =
            check("foo ^ Generator new; on: [ :y | y yield: 1 ] snapshotting: #() capacity: 4");
        assert!(findings[0].fix.is_empty());
        let (findings, _) =
            check("foo ^ Generator on: [ :y | y yield: 1 ] snapshotting: #() capacity: self size");
        assert!(findings[0].fix.is_empty());
    }

    #[test]
    fn nested_blocks_and_cascades_are_checked() {
        let (findings, _) =
            check("foo | x | x := 1. ^ #(1) collect: [ :e | [ e + x ] futureUnder: #(e x) ]");
        assert_eq!(findings[0].redundant, ["e", "x"]);
        let (findings, fixed) = check("foo | x | x := 1. [ x ] future; futureSnapshotting: #(x)");
        assert_eq!(findings.len(), 1);
        assert_eq!(fixed, "foo | x | x := 1. [ x ] future; future");
        let (_, fixed) = check(
            "foo | var x | x := 1. [ x ] future; futureUnder: #(x); futureSnapshotting: #(x)",
        );
        assert_eq!(
            fixed,
            "foo | var x | x := 1. [ x ] future; futureUnder: #(x); futureUnder: #(x)"
        );
    }
}
