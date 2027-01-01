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
//! Three checks read the sources rather than the compiled methods ([`SourceCheck`], slice
//! WS-C8.2):
//!
//! - `missing-class-comment` and `missing-package-comment` (ADR-021 F.6; CONTRIBUTING.md: every
//!   class has a class comment and every package a package comment): a class file, or a
//!   `package.st`, without a comment — the leading comment in double quotes or `#comment`, blank
//!   counting as none —, reported as `file:line` of the header. The message cites
//!   `CONTRIBUTING.md` for a corpus and nothing under `--project` (slice WS-K41): an application
//!   project has no such file ([`Citation`]).
//! - `code-modification-primitive` (ADR-021 C.2): a `<primitive:>` declaration of a
//!   code-modification primitive ([`CODE_MODIFICATION_PRIMITIVES`]) anywhere but in the class
//!   definitions of `Behavior`, `Class`, `ValueClass` and `SystemDictionary`
//!   ([`CODE_MODIFICATION_CLASSES`]), the classes that declare them: such a method would change
//!   the image's code without the change record its public selector publishes. An extension
//!   method declaring one is reported too, whatever class it extends.
//!
//! None of the three has a fix.
//!
//! `--loop-variables` adds notes, which are no findings and leave the exit status alone: the `var`
//! temporaries that all rounds of a loop shared up to 0.11 while a closure captured them
//! ([`mt_compiler::loops`]; ADR-004's amendment of slice WS-FL).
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
use mt_compiler::loops::cells_once_shared;
use mt_compiler::plans::{PlanCheck, PlanFinding, plan_findings};
use mt_syntax::Span;
use mt_syntax::ast::Literal;
use mt_syntax::tonel::{MethodDef, TonelPackage, read_roots};

use crate::packages::{position, source_files};
use crate::project::ResolvedProject;
use crate::session::primitive_effects;

/// Help of `manytalk lint`.
pub const LINT_USAGE: &str = "\
Usage: manytalk lint <corpus-dir> [--fix] [--loop-variables]
       manytalk lint --project <dir> [--kernel <dir>] [--fix] [--loop-variables]

Compiles the corpus as `manytalk build` does and reports, as file:line:column, its findings on
capture plans:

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
                       older forms of fork:, forkAll:, parallelCollect:,
                       parallelDo:, parallelCollectTransfer: and the reductions: fork:borrowing:,
                       fork:snapshotting:borrowing:allocating:,
                       parallelCollect:allocatingFrom:named:,
                       parallelDo:snapshotting:borrowingDisjoint:, ...) instead of one under:
                       argument

and, as file:line, the checks of the sources:

  missing-class-comment        a class file without a class comment (a corpus: CONTRIBUTING.md)
  missing-package-comment      a package.st without a package comment
  code-modification-primitive  a <primitive:> declaration of a code-modification primitive
                               (behaviorInstallMethod, behaviorModifyOf,
                               behaviorRemoveSelector, bindingsSeal, classBind, classDefine,
                               classReshape, classSeal, classUpdate, globalAtPut, globalRemove,
                               valueClassDeclare) outside the class definitions of
                               Behavior, Class, ValueClass and SystemDictionary: the change would
                               be made without its change record (file:line:column); no fix

With --project also #run of project.st, as file:line:column, when it does not compile in the
project's image, whose classes it may name.

A plan is checked when its block is a literal (the receiver, or the first block argument). Exit
status 1 when there are findings (after --fix: when findings remain).

With --project <dir> the kernel's corpus — --kernel <dir>, else corpus/ in the working directory or
next to the executable — and the project's sources root are compiled together as manytalk build
--project compiles them, and the findings of the application's packages alone are reported and
fixed: the kernel's are the release's.

Options:
  --project <dir>            lint the application project at <dir>
  --kernel <dir>             the kernel's corpus for --project
  --loop-variables           also list, as notes, each var that is declared in the block of a loop
                             and captured by a block, and that all rounds shared before 0.12: the
                             program answers otherwise now if that block outlives its round. Notes
                             are no findings and leave the exit status as it is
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

/// The code-modification primitives of ADR-021 C.2: the primitives that install or remove a
/// method, define, seal, bind or update a class, or bind, seal or remove a global — each the body
/// of a private method (`privateAddSelector:withMethod:`, `privateDefine:`, …; since slice WS-MV1,
/// ADR-035 K.2) whose announcing forms tell `SystemChangeNotifier` of the change
/// (`primAddSelector:withMethod:` and `addSelector:withMethod:`, `primRemoveSelector:`,
/// `primAt:put:` and `Smalltalk at:put:`, `primRemoveKey:`, `primDefine:`, `primBind`,
/// `primUpdate:`, `ValueClass primNamed:…`), or of the boot phase's and `PackageManager`'s
/// sequences. A method that declared one itself would change the image's code without that
/// record, which the notifier then reports only as a gap. The primitives that
/// compile or assemble a method without installing it (`compilerCompile`, `compilerEvaluate`,
/// `compiledMethodAssemble`) are not among them. Since slice WS-K44 `behaviorModifyOf` too, which
/// runs the install, removal, seal, bind and update rows on a class passed as an argument
/// (`Behavior class >> privateIn:addSelector:withMethod:` and kin), so that the tools change a
/// class's code without a message the class could override.
pub const CODE_MODIFICATION_PRIMITIVES: [&str; 12] = [
    "behaviorInstallMethod",
    "behaviorModifyOf",
    "behaviorRemoveSelector",
    "bindingsSeal",
    "classBind",
    "classDefine",
    "classReshape",
    "classSeal",
    "classUpdate",
    "globalAtPut",
    "globalRemove",
    "valueClassDeclare",
];

/// The classes whose definitions declare the code-modification primitives (ADR-021 C.2):
/// `Behavior` and `Class` (`Kernel-Objects`), `ValueClass` (`Kernel-Values`) and
/// `SystemDictionary` (`System`).
pub const CODE_MODIFICATION_CLASSES: [&str; 4] =
    ["Behavior", "Class", "SystemDictionary", "ValueClass"];

/// The checks `manytalk lint` makes over the sources themselves (slice WS-C8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceCheck {
    /// A class file without a class comment (ADR-021 F.6).
    MissingClassComment,
    /// A `package.st` without a package comment (ADR-021 F.6).
    MissingPackageComment,
    /// A `<primitive:>` declaration of a code-modification primitive outside the classes that
    /// declare them (ADR-021 C.2).
    CodeModificationPrimitive,
}

impl SourceCheck {
    /// The check's name in a report line.
    pub fn name(self) -> &'static str {
        match self {
            SourceCheck::MissingClassComment => "missing-class-comment",
            SourceCheck::MissingPackageComment => "missing-package-comment",
            SourceCheck::CodeModificationPrimitive => "code-modification-primitive",
        }
    }
}

/// One finding of a [`SourceCheck`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFinding {
    /// The check.
    pub check: SourceCheck,
    /// `file:line` — `file:line:column` for a primitive declaration.
    pub at: String,
    /// What is wrong and what to write.
    pub message: String,
}

impl SourceFinding {
    /// The report line: `at: check: message`.
    pub fn line(&self) -> String {
        format!("{}: {}: {}", self.at, self.check.name(), self.message)
    }
}

/// Whether a comment is absent or blank.
fn is_blank(comment: Option<&str>) -> bool {
    comment.is_none_or(|text| text.trim().is_empty())
}

/// The offset of a Tonel file's header (`Class {`, `Package {`, ...): past the leading
/// whitespace and comments (double quotes, `""` standing for one).
fn header_offset(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut at = 0;
    loop {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] != b'"' {
            return at;
        }
        at += 1;
        while at < bytes.len() {
            if bytes[at] == b'"' {
                if bytes.get(at + 1) == Some(&b'"') {
                    at += 2;
                    continue;
                }
                break;
            }
            at += 1;
        }
        if at >= bytes.len() {
            return bytes.len();
        }
        at += 1;
    }
}

/// `path:line` of a file offset.
fn line_of(path: &Path, text: &str, offset: usize) -> String {
    let (line, _) = Span::new(offset, offset).line_column(text);
    format!("{}:{line}", path.display())
}

/// What the comment checks' messages cite for the rule they apply (slice WS-K41; WS-K39's
/// finding).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Citation {
    /// A corpus — the kernel's, or one named by `lint <corpus-dir>` —: `CONTRIBUTING.md`, which
    /// states the rule for the repository's corpus.
    Contributing,
    /// An application project (`--project`, ADR-035 B): nothing, the project having no
    /// `CONTRIBUTING.md` of its own.
    Nothing,
}

impl Citation {
    /// The parenthesis a missing comment's message carries for `what` (`class`, `package`), with
    /// its leading space, or nothing.
    fn rule(self, what: &str) -> String {
        match self {
            Citation::Contributing => {
                format!(" (CONTRIBUTING.md: every {what} has one)")
            }
            Citation::Nothing => String::new(),
        }
    }
}

/// The checks of the sources over a corpus's packages: the missing class and package comments
/// (ADR-021 F.6), whose messages cite `citation`, and the code-modification primitives declared
/// outside their classes (C.2), in package, then file, then method order.
pub fn source_findings(packages: &[TonelPackage], citation: Citation) -> Vec<SourceFinding> {
    let mut findings = Vec::new();
    for package in packages {
        if is_blank(package.comment.as_deref()) {
            let path = package.dir.join("package.st");
            findings.push(SourceFinding {
                check: SourceCheck::MissingPackageComment,
                at: line_of(
                    &path,
                    &package.manifest_source,
                    header_offset(&package.manifest_source),
                ),
                message: format!(
                    "the package {} has no package comment{}; write what it holds in double quotes before `Package {{`",
                    package.name,
                    citation.rule("package")
                ),
            });
        }
        for class in &package.classes {
            if is_blank(class.comment.as_deref()) {
                findings.push(SourceFinding {
                    check: SourceCheck::MissingClassComment,
                    at: line_of(&class.path, &class.source, header_offset(&class.source)),
                    message: format!(
                        "the class {} has no class comment{}; write what it is for in double quotes before `Class {{`",
                        class.name,
                        citation.rule("class")
                    ),
                });
            }
            if !CODE_MODIFICATION_CLASSES.contains(&class.name.as_str()) {
                primitive_declarations(
                    &class.path,
                    &class.source,
                    &class.name,
                    &class.methods,
                    "",
                    &mut findings,
                );
            }
        }
        for extension in &package.extensions {
            primitive_declarations(
                &extension.path,
                &extension.source,
                &extension.class_name,
                &extension.methods,
                " in an extension",
                &mut findings,
            );
        }
    }
    findings
}

/// Adds a [`SourceCheck::CodeModificationPrimitive`] finding for every method of `methods` that
/// declares a code-modification primitive.
fn primitive_declarations(
    path: &Path,
    text: &str,
    class_name: &str,
    methods: &[MethodDef],
    where_: &str,
    findings: &mut Vec<SourceFinding>,
) {
    for method in methods {
        for pragma in &method.node.pragmas {
            if !pragma.selector.starts_with("primitive:") {
                continue;
            }
            let name = match pragma.arguments.first() {
                Some(Literal::Symbol(name) | Literal::String(name)) => name,
                _ => continue,
            };
            if !CODE_MODIFICATION_PRIMITIVES.contains(&name.as_str()) {
                continue;
            }
            let side = if method.class_side { " class" } else { "" };
            findings.push(SourceFinding {
                check: SourceCheck::CodeModificationPrimitive,
                at: position(path, text, method.source_offset + pragma.span.start),
                message: format!(
                    // ADR-021 C.2.
                    "{class_name}{side}>>{}{where_} declares <primitive: #{name}>, a code-modification primitive, outside the class definitions of Behavior, Class, ValueClass and SystemDictionary: the change would reach the image without its change record; send the public selector (addSelector:withMethod:, removeSelector:, Smalltalk at:put:, Smalltalk removeKey:) or PackageManager apply: instead",
                    method.selector
                ),
            });
        }
    }
}

/// Arguments of `manytalk lint`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintArgs {
    /// The corpus directory (empty under `--project`).
    pub corpus: PathBuf,
    /// `--fix`.
    pub fix: bool,
    /// `--loop-variables`.
    pub loop_variables: bool,
    /// `--project` and `--kernel` (ADR-035 B): the application's packages linted over the
    /// kernel's.
    pub project: crate::project::ProjectArgs,
}

/// Parses the arguments after `lint`; `Ok(None)` asks for the help text.
pub fn parse(args: &[&String]) -> Result<Option<LintArgs>, String> {
    let mut parsed = LintArgs::default();
    let mut corpus = None;
    let mut i = 0;
    while i < args.len() {
        if parsed.project.parse_flag(args, &mut i)? {
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--fix" => parsed.fix = true,
            "--loop-variables" => parsed.loop_variables = true,
            "--help" | "-h" => return Ok(None),
            flag if flag.starts_with('-') => return Err(format!("unknown lint option `{flag}`")),
            path => {
                if corpus.is_some() || parsed.project.is_project() {
                    return Err(format!("unexpected argument `{path}`"));
                }
                corpus = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }
    parsed.project.check()?;
    if parsed.project.is_project() {
        if let Some(path) = corpus {
            return Err(format!(
                "unexpected argument `{}`: --project names the roots",
                path.display()
            ));
        }
        return Ok(Some(parsed));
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
    /// The checks of the sources: comments and code-modification primitives.
    sources: Vec<SourceFinding>,
    /// The notes of `--loop-variables`, one line each.
    loop_variables: Vec<String>,
    /// What is wrong with the project's `#run` ([`ResolvedProject::run_problem`]).
    run: Option<String>,
}

impl Analysis {
    /// Every finding: the plan findings, the boundary captures, the checks of the sources and a wrong
    /// `#run`.
    fn total(&self) -> usize {
        self.findings().count()
            + self.boundary.len()
            + self.sources.len()
            + usize::from(self.run.is_some())
    }

    /// How many findings of a check of the sources.
    fn count_sources(&self, check: SourceCheck) -> usize {
        self.sources.iter().filter(|f| f.check == check).count()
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

/// What `lint` compiles and what it reports: the roots, and the packages whose findings it
/// reports — every package of the one root, or under `--project` the application's (ADR-035 B).
struct Scope {
    roots: Vec<PathBuf>,
    reported: Option<BTreeSet<String>>,
    project: Option<ResolvedProject>,
}

impl Scope {
    /// The scope of `args`; `Err` after reporting why there is none.
    fn of(args: &LintArgs) -> Result<Scope, ExitCode> {
        match crate::project::resolve(&args.project) {
            Ok(Some(project)) => Ok(Scope {
                roots: project.roots().to_vec(),
                reported: Some(project.application.iter().cloned().collect()),
                project: Some(project),
            }),
            Ok(None) => Ok(Scope {
                roots: vec![args.corpus.clone()],
                reported: None,
                project: None,
            }),
            Err(message) => {
                errln!("manytalk lint: {message}");
                Err(ExitCode::from(1))
            }
        }
    }

    /// Whether the findings of the package `name` are reported.
    fn reports(&self, name: &str) -> bool {
        self.reported.as_ref().is_none_or(|set| set.contains(name))
    }

    /// What the comment checks cite: nothing under `--project`, whose application has no
    /// `CONTRIBUTING.md` (slice WS-K41), else the corpus's.
    fn citation(&self) -> Citation {
        if self.reported.is_some() {
            Citation::Nothing
        } else {
            Citation::Contributing
        }
    }
}

/// Plans the corpus and collects the findings; `Err` after reporting why it could not.
fn analyse(scope: &Scope) -> Result<Analysis, ExitCode> {
    let unchecked = |at: String, method: &MethodDef, no_stack| {
        errln!(
            "manytalk lint: {at}: {}: {no_stack}; nothing checked",
            method.selector
        );
        ExitCode::from(1)
    };
    let roots: Vec<&Path> = scope.roots.iter().map(PathBuf::as_path).collect();
    let packages = read_roots(&roots).map_err(|error| {
        errln!("manytalk lint: {error}");
        ExitCode::from(1)
    })?;
    let options = BootOptions {
        primitive_effects: primitive_effects(),
        ..BootOptions::default()
    };
    let plan = BootPlan::build(&packages, &options);
    if !plan.is_ok() {
        for error in &plan.errors {
            errln!("{error}");
        }
        errln!(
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
    let reported: Vec<TonelPackage> = packages
        .iter()
        .filter(|p| scope.reports(&p.name))
        .cloned()
        .collect();
    let mut files = Vec::new();
    let mut loop_variables = Vec::new();
    for package in &reported {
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
                let at = |offset| position(file.path, file.text, method.source_offset + offset);
                let found = plan_findings(&method.node, &method.source, compiled)
                    .map_err(|no_stack| unchecked(at(0), method, no_stack))?;
                for finding in found {
                    findings.push((method.source_offset, finding));
                }
                let cells = cells_once_shared(&method.node, package.temporaries)
                    .map_err(|no_stack| unchecked(at(0), method, no_stack))?;
                loop_variables.extend(cells.into_iter().map(|cell| {
                    format!(
                        "{}: loop-variable: note: all rounds of the loop shared `{}` before 0.12, and each has its own now; if a block that captures it outlives its round, the program answers otherwise: declare it before the loop to share it",
                        at(cell.declaration.start),
                        cell.name
                    )
                }));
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
    let in_reported = |path: &Path| reported.iter().any(|p| path.starts_with(&p.dir));
    Ok(Analysis {
        methods: plan
            .methods
            .iter()
            .filter(|m| scope.reports(&m.package))
            .count(),
        files,
        boundary: plan
            .warnings
            .iter()
            .filter(|w| in_reported(&w.path))
            .cloned()
            .collect(),
        sources: source_findings(&reported, scope.citation()),
        loop_variables,
        run: (scope.project.as_ref()).and_then(|project| project.run_problem(&plan)),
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
                "{}: {}: {} puts the plan in the selector, not in one under: argument; {advice}",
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
            errln!(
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
    let scope = match Scope::of(args) {
        Ok(scope) => scope,
        Err(code) => return code,
    };
    for unknown in scope.project.iter().flat_map(ResolvedProject::unknown_keys) {
        errln!("warning: {unknown}");
    }
    let analysis = match analyse(&scope) {
        Ok(analysis) => analysis,
        Err(code) => return code,
    };
    if let Some(line) = &analysis.run {
        outln!("{line}");
    }
    for (file, offset, finding) in analysis.findings() {
        for line in report(file, offset, finding) {
            outln!("{line}");
        }
    }
    for line in analysis.boundary_lines() {
        outln!("{line}");
    }
    for finding in &analysis.sources {
        outln!("{}", finding.line());
    }
    if args.loop_variables {
        for note in &analysis.loop_variables {
            outln!("{note}");
        }
    }
    let summary = |analysis: &Analysis| {
        let redundant = analysis.count(PlanCheck::RedundantSnapshot);
        let unknown = analysis.count(PlanCheck::UnknownSnapshot);
        let selectors = analysis.count(PlanCheck::PlanSelector);
        let captures = analysis.boundary.len();
        let classes = analysis.count_sources(SourceCheck::MissingClassComment);
        let packages = analysis.count_sources(SourceCheck::MissingPackageComment);
        let primitives = analysis.count_sources(SourceCheck::CodeModificationPrimitive);
        format!(
            "{} methods checked: {redundant} redundant snapshot plan{}, {unknown} plan{} with unknown names, {selectors} keyword-per-facet plan selector{}, {captures} boundary capture{}, {classes} missing class comment{}, {packages} missing package comment{}, {primitives} code-modification primitive declaration{}{}",
            analysis.methods,
            if redundant == 1 { "" } else { "s" },
            if unknown == 1 { "" } else { "s" },
            if selectors == 1 { "" } else { "s" },
            if captures == 1 { "" } else { "s" },
            if classes == 1 { "" } else { "s" },
            if packages == 1 { "" } else { "s" },
            if primitives == 1 { "" } else { "s" },
            if analysis.run.is_some() {
                ", 1 #run that cannot run"
            } else {
                ""
            },
        )
    };
    outln!("{}", summary(&analysis));
    if args.loop_variables {
        outln!(
            "{} variable(s) of loops noted",
            analysis.loop_variables.len()
        );
    }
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
        current = match analyse(&scope) {
            Ok(analysis) => analysis,
            Err(code) => return code,
        };
    }
    outln!("fixed {applied} plan(s) in {} file(s)", files.len());
    if applied == 0 && total == 0 {
        return ExitCode::SUCCESS;
    }
    let after = match analyse(&scope) {
        Ok(analysis) => analysis,
        Err(code) => return code,
    };
    let remaining = after.total();
    if remaining > 0 {
        outln!("{remaining} finding(s) remain for a rewrite by hand:");
        if let Some(line) = &after.run {
            outln!("  {line}");
        }
        for (file, offset, finding) in after.findings() {
            for line in report(file, offset, finding) {
                outln!("  {line}");
            }
        }
        for line in after.boundary_lines() {
            outln!("  {line}");
        }
        for finding in &after.sources {
            outln!("  {}", finding.line());
        }
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_syntax::tonel::read_package;
    use std::path::PathBuf;

    /// A package directory of its own under the temporary directory, holding `files`.
    fn fixture(name: &str, files: &[(&str, &str)]) -> (PathBuf, TonelPackage) {
        let dir = std::env::temp_dir().join(format!("manytalk-lint-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let package = read_package(&dir).unwrap();
        (dir, package)
    }

    fn checks(findings: &[SourceFinding]) -> Vec<SourceCheck> {
        findings.iter().map(|f| f.check).collect()
    }

    const COMMENTED_PACKAGE: &str =
        "\"A package for the lint's tests.\"\nPackage { #name : #Linted }\n";

    #[test]
    fn a_class_without_a_comment_is_reported_at_its_header() {
        let (dir, package) = fixture(
            "class-comment",
            &[
                ("package.st", COMMENTED_PACKAGE),
                (
                    "Commented.class.st",
                    "\"I am commented.\"\nClass { #name : #Commented, #superclass : #IdentityObject }\n",
                ),
                (
                    "Keyed.class.st",
                    "Class { #name : #Keyed, #superclass : #IdentityObject, #comment : 'I am commented by key.' }\n",
                ),
                (
                    "Bare.class.st",
                    "\n\nClass { #name : #Bare, #superclass : #IdentityObject }\n",
                ),
                (
                    "Blank.class.st",
                    "\"   \"\nClass { #name : #Blank, #superclass : #IdentityObject }\n",
                ),
            ],
        );
        let findings = source_findings(std::slice::from_ref(&package), Citation::Contributing);
        assert_eq!(
            checks(&findings),
            [
                SourceCheck::MissingClassComment,
                SourceCheck::MissingClassComment
            ],
            "{findings:?}"
        );
        let bare = findings
            .iter()
            .find(|f| f.message.contains("Bare"))
            .unwrap();
        assert_eq!(
            bare.at,
            format!("{}:3", dir.join("Bare.class.st").display())
        );
        assert!(
            bare.line()
                .contains(": missing-class-comment: the class Bare")
        );
        let blank = findings
            .iter()
            .find(|f| f.message.contains("Blank"))
            .unwrap();
        assert_eq!(
            blank.at,
            format!("{}:2", dir.join("Blank.class.st").display())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_package_without_a_comment_is_reported_at_its_manifest() {
        let (dir, package) = fixture(
            "package-comment",
            &[
                ("package.st", "Package { #name : #Bare }\n"),
                (
                    "Fine.class.st",
                    "\"I am commented.\"\nClass { #name : #Fine, #superclass : #IdentityObject }\n",
                ),
            ],
        );
        let findings = source_findings(std::slice::from_ref(&package), Citation::Contributing);
        assert_eq!(checks(&findings), [SourceCheck::MissingPackageComment]);
        assert_eq!(
            findings[0].line(),
            format!(
                "{}:1: missing-package-comment: the package Bare has no package comment (CONTRIBUTING.md: every package has one); write what it holds in double quotes before `Package {{`",
                dir.join("package.st").display()
            )
        );
        let (dir2, commented) = fixture("package-commented", &[("package.st", COMMENTED_PACKAGE)]);
        assert!(
            source_findings(std::slice::from_ref(&commented), Citation::Contributing).is_empty()
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// Slice WS-K41 (WS-K39's finding): under `--project` the comment checks cite no
    /// `CONTRIBUTING.md`, which an application project lacks; a corpus's findings keep it.
    #[test]
    fn a_projects_comment_findings_cite_no_contributing_file() {
        let (dir, package) = fixture(
            "project-citation",
            &[
                ("package.st", "Package { #name : #Bare }\n"),
                (
                    "Plain.class.st",
                    "Class { #name : #Plain, #superclass : #IdentityObject }\n",
                ),
            ],
        );
        let project = Scope {
            roots: Vec::new(),
            reported: Some(BTreeSet::from(["Bare".to_string()])),
            project: None,
        };
        let corpus = Scope {
            roots: Vec::new(),
            reported: None,
            project: None,
        };
        assert_eq!(
            (project.citation(), corpus.citation()),
            (Citation::Nothing, Citation::Contributing)
        );
        let findings = source_findings(std::slice::from_ref(&package), project.citation());
        assert_eq!(
            checks(&findings),
            [
                SourceCheck::MissingPackageComment,
                SourceCheck::MissingClassComment
            ],
            "{findings:?}"
        );
        assert_eq!(
            findings[0].message,
            "the package Bare has no package comment; write what it holds in double quotes before `Package {`"
        );
        assert_eq!(
            findings[1].message,
            "the class Plain has no class comment; write what it is for in double quotes before `Class {`"
        );
        let cited = source_findings(std::slice::from_ref(&package), corpus.citation());
        assert!(
            cited
                .iter()
                .all(|f| f.message.contains("(CONTRIBUTING.md: every ")),
            "{cited:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_code_modification_primitive_is_declared_by_its_classes_only() {
        let (dir, package) = fixture(
            "primitives",
            &[
                ("package.st", COMMENTED_PACKAGE),
                (
                    "Behavior.class.st",
                    "\"The class that declares the install primitive.\"\nClass { #name : #Behavior, #superclass : #IdentityObject }\n\n{ #category : #private }\nBehavior >> primAddSelector: aSymbol withMethod: aMethod [\n\t<primitive: #behaviorInstallMethod>\n\t^ nil\n]\n",
                ),
                (
                    "Sneaky.class.st",
                    "\"A class that installs behind the notifier's back.\"\nClass { #name : #Sneaky, #superclass : #IdentityObject }\n\n{ #category : #private }\nSneaky >> install: aSymbol method: aMethod in: aClass [\n\t<primitive: #behaviorInstallMethod>\n\t^ nil\n]\n\n{ #category : #private }\nSneaky class >> rebind: aSymbol to: anObject [\n\t<primitive: 'globalAtPut'>\n\t^ nil\n]\n\n{ #category : #private }\nSneaky >> compile: aString [\n\t<primitive: #compilerCompile>\n\t^ nil\n]\n",
                ),
                (
                    "Behavior.extension.st",
                    "Extension { #name : #Behavior }\n\n{ #category : #'*Linted' }\nBehavior >> quietlyRemove: aSymbol [\n\t<primitive: #behaviorRemoveSelector>\n\t^ nil\n]\n",
                ),
            ],
        );
        let findings = source_findings(std::slice::from_ref(&package), Citation::Contributing);
        assert_eq!(
            checks(&findings),
            [SourceCheck::CodeModificationPrimitive; 3],
            "{findings:?}"
        );
        let sneaky = dir.join("Sneaky.class.st");
        assert_eq!(findings[0].at, format!("{}:6:2", sneaky.display()));
        assert!(
            findings[0]
                .message
                .starts_with("Sneaky>>install:method:in: declares <primitive: #behaviorInstallMethod>, a code-modification primitive"),
            "{}",
            findings[0].message
        );
        assert_eq!(findings[1].at, format!("{}:12:2", sneaky.display()));
        assert!(
            findings[1]
                .message
                .starts_with("Sneaky class>>rebind:to: declares <primitive: #globalAtPut>"),
            "{}",
            findings[1].message
        );
        assert!(
            findings[2]
                .message
                .starts_with("Behavior>>quietlyRemove: in an extension declares <primitive: #behaviorRemoveSelector>"),
            "{}",
            findings[2].message
        );
        // compilerCompile installs nothing; the Behavior class's own declaration is legal.
        assert!(
            !findings
                .iter()
                .any(|f| f.message.contains("compilerCompile"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_header_offset_skips_comments_and_doubled_quotes() {
        assert_eq!(header_offset("Class { }"), 0);
        assert_eq!(header_offset("  \n Class { }"), 4);
        assert_eq!(header_offset("\"a \"\"quoted\"\" word\"\nClass { }"), 20);
        assert_eq!(header_offset("\"one\" \"two\" Class { }"), 12);
        assert_eq!(header_offset("\"unterminated"), 13);
    }
}
