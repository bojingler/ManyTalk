//! `manytalk lint`: capture-plan checks over a compiled corpus (ADR-012 §4, §7, amended by
//! ADR-013; [`mt_compiler::plans`]):
//!
//! - `redundant-snapshot`: a name of a literal plan (`futureUnder: #(…)`, `Task execute: b
//!   under: #(…)`, `CapturePlan snapshotting: #(…)` as the `under:` argument, and the snapshot
//!   argument of a keyword-per-facet selector) that names an immutable binding, or an empty
//!   literal plan. The runtime accepts such an entry — the copy it asks for is the import of
//!   the binding anyway — so the check reports rather than rejects.
//! - `unknown-snapshot`: a name of a literal plan that the block's capture manifest does not
//!   have; the runtime rejects it with `InvalidCapture` (`UnknownName`, ADR-011 D.1).
//! - `plan-selector`: a send of a keyword-per-facet plan selector (`futureSnapshotting:`,
//!   `execute:snapshotting:transferTo:`, `on:snapshotting:capacity:`, and the specification's
//!   illustrative forms of the structured operations of M4: `fork:borrowing:`,
//!   `fork:snapshotting:borrowing:allocating:`, `parallelCollect:allocatingFrom:named:`,
//!   `parallelDo:snapshotting:borrowingDisjoint:` and their kin), which ADR-013 replaces by one
//!   `under:` argument; the rewrite is the import bridge of compatibility row 31.
//! - `boundary-capture`: a block literal sent to a boundary operation (declared with
//!   `<boundaryBlock:kind:>`) that captures a `var` cell no literal plan names or a process- or
//!   actor-owned `self` (slice A13, [`mt_compiler::boundaries`]): the warnings `manytalk build`
//!   prints, reported here as findings; no fix is offered. `scripts/check.sh` runs the lint, so
//!   the corpus stays free of them (a test of the rejection declares
//!   `<expectsBoundaryRejection>`).
//!
//! `--fix` applies the combined fix of every finding: redundant names leave the literal array, a
//! keyword-per-facet selector becomes the `under:` form — the facets of M4 become the request
//! values of ADR-018 B.1 and C.1 (`borrowingDisjoint: r` → `BorrowRequest exclusiveEach: r`,
//! `allocatingFrom: g named: n` → `AllocationRequest fromLease: g named: n`, the elements of a
//! `borrowing:` or `allocating:` brace array as they are), composed with `,` —, and an empty plan
//! becomes the plain message (`futureUnder: #()` → `future`, `fork: b borrowing: #()` → `fork:
//! b`). Unknown names, unknown facet keywords and rewrites that would reorder effects are left
//! for a rewrite by hand. A fix inside an argument that another fix moves is applied on a second
//! pass over the re-planned corpus.
//!
//! The corpus is planned exactly as `manytalk build` plans it (each package under its
//! temporaries policy), so every finding is decided by the capture manifest the runtime would
//! see. A corpus that does not compile is reported and not checked.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mt_boot::{BootError, BootOptions, BootPlan};
use mt_compiler::convert::{TextEdit, apply_edits};
use mt_compiler::plans::{PlanCheck, PlanFinding, plan_findings};
use mt_syntax::tonel::read_corpus;

use crate::packages::{position, source_files};
use crate::session::primitive_effects;

/// Help of `manytalk lint`.
pub const LINT_USAGE: &str = "\
Usage: manytalk lint <corpus-dir> [--fix]

Compiles the corpus as `manytalk build` does and reports, as file:line:column, the capture-plan
findings of ADR-012 and ADR-013:

  redundant-snapshot   a name of a literal plan (futureUnder: #(x), Task execute: b under: #(x),
                       CapturePlan snapshotting: #(x) as the under: argument) that names an
                       immutable binding, or an empty literal plan; accepted at run time and
                       changes nothing
  unknown-snapshot     a name of a literal plan that the block does not capture; InvalidCapture
                       at run time
  boundary-capture     a block literal sent to a boundary operation (future, Task execute:,
                       fork:, parallelCollect:, ...; <boundaryBlock:kind:>) that captures a var
                       cell no literal plan names, or self of an identity class (independent
                       operations; structured ones without an under: plan); the warnings of
                       manytalk build; no fix
  plan-selector        a keyword-per-facet plan selector (futureSnapshotting:,
                       execute:snapshotting:transferTo:, on:snapshotting:capacity:, and the
                       specification's M4 forms of fork:, forkAll:, parallelCollect:,
                       parallelDo:, parallelCollectTransfer: and the reductions: fork:borrowing:,
                       fork:snapshotting:borrowing:allocating:,
                       parallelCollect:allocatingFrom:named:,
                       parallelDo:snapshotting:borrowingDisjoint:, ...) instead of one under:
                       argument

A plan is checked when its block is a literal (the receiver, or the first block argument). Exit
status 1 when there are findings (after --fix: when findings remain).

Options:
  --fix                      remove redundant names, rewrite keyword-per-facet selectors into the
                             under: forms (futureSnapshotting: n transferTo: r → futureTransferTo: r
                             under: n; on: b snapshotting: n capacity: c → (on: b under: n)
                             capacity: c; fork: b borrowing: { q } allocating: { a } → fork: b
                             under: q , a; parallelCollect: b allocatingFrom: g named: #growth →
                             parallelCollect: b under: (AllocationRequest fromLease: g named:
                             #growth); parallelDo: b borrowingDisjoint: r → parallelDo: b under:
                             (BorrowRequest exclusiveEach: r); a borrowing: or allocating:
                             argument that is no brace array → under: (CapturePlan snapshotting:
                             n borrowing: q allocating: a)) and turn an empty plan into the plain
                             message (futureUnder: #() → future, execute: b under: #() →
                             execute: b, fork: b borrowing: #() → fork: b, ...); unknown names,
                             unknown facet keywords and rewrites that would reorder effects stay
";

/// The most passes `--fix` makes when fixes nest.
const MAX_PASSES: usize = 8;

/// Arguments of `manytalk lint`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintArgs {
    /// The corpus directory.
    pub corpus: PathBuf,
    /// `--fix`.
    pub fix: bool,
}

/// Parses the arguments after `lint`; `Ok(None)` asks for the help text.
pub fn parse(args: &[&String]) -> Result<Option<LintArgs>, String> {
    let mut parsed = LintArgs::default();
    let mut corpus = None;
    for arg in args {
        match arg.as_str() {
            "--fix" => parsed.fix = true,
            "--help" | "-h" => return Ok(None),
            flag if flag.starts_with('-') => return Err(format!("unknown lint option `{flag}`")),
            path => {
                if corpus.is_some() {
                    return Err(format!("unexpected argument `{path}`"));
                }
                corpus = Some(PathBuf::from(path));
            }
        }
    }
    parsed.corpus = corpus.ok_or("lint needs a corpus directory")?;
    Ok(Some(parsed))
}

/// The findings of one source file.
struct FileFindings {
    path: PathBuf,
    text: String,
    /// `(offset of the method source in the file, finding)`.
    findings: Vec<(usize, PlanFinding)>,
}

/// The findings of a corpus.
struct Analysis {
    methods: usize,
    files: Vec<FileFindings>,
    /// The plan's boundary-capture warnings (check `boundary-capture`).
    boundary: Vec<BootError>,
}

impl Analysis {
    /// Every finding: the plan findings and the boundary captures.
    fn total(&self) -> usize {
        self.findings().count() + self.boundary.len()
    }

    /// The report lines of the boundary captures.
    fn boundary_lines(&self) -> impl Iterator<Item = String> {
        self.boundary.iter().map(|warning| {
            format!(
                "{}:{}:{}: boundary-capture: {}",
                warning.path.display(),
                warning.line,
                warning.column,
                warning.message
            )
        })
    }

    fn findings(&self) -> impl Iterator<Item = (&FileFindings, usize, &PlanFinding)> {
        self.files.iter().flat_map(|file| {
            file.findings
                .iter()
                .map(move |(offset, finding)| (file, *offset, finding))
        })
    }

    fn count(&self, check: PlanCheck) -> usize {
        self.findings()
            .filter(|(_, _, f)| f.checks().contains(&check))
            .count()
    }
}

/// Plans the corpus and collects the findings; `Err` after reporting why it could not.
fn analyse(corpus: &Path) -> Result<Analysis, ExitCode> {
    let packages = read_corpus(corpus).map_err(|error| {
        eprintln!("manytalk lint: {error}");
        ExitCode::from(1)
    })?;
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = BootPlan::build(&packages, &options);
    if !plan.is_ok() {
        for error in &plan.errors {
            eprintln!("{error}");
        }
        eprintln!(
            "manytalk lint: the corpus does not compile ({} errors); nothing checked",
            plan.errors.len()
        );
        return Err(ExitCode::from(1));
    }
    let compiled: BTreeMap<(PathBuf, bool, String), &mt_compiler::CompiledMethod> = plan
        .methods
        .iter()
        .map(|m| {
            (
                (m.path.clone(), m.class_side, m.selector.clone()),
                &m.method,
            )
        })
        .collect();
    let mut files = Vec::new();
    for package in &packages {
        for file in source_files(package) {
            let mut findings = Vec::new();
            for method in file.methods {
                let key = (
                    file.path.to_path_buf(),
                    method.class_side,
                    method.selector.clone(),
                );
                let Some(compiled) = compiled.get(&key) else {
                    continue;
                };
                for finding in plan_findings(&method.node, &method.source, compiled) {
                    findings.push((method.source_offset, finding));
                }
            }
            if !findings.is_empty() {
                files.push(FileFindings {
                    path: file.path.to_path_buf(),
                    text: file.text.to_string(),
                    findings,
                });
            }
        }
    }
    Ok(Analysis {
        methods: plan.methods.len(),
        files,
        boundary: plan.warnings.clone(),
    })
}

/// `name`, `names` and the names joined, for the report.
fn listed(names: &[String]) -> (&'static str, String) {
    (if names.len() == 1 { "" } else { "s" }, names.join(", "))
}

/// The report lines of one finding.
fn report(file: &FileFindings, offset: usize, finding: &PlanFinding) -> Vec<String> {
    let at = |span: mt_syntax::Span| position(&file.path, &file.text, offset + span.start);
    let plan_at = at(finding.plan.unwrap_or(finding.keyword));
    let advice = match (finding.fix.is_empty(), finding.unfixable) {
        (_, Some(reason)) => format!("rewrite by hand ({reason})"),
        (true, None) => format!("keep {}", finding.replacement),
        (false, None) => format!("write {}", finding.replacement),
    };
    let mut lines = Vec::new();
    for check in finding.checks() {
        let line = match check {
            PlanCheck::RedundantSnapshot if finding.redundant.is_empty() => format!(
                "{plan_at}: {}: {} has an empty plan; {advice}",
                check.name(),
                finding.selector
            ),
            PlanCheck::RedundantSnapshot => {
                let (plural, names) = listed(&finding.redundant);
                format!(
                    "{plan_at}: {}: {} names the immutable binding{plural} {names}; {advice}",
                    check.name(),
                    finding.selector
                )
            }
            PlanCheck::UnknownSnapshot => {
                let (plural, names) = listed(&finding.unknown);
                format!(
                    "{plan_at}: {}: {} names {names}, which the block does not capture (InvalidCapture at run time); name a `var` cell the block uses, or remove the name{plural}",
                    check.name(),
                    finding.selector
                )
            }
            PlanCheck::PlanSelector => format!(
                "{}: {}: {} puts the plan in the selector (ADR-013: one under: argument); {advice}",
                at(finding.keyword),
                check.name(),
                finding.selector
            ),
        };
        lines.push(line);
    }
    lines
}

/// Whether two edits touch the same text (an insertion inside a replaced range, or two
/// insertions at one point, counts).
fn overlaps(a: &TextEdit, b: &TextEdit) -> bool {
    let (a, b) = (a.span, b.span);
    if a.start == a.end && b.start == b.end {
        return a.start == b.start;
    }
    a.start < b.end.max(b.start + 1) && b.start < a.end.max(a.start + 1)
}

/// Applies the non-overlapping fixes of `analysis`; answers `(fixes applied, fixes deferred to
/// another pass, files written)`, or `Err` when a file cannot be written.
fn apply(analysis: &Analysis) -> Result<(usize, usize, BTreeSet<PathBuf>), ExitCode> {
    let (mut applied, mut deferred) = (0usize, 0usize);
    let mut written = BTreeSet::new();
    for file in &analysis.files {
        let mut groups: Vec<Vec<TextEdit>> = file
            .findings
            .iter()
            .filter(|(_, finding)| !finding.fix.is_empty())
            .map(|(offset, finding)| {
                finding
                    .fix
                    .iter()
                    .map(|edit| TextEdit {
                        span: mt_syntax::Span::new(
                            edit.span.start + offset,
                            edit.span.end + offset,
                        ),
                        text: edit.text.clone(),
                    })
                    .collect()
            })
            .collect();
        groups.sort_by_key(|group| group.first().map(|e| (e.span.start, e.span.end)));
        let mut accepted: Vec<TextEdit> = Vec::new();
        for group in groups {
            if group
                .iter()
                .any(|edit| accepted.iter().any(|other| overlaps(edit, other)))
            {
                deferred += 1;
                continue;
            }
            accepted.extend(group);
            applied += 1;
        }
        if accepted.is_empty() {
            continue;
        }
        accepted.sort_by_key(|edit| (edit.span.start, edit.span.end));
        let text = apply_edits(&file.text, &accepted);
        if let Err(error) = std::fs::write(&file.path, text) {
            eprintln!(
                "manytalk lint: cannot write {}: {error}",
                file.path.display()
            );
            return Err(ExitCode::from(1));
        }
        written.insert(file.path.clone());
    }
    Ok((applied, deferred, written))
}

/// Runs `manytalk lint`.
pub fn run(args: &LintArgs) -> ExitCode {
    let analysis = match analyse(&args.corpus) {
        Ok(analysis) => analysis,
        Err(code) => return code,
    };
    for (file, offset, finding) in analysis.findings() {
        for line in report(file, offset, finding) {
            println!("{line}");
        }
    }
    for line in analysis.boundary_lines() {
        println!("{line}");
    }
    let summary = |analysis: &Analysis| {
        let redundant = analysis.count(PlanCheck::RedundantSnapshot);
        let unknown = analysis.count(PlanCheck::UnknownSnapshot);
        let selectors = analysis.count(PlanCheck::PlanSelector);
        let captures = analysis.boundary.len();
        format!(
            "{} methods checked: {redundant} redundant snapshot plan{}, {unknown} plan{} with unknown names, {selectors} keyword-per-facet plan selector{}, {captures} boundary capture{}",
            analysis.methods,
            if redundant == 1 { "" } else { "s" },
            if unknown == 1 { "" } else { "s" },
            if selectors == 1 { "" } else { "s" },
            if captures == 1 { "" } else { "s" },
        )
    };
    println!("{}", summary(&analysis));
    let total = analysis.total();
    if !args.fix {
        return if total > 0 {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        };
    }
    let (mut applied, mut files) = (0usize, BTreeSet::new());
    let mut current = analysis;
    for _ in 0..MAX_PASSES {
        let (done, deferred, written) = match apply(&current) {
            Ok(result) => result,
            Err(code) => return code,
        };
        applied += done;
        files.extend(written);
        if deferred == 0 || done == 0 {
            break;
        }
        current = match analyse(&args.corpus) {
            Ok(analysis) => analysis,
            Err(code) => return code,
        };
    }
    println!("fixed {applied} plan(s) in {} file(s)", files.len());
    if applied == 0 && total == 0 {
        return ExitCode::SUCCESS;
    }
    let after = match analyse(&args.corpus) {
        Ok(analysis) => analysis,
        Err(code) => return code,
    };
    let remaining = after.total();
    if remaining > 0 {
        println!("{remaining} finding(s) remain for a rewrite by hand:");
        for (file, offset, finding) in after.findings() {
            for line in report(file, offset, finding) {
                println!("  {line}");
            }
        }
        for line in after.boundary_lines() {
            println!("  {line}");
        }
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
