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
//!   `fork:snapshotting:borrowing:allocating:`, `parallelCollect:snapshotting:`), whose other
//!   facet keywords are then facets too, or one of the merged first keywords
//!   `futureSnapshotting:`, `asSafeCallableSnapshotting:` and `privateSpawnSnapshotting:`; and,
//!   for the structured operations of M4 (`fork:`, `forkAll:`, `parallelCollect:`,
//!   `parallelDo:`, `parallelCollectTransfer:`, `parallelReduceFixed:initial:`,
//!   `parallelReduce:initial:`; ADR-018 E.1, F.1), any facet
//!   keyword even without a snapshot facet: `fork:borrowing:` (§4.15.3),
//!   `parallelCollect:allocatingFrom:named:` (the specification's §4.22.11 before its revision of
//!   2026-10-19),
//!   `parallelDo:snapshotting:borrowingDisjoint:` (§4.23.9) and their kin. The facets are
//!   `snapshotting:` (names), `borrowing:` and `allocating:` (Arrays of requests),
//!   `borrowingDisjoint:` (a disjoint plan, `BorrowRequest exclusiveEach:`) and `allocatingFrom:
//!   lease named: name` (a descendant lease, `AllocationRequest fromLease:named:`). A selector
//!   whose first keyword is a facet keyword (`CapturePlan snapshotting:`) builds a plan, and on
//!   any other operation `borrowing:` or `allocating:` without a snapshot facet are ordinary
//!   keywords (`TreeBuilder build: plan allocating: growth`, §4.22.11).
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
//! | `scope fork: b borrowing: { BorrowRequest exclusive: f }` | `scope fork: b under: (BorrowRequest exclusive: f)` |
//! | `scope fork: b borrowing: { q } allocating: { a }` | `scope fork: b under: q , a` (a keyword-message element parenthesised) |
//! | `scope fork: b snapshotting: #(n) borrowing: { q } allocating: { a }` | `scope fork: b under: #(n) asCapturePlan , q , a` (`under: q , a` once `n` is an immutable binding: ADR-013 §2's form of §4.21.11) |
//! | `items parallelCollect: b allocatingFrom: g named: #growth` | `items parallelCollect: b under: (AllocationRequest fromLease: g named: #growth)` |
//! | `items parallelDo: b snapshotting: #(n) borrowingDisjoint: r` | `items parallelDo: b under: #(n) asCapturePlan , (BorrowRequest exclusiveEach: r)` |
//! | `scope fork: b snapshotting: n borrowing: q allocating: a`, `q` or `a` no brace array | `scope fork: b under: (CapturePlan snapshotting: n borrowing: q allocating: a)` (`#()` for an absent facet) |
//! | `b futureUnder: #()`, `Task execute: b under: #()`, `scope fork: b borrowing: #()`, … | `b future`, `Task execute: b`, `scope fork: b`, … |
//!
//! The plan lists its parts in plan order — the snapshot names left after the redundant ones
//! are removed, then the borrow requests, then the allocation requests (ADR-013 §2), each facet's
//! in the order the selector gives them: the elements of a `borrowing:` or `allocating:` brace
//! array, `BorrowRequest exclusiveEach:` for `borrowingDisjoint:`, `AllocationRequest
//! fromLease:named:` for `allocatingFrom:named:`. One part is the plan itself; several are
//! composed with `,` (a request answers `,` as a plan does), the names converted first
//! (`#(n) asCapturePlan`, since `Array >> ,` concatenates). A `borrowing:` or `allocating:`
//! argument that is not a brace array (`borrowing: requests`) is a collection whose elements the
//! source does not show, so such a plan keeps the general form `CapturePlan
//! snapshotting:borrowing:allocating:`, the alias of compatibility row 31.
//!
//! The private façade `privateSpawnSnapshotting:transferTo:on:controlled:` becomes
//! `privateSpawnUnder:transferTo:on:controlled:` in place. The layout is kept: a moved keyword
//! part takes the line break and indentation of the position it moves to, comments travel with
//! their keyword part, and a `nil` or literal-empty `snapshotting:`, `borrowing:` or
//! `allocating:` facet counts as absent. No fix is offered — the finding is reported for a
//! rewrite by hand — when the rewrite would change the order in which two arguments with possible
//! effects are evaluated, when `capacity:` would have to be taken out of a cascade or follows an
//! argument with possible effects, when the source between the keyword parts is not plain
//! trivia, for a facet keyword the rewrite does not know (`borrowingSequentially:`, an
//! `allocatingFrom:` without `named:`), for a `borrowing:` argument that is not a brace array
//! beside another borrow facet (or likewise for allocations), for a brace-array element that
//! returns, and for a message that already has an `under:` part.

use std::collections::BTreeMap;

use mt_bytecode::{CaptureKind, CompiledBlock, CompiledMethod, Literal as CodeLiteral};
use mt_syntax::Span;
use mt_syntax::ast::{BlockNode, Expression, Literal, MessageKind, MethodNode, Statement};
use mt_syntax::nesting::{NoStack, for_levels};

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
pub fn plan_findings(
    node: &MethodNode,
    source: &str,
    method: &CompiledMethod,
) -> Result<Vec<PlanFinding>, NoStack> {
    for_levels(node.levels, || findings(node, source, method))
}

fn findings(node: &MethodNode, source: &str, method: &CompiledMethod) -> Vec<PlanFinding> {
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
) -> Result<Vec<PlanFinding>, NoStack> {
    let mut findings = plan_findings(node, source, method)?;
    findings.retain(PlanFinding::is_redundant);
    Ok(findings)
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

/// One plan facet of a keyword-per-facet selector, and what the `under:` plan holds for it
/// (ADR-013 §2; ADR-018 B.1, C.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Facet {
    /// `snapshotting: names`, or a merged first keyword (`futureSnapshotting:`): the names.
    Snapshot,
    /// `borrowing: requests` (§4.15.3, §4.21.11): an Array of `BorrowRequest`s.
    Borrowing,
    /// `allocating: requests` (§4.21.11): an Array of `AllocationRequest`s.
    Allocating,
    /// `borrowingDisjoint: footprints` (§4.23.9): the disjoint plan `BorrowRequest
    /// exclusiveEach: footprints`.
    BorrowingDisjoint,
    /// `allocatingFrom: lease named: name` (§4.22.11 before 2026-10-19), two keyword parts: the
    /// descendant lease `AllocationRequest fromLease: lease named: name`.
    AllocatingFrom,
}

impl Facet {
    /// The facet a keyword-per-facet selector carries at keyword part `index`, if any.
    fn at(keywords: &[&str], index: usize) -> Option<Facet> {
        if index == 0 {
            return MERGED.contains(&keywords[0]).then_some(Facet::Snapshot);
        }
        match keywords[index] {
            "snapshotting:" => Some(Facet::Snapshot),
            "borrowing:" => Some(Facet::Borrowing),
            "allocating:" => Some(Facet::Allocating),
            "borrowingDisjoint:" => Some(Facet::BorrowingDisjoint),
            "allocatingFrom:" if keywords.get(index + 1) == Some(&"named:") => {
                Some(Facet::AllocatingFrom)
            }
            _ => None,
        }
    }

    /// The keyword parts the facet occupies.
    fn parts(self) -> usize {
        if self == Facet::AllocatingFrom { 2 } else { 1 }
    }

    /// Whether the facet's requests lend existing storage (they precede the allocation
    /// requests in the plan).
    fn borrows(self) -> bool {
        matches!(self, Facet::Borrowing | Facet::BorrowingDisjoint)
    }

    /// Whether the facet's requests are allocation leases.
    fn allocates(self) -> bool {
        matches!(self, Facet::Allocating | Facet::AllocatingFrom)
    }

    /// Whether a `nil` or empty argument leaves the facet out (the M2 façades took `nil` as no
    /// names; an empty Array of requests requests nothing). A disjoint plan or a descendant
    /// lease is never absent: `exclusiveEach: #()` still has to match the operation's size.
    fn may_be_absent(self) -> bool {
        matches!(self, Facet::Snapshot | Facet::Borrowing | Facet::Allocating)
    }
}

/// The structured operations of M4 (ADR-018 E.1, F.1): their illustrative forms put a borrow or
/// allocation facet in the selector even without a snapshot facet (`fork:borrowing:`, §4.15.3;
/// `parallelCollect:allocatingFrom:named:`, §4.22.11).
const STRUCTURED: [&str; 7] = [
    "fork:",
    "forkAll:",
    "parallelCollect:",
    "parallelDo:",
    "parallelCollectTransfer:",
    "parallelReduceFixed:",
    "parallelReduce:",
];

/// The prefixes of facet keywords: a keyword with one of them that is no facet the rewrite knows
/// (`borrowingSequentially:`, an `allocatingFrom:` without `named:`) is reported without a fix.
const FACET_PREFIXES: [&str; 3] = ["snapshotting", "borrowing", "allocating"];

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
pub(crate) struct Names {
    /// The literal Symbol array.
    pub(crate) span: Span,
    /// Whether it is the argument of `CapturePlan snapshotting:` rather than the plan itself.
    pub(crate) wrapped: bool,
    /// The names in order.
    pub(crate) names: Vec<String>,
}

/// One part of the plan a keyword-per-facet selector becomes, in plan order: the snapshot
/// names, then the borrow requests, then the allocation requests (ADR-013 §2).
#[derive(Clone, Debug)]
enum PlanPart {
    /// The snapshot facet after the fix: the original argument or the shortened names.
    Names(Arg),
    /// One request: an element of a `borrowing:` or `allocating:` brace array, or the request a
    /// `borrowingDisjoint:` or `allocatingFrom:named:` facet stands for.
    Element {
        /// The request's source text.
        text: String,
        /// Whether the text must be parenthesised as an operand of `,`.
        parens: bool,
        /// The facet it comes from.
        facet: Facet,
        /// The facet's argument index, and for a brace element its position there.
        origin: (usize, Option<usize>),
    },
    /// A `borrowing:` or `allocating:` argument that is not a brace array (`borrowing:
    /// requests`): a collection whose elements the source does not show.
    Opaque {
        /// The facet.
        facet: Facet,
        /// Its argument index.
        index: usize,
    },
}

impl PlanPart {
    /// The facet of a request part; `None` for the names.
    fn facet(&self) -> Option<Facet> {
        match self {
            PlanPart::Names(_) => None,
            PlanPart::Element { facet, .. } | PlanPart::Opaque { facet, .. } => Some(*facet),
        }
    }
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
        // The facets of a keyword-per-facet selector, or the one `under:` argument.
        let facets: Vec<(usize, Facet)> = if legacy {
            facets_of(&keywords)
        } else {
            vec![(plan_index.unwrap_or_default(), Facet::Snapshot)]
        };
        // The keyword parts the facets occupy (`allocatingFrom:named:` takes two).
        let facet_parts: Vec<usize> = facets
            .iter()
            .flat_map(|&(i, facet)| i..i + facet.parts())
            .collect();
        let snapshot_index = facets
            .iter()
            .find(|(_, facet)| *facet == Facet::Snapshot)
            .map(|(i, _)| *i);
        let block = self.block_of(site, &facet_parts);
        // A literal plan of an `under:` form is checked only against a known block.
        if !legacy && block.is_none() {
            return;
        }
        // An absent facet of a keyword-per-facet selector: `nil` (which the M2 façades took as
        // no names) or an empty literal or brace array, for the facets that may be absent. An
        // `under:` argument is a plan, so only an empty literal plan is empty there (`nil
        // asCapturePlan` fails).
        let absent = |i: usize, facet: Facet| {
            legacy && facet.may_be_absent() && is_absent(&site.arguments[i])
        };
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
        // The snapshot facet after the fix: absent, the original argument, or a shortened array.
        let snapshot = match (snapshot_index, &names) {
            (None, _) => None,
            (Some(i), _) if absent(i, Facet::Snapshot) => None,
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
            && facet_parts.iter().all(|i| *i > 0 && *i < last);
        // The arguments in their evaluation order after the fix: the operation's own, then the
        // facets in the order of the plan (snapshot, borrow, allocation requests).
        let mut order: Vec<usize> = (0..keywords.len())
            .filter(|i| !facet_parts.contains(i))
            .filter(|i| !(capacity && *i == last))
            .collect();
        let groups: [fn(Facet) -> bool; 3] =
            [|f| f == Facet::Snapshot, Facet::borrows, Facet::allocates];
        for group in groups {
            order.extend(
                facets
                    .iter()
                    .filter(|&&(i, f)| group(f) && !absent(i, f))
                    .flat_map(|&(i, f)| i..i + f.parts()),
            );
        }
        if keywords[0] == PRIVATE_SPAWN.0 {
            order = (0..keywords.len()).collect();
        }
        // Where the report points: the first facet, or the first keyword that looks like one
        // when the rewrite knows none of them (`parallelDo:borrowingSequentially:`).
        let reported = facets.first().map(|(i, _)| *i).unwrap_or_else(|| {
            (1..keywords.len())
                .find(|&i| unknown_facet(i, keywords[i]))
                .unwrap_or_default()
        });
        let mut finding = PlanFinding {
            selector: site.selector.to_string(),
            plan: names.as_ref().map(|n| n.span),
            keyword: parts[reported].keyword,
            legacy,
            empty,
            redundant,
            unknown,
            remaining,
            fix: Vec::new(),
            replacement: String::new(),
            unfixable: None,
        };
        let unfixable = |mut finding: PlanFinding, reason: &'static str| {
            finding.unfixable = Some(reason);
            finding.replacement = site.selector.to_string();
            finding
        };
        if legacy
            && keywords
                .iter()
                .enumerate()
                .any(|(i, k)| !facet_parts.contains(&i) && unknown_facet(i, k))
        {
            self.findings.push(unfixable(
                finding,
                "a facet keyword the rewrite does not know",
            ));
            return;
        }
        if legacy && keywords.contains(&"under:") {
            self.findings.push(unfixable(
                finding,
                "the message already has an `under:` part",
            ));
            return;
        }
        let plan = match self.plan_argument(snapshot, &facets, site, &absent) {
            Ok(plan) => plan,
            Err(reason) => {
                self.findings.push(unfixable(finding, reason));
                return;
            }
        };
        let Some(shape) = rewrite(&keywords, &facet_parts, plan.clone(), capacity) else {
            self.findings
                .push(unfixable(finding, "no `under:` form for this selector"));
            return;
        };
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
    /// otherwise the first block-literal argument that is not part of a facet (`facet_parts`).
    fn block_of(&self, site: &Site<'_>, facet_parts: &[usize]) -> Option<&'m CompiledBlock> {
        let literal = match site.receiver {
            Expression::Block(block) => Some(block),
            _ => site
                .arguments
                .iter()
                .enumerate()
                .filter(|(i, _)| !facet_parts.contains(i))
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

    /// The plan argument after the fix (ADR-013 §2): `None` for an empty plan, the snapshot names
    /// alone, one request, the parts composed with `,` (names first, converted with
    /// `asCapturePlan`), or — when a `borrowing:` or `allocating:` argument is no brace array —
    /// `CapturePlan snapshotting:borrowing:allocating:` over the facets. `Err` names why no fix
    /// is offered.
    fn plan_argument(
        &self,
        snapshot: Option<Arg>,
        facets: &[(usize, Facet)],
        site: &Site<'_>,
        absent: &dyn Fn(usize, Facet) -> bool,
    ) -> Result<Option<Arg>, &'static str> {
        let arguments = site.arguments;
        let text = |i: usize| self.text(arguments[i].span()).to_string();
        let mut plan: Vec<PlanPart> = snapshot.into_iter().map(PlanPart::Names).collect();
        let groups: [fn(Facet) -> bool; 2] = [Facet::borrows, Facet::allocates];
        for group in groups {
            for &(i, facet) in facets.iter().filter(|&&(i, f)| group(f) && !absent(i, f)) {
                match facet {
                    Facet::Borrowing | Facet::Allocating => match &arguments[i] {
                        Expression::BraceArray { elements, .. } => {
                            for (position, element) in elements.iter().enumerate() {
                                let Statement::Expression(element) = element else {
                                    return Err("a brace-array element returns");
                                };
                                plan.push(PlanPart::Element {
                                    text: self.text(element.span()).to_string(),
                                    parens: needs_parens(element),
                                    facet,
                                    origin: (i, Some(position)),
                                });
                            }
                        }
                        _ => plan.push(PlanPart::Opaque { facet, index: i }),
                    },
                    Facet::BorrowingDisjoint => plan.push(PlanPart::Element {
                        text: format!("BorrowRequest exclusiveEach: {}", text(i)),
                        parens: true,
                        facet,
                        origin: (i, None),
                    }),
                    Facet::AllocatingFrom => plan.push(PlanPart::Element {
                        text: format!(
                            "AllocationRequest fromLease: {} named: {}",
                            text(i),
                            text(i + 1)
                        ),
                        parens: true,
                        facet,
                        origin: (i, None),
                    }),
                    Facet::Snapshot => {}
                }
            }
        }
        let names_text = |arg: &Arg| match arg {
            Arg::Original(i) => text(*i),
            Arg::Text(_, shortened) => shortened.clone(),
        };
        // Where the plan stands: in the place of the first facet's argument.
        let at = facets[0].0;
        match plan.as_slice() {
            [] => return Ok(None),
            [PlanPart::Names(names)] => return Ok(Some(names.clone())),
            _ => {}
        }
        if plan
            .iter()
            .any(|part| matches!(part, PlanPart::Opaque { .. }))
        {
            // The general form: the requests stay collections.
            let names = plan
                .iter()
                .find_map(|part| match part {
                    PlanPart::Names(arg) => Some(names_text(arg)),
                    _ => None,
                })
                .unwrap_or_else(|| "#()".to_string());
            let facet = |borrows: bool| -> Result<String, &'static str> {
                let group: Vec<&PlanPart> = plan
                    .iter()
                    .filter(|part| part.facet().is_some_and(|f| f.borrows() == borrows))
                    .collect();
                match group.as_slice() {
                    [] => Ok("#()".to_string()),
                    [PlanPart::Opaque { index, .. }] => Ok(text(*index)),
                    _ if group
                        .iter()
                        .any(|part| matches!(part, PlanPart::Opaque { .. })) =>
                    {
                        Err(if borrows {
                            "a `borrowing:` argument that is no brace array beside other borrow requests"
                        } else {
                            "an `allocating:` argument that is no brace array beside other allocation requests"
                        })
                    }
                    _ => {
                        // Elements only: one brace array as written, or a new one.
                        let origins: Vec<usize> = group
                            .iter()
                            .filter_map(|part| match part {
                                PlanPart::Element {
                                    origin: (index, Some(_)),
                                    ..
                                } => Some(*index),
                                _ => None,
                            })
                            .collect();
                        if origins.len() == group.len() && origins.iter().all(|i| *i == origins[0])
                        {
                            return Ok(text(origins[0]));
                        }
                        let elements: Vec<&str> = group
                            .iter()
                            .filter_map(|part| match part {
                                PlanPart::Element { text, .. } => Some(text.as_str()),
                                _ => None,
                            })
                            .collect();
                        Ok(format!("{{ {} }}", elements.join(". ")))
                    }
                }
            };
            return Ok(Some(Arg::Text(
                at,
                format!(
                    "(CapturePlan snapshotting: {names} borrowing: {} allocating: {})",
                    facet(true)?,
                    facet(false)?
                ),
            )));
        }
        // Names and requests composed with `,`: the names first, converted, since `Array >> ,`
        // concatenates; one request alone is the plan.
        let pieces: Vec<String> = plan
            .iter()
            .map(|part| match part {
                PlanPart::Names(arg) => {
                    let names = names_text(arg);
                    let wrapped = matches!(arg, Arg::Original(i) if needs_parens(&arguments[*i]));
                    if wrapped {
                        format!("({names}) asCapturePlan")
                    } else {
                        format!("{names} asCapturePlan")
                    }
                }
                PlanPart::Element { text, parens, .. } if *parens => format!("({text})"),
                PlanPart::Element { text, .. } => text.clone(),
                PlanPart::Opaque { .. } => unreachable!("handled above"),
            })
            .collect();
        Ok(Some(Arg::Text(at, pieces.join(" , "))))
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
/// (`futureSnapshotting:`), a `snapshotting:` part after an operation keyword, or any facet
/// keyword after the first keyword of a structured operation (`fork:borrowing:`,
/// `parallelCollect:allocatingFrom:named:`; ADR-018 E.1, F.1). A selector that starts with a
/// facet keyword (`CapturePlan snapshotting:borrowing:allocating:`) builds a plan, and on any
/// other operation `borrowing:` or `allocating:` alone are ordinary keywords (`TreeBuilder
/// build: plan allocating: growth`, §4.22.11).
fn is_legacy(keywords: &[&str]) -> bool {
    MERGED.contains(&keywords[0])
        || keywords[1..].contains(&"snapshotting:")
        || (STRUCTURED.contains(&keywords[0])
            && keywords[1..]
                .iter()
                .any(|keyword| FACET_PREFIXES.iter().any(|p| keyword.starts_with(p))))
}

/// The facets of a keyword-per-facet selector with the index of their first keyword part, in
/// selector order.
fn facets_of(keywords: &[&str]) -> Vec<(usize, Facet)> {
    let mut facets = Vec::new();
    let mut index = 0;
    while index < keywords.len() {
        match Facet::at(keywords, index) {
            Some(facet) => {
                facets.push((index, facet));
                index += facet.parts();
            }
            None => index += 1,
        }
    }
    facets
}

/// A keyword of a keyword-per-facet selector, outside every facet the rewrite knows, that looks
/// like a facet (`borrowingSequentially:`, an `allocatingFrom:` without `named:`): reported
/// without a fix.
fn unknown_facet(index: usize, keyword: &str) -> bool {
    index > 0
        && FACET_PREFIXES
            .iter()
            .any(|prefix| keyword.starts_with(prefix))
}

/// The index of the plan argument of an `under:` form: the last keyword `under:`, or the one
/// keyword `<operation>Under:` (`futureUnder:`). Private selectors are not operations.
pub(crate) fn under_index(keywords: &[&str]) -> Option<usize> {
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
pub(crate) fn literal_names(argument: &Expression, legacy: bool) -> Option<Names> {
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

/// Whether `expression` must be parenthesised as an operand of `,` or as the receiver of
/// `asCapturePlan`: a binary or keyword send, a cascade or an assignment that the source does not
/// parenthesise as a whole (the span of a parenthesised expression includes its parentheses, so a
/// wholly parenthesised send starts before its receiver).
fn needs_parens(expression: &Expression) -> bool {
    match expression {
        Expression::Send {
            receiver,
            kind,
            span,
            ..
        } => *kind != MessageKind::Unary && span.start == receiver.span().start,
        Expression::Cascade { receiver, span, .. } => span.start == receiver.span().start,
        Expression::Assignment { target, span, .. } => span.start == target.span.start,
        Expression::Literal { .. }
        | Expression::Variable(_)
        | Expression::Block(_)
        | Expression::BraceArray { .. } => false,
    }
}

/// The rewritten message for a plan argument (`None`: the plain form), or `None` when the
/// selector has no `under:` form. `facet_indices` are the keyword parts the plan's facets occupy;
/// with `capacity`, the last keyword part stays outside.
fn rewrite(
    keywords: &[&str],
    facet_indices: &[usize],
    plan: Option<Arg>,
    capacity: bool,
) -> Option<Shape> {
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
    } else if under_keyword && facet_indices == [0] {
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

/// A literal, a block literal, or a brace array of such: evaluating it reads and changes nothing
/// (a brace array allocates a fresh Array, which nothing else can observe).
fn is_constant(expression: &Expression) -> bool {
    match expression {
        Expression::Literal { .. } | Expression::Block(_) => true,
        Expression::BraceArray { elements, .. } => elements
            .iter()
            .all(|element| matches!(element, Statement::Expression(e) if is_constant(e))),
        _ => false,
    }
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
        let findings = plan_findings(&node, source, &method).unwrap();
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
        // §4.22.11's builder takes its lease as an ordinary argument: no operation, no facet.
        assert!(
            check("foo: plan with: growth ^ TreeBuilder build: plan allocating: growth")
                .0
                .is_empty()
        );
        assert!(
            check("foo: plan with: growth ^ self build: plan borrowing: growth")
                .0
                .is_empty()
        );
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
        // §4.21.11 with a mutable cell: the names first, converted, then the requests.
        let (findings, fixed) = check(
            "foo: s with: f with: r | var n | n := 1. ^ s fork: [ n ] snapshotting: #(n) borrowing: { BorrowRequest exclusive: f } allocating: { AllocationRequest into: r named: #growth }",
        );
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert_eq!(
            findings[0].replacement,
            "fork:under: #(n) asCapturePlan , (BorrowRequest exclusive: f) , (AllocationRequest into: r named: #growth)"
        );
        assert_eq!(
            fixed,
            "foo: s with: f with: r | var n | n := 1. ^ s fork: [ n ] under: #(n) asCapturePlan , (BorrowRequest exclusive: f) , (AllocationRequest into: r named: #growth)"
        );
        // §4.21.11 as written, `borrowedNode` an immutable binding: ADR-013 §2's form.
        assert_eq!(
            rewritten(
                "foo: s with: f with: r | borrowedNode | borrowedNode := Object new. ^ s\n\t\tfork: [ :authority | borrowedNode ]\n\t\tsnapshotting: #(borrowedNode)\n\t\tborrowing: { BorrowRequest exclusive: f }\n\t\tallocating: { AllocationRequest into: r named: #growth }"
            ),
            "foo: s with: f with: r | borrowedNode | borrowedNode := Object new. ^ s\n\t\tfork: [ :authority | borrowedNode ]\n\t\tunder: (BorrowRequest exclusive: f) , (AllocationRequest into: r named: #growth)"
        );
        // A facet that is no brace array keeps the general form (compatibility row 31).
        assert_eq!(
            rewritten(
                "foo: s with: q with: a | var n | n := 1. ^ s fork: [ n ] snapshotting: #(n) borrowing: q allocating: a"
            ),
            "foo: s with: q with: a | var n | n := 1. ^ s fork: [ n ] under: (CapturePlan snapshotting: #(n) borrowing: q allocating: a)"
        );
        assert_eq!(
            rewritten("foo: s with: q ^ s fork: [ 1 ] snapshotting: #() borrowing: q"),
            "foo: s with: q ^ s fork: [ 1 ] under: (CapturePlan snapshotting: #() borrowing: q allocating: #())"
        );
        // Beside an opaque facet the brace array of the other stays as written.
        assert_eq!(
            rewritten(
                "foo: s with: q with: r ^ s fork: [ 1 ] borrowing: q allocating: { AllocationRequest into: r named: #growth }"
            ),
            "foo: s with: q with: r ^ s fork: [ 1 ] under: (CapturePlan snapshotting: #() borrowing: q allocating: { AllocationRequest into: r named: #growth })"
        );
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
    fn structured_operations_take_their_facets_in_under() {
        // §4.15.3: `fork:borrowing:` with no snapshot facet is a plan selector now.
        let (findings, fixed) = check(
            "foo: s with: f ^ s fork: [ :leases | 1 ] borrowing: { BorrowRequest exclusive: f }",
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert_eq!(
            findings[0].replacement,
            "fork:under: (BorrowRequest exclusive: f)"
        );
        assert_eq!(
            fixed,
            "foo: s with: f ^ s fork: [ :leases | 1 ] under: (BorrowRequest exclusive: f)"
        );
        // §4.15.3 as written: `requests` is a collection the source does not show.
        assert_eq!(
            rewritten("foo: s with: requests ^ s fork: [ :leases | 1 ] borrowing: requests"),
            "foo: s with: requests ^ s fork: [ :leases | 1 ] under: (CapturePlan snapshotting: #() borrowing: requests allocating: #())"
        );
        // Two facets of brace elements: composed with `,`, ADR-013 §2's form.
        assert_eq!(
            rewritten(
                "foo: s with: f with: r ^ s fork: [ :a | 1 ] borrowing: { BorrowRequest exclusive: f } allocating: { AllocationRequest into: r named: #growth }"
            ),
            "foo: s with: f with: r ^ s fork: [ :a | 1 ] under: (BorrowRequest exclusive: f) , (AllocationRequest into: r named: #growth)"
        );
        // Several elements of one brace array, parenthesised as written or a variable.
        assert_eq!(
            rewritten(
                "foo: s with: f with: g with: request ^ s fork: [ 1 ] borrowing: { (BorrowRequest exclusive: f). BorrowRequest readOnly: g. request }"
            ),
            "foo: s with: f with: g with: request ^ s fork: [ 1 ] under: (BorrowRequest exclusive: f) , (BorrowRequest readOnly: g) , request"
        );
        assert_eq!(
            rewritten("foo: s with: request ^ s fork: [ 1 ] borrowing: { request }"),
            "foo: s with: request ^ s fork: [ 1 ] under: request"
        );
        // forkAll: with a disjoint plan.
        assert_eq!(
            rewritten(
                "foo: s with: blocks with: footprints ^ s forkAll: blocks borrowing: { BorrowRequest exclusiveEach: footprints }"
            ),
            "foo: s with: blocks with: footprints ^ s forkAll: blocks under: (BorrowRequest exclusiveEach: footprints)"
        );
        // An empty facet: the plain message.
        let (findings, fixed) = check("foo: s ^ s fork: [ 1 ] borrowing: #()");
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert_eq!(findings[0].replacement, "fork:");
        assert_eq!(fixed, "foo: s ^ s fork: [ 1 ]");
        assert_eq!(
            rewritten("foo: items ^ items parallelDo: [ :i | i ] allocating: nil"),
            "foo: items ^ items parallelDo: [ :i | i ]"
        );
        // A reduction keeps its own keyword parts before the plan.
        assert_eq!(
            rewritten(
                "foo: items with: f ^ items parallelReduceFixed: [ :a :b | a + b ] initial: 0 borrowing: { BorrowRequest sequential: f }"
            ),
            "foo: items with: f ^ items parallelReduceFixed: [ :a :b | a + b ] initial: 0 under: (BorrowRequest sequential: f)"
        );
    }

    #[test]
    fn descendant_leases_and_disjoint_plans_become_requests() {
        // §4.22.11: one descendant lease per callback.
        let (findings, fixed) = check(
            "foo: plan with: growth ^ plan children parallelCollect: [ :childPlan :authority | childPlan ] allocatingFrom: growth named: #growth",
        );
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert_eq!(
            findings[0].selector,
            "parallelCollect:allocatingFrom:named:"
        );
        assert_eq!(
            findings[0].replacement,
            "parallelCollect:under: (AllocationRequest fromLease: growth named: #growth)"
        );
        assert_eq!(
            fixed,
            "foo: plan with: growth ^ plan children parallelCollect: [ :childPlan :authority | childPlan ] under: (AllocationRequest fromLease: growth named: #growth)"
        );
        // The layout of the former §4.22.12.5: the plan takes the place of `allocatingFrom:`.
        assert_eq!(
            rewritten(
                "foo: plan with: growth | children | children := plan children\n\t\tparallelCollect: [ :childPlan :authority | childPlan ]\n\t\tallocatingFrom: growth\n\t\tnamed: #growth. ^ children"
            ),
            "foo: plan with: growth | children | children := plan children\n\t\tparallelCollect: [ :childPlan :authority | childPlan ]\n\t\tunder: (AllocationRequest fromLease: growth named: #growth). ^ children"
        );
        // §4.23.9: `buffer` and `input` are immutable bindings, so only the disjoint plan stays.
        let (findings, fixed) = check(
            "foo: input with: growth with: specifications | buffer ranges | buffer := Array new: input size. ranges := growth temporaryDisjointRangesOf: buffer specifications: specifications. ^ specifications\n\t\tparallelDo: [ :partition :authority | buffer at: partition put: (input at: partition) ]\n\t\tsnapshotting: #(buffer input)\n\t\tborrowingDisjoint: ranges",
        );
        assert_eq!(
            findings[0].checks(),
            [PlanCheck::RedundantSnapshot, PlanCheck::PlanSelector]
        );
        assert_eq!(findings[0].redundant, ["buffer", "input"]);
        assert_eq!(
            findings[0].replacement,
            "parallelDo:under: (BorrowRequest exclusiveEach: ranges)"
        );
        assert!(fixed.ends_with(
            "^ specifications\n\t\tparallelDo: [ :partition :authority | buffer at: partition put: (input at: partition) ]\n\t\tunder: (BorrowRequest exclusiveEach: ranges)"
        ));
        // A `var` cell stays a snapshot, converted before the composition.
        assert_eq!(
            rewritten(
                "foo: items with: ranges | var n | n := 1. ^ items parallelDo: [ :i | n ] snapshotting: #(n) borrowingDisjoint: ranges"
            ),
            "foo: items with: ranges | var n | n := 1. ^ items parallelDo: [ :i | n ] under: #(n) asCapturePlan , (BorrowRequest exclusiveEach: ranges)"
        );
        // Names that are no literal are converted too; a keyword expression is parenthesised.
        assert_eq!(
            rewritten(
                "foo: items with: names with: f ^ items parallelDo: [ :i | i ] snapshotting: names borrowing: { BorrowRequest readOnly: f }"
            ),
            "foo: items with: names with: f ^ items parallelDo: [ :i | i ] under: names asCapturePlan , (BorrowRequest readOnly: f)"
        );
        assert_eq!(
            rewritten(
                "foo: items with: f ^ items parallelDo: [ :i | i ] snapshotting: (self namesFor: items) borrowing: { BorrowRequest readOnly: f }"
            ),
            "foo: items with: f ^ items parallelDo: [ :i | i ] under: (self namesFor: items) asCapturePlan , (BorrowRequest readOnly: f)"
        );
        // The example of §6.9.1: `transformation` is an immutable binding.
        assert_eq!(
            rewritten(
                "foo: items with: factor | transformation | transformation := [ :item | item * factor ] asSafeCallable. ^ items parallelCollect: [ :item | transformation value: item ] snapshotting: #(transformation)"
            ),
            "foo: items with: factor | transformation | transformation := [ :item | item * factor ] asSafeCallable. ^ items parallelCollect: [ :item | transformation value: item ]"
        );
        // A facet that is no brace array keeps the general form (§20.13.2's counterexample lends
        // `disjointPlan` beside the snapshot of a cell).
        assert_eq!(
            rewritten(
                "foo: disjointPlan | var storage | storage := Array new: 2. ^ (1 to: 2) parallelCollect: [ :position :authority | storage at: 2 ] snapshotting: #(storage) borrowing: disjointPlan"
            ),
            "foo: disjointPlan | var storage | storage := Array new: 2. ^ (1 to: 2) parallelCollect: [ :position :authority | storage at: 2 ] under: (CapturePlan snapshotting: #(storage) borrowing: disjointPlan allocating: #())"
        );
    }

    #[test]
    fn m4_rewrites_that_cannot_be_made_safely_are_reported() {
        // The plan lists borrows before allocations: two arguments with possible effects would
        // change their order.
        let (findings, fixed) = check(
            "foo: s ^ s fork: [ 1 ] allocating: { self allocation } borrowing: { self borrow }",
        );
        assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector]);
        assert!(findings[0].fix.is_empty());
        assert!(findings[0].unfixable.is_some());
        assert!(fixed.contains("allocating:"));
        // Constants on either side keep the order unobservable.
        assert_eq!(
            rewritten("foo: s with: f ^ s fork: [ 1 ] allocating: { 3 } borrowing: { f }"),
            "foo: s with: f ^ s fork: [ 1 ] under: f , 3"
        );
        // A facet keyword the rewrite does not know, and `allocatingFrom:` without `named:`.
        for source in [
            "foo: items with: f ^ items parallelDo: [ :i | i ] borrowingSequentially: f",
            "foo: items with: g ^ items parallelCollect: [ :i | i ] allocatingFrom: g",
        ] {
            let (findings, fixed) = check(source);
            assert_eq!(findings[0].checks(), [PlanCheck::PlanSelector], "{source}");
            assert!(findings[0].fix.is_empty(), "{source}");
            assert_eq!(fixed, source);
        }
        // An opaque borrow facet beside another borrow facet, and a message that already has an
        // `under:` part (a `^` inside a brace array never compiles, ADR-004).
        for source in [
            "foo: s with: q with: r ^ s fork: [ 1 ] borrowing: q borrowingDisjoint: r",
            "foo: s with: q with: p ^ s fork: [ 1 ] borrowing: q under: p",
        ] {
            let (findings, fixed) = check(source);
            assert_eq!(findings.len(), 1, "{source}");
            assert!(findings[0].unfixable.is_some(), "{source}");
            assert_eq!(fixed, source);
        }
        // A disjoint plan is never absent: its size must still match the operation's.
        assert_eq!(
            rewritten("foo: items ^ items parallelDo: [ :i | i ] borrowingDisjoint: #()"),
            "foo: items ^ items parallelDo: [ :i | i ] under: (BorrowRequest exclusiveEach: #())"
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
